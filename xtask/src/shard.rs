//! The test shards `cargo xtask ci --shard` runs, one per `gate` shard leg.
//!
//! The gate starts `SHARD_COUNT` legs per runner and sets `GATE_SHARD` (1 to `SHARD_COUNT`) and
//! `GATE_SHARDS` for each. Every workspace member runs in exactly one shard, except the ui crate,
//! whose lib and `it` test binaries are split by module over the first three shards.
//!
//! The map is checked against Cargo metadata, fail-closed, before any shard runs: every member is
//! covered, every shard names a member, and the ui crate has no test-bearing target kind the map
//! does not cover. The ui crate's whole-run test targets are discovered from that metadata, so no
//! target list is kept by hand.

use serde_json::Value;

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
        self.commands(&[]).iter().flat_map(|args| package_args(args)).collect()
    }

    /// Checks the shard map against fresh `cargo metadata`, then runs this shard's cargo commands in
    /// order, stopping at the first failure. The check runs first, so a bad map runs no shard.
    pub fn run(self) -> Result<(), String> {
        let meta = crate::metadata()?;
        validate_coverage(&meta)?;
        let whole = ui_whole_targets(&meta)?;
        for args in self.commands(&whole) {
            let mut cmd = crate::cargo();
            cmd.args(&args);
            crate::run(cmd, &format!("cargo {}", args.join(" ")))?;
        }
        Ok(())
    }

    /// The cargo commands of this shard, each as its arguments after `cargo`. `ui_whole_targets` are
    /// the ui crate's whole-run test targets, as `ui_whole_targets` discovers them.
    pub fn commands(self, ui_whole_targets: &[String]) -> Vec<Vec<String>> {
        match self {
            Shard::UiFilterA => {
                let mut commands = vec![lib_and_it(UI_FILTERS_A.iter().copied())];
                // With no whole targets, `cargo test -p <ui>` would also run the lib and `it` binaries again
                if !ui_whole_targets.is_empty() {
                    let mut whole = words(&["test", "--locked", "-p", UI_CRATE]);
                    for target in ui_whole_targets {
                        whole.push("--test".to_owned());
                        whole.push(target.clone());
                    }
                    commands.push(whole);
                }
                commands.push(words(&["test", "--doc", "--locked", "-p", UI_CRATE]));
                commands
            }
            Shard::UiFilterB => vec![lib_and_it(UI_FILTERS_B.iter().copied())],
            Shard::UiRest => {
                let skips = UI_FILTERS_A.iter().chain(UI_FILTERS_B).flat_map(|filter| ["--skip", *filter]);
                vec![lib_and_it(skips)]
            }
            Shard::EngineFormats => vec![package_tests(ENGINE_FORMATS)],
            Shard::OtherCrates => vec![package_tests(OTHER_CRATES)],
        }
    }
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
    let mut args = words(&["test", "--locked", "-p", UI_CRATE, "--lib", "--test", UI_IT_TARGET, "--"]);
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

/// A workspace member and its targets, as `cargo metadata` lists them.
struct Member {
    name: String,
    targets: Vec<Target>,
}

/// One target of a workspace member, with each kind it has (`lib`, `test`, `bin`, ...) and whether
/// Cargo runs tests from it (the metadata `test` flag).
struct Target {
    name: String,
    kinds: Vec<String>,
    test: bool,
}

/// The ui target kinds whose tests the shard map runs: `lib`, `rlib` and `proc-macro` in the lib
/// split, and `test` in the `it` split or the whole-target run. A ui target of any other kind that
/// Cargo runs tests from -- a `bin`, a `bench`, an `example` with `test = true`, or a kind this map
/// does not know -- fails validation until the map covers it. Kinds Cargo runs no tests from, such
/// as `custom-build` or an example without `test = true`, need no coverage.
const UI_TEST_KINDS: &[&str] = &["lib", "rlib", "proc-macro", "test"];

/// The ui crate's shards: A, B and the rest, which split its lib and `it` binaries by module.
const UI_SHARDS: [Shard; 3] = [Shard::UiFilterA, Shard::UiFilterB, Shard::UiRest];

/// The ui crate's test target that the shards split by module, and so is not run whole.
const UI_IT_TARGET: &str = "it";

