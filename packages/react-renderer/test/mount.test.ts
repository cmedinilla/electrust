import { expect, test } from "vitest";
import { createElement as h } from "react";

import { createRoot } from "../src/index.ts";
import { FakeBridge, createdIds, settle } from "./harness.ts";

test("mounting a 3-node tree sends one batch and leaves nothing detached", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  // box > text > "hi": box, text and the raw text run.
  root.render(h("box", null, h("text", null, "hi")));
  await settle(bridge);

  expect(bridge.batches.length).toBe(1);
  expect(createdIds(bridge).length).toBe(3);
  expect(bridge.model.errors).toEqual([]);
  expect(bridge.model.detachedCount()).toBe(0);
  // Unmount commits asynchronously; finish it before the next test creates a root.
  root.unmount();
  await settle(bridge);
});
