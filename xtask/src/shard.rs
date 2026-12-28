//! The test shards `cargo xtask ci --shard` runs, one per `gate` shard leg.
//!
//! The gate starts `SHARD_COUNT` legs per runner and sets `GATE_SHARD` (1 to `SHARD_COUNT`) and
//! `GATE_SHARDS` for each. Every workspace member runs in exactly one shard, except the ui crate,
//! whose lib and `it` test binaries are split by module over the first three shards.
//!
//! Windows does not repeat the tests in `PORTABLE_TESTS`, which Linux runs. Full mode
//! (`CRAFT_CI_FULL_TESTS=1`, the nightly schedule and the `full-ci` label) runs every test on both.

/// The number of test shard legs per runner. The map below has this many shards.
pub const SHARD_COUNT: usize = 5;

const UI_CRATE: &str = "texturecraft-ui-egui";

// A and B filter the lib and `it` binaries by module: libtest matches each filter as a substring of a
// test path, so `<module>::` names one module. Modules whose names contain one another (`toolbar` in
// `layer_toolbar`) share a filter group, so no filter reaches another shard's tests.
// C skips every A and B filter, so a module added later runs there.
// Balanced by test count weighted by the measured average per binary (Windows: 1711 s for the `it`
// binary's 788 tests, 732 s for the lib's 593), since no per-module times were measured.
// Rebalance when a shard takes over 1.5x the others.
const UI_FILTERS_A: &[&str] = &[
    "alpha_slot::",
    "anchor_point::",
    "app_smoke::",
    "auto_rebake::",
    "bake_set_selection::",
    "brush_stroke_preview::",
    "channel_manager::",
    "control_states::",
    "display_post_effects::",
    "effect_sliders::",
    "export_settings::",
    "export_template_guards::",
    "file_dialogs::",
    "fill_material_panel::",
    "fill_material_rows::",
    "filter_colour::",
    "filter_gradient::",
    "filter_inputs::",
    "filter_picker::",
    "filter_transform::",
    "generator_panel::",
    "generator_picker::",
    "gpu::",
    "gpu_port_gate::",
    "gpu_reset::",
    "help_menu_664::",
    "histogram_cache::",
    "layer_rename::",
    "levels_editor::",
    "levels_properties::",
    "link_import::",
    "list_panels::",
    "manual_save::",
    "mask_export::",
    "material_orb::",
    "menu_states::",
    "path_in_view::",
    "polygon_fill::",
    "preview_dots::",
    "project_loading::",
    "projection_preview::",
    "projector_outline::",
    "properties_lists::",
    "rename_anchor::",
    "reset_ui::",
    "resources_updater::",
    "session_log_file::",
    "settings_window::",
    "shader_compile_notice::",
    "shelf_preview::",
    "shelf_updates::",
    "shift_lines_2d::",
    "skew_paint::",
    "smart_mask_menu::",
    "source_picker::",
    "split_divider::",
    "state::",
    "symmetry::",
    "template_invert::",
    "tile_generator_panel::",
    "titlebar::",
    "tool_availability::",
    "tool_page::",
    "tool_settings_saved::",
    "ui_state_store::",
    "updates_ui::",
    "viewport_focus::",
    "window_menu_684::",
    "zoom_axis::",
];
const UI_FILTERS_B: &[&str] = &[
    "alpha_parameters::",
    "axis_gizmo::",
    "background_load::",
    "bake_presets::",
    "bake_preview::",
    "bake_reset_menus::",
    "baking_log::",
    "brush_cursor_2d::",
    "brush_pictures::",
    "clone_source_view::",
    "close_unsaved::",
    "display_environment::",
    "display_panel::",
    "docking::",
    "edit_merge::",
    "effect_rows::",
    "empty_menus::",
    "export_map_overrides::",
    "export_materialx::",
    "export_usd_asset::",
    "fill_channel_image::",
    "fill_projection_rows::",
    "filter_card::",
    "filter_simple::",
    "filter_stylize::",
    "frame_gizmo::",
    "frame_selection::",
    "framework::",
    "generator_bake_note::",
    "gpu_incident::",
    "high_poly_loading::",
    "import_resources::",
    "instance_properties::",
    "jobs::",
    "layer_clipboard::",
    "layer_multi_select::",
    "layer_toolbar::",
    "layers_panel::",
    "link_bake_input::",
    "mask_value_swap::",
    "material_preview_image::",
    "menus::",
    "modal_dialogs::",
    "named_layouts::",
    "os_window::",
    "output_templates::",
    "paint_release::",
    "paint_tool_tabs::",
    "parity::",
    "pbr_import::",
    "popup_press_close::",
    "preview_device::",
    "projection_gizmo_cancel::",
    "properties_popup::",
    "rail::",
    "resource_panel::",
    "sample_project::",
    "shelf_hover_preview::",
    "shelf_library::",
    "shelf_panel::",
    "shelf_second::",
    "shortcut_keys::",
    "side_panels::",
    "snapped_lines::",
    "stencil_sheet::",
    "templates_681::",
    "texture_set_settings::",
    "thumbs::",
    "tool_page_edits::",
    "toolbar::",
    "view2d_navigation::",
    "view_mode_picker::",
    "web_files::",
    "windows::",
];

