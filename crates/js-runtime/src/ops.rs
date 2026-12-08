//! The `electrust_ui` deno_core extension.

use core_protocol::{FontFace, UiBatch, WindowId, WindowOptions};
use deno_core::{OpState, op2};

use crate::{HostMessage, HostQueue};

/// Receives every mutation of one React commit, for one window, in a single V8 → Rust
/// crossing.
///
/// Called from JS as `Deno.core.ops.op_commit_ui_batch(window, mutations)`.
// TODO(perf): replace serde_v8 with a packed `Uint32Array` + string table once the
// command set stabilises (see ARCHITECTURE.md, "Bridge encoding").
#[op2]
fn op_commit_ui_batch(state: &mut OpState, #[smi] window: WindowId, #[serde] batch: UiBatch) {
    if batch.is_empty() {
        return;
    }
    state
        .borrow::<HostQueue>()
        .push(HostMessage::Batch { window, batch });
}

/// Asks the host to open window `id`. Queued in order with batches, so the window's
/// scene tree exists before its first batch is applied. Bad options throw in JS.
#[op2]
fn op_open_window(state: &mut OpState, #[smi] id: WindowId, #[serde] options: WindowOptions) {
    state
        .borrow::<HostQueue>()
        .push(HostMessage::OpenWindow { id, options });
}

/// Asks the host to close window `id` (JS unmounted its root).
#[op2(fast)]
fn op_close_window(state: &mut OpState, #[smi] id: WindowId) {
    state
        .borrow::<HostQueue>()
        .push(HostMessage::CloseWindow { id });
}

/// Asks the host to load a font file shipped with the app, for every window. Queued in
/// order with batches, so fonts registered before the first render are used by the first
/// layout. Bad descriptors throw in JS.
#[op2]
fn op_register_font(state: &mut OpState, #[serde] face: FontFace) {
    state
        .borrow::<HostQueue>()
        .push(HostMessage::RegisterFont { face });
}

/// Console sink: 0 = debug, 1 = info/log, 2 = warn, 3 = error.
#[op2(fast)]
fn op_electrust_log(#[smi] level: u8, #[string] message: &str) {
    match level {
        0 => tracing::debug!(target: "js", "{message}"),
        2 => tracing::warn!(target: "js", "{message}"),
        3 => tracing::error!(target: "js", "{message}"),
        _ => tracing::info!(target: "js", "{message}"),
    }
}

deno_core::extension!(
    electrust_ui,
    ops = [
        op_commit_ui_batch,
        op_open_window,
        op_close_window,
        op_register_font,
        op_electrust_log
    ],
    esm_entry_point = "ext:electrust_ui/bootstrap.js",
    esm = [dir "src/js", "bootstrap.js"],
    options = { queue: HostQueue },
    state = |state, options| {
        state.put(options.queue);
    },
    docs = "Electrust UI bridge: batched scene mutations from React and native event dispatch."
);
