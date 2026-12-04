import { expect, test } from "vitest";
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

  expect(idsWithTestId(bridge, "fallback").length, "fallback committed").toBe(1);
  expect(idsWithTestId(bridge, "sibling"), "discarded sibling was sent").toEqual([]);
  expect(bridge.model.errors).toEqual([]);
  expect(bridge.model.detachedCount()).toBe(0);
  // React 19 also pre-renders the suspended content in a later pass whose commit has
  // nothing to send once that discarded work is dropped: only the fallback batch crosses.
  expect(bridge.batches.length).toBe(1);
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
  if (sibling === undefined || data === undefined) throw new Error("primary content not committed");
  expect(bridge.model.errors).toEqual([]);
  expect(bridge.model.detachedCount()).toBe(0);
  expect(bridge.model.nodes.has(data), "committed text is in the native tree").toBeTruthy();

  bridge.dispatch({ window: 0, target: data, kind: "click", x: 0, y: 0 });
  expect(clicks, "events still reach committed instances").toBe(1);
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

  expect(bridge.model.errors).toEqual([]);
  expect(bridge.model.detachedCount()).toBe(0);
  for (const testID of ["a", "c", "d"]) {
    const [id] = idsWithTestId(bridge, testID);
    expect(id !== undefined && bridge.model.nodes.has(id), `${testID} is in the tree`).toBeTruthy();
  }
  const [b] = idsWithTestId(bridge, "b");
  expect(b !== undefined && !bridge.model.nodes.has(b), "b was destroyed").toBeTruthy();
  // Unmount commits asynchronously; finish it before the next test creates a root.
  root.unmount();
  await settle(bridge);
});
