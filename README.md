# Electrust

A lightweight desktop runtime for **React + TypeScript** apps, with no Chromium and no WebView.

- **JS:** the Vite bundle runs in a **V8** isolate embedded in Rust (`deno_core`).
- **Layout:** **Taffy** (Flexbox; Grid coming).
- **Rendering:** straight to the GPU with **Vello / WGPU** in a native **winit** window.

```tsx
import { useState } from "react";

export function App() {
  const [count, setCount] = useState(0);
  return (
    <box style={{ padding: 24, gap: 12, backgroundColor: "#ffffff", borderRadius: 12 }}>
      <text style={{ fontSize: 18 }}>Clicks: {count}</text>
      <box onClick={() => setCount((c) => c + 1)}
           style={{ padding: 10, borderRadius: 8, backgroundColor: "#3b5bdb" }}>
        <text style={{ color: "#ffffff" }}>Increment</text>
      </box>
    </box>
  );
}
```

> **Status:** pre-alpha (Phase 1 complete). Until Phase 3, text renders as placeholder
> bars instead of glyphs. See [`TASKS.md`](./TASKS.md).

## Requirements

| Tool | Version |
|---|---|
| Rust | ≥ 1.96 (tested with 1.100.1) |
| Node.js | ≥ 22 |
| pnpm | 12.x |

The first build downloads V8's prebuilt static library (about 100 MB).

## Quick start

```bash
pnpm install
pnpm start          # builds the bundle and opens the window
```

| Command | What it does |
|---|---|
| `pnpm build` | Builds `packages/app-ui` → `packages/app-ui/dist/app.js` |
| `pnpm start` | Build + `cargo run -p app-shell` |
| `pnpm start:debug` | Same, printing the scene tree on every change |
| `pnpm smoke` | End-to-end test **with no window and no GPU** (`electrust --headless`) |
| `pnpm test` | React renderer tests (vitest with a fake bridge; no V8 build) |
| `pnpm dev` | `vite build --watch` (native hot reload arrives in Phase 5) |
| `pnpm check` | `fmt` + `clippy -D warnings` + `cargo test` + `tsc` + `pnpm test` + spec validation |
| `pnpm spec` | Lists the OpenSpec capability specs |
| `pnpm bench` | Criterion benchmarks of `ui-engine` (commit, layout, paint of 1k/10k nodes; see `bench/README.md`) |

To run a different bundle: `cargo run -p app-shell -- path/to/app.js` or
`ELECTRUST_BUNDLE=path/to/app.js`. For more logs, set `RUST_LOG=debug` (this includes JS `console.*` output).
JS stack traces point at the original `.tsx`/`.ts` sources when `app.js.map` sits next to the bundle.

## Layout

```text
crates/
  core-protocol/   JS⇄Rust contract: UiCommand, UiEvent, Style (serde only)
  js-runtime/      deno_core: `electrust_ui` extension, op_commit_ui_batch, JS bootstrap
  ui-engine/       Retained scene tree, Taffy, hit-testing, Vello encoding
  app-shell/       `electrust` binary: winit + WGPU + event loop orchestration
packages/
  react-renderer/  react-reconciler HostConfig + JSX runtime (<box>, <text>)
  app-ui/          Example app (counter) bundled with Vite
openspec/
  specs/           Behavior specs per capability (source of truth for "what")
  changes/         Proposed changes (proposal, delta specs, design, tasks)
```

## How it works

React collects the mutations of each commit and sends them to Rust in **one call**
(`op_commit_ui_batch`). Rust updates its scene tree, recomputes layout with Taffy and
paints with Vello. Clicks go back to React as events whose target was found by hit-testing.

Details, design decisions and the threading model are in [`ARCHITECTURE.md`](./ARCHITECTURE.md).
The expected behavior of each part is specified in [`openspec/specs/`](./openspec/specs/).

## Windows

`createRoot()` renders into the main window. Pass `window` to open another one; each
window is its own React root, so share state through a store (for example with
`useSyncExternalStore`):

```tsx
createRoot().render(<App />);
createRoot({ window: { title: "Details", width: 320, height: 200 } }).render(<Details />);
```

`unmount()` closes a window it opened. When the user closes a secondary window, its root
unmounts (effect cleanups run); closing the main window quits the app.

## Available elements

| Element | Props |
|---|---|
| `<box>` | `style`, `testID`, `onClick`, `onPointerDown`, `onPointerUp`, `onPointerEnter`, `onPointerLeave`, `onScroll` |
| `<text>` | Same as `<box>`, plus `onSelectionChange`; children are strings/numbers |

