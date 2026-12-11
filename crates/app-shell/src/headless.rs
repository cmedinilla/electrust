//! `electrust --headless`: runs the full JS -> scene tree -> layout -> hit-test loop
//! without a window or GPU, with one virtual tree per window the app opens. Used as a
//! smoke test (CI) and for debugging batches.
//!
//! With `--render-png <dir>` it also renders the initial frame and the frame after the
//! clicks, with the dots row hidden and shown again, and with the list scrolled, to PNG
//! files through the real Vello/WGPU path (this one needs a GPU).
//!
//! At each of those steps it also checks, without a GPU, that the frame's estimated
//! rasterization work fits the GPU bump buffers (`gpu_budget`).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::Path;
use std::task::Poll;
use std::time::Instant;

use anyhow::{Context, bail};
use core_protocol::{
    EventKind, MAIN_WINDOW_ID, NodeId, PointerButton, UiEvent, WindowId, WindowOptions,
};
use js_runtime::{HostMessage, JsLoopState, UiRuntime};
use ui_engine::{SceneTree, Viewport};
use vello::Scene;

use crate::fonts::FontStore;
use crate::gpu_budget::{self, Work};
use crate::input::{PointerInput, selection_events};
use crate::offscreen::Offscreen;
use crate::scroll::{LINE_HEIGHT, scroll_events};

/// Device pixel ratio of the PNG frames, so text is checked at Retina density.
const PNG_SCALE: f64 = 2.0;

/// A window without a native window: its tree, laid out at the requested size.
struct VirtualWindow {
    tree: SceneTree,
    viewport: Viewport,
}

impl VirtualWindow {
    fn new(options: &WindowOptions, fonts: &FontStore) -> Self {
        let mut tree = SceneTree::new();
        fonts.apply_to(&mut tree);
        Self {
            tree,
            viewport: Viewport {
                width: options.width,
                height: options.height,
            },
        }
    }
}

/// Every virtual window, plus the fonts loaded so far (applied to windows opened later).
/// Derefs to the window map.
struct Windows {
    trees: BTreeMap<WindowId, VirtualWindow>,
    fonts: FontStore,
}

impl std::ops::Deref for Windows {
    type Target = BTreeMap<WindowId, VirtualWindow>;
    fn deref(&self) -> &Self::Target {
        &self.trees
    }
}

impl std::ops::DerefMut for Windows {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.trees
    }
}

pub fn run(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    fonts: FontStore,
    render_png: Option<&Path>,
) -> anyhow::Result<()> {
    let main_window = VirtualWindow::new(&WindowOptions::default(), &fonts);
    let mut windows = Windows {
        trees: BTreeMap::from([(MAIN_WINDOW_ID, main_window)]),
        fonts,
    };
    let main_viewport = windows[&MAIN_WINDOW_ID].viewport;
    gpu_budget::configure();
    let mut offscreen = render_png
        .map(|dir| Offscreen::new(dir, main_viewport, PNG_SCALE))
        .transpose()?;
    settle(tokio, runtime, &mut windows)?;
    println!("== initial render ==\n{}", main(&windows).debug_dump());
    snapshot(offscreen.as_mut(), main_mut(&mut windows)?, "0-initial")?;

    let target = find_by_test_id(main(&windows), "button:Increment")
        .context("no node with testID=\"button:Increment\" (is this the demo app?)")?;
    for i in 1..=3 {
        click(runtime, MAIN_WINDOW_ID, main(&windows), target)?;
        settle(tokio, runtime, &mut windows)?;
        let tree = main(&windows);
        let fill = find_by_test_id(tree, "progress-fill").and_then(|id| tree.layout_rect(id));
        println!("after click #{i}: progress-fill = {fill:?}");
    }
    println!("== after 3 clicks ==\n{}", main(&windows).debug_dump());
    snapshot(
        offscreen.as_mut(),
        main_mut(&mut windows)?,
        "1-after-3-clicks",
    )?;

    let tree = main(&windows);
    let width = find_by_test_id(tree, "progress-fill")
        .and_then(|id| tree.layout_rect(id))
        .map_or(0.0, |r| r.width);
    if width <= 0.0 {
        bail!("state update did not reach the scene tree (progress bar width is 0)");
    }
    toggle_dots(tokio, runtime, &mut windows, offscreen.as_mut())?;
    scroll_list(tokio, runtime, &mut windows, offscreen.as_mut())?;

    let details = find_by_test_id(main(&windows), "button:Details")
        .context("no node with testID=\"button:Details\"")?;
    click(runtime, MAIN_WINDOW_ID, main(&windows), details)?;
    settle(tokio, runtime, &mut windows)?;
    let (id, window) = windows
        .iter()
        .find(|&(&id, w)| {
            id != MAIN_WINDOW_ID && find_by_test_id(&w.tree, "details-count").is_some()
        })
        .context("clicking Details did not open a window with testID=\"details-count\"")?;
    println!("== details window {id} ==\n{}", window.tree.debug_dump());
    let id = *id;
    select_details_count(tokio, runtime, &mut windows, id)?;
    if let Some(window) = windows.get_mut(&id) {
        snapshot(offscreen.as_mut(), &mut window.tree, "5-details")?;
    }

    for (id, window) in windows.iter() {
        let detached = window.tree.detached_count();
        if detached > 0 {
            bail!(
                "window {id}: {detached} native node(s) are detached from the root (leaked by the renderer)"
            );
        }
    }
    println!("OK: React state -> batched ops -> scene tree -> Taffy layout round trip works");
    Ok(())
}