// The ui crate's other test targets (tests/*.rs); shard A runs each one whole
const UI_TARGETS_WHOLE: &[&str] =
    &["autosave_files", "autosave_interrupted", "autosave_notice", "autosave_recovery", "prepared_cache_scope", "project_limits", "ui_state_persistence"];

// Windows skips these unit tests (not in full mode); Linux runs them. Each entry is the full libtest
// path of one test in its package's lib binary. libtest's `--skip` is a substring match, so a module
// prefix would also skip a module whose name ends in it (`layer::axis_blend::tests::...` contains
// `blend::tests::`); a full path names one function. Doctests are never listed, so they run on both.
// Each comment says why the test is portable: integer, arithmetic or serde logic only, with no cfg,
// filesystem, GPU, font, dialog or thread use and no fixture outside the crate.
// Audited and kept on both platforms: colour conversion and sRGB (`texel::colorspace`, `texel::lib`,
// `powf`); `texel::noise` (`cfg!(target_feature)`); `core::oklab` (`cbrt`, `powi`); `core::tile_transform`
// (`sin`, `cos`); `tile::resample_tests` and `tile::tests::unorm_round_trips` (f32 bilinear and unorm);
// `geom::uv_seam` (sphere trig); `bake::skew` (f32 stroke edges); `bake::texel_box` (not read). Modules
// not audited stay duplicated too.
const PORTABLE_TESTS: &[(&str, &str)] = &[
    // Sparse tile table: integer indices and Arc sharing only.
    ("texturecraft-texel", "tile::tests::unallocated_tiles_read_zero_and_writes_allocate"),
    ("texturecraft-texel", "tile::tests::clones_share_tiles_until_written"),
    ("texturecraft-texel", "tile::tests::clone_shares_the_table_until_written"),
    ("texturecraft-texel", "tile::tests::cloning_an_image_does_not_clone_its_tile_handles"),
    ("texturecraft-texel", "tile::tests::writing_a_shared_tile_leaves_the_clone_alone"),
    ("texturecraft-texel", "tile::tests::out_of_range_writes_do_not_unshare"),
    ("texturecraft-texel", "tile::tests::freeing_a_free_tile_does_not_unshare"),
    ("texturecraft-texel", "tile::tests::noop_prune_does_not_unshare"),
    ("texturecraft-texel", "tile::tests::tile_mut_fills_new_tiles"),
    // Integer breadth-first padding over u32 indices.
    ("texturecraft-texel", "dilate::tests::uncovered_texels_take_the_nearest_covered_value"),
    ("texturecraft-texel", "dilate::tests::infinite_padding_fills_everything_and_keeps_covered_values"),
    ("texturecraft-texel", "dilate::tests::blocks_never_pad_across_their_borders"),
    ("texturecraft-texel", "dilate::tests::matches_the_plain_breadth_first_search"),
    ("texturecraft-texel", "dilate::tests::nothing_covered_is_a_no_op"),
    ("texturecraft-texel", "dilate::rectangular_test::rectangular_tiles_keep_padding_within_both_axes"),
    // Blend formulas use + - * / and sqrt only (IEEE-exact), with tolerances; no transcendental call.
    ("texturecraft-core", "blend::tests::separable_modes_match_hand_computed_values"),
    ("texturecraft-core", "blend::tests::soft_light_matches_w3c"),
    ("texturecraft-core", "blend::tests::burns_and_dodges_handle_edges"),
    ("texturecraft-core", "blend::tests::color_keeps_lower_luminance"),
    ("texturecraft-core", "blend::tests::flat_normal_detail_is_identity"),
    ("texturecraft-core", "blend::tests::menu_lists_each_mode_once_and_parse_round_trips"),
    // Mirror folds with floor-free comparisons and arithmetic on f32; no trig.
    ("texturecraft-core", "mirror::tests::each_mode_reads_the_kept_side"),
    ("texturecraft-core", "mirror::tests::a_hostile_offset_stays_in_the_tile"),
    // Clamp and threshold comparisons on f32 values only.
    ("texturecraft-core", "unit_value::tests::values_land_in_the_unit_range"),
    ("texturecraft-core", "unit_value::tests::a_threshold_counts_a_value_rounded_just_below_it"),
    // Threshold comparisons on f32 values, and serde_json round trips of the saved form.
    ("texturecraft-core", "threshold_mode::tests::a_threshold_saved_before_the_modes_reads_and_saves_as_before"),
    ("texturecraft-core", "threshold_mode::tests::each_mode_compares_its_way"),
    // Name matching on string suffixes of empty submeshes; no geometry, float or file.
    ("texturecraft-bake", "name_pair::tests::parts_pair_by_name_without_their_suffixes"),
    ("texturecraft-bake", "name_pair::tests::a_part_split_over_triangle_ranges_is_listed_once"),
];

