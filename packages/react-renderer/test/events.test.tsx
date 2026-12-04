import { useState } from "react";
import { expect, test } from "vitest";

import { createRoot } from "../src/index.ts";
import type { EventKind, NodeId } from "../src/protocol.ts";
import { FakeBridge, commandsSince, idOf, settle } from "./harness.ts";

function event(target: NodeId, kind: EventKind = "click") {
  return { window: 0, target, kind, x: 0, y: 0 };
}

test("a click's commit is sent before dispatch returns", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  function Counter() {
    const [count, setCount] = useState(0);
    return (
      <box testID="button" onClick={() => setCount(count + 1)}>
        <text>{`Count: ${count}`}</text>
      </box>
    );
  }
  root.render(<Counter />);
  await settle(bridge);
  const mark = bridge.commits.length;

  bridge.dispatch(event(idOf(bridge, "button")));
  // No settle: discrete priority plus flushSyncWork commit synchronously.
  expect(commandsSince(bridge, mark)).toContainEqual(
    expect.objectContaining({ op: "setText", text: "Count: 1" }),
  );
  root.unmount();
  await settle(bridge);
});

test("events for unknown targets or kinds without a handler are ignored", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  const calls: string[] = [];
  root.render(
    <box>
      <box testID="clickable" onClick={() => calls.push("click")} />
      <box testID="inert" />
    </box>,
  );
  await settle(bridge);
  const mark = bridge.commits.length;

  expect(() => {
    bridge.dispatch(event(9_999));
    bridge.dispatch(event(idOf(bridge, "clickable"), "pointerDown"));
    bridge.dispatch(event(idOf(bridge, "inert")));
  }).not.toThrow();
  expect(calls).toEqual([]);
  expect(bridge.commits.length).toBe(mark);
  root.unmount();
  await settle(bridge);
});

test("events do not bubble to a parent's handler", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  const calls: string[] = [];
  root.render(
    <box testID="parent" onClick={() => calls.push("parent")}>
      <box testID="child" onClick={() => calls.push("child")} />
      <box testID="plain" />
    </box>,
  );
  await settle(bridge);

  bridge.dispatch(event(idOf(bridge, "child")));
  bridge.dispatch(event(idOf(bridge, "plain")));
  expect(calls).toEqual(["child"]);
  root.unmount();
  await settle(bridge);
});
