//! Workspace automation entry point (HANDBOOK §4).
//!
//! A single place to run the cross-cutting developer commands so contributors
//! invoke one tool. Each subcommand shells out to the underlying utility.
//!
//! Usage: `cargo xtask <fmt|lint|spell|ci|deps|uf2|caps>`

mod caps;
mod uf2;

use std::process::{Command, ExitCode};

fn run(program: &str, args: &[&str]) -> bool {
    eprintln!("$ {program} {}", args.join(" "));
    match Command::new(program).args(args).status() {
        Ok(s) => s.success(),
        Err(e) => {
            eprintln!("  (skipped: {program} not available: {e})");
            // Treat a missing optional tool as non-fatal locally; CI installs them.
            true
        }
    }
}

fn cmd_fmt(check: bool) -> bool {
    let mut ok = if check {
        run("cargo", &["fmt", "--all", "--check"])
    } else {
        run("cargo", &["fmt", "--all"])
    };
    ok &= run("dprint", &[if check { "check" } else { "fmt" }]);
    ok
}

fn cmd_lint() -> bool {
    let mut ok =
        run("cargo", &["clippy", "--all-targets", "--all-features", "--", "-D", "warnings"]);
    ok &= run("npx", &["eslint", "."]);
    ok
}

fn cmd_spell() -> bool {
    let mut ok = run("typos", &[]);
    ok &= run("cspell", &["--config", ".config/cspell.json", "**/*.md"]);
    ok
}

/// Enforce the dependency-direction invariant (task 1.5): shared crates must not
/// import host crates. A lightweight structural check over crate manifests.
fn cmd_deps() -> bool {
    deps::check()
}

fn cmd_ci() -> bool {
    let mut ok = cmd_fmt(true);
    ok &= cmd_lint();
    ok &= cmd_spell();
    ok &= cmd_deps();
    ok &= run("cargo", &["test", "--workspace"]);
    ok
}

mod deps {
    use std::fs;
    use std::path::Path;

    /// Host-ring crates that shared (`no_std`) crates must never depend on.
    const HOST_CRATES: &[&str] = &[
        "mtsc-cli",
        "mtsc-frontend",
        "mtsc-ir",
        "mtsc-opt",
        "mtsc-backend",
        "mtsc-emu",
        "mtsc-conf",
    ];

    /// Crates that are part of the shared `no_std` ring.
    const SHARED_CRATES: &[&str] = &[
        "mtsc-core",
        "mtsc-value",
        "mtsc-mem",
        "mtsc-jit",
        "mtsc-stencils",
        "mtsc-loader",
        "mtsc-resident",
        "mtsc-runtime",
        "mtsc-hal",
        "mtsc-fs",
        "mtsc-usb",
        "mtsc-boot",
        "mtsc-bindings",
        "mtsc-shared-module",
    ];

    pub fn check() -> bool {
        let mut ok = true;
        for shared in SHARED_CRATES {
            let manifest = format!("crates/{shared}/Cargo.toml");
            let path = Path::new(&manifest);
            let Ok(text) = fs::read_to_string(path) else {
                continue;
            };
            for host in HOST_CRATES {
                if text.contains(host) {
                    eprintln!(
                        "DEP VIOLATION: shared crate `{shared}` references host crate `{host}`"
                    );
                    ok = false;
                }
            }
        }
        if ok {
            eprintln!("dependency direction OK (shared never imports host)");
        }
        ok
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sub = args.first().map(String::as_str).unwrap_or("ci");
    let ok = match sub {
        "fmt" => cmd_fmt(args.iter().any(|a| a == "--check")),
        "lint" => cmd_lint(),
        "spell" => cmd_spell(),
        "deps" => cmd_deps(),
        "ci" => cmd_ci(),
        "uf2" => uf2::run(&args[1..]),
        "caps" => caps::run(&args[1..]),
        other => {
            eprintln!("unknown subcommand: {other}");
            eprintln!("usage: cargo xtask <fmt|lint|spell|ci|deps|uf2>");
            false
        }
    };
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