const ENGINE_FORMATS: &[&str] = &["texturecraft-engine", "texturecraft-formats"];

const OTHER_CRATES: &[&str] = &[
    "texturecraft",
    "texturecraft-automation",
    "texturecraft-bake",
    "texturecraft-cli",
    "texturecraft-compose",
    "texturecraft-core",
    "texturecraft-geom",
    "texturecraft-paint",
    "texturecraft-render",
    "texturecraft-texel",
    "texturecraft-web",
    "xtask",
];

const SHARDS: [Shard; SHARD_COUNT] = [Shard::UiFilterA, Shard::UiFilterB, Shard::UiRest, Shard::EngineFormats, Shard::OtherCrates];

/// One test shard. `SHARDS` lists them in shard order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shard {
    /// Shard A's modules, the ui crate's other test targets and its doctests.
    UiFilterA,
    /// Shard B's modules.
    UiFilterB,
    /// Every ui module that shards A and B do not filter.
    UiRest,
    EngineFormats,
    OtherCrates,
}

impl Shard {
    /// The shard `GATE_SHARD` names, checked against `GATE_SHARDS`.
    pub fn from_gate_env(gate_shard: Option<&str>, gate_shards: Option<&str>) -> Result<Shard, String> {
        let shards_text = gate_shards.ok_or("GATE_SHARDS is not set; the gate sets it for each shard leg")?;
        let total: usize = shards_text.trim().parse().map_err(|_| format!("GATE_SHARDS must be a number, got `{shards_text}`"))?;
        if total != SHARD_COUNT {
            return Err(format!("GATE_SHARDS is {total}, but the shard map has {SHARD_COUNT} shards"));
        }

        let index_text = gate_shard.ok_or("GATE_SHARD is not set; the gate sets it for each shard leg")?;
        let index: usize = index_text.trim().parse().map_err(|_| format!("GATE_SHARD must be a number, got `{index_text}`"))?;
        if !(1..=SHARD_COUNT).contains(&index) {
            return Err(format!("GATE_SHARD must be 1 to {SHARD_COUNT}, got {index}"));
        }

        SHARDS.get(index - 1).copied().ok_or_else(|| format!("GATE_SHARD {index} has no shard"))
    }

    /// The packages this shard's commands test, in command order.
    pub fn packages(self) -> Vec<String> {
        self.commands(false).iter().flat_map(|args| package_args(args)).collect()
    }

