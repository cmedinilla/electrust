/**
 * react-reconciler HostConfig for Electrust (mutation mode).
 *
 * Design: the reconciler never talks to Rust per node. Every host mutation is
 * appended to `pending` and the whole list is flushed in ONE op call from
 * `resetAfterCommit`, so a commit costs a single V8 -> Rust crossing regardless of
 * how many nodes changed.
 *
 * Render-phase work (`createInstance`, `appendInitialChild`, ...) also enqueues
 * commands: those instances only become visible when attached to the root during the
 * commit, and React guarantees the render phase of a committed tree precedes its
 * commit. Instances from discarded renders are leaked natively for now (TASKS.md,
 * Phase 1: "GC of detached nodes").
 */
import { createContext } from "react";
import type { HostConfig } from "react-reconciler";
import { DefaultEventPriority, NoEventPriority } from "react-reconciler/constants.js";

import type { NativeBridge } from "./bridge.ts";
import type { BoxProps } from "./jsx.ts";
import type { EventKind, NodeId, NodeKind, UiCommand, WireProps } from "./protocol.ts";
import { ROOT_NODE_ID } from "./protocol.ts";

export type ElementType = "box" | "text";
export type Props = BoxProps & Record<string, unknown>;

export interface Instance {
  readonly id: NodeId;
  readonly kind: NodeKind;
  props: Props;
}
export interface TextInstance {
  readonly id: NodeId;
  readonly kind: "rawText";
  text: string;
}
export interface Container {
  readonly id: typeof ROOT_NODE_ID;
  readonly bridge: NativeBridge;
  /** Mutations accumulated during the current render + commit. */
  pending: UiCommand[];
  /** Live instances by id, used to route native events to their handlers. */
  readonly instances: Map<NodeId, Instance>;
}
type HostContext = { insideText: boolean };
type TimeoutHandle = unknown;
type NoTimeout = -1;
type TransitionStatus = null;

const EVENT_PROPS: Record<string, EventKind> = {
  onClick: "click",
  onPointerDown: "pointerDown",
  onPointerUp: "pointerUp",
  onPointerEnter: "pointerEnter",
  onPointerLeave: "pointerLeave",
};
export const HANDLER_PROP: Record<EventKind, keyof Props> = {
  click: "onClick",
  pointerDown: "onPointerDown",
  pointerUp: "onPointerUp",
  pointerEnter: "onPointerEnter",
  pointerLeave: "onPointerLeave",
};

/** Strips functions/children and announces registered listeners instead. */
export function toWireProps(props: Props): WireProps {
  const listeners: EventKind[] = [];
  for (const [prop, kind] of Object.entries(EVENT_PROPS)) {
    if (typeof props[prop] === "function") listeners.push(kind);
  }
  const wire: WireProps = { style: props.style ?? {}, listeners };
  if (props.testID !== undefined) wire.testId = props.testID;
  return wire;
}

function shallowEqualStyle(a: Props["style"], b: Props["style"]): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  const ka = Object.keys(a);
  if (ka.length !== Object.keys(b).length) return false;
  return ka.every((k) => (a as Record<string, unknown>)[k] === (b as Record<string, unknown>)[k]);
}

function propsChanged(prev: Props, next: Props): boolean {
  if (!shallowEqualStyle(prev.style, next.style) || prev.testID !== next.testID) return true;
  // Only the *presence* of handlers crosses the bridge.
  return Object.keys(EVENT_PROPS).some(
    (p) => (typeof prev[p] === "function") !== (typeof next[p] === "function"),
  );
}

let nextId: NodeId = ROOT_NODE_ID + 1;
let currentUpdatePriority: number = NoEventPriority;
let activeContainer: Container | null = null;

/** The container currently being rendered (single-root renderer for now). */
function container(): Container {
  if (!activeContainer) throw new Error("[electrust] no active root container");
  return activeContainer;
}
export function setActiveContainer(c: Container): void {
  activeContainer = c;
}

function enqueue(cmd: UiCommand): void {
  container().pending.push(cmd);
}

export const hostConfig: HostConfig<
  ElementType,
  Props,
  Container,
  Instance,
  TextInstance,
  never, // ActivityInstance
  never, // SuspenseInstance
  never, // HydratableInstance
  never, // FormInstance
  Instance | TextInstance, // PublicInstance
  HostContext,
  never, // ChildSet
  TimeoutHandle,
  NoTimeout,
  TransitionStatus,
  null, // SuspendedState
  null, // RendererInspectionConfig
  never, // FormStateMarkerInstance
  never, // HoistableRoot
  never // Resource
