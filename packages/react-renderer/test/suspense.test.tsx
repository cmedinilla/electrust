import { Suspense, use, useState } from "react";
import { afterEach, expect, test, vi } from "vitest";

import { createRoot } from "../src/index.ts";
import { FakeBridge, commandsSince, idOf, settle } from "./harness.ts";

afterEach(() => {
  vi.restoreAllMocks();
});

/** A promise the test resolves by hand, so React suspends until it does. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

function Data({ data }: { data: Promise<string> }) {
  return <text testID="data">{use(data)}</text>;
}

test("content that suspends again is hidden in place and restored when it resolves", async () => {
  // The bare text run below is outside <text> on purpose: it is the only way to get a
  // top-level text instance in the hidden subtree, which React hides with hideTextInstance.
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  let setData!: (data: Promise<string>) => void;
  function App({ initial }: { initial: Promise<string> }) {
    const [data, set] = useState(initial);
    setData = set;
    return (
      <Suspense fallback={<text testID="fallback">Loading</text>}>
        <box testID="content" style={{ width: 10 }}>
          <Data data={data} />
        </box>
        loose
      </Suspense>
    );
  }
  const first = deferred<string>();
  root.render(<App initial={first.promise} />);
  first.resolve("one");
  await settle(bridge);
  const content = idOf(bridge, "content");
  const loose = bridge
    .commands()
    .find((c) => c.op === "setText" && c.text === "loose");
  if (loose?.op !== "setText") throw new Error("the bare text run was not created");

  // Suspend the already-shown content outside a transition: React shows the fallback
  // and hides the content instead of removing it.
  const second = deferred<string>();
  let mark = bridge.commits.length;
  setData(second.promise);
  await settle(bridge);
  const hidden = commandsSince(bridge, mark);
  expect(hidden).toContainEqual({
    op: "updateProps",
    id: content,
    props: { style: { width: 10, display: "none" }, listeners: [], testId: "content" },
  });
  expect(hidden).toContainEqual({ op: "setText", id: loose.id, text: "" });
  expect(bridge.model.nodes.has(content), "hidden content stays in the tree").toBe(true);
  // The mount suspended too, so this is the second fallback created.
  const fallbacks = hidden.flatMap((c) =>
    c.op === "createNode" && c.props?.testId === "fallback" ? [c.id] : [],
  );
  expect(fallbacks, "one new fallback was created").toHaveLength(1);
  expect(bridge.model.childrenOf(0)).toContain(fallbacks[0]);

  mark = bridge.commits.length;
  second.resolve("two");
  await settle(bridge);
  const shown = commandsSince(bridge, mark);
  expect(shown).toContainEqual({
    op: "updateProps",
    id: content,
    props: { style: { width: 10 }, listeners: [], testId: "content" },
  });
  expect(shown).toContainEqual({ op: "setText", id: loose.id, text: "loose" });
  expect(shown).toContainEqual(expect.objectContaining({ op: "setText", text: "two" }));
  expect(bridge.model.errors).toEqual([]);
  expect(bridge.model.detachedCount()).toBe(0);
  root.unmount();
  await settle(bridge);
});
