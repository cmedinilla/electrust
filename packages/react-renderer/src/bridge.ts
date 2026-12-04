/**
 * The only module that touches the native runtime globals. Everything else in the
 * renderer is plain TypeScript and can be unit-tested with a fake bridge.
 */
import type { UiCommand, UiEvent } from "./protocol.ts";

declare global {
  // Provided by deno_core + the `electrust_ui` extension (crates/js-runtime).
  var Deno: {
    core: {
      ops: {
        op_commit_ui_batch(batch: UiCommand[]): void;
      };
    };
  };
  var __electrust: {
    readonly version: string;
    onEvent(listener: (event: UiEvent) => void): () => void;
  };
  // Minimal timer/console surface installed by the runtime bootstrap.
  function setTimeout(cb: (...args: unknown[]) => void, ms?: number, ...args: unknown[]): unknown;
  function clearTimeout(handle: unknown): void;
  function queueMicrotask(cb: () => void): void;
  var performance: { now(): number };
  // An interface (not an inline type) so it merges with Node's `Console` when the
  // renderer tests type-check `src/` with Node types.
  interface Console {
    log(...args: unknown[]): void;
    info(...args: unknown[]): void;
    warn(...args: unknown[]): void;
    error(...args: unknown[]): void;
    debug(...args: unknown[]): void;
  }
  var console: Console;
}

export interface NativeBridge {
  commit(batch: UiCommand[]): void;
  onEvent(listener: (event: UiEvent) => void): () => void;
}

/** Bridge to the embedded Rust runtime. */
export const nativeBridge: NativeBridge = {
  commit(batch) {
    Deno.core.ops.op_commit_ui_batch(batch);
  },
  onEvent(listener) {
    return globalThis.__electrust.onEvent(listener);
  },
};
