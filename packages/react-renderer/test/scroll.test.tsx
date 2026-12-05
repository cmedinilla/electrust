import { useRef, useState } from "react";
import { expect, test } from "vitest";

import { createRoot, scrollTo } from "../src/index.ts";
import type { UiEvent } from "../src/protocol.ts";
import { FakeBridge, commandsSince, idOf, settle } from "./harness.ts";

/** Resolves after every microtask queued so far has run, but before any macrotask. */
const microtasks = () => new Promise<void>((resolve) => queueMicrotask(resolve));

test("onScroll is announced and receives the offset", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  const seen: Array<[number | undefined, number | undefined]> = [];
  root.render(
    <box testID="list" style={{ overflow: "scroll" }} onScroll={(e) => seen.push([e.scrollX, e.scrollY])} />,
  );
  await settle(bridge);

  const create = bridge.commands().find((c) => c.op === "createNode" && c.props?.testId === "list");
  expect(create).toMatchObject({ props: { listeners: ["scroll"] } });

  const event: UiEvent = {
    window: 0,
    target: idOf(bridge, "list"),
    kind: "scroll",
    x: 0,
    y: 0,
    scrollX: 0,
    scrollY: 120,
  };
  bridge.dispatch(event);
  expect(seen).toEqual([[0, 120]]);
  root.unmount();
  await settle(bridge);
});

test("scrollTo from a click handler that changes no state is flushed on a microtask", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  function List() {
    const list = useRef<unknown>(null);
    return (
      <box>
        <box testID="top" onClick={() => scrollTo(list.current, { y: 0 })} />
        <box testID="list" ref={list} style={{ overflow: "scroll" }} />
      </box>
    );
  }
  root.render(<List />);
  await settle(bridge);
  const mark = bridge.commits.length;

  bridge.dispatch({ window: 0, target: idOf(bridge, "top"), kind: "click", x: 0, y: 0 });
  expect(bridge.commits.length).toBe(mark);
  await microtasks();

  expect(bridge.commits.slice(mark)).toEqual([
    { window: 0, batch: [{ op: "scrollTo", id: idOf(bridge, "list"), y: 0 }] },
  ]);
  root.unmount();
  await settle(bridge);
});

test("scrollTo after a state update goes in the same commit, after its mutations", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  function List() {
    const list = useRef<unknown>(null);
    const [items, setItems] = useState([0]);
    return (
      <box>
        <box
          testID="add"
          onClick={() => {
            setItems((current) => [...current, current.length]);
            scrollTo(list.current, { y: 10_000 });
          }}
        />
        <box testID="list" ref={list} style={{ overflow: "scroll" }}>
          {items.map((i) => (
            <box key={i} testID={`item:${i}`} style={{ height: 50 }} />
          ))}
        </box>
      </box>
    );
  }
  root.render(<List />);
  await settle(bridge);
  const mark = bridge.commits.length;

  bridge.dispatch({ window: 0, target: idOf(bridge, "add"), kind: "click", x: 0, y: 0 });
  await microtasks();

  expect(bridge.commits.length).toBe(mark + 1);
  const batch = commandsSince(bridge, mark);
  expect(batch.at(-1)).toEqual({ op: "scrollTo", id: idOf(bridge, "list"), y: 10_000 });
  expect(batch.findIndex((c) => c.op === "createNode" && c.props?.testId === "item:1")).toBeGreaterThanOrEqual(0);
  root.unmount();
  await settle(bridge);
});

test("scrollTo on a missing or detached instance is ignored", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  let stale: unknown = null;
  function Maybe({ show }: { show: boolean }) {
    return show ? (
      <box
        ref={(instance: unknown) => {
          if (instance) stale = instance;
        }}
        style={{ overflow: "scroll" }}
      />
    ) : null;
  }
  root.render(<Maybe show />);
  await settle(bridge);
  root.render(<Maybe show={false} />);
  await settle(bridge);
  const mark = bridge.commits.length;

  expect(stale).not.toBeNull();
  scrollTo(stale, { y: 10 });
  scrollTo(null, { y: 10 });
  scrollTo(undefined, { x: 1 });
  await microtasks();
  expect(bridge.commits.length).toBe(mark);
  root.unmount();
  await settle(bridge);
});
