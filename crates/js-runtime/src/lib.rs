//! # js-runtime
//!
//! Hosts the React application inside an embedded V8 isolate (`deno_core`).
//!
//! * Registers the `electrust_ui` extension: `op_commit_ui_batch` (one call per React
//!   commit), `op_open_window` / `op_close_window`, plus a tiny bootstrap that provides
//!   `console`, timers and the event bridge (`globalThis.__electrust`).
//! * Loads the Vite-built ES module bundle.
//! * Exposes a non-blocking [`UiRuntime::tick`] so the windowing event loop (owned by
//!   `app-shell`) can pump JS without ever blocking on it.
//!
//! `JsRuntime` is `!Send`: everything here must live on the thread that created it.

mod ops;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::task::{Context, Poll};

use anyhow::Context as _;
use core_protocol::{UiBatch, UiEvent, WindowEvent, WindowId, WindowOptions};
use deno_core::{JsRuntime, ModuleSpecifier, PollEventLoopOptions, RuntimeOptions};

pub use ops::electrust_ui;

/// A request from JS to the host, in the order JS made it.
#[derive(Debug, Clone, PartialEq)]
pub enum HostMessage {
    /// One React commit for `window`.
    Batch {
        window: WindowId,
        batch: UiBatch,
    },
    OpenWindow {
        id: WindowId,
        options: WindowOptions,
    },
    CloseWindow {
        id: WindowId,
    },
}

/// Host messages that the shell has not consumed yet. One queue for every kind, so a
/// window is always opened before its first batch and closed after its last one.
///
/// Shared between the ops (writer, inside V8) and the host (reader). Both run on the
/// same thread, so `Rc<RefCell<_>>` is enough: no locking on the hot path.
#[derive(Clone, Default)]
pub struct HostQueue(Rc<RefCell<Vec<HostMessage>>>);

impl HostQueue {
    pub(crate) fn push(&self, message: HostMessage) {
        self.0.borrow_mut().push(message);
    }

    /// Takes every pending message, oldest first.
    pub fn drain(&self) -> Vec<HostMessage> {
        std::mem::take(&mut *self.0.borrow_mut())
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }
}

/// Whether the JS event loop still has pending work (timers, promises, ops).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsLoopState {
    Idle,
    Busy,
}

/// The React-hosting V8 runtime.
pub struct UiRuntime {
    js: JsRuntime,
    queue: HostQueue,
}

impl UiRuntime {
    pub fn new() -> Self {
        let queue = HostQueue::default();
        let js = JsRuntime::new(RuntimeOptions {
            extensions: vec![electrust_ui::init(queue.clone())],
            ..Default::default()
        });
        Self { js, queue }
    }

    /// Handle to the queue of batches and window requests sent by JS.
    pub fn messages(&self) -> &HostQueue {
        &self.queue
    }

    /// Loads and evaluates a self-contained ES module bundle (no external imports),
    /// driving the event loop until top-level evaluation completes.
    pub async fn load_bundle(
        &mut self,
        specifier: &ModuleSpecifier,
        code: String,
    ) -> anyhow::Result<()> {
        let id = self
            .js
            .load_main_es_module_from_code(specifier, code)
            .await
            .with_context(|| format!("failed to load {specifier}"))?;
        let evaluation = self.js.mod_evaluate(id);
        self.js
            .with_event_loop_future(Box::pin(evaluation), PollEventLoopOptions::default())
            .await
            .with_context(|| format!("failed to evaluate {specifier}"))?;
        Ok(())
    }

    /// Reads a bundle from disk and loads it (see [`Self::load_bundle`]).
    pub async fn load_bundle_file(&mut self, path: &Path) -> anyhow::Result<()> {
        let path = path
            .canonicalize()
            .with_context(|| format!("bundle not found at {}", path.display()))?;
        let code = std::fs::read_to_string(&path)?;
        let specifier = ModuleSpecifier::from_file_path(&path)
            .map_err(|()| anyhow::anyhow!("invalid bundle path {}", path.display()))?;
        self.load_bundle(&specifier, code).await
    }

    /// Runs one non-blocking turn of the JS event loop (timers, microtasks, async ops).
    ///
    /// Must be called from within a Tokio runtime context.
    pub fn tick(&mut self, cx: &mut Context<'_>) -> anyhow::Result<JsLoopState> {
        match self.js.poll_event_loop(cx, PollEventLoopOptions::default()) {
            Poll::Ready(Ok(())) => Ok(JsLoopState::Idle),
            Poll::Ready(Err(e)) => Err(e.into()),
            Poll::Pending => Ok(JsLoopState::Busy),
        }
    }

