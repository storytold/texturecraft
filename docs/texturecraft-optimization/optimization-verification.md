# TextureCraft performance baselines and verification

Use two comparisons. Measure each change against its immediate predecessor to isolate its cost. Compare the integrated branch with the fixed post-merge SHA to measure the cumulative result and detect behavior drift. Use the same release workload and check its output, execution route and resource ownership on both sides. Record defects reproduced on the base separately and identify any the change depends on. [Targeted verification proposed in #991](https://github.com/storytold/texturecraft/pull/991/files) · [Craft testing standard](https://github.com/storytold/craft-contrib/blob/main/standards/testing.md)

## Baseline workloads

Use the bundled Material Ball, built-in analytic meshes and small project fixtures first. Pin provenance, settings and input hashes for representative older files and larger corpora when needed. Give large or synthetic cases a named workload and record the steps and reference output. [Sample project](../../assets/samples/README.md) · [Clean-room fixture rules](https://github.com/storytold/craft-contrib/blob/main/standards/clean-room.md)

| Workload | Exercise | Record |
| --- | --- | --- |
| Small interactive paint | 2K on a low-triangle mesh. Run short and sustained 2D and 3D drags through the real frame loop, then commit. | Input to first visible dab, frame P50 and P95, release-to-commit and the next frame, CPU/GPU route and touched tiles. |
| Larger interactive edit | 4K Material Ball and 8K set under paint, erase, mask edits, filters, smudge or path previews. Repeat with a dependency on an anchor, resource or baked map. | Cold and warm preview, CPU/GPU/hybrid route, filter fields and copies, upload and readback bytes, workspace peak and post-cancel live bytes. |
| Compositing and residency | Compare small point edits, neighborhood effects and a whole stack on multiple sets and a UDIM project with seams and overlaps. Switch sets, windows and view modes. Exercise CPU, hybrid, GPU-only and limited adapters. Test Auto and a user memory cap where supported. | Dirty/evaluated/padded tile counts, shader compile, upload, GPU elapsed, first useful display, full settle, retained CPU/GPU bytes and fallback reason. |
| Resize, history and replacement | 2K to 4K and 8K with recorded strokes. Undo and redo. Replace the mesh or project, and deliver old worker results after a same-project edit and a cross-project swap. | Time to usable state, replay equivalence, history changes, peak at allocation and retry, and owner retained after cleanup. |
| Bake and rendering | Analytic plane and cube, then a representative high/low-poly pair with cage, part matching and several map types. Render a fixed camera with the same resolution and sample budget in raster and path-trace modes. | Build, trace, apply and display stages, rays or samples per second, image/map error and resource high-water. |
| Project I/O and batch | Open, save and reopen an older and a current `.tcraft`, including a large resource-heavy project. Import dense geometry, update linked maps and export a multi-set package. Run equivalent engine, GUI and CLI/MCP operations where supported. | Time to open/use, bytes allocated and written, child-process cost where applicable, round-trip content, errors and file side effects. |
| UI and web | Cold start, idle, scroll and switch between layers and library items, edit long lists and restore layout. Exercise the browser with WebGPU and forced WebGL2, including save/open and a CPU-heavy operation. | First interactive frame, idle repaint/profile, visible preview churn, frame stalls, browser memory growth and packaged wasm size. |

### First three measurements

- **2K stroke.** Fix the mesh, camera, brush and coordinates and verify the stroke leaves visible paint. Desktop `debug.paintTest` drives the 3D engine stroke at constant pressure. Read `debug.frames` once after the commit and following frame. It drains the samples and reports average, P95 and maximum frame intervals and CPU stages. Drive the 2D viewport and pressure-sensitive cases through real pointer or pen events. For first-visible-dab latency, match the input timestamp to the first presented frame containing changed stroke pixels. Use individual frame intervals for P50. [Desktop profiler](../../crates/ui-egui/src/profile.rs) · [Viewport input](../../crates/ui-egui/src/viewport.rs)
- **4K mask edit.** Open a fresh copy of the bundled 1K Material Ball, resize the selected set to 4096, let the viewport settle, then add a fill with a black mask, a paint effect and a blur. Record the set, effect order, blur radius and dab coordinates. Compare preview, commit, undo and redo, including the displayed pixels and the route for that set. The existing `bench_filtered_mask_edits` provides a separate 1K plane measurement ending when CPU display tiles are ready. [Bundled sample](../../assets/samples/README.md) · [Mask benchmark](../../crates/engine/tests/it/perf.rs)
- **8K resize and replacement.** Start a fresh process with a 2K project and recorded paint. Measure `textureSet.resolution` and, for the desktop worker, measure from preparation through `apply_resize`. Capture live owners before, during and after the operation. Repeat with a same-project edit that triggers a retry and a replacement project that rejects the old result. Use `bench_8k_resize` for stage timings. After the final resize it builds an extra 8K UV G-buffer and dilation map alongside the live session. The two extra G-buffer arrays alone total 768 MiB, so a peak taken across the entire benchmark cannot identify the resize peak. [Resize path](../../crates/engine/src/set_cmds.rs) · [Resize benchmark](../../crates/engine/tests/it/perf.rs) · [G-buffer storage](../../crates/geom/src/gbuffer.rs)

## Project size and save costs

- **Layer count.** Replay the same dab in a settled 2K project with 8, 16 and 32 hidden fills below the active paint layer. Compare input-to-visible time on the same route and verify the pixels after commit and undo. [2K stroke replay](#first-three-measurements)
- **Native save.** Generate the embedded-resource fixture below and use the same file and filesystem for both builds. The recorded 138 MiB round trip includes CLI startup, opening the archive and saving through the temporary file's sync and rename. Check the project metadata and binary payloads after timing. [Archive workload](optimization-followthrough.md#large-projects-and-mesh-import) · [Native save path](../../crates/formats/src/project_file/mod.rs)

### Reproduce the native-save fixture

Use CPython 3.9+ with assertions enabled for both blocks. Run the first from the repository root. It copies the shipped Material Ball and adds eight original 2048 × 2048 RGBA8 images generated from seeds 0 through 7. The two SHA-256 checks identify the source archive and the concatenated pixel rows in seed order. The output ZIP uses fixed timestamps. [Sample provenance](../../assets/samples/README.md)

```python
import json
import random
import struct
import tempfile
import zlib
from hashlib import sha256
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo

sample = Path("assets/samples/Material Ball.tcraft")
assert sha256(sample.read_bytes()).hexdigest() == "47f106308c1cb9031b6b77377b936035f41911b42869c64aad78dc137fade18a"
folder = Path(tempfile.mkdtemp(prefix="texturecraft-save-")).resolve()
fixture = folder / "resources.tcraft"

def entry(name):
    info = ZipInfo(name, (1980, 1, 1, 0, 0, 0))
    info.create_system = 3
    return info

def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

pixels = sha256()
with ZipFile(sample) as source, ZipFile(fixture, "x") as target:
    for name in source.namelist():
        target.writestr(entry(name), source.read(name), compress_type=ZIP_DEFLATED, compresslevel=1)
    for seed in range(8):
        rng = random.Random(seed)
        encoder = zlib.compressobj(1)
        png = bytearray(b"\x89PNG\r\n\x1a\n")
        png.extend(chunk(b"IHDR", struct.pack(">IIBBBBB", 2048, 2048, 8, 6, 0, 0, 0)))
        for _ in range(2048):
            row = rng.randbytes(2048 * 4)
            pixels.update(row)
            block = encoder.compress(b"\0" + row)
            if block:
                png.extend(chunk(b"IDAT", block))
        png.extend(chunk(b"IDAT", encoder.flush()))
        png.extend(chunk(b"IEND", b""))
        target.writestr(entry(f"resources/calibration-{seed}.png"), png, compress_type=ZIP_STORED)

assert pixels.hexdigest() == "bd86466a63007058b6ac93c33823377e51024217dca3f9d78c3f3c2817476e34"
batch = {"open": str(fixture), "steps": [], "save": str(folder / "saved.tcraft")}
(folder / "roundtrip.json").write_text(json.dumps(batch), encoding="utf-8")
print(folder)
```

The original benchmark recorded 144,579,691 bytes. With CPython 3.14.10 and zlib runtime `1.3.1.zlib-ng`, this recipe reproduces that size with archive SHA-256 `bd3f6a32153d4a501e76cd9302099d94df21d5a7c2fae39d98e1bb6516577b11`. Other compressors can encode the same pixels differently. Reuse the generated file for both builds.

In the printed scratch directory, set `TC_BENCH_CLI` to the absolute path of the baseline release executable and run the next block. Then set it to the candidate executable and run the whole block again. Each run removes the previous output, requires a successful CLI exit and opens the newly written archive. Only the CLI run is timed.

Compare the member names, all 22 binary payloads and the parsed project metadata. The save fills in one display setting and four defaults for each of the sample's two texture sets. Apply those defaults to the source before comparing. Object key order and whitespace may vary. Layer order, IDs and settings must match. [Project defaults](../../crates/core/src/project.rs) · [Bake sync defaults](../../crates/core/src/bake/bake_sync.rs)

```python
import json
import os
import subprocess
from hashlib import sha256
from pathlib import Path
from time import perf_counter
from zipfile import ZipFile

cli = os.environ["TC_BENCH_CLI"]
output = Path("saved.tcraft")
output.unlink(missing_ok=True)
start = perf_counter()
subprocess.run([cli, "batch", "--no-prefs", "--threads", "8", "roundtrip.json"], check=True)
elapsed = perf_counter() - start

with ZipFile("resources.tcraft") as source, ZipFile(output) as saved:
    assert sorted(saved.namelist()) == sorted(source.namelist()), "archive members changed"
    for name in source.namelist():
        if name != "project.json":
            assert sha256(saved.read(name)).digest() == sha256(source.read(name)).digest(), name
    expected = json.loads(source.read("project.json"))
    actual = json.loads(saved.read("project.json"))

expected["display"].setdefault("ior_specular", False)
for texture_set in expected["texture_sets"]:
    texture_set.setdefault("format_precision", False)
    texture_set.setdefault("height_to_normal", "Smooth")
    texture_set.setdefault("uv_padding", "Space2d")
    texture_set["bake"].setdefault("sync", {
        "common": True,
        "maps": ["Normal", "WorldNormal", "Id", "AmbientOcclusion", "Curvature", "Position", "Thickness", "Height", "BentNormal", "Opacity"],
    })
assert json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True), "project.json changed"
print(f"Verified save in {elapsed:.3f} s")
```

## TextureCraft cache replays

- **Layer reuse.** On a build with GPU layer caching, paint above a blurred layer on an 8K sphere, edit the lower blur, then undo. Count pages reused or rebuilt, time the first correct frame and compare it with a fresh composite. Vangel observed four upper-layer edits retaining all 4,096 ready pages. [CPU cache reference](../../crates/compose/tests/it/cache_and_instances.rs) · [Layer-cache measurements in #1002](https://github.com/storytold/texturecraft/pull/1002)
- **Pipeline reuse after restart.** Use the release compositor benchmark on a Vulkan adapter with pipeline cache support. It opens the desktop compositor's disk cache and supplies it to each timed pipeline creation. Set `TC_BENCH_PIPELINE_CACHE` to the absolute path of a private, empty scratch directory. Give each process the same initial driver cache state or disable the driver's disk cache for all runs (`__GL_SHADER_DISK_CACHE=0` on NVIDIA). [Benchmark](../../crates/render/src/composite_pipeline/mod.rs) · [Desktop cache setup](../../crates/ui-egui/src/shader_compile_notice.rs)

In the verification checkout, insert this diagnostic immediately before the final `Some(Self { ... })` in `DiskPipelineCache::open`, after it handles validation errors. Here `snapshot` holds the checksum-validated payload from the file this process read. `cache` is the handle the benchmark will use, including when the driver falls back to an empty cache. The comparison runs before the first timed pipeline creation. [Disk cache open and fallback](../../crates/render/src/pipeline_cache/disk_pipeline_cache.rs)

```rust
#[cfg(test)]
if app_version == "bench" {
    let live = cache.get_data();
    let matches = snapshot.is_some() && live.as_deref() == snapshot;
    eprintln!(
        "CACHE {} saved={:?} live={:?} matches={matches}",
        path.display(), snapshot.map(|bytes| bytes.len()), live.as_ref().map(Vec::len)
    );
}
```

Run the command once to populate the directory and record the snapshot's path and SHA-256. Verify the digest before starting the second process in the same directory, with no other writers. Run a third process with a new empty directory as a control. Use the same instrumented release build and adapter for all three.

```sh
cargo test --locked -p texturecraft-render --release --lib -- --ignored --exact gpu_composite::pipelines::tests::bench_cold_pipeline_compile --nocapture
```

Record the `ADAPTER` and `CACHE` lines for all three processes. The empty runs should show `saved=None` and establish the live byte count of a fresh cache. Count the restart as verified only if its path matches the cold snapshot, `matches=true` and its live payload is larger than both empty controls. That proves the returned handle held the saved, nonempty payload before the benchmark compiled anything with it. If the driver cannot export comparable bytes, or any check fails, record snapshot acceptance as unverified. Compare matching `COMPILE` lines and `TOTAL pipeline compiles` to quantify the effect of verified reuse.

The 128 × 128 CLI render that took 0.83 s cold and 0.28 s after restart used the cache-enabled headless path in #1004. Those figures measure CLI launch through PNG output on that revision. [Headless cache setup in #1004](https://github.com/storytold/texturecraft/blob/7be8c12c8648424a8cbe4f1d21797511395ed899/crates/render/src/headless.rs#L159-L182) · [Reported CLI measurements](https://github.com/storytold/texturecraft/pull/1004)

## Release comparison procedure

1. Build each comparison pair with the same toolchain, dependency revisions, target and production profile. Use native `--release` and the packaged `wasm-release` build for browser measurements. Record OS, CPU, RAM, thread counts, GPU, driver and backend, adapter limits, window size and scaling, settings, seeds and build SHA. Use isolated data folders and equivalent CPU, shader, input file and driver cache conditions. Measure first launch, first operation and warm steady state separately.
2. Alternate baseline and candidate runs on each machine and keep per-run data. Start with five paired runs for steady workloads and increase samples if variation masks the result. Collect enough interactive frames and operations to report P95 meaningfully, and report medians and spread for cold single operations. Use the same input events, map/ray/sample settings, thread counts and file-work reserve. Profile one and several threads separately when changing parallel work. Report small and large loads to catch crossover regressions.
3. For GPU work, record CPU preparation and submission time, device execution time and time to visible output separately. Use GPU timestamps where supported or a native profiler. Label a CPU-clock interval from submission to fence completion as host elapsed time. Account for work already queued and keep benchmark waits outside the regular frame path. Record transfers, readbacks and command/pass counts. Collect physical adapter measurements for speed and software adapter results for correctness. [wgpu 30 timestamp and adapter features](https://docs.rs/wgpu/30.0.0/wgpu/struct.Features.html)
4. For CPU work, record elapsed time and, when threading changes, total CPU time across workers. Use existing stage timings and counters for expensive calls, bytes copied and unique allocations. Profile memory bandwidth or cache misses where the counters are available. Track peak live bytes and retained allocations after cancel, close, history pruning or replacement. Use weak references, drop probes or live counters to distinguish ownership from allocator page retention. Wait for GPU submissions and mapped buffers to complete before taking post-cleanup counts. Track driver or process VRAM separately from logical resource bytes and account for unified memory when comparing them.
5. Before changing the CPU reference or sharing a helper across routes, capture expected output on the fixed baseline. Keep representative decoded channel pixels, document and archive metadata, and observable command ordering with the input and settings. Compare each affected route with this independent record. Use exact equality where the contract requires it. For floating-point comparisons choose per-channel tolerances before tuning and check worst pixels, seams, coverage and normal angle. For stochastic rendering hold the sample budget and seed fixed where supported and compare convergence. Reopen saved files in a fresh session or their supported consumer.

Record both SHAs, workload, hardware, actual route, cache state, sample count, available timing statistics, transfer and allocation counts, output agreement and outstanding coverage. Accept a change when its gain is repeatable beyond run-to-run variation and its effect on secondary workloads is understood. If throughput improves while interactive latency or memory regresses beyond that variation, quantify both on the affected hardware and narrow or drop the change unless the tradeoff is accepted. Keep wall-clock results in the release evidence. Use deterministic work counts or invariants in correctness tests.

## Existing commands and instrumentation

Use the post-merge pre-PR guide for current names and recheck test filters with `--list` before an exact run. These commands start from the documented checks and existing harnesses.

```sh
# Standard checks for the task
cargo fmt --all -- --check
cargo test --locked -p "$crate" --release
cargo clippy --locked -p "$crate" --all-targets -- -D warnings
cargo xtask layers
cargo xtask wasm
cargo test --locked -p texturecraft-engine --test session panic_hunt

# Focused GPU correctness on Linux with Lavapipe or Windows with Basic Render Driver
bash .github/scripts/gpu-parity.sh
bash .github/scripts/gpu-parity.sh --dx12-fxc

# Release measurements and an ownership soak
cargo test --locked -p texturecraft-paint --release --lib -- --ignored --exact raster::tests::benchmark_silhouette_stamps --nocapture
cargo test --locked -p texturecraft-render --release --lib bench_gather_filters -- --ignored --nocapture --test-threads=1
cargo test --locked -p texturecraft-engine --release --test it perf::bench_8k_stroke_end -- --ignored --nocapture
cargo test --locked -p texturecraft-engine --release --test it -- --ignored --exact path_perf::path_preview_memory_soak --nocapture
TC_PERF_BUDGETS=off TC_PERF_OUT="$report_dir" cargo test --locked -p texturecraft-automation --release --test perf -- --ignored --nocapture --test-threads=1
```

- Set `crate` to an affected Cargo package and `report_dir` to a fresh scratch directory. The Linux GPU script runs the Lavapipe parity groups. Windows `--dx12-fxc` exercises the transformed nested-folder case on the Microsoft Basic Render Driver. Confirm the adapter, case counts and executed GPU assertions. The path-preview soak is Linux-specific. [GPU parity script](../../.github/scripts/gpu-parity.sh) · [Paint benchmark](../../crates/paint/src/raster.rs) · [Path preview soak](../../crates/engine/tests/it/path_perf.rs)
- Check the gather benchmark's `BENCH` output. It reports the fastest of three warm host measurements from the compositor call through device completion. Use timestamp queries or a GPU profiler for kernel duration. `bench_8k_stroke_end` and the headless `display_all` stages exercise CPU preparation of display tiles. Use the actual viewport or headless render path to measure queue transfers and completed rendering. [Gather timer](../../crates/render/src/gpu_neighbourhood_gather.rs) · [Engine performance harness](../../crates/engine/tests/it/perf.rs) · [Headless GPU parity on public main](https://github.com/storytold/texturecraft/blob/40f898b2438bb3560edc77484cedc5c46c346d3f/crates/automation/src/render.rs#L446)
- The automation benchmark override puts its budgets in report-only mode. For bake comparisons verify the tracer reported by the output. The aggregate stage note identifies the last set's tracer, so obtain per-set evidence for a mixed bake. For desktop compositor comparisons use the per-set performance log. The overall `Layers: GPU + CPU` status can describe a cached CPU underlay within a set or different routes across sets. [Headless stage reports](../../crates/automation/tests/perf.rs) · [Viewport route reporting](../../crates/ui-egui/src/gpu.rs)
- For an affected UI path, set `TC_UI_SNAPSHOTS` to a scratch directory and run `cargo test -p texturecraft-ui-egui --release --test ui_snapshots -- --ignored`. Set `CRAFT_FONTS_DIR` for release-font checks. Read the accessibility tree with each `ui.screenshot`, and verify keyboard focus, roles and translated labels, state and navigation when the change touches them. Read the accessibility standard before UI changes. Recheck the headless parity catalog if entry-point reach is affected. [UI task checks](../ui-parity.md) · [Accessibility standard](https://github.com/storytold/craft-contrib/blob/main/standards/accessibility.md)
- For integration, run the full existing gate with `cargo xtask ci`, and affected release tests on available Windows, Linux, macOS and FreeBSD targets. For GPU-specific changes include the affected physical backend, using Vulkan, DX12 and Metal coverage as applicable. For browser changes run `cargo xtask wasm`, the browser workload with WebGPU and `?webgl`, and a local release package build to verify the existing 24 MiB wasm gate. The `verify` profile is useful for fast optimized correctness iterations. Use release artifacts for performance and packaging comparisons. [CI and profiles](../testing-ci.md) · [Web runner options](../../packaging/web/README.md) · [Wasm size gate](../../packaging/web/package.sh)

## Retrospective test audit

Map each crate's behavior to the checks that currently exercise it. Start with plausible breaks such as stale job acceptance, skipped invalidation, incorrect overlap order, loss of a working resource or an incomplete save. Record uncovered behavior and suspected duplicate checks locally. The shared standard calls for judging or cutting existing tests when an issue asks for that audit. For such a review, trace each assertion to the invariant, plausible break and retained coverage under the actual CI case budget. Record `KEEP`, `FIX`, `TRIM` or `CUT` with its path, name and reason. [Testing standard and scope](https://github.com/storytold/craft-contrib/blob/main/standards/testing.md) · [Verdict format](https://github.com/storytold/craft-contrib/blob/main/standards/testing.md#how-to-judge-a-test)

- Keep regression tests for saving and safety while their coverage is uncertain. For a duplicate, name the surviving test and assertion, and verify it reaches the same branch and catches the same break. List every removed or trimmed test and its category in a dedicated change per crate. The standard forbids deleting, weakening, ignoring or skipping a test to make a check pass.
- Use the F categories to repair assertions tied to incidental exact values, timing, the host platform, unbounded stress or repository text. Use relations, a driven clock or explicit completion order, seeded fixtures and bounded cases. Keep speed-only benchmarks opt-in. Measure slow correctness tests in the debug gate profile before restructuring setup. When complexity is the invariant, compare work counts across input sizes. Preserve exact external contracts and equality between routes where the operation promises it.
- Put new integration cases in the existing `tests/it/main.rs` binary where the crate has one. Plan behavior-preserving consolidation where extra binaries duplicate harness work. Preserve the named engine `session` crash-input sweep, UI snapshot target and release performance entry points, or migrate their callers and commands together. Keep shared test helpers limited to setup contracts that match. Preserve per-target CI reach when moving a test.
- For a behavior-preserving optimization, a characterization case for a missing invariant should pass on both revisions. For a defect repair, run each distinct input independently and show that it fails for the intended reason on the broken behavior and passes with the fix. For rejections, also exercise a valid control with an observable effect. Keep the hostile-input sweep, its existing case budget and per-format limit checks. Add crash-fix inputs to the relevant sweep. Report unavailable resources and fail missing-resource runs when CI provisions and requires them. [Hostile input and resource-dependent tests](https://github.com/storytold/craft-contrib/blob/main/standards/testing.md#hostile-input)

| Existing anchor | First audit question |
| --- | --- |
| `below_cache_and_blocks_match_the_full_composite_exactly` in compose | Which assertions uniquely protect per-tile evaluation, warm and partially warm cache equivalence, and invalidation when the edited layer moves relative to the cache? Keep the equality that makes chunking invisible. |
| `a_pending_resize_cannot_change_a_replacement_project` in engine `session` | Does the public apply path reject a late output whose local set matches the replacement? Review this separately from a retry after an edit to the same project. |
| `batch_rejects_non_string_paths` in CLI | Exercise malformed `open` and `save` independently. Check exit status, stdout and the absence of an output file against a valid case that creates it. |
| `a_composite_out_of_gpu_memory_frees_caches_and_retries` and GPU parity cases in render | Which cases guard release order and successful reuse of the renderer, and which prove that real GPU output agrees with the CPU? Keep route and completion evidence visible. |

## Transition checks for every changed owner

| Boundary | Reproduction and observation |
| --- | --- |
| Fallible replacement | Install a distinctive working mesh, resource or saved file. Try a supported request whose replacement must be rejected for size, option or injected stage failure. Use the original again through the caller and check its bindings, contents, status and undo state. |
| Cache identity and shared clients | Release the original external owner and exercise the lookup with distinguishable data using the same visible ID or slot. Interleave a second live client and exercise eviction in each order. Check the actual returned data and held references. |
| Deferred work | Start the real producer and control when its result is delivered. Run same-document edit and replacement-document cases separately. Include undo, cancel, target deletion and a legitimate retry where that operation supports them. Check the consumer's result, project IDs, history and both documents' observable data. |
| Peak and cleanup | Sample the source, temporary and result owners at allocation and retry. Count unique live bytes before the next build begins. Repeat with failure and cancellation, drain device work, and verify released allocations and any intentionally warmed cache floor. |
| Rejected writes and hidden views | Compare a valid command that changes a file with an invalid command whose target stays intact. Hold a UI edit, hide its panel, remove and restore the target through history or replace the project, and verify the next action through the normal UI. |

Report coverage as executed, skipped with reason, or pending for each affected assertion and route. Keep the exact commands and the result of rerunning the integrated workloads with the local evidence.
