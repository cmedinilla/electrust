# Electrust: roadmap

Leyenda: `- [x]` hecho en el scaffolding inicial · `- [ ]` pendiente.
Cada fase termina con un **criterio de salida** verificable.

---

## Fase 1: Fundación y pipeline de comandos (MVP "Hello Box")

**Objetivo:** el workspace compila, se abre una ventana, el bundle JS corre en deno_core
y un batch de nodos llega desde React al `ui-engine`.

- [x] Cargo workspace (`app-shell`, `js-runtime`, `ui-engine`, `core-protocol`) con dependencias centralizadas
- [x] pnpm workspace (`react-renderer`, `app-ui`) + `tsconfig.base.json` estricto, sin tipos DOM
- [x] `core-protocol`: `UiCommand` (`createNode`, `updateProps`, `appendChild`, `insertBefore`, `removeChild`, `setText`), `UiEvent`, `Style`
- [x] Tests que fijan el formato de cable JSON ⇄ Rust
- [x] `js-runtime`: extensión `electrust_ui` con `#[op2] op_commit_ui_batch` (un cruce por commit)
- [x] Bootstrap JS: `console`, `setTimeout`/`setInterval`, `performance.now`, `__electrust.onEvent`
- [x] Carga de bundle ES autocontenido (`load_main_es_module_from_code`)
- [x] `react-renderer`: `HostConfig` en modo mutación para `<box>`/`<text>`, batching en `resetAfterCommit`
- [x] Runtime JSX propio (`jsxImportSource`) con namespace `JSX` exclusivo de Electrust
- [x] `app-ui`: build de Vite en modo librería → `dist/app.js`
- [x] `app-shell`: ventana winit 0.30 (`ApplicationHandler`) + bucle JS no bloqueante en Tokio current-thread
- [x] Modo `--headless` (smoke test end-to-end sin GPU)
- [ ] CI (GitHub Actions): `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `pnpm typecheck`, `pnpm build`, `electrust --headless` en macOS/Linux/Windows
- [ ] Cachear el binario de V8 (`RUSTY_V8_ARCHIVE`/`sccache`) en CI
- [ ] GC de nodos nativos *detached* creados en renders descartados (concurrent mode / Suspense)
- [ ] Soporte de múltiples raíces / ventanas (`Container` por ventana en lugar de `activeContainer` global)
- [ ] Tests unitarios del `HostConfig` con un `NativeBridge` falso (vitest)
- [ ] Mapear stack traces de JS con el sourcemap de Vite

**Criterio de salida:** `pnpm build && cargo run -p app-shell -- --headless` imprime el árbol y termina con `OK`.

---

## Fase 2: Layout engine y renderizado 2D en GPU

**Objetivo:** el árbol se sincroniza con Taffy y se dibuja con Vello de forma incremental y fiel.

- [x] Espejo `SceneTree` ⇄ `TaffyTree` (crear, insertar, mover, eliminar subárboles)
- [x] Traducción `core_protocol::Style` → `taffy::Style` (size, min-size, padding, margin, gap, flex, align/justify)
- [x] Rects absolutos en coordenadas de ventana (px lógicos) + escalado DPI en el pintado
- [x] Rectángulos con `borderRadius`, `backgroundColor`, `borderWidth`/`borderColor` en Vello
- [x] Relayout solo cuando hay cambios o cambia el viewport (`generation`, `layout_dirty`)
- [ ] Opacidad real con `push_layer` (hoy se multiplica en el alpha de cada color)
- [ ] `overflow: hidden` / clipping con capas de Vello y radios
- [ ] Scroll containers (`overflow: scroll`) con offsets de Taffy
- [ ] CSS Grid (`display: grid`, `gridTemplateColumns`, ...) en el protocolo
- [ ] `position: absolute`, `inset`, `zIndex` (orden de pintado ≠ orden del árbol)
- [ ] `display: none` (y usarlo en `hideInstance` en lugar de opacity 0)
- [ ] Radios por esquina, sombras (`boxShadow` con blur de Vello), gradientes
- [ ] Damage tracking: re-codificar solo los subárboles sucios (`Scene` por nodo + `append`)
- [ ] Benchmarks (`criterion`): `apply_batch` + layout de 10k nodos
- [ ] Manejo de `device lost` y recreación de superficie

**Criterio de salida:** una pantalla de 1.000 nodos se redimensiona a 60 fps sin artefactos.

---

## Fase 3: Tipografía y texto

**Objetivo:** texto real, medido y rasterizado en GPU.

- [ ] Integrar `parley` (preferido, mismo ecosistema Linebender que Vello) o `cosmic-text`
- [ ] Sustituir `ui-engine/src/text.rs` por shaping real como `measure_function` de Taffy
- [ ] Componer los *runs* hijos de `<text>` en un único párrafo (rich text inline) en lugar de flex-row
- [ ] Dibujar glifos con `Scene::draw_glyphs` (fuentes del sistema vía `fontique`)
- [ ] Propiedades: `fontFamily`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`, `color`
- [ ] Herencia de estilos de texto de `<text>` anidados
- [ ] Caché de layouts de párrafo por (texto, estilo, ancho máximo)
- [ ] Carga de fuentes empaquetadas (`@font-face` equivalente en el protocolo)
- [ ] Emoji / fallback de fuentes / BiDi / CJK
- [ ] Selección de texto y caret (base para `<input>`)

