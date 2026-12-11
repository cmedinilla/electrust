# Vendored crates

Third-party crates that Electrust patches. The root `Cargo.toml` applies them through
`[patch.crates-io]` and excludes `vendor/` from the workspace, so `cargo fmt` and
`clippy -D warnings` do not run on upstream code.

## `vello_encoding` 0.12.0

**Why:** Vello 0.12 sizes seven GPU "bump" buffers with hard-coded constants
(`BufferSizes::new` in `src/config.rs`), picked for Vello's stress-test scenes. They take
165 MiB for every renderer, whatever the scene. Vello has no API to change them. See
`openspec/specs/rendering/spec.md` (Bounded rasterization memory) and `bench/README.md`.

**Upstream:** the crates.io release `vello_encoding` 0.12.0
(`~/.cargo/registry/src/*/vello_encoding-0.12.0`), copied unchanged except for the
changes below. Every change sits between `Electrust patch` comments.

- `src/config.rs`:
  - A process-wide `BUMP_BUFFER_SHIFT` (an `AtomicU32`, 0 by default) with
    `set_bump_buffer_shift(u32)` (clamped to `MAX_BUMP_BUFFER_SHIFT`, 8) and
    `bump_buffer_shift()`.
  - `bump_buffer_capacity()`: the current bump buffer lengths as a
    `BumpAllocatorMemory`, the same type `Scene::bump_estimate` returns.
  - In `BufferSizes::new`, `bin_data`, `tiles`, `lines`, `seg_counts`, `segments`,
    `blend_spill` and `ptcl` get upstream's length shifted right by the shift, and never
    fewer than 1024 elements. With shift 0 the sizes are exactly upstream's.
  - A `bump_shift_tests` test module.
- `src/lib.rs`: re-exports the four new items next to the other `config` exports.

Nothing else differs. To see the full diff:

```bash
diff -ru ~/.cargo/registry/src/index.crates.io-*/vello_encoding-0.12.0 vendor/vello_encoding
```

To run the vendored tests (it is not a workspace member):

```bash
cargo test --manifest-path vendor/vello_encoding/Cargo.toml --target-dir target/vendor --lib bump_shift
```

**On every `vello` bump:** replace this directory with the matching `vello_encoding`
release from the registry, re-apply the changes above (check first whether upstream now
sizes these buffers itself, in which case drop the patch), and run the stress test
(`cargo test -p app-shell -- --ignored stress`).
