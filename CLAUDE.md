# CLAUDE.md

Project instructions live in `AGENTS.md`, the single source shared with other agents:

@AGENTS.md

## Claude Code notes

- Write all documentation, code and comments in English, even when the conversation is in another language.
- Read `ARCHITECTURE.md` and the relevant `openspec/specs/*/spec.md` before changes that span crates or the JS⇄Rust boundary.
- For new features or behavior changes, use the OpenSpec skills (`/openspec-propose`, `/openspec-apply-change`, `/openspec-archive-change`) installed in `.claude/skills/`.
- Verify with `pnpm check && pnpm smoke`. Do not open the window
  (`cargo run -p app-shell`) to validate: `--headless` covers the same pipeline without
  a GPU and exits on its own.
- The first `js-runtime` build is slow because it downloads and links V8. Use long
  timeouts and don't cancel it on the assumption that it hung.
- If a deno_core, Taffy, Vello or wgpu API doesn't compile as expected, read the source
  in `~/.cargo/registry/src/*/<crate>-<version>/` rather than guessing.
- Never hand-edit `Cargo.lock` or `pnpm-lock.yaml`.
