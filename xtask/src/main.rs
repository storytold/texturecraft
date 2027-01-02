//! Workspace tooling: `cargo xtask <command>`.
//!
//! Pure Rust (std + serde_json, and craft-design-lint for `widgets`). `cargo` itself is invoked through
//! `std::process::Command`.

mod ico;
mod layers;
mod version;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  layers          enforce the crate dependency layering (xtask/src/layers.rs)
  widgets [--write|--list]
                  hold the UI to the suite's shared widgets (clippy.toml template, design-lint.toml and its
                  baseline); --list prints every finding, --write records the template and lower counts
  wasm            cargo check --target wasm32-unknown-unknown for the wasm crates and the web app
  ci              fmt --check, layers, widgets, clippy -D warnings, test, wasm (stops at the first failure)
  version [set X.Y.Z[-pre]]
                  print the workspace version, or set it (Cargo.toml + Cargo.lock)
  ico <out.ico> <in.png>...
                  pack square PNGs (<= 256 px) into a Windows .ico (see packaging/icons.sh)
  icns <out.icns> <in.png>...
                  pack square PNGs (16-1024 px) into a macOS .icns (see packaging/icons.sh)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result = match args.first().map(String::as_str) {
        Some("layers") => cmd_layers(),
        Some("widgets") => match rest.as_slice() {
            [] => cmd_widgets(None),
            [option] => cmd_widgets(Some(option)),
            _ => Err("usage: cargo xtask widgets [--write|--list]".into()),
        },
        Some("wasm") => cmd_wasm(),
        Some("ci") => cmd_ci(),
        Some("version") => version::run(&root(), &rest),
        Some("ico") => ico::run_ico(&rest),
        Some("icns") => ico::run_icns(&rest),
        Some("-h" | "--help" | "help") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Workspace root (parent of the xtask crate).
pub fn root() -> PathBuf {
    let xtask = Path::new(env!("CARGO_MANIFEST_DIR"));
    xtask.parent().unwrap_or(xtask).to_path_buf()
}

pub fn cargo() -> Command {
    let mut c = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    c.current_dir(root());
    c
}

pub fn run(mut cmd: Command, what: &str) -> Result<(), String> {
    eprintln!("$ {what}");
    let status = cmd.status().map_err(|e| format!("{what}: failed to spawn: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what}: exited with {status}")) }
}

/// `cargo metadata --no-deps`: the workspace members and their declared dependencies.
fn metadata() -> Result<serde_json::Value, String> {
    let out = cargo().args(["metadata", "--format-version", "1", "--no-deps"]).output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }

    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: bad JSON: {e}"))
}

fn cmd_layers() -> Result<(), String> {
    let crates = layers::from_metadata(&metadata()?)?;
    println!("Dependency layering (xtask/src/layers.rs)\n");
    for (dir, _) in layers::TABLE {
        let present = crates.iter().any(|c| c.name == layers::package(dir));
        if !present {
            if root().join("crates").join(dir).join("Cargo.toml").is_file() {
                println!("note: crates/{dir} has a Cargo.toml but is not a workspace member; not checked");
            } else {
                println!("skip: crates/{dir} (no Cargo.toml yet)");
            }
        }
    }
    println!("\n{:<28} {:<8} workspace deps", "crate", "layer");
    for c in &crates {
        let ws: Vec<&str> = c.deps.iter().filter(|d| d.workspace).map(|d| d.name.as_str()).collect();
        println!("{:<28} {:<8} {}", c.name, layers::describe(&c.name), ws.join(", "));
    }
    let violations = layers::check(&crates);
    println!();
    if violations.is_empty() {
        println!("OK: {} crates, no layering violations.", crates.len());
        Ok(())
    } else {
        println!("{} violation(s):", violations.len());
        for v in &violations {
            println!("  - {v}");
        }
        Err(format!("{} layering violation(s)", violations.len()))
    }
}

/// The design-lint findings the UI had when the check was added. A count may fall, never rise.
const DESIGN_BASELINE: &str = "design-lint.baseline.toml";