    /// Runs this shard's cargo commands in order, stopping at the first failure. With `dedup`, the
    /// shard's `PORTABLE_TESTS` are skipped and listed first.
    pub fn run(self, dedup: bool) -> Result<(), String> {
        if dedup {
            let packages = self.packages();
            for (package, test) in PORTABLE_TESTS.iter().filter(|(package, _)| packages.iter().any(|p| p.as_str() == *package)) {
                eprintln!("ci: Windows skips portable test {package} {test} (Linux runs it)");
            }
        }
        for args in self.commands(dedup) {
            let mut cmd = crate::cargo();
            cmd.args(&args);
            crate::run(cmd, &format!("cargo {}", args.join(" ")))?;
        }
        Ok(())
    }

    /// The cargo commands of this shard, each as its arguments after `cargo`. With `dedup`, the
    /// packages that have `PORTABLE_TESTS` run with a `--skip` for each of those tests.
    pub fn commands(self, dedup: bool) -> Vec<Vec<String>> {
        match self {
            Shard::UiFilterA => {
                let mut commands = vec![lib_and_it(UI_FILTERS_A.iter().copied())];
                let mut whole = words(&["test", "--locked", "-p", UI_CRATE]);
                for target in UI_TARGETS_WHOLE {
                    whole.push("--test".to_owned());
                    whole.push((*target).to_owned());
                }
                commands.push(whole);
                commands.push(words(&["test", "--doc", "--locked", "-p", UI_CRATE]));
                commands
            }
            Shard::UiFilterB => vec![lib_and_it(UI_FILTERS_B.iter().copied())],
            Shard::UiRest => {
                let skips = UI_FILTERS_A.iter().chain(UI_FILTERS_B).flat_map(|filter| ["--skip", *filter]);
                vec![lib_and_it(skips)]
            }
            Shard::EngineFormats => vec![package_tests(ENGINE_FORMATS)],
            Shard::OtherCrates => package_commands(OTHER_CRATES, dedup),
        }
    }
}

/// The on-Windows-or-full decision for this leg: `full_text` is the `CRAFT_CI_FULL_TESTS` value.
/// `1` runs every test on every OS; `0` or unset skips the portable tests on Windows.
pub fn dedup_for_host(full_text: Option<&str>) -> Result<bool, String> {
    let full = match full_text {
        None | Some("0") => false,
        Some("1") => true,
        Some(other) => return Err(format!("CRAFT_CI_FULL_TESTS must be 0 or 1, got `{other}`")),
    };
    Ok(cfg!(windows) && !full)
}

/// The package names of one cargo command: the values after each `-p`.
fn package_args(args: &[String]) -> Vec<String> {
    args.windows(2).filter(|pair| pair[0] == "-p").map(|pair| pair[1].clone()).collect()
}

fn words(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

/// The ui crate's lib and `it` binaries, with `libtest_args` after `--`.
fn lib_and_it<'a>(libtest_args: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut args = words(&["test", "--locked", "-p", UI_CRATE, "--lib", "--test", "it", "--"]);
    args.extend(libtest_args.into_iter().map(str::to_owned));
    args
}

/// `cargo test` for each package: its unit, integration and doc tests.
fn package_tests(packages: &[&str]) -> Vec<String> {
    let mut args = words(&["test", "--locked"]);
    for package in packages {
        args.push("-p".to_owned());
        args.push((*package).to_owned());
    }
    args
}