/// Checks the shard map against the workspace in `meta` (from `cargo metadata`), and fails naming the
/// first problem. Every package but the ui crate must run in exactly one shard. That is the coverage
/// unit for those packages, since `cargo test -p <package>` runs all of their targets.
pub fn validate_coverage(meta: &Value) -> Result<(), String> {
    let members = members(meta)?;
    let names: Vec<&str> = members.iter().map(|member| member.name.as_str()).collect();

    for shard in SHARDS {
        for package in shard.packages() {
            if !names.contains(&package.as_str()) {
                return Err(format!("shard {shard:?} names `{package}`, which is not a workspace member"));
            }
        }
    }

    for member in members.iter().filter(|member| member.name != UI_CRATE) {
        let shards = shards_of(&member.name);
        if shards.is_empty() {
            return Err(format!("workspace member `{}` is in no shard; add it to a shard in xtask/src/shard.rs", member.name));
        }
        if shards.len() > 1 {
            return Err(format!("workspace member `{}` is in {} shards ({shards:?}); it must be in exactly one", member.name, shards.len()));
        }
    }

    let shards = shards_of(UI_CRATE);
    if shards != UI_SHARDS {
        return Err(format!("`{UI_CRATE}` is in shards {shards:?}, but the ui crate must be in {UI_SHARDS:?}"));
    }

    let ui = find_ui(&members)?;
    let it_count = ui.targets.iter().filter(|target| target.name == UI_IT_TARGET && is_test(target)).count();
    if it_count != 1 {
        return Err(format!("`{UI_CRATE}` must have exactly one test target named `{UI_IT_TARGET}`, found {it_count}"));
    }
    for target in &ui.targets {
        if !target.test {
            continue;
        }
        for kind in &target.kinds {
            if !UI_TEST_KINDS.contains(&kind.as_str()) {
                return Err(format!(
                    "`{UI_CRATE}` target `{}` has kind `{kind}` and Cargo runs tests from it, which the shard map does not cover; teach xtask/src/shard.rs about it first",
                    target.name
                ));
            }
        }
    }
    Ok(())
}

/// The ui crate's test targets that shard A runs whole: every test target except `it`, sorted by name.
pub fn ui_whole_targets(meta: &Value) -> Result<Vec<String>, String> {
    let members = members(meta)?;
    let ui = find_ui(&members)?;
    let mut whole: Vec<String> = ui.targets.iter().filter(|target| is_test(target) && target.name != UI_IT_TARGET).map(|target| target.name.clone()).collect();
    whole.sort();
    Ok(whole)
}

/// The shards whose commands test `package`.
fn shards_of(package: &str) -> Vec<Shard> {
    SHARDS.into_iter().filter(|shard| shard.packages().iter().any(|p| p == package)).collect()
}

fn find_ui(members: &[Member]) -> Result<&Member, String> {
    members.iter().find(|member| member.name == UI_CRATE).ok_or_else(|| format!("the workspace has no `{UI_CRATE}` package"))
}

fn is_test(target: &Target) -> bool {
    target.kinds.iter().any(|kind| kind == "test")
}

/// The workspace members in `meta`: the packages whose ids `workspace_members` lists.
fn members(meta: &Value) -> Result<Vec<Member>, String> {
    let ids: Vec<&str> = meta["workspace_members"].as_array().ok_or("cargo metadata has no workspace_members")?.iter().filter_map(Value::as_str).collect();
    let packages = meta["packages"].as_array().ok_or("cargo metadata has no packages")?;

    let members: Vec<Member> = packages.iter().filter(|pkg| pkg["id"].as_str().is_some_and(|id| ids.contains(&id))).map(member).collect::<Result<_, _>>()?;
    if members.len() != ids.len() {
        return Err(format!("cargo metadata lists {} workspace members but {} packages for them", ids.len(), members.len()));
    }
    Ok(members)
}

