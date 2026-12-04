/**
 * Test harness: a fake native bridge that records every batch and replays it into a
 * minimal model of the Rust scene tree, so tests can check both what crossed the bridge
 * and whether the native side would be left with detached nodes.
 */
import type { NativeBridge } from "../src/bridge.ts";
import type { NodeId, UiCommand, UiEvent } from "../src/protocol.ts";
import { ROOT_NODE_ID } from "../src/protocol.ts";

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

/** A `NativeBridge` that records batches and applies them to a `SceneModel`. */
export class FakeBridge implements NativeBridge {
  readonly batches: UiCommand[][] = [];
  readonly model = new SceneModel();
  private listener: ((event: UiEvent) => void) | null = null;

  commit(batch: UiCommand[]): void {
    this.batches.push(batch);
    for (const cmd of batch) this.model.apply(cmd);
  }

  onEvent(listener: (event: UiEvent) => void): () => void {
    this.listener = listener;
    return () => {
      this.listener = null;
    };
  }

  dispatch(event: UiEvent): void {
    this.listener?.(event);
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

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * Lets React's scheduler run until no new batch arrives for `quietMs`. React commits a
 * Suspense fallback after a short delay and pre-renders suspended content later still,
 * so waiting for quiet time is more robust than counting ticks.
 */
export async function settle(bridge: FakeBridge, quietMs = 500, pollMs = 25): Promise<void> {
  let quietFor = 0;
  let seen = bridge.batches.length;
  while (quietFor < quietMs) {
    await sleep(pollMs);
    if (bridge.batches.length === seen) quietFor += pollMs;
    else {
      seen = bridge.batches.length;
      quietFor = 0;
    }
  }
}
