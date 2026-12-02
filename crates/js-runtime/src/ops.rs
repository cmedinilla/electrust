//! The `electrust_ui` deno_core extension.

use core_protocol::UiBatch;
use deno_core::{OpState, op2};

use crate::BatchQueue;

/// Receives every mutation of one React commit in a single V8 → Rust crossing.
///
/// Called from JS as `Deno.core.ops.op_commit_ui_batch(mutations)`.
// TODO(perf): replace serde_v8 with a packed `Uint32Array` + string table once the
// command set stabilises (see ARCHITECTURE.md, "Bridge encoding").
#[op2]
fn op_commit_ui_batch(state: &mut OpState, #[serde] batch: UiBatch) {
    if batch.is_empty() {
        return;
    }
    state.borrow::<BatchQueue>().push(batch);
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
    ops = [op_commit_ui_batch, op_electrust_log],
    esm_entry_point = "ext:electrust_ui/bootstrap.js",
    esm = [dir "src/js", "bootstrap.js"],
    options = { batches: BatchQueue },
    state = |state, options| {
        state.put(options.batches);
    },
    docs = "Electrust UI bridge: batched scene mutations from React and native event dispatch."
);
