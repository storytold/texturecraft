//! `texturecraft-cli graph`: renders a graph text file to PNGs with the graph runtime, on the CPU.

use std::io::Write;
use std::sync::mpsc;
use std::time::Duration;

use texturecraft_graph::context::{Cancel, EvalContext, Files};
use texturecraft_graph::graph::Graph;
use texturecraft_graph::png;

use crate::args::GraphArgs;
use crate::error::CliError;

/// Most `--param` flags one call takes.
const MAX_PARAMS: usize = 4096;

/// `name=v` or `name=v,v,...` as the name and its numbers.
fn param(text: &str) -> Result<(&str, Vec<f32>), String> {
    let (name, values) = text.rsplit_once('=').ok_or_else(|| format!("--param `{text}`: want <name>=<value>"))?;
    let values =
        values.split(',').map(|v| v.trim().parse::<f32>().map_err(|_| format!("--param `{text}`: `{v}` is not a number"))).collect::<Result<Vec<_>, _>>()?;
    Ok((name, values))
}

/// Output names as file names: anything but letters, digits, `-` and `_` becomes `_`.
fn file_stem(name: &str) -> String {
    let stem: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if stem.is_empty() { "output".to_string() } else { stem }
}

pub(crate) fn render(a: &GraphArgs, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), CliError> {
    let (input, dir) = (a.input.as_path(), a.dir.as_path());
    // clap keeps --size to 1-8192 and --depth to 8 or 16, and --timeout above zero
    let size = a.size.map(|s| s as usize);
    let depth = if a.depth.as_deref() == Some("16") { 16 } else { 8 };
    let timeout = a.timeout;
    let params = &a.param;
    if params.len() > MAX_PARAMS {
        return Err(CliError::Message(format!("at most {MAX_PARAMS} --param flags")));
    }

    // read as the runtime's own loader does: live links resolved next to the file, legacy outputs as output nodes
    let (mut g, issues) = Graph::load_file(input).map_err(|e| format!("{}: {e}", input.display()))?;
    for i in &issues {
        let _ = writeln!(err, "warning: {i}");
    }
    for p in params {
        let (name, values) = param(p)?;
        g.set_param(name, &values)?;
    }
    if let Some(seed) = a.seed {
        g.seed_offset = seed;
    }
    let outputs: Vec<&str> = a.output.iter().map(String::as_str).collect();
    if !outputs.is_empty() {
        g.keep_outputs(&outputs)?;
    }
    g.validate().map_err(|e| e.to_string())?;

    let cancel = Cancel::new();
    let ec = EvalContext { cancel: cancel.clone(), files: Files::disk(), ..EvalContext::default() };
    // the time limit is the host's: a timer sets the cancel flag, the runtime never reads a clock
    let (done, stop) = mpsc::channel::<()>();
    let timer = timeout.map(|t| {
        let cancel = cancel.clone();
        std::thread::spawn(move || {
            if let Err(mpsc::RecvTimeoutError::Timeout) = stop.recv_timeout(Duration::from_secs_f64(t)) {
                cancel.cancel();
            }
        })
    });
    let t0 = std::time::Instant::now();
    let result = g.evaluate_in(&ec, size, &[]);
    drop(done);
    if let Some(t) = timer {
        let _ = t.join();
    }
    let rendered = result
        .map_err(|e| if cancel.is_cancelled() { format!("cancelled after the --timeout of {} s", timeout.unwrap_or_default()) } else { e.to_string() })?;
    let secs = t0.elapsed().as_secs_f64();

    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for (name, t) in &rendered {
        let path = dir.join(format!("{}.png", file_stem(name)));
        std::fs::write(&path, png::encode(t.w, t.h, &t.px, depth)).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        let _ = writeln!(out, "{}", path.display());
    }
    let _ = writeln!(err, "rendered {} output(s) in {secs:.2} s", rendered.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_and_file_names() {
        assert_eq!(param("level=0.5").unwrap(), ("level", vec![0.5]));
        assert_eq!(param("a=b=1,2").unwrap(), ("a=b", vec![1.0, 2.0]));
        assert!(param("level").is_err());
        assert!(param("level=x").is_err());
        assert_eq!(file_stem("base color/1"), "base_color_1");
        assert_eq!(file_stem(""), "output");
    }
}
