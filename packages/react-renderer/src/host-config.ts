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
 * commit. React does not tell the host config when it throws a render away, so every
 * instance tracks its parent: at `resetAfterCommit`, an instance created since the
 * previous commit that cannot reach the container belongs to a discarded render, and
 * its commands are dropped before the batch crosses the bridge.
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

/** What an instance can be attached to. */
type ParentInstance = Instance | Container;

export interface Instance {
  readonly id: NodeId;
  readonly kind: NodeKind;
  props: Props;
  /** Attachment as seen by the host config; `null` until appended or after removal. */
  parent: ParentInstance | null;
}
export interface TextInstance {
  readonly id: NodeId;
  readonly kind: "rawText";
  text: string;
  parent: ParentInstance | null;
}
export interface Container {
  readonly id: typeof ROOT_NODE_ID;
  readonly bridge: NativeBridge;
  /** Mutations accumulated during the current render + commit. */
  pending: UiCommand[];
  /** Live instances by id, used to route native events to their handlers. */
  readonly instances: Map<NodeId, Instance>;
  /** Instances created since the previous commit: the candidates for discarding. */
  created: Array<Instance | TextInstance>;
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

function attach(child: Instance | TextInstance, parent: ParentInstance): void {
  child.parent = parent;
}

function isAttached(node: Instance | TextInstance, c: Container): boolean {
  let parent = node.parent;
  while (parent !== null && parent !== c) parent = (parent as Instance).parent;
  return parent === c;
}

/** Node ids a command refers to. */
function commandIds(cmd: UiCommand): NodeId[] {
  switch (cmd.op) {
    case "createNode":
    case "updateProps":
    case "setText":
      return [cmd.id];
    case "appendChild":
    case "removeChild":
      return [cmd.parent, cmd.child];
    case "insertBefore":
      return [cmd.parent, cmd.child, cmd.before];
  }
}

/**
 * Drops the work of discarded renders from `c.pending`: instances created since the
 * previous commit that cannot reach the container. Returns the commands to send.
 */
function withoutDiscardedWork(c: Container): UiCommand[] {
  const orphans = new Set<NodeId>();
  for (const node of c.created) {
    if (!isAttached(node, c)) orphans.add(node.id);
  }
  c.created = [];
  if (orphans.size === 0) return c.pending;
  for (const id of orphans) c.instances.delete(id);
  return c.pending.filter((cmd) => {
    const ids = commandIds(cmd);
    const discarded = ids.filter((id) => orphans.has(id)).length;
    if (discarded > 0 && discarded < ids.length) {
      // Live and discarded nodes in one command: the rule above is wrong somewhere.
      // Keep it so the native side reports the inconsistency instead of hiding it.
      console.error("[electrust] command mixes discarded and live nodes:", cmd);
    }
    return discarded < ids.length;
  });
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
    const instance: Instance = { id: nextId++, kind: type, props, parent: null };
    container().instances.set(instance.id, instance);
    container().created.push(instance);
    enqueue({ op: "createNode", id: instance.id, kind: type, props: toWireProps(props) });
    return instance;
  },
  createTextInstance(text, _root, hostContext) {
    if (!hostContext.insideText) {
      console.warn(`[electrust] text "${text}" must be wrapped in <text>`);
    }
    const instance: TextInstance = { id: nextId++, kind: "rawText", text, parent: null };
    container().created.push(instance);
    enqueue({ op: "createNode", id: instance.id, kind: "rawText" });
    enqueue({ op: "setText", id: instance.id, text });
    return instance;
  },
  appendInitialChild(parent, child) {
    attach(child, parent);
    enqueue({ op: "appendChild", parent: parent.id, child: child.id });
  },
  finalizeInitialChildren: () => false,
  shouldSetTextContent: () => false,

  // ---- Commit phase -------------------------------------------------------------
  prepareForCommit: () => null,
  resetAfterCommit(c) {
    const batch = withoutDiscardedWork(c);
    c.pending = [];
    if (batch.length === 0) return;
    c.bridge.commit(batch);
  },
  preparePortalMount: () => {},

  appendChild(parent, child) {
    attach(child, parent);
    enqueue({ op: "appendChild", parent: parent.id, child: child.id });
  },
  appendChildToContainer(c, child) {
    attach(child, c);
    enqueue({ op: "appendChild", parent: c.id, child: child.id });
  },
  insertBefore(parent, child, before) {
    attach(child, parent);
    enqueue({ op: "insertBefore", parent: parent.id, child: child.id, before: before.id });
  },
  insertInContainerBefore(c, child, before) {
    attach(child, c);
    enqueue({ op: "insertBefore", parent: c.id, child: child.id, before: before.id });
  },
  removeChild(parent, child) {
    child.parent = null;
    enqueue({ op: "removeChild", parent: parent.id, child: child.id });
  },
  removeChildFromContainer(c, child) {
    child.parent = null;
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
