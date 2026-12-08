/**
 * The only module that touches the native runtime globals. Everything else in the
 * renderer is plain TypeScript and can be unit-tested with a fake bridge.
 */
import type {
  FontFace,
  UiCommand,
  UiEvent,
  WindowEvent,
  WindowId,
  WindowOptions,
} from "./protocol.ts";

declare global {
  // Provided by deno_core + the `electrust_ui` extension (crates/js-runtime).
  var Deno: {
    core: {
      ops: {
        op_commit_ui_batch(window: WindowId, batch: UiCommand[]): void;
        op_open_window(id: WindowId, options: WindowOptions): void;
        op_close_window(id: WindowId): void;
        op_register_font(face: FontFace): void;
      };
    };
  };
  var __electrust: {
    readonly version: string;
    onEvent(listener: (event: UiEvent) => void): () => void;
    onWindowEvent(listener: (event: WindowEvent) => void): () => void;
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
  /** Sends one commit's commands to `window`: a single V8 -> Rust crossing. */
  commit(window: WindowId, batch: UiCommand[]): void;
  /** Asks the native side to open window `id` (queued before its first batch). */
  openWindow(id: WindowId, options: WindowOptions): void;
  closeWindow(id: WindowId): void;
  /** Registers an app-wide font file (queued in order with commits). Throws if invalid. */
  registerFont(face: FontFace): void;
  onEvent(listener: (event: UiEvent) => void): () => void;
  onWindowEvent(listener: (event: WindowEvent) => void): () => void;
}

/** Bridge to the embedded Rust runtime. */
export const nativeBridge: NativeBridge = {
  commit(window, batch) {
    Deno.core.ops.op_commit_ui_batch(window, batch);
  },
  openWindow(id, options) {
    Deno.core.ops.op_open_window(id, options);
  },
  closeWindow(id) {
    Deno.core.ops.op_close_window(id);
  },
  registerFont(face) {
    Deno.core.ops.op_register_font(face);
  },
  onEvent(listener) {
    return globalThis.__electrust.onEvent(listener);
  },
  onWindowEvent(listener) {
    return globalThis.__electrust.onWindowEvent(listener);
  },
};