/// Hides the dots row with `display: "none"` and shows it again: hidden, it must have
/// no rect and give its space back to the card; shown, it must get both back.
fn toggle_dots(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    windows: &mut Windows,
    mut offscreen: Option<&mut Offscreen>,
) -> anyhow::Result<()> {
    let height = |windows: &Windows, test_id: &str| {
        let tree = main(windows);
        find_by_test_id(tree, test_id)
            .and_then(|id| tree.layout_rect(id))
            .map(|r| r.height)
    };
    let toggle = find_by_test_id(main(windows), "button:toggle-dots")
        .context("no node with testID=\"button:toggle-dots\"")?;
    let card_shown = height(windows, "card").context("the card has no layout")?;
    if height(windows, "dots").is_none() {
        bail!("the dots row has no layout before it is hidden");
    }

    click(runtime, MAIN_WINDOW_ID, main(windows), toggle)?;
    settle(tokio, runtime, windows)?;
    let card_hidden = height(windows, "card").context("the card has no layout")?;
    println!("dots hidden: card height {card_shown} -> {card_hidden}");
    if height(windows, "dots").is_some() {
        bail!("the dots row still has a rect after display: none");
    }
    if card_hidden >= card_shown {
        bail!("hiding the dots row did not give its space back ({card_shown} -> {card_hidden})");
    }
    snapshot(
        offscreen.as_deref_mut(),
        main_mut(windows)?,
        "2-dots-hidden",
    )?;

    click(runtime, MAIN_WINDOW_ID, main(windows), toggle)?;
    settle(tokio, runtime, windows)?;
    let card_again = height(windows, "card").context("the card has no layout")?;
    println!("dots shown again: card height {card_again}");
    if height(windows, "dots").is_none() || card_again != card_shown {
        bail!("showing the dots row again did not restore its layout");
    }
    snapshot(offscreen, main_mut(windows)?, "3-dots-shown")?;
    Ok(())
}