    /// Delivers a native UI event to JS (`globalThis.__electrust.dispatchEvent`).
    ///
    /// Any React state updates triggered by handlers are committed synchronously
    /// (discrete priority) or on the next [`Self::tick`].
    pub fn dispatch_event(&mut self, event: &UiEvent) -> anyhow::Result<()> {
        // TODO(phase-4): keep a `v8::Global<v8::Function>` to the dispatcher instead of
        // compiling a tiny script per event.
        let payload = serde_json::to_string(event)?;
        self.js
            .execute_script(
                "electrust:dispatch",
                format!("globalThis.__electrust.dispatchEvent({payload})"),
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(())
    }

    /// Delivers a window event (`globalThis.__electrust.dispatchWindowEvent`), for
    /// example a window the user closed. JS listeners run before this returns.
    pub fn dispatch_window_event(&mut self, event: &WindowEvent) -> anyhow::Result<()> {
        let payload = serde_json::to_string(event)?;
        self.js
            .execute_script(
                "electrust:dispatch-window",
                format!("globalThis.__electrust.dispatchWindowEvent({payload})"),
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(())
    }

    /// Escape hatch for embedder scripts (debug consoles, tests).
    pub fn execute_script(&mut self, name: &'static str, code: String) -> anyhow::Result<()> {
        self.js
            .execute_script(name, code)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(())
    }
}

impl Default for UiRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_protocol::{EventKind, MAIN_WINDOW_ID, UiCommand, WindowEventKind};

    async fn runtime_with(code: &str) -> UiRuntime {
        let mut rt = UiRuntime::new();
        let spec = deno_core::resolve_url("file:///test/app.js").unwrap();
        rt.load_bundle(&spec, code.to_string()).await.unwrap();
        futures_poll_until_idle(&mut rt).await;
        rt
    }

    #[tokio::test(flavor = "current_thread")]
    async fn ops_receive_batches_and_events_round_trip() {
        let mut rt = runtime_with(
            r#"
            let clicks = 0;
            globalThis.__electrust.onEvent((ev) => {
                clicks++;
                Deno.core.ops.op_commit_ui_batch(ev.window, [{ op: "setText", id: 2, text: `clicks=${clicks}:${ev.kind}` }]);
            });
            setTimeout(() => {
                Deno.core.ops.op_commit_ui_batch(0, [
                    { op: "createNode", id: 1, kind: "box", props: { style: { width: 10 }, listeners: ["click"] } },
                    { op: "appendChild", parent: 0, child: 1 },
                ]);
                Deno.core.ops.op_commit_ui_batch(0, []);
            }, 1);
        "#,
        )
        .await;

        let messages = rt.messages().drain();
        assert_eq!(messages.len(), 1, "empty batches are not queued");
        let HostMessage::Batch { window, batch } = &messages[0] else {
            panic!("unexpected {messages:?}");
        };
        assert_eq!(*window, MAIN_WINDOW_ID);
        assert!(matches!(batch[0], UiCommand::CreateNode { id: 1, .. }));

        rt.dispatch_event(&UiEvent {
            window: MAIN_WINDOW_ID,
            target: 1,
            kind: EventKind::Click,
            x: 0.0,
            y: 0.0,
            button: None,
        })
        .unwrap();
        assert_eq!(
            rt.messages().drain(),
            vec![HostMessage::Batch {
                window: MAIN_WINDOW_ID,
                batch: vec![UiCommand::SetText {
                    id: 2,
                    text: "clicks=1:click".into()
                }]
            }]
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn window_requests_and_batches_drain_in_order() {
        let rt = runtime_with(
            r#"
            Deno.core.ops.op_open_window(1, { title: "Details" });
            Deno.core.ops.op_commit_ui_batch(1, [{ op: "createNode", id: 7, kind: "box" }]);
            Deno.core.ops.op_close_window(1);
            let threw = false;
            try { Deno.core.ops.op_open_window(2, { width: 0 }); } catch { threw = true; }
            if (!threw) throw new Error("invalid options did not throw");
        "#,
        )
        .await;
        let messages = rt.messages().drain();
        assert_eq!(messages.len(), 3, "{messages:?}");
        assert_eq!(
            messages[0],
            HostMessage::OpenWindow {
                id: 1,
                options: WindowOptions {
                    title: "Details".into(),
                    ..WindowOptions::default()
                }
            }
        );
        assert!(matches!(messages[1], HostMessage::Batch { window: 1, .. }));
        assert_eq!(messages[2], HostMessage::CloseWindow { id: 1 });
        assert!(rt.messages().drain().is_empty());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn window_events_reach_listeners_synchronously() {
        let mut rt = runtime_with(
            r#"
            globalThis.__electrust.onWindowEvent((ev) => {
                Deno.core.ops.op_commit_ui_batch(ev.window, [{ op: "setText", id: 1, text: ev.kind }]);
            });
        "#,
        )
        .await;
        rt.dispatch_window_event(&WindowEvent {
            window: 3,
            kind: WindowEventKind::Closed,
        })
        .unwrap();
        assert_eq!(
            rt.messages().drain(),
            vec![HostMessage::Batch {
                window: 3,
                batch: vec![UiCommand::SetText {
                    id: 1,
                    text: "closed".into()
                }]
            }]
        );
    }

    #[test]
    fn bootstrap_is_ascii() {
        assert!(include_str!("js/bootstrap.js").is_ascii());
    }

    async fn futures_poll_until_idle(rt: &mut UiRuntime) {
        std::future::poll_fn(|cx| match rt.tick(cx).unwrap() {
            JsLoopState::Idle => Poll::Ready(()),
            JsLoopState::Busy => Poll::Pending,
        })
        .await
    }
}