fn member(pkg: &Value) -> Result<Member, String> {
    let name = text(pkg, "name")?.to_owned();
    let targets = pkg["targets"].as_array().ok_or_else(|| format!("cargo metadata: `{name}` has no targets"))?;

    let mut parsed = Vec::new();
    for target in targets {
        let kinds: Vec<String> = target["kind"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        let test = target["test"].as_bool().unwrap_or(false);
        parsed.push(Target { name: text(target, "name")?.to_owned(), kinds, test });
    }
    Ok(Member { name, targets: parsed })
}

/// A string field of a `cargo metadata` object.
fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value[field].as_str().ok_or_else(|| format!("cargo metadata: a {field} is missing"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers;

    /// The `-p` package names of a shard's commands, in order.
    fn packages(shard: Shard) -> Vec<String> {
        shard.packages()
    }

    /// A `cargo metadata` target of `kind` named `name`, with a `src_path` in its directory.
    fn target(package: &str, name: &str, kind: &str) -> Value {
        target_with_test(package, name, kind, matches!(kind, "lib" | "test" | "bin" | "bench"))
    }

    fn target_with_test(package: &str, name: &str, kind: &str, test: bool) -> Value {
        serde_json::json!({ "name": name, "kind": [kind], "test": test, "src_path": format!("crates/{package}/tests/{name}/main.rs") })
    }

    /// A `cargo metadata` package named `name` with `targets`, and the id `workspace_members` lists.
    fn package(name: &str, targets: Vec<Value>) -> Value {
        serde_json::json!({ "id": format!("path+file:///ws/{name}#0.1.0"), "name": name, "targets": targets })
    }

    /// Synthetic `cargo metadata` for a workspace of every package the shard map names. The ui crate
    /// has `ui_targets` as `(name, kind)` pairs; `extra` adds members and `omit` drops packages.
    fn workspace(ui_targets: &[(&str, &str)], extra: &[&str], omit: &[&str]) -> Value {
        workspace_with(ui_targets, &[], extra, omit)
    }

    fn workspace_with(ui_targets: &[(&str, &str)], ui_extra: &[Value], extra: &[&str], omit: &[&str]) -> Value {
        let mut names: Vec<String> = SHARDS.into_iter().flat_map(packages).collect();
        names.sort();
        names.dedup();
        names.retain(|name| !omit.contains(&name.as_str()));
        names.extend(extra.iter().map(|name| (*name).to_owned()));

        let packages: Vec<Value> = names
            .iter()
            .map(|name| {
                if name == UI_CRATE {
                    let mut targets: Vec<Value> = ui_targets.iter().map(|(target_name, kind)| target(name, target_name, kind)).collect();
                    targets.extend(ui_extra.iter().cloned());
                    package(name, targets)
                } else {
                    package(name, vec![target(name, "lib", "lib")])
                }
            })
            .collect();
        let ids: Vec<Value> = packages.iter().map(|pkg| pkg["id"].clone()).collect();
        serde_json::json!({ "workspace_members": ids, "packages": packages })
    }

    /// The ui crate's targets of a healthy workspace: its lib, its `it` binary and one whole target.
    const HEALTHY_UI: &[(&str, &str)] = &[("texturecraft_ui_egui", "lib"), ("it", "test"), ("autosave_files", "test")];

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
    fn rest_shard_skips_exactly_the_filters_of_shards_a_and_b() {
        let args = &Shard::UiRest.commands(&[])[0];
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
    fn a_directory_test_target_is_discovered_and_run_whole_by_shard_a() {
        let ui_targets = [("texturecraft_ui_egui", "lib"), ("it", "test"), ("autosave_files", "test"), ("new_dir_target", "test")];
        let meta = workspace(&ui_targets, &[], &[]);

        validate_coverage(&meta).expect("a healthy workspace passes validation");
        let whole = ui_whole_targets(&meta).expect("ui whole targets");

        assert_eq!(whole, ["autosave_files", "new_dir_target"]);
        let commands = Shard::UiFilterA.commands(&whole);
        assert!(commands.iter().any(|args| args.windows(2).any(|pair| pair[0] == "--test" && pair[1] == "new_dir_target")));
    }

    #[test]
    fn a_workspace_member_in_no_shard_fails_validation() {
        let meta = workspace(HEALTHY_UI, &["texturecraft-new"], &[]);

        let error = validate_coverage(&meta).expect_err("an unsharded member must fail");
        assert!(error.contains("texturecraft-new"), "{error}");
    }

    #[test]
    fn a_shard_naming_a_non_member_fails_validation() {
        let meta = workspace(HEALTHY_UI, &[], &["xtask"]);

        let error = validate_coverage(&meta).expect_err("a shard naming a non-member must fail");
        assert!(error.contains("xtask"), "{error}");
    }

    #[test]
    fn a_bin_target_on_the_ui_crate_fails_validation_naming_it() {
        let mut ui_targets = HEALTHY_UI.to_vec();
        ui_targets.push(("texturecraft_ui_helper", "bin"));
        let meta = workspace(&ui_targets, &[], &[]);

        let error = validate_coverage(&meta).expect_err("an uncovered test-bearing kind must fail");
        assert!(error.contains(UI_CRATE) && error.contains("texturecraft_ui_helper") && error.contains("bin"), "{error}");
    }

    #[test]
    fn a_ui_example_with_tests_fails_validation_naming_it() {
        let example = target_with_test(UI_CRATE, "probe", "example", true);
        let meta = workspace_with(HEALTHY_UI, &[example], &[], &[]);

        let error = validate_coverage(&meta).expect_err("an example Cargo runs tests from must fail");
        assert!(error.contains(UI_CRATE) && error.contains("probe") && error.contains("example"), "{error}");
    }

    #[test]
    fn a_ui_example_without_tests_needs_no_coverage() {
        let example = target_with_test(UI_CRATE, "probe", "example", false);
        let meta = workspace_with(HEALTHY_UI, &[example], &[], &[]);

        validate_coverage(&meta).expect("an example without tests is covered by needing none");
    }

    #[test]
    fn a_ui_target_of_an_unknown_test_bearing_kind_fails_validation() {
        let unknown = target_with_test(UI_CRATE, "probe", "future-kind", true);
        let meta = workspace_with(HEALTHY_UI, &[unknown], &[], &[]);

        assert!(validate_coverage(&meta).is_err());
    }

    #[test]
    fn a_ui_crate_without_its_it_target_fails_validation() {
        let meta = workspace(&[("texturecraft_ui_egui", "lib"), ("autosave_files", "test")], &[], &[]);

        assert!(validate_coverage(&meta).is_err());
    }

    #[test]
    fn the_gate_jobs_differ_only_in_permissions_and_event() {
        // ci.yml calls the shared gate twice: trusted runs (push to main, nightly) with the
        // `actions: write` cache replacement needs, and pull requests and manual runs read-only.
        // The inputs must stay identical or the two events would run different gates.
        let ci = std::fs::read_to_string(crate::root().join(".github/workflows/ci.yml")).expect("ci.yml");
        let (trusted, readonly) = ci.split_once("\n  gate-readonly:").expect("a read-only gate job");
        let with_block = |job: &str| {
            job.split_once("\n    with:\n").expect("a with block").1.lines().take_while(|line| line.starts_with("      ")).collect::<Vec<_>>().join("\n")
        };

        assert_eq!(with_block(trusted), with_block(readonly), "the gate jobs' inputs differ");
        // The permission line itself, at its mapping indent, so a comment mentioning the grant
        // cannot satisfy or trip these assertions.
        let grants_write = |job: &str| job.lines().any(|line| line == "      actions: write");
        assert!(grants_write(trusted), "the trusted job grants cache replacement its write");
        assert!(!grants_write(readonly), "the read-only job must not grant write");
        assert!(readonly.contains("name: gate"), "check names match the trusted job");
    }

    #[test]
    fn the_real_workspace_passes_validation_and_runs_its_ui_test_targets_whole() {
        let meta = crate::metadata().expect("cargo metadata");
        validate_coverage(&meta).expect("the shard map covers the workspace");
        let whole = ui_whole_targets(&meta).expect("ui whole targets");

        // The expected list comes from the raw metadata, not from the discovery code under test
        let packages = meta["packages"].as_array().expect("packages");
        let ui = packages.iter().find(|pkg| pkg["name"] == UI_CRATE).expect("the ui package");
        let mut expected: Vec<String> = ui["targets"]
            .as_array()
            .expect("ui targets")
            .iter()
            .filter(|target| target["kind"].as_array().is_some_and(|kinds| kinds.iter().any(|kind| kind == "test")))
            .filter(|target| target["name"] != UI_IT_TARGET)
            .filter_map(|target| target["name"].as_str().map(str::to_owned))
            .collect();
        expected.sort();

        assert!(!whole.is_empty());
        assert_eq!(whole, expected);
    }
}
