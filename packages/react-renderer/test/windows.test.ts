import { expect, test } from "vitest";
import { createElement as h, useEffect, useSyncExternalStore } from "react";

import { createRoot } from "../src/index.ts";
import type { NodeId, UiCommand } from "../src/protocol.ts";
import { FakeBridge, settle } from "./harness.ts";

/** A minimal shared store, like the one an app uses to share state across windows. */
function createStore(initial: number) {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set(next: number) {
      value = next;
      for (const l of listeners) l();
    },
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

function Count({ store, testID }: { store: ReturnType<typeof createStore>; testID: string }) {
  const count = useSyncExternalStore(store.subscribe, store.get);
  return h("box", { testID, onClick: () => store.set(count + 1) }, h("text", null, `Count: ${count}`));
}

function ids(commands: UiCommand[]): NodeId[] {
  return commands.flatMap((c) => {
    switch (c.op) {
      case "createNode":
      case "updateProps":
      case "setText":
      case "scrollTo":
      case "setSelection":
        return [c.id];
      case "insertBefore":
        return [c.parent, c.child, c.before];
      default:
        return [c.parent, c.child];
    }
  });
}

function createdIn(bridge: FakeBridge, window: number): Set<NodeId> {
  return new Set(
    bridge.batchesFor(window).flat().flatMap((c) => (c.op === "createNode" ? [c.id] : [])),
  );
}

test("a window root opens its window before its first batch", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge, window: { title: "Details", width: 320 } });
  root.render(h("box", { testID: "details" }));
  await settle(bridge);

  const [request] = bridge.windowRequests;
  if (request?.op !== "open") throw new Error("no open request");
  expect(request.options).toEqual({ title: "Details", width: 320 });
  expect(request.id, "window ids start after the main window").toBeGreaterThan(0);
  expect(bridge.unknownWindowCommits, "no batch reached a window before it opened").toEqual([]);
  expect(bridge.batchesFor(request.id).length).toBe(1);
  expect(bridge.batchesFor(0).length, "nothing was sent to the main window").toBe(0);
  root.unmount();
  await settle(bridge);
});

test("a second main-window root throws until the first unmounts", async () => {
  const bridge = new FakeBridge();
  const first = createRoot({ bridge });
  expect(() => createRoot({ bridge })).toThrow(/main window already has a root/);
  first.unmount();
  await settle(bridge);
  const second = createRoot({ bridge });
  second.unmount();
  await settle(bridge);
});

test("two roots updating in one tick send one batch each, naming only their own nodes", async () => {
  const bridge = new FakeBridge();
  const store = createStore(0);
  const main = createRoot({ bridge });
  const details = createRoot({ bridge, window: { title: "Details" } });
  main.render(h(Count, { store, testID: "main" }));
  details.render(h(Count, { store, testID: "details" }));
  await settle(bridge);
  const detailsWindow = bridge.windowRequests[0]!.id;
  const mainIds = createdIn(bridge, 0);
  const detailsIds = createdIn(bridge, detailsWindow);
  expect(mainIds.size > 0 && detailsIds.size > 0).toBeTruthy();
  expect([...mainIds].every((id) => !detailsIds.has(id)), "node ids are unique across windows").toBeTruthy();

  const before = bridge.commits.length;
  store.set(5);
  await settle(bridge);
  const update = bridge.commits.slice(before);
  expect(update.map((c) => c.window).sort()).toEqual([0, detailsWindow].sort());
  for (const { window, batch } of update) {
    const own = window === 0 ? mainIds : detailsIds;
    expect(ids(batch).every((id) => id === 0 || own.has(id)), `window ${window} got foreign ids`).toBeTruthy();
  }
  for (const model of bridge.models.values()) {
    expect(model.errors).toEqual([]);
    expect(model.detachedCount()).toBe(0);
  }
  main.unmount();
  details.unmount();
  await settle(bridge);
});

test("events are routed only within their window", async () => {
  const bridge = new FakeBridge();
  const clicks: string[] = [];
  const main = createRoot({ bridge });
  const details = createRoot({ bridge, window: {} });
  main.render(h("box", { testID: "main", onClick: () => clicks.push("main") }));
  details.render(h("box", { testID: "details", onClick: () => clicks.push("details") }));
  await settle(bridge);
  const detailsWindow = bridge.windowRequests[0]!.id;
  const [mainBox] = [...createdIn(bridge, 0)];
  const [detailsBox] = [...createdIn(bridge, detailsWindow)];

  // The main window's node id, but the event says it happened in the details window.
  bridge.dispatch({ window: detailsWindow, target: mainBox!, kind: "click", x: 0, y: 0 });
  expect(clicks).toEqual([]);
  bridge.dispatch({ window: detailsWindow, target: detailsBox!, kind: "click", x: 0, y: 0 });
  bridge.dispatch({ window: 0, target: mainBox!, kind: "click", x: 0, y: 0 });
  expect(clicks).toEqual(["details", "main"]);
  main.unmount();
  details.unmount();
  await settle(bridge);
});

function WithCleanup({ log }: { log: string[] }) {
  useEffect(() => () => void log.push("cleanup"), [log]);
  return h("box", { onClick: () => log.push("click") });
}

test("unmounting a window root closes its window instead of removing the tree", async () => {
  const bridge = new FakeBridge();
  const log: string[] = [];
  const root = createRoot({ bridge, window: { title: "Details" } });
  root.render(h(WithCleanup, { log }));
  await settle(bridge);
  const window = bridge.windowRequests[0]!.id;
  const sent = bridge.batchesFor(window).length;

  root.unmount();
  await settle(bridge);
  expect(bridge.windowRequests.at(-1)).toEqual({ op: "close", id: window });
  expect(bridge.batchesFor(window).length, "no removeChild for a closed window").toBe(sent);
  expect(log).toEqual(["cleanup"]);
});

test("a native close unmounts the root silently and stops routing", async () => {
  const bridge = new FakeBridge();
  const log: string[] = [];
  const root = createRoot({ bridge, window: { title: "Details" } });
  root.render(h(WithCleanup, { log }));
  await settle(bridge);
  const window = bridge.windowRequests[0]!.id;
  const [box] = [...createdIn(bridge, window)];
  const commits = bridge.commits.length;

  bridge.closeNatively(window);
  await settle(bridge);
  expect(log, "effects cleaned up").toEqual(["cleanup"]);
  expect(bridge.commits.length, "no batch after the window closed").toBe(commits);
  expect(bridge.windowRequests.length, "no close request echoed back").toBe(1);
  bridge.dispatch({ window, target: box!, kind: "click", x: 0, y: 0 });
  expect(log, "events no longer routed").toEqual(["cleanup"]);
  root.unmount(); // a no-op now
  expect(bridge.windowRequests.length).toBe(1);
});
