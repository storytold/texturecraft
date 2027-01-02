use std::sync::{Arc, atomic::AtomicBool};

use super::{CookReservation, CookedMaterial, EngineError, Result};
use serde_json::{Map, Value};
use texturecraft_core::LayerId;

#[cfg(not(target_arch = "wasm32"))]
use {
    super::{CookedMap, LinkMemoryBudget, MaterialInterface, cook_report::CookReport, materialcraft_tool, quiet},
    std::path::Path,
    texturecraft_core::{BakedMap, Channel},
};

/// A re-cook of a linked layer, to run anywhere (a worker thread) and hand back to
/// [`crate::Session::apply_link_cook`].
#[derive(Clone, Debug)]
pub struct LinkJob {
    pub layer: LayerId,
    pub package: Arc<Vec<u8>>,
    /// The source package extension (`mcmat`, `mcraft` or `sbs`).
    pub source_ext: &'static str,
    /// The named graph in a linked material; direct package imports use its default.
    pub graph: Option<String>,
    /// Pixels across: the layer's picked resolution (default: the texture set's)
    pub size: u32,
    /// Every parameter's value, by id, in MaterialCraft's typed form.
    pub values: Map<String, Value>,
    /// Graph inputs matched to mesh maps and encoded one at a time in the worker.
    pub input_identifiers: Vec<String>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) baked: Option<texturecraft_compose::BakedMaps>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) budget: LinkMemoryBudget,
}

