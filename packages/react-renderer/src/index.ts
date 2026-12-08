/**
 * @electrust/react-renderer
 *
 * Public API:
 * ```tsx
 * import { createRoot } from "@electrust/react-renderer";
 * createRoot().render(<App />);                                    // main window
 * createRoot({ window: { title: "Details" } }).render(<Details />); // a new window
 * scrollTo(listRef.current, { y: 0 });                             // imperative scrolling
 * setSelection(textRef.current, { start: 0, end: 5 });              // imperative selection
 * registerFont({ family: "Inter", src: "fonts/Inter.ttf" });       // a bundled font
 * ```
 */
import type { ReactNode } from "react";
import Reconciler from "react-reconciler";
import { ConcurrentRoot } from "react-reconciler/constants.js";

import { type NativeBridge, nativeBridge } from "./bridge.ts";
import { type Container, HANDLER_PROP, hostConfig } from "./host-config.ts";

export {
  scrollTo,
  setSelection,
  type ScrollToOptions,
  type SelectionRange,
} from "./host-config.ts";
import type { FontFace, UiEvent, WindowEvent, WindowId, WindowOptions } from "./protocol.ts";
import { MAIN_WINDOW_ID, ROOT_NODE_ID } from "./protocol.ts";

export type * from "./protocol.ts";
export type { BoxProps, TextProps, ElectrustEventHandler } from "./jsx.ts";
export type { NativeBridge } from "./bridge.ts";

const reconciler = Reconciler(hostConfig);

export interface RegisterFontOptions {
  /** Override the native bridge (tests). */
  bridge?: NativeBridge;
}

/**
 * Registers a font file shipped next to the bundle, for every window. Call it before
 * `createRoot().render(...)` so the first layout already uses it. `face.src` is relative
 * to the bundle's directory. An invalid descriptor throws; a file that cannot be loaded
 * is logged natively and text falls back to other fonts.
 */
export function registerFont(face: FontFace, options: RegisterFontOptions = {}): void {
  (options.bridge ?? nativeBridge).registerFont(face);
}

export interface Root {
  render(element: ReactNode): void;
  /** Unmounts the tree. A root that opened its own window also closes that window. */
  unmount(): void;
}

export interface CreateRootOptions {
  /** Open a new native window for this root. Omit it to render into the main window. */
  window?: WindowOptions;
  /** Override the native bridge (tests, headless rendering). */
  bridge?: NativeBridge;
  onUncaughtError?: (error: unknown) => void;
}

function reportError(kind: string) {
  return (error: unknown) => console.error(`[electrust] ${kind}:`, error);
}

// JS allocates window ids, so `createRoot` stays synchronous; 0 is the main window.
let nextWindowId: WindowId = MAIN_WINDOW_ID + 1;
// Bridges whose main window already has a root: one root per window.
const mainRootTaken = new WeakSet<NativeBridge>();

/** Creates a root bound to the main window, or to a new window (`options.window`). */
export function createRoot(options: CreateRootOptions = {}): Root {
  const bridge = options.bridge ?? nativeBridge;
  let window: WindowId = MAIN_WINDOW_ID;
  if (options.window) {
    window = nextWindowId++;
    // Queued before any batch for this window, so its native tree exists in time.
    bridge.openWindow(window, options.window);
  } else if (mainRootTaken.has(bridge)) {
    throw new Error("[electrust] the main window already has a root");
  } else {
    mainRootTaken.add(bridge);
  }

  const container: Container = {
    id: ROOT_NODE_ID,
    window,
    bridge,
    closed: false,
    pending: [],
    instances: new Map(),
    created: [],
    pendingImperative: [],
    imperativeFlushScheduled: false,
  };

  const fiberRoot = reconciler.createContainer(
    container,
    ConcurrentRoot,
    null,
    false,
    null,
    `electrust-${window}`,
    options.onUncaughtError ?? reportError("uncaught error"),
    reportError("caught error"),
    reportError("recoverable error"),
    () => {},
    null,
  );

  // Native events arrive already hit-tested; route the ones for this window to the
  // target's handler. DOM-like bubbling is TASKS.md Phase 4.
  const unsubscribeEvents = bridge.onEvent((event: UiEvent) => {
    if (event.window !== window) return;
    const instance = container.instances.get(event.target);
    const handler = instance?.props[HANDLER_PROP[event.kind]];
    if (typeof handler !== "function") return;
    // Discrete priority => React commits synchronously before we return to Rust,
    // so the resulting batch is ready in the same winit iteration.
    reconciler.discreteUpdates(
      (h: (e: UiEvent) => void, e: UiEvent) => h(e),
      handler as (e: UiEvent) => void,
      event,
      undefined,
      undefined,
    );
    reconciler.flushSyncWork();
  });

  // The user closed this root's window natively: unmount without talking back.
  const unsubscribeWindow = bridge.onWindowEvent((event: WindowEvent) => {
    if (event.window === window && event.kind === "closed") teardown(false);
  });

  function teardown(closeNatively: boolean) {
    if (container.closed) return;
    unsubscribeEvents();
    unsubscribeWindow();
    if (window === MAIN_WINDOW_ID) {
      // The main window stays open: its unmount commit removes the tree natively.
      mainRootTaken.delete(bridge);
    } else {
      // The window goes away with its tree: the unmount commit is dropped.
      container.closed = true;
    }
    reconciler.updateContainer(null, fiberRoot, null, null);
    if (closeNatively && window !== MAIN_WINDOW_ID) bridge.closeWindow(window);
  }

  return {
    render(element) {
      if (container.closed) return;
      reconciler.updateContainer(element, fiberRoot, null, null);
    },
    unmount() {
      teardown(true);
    },
  };
}
