# Electrust: arquitectura

Runtime de escritorio ligero que ejecuta UIs **React + TypeScript** sin Chromium ni
WebView: el bundle de Vite corre en un **isolate V8 embebido (`deno_core`)**, el layout
lo calcula **Taffy** (Flexbox/Grid) y el pintado va directo a GPU con **Vello / WGPU**
sobre una ventana **winit**.

```
┌──────────────────────── proceso único, hilo principal ────────────────────────┐
│                                                                               │
│  packages/app-ui (React)                                                      │
│        │ JSX <box>/<text>                                                     │
│  packages/react-renderer (react-reconciler HostConfig)                        │
│        │ acumula UiCommand[] durante render + commit                          │
│        │ resetAfterCommit → Deno.core.ops.op_commit_ui_batch(batch)  (1 cruce) │
│ ───────┼──────────────────────── frontera V8 ⇄ Rust ───────────────────────── │
│  crates/js-runtime   (deno_core, extensión `electrust_ui`)                    │
│        │ BatchQueue (Rc<RefCell<Vec<UiBatch>>>)                                │
│  crates/app-shell    (winit ApplicationHandler: orquestador)                  │
│        │ drain() → apply_batch()                                              │
│  crates/ui-engine    SceneTree ⇄ TaffyTree → LayoutRect → vello::Scene        │
│        │                                                                      │
│  crates/app-shell/gpu.rs  Vello Renderer → textura → blit → swapchain (WGPU)  │
│                                                                               │
│  Entrada: winit → hit_test (ui-engine) → UiEvent → __electrust.dispatchEvent  │
│           → handler React → setState → nuevo commit → nuevo batch             │
└───────────────────────────────────────────────────────────────────────────────┘
```

## Crates y paquetes (separación de responsabilidades)

| Unidad | Responsabilidad | Depende de | NO conoce |
|---|---|---|---|
| `core-protocol` | Contrato JS⇄Rust: `UiCommand`, `UiBatch`, `UiEvent`, `Style`, `Color`, `Dimension` | `serde` | V8, Taffy, Vello, winit |
| `ui-engine` | Árbol de escena retenido, sincronización con Taffy, layout absoluto, hit-testing, codificación de `vello::Scene` (CPU) | `core-protocol`, `taffy`, `vello` | V8, ventanas, event loops, GPU device |
| `js-runtime` | `JsRuntime` de deno_core, extensión `electrust_ui` (ops + bootstrap JS), carga del bundle, `tick()` no bloqueante, despacho de eventos | `core-protocol`, `deno_core` | Taffy, Vello, winit |
| `app-shell` | Binario `electrust`: ventana winit, superficie WGPU, renderer Vello, bucle de eventos, orquestación | todos | — |
| `react-renderer` | `HostConfig` de `react-reconciler`, batching de mutaciones, enrutado de eventos a handlers, runtime JSX propio | `react-reconciler` | Rust (solo vía `bridge.ts`) |
| `app-ui` | App de ejemplo (contador) | `react-renderer`, `react` | — |

Reglas:

* Las dependencias apuntan hacia `core-protocol`; ningún crate de dominio depende de `app-shell`.
* `ui-engine` y `js-runtime` no se conocen entre sí: `app-shell` mueve los datos de uno a otro.
* `ui-engine` traduce `core_protocol::Style` → `taffy::Style` y → brochas de Vello. Así el
  contrato JS no se rompe cuando Taffy/Vello cambian su API (Taffy 0.16 ya cambió
  `AlignItems` de enum a struct, y no afectó al protocolo).
* `wgpu` no es dependencia directa: se usa `vello::wgpu` para evitar desajustes de versión.

## Flujo de datos

### 1. Render inicial

1. `app-shell` crea un runtime Tokio *current-thread* y entra en su contexto (`tokio.enter()`):
   V8 programa tareas diferidas sobre Tokio, así que el isolate tiene que crearse dentro.
2. `UiRuntime::new()` registra la extensión `electrust_ui`. Su `bootstrap.js` instala
   `console`, `setTimeout`/`setInterval` (sobre los timers nativos de deno_core),
   `performance.now` y `globalThis.__electrust` (puente de eventos).
3. `load_bundle_file("packages/app-ui/dist/app.js")` evalúa el módulo ES autocontenido.
   React crea instancias, el `HostConfig` encola `createNode`/`setText`/`appendChild`
   y en `resetAfterCommit` envía **un único array** a `op_commit_ui_batch`.
4. El op deserializa (`#[serde] UiBatch`) y lo deja en la `BatchQueue`.
5. Al crear la ventana (`resumed`), `app-shell` vacía la cola, aplica los batches al
   `SceneTree` y pide un redraw.
6. `RedrawRequested`: `compute_layout(viewport)` (solo si hay cambios o cambió el
   viewport) → `paint(scene, scale)` → `Gpu::render` (Vello → textura intermedia → blit
   → `queue.present`).

### 2. Interacción (bucle completo)

```
winit MouseInput(Released) ─► SceneTree::hit_test(x, y, Click)
  ─► UiRuntime::dispatch_event(UiEvent{target, kind:"click", ...})
  ─► __electrust.dispatchEvent ─► createRoot listener ─► instances.get(target).props.onClick
  ─► reconciler.discreteUpdates(handler) + flushSyncWork()   (commit síncrono)
  ─► resetAfterCommit ─► op_commit_ui_batch([...])          (1 cruce V8→Rust)
  ─► app-shell.sync_tree() ─► apply_batch ─► request_redraw ─► layout + paint
```

