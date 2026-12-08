import { useRef } from "react";
import { expect, test } from "vitest";

import { createRoot, scrollTo, setSelection } from "../src/index.ts";
import type { UiEvent } from "../src/protocol.ts";
import { FakeBridge, idOf, settle } from "./harness.ts";

/** Resolves after every microtask queued so far has run, but before any macrotask. */
const microtasks = () => new Promise<void>((resolve) => queueMicrotask(resolve));

test("onSelectionChange is announced and receives the offsets", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  const seen: Array<[number | undefined, number | undefined]> = [];
  root.render(
    <text
      testID="label"
      style={{ userSelect: "text" }}
      onSelectionChange={(e) => seen.push([e.selectionStart, e.selectionEnd])}
    >
      hello world
    </text>,
  );
  await settle(bridge);

  const create = bridge.commands().find((c) => c.op === "createNode" && c.props?.testId === "label");
  expect(create).toMatchObject({
    props: { style: { userSelect: "text" }, listeners: ["selectionChange"] },
  });

  const event: UiEvent = {
    window: 0,
    target: idOf(bridge, "label"),
    kind: "selectionChange",
    x: 40,
    y: 12,
    selectionStart: 6,
    selectionEnd: 11,
  };
  bridge.dispatch(event);
  // A cleared selection carries no offsets.
  bridge.dispatch({ window: 0, target: idOf(bridge, "label"), kind: "selectionChange", x: 0, y: 0 });
  expect(seen).toEqual([
    [6, 11],
    [undefined, undefined],
  ]);
  root.unmount();
  await settle(bridge);
});

test("setSelection from a click handler that changes no state is flushed on a microtask", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  function Label() {
    const label = useRef<unknown>(null);
    return (
      <box>
        <box testID="all" onClick={() => setSelection(label.current, { start: 0, end: 5 })} />
        <box testID="none" onClick={() => setSelection(label.current, null)} />
        <text testID="label" ref={label} style={{ userSelect: "text" }}>
          hello
        </text>
      </box>
    );
  }
  root.render(<Label />);
  await settle(bridge);
  const mark = bridge.commits.length;
  const id = idOf(bridge, "label");

  bridge.dispatch({ window: 0, target: idOf(bridge, "all"), kind: "click", x: 0, y: 0 });
  expect(bridge.commits.length).toBe(mark);
  await microtasks();
  bridge.dispatch({ window: 0, target: idOf(bridge, "none"), kind: "click", x: 0, y: 0 });
  await microtasks();

  expect(bridge.commits.slice(mark)).toEqual([
    { window: 0, batch: [{ op: "setSelection", id, start: 0, end: 5 }] },
    { window: 0, batch: [{ op: "setSelection", id }] },
  ]);
  root.unmount();
  await settle(bridge);
});

test("scrollTo and setSelection from one handler share one op call, in call order", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  function Panel() {
    const list = useRef<unknown>(null);
    const label = useRef<unknown>(null);
    return (
      <box>
        <box
          testID="go"
          onClick={() => {
            scrollTo(list.current, { y: 0 });
            setSelection(label.current, { start: 3, end: 1 });
          }}
        />
        <box testID="list" ref={list} style={{ overflow: "scroll" }} />
        <text testID="label" ref={label}>
          hello
        </text>
      </box>
    );
  }
  root.render(<Panel />);
  await settle(bridge);
  const mark = bridge.commits.length;

  bridge.dispatch({ window: 0, target: idOf(bridge, "go"), kind: "click", x: 0, y: 0 });
  await microtasks();

  expect(bridge.commits.slice(mark)).toEqual([
    {
      window: 0,
      batch: [
        { op: "scrollTo", id: idOf(bridge, "list"), y: 0 },
        { op: "setSelection", id: idOf(bridge, "label"), start: 3, end: 1 },
      ],
    },
  ]);
  root.unmount();
  await settle(bridge);
});

test("setSelection on a detached or missing instance is ignored", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  root.render(<text testID="label">hello</text>);
  await settle(bridge);
  const mark = bridge.commits.length;

  setSelection(null, { start: 0, end: 1 });
  setSelection(undefined, null);
  await microtasks();
  expect(bridge.commits.length).toBe(mark);
  root.unmount();
  await settle(bridge);
});