/// Scrolls the demo's list with one wheel line, then back with its "Top" button
/// (`scrollTo`), checking each offset and that `onScroll` reported it to React.
fn scroll_list(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    windows: &mut Windows,
    offscreen: Option<&mut Offscreen>,
) -> anyhow::Result<()> {
    let tree = main(windows);
    let list =
        find_by_test_id(tree, "scroll-list").context("no node with testID=\"scroll-list\"")?;
    let rect = tree
        .layout_rect(list)
        .context("the scroll list has no layout")?;
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);

    let window = windows
        .get_mut(&MAIN_WINDOW_ID)
        .context("the main window is gone")?;
    if window.tree.scroll_by(x, y, 0.0, LINE_HEIGHT) != Some(list) {
        bail!("a wheel line over the list did not scroll it");
    }
    window.tree.compute_layout(window.viewport)?;
    dispatch_layout_events(runtime, windows, Some((x, y)))?;
    settle(tokio, runtime, windows)?;
    let tree = main(windows);
    let label = text_of(tree, "scroll-offset");
    println!(
        "wheel over the list: offset {:?}, label {label:?}",
        tree.scroll_offset(list)
    );
    if tree.scroll_offset(list) != Some((0.0, LINE_HEIGHT)) || label != "Scrolled: 40 px" {
        bail!("wheel scrolling did not reach the list and its onScroll handler");
    }
    snapshot(offscreen, main_mut(windows)?, "4-list-scrolled")?;

    let tree = main(windows);
    let top = find_by_test_id(tree, "button:Top").context("no node with testID=\"button:Top\"")?;
    click(runtime, MAIN_WINDOW_ID, tree, top)?;
    settle(tokio, runtime, windows)?;
    let tree = main(windows);
    let label = text_of(tree, "scroll-offset");
    println!(
        "scrollTo top: offset {:?}, label {label:?}",
        tree.scroll_offset(list)
    );
    if tree.scroll_offset(list) != Some((0.0, 0.0)) || label != "Scrolled: 0 px" {
        bail!("scrollTo did not reach the list, or its scroll event did not reach React");
    }
    Ok(())
}

/// Paints `tree` as a window at [`PNG_SCALE`] would, fails if the frame's estimate does
/// not fit the GPU bump buffers (the demo must never warn), and writes it to
/// `<dir>/<name>.png` when rendering PNGs.
fn snapshot(
    offscreen: Option<&mut Offscreen>,
    tree: &mut SceneTree,
    name: &str,
) -> anyhow::Result<()> {
    let mut scene = Scene::new();
    tree.paint(&mut scene, PNG_SCALE);
    let (estimate, capacity) = (Work::estimate(&scene, PNG_SCALE), Work::capacity());
    println!("{name}: estimated {estimate:?}, capacity {capacity:?}");
    if !estimate.fits(capacity) {
        bail!("frame {name:?} may not fit the GPU bump buffers: {estimate:?} > {capacity:?}");
    }
    if let Some(offscreen) = offscreen {
        offscreen.write(&scene, name)?;
    }
    Ok(())
}

/// The text of the paragraph with `test_id` (its raw text children, concatenated).
fn text_of(tree: &SceneTree, test_id: &str) -> String {
    let Some(node) = find_by_test_id(tree, test_id).and_then(|id| tree.node(id)) else {
        return String::new();
    };
    node.children
        .iter()
        .filter_map(|c| tree.node(*c)?.text.clone())
        .collect()
}

fn main(windows: &Windows) -> &SceneTree {
    &windows[&MAIN_WINDOW_ID].tree
}

/// The main window's tree, mutably (painting updates its cache).
fn main_mut(windows: &mut Windows) -> anyhow::Result<&mut SceneTree> {
    windows
        .get_mut(&MAIN_WINDOW_ID)
        .map(|w| &mut w.tree)
        .context("the main window is gone")
}

/// Pumps JS until idle, applies every batch and window request in order, lays out,
/// and delivers the `scroll` events layout caused, until nothing is left to do.
fn settle(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    windows: &mut Windows,
) -> anyhow::Result<()> {
    loop {
        pump(tokio, runtime, windows)?;
        if !dispatch_layout_events(runtime, windows, None)? {
            return Ok(());
        }
    }
}

/// Sends the pending `scroll` and `selectionChange` events of every window (see
/// [`scroll_events`] and [`selection_events`]). Returns whether any was sent.
fn dispatch_layout_events(
    runtime: &mut UiRuntime,
    windows: &mut Windows,
    pointer: Option<(f32, f32)>,
) -> anyhow::Result<bool> {
    let mut sent = false;
    for (&id, window) in windows.iter_mut() {
        let mut events = scroll_events(id, &mut window.tree, pointer);
        events.extend(selection_events(id, &mut window.tree, pointer));
        for event in events {
            runtime.dispatch_event(&event)?;
            sent = true;
        }
    }
    Ok(sent)
}