/// Keeps the UI on the suite's shared widgets, with the suite's own checker (craft-design-lint).
///
/// `clippy.toml` must carry the suite's template, which makes `cargo clippy` refuse stock egui widgets, stock
/// tooltips and raw colour constructors. The sources named in `design-lint.toml` are then read for literal sizes,
/// named colour constants and style changes, and each file's count is held at its baseline. `--list` prints every
/// finding. `--write` merges the template into `clippy.toml` and records the counts again after findings were
/// removed; it refuses, and writes nothing, when a count is above the recorded one, a file does not parse or the
/// baseline is missing.
fn cmd_widgets(option: Option<&str>) -> Result<(), String> {
    use craft_design_lint::{Baseline, Config, check, check_clippy, write_clippy};
    let root = root();
    let text = |e: craft_design_lint::Error| e.to_string();
    let config = Config::load(&root.join("design-lint.toml")).map_err(text)?;
    let baseline = root.join(DESIGN_BASELINE);
    match option {
        Some("--write") => {
            let recorded = Baseline::load(&baseline).map_err(text)?;
            let report = check(&config, &root).map_err(text)?;
            let lowered = lowered_baseline(&recorded, &report).map_err(|rises| {
                print!("{rises}");
                format!("design-system findings above the baseline; {DESIGN_BASELINE} is unchanged")
            })?;
            write_clippy(&root).map_err(text)?;
            std::fs::write(&baseline, lowered.to_toml_with_header(BASELINE_HEADER)).map_err(|e| format!("{DESIGN_BASELINE}: {e}"))?;
            println!("Wrote clippy.toml and {DESIGN_BASELINE}: {}", report.summary_line());
            Ok(())
        }
        Some("--list") => {
            print!("{}", check(&config, &root).map_err(text)?.render_with_table());
            Ok(())
        }
        Some(other) => Err(format!("unknown option `{other}`; usage: cargo xtask widgets [--write|--list]")),
        None => {
            check_clippy(&root).map_err(text)?;
            let result = Baseline::load(&baseline).map_err(text)?.check(&check(&config, &root).map_err(text)?);
            // The checker names its own command line for lowering a count; this repository's is the xtask.
            print!("{}", result.render().replace("`check --write-baseline`", "`cargo xtask widgets --write`"));
            if result.exit_code() == 0 { Ok(()) } else { Err("design-system findings above the baseline".into()) }
        }
    }
}

/// The comment at the top of the baseline file, naming this repository's commands.
const BASELINE_HEADER: &str = "# craft-design-lint baseline: finding counts per file and rule.\n# `cargo xtask widgets` fails when a count rises; after removing findings, lower it with `cargo xtask widgets --write`.\n\n";

/// The baseline `--write` may record: the counts of `report`, when none is above `recorded` and every file parses.
/// A recorded count only falls: a rise is a finding to remove, and a file that does not parse would drop its counts,
/// so either is an error: the checker's list of them.
fn lowered_baseline(recorded: &craft_design_lint::Baseline, report: &craft_design_lint::Report) -> Result<craft_design_lint::Baseline, String> {
    let result = recorded.check(report);
    if result.exit_code() == 0 { Ok(craft_design_lint::Baseline::from_report(report)) } else { Err(result.render()) }
}

/// The crates with UI code built only for the browser, which `wasm` also lints.
const WASM_UI_PACKAGES: &[&str] = &["texturecraft-ui-egui", "texturecraft-web"];

/// Packages that must build for wasm32-unknown-unknown, in dependency order.
const WASM_PACKAGES: &[&str] = &[
    "texturecraft-core",
    "texturecraft-texel",
    "texturecraft-geom",
    "texturecraft-compose",
    "texturecraft-bake",
    "texturecraft-paint",
    "texturecraft-formats",
    "texturecraft-engine",
    "texturecraft-render",
    "texturecraft-ui-egui",
    "texturecraft-web",
];

