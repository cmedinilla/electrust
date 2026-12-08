//! The winit application: glues input, the JS runtime, the UI engine and the GPU.
//!
//! Every window (the main one, opened at startup, plus those JS opens) has its own
//! scene tree, input state and surface; the GPU device, the Vello renderer and the JS
//! runtime are shared.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use core_protocol::{
    EventKind, MAIN_WINDOW_ID, NodeId, PointerButton, UiEvent, WindowEvent as UiWindowEvent,
    WindowEventKind, WindowId, WindowOptions,
};
use js_runtime::{HostMessage, JsLoopState, UiRuntime};
use ui_engine::{SceneTree, Viewport};
use vello::Scene;
use vello::peniko::Color;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId as NativeId};

use crate::fonts::FontStore;
use crate::gpu::{Frame, Gpu, WindowSurface};
use crate::scroll::{scroll_events, wheel_delta};

/// How often to come back and pump JS while it has pending timers/promises.
const JS_BUSY_POLL: Duration = Duration::from_millis(4);
pub(crate) const BACKGROUND: Color = Color::from_rgb8(0xf4, 0xf5, 0xf7);
const MIN_SIZE: LogicalSize<f64> = LogicalSize::new(240.0, 160.0);

/// A native window and its surface. Created after the tree, once winit allows it.
struct NativeWindow {
    window: Arc<Window>,
    surface: WindowSurface,
}

struct WindowState {
    options: WindowOptions,
    tree: SceneTree,
    scene: Scene,
    native: Option<NativeWindow>,
    /// Pointer position in logical px.
    cursor: Option<(f32, f32)>,
    hovered: Option<NodeId>,
    painted_generation: Option<u64>,
}

impl WindowState {
    /// A window whose tree already has every font loaded so far.
    fn new(options: WindowOptions, fonts: &FontStore) -> Self {
        let mut tree = SceneTree::new();
        fonts.apply_to(&mut tree);
        Self {
            options,
            tree,
            scene: Scene::new(),
            native: None,
            cursor: None,
            hovered: None,
            painted_generation: None,
        }
    }

