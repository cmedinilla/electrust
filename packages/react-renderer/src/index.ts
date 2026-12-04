/**
 * @electrust/react-renderer
 *
 * Public API:
 * ```tsx
 * import { createRoot } from "@electrust/react-renderer";
 * createRoot().render(<App />);
 * ```
 */
import type { ReactNode } from "react";
import Reconciler from "react-reconciler";
import { ConcurrentRoot, DiscreteEventPriority } from "react-reconciler/constants.js";

import { type NativeBridge, nativeBridge } from "./bridge.ts";
import { type Container, HANDLER_PROP, hostConfig, setActiveContainer } from "./host-config.ts";
import type { UiEvent } from "./protocol.ts";
import { ROOT_NODE_ID } from "./protocol.ts";

export type * from "./protocol.ts";
export type { BoxProps, TextProps, ElectrustEventHandler } from "./jsx.ts";
export type { NativeBridge } from "./bridge.ts";

const reconciler = Reconciler(hostConfig);

export interface Root {
  render(element: ReactNode): void;
  unmount(): void;
}

export interface CreateRootOptions {
  /** Override the native bridge (tests, headless rendering). */
  bridge?: NativeBridge;
  onUncaughtError?: (error: unknown) => void;
}

function reportError(kind: string) {
  return (error: unknown) => console.error(`[electrust] ${kind}:`, error);
}

/** Creates the (single) root bound to the native window. */
export function createRoot(options: CreateRootOptions = {}): Root {
  const bridge = options.bridge ?? nativeBridge;
  const container: Container = {
    id: ROOT_NODE_ID,
    bridge,
    pending: [],
    instances: new Map(),
    created: [],
  };
  setActiveContainer(container);

  const fiberRoot = reconciler.createContainer(
    container,
    ConcurrentRoot,
    null,
    false,
    null,
    "electrust",
    options.onUncaughtError ?? reportError("uncaught error"),
    reportError("caught error"),
    reportError("recoverable error"),
    () => {},
    null,
  );

  // Native events arrive already hit-tested; route them to the target's handler.
  // DOM-like bubbling is TASKS.md Phase 4.
  const unsubscribe = bridge.onEvent((event: UiEvent) => {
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

  return {
    render(element) {
      reconciler.updateContainer(element, fiberRoot, null, null);
    },
    unmount() {
      unsubscribe();
      reconciler.updateContainer(null, fiberRoot, null, null);
    },
  };
}
