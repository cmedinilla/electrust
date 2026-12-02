//! The winit application: glues input, the JS runtime, the UI engine and the GPU.

use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use core_protocol::{EventKind, NodeId, PointerButton, UiEvent};
use js_runtime::{JsLoopState, UiRuntime};
use ui_engine::{SceneTree, Viewport};
use vello::Scene;
use vello::peniko::Color;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId};

use crate::gpu::Gpu;

/// How often to come back and pump JS while it has pending timers/promises.
const JS_BUSY_POLL: Duration = Duration::from_millis(4);
pub(crate) const BACKGROUND: Color = Color::from_rgb8(0xf4, 0xf5, 0xf7);

pub struct App {
    tokio: tokio::runtime::Runtime,
    runtime: UiRuntime,
    tree: SceneTree,
    scene: Scene,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    /// Pointer position in logical px.
    cursor: Option<(f32, f32)>,
    hovered: Option<NodeId>,
    painted_generation: Option<u64>,
    dump_tree: bool,
    fatal: Option<anyhow::Error>,
}

impl App {
    pub fn new(tokio: tokio::runtime::Runtime, runtime: UiRuntime) -> Self {
        Self {
            tokio,
            runtime,
            tree: SceneTree::new(),
            scene: Scene::new(),
            window: None,
            gpu: None,
            cursor: None,
            hovered: None,
            painted_generation: None,
            dump_tree: std::env::var_os("ELECTRUST_DUMP_TREE").is_some(),
            fatal: None,
        }
    }

    pub fn into_result(self) -> anyhow::Result<()> {
        self.fatal.map_or(Ok(()), Err)
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
        tracing::error!("{error:#}");
        self.fatal.get_or_insert(error);
        event_loop.exit();
    }

    /// One non-blocking turn of the JS event loop inside the Tokio context.
    fn pump_js(&mut self) -> anyhow::Result<JsLoopState> {
        let runtime = &mut self.runtime;
        self.tokio.block_on(async {
            // Let Tokio process expired timers before polling deno_core.
            tokio::task::yield_now().await;
            std::future::poll_fn(|cx| Poll::Ready(runtime.tick(cx))).await
        })
    }

    /// Moves committed React batches into the scene tree; requests a frame if needed.
    fn sync_tree(&mut self) {
        let batches = self.runtime.batches().drain();
        if batches.is_empty() {
            return;
        }
        for batch in &batches {
            tracing::debug!("applying UI batch with {} commands", batch.len());
            self.tree.apply_batch(batch);
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn viewport(&self) -> Option<(Viewport, f64)> {
        let window = self.window.as_ref()?;
        let scale = window.scale_factor();
        let logical = window.inner_size().to_logical::<f32>(scale);
        Some((
            Viewport {
                width: logical.width,
                height: logical.height,
            },
            scale,
        ))
    }

    fn redraw(&mut self) -> anyhow::Result<()> {
        let Some((viewport, scale)) = self.viewport() else {
            return Ok(());
        };
        self.tree.compute_layout(viewport)?;
        if self.dump_tree && self.painted_generation != Some(self.tree.generation()) {
            println!(
                "---- scene tree (gen {}) ----\n{}",
                self.tree.generation(),
                self.tree.debug_dump()
            );
        }
        self.scene.reset();
        self.tree.paint(&mut self.scene, scale);
        if let Some(gpu) = &mut self.gpu {
            gpu.render(&self.scene, BACKGROUND)?;
        }
        self.painted_generation = Some(self.tree.generation());
        Ok(())
    }

    fn dispatch(&mut self, target: NodeId, kind: EventKind, button: Option<PointerButton>) {
        let (x, y) = self.cursor.unwrap_or_default();
        let event = UiEvent {
            target,
            kind,
            x,
            y,
            button,
        };
        if let Err(e) = self.runtime.dispatch_event(&event) {
            tracing::error!("event dispatch failed: {e:#}");
        }
    }

    fn update_hover(&mut self) {
        let Some((x, y)) = self.cursor else { return };
        // Layout must be current for hit-testing to be meaningful.
        if let Some((viewport, _)) = self.viewport() {
            let _ = self.tree.compute_layout(viewport);
        }
        let hovered = self.tree.hit_test(x, y, EventKind::PointerEnter);
        if hovered == self.hovered {
            return;
        }
        if let Some(prev) = self.hovered
            && self
                .tree
                .node(prev)
                .is_some_and(|n| n.props.listeners.contains(&EventKind::PointerLeave))
        {
            self.dispatch(prev, EventKind::PointerLeave, None);
        }
        if let Some(next) = hovered {
            self.dispatch(next, EventKind::PointerEnter, None);
        }
        self.hovered = hovered;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Electrust")
            .with_inner_size(LogicalSize::new(800.0, 600.0))
            .with_min_inner_size(LogicalSize::new(240.0, 160.0));
        let window = match event_loop.create_window(attributes) {
            Ok(w) => Arc::new(w),
            Err(e) => return self.fail(event_loop, e.into()),
        };
        match Gpu::new(window.clone()) {
            Ok(gpu) => self.gpu = Some(gpu),
            Err(e) => return self.fail(event_loop, e),
        }
        self.window = Some(window);
        // Batches committed during bundle evaluation (the initial render).
        self.sync_tree();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    self.fail(event_loop, e);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.window.as_ref().map_or(1.0, |w| w.scale_factor());
                let p = position.to_logical::<f32>(scale);
                self.cursor = Some((p.x, p.y));
                self.update_hover();
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some(prev) = self.hovered.take() {
                    self.dispatch(prev, EventKind::PointerLeave, None);
                }
                self.cursor = None;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let Some((x, y)) = self.cursor else { return };
                let button = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Auxiliary,
                    _ => return,
                };
                let kind = match state {
                    ElementState::Pressed => EventKind::PointerDown,
                    ElementState::Released => EventKind::PointerUp,
                };
                if let Some(target) = self.tree.hit_test(x, y, kind) {
                    self.dispatch(target, kind, Some(button));
                }
                if state == ElementState::Released
                    && button == PointerButton::Primary
                    && let Some(target) = self.tree.hit_test(x, y, EventKind::Click)
                {
                    self.dispatch(target, EventKind::Click, Some(button));
                }
            }
            _ => {}
        }
        // Handlers may have committed synchronously (discrete updates).
        self.sync_tree();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let state = match self.pump_js() {
            Ok(state) => state,
            Err(e) => return self.fail(event_loop, e),
        };
        self.sync_tree();
        event_loop.set_control_flow(match state {
            JsLoopState::Busy => ControlFlow::WaitUntil(Instant::now() + JS_BUSY_POLL),
            JsLoopState::Idle => ControlFlow::Wait,
        });
    }
}
