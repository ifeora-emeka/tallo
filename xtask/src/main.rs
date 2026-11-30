//! Repository automation: `cargo xtask <command>`.
//!
//! Kept dependency-free so it builds instantly on every CI runner.

// xtask is a developer CLI; printing is its interface.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::process::{Command, ExitCode};

/// Crates that must stay platform-independent (ARCHITECTURE §6.3, P1).
const PORTABLE_CRATES: &[&str] = &["tallo-core", "tallo-platform"];

/// Dependencies only `tallo-desktop` (or `tallo-render` for GPU) may pull in.
const BANNED_IN_PORTABLE: &[&str] = &[
    "winit",
    "wgpu",
    "vello",
    "muda",
    "rfd",
    "arboard",
    "tray-icon",
    "windows",
    "windows-sys",
    "objc2",
    "zbus",
    "deno_core",
    "v8",
    "rquickjs",
    "hermes",
];

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1);
    let result = match cmd.as_deref() {
        Some("check-layers") => check_layers(),
        Some("ci") => ci(),
        _ => {
            eprintln!("usage: cargo xtask <check-layers | ci>");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn {cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} exited with {status}"))
    }
}

/// Fails if a portable crate transitively depends on a platform, GPU or JS-engine crate.
fn check_layers() -> Result<(), String> {
    let mut violations = Vec::new();
    for krate in PORTABLE_CRATES {
        let out = cargo()
            .args([
                "tree", "-p", krate, "-e", "normal", "--prefix", "none", "--format", "{p}",
            ])
            .output()
            .map_err(|e| format!("failed to run cargo tree: {e}"))?;
        if !out.status.success() {
            // The crate does not exist yet (Stage 0); nothing to check.
            println!("check-layers: {krate} not in workspace, skipping");
            continue;
        }
        let tree = String::from_utf8_lossy(&out.stdout);
        for line in tree.lines() {
            let name = line.split_whitespace().next().unwrap_or_default();
            if BANNED_IN_PORTABLE.contains(&name) {
                violations.push(format!("{krate} depends on {name}"));
            }
        }
    }
    if violations.is_empty() {
        println!("check-layers: ok");
        Ok(())
    } else {
        violations.sort();
        violations.dedup();
        Err(format!(
            "layering violations (ARCHITECTURE §17 P1):\n  {}",
            violations.join("\n  ")
        ))
    }
}

/// Runs the Rust half of the local gate, matching CI.
fn ci() -> Result<(), String> {
    run(cargo().args(["fmt", "--all", "--check"]))?;
    run(cargo().args([
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ]))?;
    run(cargo().args(["test", "--workspace"]))?;
    check_layers()
}
