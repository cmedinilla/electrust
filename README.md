# Electrust

Runtime de escritorio ligero para apps **React + TypeScript**, sin Chromium ni WebView.

- **JS:** el bundle de Vite corre en un isolate **V8** embebido en Rust (`deno_core`).
- **Layout:** **Taffy** (Flexbox; Grid en camino).
- **Render:** directo a GPU con **Vello / WGPU** en una ventana nativa **winit**.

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

> **Estado:** pre-alpha (Fase 1 completa). El texto aún se renderiza como barras
> *placeholder* hasta la Fase 3. Ver [`TASKS.md`](./TASKS.md).

## Requisitos

| Herramienta | Versión |
|---|---|
| Rust | ≥ 1.91 (probado con 1.100.1) |
| Node.js | ≥ 22 |
| pnpm | 12.x |

La primera compilación descarga el binario estático precompilado de V8 (unos 100 MB).

## Inicio rápido

```bash
pnpm install
pnpm start          # build del bundle + abre la ventana
```

| Comando | Qué hace |
|---|---|
| `pnpm build` | Compila `packages/app-ui` → `packages/app-ui/dist/app.js` |
| `pnpm start` | Build + `cargo run -p app-shell` |
| `pnpm start:debug` | Igual, imprimiendo el árbol de escena en cada cambio |
| `pnpm smoke` | Prueba end-to-end **sin ventana ni GPU** (`electrust --headless`) |
| `pnpm dev` | `vite build --watch` (el hot reload nativo llega en la Fase 5) |
| `pnpm check` | `fmt` + `clippy -D warnings` + `cargo test` + `tsc` |

El binario acepta otro bundle: `cargo run -p app-shell -- path/to/app.js` o
`ELECTRUST_BUNDLE=path/to/app.js`. Para más logs: `RUST_LOG=debug` (incluye `console.*` de JS).

## Estructura

```text
crates/
  core-protocol/   Contrato JS⇄Rust: UiCommand, UiEvent, Style (solo serde)
  js-runtime/      deno_core: extensión `electrust_ui`, op_commit_ui_batch, bootstrap JS
  ui-engine/       Árbol de escena retenido, Taffy, hit-testing, codificación Vello
  app-shell/       Binario `electrust`: winit + WGPU + orquestación del event loop
packages/
  react-renderer/  HostConfig de react-reconciler + runtime JSX (<box>, <text>)
  app-ui/          App de ejemplo (contador) empaquetada con Vite
```

## Cómo funciona (en una línea)

React acumula las mutaciones de cada commit y las envía a Rust en **una sola llamada**
(`op_commit_ui_batch`). Rust actualiza el árbol, recalcula el layout con Taffy, pinta
con Vello y devuelve los clics a React como eventos ya resueltos por hit-testing.

Detalles, decisiones de diseño y modelo de threading: [`ARCHITECTURE.md`](./ARCHITECTURE.md).

## Elementos disponibles

| Elemento | Props |
|---|---|
| `<box>` | `style`, `testID`, `onClick`, `onPointerDown`, `onPointerUp`, `onPointerEnter`, `onPointerLeave` |
| `<text>` | Lo mismo que `<box>`; sus hijos son strings/números |

`style` admite: `width`, `height`, `minWidth`, `minHeight`, `flexDirection`, `flexGrow`,
`flexShrink`, `alignItems`, `justifyContent`, `gap`, `padding`, `margin`,
`backgroundColor`, `borderRadius`, `borderWidth`, `borderColor`, `opacity`, `color`,
`fontSize`. Las dimensiones aceptan números (px lógicos), `"50%"` o `"auto"`; los colores, `#rgb`, `#rrggbb` o `#rrggbbaa`.

No hay DOM: `<div>` y las APIs del navegador dan error de compilación.

## Contribuir

Lee [`AGENTS.md`](./AGENTS.md) (convenciones e invariantes del proyecto) y ejecuta
`pnpm check && pnpm smoke` antes de abrir un PR.

## Licencia

MIT OR Apache-2.0.
