import assert from "node:assert/strict";
import { test } from "node:test";
import { Suspense, createElement as h, use, useState } from "react";

import { createRoot } from "../src/index.ts";
import { FakeBridge, settle } from "./harness.ts";

/** A promise the test resolves by hand, so React suspends until it does. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function Data({ data }: { data: Promise<string> }) {
  return h("text", { testID: "data" }, use(data));
}

/** Ids whose `createNode` carried the given `testID`. */
function idsWithTestId(bridge: FakeBridge, testID: string): number[] {
  return bridge
    .commands()
    .flatMap((c) => (c.op === "createNode" && c.props?.testId === testID ? [c.id] : []));
}

function suspendingApp(data: Promise<string>) {
  return h(
    "box",
    { testID: "app" },
    h(
      Suspense,
      { fallback: h("text", { testID: "fallback" }, "Loading") },
      h("box", { testID: "sibling" }),
      h(Data, { data }),
    ),
  );
}

test("a sibling of a component that suspends on mount never reaches the native side", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  const { promise } = deferred<string>();
  root.render(suspendingApp(promise));
  await settle(bridge);

  assert.equal(idsWithTestId(bridge, "fallback").length, 1, "fallback committed");
  assert.deepEqual(idsWithTestId(bridge, "sibling"), [], "discarded sibling was sent");
  assert.deepEqual(bridge.model.errors, []);
  assert.equal(bridge.model.detachedCount(), 0);
  // React 19 also pre-renders the suspended content in a later pass whose commit has
  // nothing to send once that discarded work is dropped: only the fallback batch crosses.
  assert.equal(bridge.batches.length, 1);
  // Unmount commits asynchronously; finish it before the next test creates a root.
  root.unmount();
  await settle(bridge);
});

test("resolved content commits with new ids, stays attached and receives events", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  const { promise, resolve } = deferred<string>();
  let clicks = 0;
  function Clickable({ data }: { data: Promise<string> }) {
    return h("text", { testID: "data", onClick: () => (clicks += 1) }, use(data));
  }
  root.render(
    h(
      Suspense,
      { fallback: h("text", { testID: "fallback" }, "Loading") },
      h("box", { testID: "sibling" }),
      h(Clickable, { data: promise }),
    ),
  );
  await settle(bridge);
  resolve("ready");
  await settle(bridge);

  const [sibling] = idsWithTestId(bridge, "sibling");
  const [data] = idsWithTestId(bridge, "data");
  assert.ok(sibling !== undefined && data !== undefined, "primary content committed");
  assert.deepEqual(bridge.model.errors, []);
  assert.equal(bridge.model.detachedCount(), 0);
  assert.ok(bridge.model.nodes.has(data), "committed text is in the native tree");

  bridge.dispatch({ window: 0, target: data, kind: "click", x: 0, y: 0 });
  assert.equal(clicks, 1, "events still reach committed instances");
  // Unmount commits asynchronously; finish it before the next test creates a root.
  root.unmount();
  await settle(bridge);
});

test("moves and removals keep every committed instance attached", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  let setItems!: (items: string[]) => void;
  function List() {
    const [items, set] = useState(["a", "b", "c"]);
    setItems = set;
    return h(
      "box",
      null,
      items.map((item) => h("text", { key: item, testID: item, onClick: () => {} }, item)),
    );
  }
  root.render(h(List));
  await settle(bridge);
  setItems(["c", "a"]); // move c to the front, remove b
  await settle(bridge);
  setItems(["c", "a", "d"]); // and append a new one
  await settle(bridge);

  assert.deepEqual(bridge.model.errors, []);
  assert.equal(bridge.model.detachedCount(), 0);
  for (const testID of ["a", "c", "d"]) {
    const [id] = idsWithTestId(bridge, testID);
    assert.ok(id !== undefined && bridge.model.nodes.has(id), `${testID} is in the tree`);
  }
  const [b] = idsWithTestId(bridge, "b");
  assert.ok(b !== undefined && !bridge.model.nodes.has(b), "b was destroyed");
  // Unmount commits asynchronously; finish it before the next test creates a root.
  root.unmount();
  await settle(bridge);
});