    fn viewport(&self) -> Option<(Viewport, f64)> {
        let window = &self.native.as_ref()?.window;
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

    fn request_redraw_if_changed(&self) {
        if let Some(native) = &self.native
            && self.painted_generation != Some(self.tree.generation())
        {
            native.window.request_redraw();
        }
    }
}

pub struct App {
    tokio: tokio::runtime::Runtime,
    runtime: UiRuntime,
    gpu: Option<Gpu>,
    windows: HashMap<WindowId, WindowState>,
    fonts: FontStore,
    by_native: HashMap<NativeId, WindowId>,
    dump_tree: bool,
    fatal: Option<anyhow::Error>,
}

impl App {
    pub fn new(tokio: tokio::runtime::Runtime, runtime: UiRuntime, fonts: FontStore) -> Self {
        Self {
            tokio,
            runtime,
            gpu: None,
            windows: HashMap::from([(
                MAIN_WINDOW_ID,
                WindowState::new(WindowOptions::default(), &fonts),
            )]),
            fonts,
            by_native: HashMap::new(),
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

    /// Applies what JS sent, in order: batches go to their window's tree, open
    /// requests create a tree at once (the native window follows in
    /// [`Self::open_pending_windows`]), close requests drop the window, and fonts are
    /// loaded for every window.
    fn sync(&mut self) {
        for message in self.runtime.messages().drain() {
            match message {
                HostMessage::Batch { window, batch } => match self.windows.get_mut(&window) {
                    Some(state) => {
                        tracing::debug!("window {window}: applying {} commands", batch.len());
                        state.tree.apply_batch(&batch);
                    }
                    None => tracing::warn!("ignoring a batch for unknown window {window}"),
                },
                HostMessage::OpenWindow { id, options } => match self.windows.entry(id) {
                    Entry::Occupied(_) => {
                        tracing::warn!("ignoring a second open request for window {id}");
                    }
                    Entry::Vacant(slot) => {
                        slot.insert(WindowState::new(options, &self.fonts));
                    }
                },
                HostMessage::RegisterFont { face } => {
                    let trees = self.windows.values_mut().map(|state| &mut state.tree);
                    self.fonts.register(face, trees);
                }
                HostMessage::CloseWindow { id } if id == MAIN_WINDOW_ID => {
                    tracing::warn!("ignoring a close request for the main window");
                }
                HostMessage::CloseWindow { id } => {
                    if self.remove_window(id).is_none() {
                        tracing::warn!("ignoring a close request for unknown window {id}");
                    }
                }
            }
        }
        for state in self.windows.values() {
            state.request_redraw_if_changed();
        }
    }

    fn remove_window(&mut self, id: WindowId) -> Option<WindowState> {
        let state = self.windows.remove(&id)?;
        if let Some(native) = &state.native {
            self.by_native.remove(&native.window.id());
        }
        Some(state)
    }

    /// Creates the native windows of trees that do not have one yet.
    fn open_pending_windows(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        let gpu = self.gpu.get_or_insert_with(Gpu::new);
        for (&id, state) in &mut self.windows {
            if state.native.is_some() {
                continue;
            }
            let attributes = Window::default_attributes()
                .with_title(state.options.title.clone())
                .with_inner_size(LogicalSize::new(state.options.width, state.options.height))
                .with_min_inner_size(MIN_SIZE);
            let window = Arc::new(event_loop.create_window(attributes)?);
            let surface = gpu.create_surface(window.clone())?;
            self.by_native.insert(window.id(), id);
            window.request_redraw();
            state.native = Some(NativeWindow { window, surface });
        }
        Ok(())
    }

    fn redraw(&mut self, id: WindowId) -> anyhow::Result<()> {
        let (Some(state), Some(gpu)) = (self.windows.get_mut(&id), self.gpu.as_mut()) else {
            return Ok(());
        };
        let Some((viewport, scale)) = state.viewport() else {
            return Ok(());
        };
        state.tree.compute_layout(viewport)?;
        // Layout resolves `scrollTo` requests and clamps offsets; report what moved.
        dispatch_scroll_events(&mut self.runtime, id, state, None);
        if self.dump_tree && state.painted_generation != Some(state.tree.generation()) {
            println!(
                "---- scene tree (window {id}, gen {}) ----\n{}",
                state.tree.generation(),
                state.tree.debug_dump()
            );
        }
        state.scene.reset();
        state.tree.paint(&mut state.scene, scale);
        let Some(native) = &state.native else {
            return Ok(());
        };
        match gpu.render(&native.surface, &state.scene, BACKGROUND)? {
            Frame::Presented => state.painted_generation = Some(state.tree.generation()),
            // A new window's first frame can fail like this; it must not count as painted.
            // An occluded window is redrawn on `WindowEvent::Occluded(false)`.
            Frame::Occluded => tracing::debug!("window {id}: frame skipped (occluded)"),
            Frame::Retry(reason) => {
                tracing::debug!("window {id}: frame skipped ({reason}), retrying");
                native.window.request_redraw();
            }
        }
        Ok(())
    }

    /// The user closed a secondary window: drop it and tell JS, which unmounts its root.
    fn close_by_user(&mut self, id: WindowId) {
        self.remove_window(id);
        let event = UiWindowEvent {
            window: id,
            kind: WindowEventKind::Closed,
        };
        if let Err(e) = self.runtime.dispatch_window_event(&event) {
            tracing::error!("window event dispatch failed: {e:#}");
        }
    }
}

/// Sends a `scroll` event for every listening container whose offset changed. Call it
/// after layout; `pointer` is set when wheel input caused the changes.
fn dispatch_scroll_events(
    runtime: &mut UiRuntime,
    window: WindowId,
    state: &mut WindowState,
    pointer: Option<(f32, f32)>,
) {
    for event in scroll_events(window, &mut state.tree, pointer) {
        if let Err(e) = runtime.dispatch_event(&event) {
            tracing::error!("event dispatch failed: {e:#}");
        }
    }
}

/// Scrolls the container under the pointer and reports the change to JS. The redraw
/// follows from the tree's new generation.
fn wheel(
    runtime: &mut UiRuntime,
    window: WindowId,
    state: &mut WindowState,
    delta: MouseScrollDelta,
) {
    let (Some((x, y)), Some((viewport, scale))) = (state.cursor, state.viewport()) else {
        return;
    };
    // Hit-testing needs current rects.
    if let Err(e) = state.tree.compute_layout(viewport) {
        tracing::error!("layout failed: {e:#}");
        return;
    }
    let (dx, dy) = wheel_delta(delta, scale);
    if state.tree.scroll_by(x, y, dx, dy).is_none() {
        return;
    }
    if let Err(e) = state.tree.compute_layout(viewport) {
        tracing::error!("layout failed: {e:#}");
        return;
    }
    dispatch_scroll_events(runtime, window, state, Some((x, y)));
    // What is under the pointer moved with the content.
    update_hover(runtime, window, state);
}

/// Sends a hit-tested input event for `window` to JS.
fn dispatch(
    runtime: &mut UiRuntime,
    window: WindowId,
    state: &WindowState,
    target: NodeId,
    kind: EventKind,
    button: Option<PointerButton>,
) {
    let (x, y) = state.cursor.unwrap_or_default();
    let event = UiEvent {
        window,
        target,
        kind,
        x,
        y,
        button,
        scroll_x: None,
        scroll_y: None,
    };
    if let Err(e) = runtime.dispatch_event(&event) {
        tracing::error!("event dispatch failed: {e:#}");
    }
}

fn update_hover(runtime: &mut UiRuntime, window: WindowId, state: &mut WindowState) {
    let Some((x, y)) = state.cursor else { return };
    // Layout must be current for hit-testing to be meaningful.
    if let Some((viewport, _)) = state.viewport() {
        let _ = state.tree.compute_layout(viewport);
    }
    let hovered = state.tree.hit_test(x, y, EventKind::PointerEnter);
    if hovered == state.hovered {
        return;
    }
    if let Some(prev) = state.hovered
        && state
            .tree
            .node(prev)
            .is_some_and(|n| n.props.listeners.contains(&EventKind::PointerLeave))
    {
        dispatch(runtime, window, state, prev, EventKind::PointerLeave, None);
    }
    if let Some(next) = hovered {
        dispatch(runtime, window, state, next, EventKind::PointerEnter, None);
    }
    state.hovered = hovered;
}

fn pointer_button(
    runtime: &mut UiRuntime,
    window: WindowId,
    state: &WindowState,
    pressed: bool,
    button: MouseButton,
) {
    let Some((x, y)) = state.cursor else { return };
    let button = match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Middle => PointerButton::Auxiliary,
        _ => return,
    };
    let kind = if pressed {
        EventKind::PointerDown
    } else {
        EventKind::PointerUp
    };
    if let Some(target) = state.tree.hit_test(x, y, kind) {
        dispatch(runtime, window, state, target, kind, Some(button));
    }
    if !pressed
        && button == PointerButton::Primary
        && let Some(target) = state.tree.hit_test(x, y, EventKind::Click)
    {
        dispatch(
            runtime,
            window,
            state,
            target,
            EventKind::Click,
            Some(button),
        );
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Batches and windows requested during bundle evaluation (the initial render).
        self.sync();
        if let Err(e) = self.open_pending_windows(event_loop) {
            self.fail(event_loop, e);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, native: NativeId, event: WindowEvent) {
        let Some(&id) = self.by_native.get(&native) else {
            return;
        };
        if let WindowEvent::CloseRequested = event {
            if id == MAIN_WINDOW_ID {
                return event_loop.exit();
            }
            self.close_by_user(id);
            return self.sync();
        }
        if let WindowEvent::RedrawRequested = event {
            if let Err(e) = self.redraw(id) {
                self.fail(event_loop, e);
            }
            // `scroll` handlers may have committed synchronously.
            return self.sync();
        }
        let Some(state) = self.windows.get_mut(&id) else {
            return;
        };
        let runtime = &mut self.runtime;
        match event {
            WindowEvent::Resized(size) => {
                if let (Some(gpu), Some(native)) = (&self.gpu, &mut state.native) {
                    gpu.resize(&mut native.surface, size.width, size.height);
                    native.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Occluded(false) => {
                if let Some(native) = &state.native {
                    native.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = state
                    .native
                    .as_ref()
                    .map_or(1.0, |n| n.window.scale_factor());
                let p = position.to_logical::<f32>(scale);
                state.cursor = Some((p.x, p.y));
                update_hover(runtime, id, state);
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some(prev) = state.hovered.take() {
                    dispatch(runtime, id, state, prev, EventKind::PointerLeave, None);
                }
                state.cursor = None;
            }
            WindowEvent::MouseInput {
                state: button_state,
                button,
                ..
            } => {
                let pressed = button_state == ElementState::Pressed;
                pointer_button(runtime, id, state, pressed, button);
            }
            WindowEvent::MouseWheel { delta, .. } => wheel(runtime, id, state, delta),
            _ => {}
        }
        // Handlers may have committed synchronously (discrete updates), in any window.
        self.sync();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let state = match self.pump_js() {
            Ok(state) => state,
            Err(e) => return self.fail(event_loop, e),
        };
        self.sync();
        if let Err(e) = self.open_pending_windows(event_loop) {
            return self.fail(event_loop, e);
        }
        event_loop.set_control_flow(match state {
            JsLoopState::Busy => ControlFlow::WaitUntil(Instant::now() + JS_BUSY_POLL),
            JsLoopState::Idle => ControlFlow::Wait,
        });
    }
}
