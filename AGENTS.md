# AGENTS.md

Guía para agentes de código (y personas) que trabajen en este repositorio.
Contexto de producto: [`README.md`](./README.md) · Diseño: [`ARCHITECTURE.md`](./ARCHITECTURE.md) · Backlog: [`TASKS.md`](./TASKS.md).

## Resumen

Electrust es un runtime de escritorio: React + TS (bundle de Vite) → V8 embebido
(`deno_core`) → batches de mutaciones → árbol de escena en Rust → layout con Taffy →
render con Vello/WGPU en una ventana winit. Monorepo: Cargo workspace (`crates/`) +
pnpm workspace (`packages/`).

## Comandos

```bash
pnpm install                         # dependencias JS
pnpm build                           # bundle → packages/app-ui/dist/app.js (lo necesita el binario)
pnpm check                           # fmt --check + clippy -D warnings + cargo test + tsc
pnpm smoke                           # e2e sin GPU: build + `electrust --headless`
cargo test -p <crate>                # tests de un crate
cargo run -p app-shell               # ventana (requiere `pnpm build` antes)
ELECTRUST_DUMP_TREE=1 cargo run -p app-shell   # imprime el árbol de escena
```

**Antes de dar una tarea por terminada:** `pnpm check && pnpm smoke` tienen que pasar.
Si cambias el protocolo, el renderer o el ciclo de eventos, `pnpm smoke` es obligatorio:
es la única prueba que recorre JS → Rust → layout → hit-test → JS.

## Mapa de responsabilidades

| Ruta | Hace | No debe |
|---|---|---|
| `crates/core-protocol` | Tipos del contrato JS⇄Rust (`UiCommand`, `UiEvent`, `Style`) | Depender de nada salvo `serde`/`thiserror` |
| `crates/ui-engine` | `SceneTree`, sincronización con Taffy, hit-testing, codificar `vello::Scene` | Conocer V8, winit o el device de GPU |
| `crates/js-runtime` | `JsRuntime`, ops, `bootstrap.js`, carga de bundle, `tick()`, `dispatch_event()` | Conocer Taffy, Vello o winit |
| `crates/app-shell` | Ventana, GPU (`gpu.rs`), bucle de eventos (`app.rs`), `--headless` | Contener lógica de layout o de protocolo |
| `packages/react-renderer` | `HostConfig`, batching, enrutado de eventos, runtime JSX | Llamar a `Deno.*` fuera de `bridge.ts` |
| `packages/app-ui` | App de ejemplo | Usar APIs DOM/Node |

`ui-engine` y `js-runtime` no se conocen entre sí; `app-shell` los conecta.

## Invariantes (no romper)

1. **El protocolo vive en dos sitios.** Cualquier cambio en `crates/core-protocol` debe
   reflejarse en `packages/react-renderer/src/protocol.ts` (y viceversa), y hay que
   actualizar los tests de formato en `core-protocol/src/lib.rs`. Wire format: camelCase,
   enums con `"op"` como tag.
2. **Un cruce V8→Rust por commit.** Las mutaciones se encolan en `Container.pending` y
   se envían solo en `resetAfterCommit`. No añadas ops que se llamen por nodo.
3. **Las funciones no cruzan el puente.** Los handlers se quedan en JS; a Rust solo
   llega `listeners: EventKind[]`.
4. **`bootstrap.js` debe ser ASCII de 7 bits.** deno_core hace panic con cualquier
   carácter no ASCII en el código de extensiones (ni flechas ni acentos, tampoco en comentarios).
5. **El `JsRuntime` se crea dentro del contexto de Tokio** (`tokio.enter()` en
   `main.rs`) y todo corre en el hilo principal (`JsRuntime` es `!Send`).
6. **No añadas `wgpu` como dependencia directa.** Usa `vello::wgpu` para no
   desincronizar versiones.
7. **No uses tipos de Taffy/Vello en el protocolo.** `ui-engine/src/layout.rs` traduce los tipos.
8. **Los batches inválidos no son fatales.** `apply_batch` registra el error y sigue.
   No conviertas errores de comando en `panic!`.
9. **No hay DOM.** `tsconfig.base.json` usa `lib: ["ES2023"]` sin tipos DOM. JSX usa
   `jsxImportSource: "@electrust/react-renderer"`; solo existen `<box>` y `<text>`.
10. **El ID `0` está reservado** para el contenedor raíz (`ROOT_NODE_ID`).
11. **El bundle es un único módulo ES autocontenido** (no hay module loader nativo).
    `process.env.NODE_ENV` se sustituye con `define` en `vite.config.ts`.

## Añadir una propiedad de estilo (receta)

1. `core-protocol/src/style.rs`: campo `Option<T>` con `skip_serializing_if`.
2. `react-renderer/src/protocol.ts`: mismo campo en `Style`.
3. `ui-engine/src/layout.rs` (`to_taffy`) si es de layout, o `paint.rs` si es de pintado.
4. Test en `core-protocol` (deserialización) y en `ui-engine` (layout/pintado).

## Añadir un evento

1. Variante en `EventKind` (Rust) y en `protocol.ts`.
2. Prop en `EVENT_PROPS` / `HANDLER_PROP` (`host-config.ts`) y en `EventProps` (`jsx.ts`).
3. Generarlo en `app-shell/src/app.rs` a partir de `WindowEvent` + `tree.hit_test`.

## Estilo de código

- **Rust:** edition 2024, `cargo fmt`, clippy sin warnings. `anyhow` en binarios y
  `thiserror` en librerías. Nada de `unwrap()` en rutas de runtime (en tests sí se permite).
- **TypeScript:** `strict`, `noUncheckedIndexedAccess`, `verbatimModuleSyntax`; imports
  relativos con extensión `.ts`; `import type` para tipos.
- Comentarios de código en inglés; documentación del repo (`*.md`) en español.
- Comenta el *porqué*, no el *qué*. Los TODO llevan fase: `TODO(phase-4): ...`.

## Versiones fijadas

deno_core 0.413 · winit 0.30 · taffy 0.16 · vello 0.12 (wgpu 30) · React 19.3 ·
react-reconciler 0.34 · Vite 8 · TypeScript 7 · Rust ≥ 1.91.
Antes de subir una versión mayor, revisa la API real en `~/.cargo/registry/src/` o en
`node_modules/@types/*`. Estas librerías cambian a menudo y la documentación online suele ir por detrás.

## Git

- No subas `target/`, `node_modules/` ni `dist/`.
- Commits pequeños, en imperativo, con el área como prefijo: `ui-engine: ...`, `renderer: ...`.
- Al completar un ítem de `TASKS.md`, márcalo como `[x]` en el mismo commit.
