/**
 * Test harness: a fake native bridge that records every batch and replays it into a
 * minimal model of the Rust scene tree, so tests can check both what crossed the bridge
 * and whether the native side would be left with detached nodes.
 */
import type { NativeBridge } from "../src/bridge.ts";
import type {
  FontFace,
  NodeId,
  UiCommand,
  UiEvent,
  WindowEvent,
  WindowId,
  WindowOptions,
} from "../src/protocol.ts";
import { MAIN_WINDOW_ID, ROOT_NODE_ID } from "../src/protocol.ts";

interface ModelNode {
  parent: NodeId | null;
  children: NodeId[];
}

/** Mirrors `SceneTree::apply_batch` for structure only (no props, layout or text). */
export class SceneModel {
  readonly nodes = new Map<NodeId, ModelNode>([[ROOT_NODE_ID, { parent: null, children: [] }]]);
  /** Commands the real tree would reject (unknown or duplicate ids). */
  readonly errors: string[] = [];

  apply(cmd: UiCommand): void {
    switch (cmd.op) {
      case "createNode":
        if (this.nodes.has(cmd.id)) return this.fail(cmd, "duplicate");
        this.nodes.set(cmd.id, { parent: null, children: [] });
        return;
      case "updateProps":
      case "setText":
      case "scrollTo":
      case "setSelection":
        if (!this.nodes.has(cmd.id)) this.fail(cmd, "unknown node");
        return;
      case "appendChild":
        return this.attach(cmd, cmd.parent, cmd.child, null);
      case "insertBefore":
        return this.attach(cmd, cmd.parent, cmd.child, cmd.before);
      case "removeChild": {
        const child = this.nodes.get(cmd.child);
        if (!child || child.parent !== cmd.parent) return this.fail(cmd, "not a child");
        this.detach(cmd.child);
        this.destroy(cmd.child);
        return;
      }
    }
  }

  /** Children of `id` in order (empty for unknown nodes). */
  childrenOf(id: NodeId): NodeId[] {
    return [...(this.nodes.get(id)?.children ?? [])];
  }

  /** Nodes that exist but cannot be reached from the root. */
  detachedCount(): number {
    let reachable = 0;
    const stack: NodeId[] = [ROOT_NODE_ID];
    while (stack.length > 0) {
      const id = stack.pop()!;
      reachable += 1;
      stack.push(...(this.nodes.get(id)?.children ?? []));
    }
    return this.nodes.size - reachable;
  }

  private attach(cmd: UiCommand, parentId: NodeId, childId: NodeId, before: NodeId | null) {
    const parent = this.nodes.get(parentId);
    if (!parent || !this.nodes.has(childId)) return this.fail(cmd, "unknown node");
    this.detach(childId);
    const index = before === null ? -1 : parent.children.indexOf(before);
    if (before !== null && index < 0) return this.fail(cmd, "unknown sibling");
    if (index < 0) parent.children.push(childId);
    else parent.children.splice(index, 0, childId);
    this.nodes.get(childId)!.parent = parentId;
  }

  private detach(id: NodeId) {
    const node = this.nodes.get(id);
    if (node?.parent == null) return;
    const siblings = this.nodes.get(node.parent)!.children;
    siblings.splice(siblings.indexOf(id), 1);
    node.parent = null;
  }

  private destroy(id: NodeId) {
    for (const child of this.nodes.get(id)?.children ?? []) this.destroy(child);
    this.nodes.delete(id);
  }

  private fail(cmd: UiCommand, reason: string) {
    this.errors.push(`${reason}: ${JSON.stringify(cmd)}`);
  }
}

export type WindowRequest =
  | { op: "open"; id: WindowId; options: WindowOptions }
  | { op: "close"; id: WindowId };

/**
 * A `NativeBridge` that records commits and window requests, and applies batches to one
 * `SceneModel` per window (the main window, `0`, always exists).
 */
