//! The subcommands that talk over a stream (`mcp` and `serve` on stdio, through the real binary,
//! which owns stdin and stdout) and the environment variable of the control token.

use std::io::Write;
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};

fn binary() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_texturecraft-cli"));
    command.env("TEXTURECRAFT_NO_PREFS", "1").env_remove("TEXTURECRAFT_CONTROL_TOKEN");
    command
}

/// A port nothing listens on, with no token file.
fn free_port() -> String {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string()
}

#[test]
fn serve_writes_nothing_but_json_lines_to_stdout() {
    let mut child = binary().arg("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, r#"{{"id":1,"method":"ping","params":{{}}}}"#).unwrap();
    writeln!(stdin, "not json").unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let lines: Vec<_> = String::from_utf8(output.stdout).unwrap().lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(serde_json::from_str::<serde_json::Value>(line).unwrap().get("ok").is_some(), "{line}");
    }
}

#[test]
fn serve_ends_quietly_and_mcp_reports_it_when_stdin_is_closed() {
    let output = binary().arg("serve").stdin(Stdio::null()).output().unwrap();
    assert_eq!((output.status.code(), output.stdout.is_empty(), output.stderr.is_empty()), (Some(0), true, true));
    // An MCP client must open with `initialize`; end of input before it is a failed start.
    let dir = std::env::temp_dir().join(format!("tc-mcp-stdio-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let output = binary().args(["mcp", "--read-root", dir.to_str().unwrap(), "--write-root", dir.to_str().unwrap()]).stdin(Stdio::null()).output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(1), true));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("error: MCP start: "), "{}", String::from_utf8_lossy(&output.stderr));
}

fn bridge(token_flag: Option<&str>, env: Option<&str>) -> Output {
    let port = free_port();
    let mut command = binary();
    command.args(["mcp", "--bridge", &port]);
    if let Some(token) = token_flag {
        command.args(["--token", token]);
    }
    if let Some(token) = env {
        command.env("TEXTURECRAFT_CONTROL_TOKEN", token);
    }
    command.stdin(Stdio::null()).output().unwrap()
}

#[test]
fn the_control_token_variable_is_a_fallback_the_flag_wins_and_an_empty_one_is_unset() {
    let secret = "env-token-0123456789-secret";
    // Empty or blank counts as unset: the error says to set one, as when there is none.
    for blank in ["", "   "] {
        let output = bridge(None, Some(blank));
        let err = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{err}");
        assert!(err.contains("no control token: set TEXTURECRAFT_CONTROL_TOKEN"), "{err}");
    }
    // The variable is used when there is no flag: a good token gets as far as connecting.
    let err = String::from_utf8_lossy(&bridge(None, Some(secret)).stderr).into_owned();
    assert!(!err.contains("16 to 1024") && !err.contains(secret), "{err}");
    // The flag wins over a good variable: its bad value is what is reported, without echoing either.
    let err = String::from_utf8_lossy(&bridge(Some("short"), Some(secret)).stderr).into_owned();
    assert!(err.contains("control token must be 16 to 1024"), "{err}");
    assert!(!err.contains(secret) && !err.contains("short\n"), "{err}");
    // A bad value in the variable is refused too, and its value stays out of the message.
    let err = String::from_utf8_lossy(&bridge(None, Some("bad token")).stderr).into_owned();
    assert!(err.contains("control token must be 16 to 1024") && !err.contains("bad token"), "{err}");
}

#[test]
fn help_lists_the_variable_but_never_its_value() {
    let output = binary().args(["mcp", "--help"]).env("TEXTURECRAFT_CONTROL_TOKEN", "do-not-print-this-0123456789").output().unwrap();
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("TEXTURECRAFT_CONTROL_TOKEN") && !help.contains("do-not-print-this"), "{help}");
}

#[test]
fn a_variable_alone_grants_no_file_access() {
    // The token variable is for authentication only: a headless server with no roots still refuses files.
    let mut child =
        binary().arg("serve").env("TEXTURECRAFT_CONTROL_TOKEN", "env-token-0123456789-secret").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, r#"{{"id":1,"method":"project.save","params":{{"path":"never.tcraft"}}}}"#).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let reply: serde_json::Value = serde_json::from_str(String::from_utf8(output.stdout).unwrap().lines().next().unwrap()).unwrap();
    assert_eq!(reply["ok"], false, "{reply}");
}

#[test]
fn a_token_in_the_environment_does_not_require_bridge() {
    // Headless MCP must parse even when TEXTURECRAFT_CONTROL_TOKEN is set; only --token on the
    // command line requires --bridge.
    let output = binary().args(["mcp", "--fromat"]).env("TEXTURECRAFT_CONTROL_TOKEN", "env-token-0123456789-secret").output().unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{err}");
    assert!(err.contains("--fromat"), "{err}");
    assert!(!err.contains("--bridge") && !err.contains("--token is for"), "{err}");

    let output = binary().args(["mcp", "--token", "flag-token-0123456789"]).output().unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{err}");
    assert!(err.contains("--token") && err.contains("--bridge"), "{err}");
}

#[test]
fn mcp_and_serve_search_repeated_read_roots_in_launch_order() {
    let base = std::env::temp_dir().join(format!("tc-multi-roots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (first, second, out_dir, missing) = (base.join("first"), base.join("second"), base.join("out"), base.join("missing"));
    for dir in [&first, &second, &out_dir] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let png = image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]));
    png.save(first.join("in-first.png")).unwrap();
    png.save(second.join("in-second.png")).unwrap();
    // Same relative path in both roots: launch order picks `first` (valid PNG) over `second` (corrupt bytes).
    png.save(first.join("shared.png")).unwrap();
    std::fs::write(second.join("shared.png"), b"not a png").unwrap();

    let mut child = binary()
        .args([
            "mcp",
            "--automation-read-root",
            first.to_str().unwrap(),
            "--automation-read-root",
            second.to_str().unwrap(),
            "--automation-write-root",
            out_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for line in [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"resource_import","arguments":{"path":"in-first.png"}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"resource_import","arguments":{"path":"in-second.png"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"resource_import","arguments":{"path":"shared.png"}}}"#,
        ] {
            writeln!(stdin, "{line}").unwrap();
        }
    }
    let mcp_out = child.wait_with_output().unwrap();
    assert!(mcp_out.status.success(), "{}", String::from_utf8_lossy(&mcp_out.stderr));
    let replies: Vec<serde_json::Value> = String::from_utf8(mcp_out.stdout).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    for id in [2, 3, 4] {
        let reply = replies.iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("missing reply id {id}: {replies:?}"));
        assert!(reply.get("error").is_none(), "id {id} is an error reply: {reply}");
        let result = reply
            .get("result")
            .unwrap_or_else(|| panic!("id {id} has no result object: {reply}"));
        assert_ne!(result["isError"], true, "id {id} failed: {reply}");
    }

    // Mixed `--read-root` + `--automation-read-root` also works in `serve`, including duplicate roots.
    let mut serve = binary()
        .args([
            "serve",
            "--read-root",
            first.to_str().unwrap(),
            "--automation-read-root",
            second.to_str().unwrap(),
            "--read-root",
            first.to_str().unwrap(),
            "--write-root",
            out_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = serve.stdin.take().unwrap();
        writeln!(stdin, r#"{{"id":1,"method":"resource.import","params":{{"path":"in-first.png"}}}}"#).unwrap();
        writeln!(stdin, r#"{{"id":2,"method":"resource.import","params":{{"path":"in-second.png"}}}}"#).unwrap();
        writeln!(stdin, r#"{{"id":3,"method":"resource.import","params":{{"path":"shared.png"}}}}"#).unwrap();
    }
    let serve_out = serve.wait_with_output().unwrap();
    assert!(serve_out.status.success(), "{}", String::from_utf8_lossy(&serve_out.stderr));
    let replies: Vec<serde_json::Value> = String::from_utf8(serve_out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for id in [1, 2, 3] {
        let matching: Vec<&serde_json::Value> = replies.iter().filter(|r| r["id"] == id).collect();
        assert_eq!(matching.len(), 1, "id {id}: expected exactly one reply: {replies:?}");
        assert_eq!(matching[0]["ok"], true, "id {id} failed: {replies:?}");
    }

    // A missing repeated read root fails at launch before serving requests.
    let bad = binary()
        .args([
            "mcp",
            "--automation-read-root",
            first.to_str().unwrap(),
            "--automation-read-root",
            missing.to_str().unwrap(),
            "--automation-write-root",
            out_dir.to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("cannot open read root"), "{}", String::from_utf8_lossy(&bad.stderr));

    let _ = std::fs::remove_dir_all(&base);
}