**Criterio de salida:** el contador muestra "Clicks: N" con glifos nítidos en pantallas HiDPI y el layout coincide con la medición.

---

## Fase 4: Sistema de eventos e interactividad (hit-testing)

**Objetivo:** modelo de eventos completo y predecible, al estilo DOM/React Native.

- [x] Hit-testing espacial sobre los rects de Taffy (orden de pintado, hijos de atrás hacia delante)
- [x] `click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave` desde winit
- [x] Despacho a handlers React con prioridad *discrete* + `flushSyncWork`
- [ ] Bubbling y capture (`onClickCapture`, `stopPropagation`, `preventDefault`) en JS a partir del hit path
- [ ] Guardar un `v8::Global<v8::Function>` del dispatcher en lugar de `execute_script` por evento
- [ ] `pointerMove` con *coalescing* por frame y prioridad *continuous*
- [ ] Rueda / trackpad → scroll containers
- [ ] Teclado: `keyDown`/`keyUp`, IME (`WindowEvent::Ime`), foco y `tabIndex`
- [ ] Cursores (`cursor: pointer`) vía `Window::set_cursor`
- [ ] Hit-testing respetando `borderRadius`, clipping y `pointerEvents: none`
- [ ] Índice espacial (grid uniforme o R-tree) para árboles grandes
- [ ] Gestos: doble clic, arrastre, captura de puntero

**Criterio de salida:** un formulario con botones, foco por teclado y lista con scroll funciona sin acceder a ninguna API del DOM.

---

## Fase 5: Developer Experience (DX) y producción

**Objetivo:** ciclo de desarrollo rápido y binarios distribuibles.

- [ ] Hot reload: `vite build --watch` + watcher en Rust (`notify`) que recrea el `JsRuntime` y reaplica el árbol
- [ ] React Fast Refresh real: servidor de Vite + module loader HTTP en deno_core (`ModuleLoader` propio)
- [ ] Overlay de errores nativo (errores de JS/batch pintados en la ventana)
- [ ] Integración con React DevTools (backend por WebSocket)
- [ ] Empaquetado del bundle y assets en el binario (`include_bytes!` / `build.rs`)
- [ ] Snapshot de V8 (`JsRuntimeForSnapshot`) con React precargado para arranque < 100 ms
- [ ] V8 en hilo dedicado + `EventLoopProxy` (el pintado nunca espera a JS)
- [ ] Accesibilidad con `accesskit` + `accesskit_winit` (roles, labels, árbol a partir del `SceneTree`)
- [ ] APIs nativas vía ops: diálogos de archivo, portapapeles, menús, bandeja, notificaciones
- [ ] Modelo de permisos/capacidades para las ops expuestas a JS
- [ ] CLI `create-electrust-app` + plantillas
- [ ] Firma y notarización (macOS), MSI/MSIX (Windows), AppImage/deb (Linux)
- [ ] Medición del binario final y del consumo de memoria frente a Electron/Tauri

**Criterio de salida:** `pnpm dev` refleja cambios de TSX en la ventana en menos de 1 s, y `pnpm release` produce un binario firmado de un solo archivo.