/// One round of [`settle`]: JS until idle, then its messages, then layout.
fn pump(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    windows: &mut Windows,
) -> anyhow::Result<()> {
    tokio.block_on(std::future::poll_fn(|cx| match runtime.tick(cx) {
        Ok(JsLoopState::Idle) => Poll::Ready(Ok(())),
        Ok(JsLoopState::Busy) => Poll::Pending,
        Err(e) => Poll::Ready(Err(e)),
    }))?;
    for message in runtime.messages().drain() {
        match message {
            HostMessage::Batch { window, batch } => {
                let Some(target) = windows.get_mut(&window) else {
                    tracing::warn!("ignoring a batch for unknown window {window}");
                    continue;
                };
                let errors = target.tree.apply_batch(&batch);
                if !errors.is_empty() {
                    bail!("invalid UI batch for window {window}: {errors:?}");
                }
            }
            HostMessage::OpenWindow { id, options } => {
                if let Entry::Vacant(slot) = windows.trees.entry(id) {
                    println!("opened window {id}: {options:?}");
                    slot.insert(VirtualWindow::new(&options, &windows.fonts));
                } else {
                    tracing::warn!("ignoring a second open request for window {id}");
                }
            }
            HostMessage::RegisterFont { face } => {
                let family = face.family.clone();
                let trees = windows.trees.values_mut().map(|w| &mut w.tree);
                if windows.fonts.register(face, trees) {
                    println!("loaded font {family:?}");
                }
            }
            HostMessage::CloseWindow { id } => {
                if id != MAIN_WINDOW_ID && windows.remove(&id).is_some() {
                    println!("closed window {id}");
                }
            }
        }
    }
    for window in windows.values_mut() {
        window.tree.compute_layout(window.viewport)?;
    }
    Ok(())
}

/// Drags across the selectable count of the details window with simulated pointer
/// input, and checks that the engine holds the selection and JS received it.
fn select_details_count(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    windows: &mut Windows,
    id: WindowId,
) -> anyhow::Result<()> {
    let window = windows.get_mut(&id).context("the details window is gone")?;
    let tree = &mut window.tree;
    let count = find_by_test_id(tree, "details-count").context("no details count")?;
    let content = tree
        .content_rect(count)
        .context("the count is not laid out")?;
    let y = content.y + content.height / 2.0;
    let now = Instant::now();
    let mut input = PointerInput::default();
    let mut events = input.moved(id, tree, content.x + 1.0, y);
    events.extend(input.button(id, tree, true, PointerButton::Primary, now));
    events.extend(input.moved(id, tree, content.x + content.width + 20.0, y));
    events.extend(input.button(id, tree, false, PointerButton::Primary, now));
    let (root, start, end) = tree
        .selection()
        .context("dragging across the details count selected nothing")?;
    if root != count || start == end {
        bail!("unexpected selection after dragging across the count: #{root} {start}..{end}");
    }
    if !events.iter().any(|e| e.kind == EventKind::SelectionChange) {
        bail!("the details count announced onSelectionChange but got no selectionChange");
    }
    for event in &events {
        runtime.dispatch_event(event)?;
    }
    println!("selected details count #{root}: {start}..{end}");
    settle(tokio, runtime, windows)
}

/// Simulates a primary click at the center of `node`, going through hit-testing.
fn click(
    runtime: &mut UiRuntime,
    window: WindowId,
    tree: &SceneTree,
    node: NodeId,
) -> anyhow::Result<()> {
    let rect = tree.layout_rect(node).context("node has no layout")?;
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let target = tree
        .hit_test(x, y, EventKind::Click)
        .context("hit-test found no click target")?;
    runtime.dispatch_event(&UiEvent {
        window,
        target,
        kind: EventKind::Click,
        x,
        y,
        button: Some(PointerButton::Primary),
        scroll_x: None,
        scroll_y: None,
        selection_start: None,
        selection_end: None,
    })
}

fn find_by_test_id(tree: &SceneTree, test_id: &str) -> Option<NodeId> {
    let mut found = None;
    tree.walk(|node, _| {
        if found.is_none() && node.props.test_id.as_deref() == Some(test_id) {
            found = Some(node.id);
        }
    });
    found
}
