import assert from "node:assert/strict";
import { test } from "node:test";
import { createElement as h } from "react";

import { createRoot } from "../src/index.ts";
import { FakeBridge, createdIds, settle } from "./harness.ts";

test("mounting a 3-node tree sends one batch and leaves nothing detached", async () => {
  const bridge = new FakeBridge();
  const root = createRoot({ bridge });
  // box > text > "hi": box, text and the raw text run.
  root.render(h("box", null, h("text", null, "hi")));
  await settle(bridge);

  assert.equal(bridge.batches.length, 1);
  assert.equal(createdIds(bridge).length, 3);
  assert.deepEqual(bridge.model.errors, []);
  assert.equal(bridge.model.detachedCount(), 0);
  // Unmount commits asynchronously; finish it before the next test creates a root.
  root.unmount();
  await settle(bridge);
});
