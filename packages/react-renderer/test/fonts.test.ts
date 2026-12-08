import { afterEach, expect, test, vi } from "vitest";
import { createElement as h } from "react";

import { createRoot, registerFont } from "../src/index.ts";
import { FakeBridge, settle } from "./harness.ts";

afterEach(() => {
  vi.unstubAllGlobals();
});

test("a font registered before render reaches the bridge before the first commit", async () => {
  const bridge = new FakeBridge();
  registerFont({ family: "Inter", src: "fonts/Inter.ttf" }, { bridge });
  const root = createRoot({ bridge });
  root.render(h("text", { style: { fontFamily: "Inter" } }, "Hi"));
  await settle(bridge);

  expect(bridge.calls[0]).toBe("registerFont");
  expect(bridge.calls).toContain("commit");
  root.unmount();
});

test("a fake bridge receives the descriptor and the native ops are not called", () => {
  const ops = { op_register_font: vi.fn() };
  vi.stubGlobal("Deno", { core: { ops } });
  const bridge = new FakeBridge();
  const face = { family: "Inter", src: "fonts/Inter.ttf", weight: 600 } as const;

  registerFont(face, { bridge });

  expect(bridge.fonts).toEqual([face]);
  expect(ops.op_register_font).not.toHaveBeenCalled();
});

test("without a bridge the native op is called, and its errors propagate", () => {
  const ops = {
    op_register_font: vi.fn(() => {
      throw new TypeError("font src must be a relative path");
    }),
  };
  vi.stubGlobal("Deno", { core: { ops } });

  expect(() => registerFont({ family: "Inter", src: "../x.ttf" })).toThrow("relative path");
  expect(ops.op_register_font).toHaveBeenCalledOnce();
});
