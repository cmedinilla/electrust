//! `electrust --headless`: runs the full JS -> scene tree -> layout -> hit-test loop
//! without a window or GPU, with one virtual tree per window the app opens. Used as a
//! smoke test (CI) and for debugging batches.
//!
//! With `--render-png <dir>` it also renders the initial frame and the frame after the
//! clicks, with the dots row hidden and shown again, to PNG files through the real
//! Vello/WGPU path (this one needs a GPU).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::Path;
use std::task::Poll;

use anyhow::{Context, bail};
use core_protocol::{
    EventKind, MAIN_WINDOW_ID, NodeId, PointerButton, UiEvent, WindowId, WindowOptions,
};
use js_runtime::{HostMessage, JsLoopState, UiRuntime};
use ui_engine::{SceneTree, Viewport};

use crate::offscreen::Offscreen;

/// Device pixel ratio of the PNG frames, so text is checked at Retina density.
const PNG_SCALE: f64 = 2.0;

/// A window without a native window: its tree, laid out at the requested size.
struct VirtualWindow {
    tree: SceneTree,
    viewport: Viewport,
}

impl VirtualWindow {
    fn new(options: &WindowOptions) -> Self {
        Self {
            tree: SceneTree::new(),
            viewport: Viewport {
                width: options.width,
                height: options.height,
            },
        }
    }
}

type Windows = BTreeMap<WindowId, VirtualWindow>;

pub fn run(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    render_png: Option<&Path>,
) -> anyhow::Result<()> {
    let mut windows = Windows::from([(
        MAIN_WINDOW_ID,
        VirtualWindow::new(&WindowOptions::default()),
    )]);
    let main_viewport = windows[&MAIN_WINDOW_ID].viewport;
    let mut offscreen = render_png
        .map(|dir| Offscreen::new(dir, main_viewport, PNG_SCALE))
        .transpose()?;
    settle(tokio, runtime, &mut windows)?;
    println!("== initial render ==\n{}", main(&windows).debug_dump());
    if let Some(offscreen) = &mut offscreen {
        offscreen.write(main(&windows), "0-initial")?;
    }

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
    if let Some(offscreen) = &mut offscreen {
        offscreen.write(main(&windows), "1-after-3-clicks")?;
    }

    let tree = main(&windows);
    let width = find_by_test_id(tree, "progress-fill")
        .and_then(|id| tree.layout_rect(id))
        .map_or(0.0, |r| r.width);
    if width <= 0.0 {
        bail!("state update did not reach the scene tree (progress bar width is 0)");
    }
    toggle_dots(tokio, runtime, &mut windows, offscreen.as_mut())?;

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

    for (id, window) in &windows {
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
    if let Some(offscreen) = offscreen.as_deref_mut() {
        offscreen.write(main(windows), "2-dots-hidden")?;
    }

    click(runtime, MAIN_WINDOW_ID, main(windows), toggle)?;
    settle(tokio, runtime, windows)?;
    let card_again = height(windows, "card").context("the card has no layout")?;
    println!("dots shown again: card height {card_again}");
    if height(windows, "dots").is_none() || card_again != card_shown {
        bail!("showing the dots row again did not restore its layout");
    }
    if let Some(offscreen) = offscreen {
        offscreen.write(main(windows), "3-dots-shown")?;
    }
    Ok(())
}

fn main(windows: &Windows) -> &SceneTree {
    &windows[&MAIN_WINDOW_ID].tree
}

/// Pumps JS until idle and applies every batch and window request, in order.
fn settle(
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
                if let Entry::Vacant(slot) = windows.entry(id) {
                    println!("opened window {id}: {options:?}");
                    slot.insert(VirtualWindow::new(&options));
                } else {
                    tracing::warn!("ignoring a second open request for window {id}");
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