export class FakeBridge implements NativeBridge {
  /** Every commit, with its window, in order. */
  readonly commits: Array<{ window: WindowId; batch: UiCommand[] }> = [];
  readonly windowRequests: WindowRequest[] = [];
  readonly fonts: FontFace[] = [];
  /** Every bridge call that sends something native, in order. */
  readonly calls: Array<"commit" | "openWindow" | "closeWindow" | "registerFont"> = [];
  readonly models = new Map<WindowId, SceneModel>([[MAIN_WINDOW_ID, new SceneModel()]]);
  /** Commits for windows that do not exist (never opened or already closed). */
  readonly unknownWindowCommits: WindowId[] = [];
  private listeners = new Set<(event: UiEvent) => void>();
  private windowListeners = new Set<(event: WindowEvent) => void>();

  commit(window: WindowId, batch: UiCommand[]): void {
    this.calls.push("commit");
    this.commits.push({ window, batch });
    const model = this.models.get(window);
    if (!model) {
      this.unknownWindowCommits.push(window);
      return;
    }
    for (const cmd of batch) model.apply(cmd);
  }

  openWindow(id: WindowId, options: WindowOptions): void {
    this.calls.push("openWindow");
    this.windowRequests.push({ op: "open", id, options });
    this.models.set(id, new SceneModel());
  }

  closeWindow(id: WindowId): void {
    this.calls.push("closeWindow");
    this.windowRequests.push({ op: "close", id });
    this.models.delete(id);
  }

  registerFont(face: FontFace): void {
    this.calls.push("registerFont");
    this.fonts.push(face);
  }

  onEvent(listener: (event: UiEvent) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  onWindowEvent(listener: (event: WindowEvent) => void): () => void {
    this.windowListeners.add(listener);
    return () => this.windowListeners.delete(listener);
  }

  dispatch(event: UiEvent): void {
    for (const listener of [...this.listeners]) listener(event);
  }

  /** Simulates the user closing `window` natively. */
  closeNatively(window: WindowId): void {
    this.models.delete(window);
    for (const listener of [...this.windowListeners]) listener({ window, kind: "closed" });
  }

  /** The main window's model. */
  get model(): SceneModel {
    return this.models.get(MAIN_WINDOW_ID)!;
  }

  /** Batches sent to `window` (default: every window), in order. */
  batchesFor(window?: WindowId): UiCommand[][] {
    return this.commits.filter((c) => window === undefined || c.window === window).map((c) => c.batch);
  }

  /** Every batch sent so far, any window. */
  get batches(): UiCommand[][] {
    return this.batchesFor();
  }

  /** Every command sent so far, in order. */
  commands(): UiCommand[] {
    return this.batches.flat();
  }
}

/** Ids of the nodes created by the commands sent so far. */
export function createdIds(bridge: FakeBridge): NodeId[] {
  return bridge.commands().flatMap((c) => (c.op === "createNode" ? [c.id] : []));
}

/** The id of the node created with `testID` (the first one, if several were). */
export function idOf(bridge: FakeBridge, testID: string): NodeId {
  const cmd = bridge
    .commands()
    .find((c) => c.op === "createNode" && c.props?.testId === testID);
  if (cmd?.op !== "createNode") throw new Error(`no node created with testID="${testID}"`);
  return cmd.id;
}

/** Commands of the commits after the first `commitCount` ones (see `bridge.commits.length`). */
export function commandsSince(bridge: FakeBridge, commitCount: number): UiCommand[] {
  return bridge.commits.slice(commitCount).flatMap((c) => c.batch);
}

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * Lets React's scheduler run until no new commit arrives for `quietMs`. React commits a
 * Suspense fallback after a short delay and pre-renders suspended content later still,
 * so waiting for quiet time is more robust than counting ticks.
 */
export async function settle(bridge: FakeBridge, quietMs = 500, pollMs = 25): Promise<void> {
  let quietFor = 0;
  let seen = bridge.commits.length;
  while (quietFor < quietMs) {
    await sleep(pollMs);
    if (bridge.commits.length === seen) quietFor += pollMs;
    else {
      seen = bridge.commits.length;
      quietFor = 0;
    }
  }
}