#[cfg(not(target_arch = "wasm32"))]
fn io(error: impl std::fmt::Display) -> EngineError {
    EngineError::Other(error.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let metadata = std::fs::symlink_metadata(path).map_err(io)?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(io(format!("invalid or oversized cook output: {}", path.display())));
    }

    #[cfg(unix)]
    let mut file = {
        use rustix::fs::{Mode, OFlags, open};

        // The generated output must stay a regular file between inspection and open
        let descriptor = open(path, OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty()).map_err(io)?;
        std::fs::File::from(descriptor)
    };

    #[cfg(not(unix))]
    let mut file = std::fs::File::open(path).map_err(io)?;
    if !file.metadata().map_err(io)?.is_file() {
        return Err(io(format!("invalid cook output: {}", path.display())));
    }

    // Output that changes length while it is read is an error, not part of it
    let bytes = texturecraft_formats::read_whole(&mut file, metadata.len(), path).map_err(io)?;

    if bytes.len() as u64 > limit {
        return Err(io("cook output exceeds the remaining budget"));
    }

    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
const CANCEL_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(20);

/// Longest one MaterialCraft cook may run: a cook takes about a second at 2K, so a cook still
/// running after this has hung. It is then stopped, its process ended and reaped, and its work
/// folder removed, and the cook fails with an error that says so.
#[cfg(not(target_arch = "wasm32"))]
pub const COOK_DEADLINE: std::time::Duration = std::time::Duration::from_secs(300);

/// The cook processes running now, and whether the app is closing: every cook then stops
#[cfg(not(target_arch = "wasm32"))]
static RUNNING_COOKS: (std::sync::Mutex<usize>, std::sync::Condvar) = (std::sync::Mutex::new(0), std::sync::Condvar::new());
#[cfg(not(target_arch = "wasm32"))]
static APP_CLOSING: AtomicBool = AtomicBool::new(false);

/// Stop every MaterialCraft cook, now and later, and return once their processes are ended and
/// reaped: for the app to call as it closes, so no cook outlives it.
#[cfg(not(target_arch = "wasm32"))]
pub fn stop_running_cooks() {
    APP_CLOSING.store(true, std::sync::atomic::Ordering::Relaxed);
    let (count, done) = &RUNNING_COOKS;
    let mut running = count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    while *running > 0 {
        running = done.wait(running).unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod running_cook;
#[cfg(not(target_arch = "wasm32"))]
use running_cook::RunningCook;

/// The error of a cook stopped by its caller or by the app closing
#[cfg(not(target_arch = "wasm32"))]
const COOK_CANCELED: &str = "MaterialCraft cook canceled";

/// Whether the cook's caller canceled it or the app is closing
#[cfg(not(target_arch = "wasm32"))]
fn cook_canceled(canceled: &AtomicBool) -> bool {
    use std::sync::atomic::Ordering;

    canceled.load(Ordering::Relaxed) || APP_CLOSING.load(Ordering::Relaxed)
}

/// Why a running cook must stop now, if it must
#[cfg(not(target_arch = "wasm32"))]
fn stop_reason(canceled: bool, started: std::time::Instant, deadline: std::time::Duration) -> Option<String> {
    if canceled {
        Some(COOK_CANCELED.into())
    } else if started.elapsed() >= deadline {
        Some(format!("MaterialCraft cook did not finish within {deadline:?}, so it was stopped"))
    } else {
        None
    }
}

#[cfg(windows)]
#[path = "windows_cook.rs"]
mod windows_cook;

#[cfg(not(target_arch = "wasm32"))]
fn invoke(command: std::process::Command, dir: &Path, budget: LinkMemoryBudget, canceled: &AtomicBool, deadline: std::time::Duration) -> Result<Vec<u8>> {
    const MAX_DIAGNOSTIC_BYTES: u64 = 1 << 20;
    const MAX_REPORT_BYTES: u64 = 8 << 20;
    if cook_canceled(canceled) {
        return Err(io(COOK_CANCELED));
    }

    let stdout = dir.join("reply.json");
    let stderr = dir.join("diagnostic.txt");
    let child_allowance = budget.child_allowance();
    let (success, status) = run_bounded(&command, &stdout, &stderr, child_allowance, canceled, deadline)?;
    if !success {
        let diagnostic = read_bounded(&stderr, MAX_DIAGNOSTIC_BYTES.min(budget.remaining()))?;
        return Err(io(format!(
            "MaterialCraft cook failed ({status}, {child_allowance} bytes of RAM available within the configured cap): {}",
            String::from_utf8_lossy(&diagnostic).trim()
        )));
    }

    read_bounded(&stdout, MAX_REPORT_BYTES.min(budget.remaining()))
}

#[cfg(windows)]
use windows_cook::run_bounded;

#[cfg(not(any(target_arch = "wasm32", windows)))]
fn run_bounded(
    command: &std::process::Command,
    stdout: &Path,
    stderr: &Path,
    remaining_bytes: u64,
    canceled: &AtomicBool,
    deadline: std::time::Duration,
) -> Result<(bool, String)> {
    let mut command = bounded_cook_command(command, remaining_bytes)?;
    let _running = RunningCook::start()?;
    let started = std::time::Instant::now();
    let mut child = command
        .stdout(std::fs::File::create(stdout).map_err(io)?)
        .stderr(std::fs::File::create(stderr).map_err(io)?)
        .spawn()
        .map_err(|error| io(format!("could not start the MaterialCraft cook: {error}. Install MaterialCraft next to TextureCraft or in a sibling MaterialCraft folder, or set MATERIALCRAFT_CLI")))?;

    loop {
        if let Some(reason) = stop_reason(cook_canceled(canceled), started, deadline) {
            let _ = child.kill();
            child.wait().map_err(io)?;
            return Err(io(reason));
        }

        match child.try_wait() {
            Ok(Some(status)) => return Ok((status.success(), status.to_string())),
            Ok(None) => std::thread::sleep(CANCEL_POLL_INTERVAL),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io(error));
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn bounded_cook_command(command: &std::process::Command, remaining_bytes: u64) -> Result<std::process::Command> {
    // Cap address space before exec so a large allocation cannot race the parent
    let mut limited = quiet(Path::new("prlimit"));
    limited.arg(format!("--as={remaining_bytes}")).arg("--").arg(command.get_program()).args(command.get_args());
    Ok(limited)
}

#[cfg(any(target_os = "macos", target_os = "freebsd"))]
fn bounded_cook_command(command: &std::process::Command, remaining_bytes: u64) -> Result<std::process::Command> {
    #[cfg(target_os = "macos")]
    const SHELL: &str = "/bin/bash";
    #[cfg(target_os = "freebsd")]
    const SHELL: &str = "/bin/sh";

    // The shell applies the process limit before replacing itself with MaterialCraft
    let mut limited = quiet(Path::new(SHELL));
    limited
        .env_remove("BASH_ENV")
        .env_remove("ENV")
        .args(["-c", r#"ulimit -v "$1" || exit 1; shift; exec -- "$@""#, "texturecraft-cook"])
        .arg((remaining_bytes / 1024).to_string())
        .arg(command.get_program())
        .args(command.get_args());
    Ok(limited)
}

#[cfg(not(any(target_arch = "wasm32", target_os = "linux", target_os = "macos", target_os = "freebsd", windows)))]
fn bounded_cook_command(_: &std::process::Command, remaining_bytes: u64) -> Result<std::process::Command> {
    Err(io(format!("This platform cannot enforce the configured MaterialCraft RAM allowance ({remaining_bytes} bytes remaining)")))
}

#[cfg(not(target_arch = "wasm32"))]
fn channel_for_usage(usage: &str) -> Option<Channel> {
    if usage == "diffuse" {
        return Some(Channel::BaseColor);
    }

    Channel::ALL.into_iter().find(|channel| channel.id() == usage)
}

#[cfg(not(target_arch = "wasm32"))]
impl LinkJob {
    pub(super) fn run_reserved(&self, reservation: CookReservation, canceled: &AtomicBool) -> Result<CookedMaterial> {
        let mut budget = self.budget;
        let pixels = u64::from(self.size) * u64::from(self.size);
        budget.check(CookedMap::decoded_bytes(pixels))?;

        let cli = materialcraft_tool("materialcraft-cli", "MATERIALCRAFT_CLI");

        // Declared before the work folder, so it drops after it: closing waits until the folder is removed
        let _running = RunningCook::start()?;

        // Cooked maps can take gigabytes: they go to the cache folder, not the system's temporary folder
        let temp = tempfile::Builder::new().prefix("texturecraft-material-").tempdir_in(crate::work_folder::work_folder()).map_err(io)?;
        let dir = temp.path();
        let ext = match self.source_ext {
            "mcmat" | "sbs" | "mcraft" => self.source_ext,
            _ => return Err(io("unknown linked source format")),
        };

        let source = dir.join(format!("source.{ext}"));
        std::fs::write(&source, &*self.package).map_err(io)?;

        let out = dir.join("maps");
        let mut export = quiet(&cli);
        export.arg("export").arg(&source).arg(&out).args(["--profile", "maps", "--size"]).arg(format!("{}x{}", self.size, self.size));
        if self.source_ext != "mcmat"
            && let Some(graph) = &self.graph
        {
            export.arg("--graph-path").arg(graph);
        }

        for (id, value) in &self.values {
            export.arg("--set").arg(format!("{id}={value}"));
        }

        if let Some(bakes) = self.baked.as_ref().filter(|bakes| !bakes.maps.is_empty()) {
            let mut identifiers = self.input_identifiers.clone();
            if self.layer == LayerId(0) {
                let mut inspect = quiet(&cli);
                if ext == "mcmat" {
                    inspect.arg("info").arg(&source);
                } else {
                    inspect.arg("run").arg(&source).arg("material.info");
                }

                let interface: MaterialInterface = serde_json::from_slice(&invoke(inspect, dir, budget, canceled, COOK_DEADLINE)?).map_err(io)?;
                identifiers = interface.inputs.into_iter().map(|input| input.identifier).collect();
            }

            for (index, identifier) in identifiers.iter().enumerate() {
                let Some((map, data)) = BakedMap::parse(identifier).and_then(|map| Some((map, bakes.maps.get(&map)?))) else {
                    continue;
                };

                let temporary_bytes = texturecraft_formats::mcmat::mesh_map_png_working_bytes(bakes.resolution, bakes.height(map), map.components());
                budget.check(temporary_bytes)?;
                budget.check_available(temporary_bytes)?;
                if cook_canceled(canceled) {
                    return Err(io(COOK_CANCELED));
                }

                let file = dir.join(format!("input{index}.png"));
                let output = std::fs::File::create(&file).map_err(io)?;
                texturecraft_formats::mcmat::write_mesh_map_png(output, bakes.resolution, map.components(), data).map_err(io)?;
                export.arg("--input").arg(format!("{identifier}={}", file.display()));
            }
        }

        let reply: CookReport = serde_json::from_slice(&invoke(export, dir, budget, canceled, COOK_DEADLINE)?).map_err(io)?;
        let mut maps = Vec::<CookedMap>::new();
        let mut size = 0;
        let has_base_color = reply.maps.iter().any(|map| map.usage == Channel::BaseColor.id());
        for map in reply.maps.into_iter().rev() {
            if cook_canceled(canceled) {
                return Err(io(COOK_CANCELED));
            }

            let Some(channel) = channel_for_usage(&map.usage) else { continue };

            if (map.usage == "diffuse" && has_base_color) || maps.iter().any(|map| map.channel == channel) {
                continue;
            }

            let path = Path::new(&map.file);
            if path.file_name().and_then(|p| p.to_str()) != Some(&map.file) || map.file.contains(['\\', ':']) {
                return Err(io("invalid map filename in MaterialCraft's export report"));
            }

            let [width, height] = map.size;
            let texels = u64::from(width) * u64::from(height);
            if width == 0 || height == 0 || width > self.size || height > self.size {
                return Err(io(format!("{} map dimensions {width}x{height} exceed the requested {} px bake", map.usage, self.size)));
            }

            let file = out.join(path);
            let metadata = std::fs::symlink_metadata(&file).map_err(io)?;
            let temporary_bytes = metadata.len().saturating_add(CookedMap::decoder_peak_bytes(texels));
            budget.check(temporary_bytes)?;
            budget.check_available(metadata.len())?;
            let bytes = read_bounded(&file, metadata.len())?;
            let decoded = CookedMap::decode(channel, bytes, map.size, &mut budget)?;
            size = size.max(width).max(height);
            maps.push(decoded);
        }

        if maps.is_empty() {
            return Err(io("MaterialCraft returned no paintable map usages"));
        }

        Ok(CookedMaterial::new(reply.material, maps, size).with_reservation(reservation))
    }
}

#[cfg(target_arch = "wasm32")]
impl LinkJob {
    pub(super) fn run_reserved(&self, _: CookReservation, _: &AtomicBool) -> Result<CookedMaterial> {
        Err(EngineError::Other("cooking a procedural material requires materialcraft-cli on a desktop".into()))
    }
}

impl LinkJob {
    /// Cook the material. The cook stops with an error once `canceled` is set or the app is closing.
    pub fn run(&self, canceled: &AtomicBool) -> Result<CookedMaterial> {
        self.run_reserved(CookReservation::for_cook().map_err(|error| EngineError::Other(error.to_string()))?, canceled)
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    /// Long enough for a loaded machine to start the shell and write its pid
    const READY_TIMEOUT: Duration = Duration::from_secs(30);

    /// The deadline for the deadline run. A cook takes about a second, so 15s lets a loaded machine
    /// (such as an instrumented coverage build) start the shell and write its pid before the deadline
    /// can end it, while keeping the added wall time short.
    const DEADLINE: Duration = Duration::from_secs(15);

    /// Slack past the deadline for killing and reaping the cook on a loaded machine
    const SLACK: Duration = Duration::from_secs(30);

    /// A cook that writes its process id to `pid` and then hangs
    fn hanging_cook(pid: &Path) -> std::process::Command {
        let mut command = std::process::Command::new("sh");
        command.arg("-c").arg(format!("echo $$ > '{}'; exec sleep 60", pid.display()));
        command
    }

    /// Whether the cook has written its whole pid line
    fn pid_written(pid: &Path) -> bool {
        std::fs::read_to_string(pid).is_ok_and(|text| text.ends_with('\n'))
    }

    /// Wait until the cook has written its whole pid line, or `finished` reports the worker has ended.
    /// Returns whether the line is there afterwards, so a cook that ended after writing it still
    /// counts, as a deadline run does.
    fn wait_for_pid(pid: &Path, finished: impl Fn() -> bool) -> bool {
        let give_up_at = Instant::now() + READY_TIMEOUT;
        while !pid_written(pid) {
            if finished() || Instant::now() >= give_up_at {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        pid_written(pid)
    }

    /// Wait until the cook has written its pid while it is still running, so a stop hits a live cook.
    /// Returns false if the cook ended first or the pid never appeared. The caller stops and joins the
    /// worker either way, then asserts this.
    fn wait_for_live_pid(pid: &Path, finished: impl Fn() -> bool + Copy) -> bool {
        wait_for_pid(pid, finished) && !finished()
    }

    /// The cook's process is gone: ended and reaped, not left as a zombie
    fn assert_reaped(pid: &Path) {
        let pid = std::fs::read_to_string(pid).unwrap_or_else(|error| panic!("the cook left no pid in {}: {error}", pid.display()));
        assert!(!Path::new("/proc").join(pid.trim()).exists(), "the cook process {} is still there", pid.trim());
    }

    /// A start time far enough back that a one-second deadline has passed
    fn started_past_a_second_deadline() -> Instant {
        Instant::now().checked_sub(Duration::from_secs(2)).expect("the clock started more than two seconds ago")
    }

    #[test]
    fn a_cook_within_its_deadline_is_not_stopped() {
        let reason = stop_reason(false, Instant::now(), Duration::from_secs(3600));

        assert!(reason.is_none(), "{reason:?}");
    }

    #[test]
    fn a_cook_past_its_deadline_is_stopped_with_the_deadline_error() {
        let reason = stop_reason(false, started_past_a_second_deadline(), Duration::from_secs(1)).expect("a cook past its deadline is stopped");

        assert!(reason.contains("did not finish within"), "{reason}");
    }

    #[test]
    fn a_canceled_cook_is_stopped_with_the_cancel_error_even_past_its_deadline() {
        let reason = stop_reason(true, started_past_a_second_deadline(), Duration::from_secs(1)).expect("a canceled cook is stopped");

        assert_eq!(reason, COOK_CANCELED);
    }

    #[test]
    fn a_cook_that_starts_once_the_app_is_closing_is_refused_before_it_runs() {
        let closing = AtomicBool::new(true);

        let error = RunningCook::start_unless(&closing).err().map(|error| error.to_string()).unwrap_or_default();

        assert!(error.contains("canceled"), "a refused cook says so: {error}");
    }

    /// A worker that has ended, joined before the check, so nothing races the observer: a deadline
    /// run accepts its complete pid, but a live stop needs a cook that is still running.
    #[test]
    fn a_finished_worker_with_a_pid_is_ready_for_a_deadline_but_not_for_a_live_stop() {
        let dir = tempfile::tempdir().unwrap();
        let pid = dir.path().join("finished.pid");
        let worker_pid = pid.clone();
        let worker = std::thread::spawn(move || std::fs::write(&worker_pid, "4242\n"));
        worker.join().unwrap().unwrap();

        // Joined, so the worker has ended
        assert!(wait_for_pid(&pid, || true), "a cook that ended after writing its pid is ready for its deadline");
        assert!(!wait_for_live_pid(&pid, || true), "a cook that has ended is not running to be stopped");
    }

    /// One test for all three stops, in this order: a cook past its deadline is ended with the
    /// deadline error, a canceled cook is ended and reaped, and once the app closes, every later cook
    /// stops as well. The app-closing flag is process-global, so it must stay last. Each cook is
    /// waited on until it has started, so the stops hit a running cook. The deadline run adds
    /// `DEADLINE` of wall time; the other two stop at once.
    #[test]
    fn a_hanging_cook_is_ended_at_its_deadline_when_canceled_and_every_cook_when_the_app_closes() {
        let dir = tempfile::tempdir().unwrap();
        let budget = LinkMemoryBudget::new(8 << 30);

        let pid = dir.path().join("deadline.pid");
        let started = Instant::now();
        let (worker_dir, worker_pid) = (dir.path().to_path_buf(), pid.clone());
        let worker = std::thread::spawn(move || invoke(hanging_cook(&worker_pid), &worker_dir, budget, &AtomicBool::new(false), DEADLINE));
        let result = worker.join().unwrap();

        let error = result.unwrap_err().to_string();
        assert!(error.contains(&format!("did not finish within {DEADLINE:?}")), "{error}");
        assert!(started.elapsed() < DEADLINE + SLACK, "the deadline took {:?}", started.elapsed());
        assert!(pid_written(&pid), "the cook did not write its pid before the deadline ended it");
        assert_reaped(&pid);

        let pid = dir.path().join("canceled.pid");
        let canceled = Arc::new(AtomicBool::new(false));
        let (worker_dir, worker_pid, worker_canceled) = (dir.path().to_path_buf(), pid.clone(), Arc::clone(&canceled));
        let worker = std::thread::spawn(move || invoke(hanging_cook(&worker_pid), &worker_dir, budget, &worker_canceled, COOK_DEADLINE));
        let ready = wait_for_live_pid(&pid, || worker.is_finished());

        canceled.store(true, Ordering::Relaxed);
        let result = worker.join().unwrap();

        assert!(ready, "the cook did not write its pid while it was running");
        let error = result.unwrap_err().to_string();
        assert!(error.contains("canceled"), "{error}");
        assert_reaped(&pid);

        let pid = dir.path().join("closing.pid");
        let (worker_dir, worker_pid) = (dir.path().to_path_buf(), pid.clone());
        let worker = std::thread::spawn(move || invoke(hanging_cook(&worker_pid), &worker_dir, budget, &AtomicBool::new(false), COOK_DEADLINE));
        let ready = wait_for_live_pid(&pid, || worker.is_finished());

        stop_running_cooks();
        let result = worker.join().unwrap();

        assert!(ready, "the cook did not write its pid while it was running");
        let error = result.unwrap_err().to_string();
        assert!(error.contains("canceled"), "{error}");
        assert_reaped(&pid);
    }
}
