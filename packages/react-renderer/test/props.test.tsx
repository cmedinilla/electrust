import { useState } from "react";
import { expect, test } from "vitest";

import { toWireProps } from "../src/host-config.ts";
import { createRoot } from "../src/index.ts";
import type { Color, Style } from "../src/protocol.ts";
import { FakeBridge, commandsSince, createdIds, settle } from "./harness.ts";

const noop = () => {};

test("toWireProps announces every event prop as its event kind", () => {
  const wire = toWireProps({
    onClick: noop,
    onPointerDown: noop,
    onPointerUp: noop,
    onPointerEnter: noop,
    onPointerLeave: noop,
  });
  expect(wire.listeners).toEqual(["click", "pointerDown", "pointerUp", "pointerEnter", "pointerLeave"]);
});

test("toWireProps announces only the handlers that are present", () => {
  expect(toWireProps({ onPointerEnter: noop, onPointerLeave: noop }).listeners).toEqual([
    "pointerEnter",
    "pointerLeave",
  ]);
});

test("toWireProps never puts functions or unknown props on the wire", () => {
  const style: Style = { width: 10 };
  const wire = toWireProps({ style, testID: "b", onClick: noop, children: "x", extra: 1 });
  expect(wire).toStrictEqual({ style, listeners: ["click"], testId: "b" });
  expect(JSON.parse(JSON.stringify(wire))).toStrictEqual(wire);
});

test("toWireProps sends an empty style and no testId by default", () => {
  expect(toWireProps({})).toStrictEqual({ style: {}, listeners: [] });
});

/** Renders one box whose props come from `props(state)`; returns a state setter. */
async function mountBox<S>(initial: S, props: (state: S) => Parameters<typeof toWireProps>[0]) {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  let set!: (state: S) => void;
  function App() {
    const [state, setState] = useState(initial);
    set = setState;
    return <box testID="b" {...props(state)} />;
  }
  root.render(<App />);
  await settle(bridge);
  // The only node: its testID may come from `props`.
  const [id] = createdIds(bridge);
  if (id === undefined) throw new Error("the box was not created");
  return {
    bridge,
    id,
    /** Sets the state, waits for React and returns the commands it sent. */
    async update(state: S) {
      const mark = bridge.commits.length;
      set(state);
      await settle(bridge);
      return commandsSince(bridge, mark);
    },
    async unmount() {
      root.unmount();
      await settle(bridge);
    },
  };
}

test("a new inline handler with the same style does not cross the bridge", async () => {
  const calls: number[] = [];
  const box = await mountBox(0, (n) => ({ style: { width: 10 }, onClick: () => calls.push(n) }));

  expect(await box.update(1)).toEqual([]);
  box.bridge.dispatch({ window: 0, target: box.id, kind: "click", x: 0, y: 0 });
  expect(calls, "the click reached the latest handler").toEqual([1]);
  await box.unmount();
});

test("a style change sends one updateProps with the full wire props", async () => {
  const box = await mountBox<Color>("#000", (color) => ({
    style: { width: 10, backgroundColor: color },
    onClick: noop,
  }));

  expect(await box.update("#f00")).toEqual([
    {
      op: "updateProps",
      id: box.id,
      props: { style: { width: 10, backgroundColor: "#f00" }, listeners: ["click"], testId: "b" },
    },
  ]);
  await box.unmount();
});

test("an identical inline shadow object does not cross the bridge", async () => {
  const box = await mountBox(0, () => ({
    style: { width: 10, boxShadow: { offsetY: 2, blur: 8 }, gridTemplateColumns: [100, "1fr"] },
  }));

  expect(await box.update(1)).toEqual([]);
  await box.unmount();
});

test("a change nested inside a style value sends updateProps", async () => {
  const box = await mountBox<Color>("#000", (color) => ({
    style: { backgroundImage: { type: "linear", stops: ["#fff", color] } },
  }));

  expect(await box.update("#f00")).toEqual([
    {
      op: "updateProps",
      id: box.id,
      props: {
        style: { backgroundImage: { type: "linear", stops: ["#fff", "#f00"] } },
        listeners: [],
        testId: "b",
      },
    },
  ]);
  await box.unmount();
});

test("a nested array that changes length or becomes an object is a change", async () => {
  const box = await mountBox<Style["boxShadow"]>([{ blur: 1 }], (boxShadow) => ({
    style: { boxShadow },
  }));

  expect(await box.update([{ blur: 1 }, { blur: 2 }])).toHaveLength(1);
  expect(await box.update({ 0: { blur: 1 }, 1: { blur: 2 } } as never)).toHaveLength(1);
  expect(await box.update({ blur: 1 })).toHaveLength(1);
  await box.unmount();
});

test("a testID change sends updateProps", async () => {
  const box = await mountBox("first", (label) => ({ testID: label }));

  expect(await box.update("second")).toEqual([
    { op: "updateProps", id: box.id, props: { style: {}, listeners: [], testId: "second" } },
  ]);
  await box.unmount();
});

test("adding or removing a handler sends updateProps with the new listeners", async () => {
  const box = await mountBox(false, (hover) => (hover ? { onPointerEnter: noop } : {}));

  const added = await box.update(true);
  expect(added).toEqual([
    { op: "updateProps", id: box.id, props: { style: {}, listeners: ["pointerEnter"], testId: "b" } },
  ]);
  const removed = await box.update(false);
  expect(removed).toEqual([
    { op: "updateProps", id: box.id, props: { style: {}, listeners: [], testId: "b" } },
  ]);
  await box.unmount();
});

test("grid styles cross the bridge as JSON tracks and placements", () => {
  const style: Style = {
    display: "grid",
    gridTemplateColumns: [100, "1fr", { min: 50, max: "2fr" }, "min-content", "25%"],
    gridAutoRows: [40],
    gridColumn: { start: 1, span: 3 },
    gridRow: -1,
    rowGap: 4,
    columnGap: 8,
  };
  expect(toWireProps({ style }).style).toEqual(style);

  // @ts-expect-error a flex fraction cannot be the minimum of a minmax track
  const fractionMin: Style = { gridTemplateColumns: [{ min: "1fr", max: 100 }] };
  // @ts-expect-error tracks are arrays built in JS, not CSS strings
  const cssString: Style = { gridTemplateColumns: "repeat(3, 1fr)" };
  expect([fractionMin, cssString]).toHaveLength(2);
});
