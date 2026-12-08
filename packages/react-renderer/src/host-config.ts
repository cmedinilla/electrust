/**
 * react-reconciler HostConfig for Electrust (mutation mode).
 *
 * Design: the reconciler never talks to Rust per node. Every host mutation is
 * appended to `pending` and the whole list is flushed in ONE op call from
 * `resetAfterCommit`, so a commit costs a single V8 -> Rust crossing regardless of
 * how many nodes changed. `scrollTo` calls made outside a commit are the one exception:
 * they are queued apart and sent together on the next microtask (or with the next
 * commit, after its mutations, if one comes first).
 *
 * Render-phase work (`createInstance`, `appendInitialChild`, ...) also enqueues
 * commands: those instances only become visible when attached to the root during the
 * commit, and React guarantees the render phase of a committed tree precedes its
 * commit. React does not tell the host config when it throws a render away, so every
 * instance tracks its parent: at `resetAfterCommit`, an instance created since the
 * previous commit that cannot reach the container belongs to a discarded render, and
 * its commands are dropped before the batch crosses the bridge.
 *
 * There is no global "current root": React passes the root container to every
 * container method and to `createInstance`, and each instance records its container,
 * so several roots (one per window) never mix commands or instances.
 */
import { createContext } from "react";
import type { HostConfig } from "react-reconciler";
import { DefaultEventPriority, NoEventPriority } from "react-reconciler/constants.js";

import type { NativeBridge } from "./bridge.ts";
import type { BoxProps } from "./jsx.ts";
import type { EventKind, NodeId, NodeKind, UiCommand, WindowId, WireProps } from "./protocol.ts";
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
  /** The root this instance was created for. */
  readonly container: Container;
}
export interface TextInstance {
  readonly id: NodeId;
  readonly kind: "rawText";
  text: string;
  parent: ParentInstance | null;
  readonly container: Container;
}
/** One root: the root node (`0`) of one window. */
export interface Container {
  readonly id: typeof ROOT_NODE_ID;
  readonly window: WindowId;
  readonly bridge: NativeBridge;
  /** The window is gone (or going): commits are dropped instead of sent. */
  closed: boolean;
  /** Mutations accumulated during the current render + commit. */
  pending: UiCommand[];
  /** Live instances by id, used to route native events to their handlers. */
  readonly instances: Map<NodeId, Instance>;
  /** Instances created since the previous commit: the candidates for discarding. */
  created: Array<Instance | TextInstance>;
  /**
   * Imperative commands (`scrollTo`, `setSelection`) in call order, sent after the next
   * commit's mutations or on a microtask.
   */
  pendingImperative: UiCommand[];
  /** A microtask flush of `pendingImperative` is already scheduled. */
  imperativeFlushScheduled: boolean;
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
  onScroll: "scroll",
  onSelectionChange: "selectionChange",
};
export const HANDLER_PROP: Record<EventKind, keyof Props> = {
  click: "onClick",
  pointerDown: "onPointerDown",
  pointerUp: "onPointerUp",
  pointerEnter: "onPointerEnter",
  pointerLeave: "onPointerLeave",
  scroll: "onScroll",
  selectionChange: "onSelectionChange",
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

/**
 * Structural equality for JSON-like values (primitives, arrays, plain objects). Style
 * values never hold functions, so an inline `boxShadow={{...}}` or track array that is
 * the same on every render compares equal and does not resend the props.
 */
function valueEqual(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a);
  if (ka.length !== Object.keys(b).length) return false;
  return ka.every(
    (k) =>
      Object.hasOwn(b, k) &&
      valueEqual((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]),
  );
}

function styleEqual(a: Props["style"], b: Props["style"]): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  return valueEqual(a, b);
}

function propsChanged(prev: Props, next: Props): boolean {
  if (!styleEqual(prev.style, next.style) || prev.testID !== next.testID) return true;
  // Only the *presence* of handlers crosses the bridge.
  return Object.keys(EVENT_PROPS).some(
    (p) => (typeof prev[p] === "function") !== (typeof next[p] === "function"),
  );
}

// One counter for every root, so node ids are unique across windows.
let nextId: NodeId = ROOT_NODE_ID + 1;
let currentUpdatePriority: number = NoEventPriority;