/// The commands for `packages`. Without `dedup`, one `cargo test` for all of them. With it, the
/// packages that have `PORTABLE_TESTS` run in one command with a `--skip` for each of those tests,
/// and the rest run as before, so no other package is skipped.
fn package_commands(packages: &[&str], dedup: bool) -> Vec<Vec<String>> {
    let with_portable: Vec<&str> = packages.iter().copied().filter(|p| PORTABLE_TESTS.iter().any(|(package, _)| package == p)).collect();
    if !dedup || with_portable.is_empty() {
        return vec![package_tests(packages)];
    }

    let rest: Vec<&str> = packages.iter().copied().filter(|p| !with_portable.contains(p)).collect();
    let mut commands = Vec::new();
    if !rest.is_empty() {
        commands.push(package_tests(&rest));
    }
    let mut portable = package_tests(&with_portable);
    portable.push("--".to_owned());
    for (_, test) in PORTABLE_TESTS.iter().filter(|(package, _)| with_portable.contains(package)) {
        portable.push("--skip".to_owned());
        portable.push((*test).to_owned());
    }
    commands.push(portable);
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers;

    /// The `-p` package names of a shard's commands, in order.
    fn packages(shard: Shard) -> Vec<String> {
        shard.packages()
    }

    /// The shards whose commands test `package`.
    fn in_shards(package: &str) -> Vec<Shard> {
        SHARDS.into_iter().filter(|shard| packages(*shard).iter().any(|p| p == package)).collect()
    }

    /// The `--skip` tests of one command: the arguments after `--`, in pairs of `--skip` and a test.
    fn skips(args: &[String]) -> Vec<String> {
        let libtest = args.iter().position(|arg| arg == "--").map_or(&[][..], |at| &args[at + 1..]);
        libtest.chunks(2).map(|pair| pair[1].clone()).collect()
    }

    /// Whether libtest would run `name` under `filters`: a substring match on any filter.
    fn libtest_matches(name: &str, filters: &[&str]) -> bool {
        filters.iter().any(|filter| name.contains(filter))
    }

    #[test]
    fn every_member_runs_in_exactly_one_shard_but_the_ui_crate_runs_in_three() {
        let meta = crate::metadata().expect("cargo metadata");
        let members: Vec<String> = layers::from_metadata(&meta).expect("workspace members").into_iter().map(|member| member.name).collect();
        let ui_shards: Vec<Shard> = SHARDS.into_iter().filter(|shard| packages(*shard).iter().any(|package| package == UI_CRATE)).collect();

        assert_eq!(ui_shards, [Shard::UiFilterA, Shard::UiFilterB, Shard::UiRest]);
        for member in members.iter().filter(|member| member.as_str() != UI_CRATE) {
            let shards: Vec<Shard> = SHARDS.into_iter().filter(|shard| packages(*shard).contains(member)).collect();
            assert_eq!(shards.len(), 1, "{member} runs in {shards:?}");
        }
        for package in SHARDS.into_iter().flat_map(packages) {
            assert!(members.contains(&package), "{package} is not a workspace member");
        }
    }

    #[test]
    fn ui_other_targets_are_exactly_the_test_files() {
        let dir = crate::root().join("crates/ui-egui/tests");
        let mut files: Vec<String> = std::fs::read_dir(&dir)
            .expect("ui-egui tests directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
            .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
            .collect();
        files.sort();

        let mut listed: Vec<String> = UI_TARGETS_WHOLE.iter().map(|target| (*target).to_owned()).collect();
        listed.sort();
        assert_eq!(listed, files);
    }

    #[test]
    fn rest_shard_skips_exactly_the_filters_of_shards_a_and_b() {
        let args = &Shard::UiRest.commands(false)[0];
        let libtest_args = &args[args.iter().position(|arg| arg == "--").expect("libtest separator") + 1..];

        let pairs: Vec<(&str, &str)> = libtest_args.chunks(2).map(|pair| (pair[0].as_str(), pair[1].as_str())).collect();
        let expected: Vec<(&str, &str)> = UI_FILTERS_A.iter().chain(UI_FILTERS_B).map(|filter| ("--skip", *filter)).collect();
        assert_eq!(pairs, expected);
    }

    #[test]
    fn a_module_no_shard_lists_runs_in_the_rest_shard() {
        let new_module = "new_module::a_test";
        let listed_module = "gpu_reset::a_test";

        assert!(!libtest_matches(new_module, UI_FILTERS_A));
        assert!(!libtest_matches(new_module, UI_FILTERS_B));
        assert!(libtest_matches(listed_module, UI_FILTERS_A));
    }

    #[test]
    fn filter_lists_do_not_share_a_module() {
        for filter in UI_FILTERS_A {
            assert!(!UI_FILTERS_B.contains(filter), "{filter} is in both shard A and shard B");
        }
    }

    #[test]
    fn gate_env_picks_the_shard_and_rejects_bad_values() {
        let total = Some(SHARD_COUNT.to_string());
        let total = total.as_deref();

        assert_eq!(Shard::from_gate_env(Some("1"), total), Ok(Shard::UiFilterA));
        assert_eq!(Shard::from_gate_env(Some(" 5 "), total), Ok(Shard::OtherCrates));
        assert!(Shard::from_gate_env(Some("0"), total).is_err());
        assert!(Shard::from_gate_env(Some("6"), total).is_err());
        assert!(Shard::from_gate_env(Some("two"), total).is_err());
        assert!(Shard::from_gate_env(None, total).is_err());
        assert!(Shard::from_gate_env(Some("1"), None).is_err());
        assert!(Shard::from_gate_env(Some("1"), Some("4")).is_err());
    }

    #[test]
    fn portable_entries_are_named_tests_of_a_shard_package() {
        let mut seen = std::collections::HashSet::new();
        assert!(!PORTABLE_TESTS.is_empty());
        for (package, test) in PORTABLE_TESTS {
            assert!(seen.insert((package, test)), "{package} {test} is listed twice");
            assert!(test.contains("::"), "{test} is not a test path");
            let shards = in_shards(package);
            assert_eq!(shards.len(), 1, "{package} runs in {shards:?}");

            // A name that matches no function would skip nothing, so each must name one in the package
            let dir = crate::root().join("crates").join(package.trim_start_matches("texturecraft-")).join("src");
            let function = test.rsplit("::").next().expect("a test path has a last segment");
            assert!(source_defines(&dir, &format!("fn {function}(")), "{test} names no test function in {package}");
        }
    }

    #[test]
    fn no_portable_entry_is_a_whole_crate() {
        let meta = crate::metadata().expect("cargo metadata");
        let members: Vec<String> = layers::from_metadata(&meta).expect("workspace members").into_iter().map(|member| member.name).collect();
        for (package, test) in PORTABLE_TESTS {
            assert!(members.contains(&(*package).to_owned()), "{package} is not a workspace member");
            assert!(!members.iter().any(|member| member.as_str() == *test), "{test} is a crate name");
        }
    }

    #[test]
    fn dedup_skips_exactly_the_portable_tests_and_no_other_shard_changes() {
        let commands = Shard::OtherCrates.commands(true);
        let skipped: Vec<String> = commands.iter().flat_map(|args| skips(args)).collect();
        let listed: Vec<String> = PORTABLE_TESTS.iter().map(|(_, test)| (*test).to_owned()).collect();
        assert_eq!(skipped, listed);

        // Each package still runs exactly once; only the portable packages' command carries skips
        let run: Vec<String> = commands.iter().flat_map(|args| package_args(args)).collect();
        assert_eq!(run.len(), OTHER_CRATES.len());
        for package in OTHER_CRATES {
            assert_eq!(run.iter().filter(|p| p.as_str() == *package).count(), 1, "{package}");
        }

        assert!(Shard::OtherCrates.commands(false).iter().all(|args| skips(args).is_empty()));
        for shard in [Shard::UiFilterA, Shard::UiFilterB, Shard::UiRest, Shard::EngineFormats] {
            assert_eq!(shard.commands(true), shard.commands(false), "{shard:?}");
        }
    }

    #[test]
    fn full_tests_env_chooses_dedup_and_rejects_other_values() {
        assert_eq!(dedup_for_host(Some("1")), Ok(false));
        assert_eq!(dedup_for_host(Some("0")), Ok(cfg!(windows)));
        assert_eq!(dedup_for_host(None), Ok(cfg!(windows)));
        assert!(dedup_for_host(Some("true")).is_err());
        assert!(dedup_for_host(Some("")).is_err());
    }

    /// Whether any `.rs` file under `dir` contains `needle`.
    fn source_defines(dir: &std::path::Path, needle: &str) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else { return false };
        entries.filter_map(Result::ok).any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                source_defines(&path, needle)
            } else {
                path.extension().is_some_and(|ext| ext == "rs") && std::fs::read_to_string(&path).is_ok_and(|text| text.contains(needle))
            }
        })
    }
}
