//! `electrust --headless`: runs the full JS -> scene tree -> layout -> hit-test loop
//! without a window or GPU. Used as a smoke test (CI) and for debugging batches.

use std::task::Poll;

use anyhow::{Context, bail};
use core_protocol::{EventKind, NodeId, PointerButton, UiEvent};
use js_runtime::{JsLoopState, UiRuntime};
use ui_engine::{SceneTree, Viewport};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};

pub fn run(tokio: &tokio::runtime::Runtime, runtime: &mut UiRuntime) -> anyhow::Result<()> {
    let mut tree = SceneTree::new();
    settle(tokio, runtime, &mut tree)?;
    println!("== initial render ==\n{}", tree.debug_dump());

    let target = find_by_test_id(&tree, "button:Increment")
        .context("no node with testID=\"button:Increment\" (is this the demo app?)")?;
    for i in 1..=3 {
        click(runtime, &tree, target)?;
        settle(tokio, runtime, &mut tree)?;
        let fill = find_by_test_id(&tree, "progress-fill").and_then(|id| tree.layout_rect(id));
        println!("after click #{i}: progress-fill = {fill:?}");
    }
    println!("== after 3 clicks ==\n{}", tree.debug_dump());

    let width = find_by_test_id(&tree, "progress-fill")
        .and_then(|id| tree.layout_rect(id))
        .map_or(0.0, |r| r.width);
    if width <= 0.0 {
        bail!("state update did not reach the scene tree (progress bar width is 0)");
    }
    println!("OK: React state -> batched ops -> scene tree -> Taffy layout round trip works");
    Ok(())
}

/// Pumps JS until idle and applies every committed batch.
fn settle(
    tokio: &tokio::runtime::Runtime,
    runtime: &mut UiRuntime,
    tree: &mut SceneTree,
) -> anyhow::Result<()> {
    tokio.block_on(std::future::poll_fn(|cx| match runtime.tick(cx) {
        Ok(JsLoopState::Idle) => Poll::Ready(Ok(())),
        Ok(JsLoopState::Busy) => Poll::Pending,
        Err(e) => Poll::Ready(Err(e)),
    }))?;
    for batch in runtime.batches().drain() {
        let errors = tree.apply_batch(&batch);
        if !errors.is_empty() {
            bail!("invalid UI batch: {errors:?}");
        }
    }
    tree.compute_layout(VIEWPORT)?;
    Ok(())
}

/// Simulates a primary click at the center of `node`, going through hit-testing.
fn click(runtime: &mut UiRuntime, tree: &SceneTree, node: NodeId) -> anyhow::Result<()> {
    let rect = tree.layout_rect(node).context("node has no layout")?;
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let target = tree
        .hit_test(x, y, EventKind::Click)
        .context("hit-test found no click target")?;
    runtime.dispatch_event(&UiEvent {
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