`style` supports: `display` (`"flex"`, `"grid"` or `"none"`), `position` (`"relative"` or
`"absolute"`), `top`, `right`, `bottom`, `left`, `inset`, `zIndex` (among siblings), `width`, `height`,
`minWidth`, `minHeight`, `flexDirection`, `flexGrow`, `flexShrink`, `alignItems`,
`justifyContent`, `gap`, `rowGap`, `columnGap`, `padding`, `margin`,
`gridTemplateColumns`, `gridTemplateRows`, `gridAutoRows` (arrays of tracks: numbers,
`"25%"`, `"1fr"`, `"auto"`, `"min-content"`, `"max-content"` or `{ min, max }`),
`gridColumn`, `gridRow` (a line number or `{ start, end, span }`), `backgroundColor`,
`backgroundImage` (a gradient), `borderRadius` (a number or
`{ topLeft, topRight, bottomRight, bottomLeft }`), `borderTopLeftRadius`,
`borderTopRightRadius`, `borderBottomRightRadius`, `borderBottomLeftRadius`,
`borderWidth`, `borderColor` (a color or a gradient), `boxShadow`, `opacity`, `overflow`
(`"visible"`, `"hidden"` or `"scroll"`), `color`, `fontSize`, `fontFamily`,
`fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`, `direction`
(`"ltr"`, `"rtl"` or `"auto"`, per paragraph), `lang` (a BCP 47 tag such as `"ja"`,
per span), `userSelect` (`"none"` or `"text"`), `selectionColor` and `caretColor`.
Dimensions take
numbers (logical px), `"50%"` or `"auto"`. Colors take `#rgb`, `#rgba`, `#rrggbb` or
`#rrggbbaa`.

Shadows and gradients take an object or a CSS string:

```tsx
<box
  style={{
    borderRadius: { topLeft: 12, topRight: 12 },
    boxShadow: "0 1px 2px #0002, inset 0 1px #fff", // or { offsetY: 1, blur: 2, color: "#0002" }
    backgroundImage: "linear-gradient(135deg, #4c6ef5, #15aabf 80%)",
    // or { type: "radial", shape: "circle", center: { x: "0%", y: 0 }, stops: ["#fff", "#0000"] }
    borderWidth: 2,
    borderColor: { type: "linear", to: "right", stops: ["#f00", "#00f"] },
  }}
/>
```

The CSS strings accept hex colors only (no `rgba()` or names), px or unitless lengths,
percentages, angles in `deg`, `rad`, `grad` or `turn`, and for radial gradients a shape,
a size keyword and `at <position>`. Gradients are laid out in the node's border box.

### Bundled fonts

Ship font files with the app and register them before rendering, like `@font-face`:

```tsx
import { createRoot, registerFont } from "@electrust/react-renderer";

// packages/app-ui/public/fonts/Inter-SemiBold.ttf is copied to dist/fonts/ by the build.
registerFont({ family: "Inter", src: "fonts/Inter-SemiBold.ttf", weight: 600 });
createRoot().render(<App />); // then: style={{ fontFamily: "Inter, system-ui" }}
```

`src` is relative to the bundle's directory (`dist/`); absolute paths and `..` throw.
`weight` and `style` are optional and override what the file declares. TrueType,
OpenType and collections (`.ttf`, `.otf`, `.ttc`) are supported; WOFF/WOFF2 are not. A
registered family wins over an installed font with the same name, and applies to every
window. A missing or unreadable file is logged as an error and text falls back to other
fonts: it never stops the app.

### Text selection

Paragraphs are not selectable unless their `userSelect` (inherited, read on the
outermost `<text>`) is `"text"`. The user selects with the pointer: press and drag,
double click for a word, shift+press to extend. There is one selection per window.

```tsx
import { setSelection } from "@electrust/react-renderer";

<text
  ref={label}
  style={{ userSelect: "text", selectionColor: "#ffcc0080" }}
  onSelectionChange={(e) => console.log(e.selectionStart, e.selectionEnd)} // both missing: cleared
>
  {message}
</text>;

setSelection(label.current, { start: 0, end: message.length }); // or null to clear
```

Offsets are UTF-16 indices into the paragraph's text, like JS string indices; `start` is
the anchor, so it can be after `end`. They are snapped to grapheme boundaries and
clamped when the text changes. `setSelection` is sent like `scrollTo` and does not fire
`onSelectionChange`. A collapsed selection shows a caret only when `caretColor` is set.
Keyboard selection, copying and selection across paragraphs are not supported yet.

There is no DOM: `<div>` and browser APIs fail to compile.

## Contributing

Changes in behavior follow the [OpenSpec](https://github.com/Fission-AI/OpenSpec) workflow
(propose → apply → archive). Read [`AGENTS.md`](./AGENTS.md) for the project's conventions and invariants, and run
`pnpm check && pnpm smoke` before opening a PR.

A PR can only be merged once its OpenSpec change is archived: archive it in the same PR
(`/openspec-archive-change`) so that nothing is left under `openspec/changes/` except
`archive/`. The required CI check `openspec archived` blocks the merge otherwise.

## License

MIT OR Apache-2.0.
