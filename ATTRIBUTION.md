# Attribution

Every bundled non-code asset in this repository, with its author, source and license. The rule:
**each asset gets a row here in the same change that adds it.** TextureCraft's own code and
original assets are MIT OR Apache-2.0 (see [`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE) and [`NOTICE`](NOTICE)); third-party assets must be permissively
licensed and keep their license file next to them.

| Path | Title | Author | Source | License |
|---|---|---|---|---|
| `assets/app-icon/texturecraft.svg` | App icon (engraved zebra), master vector traced at 2048 px | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, vectorised with craftrules `vectorize_tile.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/texturecraft-small.svg` | App icon (engraved zebra), lighter vector traced at 1024 px | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, vectorised with craftrules `vectorize_tile.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/texturecraft-1024.png` | App icon (engraved zebra), 1024 px | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/texturecraft.ico` | App icon (engraved zebra), Windows (16-256 px) | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/texturecraft.icns` | App icon (engraved zebra), macOS (16-1024 px) | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/{16x16,24x24,32x32,48x48,64x64,128x128,256x256,512x512}/apps/ai.storyteller.texturecraft.png` | App icon (engraved zebra), hicolor theme PNGs | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, rendered by `packaging/icons.sh` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/hicolor/scalable/apps/ai.storyteller.texturecraft.svg` | App icon (engraved zebra), hicolor scalable (copy of `texturecraft-small.svg`) | Project owner (ArtCraft team) | Original artwork drawn in ArtCraft for TextureCraft, vectorised with craftrules `vectorize_tile.py` | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/texturecraft-nightly{,-1024}.png`, `assets/app-icon/texturecraft-nightly.{icns,ico}`, `assets/app-icon/nightly/{16,24,32,48,64,128,256,512}.png` | Nightly app icons (engraved zebra on deep copper) | Project owner (ArtCraft team) | Project-owned stable icon renders, with the background recolored by `packaging/nightly-icons.py` ([provenance and hashes](assets/app-icon/nightly-provenance.json)) | MIT OR Apache-2.0 (`assets/app-icon/LICENSE.txt`) |
| `assets/app-icon/LICENSE.txt`, `assets/app-icon/README.md` | App icon licence and notes | TextureCraft contributors | original | MIT OR Apache-2.0 |
| `assets/samples/Material Ball.tcraft` | Material Ball sample project | TextureCraft contributors | Original procedural mesh, smart materials, and baked maps generated with TextureCraft's [`sample_session`](https://github.com/storytold/texturecraft/blob/14f650202974b509524950048305f1f36fee4282/crates/engine/src/project_cmds.rs#L61), at 1024 px texture and 256 px bake resolution, then saved as a `.tcraft` project | MIT OR Apache-2.0 |
| `docs/images/texturecraft-workspace.png` | README screenshot: the TextureCraft workspace (a 1970s portable TV in aged cream plastic with a crayon doodle) | TextureCraft contributors | original screenshot of TextureCraft | MIT OR Apache-2.0 |
| `docs/images/texturecraft-bake.png` | README screenshot: bake mode | TextureCraft contributors | original screenshot of TextureCraft | MIT OR Apache-2.0 |
| `docs/images/texturecraft-export.png` | README screenshot: the Export textures dialog | TextureCraft contributors | original screenshot of TextureCraft | MIT OR Apache-2.0 |
| `docs/images/texturecraft-rendering.png` | README screenshot: Rendering mode, path traced on the GPU | TextureCraft contributors | original screenshot of TextureCraft | MIT OR Apache-2.0 |
| `docs/images/texturecraft-light.png` | README screenshot: the light brightness level with the blue accent | TextureCraft contributors | original screenshot of TextureCraft | MIT OR Apache-2.0 |
| `docs/images/texturecraft-lantern.png` | README render: a storm lantern (original procedural mesh of lathes and swept wires, eight texture sets) in chipped red enamel, rust, soot, tarnished brass and glass with an emissive flame (`texturecraft-cli render --camera Hero --samples 2048`, 1200×900) | TextureCraft contributors | original model and render by TextureCraft | MIT OR Apache-2.0 |
| `docs/images/texturecraft-camera.png` | README render: a rangefinder camera (original procedural mesh) in black enamel worn to brass, leatherette, chrome and coated glass; the lens distance scale is an original image drawn in code (`texturecraft-cli render --camera Hero --samples 2048`, 1200×900) | TextureCraft contributors | original model and render by TextureCraft | MIT OR Apache-2.0 |
| `assets/hdr/studio_small_09_512.hdr` | Studio Small 09: a small photo studio with octaboxes on a white infinity cyc, equirect HDR reduced to 512×256 (2×2 box filter, Radiance RLE); lights the Properties panel's material orbs | Sergej Majboroda (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/studio_small_09), [1K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/1k/studio_small_09_1k.hdr) (MD5 `d5d7eb9d26d341d6aa4d11c1a54fd97c`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/studio_small_08_4k.hdr` (installed beside the executable, not in this repository) | Studio Small 08: a small photo studio with softboxes and umbrellas, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Sergej Majboroda (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/studio_small_08), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/studio_small_08_4k.hdr) (MD5 `03675606a83014ee631e140a876523b1`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/studio_small_03_4k.hdr` (installed beside the executable, not in this repository) | Studio Small 03: a small high-contrast photo studio with lamps and umbrellas, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Greg Zaal (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/studio_small_03), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/studio_small_03_4k.hdr) (MD5 `15fab9d0a390360538b60a9a1a0e84ff`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/hangar_interior_4k.hdr` (installed beside the executable, not in this repository) | Hangar Interior: an aircraft hangar in daylight, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Dimitrios Savva, Jarod Guest (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/hangar_interior), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/hangar_interior_4k.hdr) (MD5 `4da4ade8f69f89ee312f77014298ed3e`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/industrial_pipe_and_valve_01_4k.hdr` (installed beside the executable, not in this repository) | Industrial Pipe & Valve 01: an industrial workshop under lamps, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Philip Modin (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/industrial_pipe_and_valve_01), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/industrial_pipe_and_valve_01_4k.hdr) (MD5 `309e0f542247aa0ee78fcd8424480a45`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/skylit_garage_4k.hdr` (installed beside the executable, not in this repository) | Skylit Garage: a parking garage in daylight, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Greg Zaal, Rico Cilliers (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/skylit_garage), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/skylit_garage_4k.hdr) (MD5 `d2620e93292bfb5c971242cc9ebd01f5`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/qwantani_patio_4k.hdr` (installed beside the executable, not in this repository) | Qwantani Patio: a covered patio in a garden, daylight, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Greg Zaal, Jarod Guest (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/qwantani_patio), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/qwantani_patio_4k.hdr) (MD5 `fcf0ff6d8e04d772baebcef74a7d8a0a`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/kloofendal_48d_partly_cloudy_puresky_4k.hdr` (installed beside the executable, not in this repository) | Kloofendal 48d Partly Cloudy (Pure Sky): a partly cloudy sky with the sun, ground removed, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Greg Zaal, Jarod Guest (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/kloofendal_48d_partly_cloudy_puresky_4k.hdr) (MD5 `816340c969d2e60d659051d13ac3c4dc`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/overcast_soil_puresky_4k.hdr` (installed beside the executable, not in this repository) | Overcast Soil (Pure Sky): an overcast sky, ground removed, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Jarod Guest, Sergej Majboroda (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/overcast_soil_puresky), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/overcast_soil_puresky_4k.hdr) (MD5 `8c05e24908d99a6c4c5c1a63d753df3f`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/venice_sunset_4k.hdr` (installed beside the executable, not in this repository) | Venice Sunset: a town by the water at sunset, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Greg Zaal (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/venice_sunset), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/venice_sunset_4k.hdr) (MD5 `a3b4033c7b0cfd19c3e442feabef96db`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/satara_night_4k.hdr` (installed beside the executable, not in this repository) | Satara Night: a clear night sky with stars over huts and lamps, equirect HDR at 4096×2048, unchanged; a built-in viewport environment | Greg Zaal (Poly Haven) | [Poly Haven release](https://polyhaven.com/a/satara_night), [4K Radiance HDR](https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/4k/satara_night_4k.hdr) (MD5 `44de37408050dfc685b9d2c610a47ed9`) | [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/) |
| `starter_assets/environments/{three_point_studio,light_tent,twin_strips,overhead_panel,raking_spot,rim_backlight,gradient_sweep,ring_light,window_grid,beauty_dish}_4k.hdr` (installed beside the executable, not in this repository) | Three-Point Studio, Light Tent, Twin Strips, Overhead Panel, Raking Spot, Rim Backlight, Gradient Sweep, Ring Light, Window Grid, Beauty Dish: studio light rigs in a dark void, equirect HDR at 4096×2048; built-in viewport environments | TextureCraft contributors | Own work, generated in code by `cargo xtask studio-rigs` from [`xtask/src/studio_rigs`](xtask/src/studio_rigs) (layouts in `rigs.json`); no other product's maps, presets or images are used | MIT OR Apache-2.0 |
| `docs/brand/artcraft-*.svg`, `docs/brand/artcraft-*.png` | ArtCraft logo and mark | ArtCraft Team | storytold/craftrules `assets/brand/` | ArtCraft brand terms, not open source ([`docs/brand/LICENSE-brand.txt`](docs/brand/LICENSE-brand.txt)) |
| `crates/formats/src/mesh_import/usd/fixtures/crafted-references.usdc` | Synthetic USDC class/reference/time-sample acceptance fixture | ArtCraft Team and craft-libs contributors | [Pinned generator and provenance](crates/formats/src/mesh_import/usd/fixtures/README.md) | MIT (`crates/formats/src/mesh_import/usd/fixtures/LICENSE-MIT`) |
| `apps/texturecraft/src/xwayland_pen.rs` | Pen on Wayland opens the window through Xwayland: pen detection, the Xwayland decision and the X11 library check (adapted, reduced to the pen decision) | PhotoCraft contributors | storytold/photocraft `830316b775f1f6734498ac6e39fd1298955ff93f`: [`apps/photocraft/src/tablet.rs`](https://github.com/storytold/photocraft/blob/830316b775f1f6734498ac6e39fd1298955ff93f/apps/photocraft/src/tablet.rs), [`apps/photocraft/src/linux_libs.rs`](https://github.com/storytold/photocraft/blob/830316b775f1f6734498ac6e39fd1298955ff93f/apps/photocraft/src/linux_libs.rs) | MIT OR Apache-2.0 |

Native autosave recovery uses `same-file` to compare file identities. Copyright (c) 2017 Andrew Gallant.
The crate is available under Unlicense OR MIT. [Upstream source and licences](https://github.com/BurntSushi/same-file)

Export filename comparison uses `icu_normalizer` and its Unicode normalization data.
Copyright © 2020–2024 Unicode, Inc. [Unicode-3.0 license and notice](https://www.unicode.org/license.txt).
Native export tests use `tempfile` under [MIT OR Apache-2.0](https://github.com/Stebalien/tempfile#license).
Windows texture exports use `winx` for the path of an open directory. [Apache-2.0 WITH LLVM-exception](https://github.com/sunfishcode/winx/blob/main/LICENSE).
Native shader caching uses `dirs` to locate the platform cache directory, under
[MIT OR Apache-2.0](https://codeberg.org/dirs/dirs-rs).

Windows project loading uses [`cap-primitives`](https://github.com/bytecodealliance/cap-std)
to reopen held file handles (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT).

## Third-party assets compiled into the binary

These come from Rust crate dependencies (not files in this repository) and keep their licenses.

| Asset | Used for | Author | Source | License |
|---|---|---|---|---|
| Phosphor Icons (regular), via the `egui-phosphor` crate (vendored in `vendor/egui-phosphor` for egui 0.37) | Every UI icon (tools, layers, panels) | Phosphor Icons (Helena Zhang, Tobias Fried) | https://phosphoricons.com, https://github.com/amPerl/egui-phosphor | MIT (icons); crate MIT OR Apache-2.0 |
| egui default fonts (Ubuntu-Light, Hack, Noto Emoji, emoji-icon-font), via `epaint_default_fonts` | UI text; Ubuntu Light and Hack also as the built-in fonts for text alphas and decals | Canonical / Source Foundry / Google / Jessie Jung | https://github.com/emilk/egui | Ubuntu Font Licence 1.0, MIT + Bitstream Vera License, OFL 1.1, MIT |
| Only in builds made with `CRAFT_FONTS_DIR`: Inter Regular and SemiBold (desktop and web), from storytold/craft-fonts' Latin catalog (`crates/ui-egui/build.rs`) | Interface text | The Inter Project Authors | https://github.com/storytold/craft-fonts (pinned sources in its `fonts/latin-manifest.txt` and `ATTRIBUTION.md`) | OFL 1.1 |
| Only in builds made with `CRAFT_FONTS_DIR`: BIZ UDPGothic Regular (desktop and web), Noto Sans CJK SC Regular (desktop) and Noto Sans Arabic Regular (desktop and web), from storytold/craft-fonts (`crates/ui-egui/build.rs`) | Japanese, Chinese and Arabic UI text | The BIZ UDGothic Project Authors (Morisawa Inc.); The Noto Project Authors | https://github.com/storytold/craft-fonts (pinned sources in its `fonts/manifest.txt` and `ATTRIBUTION.md`) | OFL 1.1 |

Without craft-fonts, Chinese, Japanese, Korean and Arabic UI text uses the operating system's fonts at run
time (nothing is bundled); see [docs/localization-parity.md](docs/localization-parity.md).

## Native eyedropper dependencies

| Crate | Use | Upstream | License |
|---|---|---|---|
| `raw-window-handle` | Identify native application windows | https://github.com/rust-windowing/raw-window-handle | MIT OR Apache-2.0 OR Zlib |
| `winsafe` | Windows pointer and event handling | https://github.com/rodrigocfd/winsafe | MIT |
| `xcap` | Windows screen pixel capture | https://github.com/nashaofu/xcap | Apache-2.0 |
| `widestring` | Windows string handling through `xcap` | https://github.com/VoidStarKat/widestring-rs | MIT OR Apache-2.0 |
| `x11rb` | X11 pointer and pixel capture | https://github.com/psychon/x11rb | MIT OR Apache-2.0 |
| `x11rb-protocol` | X11 setup and Xauthority for the Linux pen startup probe | https://github.com/psychon/x11rb | MIT OR Apache-2.0 |
| `rustix` | Linux socket and hostname APIs for the X11 setup probe | https://github.com/bytecodealliance/rustix | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `zbus` | Wayland desktop color-picker portal | https://github.com/z-galaxy/zbus | MIT |

## Procedural content (no asset files)

Built-in environments (`crates/render/src/ibl.rs`), smart materials and procedurals
(`crates/engine/src/materials.rs`, `crates/compose/src/pattern.rs`), brush alphas
(`crates/paint/src/brush.rs`), meshes (`crates/geom/src/primitives.rs`) and shelf thumbnails
(`crates/ui-egui/src/thumbs.rs`) are generated in code by TextureCraft contributors (MIT OR
Apache-2.0). None of them is derived from another product's presets, shaders, materials or images.

The [modal file-drop test](crates/ui-egui/tests/it/modal_dialogs.rs) generates its temporary
`.tcraft` input with TextureCraft's `sample_session(256, 64)` and serializes it with
`to_project_bytes`. The generated project is original TextureCraft content (MIT OR Apache-2.0).
