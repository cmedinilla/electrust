# CLAUDE.md

Las instrucciones del proyecto están en `AGENTS.md` (fuente única, compartida con otros agentes):

@AGENTS.md

## Notas específicas para Claude Code

- Lee `ARCHITECTURE.md` antes de cambios que crucen crates o la frontera JS⇄Rust.
- Verifica con `pnpm check && pnpm smoke`. No abras la ventana (`cargo run -p app-shell`)
  para validar: `--headless` cubre el mismo pipeline sin GPU y termina solo.
- La primera compilación de `js-runtime` tarda (descarga y enlaza V8). Usa timeouts
  largos y no la canceles pensando que se ha colgado.
- Si una API de deno_core, Taffy, Vello o wgpu no compila como esperabas, consulta el
  código fuente en `~/.cargo/registry/src/*/<crate>-<versión>/` en lugar de suponer.
- No modifiques `Cargo.lock` ni `pnpm-lock.yaml` a mano.
