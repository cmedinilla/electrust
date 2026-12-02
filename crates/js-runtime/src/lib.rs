//! # js-runtime
//!
//! Hosts the React application inside an embedded V8 isolate (`deno_core`).
//!
//! * Registers the `electrust_ui` extension: the `op_commit_ui_batch` op (one call per
//!   React commit) plus a tiny bootstrap that provides `console`, timers and the event
//!   bridge (`globalThis.__electrust`).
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
use core_protocol::{UiBatch, UiEvent};
use deno_core::{JsRuntime, ModuleSpecifier, PollEventLoopOptions, RuntimeOptions};

pub use ops::electrust_ui;

/// Batches committed by React that the UI engine has not consumed yet.
///
/// Shared between the op (writer, inside V8) and the host (reader). Both run on the
/// same thread, so `Rc<RefCell<_>>` is enough: no locking on the hot path.
#[derive(Clone, Default)]
pub struct BatchQueue(Rc<RefCell<Vec<UiBatch>>>);

impl BatchQueue {
    pub(crate) fn push(&self, batch: UiBatch) {
        self.0.borrow_mut().push(batch);
    }

    /// Takes every pending batch, oldest first.
    pub fn drain(&self) -> Vec<UiBatch> {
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
    batches: BatchQueue,
}

impl UiRuntime {
    pub fn new() -> Self {
        let batches = BatchQueue::default();
        let js = JsRuntime::new(RuntimeOptions {
            extensions: vec![electrust_ui::init(batches.clone())],
            ..Default::default()
        });
        Self { js, batches }
    }

    /// Handle to the queue of committed UI batches.
    pub fn batches(&self) -> &BatchQueue {
        &self.batches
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
    use core_protocol::{EventKind, UiCommand};

    #[tokio::test(flavor = "current_thread")]
    async fn ops_receive_batches_and_events_round_trip() {
        let mut rt = UiRuntime::new();
        let spec = deno_core::resolve_url("file:///test/app.js").unwrap();
        let code = r#"
            let clicks = 0;
            globalThis.__electrust.onEvent((ev) => {
                clicks++;
                Deno.core.ops.op_commit_ui_batch([{ op: "setText", id: 2, text: `clicks=${clicks}:${ev.kind}` }]);
            });
            setTimeout(() => {
                Deno.core.ops.op_commit_ui_batch([
                    { op: "createNode", id: 1, kind: "box", props: { style: { width: 10 }, listeners: ["click"] } },
                    { op: "appendChild", parent: 0, child: 1 },
                ]);
            }, 1);
        "#;
        rt.load_bundle(&spec, code.to_string()).await.unwrap();
        // Let the timer fire.
        futures_poll_until_idle(&mut rt).await;

        let batches = rt.batches().drain();
        assert_eq!(batches.len(), 1);
        assert!(matches!(batches[0][0], UiCommand::CreateNode { id: 1, .. }));

        rt.dispatch_event(&UiEvent {
            target: 1,
            kind: EventKind::Click,
            x: 0.0,
            y: 0.0,
            button: None,
        })
        .unwrap();
        let batches = rt.batches().drain();
        assert_eq!(
            batches[0][0],
            UiCommand::SetText {
                id: 2,
                text: "clicks=1:click".into()
            }
        );
    }

    async fn futures_poll_until_idle(rt: &mut UiRuntime) {
        std::future::poll_fn(|cx| match rt.tick(cx).unwrap() {
            JsLoopState::Idle => Poll::Ready(()),
            JsLoopState::Busy => Poll::Pending,
        })
        .await
    }
}