fn cmd_wasm() -> Result<(), String> {
    let members = layers::from_metadata(&metadata()?)?;
    let mut results = Vec::new();
    for pkg in WASM_PACKAGES {
        if !members.iter().any(|c| c.name == *pkg) {
            println!("skip: {pkg} (not a workspace member yet)");
            continue;
        }

        // One package per invocation, so no crate passes only thanks to features another enables.
        let mut c = cargo();
        c.args(["check", "--target", "wasm32-unknown-unknown", "-p", pkg]);
        let ok = run(c, &format!("cargo check --target wasm32-unknown-unknown -p {pkg}")).is_ok();
        results.push((*pkg, ok));
    }
    // `cargo check` does not run clippy, and host clippy does not build the browser-only UI code: lint the UI crates
    // for the browser too, so `clippy.toml` refuses stock widgets and raw colours there. `--no-deps` keeps it to them.
    let mut c = cargo();
    c.args(["clippy", "--target", "wasm32-unknown-unknown"]);
    for pkg in WASM_UI_PACKAGES.iter().filter(|pkg| members.iter().any(|c| c.name == **pkg)) {
        c.args(["-p", pkg]);
    }
    c.args(["--no-deps", "--", "-D", "warnings"]);
    let ok = run(c, "cargo clippy --target wasm32-unknown-unknown (UI crates)").is_ok();
    results.push(("clippy: UI crates", ok));
    println!("\nwasm32-unknown-unknown check:");
    for (p, ok) in &results {
        println!("  {:<6} {p}", if *ok { "ok" } else { "FAIL" });
    }
    let failed = results.iter().filter(|r| !r.1).count();
    if failed == 0 { Ok(()) } else { Err(format!("{failed} package(s) failed the wasm check")) }
}

fn cmd_ci() -> Result<(), String> {
    let cargo_step = |args: &'static [&'static str]| {
        move || {
            let mut c = cargo();
            c.args(args);
            run(c, &format!("cargo {}", args.join(" ")))
        }
    };
    type Step = (&'static str, Box<dyn Fn() -> Result<(), String>>);
    // Reject invalid dependency layering before spending time compiling and running the workspace.
    let mut steps: Vec<Step> = vec![
        ("fmt", Box::new(cargo_step(&["fmt", "--all", "--", "--check"]))),
        ("layers", Box::new(cmd_layers)),
        ("widgets", Box::new(|| cmd_widgets(None))),
        ("clippy", Box::new(cargo_step(&["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]))),
        ("test", Box::new(cargo_step(&["test", "--workspace"]))),
    ];
    // The check compiles for wasm32 and gives the same answer on any host, so the non-Windows legs
    // cover it and the slower Windows leg skips it. A skipped step is not in the list, so the
    // summary never reports it as ok.
    if cfg!(windows) {
        eprintln!("ci: wasm check not run on Windows (the other hosts cover it)");
    } else {
        steps.push(("wasm", Box::new(cmd_wasm)));
    }
    for (i, (name, step)) in steps.iter().enumerate() {
        eprintln!("\n=== ci: {name} ===");
        if let Err(e) = step() {
            println!("\nCI summary:");
            for (done, _) in &steps[..i] {
                println!("  ok    {done}");
            }
            println!("  FAIL  {name}: {e}");
            for (skipped, _) in steps.iter().skip(i + 1) {
                println!("  skip  {skipped}");
            }
            return Err(format!("ci failed at `{name}`"));
        }
    }
    println!("\nCI summary: all {} steps passed", steps.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::lowered_baseline;
    use craft_design_lint::{Baseline, Finding, Report};
    use std::path::{Path, PathBuf};

    fn report(findings: &[(&str, &'static str)]) -> Report {
        let findings = findings.iter().map(|(path, rule)| Finding { path: PathBuf::from(path), ..Finding::new(rule, 1, 1, 1, String::new()) }).collect();
        Report { findings, ..Report::default() }
    }

    #[test]
    fn write_records_a_fall_and_refuses_a_rise_or_a_file_that_does_not_parse() {
        let two = Baseline::parse(Path::new("baseline.toml"), "[\"a.rs\"]\nstyle-mutation = 2\n").unwrap();
        let fallen = lowered_baseline(&two, &report(&[("a.rs", "style-mutation")])).unwrap();
        assert_eq!(fallen.count("a.rs", "style-mutation"), 1);

        assert!(lowered_baseline(&two, &report(&[("a.rs", "style-mutation"); 3])).is_err());
        // A count that moves to another file is a rise there, though the total is unchanged.
        assert!(lowered_baseline(&two, &report(&[("a.rs", "style-mutation"), ("b.rs", "style-mutation")])).is_err());
        assert!(lowered_baseline(&two, &report(&[("a.rs", "parse")])).is_err());
    }
}