Al usar prioridad *discrete*, el commit ocurre antes de volver a Rust, así que la
actualización llega en la misma iteración de winit en la que se hizo el clic.

### 3. Event loop y threading

* **Todo vive en el hilo principal**: macOS exige ventanas en el main thread y
  `JsRuntime` es `!Send`. Sin hilos no hay locks en el camino crítico (`Rc<RefCell>`).
* En `about_to_wait`, `app-shell` hace `tokio.block_on(yield_now(); poll_event_loop)`:
  un turno **no bloqueante**. El `yield_now` deja que Tokio procese los timers vencidos.
* Si JS sigue teniendo trabajo pendiente (`JsLoopState::Busy`), el bucle vuelve a
  despertar en 4 ms (`ControlFlow::WaitUntil`); si está ocioso, `ControlFlow::Wait`
  (0 % CPU en reposo).
* **Evolución prevista** (Fase 5): pasar V8 a un hilo dedicado con canales
  (`UiBatch` → main, `UiEvent` → JS) y un `EventLoopProxy` para despertar winit, de
  modo que un JS lento nunca bloquee el pintado ni el redimensionado.

## Decisiones (ADR resumidas)

**ADR-001: batching por commit.** Un op por nodo costaría un cruce V8⇄Rust por
mutación. Se acumula todo y se envía una vez en `resetAfterCommit`. Las mutaciones de
la fase de render (`createInstance`, `appendInitialChild`) también se encolan: los nodos
quedan *detached* hasta que el commit los cuelga de un padre adjunto.

**ADR-002: codificación del puente (serde_v8 hoy, binario mañana).** `#[serde] UiBatch`
es simple y está tipado, y para el MVP sobra. Si el profiling lo pide, se pasará a un
`Uint32Array` empaquetado con una tabla de strings, sin cambiar la semántica del
protocolo (los tests de `core-protocol` fijan el formato de cable).

**ADR-003: IDs asignados en JS.** Un contador monotónico en JS evita round-trips para
obtener IDs. El ID `0` (`ROOT_NODE_ID`) está reservado para el contenedor raíz nativo.

**ADR-004: props completas en `updateProps`.** React 19 ya no calcula `updatePayload`;
`commitUpdate` recibe las props nuevas. El renderer solo cruza el puente si cambió
algo serializable (style superficial, `testID` o la *presencia* de handlers). Los
handlers nunca salen de JS: solo se anuncian en `listeners`, y así el hit-testing
descarta nodos no interactivos.

**ADR-005: runtime JSX propio.** `@types/react` ya define `<text>` como elemento SVG.
En lugar de aumentar el `JSX` global, el paquete expone `jsx-runtime` con su propio
namespace `JSX` (solo `<box>` y `<text>`), activado con
`"jsxImportSource": "@electrust/react-renderer"`. Como efecto secundario, `<div>` da error de compilación.

**ADR-006: defaults estilo React Native.** `flex-direction: column`, `flex-shrink: 0`;
`<text>` usa fila con wrap para sus *runs*. Es más predecible para UIs de app que CSS.

**ADR-007: errores de batch no fatales.** `apply_batch` salta comandos inválidos, los
registra y devuelve `Vec<EngineError>`: una mutación corrupta no tumba la UI.

**ADR-008: bundle autocontenido.** Vite en modo librería genera un único módulo ES
(React incluido, `process.env.NODE_ENV` sustituido con `define`). El lado nativo usa
`load_main_es_module_from_code` sin module loader: no hay resolución de imports en runtime.

## Estado actual de los subsistemas

| Subsistema | Estado |
|---|---|
| Protocolo + tests de formato de cable | ✅ |
| Extensión deno_core, timers, consola, puente de eventos | ✅ (test de round-trip) |
| SceneTree + Taffy + hit-testing | ✅ (tests unitarios) |
| Pintado de rectángulos redondeados, bordes, opacidad (en alpha) | ✅ básico |
| Texto | ⚠️ medición aproximada (`text.rs`) y barras *placeholder* en lugar de glifos (Fase 3) |
| Eventos click / pointer down/up / enter/leave | ✅ básico, sin bubbling |
| HMR, empaquetado de assets, accesibilidad | ⏳ Fase 5 |

## Requisitos de toolchain

* Rust **≥ 1.91** (deno_core 0.413 usa `TypeId::of` en contexto `const`). Probado con 1.100.1.
* Node ≥ 22, pnpm 12.
* La primera compilación descarga el binario estático precompilado de V8 (crate `v8`), de unos 100 MB.

## Comandos útiles

```bash
pnpm install && pnpm build                       # bundle → packages/app-ui/dist/app.js
cargo run -p app-shell                           # ventana
cargo run -p app-shell -- --headless             # smoke test sin GPU (CI)
ELECTRUST_DUMP_TREE=1 cargo run -p app-shell     # imprime el árbol en cada frame con cambios
RUST_LOG=debug cargo run -p app-shell            # logs detallados (incluye console.* de JS)
cargo test --workspace && pnpm typecheck
```
