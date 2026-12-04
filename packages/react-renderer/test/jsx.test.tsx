import { expect, test } from "vitest";

import { createRoot } from "../src/index.ts";
import { FakeBridge, settle } from "./harness.ts";

test("JSX compiles through the Electrust jsx-runtime", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  root.render(
    <box>
      <text>hi</text>
    </box>,
  );
  await settle(bridge);

  const kinds = bridge.commands().flatMap((c) => (c.op === "createNode" ? [c.kind] : []));
  expect(kinds.sort()).toEqual(["box", "rawText", "text"]);
  root.unmount();
  await settle(bridge);
});
