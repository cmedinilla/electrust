import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";

import { createRoot } from "../src/index.ts";
import type { NodeId } from "../src/protocol.ts";
import { FakeBridge, commandsSince, createdIds, idOf, settle } from "./harness.ts";

afterEach(() => {
  vi.restoreAllMocks();
});

/** Mounts `<App />` and returns its root, its bridge and a setter for its state. */
async function mount<S>(initial: S, render: (state: S) => React.ReactNode) {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  let set!: (state: S) => void;
  function App() {
    const [state, setState] = useState(initial);
    set = setState;
    return render(state);
  }
  root.render(<App />);
  await settle(bridge);
  return {
    bridge,
    /** Sets the state, waits for React and returns the commits it sent. */
    async update(state: S) {
      const mark = bridge.commits.length;
      set(state);
      await settle(bridge);
      return bridge.commits.slice(mark);
    },
    async unmount() {
      root.unmount();
      await settle(bridge);
    },
  };
}

function rawTextIds(bridge: FakeBridge): NodeId[] {
  return bridge.commands().flatMap((c) => (c.op === "createNode" && c.kind === "rawText" ? [c.id] : []));
}

test("new instances get consecutive ids greater than 0", async () => {
  const app = await mount(null, () => (
    <box>
      <box />
    </box>
  ));

  const ids = createdIds(app.bridge).sort((a, b) => a - b);
  expect(ids).toHaveLength(2);
  expect(ids[0]).toBeGreaterThan(0);
  expect(ids[1]).toBe(ids[0]! + 1);
  await app.unmount();
});

test("text directly inside a box warns but still creates the run", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  const app = await mount(null, () => <box>loose</box>);

  expect(warn).toHaveBeenCalledWith('[electrust] text "loose" must be wrapped in <text>');
  const [run] = rawTextIds(app.bridge);
  expect(run).toBeDefined();
  expect(app.bridge.commands()).toContainEqual({ op: "setText", id: run, text: "loose" });
  expect(app.bridge.model.detachedCount()).toBe(0);
  await app.unmount();
});

test("text inside <text> does not warn", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  const app = await mount(null, () => <text>fine</text>);

  expect(warn).not.toHaveBeenCalled();
  await app.unmount();
});

test("a state update sends exactly one commit", async () => {
  const app = await mount(0, (n) => (
    <box>
      <text testID="count">{`Count: ${n}`}</text>
      <box style={{ width: n * 10 }} />
    </box>
  ));

  const commits = await app.update(1);
  expect(commits).toHaveLength(1);
  expect(commits[0]!.batch.map((c) => c.op).sort()).toEqual(["setText", "updateProps"]);
  await app.unmount();
});

test("a re-render that changes no host output sends no commit", async () => {
  let renders = 0;
  const app = await mount(0, () => {
    renders += 1;
    return <box style={{ width: 10 }} />;
  });
  const before = renders;

  expect(await app.update(1)).toEqual([]);
  expect(renders, "the component did re-render").toBeGreaterThan(before);
  await app.unmount();
});

test("changing a text child sends setText for its run", async () => {
  const app = await mount("a", (s) => <text>{s}</text>);
  const [run] = rawTextIds(app.bridge);
  const mark = app.bridge.commits.length;
  await app.update("b");

  expect(commandsSince(app.bridge, mark)).toEqual([{ op: "setText", id: run, text: "b" }]);
  await app.unmount();
});

function List({ items }: { items: string[] }) {
  return (
    <box testID="list">
      {items.map((item) => (
        <text key={item} testID={item}>
          {item}
        </text>
      ))}
    </box>
  );
}

test("moving an item before a sibling sends insertBefore", async () => {
  const app = await mount(["a", "b", "c"], (items) => <List items={items} />);
  const list = idOf(app.bridge, "list");
  const [a, b, c] = ["a", "b", "c"].map((t) => idOf(app.bridge, t));

  // React keeps `b` and moves `a` after it, which is before `c`, not at the end.
  const commits = await app.update(["b", "a", "c"]);
  expect(commits.flatMap((commit) => commit.batch)).toEqual([
    { op: "insertBefore", parent: list, child: a, before: c },
  ]);
  expect(app.bridge.model.errors).toEqual([]);
  expect(app.bridge.model.childrenOf(list)).toEqual([b, a, c]);
  await app.unmount();
});

test("reversing a keyed list moves existing nodes without recreating them", async () => {
  const app = await mount(["a", "b", "c"], (items) => <List items={items} />);
  const list = idOf(app.bridge, "list");
  const [a, b, c] = ["a", "b", "c"].map((t) => idOf(app.bridge, t));

  const commits = await app.update(["c", "b", "a"]);
  const ops = commits.flatMap((commit) => commit.batch.map((cmd) => cmd.op));
  expect(ops).not.toContain("createNode");
  expect(ops).not.toContain("removeChild");
  expect(app.bridge.model.errors).toEqual([]);
  expect(app.bridge.model.childrenOf(list)).toEqual([c, b, a]);
  await app.unmount();
});

test("removing an item destroys its node and leaves nothing detached", async () => {
  const app = await mount(["a", "b", "c"], (items) => <List items={items} />);
  const list = idOf(app.bridge, "list");
  const [a, b, c] = ["a", "b", "c"].map((t) => idOf(app.bridge, t));

  const commits = await app.update(["a", "c"]);
  expect(commits.flatMap((commit) => commit.batch)).toEqual([
    { op: "removeChild", parent: list, child: b },
  ]);
  expect(app.bridge.model.childrenOf(list)).toEqual([a, c]);
  expect(app.bridge.model.nodes.has(b!)).toBe(false);
  expect(app.bridge.model.errors).toEqual([]);
  expect(app.bridge.model.detachedCount()).toBe(0);
  await app.unmount();
});
