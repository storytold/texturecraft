# Integration tests and CI

The engine and UI integration tests share one `it` executable per crate. This
avoids compiling and linking the same crate dependencies into a separate
executable for every feature. Feature modules keep their own helpers and tests.
When adding a file under `tests/it/`, register it with `mod name;` in that
folder's `main.rs` so Cargo runs it.

Run a feature module with a test-name filter, for example:

```sh
cargo test -p texturecraft-engine --test it bake::
```

For faster optimized local verification, run the same workspace tests and doctests
with the `verify` profile:

```sh
cargo test --workspace --profile verify
```

`verify` inherits the release profile's optimization level and runtime checks, but
uses 16 codegen units and `lto = false`. Cargo retains thin LTO within each crate
without repeating cross-crate LTO for every test executable. The existing test
selection and ignore attributes still apply. Keep the target directory between
runs so Cargo can reuse unchanged build artifacts.

To compile the normal application binaries alongside the test binaries before
running them:

```sh
cargo build --workspace --bins --tests --profile verify
cargo test --workspace --profile verify
```

This profile is for local verification. Use `--release` for release validation and
performance measurements; its compiler settings remain unchanged. The regular
debug test profile and CI gates also remain unchanged.

The standalone engine `session` target and UI `ui_snapshots` target remain
available for the commands in `AGENTS.md`. Existing ignore attributes are
unchanged. Tests in the shared executable can run concurrently across modules;
keep temporary paths unique and avoid changing process-wide state.

CI continues to use the shared gate workflow and `cargo xtask ci` on Ubuntu and
Windows: formatting, Clippy, workspace tests (including doctests), layering and
isolated per-package WebAssembly checks. The caller disables the shared
workflow's optional tool installation because this gate uses `cargo test` and
does not use nextest.

## GPU parity checks

For changes to pixel output, exercise the normal caller with GPU compositing enabled.
Check which backend handled the operation, then compare the affected pixels with the CPU
reference using the operation's tolerance. A useful example is
`headless_renders_composite_layers_on_the_gpu` in the [headless renderer](../crates/automation/src/render.rs).
For fallback changes also exercise a device failure and an unsupported input. The
[brush session tests](../crates/engine/tests/session.rs) cover the difference at stroke start.

The [GPU parity workflow](../.github/workflows/gpu-parity.yml) runs a
[focused script](../.github/scripts/gpu-parity.sh) on Ubuntu's Vulkan software adapter
(Lavapipe) and a folder comparison on Windows' Microsoft Basic Render Driver (DX12/FXC).
The script rejects skipped GPU assertions. For claims about hardware speed, memory pressure
or a particular driver, record the physical adapter, backend and workload actually exercised.
Compare end-to-end time and peak RAM and VRAM under the same conditions. If a memory figure
counts cached resources only, label it as such so readers can distinguish it from total usage.