> = {
  rendererPackageName: "@electrust/react-renderer",
  rendererVersion: "0.1.0",
  extraDevToolsConfig: null,
  supportsMutation: true,
  supportsPersistence: false,
  supportsHydration: false,
  isPrimaryRenderer: true,
  warnsIfNotActing: false,

  // ---- Scheduling -----------------------------------------------------------
  scheduleTimeout: (fn, delay) => setTimeout(fn, delay),
  cancelTimeout: (handle) => clearTimeout(handle),
  noTimeout: -1,
  supportsMicrotasks: true,
  scheduleMicrotask: (fn) => queueMicrotask(() => void fn()),
  setCurrentUpdatePriority: (p) => {
    currentUpdatePriority = p;
  },
  getCurrentUpdatePriority: () => currentUpdatePriority,
  resolveUpdatePriority: () =>
    currentUpdatePriority !== NoEventPriority ? currentUpdatePriority : DefaultEventPriority,
  trackSchedulerEvent: () => {},
  resolveEventType: () => null,
  resolveEventTimeStamp: () => performance.now(),
  shouldAttemptEagerTransition: () => false,
  requestPostPaintCallback: () => {},

  // ---- Context ----------------------------------------------------------------
  getRootHostContext: () => ({ insideText: false }),
  getChildHostContext: (parent, type) => {
    const insideText = type === "text";
    return parent.insideText === insideText ? parent : { insideText };
  },
  getPublicInstance: (instance) => instance,
  bindToConsole: (methodName, args) =>
    (console as unknown as Record<string, (...a: unknown[]) => void>)[methodName]!.bind(console, ...args),

  // ---- Render phase -------------------------------------------------------------
  createInstance(type, props) {
    const instance: Instance = { id: nextId++, kind: type, props };
    container().instances.set(instance.id, instance);
    enqueue({ op: "createNode", id: instance.id, kind: type, props: toWireProps(props) });
    return instance;
  },
  createTextInstance(text, _root, hostContext) {
    if (!hostContext.insideText) {
      console.warn(`[electrust] text "${text}" must be wrapped in <text>`);
    }
    const instance: TextInstance = { id: nextId++, kind: "rawText", text };
    enqueue({ op: "createNode", id: instance.id, kind: "rawText" });
    enqueue({ op: "setText", id: instance.id, text });
    return instance;
  },
  appendInitialChild(parent, child) {
    enqueue({ op: "appendChild", parent: parent.id, child: child.id });
  },
  finalizeInitialChildren: () => false,
  shouldSetTextContent: () => false,

  // ---- Commit phase -------------------------------------------------------------
  prepareForCommit: () => null,
  resetAfterCommit(c) {
    if (c.pending.length === 0) return;
    const batch = c.pending;
    c.pending = [];
    c.bridge.commit(batch);
  },
  preparePortalMount: () => {},

  appendChild(parent, child) {
    enqueue({ op: "appendChild", parent: parent.id, child: child.id });
  },
  appendChildToContainer(c, child) {
    enqueue({ op: "appendChild", parent: c.id, child: child.id });
  },
  insertBefore(parent, child, before) {
    enqueue({ op: "insertBefore", parent: parent.id, child: child.id, before: before.id });
  },
  insertInContainerBefore(c, child, before) {
    enqueue({ op: "insertBefore", parent: c.id, child: child.id, before: before.id });
  },
  removeChild(parent, child) {
    enqueue({ op: "removeChild", parent: parent.id, child: child.id });
  },
  removeChildFromContainer(c, child) {
    enqueue({ op: "removeChild", parent: c.id, child: child.id });
  },
  commitUpdate(instance, _type, prevProps, nextProps) {
    // Always keep the latest handlers in JS; only cross the bridge if needed.
    instance.props = nextProps;
    if (propsChanged(prevProps, nextProps)) {
      enqueue({ op: "updateProps", id: instance.id, props: toWireProps(nextProps) });
    }
  },
  commitTextUpdate(textInstance, _old, newText) {
    textInstance.text = newText;
    enqueue({ op: "setText", id: textInstance.id, text: newText });
  },
  commitMount: () => {},
  resetTextContent: () => {},
  clearContainer: () => {},
  detachDeletedInstance(instance) {
    container().instances.delete(instance.id);
  },

  // Suspense visibility: approximated via opacity until `display: none` lands.
  hideInstance(instance) {
    enqueue({
      op: "updateProps",
      id: instance.id,
      props: toWireProps({ ...instance.props, style: { ...instance.props.style, opacity: 0 } }),
    });
  },
  unhideInstance(instance, props) {
    enqueue({ op: "updateProps", id: instance.id, props: toWireProps(props) });
  },
  hideTextInstance(t) {
    enqueue({ op: "setText", id: t.id, text: "" });
  },
  unhideTextInstance(t, text) {
    enqueue({ op: "setText", id: t.id, text });
  },

  // ---- Unsupported features (no DOM, no focus/blur scopes yet) -------------------
  getInstanceFromNode: () => null,
  beforeActiveInstanceBlur: () => {},
  afterActiveInstanceBlur: () => {},
  prepareScopeUpdate: () => {},
  getInstanceFromScope: () => null,

  // ---- Suspensey commits (images/fonts): never suspend for now --------------------
  maySuspendCommit: () => false,
  maySuspendCommitOnUpdate: () => false,
  maySuspendCommitInSyncRender: () => false,
  preloadInstance: () => true,
  startSuspendingCommit: () => null,
  suspendInstance: () => {},
  suspendOnActiveViewTransition: () => {},
  waitForCommitToBeReady: () => null,
  getSuspendedCommitReason: () => null,

  // ---- Transitions / forms ----------------------------------------------------------
  NotPendingTransition: null,
  HostTransitionContext: createContext<TransitionStatus>(null),
  resetFormInstance: () => {},
};