function enqueue(c: Container, cmd: UiCommand): void {
  c.pending.push(cmd);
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
    case "scrollTo":
    case "setSelection":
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

function flushImperative(c: Container): void {
  c.imperativeFlushScheduled = false;
  const batch = c.pendingImperative;
  c.pendingImperative = [];
  if (batch.length === 0 || c.closed) return;
  c.bridge.commit(c.window, batch);
}

/** Options of {@link scrollTo}: logical px; an omitted axis keeps its offset. */
export interface ScrollToOptions {
  x?: number;
  y?: number;
}

/**
 * Scrolls a host instance with `overflow: "scroll"` (for example `ref.current`). The
 * native side clamps the offset to the container's range after its next layout.
 * Instances that are not attached to their root are ignored.
 */
export function scrollTo(instance: unknown, options: ScrollToOptions): void {
  const target = attachedInstance(instance);
  if (!target) return;
  const cmd: UiCommand = { op: "scrollTo", id: target.id };
  if (options.x !== undefined) cmd.x = options.x;
  if (options.y !== undefined) cmd.y = options.y;
  enqueueImperative(target.container, cmd);
}

/** A selection range: UTF-16 offsets into the paragraph text, anchor then focus. */
export interface SelectionRange {
  start: number;
  end: number;
}

/**
 * Selects `range` of the paragraph rooted at a `<text>` host instance (for example
 * `ref.current`), or clears its selection with `null`. Offsets are clamped to the text
 * and snapped to grapheme boundaries natively. No `selectionChange` is sent for it.
 * Instances that are not attached to their root are ignored.
 */
export function setSelection(instance: unknown, range: SelectionRange | null): void {
  const target = attachedInstance(instance);
  if (!target) return;
  const cmd: UiCommand =
    range === null
      ? { op: "setSelection", id: target.id }
      : { op: "setSelection", id: target.id, start: range.start, end: range.end };
  enqueueImperative(target.container, cmd);
}

/** `instance` as a host element attached to its open root, or null. */
function attachedInstance(instance: unknown): (Instance & { container: Container }) | null {
  const target = instance as Instance | null | undefined;
  if (!target || target.kind === "rawText" || !target.container) return null;
  const c = target.container;
  if (c.closed || !isAttached(target, c)) return null;
  return target as Instance & { container: Container };
}

function enqueueImperative(c: Container, cmd: UiCommand): void {
  c.pendingImperative.push(cmd);
  if (!c.imperativeFlushScheduled) {
    c.imperativeFlushScheduled = true;
    queueMicrotask(() => flushImperative(c));
  }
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
  createInstance(type, props, c) {
    const instance: Instance = { id: nextId++, kind: type, props, parent: null, container: c };
    c.instances.set(instance.id, instance);
    c.created.push(instance);
    enqueue(c, { op: "createNode", id: instance.id, kind: type, props: toWireProps(props) });
    return instance;
  },
  createTextInstance(text, c, hostContext) {
    if (!hostContext.insideText) {
      console.warn(`[electrust] text "${text}" must be wrapped in <text>`);
    }
    const instance: TextInstance = {
      id: nextId++,
      kind: "rawText",
      text,
      parent: null,
      container: c,
    };
    c.created.push(instance);
    enqueue(c, { op: "createNode", id: instance.id, kind: "rawText" });
    enqueue(c, { op: "setText", id: instance.id, text });
    return instance;
  },
  appendInitialChild(parent, child) {
    attach(child, parent);
    enqueue(parent.container, { op: "appendChild", parent: parent.id, child: child.id });
  },
  finalizeInitialChildren: () => false,
  shouldSetTextContent: () => false,

  // ---- Commit phase -------------------------------------------------------------
  prepareForCommit: () => null,
  resetAfterCommit(c) {
    // Scrolls go last, so they apply to the content this commit adds.
    const batch = [...withoutDiscardedWork(c), ...c.pendingImperative];
    c.pending = [];
    c.pendingImperative = [];
    // A closed root's window no longer exists natively: its unmount commit is dropped.
    if (batch.length === 0 || c.closed) return;
    c.bridge.commit(c.window, batch);
  },
  preparePortalMount: () => {},

  appendChild(parent, child) {
    attach(child, parent);
    enqueue(parent.container, { op: "appendChild", parent: parent.id, child: child.id });
  },
  appendChildToContainer(c, child) {
    attach(child, c);
    enqueue(c, { op: "appendChild", parent: c.id, child: child.id });
  },
  insertBefore(parent, child, before) {
    attach(child, parent);
    enqueue(parent.container, { op: "insertBefore", parent: parent.id, child: child.id, before: before.id });
  },
  insertInContainerBefore(c, child, before) {
    attach(child, c);
    enqueue(c, { op: "insertBefore", parent: c.id, child: child.id, before: before.id });
  },
  removeChild(parent, child) {
    child.parent = null;
    enqueue(parent.container, { op: "removeChild", parent: parent.id, child: child.id });
  },
  removeChildFromContainer(c, child) {
    child.parent = null;
    enqueue(c, { op: "removeChild", parent: c.id, child: child.id });
  },
  commitUpdate(instance, _type, prevProps, nextProps) {
    // Always keep the latest handlers in JS; only cross the bridge if needed.
    instance.props = nextProps;
    if (propsChanged(prevProps, nextProps)) {
      enqueue(instance.container, {
        op: "updateProps",
        id: instance.id,
        props: toWireProps(nextProps),
      });
    }
  },
  commitTextUpdate(textInstance, _old, newText) {
    textInstance.text = newText;
    enqueue(textInstance.container, { op: "setText", id: textInstance.id, text: newText });
  },
  commitMount: () => {},
  resetTextContent: () => {},
  clearContainer: () => {},
  detachDeletedInstance(instance) {
    instance.container.instances.delete(instance.id);
  },

  // Suspense visibility: like React DOM, a hidden subtree is `display: none`, so it
  // leaves layout and hit-testing but keeps its nodes for when it is shown again.
  hideInstance(instance) {
    enqueue(instance.container, {
      op: "updateProps",
      id: instance.id,
      props: toWireProps({ ...instance.props, style: { ...instance.props.style, display: "none" } }),
    });
  },
  unhideInstance(instance, props) {
    enqueue(instance.container, { op: "updateProps", id: instance.id, props: toWireProps(props) });
  },
  hideTextInstance(t) {
    enqueue(t.container, { op: "setText", id: t.id, text: "" });
  },
  unhideTextInstance(t, text) {
    enqueue(t.container, { op: "setText", id: t.id, text });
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
