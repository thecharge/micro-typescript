//! Differential testing against a reference JS engine (Node), VM-SPEC §10.4.
//!
//! For the pure-compute subset, an MTSC-TS program (without erased type
//! annotations, so it is also valid JavaScript) MUST produce the same
//! observable output on the emulator and on Node. Programs that `return` a
//! number also have that compared. Skipped automatically if `node` is absent.

use std::process::Command;

/// Run a program on Node: console.log lines, then the return value.
fn node_run(program: &str) -> Option<(Vec<String>, Option<f64>)> {
    // Wrap so top-level `return` works; print the result with a marker.
    let js = format!(
        "const r = (function(){{ {program} }})(); if (r !== undefined) console.log('__RET__' + r);",
        program = program
    );
    let out = Command::new("node").arg("-e").arg(&js).output().ok()?;
    if !out.status.success() {
        return None; // not valid JS / node error → skip this case
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut console = Vec::new();
    let mut result = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("__RET__") {
            result = rest.parse::<f64>().ok();
        } else {
            console.push(line.to_string());
        }
    }
    Some((console, result))
}

fn node_available() -> bool {
    Command::new("node").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

/// Assert the emulator and Node agree on console output and numeric result.
fn assert_matches_node(program: &str) {
    let Some((node_console, node_result)) = node_run(program) else {
        return; // node missing or rejected the program — skip
    };
    let emu = mtsc_emu::run_source(program).unwrap_or_else(|e| panic!("{program}: {e}"));
    assert!(emu.trap.is_none(), "{program}: emulator trapped: {:?}", emu.trap);
    assert_eq!(emu.console, node_console, "console mismatch for: {program}");
    assert_eq!(emu.result, node_result, "result mismatch for: {program}");
}

#[test]
fn arithmetic_matches_node() {
    if !node_available() {
        eprintln!("node not available — skipping differential tests");
        return;
    }
    for p in [
        "return (2 * 2) + 1;",
        "return 2 + 3 * 4;",
        "return 17 % 5;",
        "return 2 ** 10;",
        "console.log(0.1 + 0.2); return 0;",
        "return 1 / 0;",
        "console.log(10 - 2 - 3); return 0;",
    ] {
        assert_matches_node(p);
    }
}

#[test]
fn control_flow_and_functions_match_node() {
    if !node_available() {
        return;
    }
    assert_matches_node(
        "let s = 0; let i = 1; while (i <= 100) { s = s + i; i = i + 1; } return s;",
    );
    assert_matches_node("function add(a, b) { return a + b; } return add(20, 22);");
    assert_matches_node(
        "function f(n){ if (n <= 1) { return 1; } return n * f(n - 1); } return f(6);",
    );
    assert_matches_node(
        "let x = 7; if (x > 3) { console.log('big'); } else { console.log('small'); } return x;",
    );
}

#[test]
fn comparisons_and_strings_match_node() {
    if !node_available() {
        return;
    }
    assert_matches_node(
        "console.log(3 < 5); console.log(2 === 2); console.log(2 !== 3); return 0;",
    );
    assert_matches_node("console.log('x=' + 1 + ' ok=' + true); return 0;");
    assert_matches_node("let i = 0; while (i < 3) { console.log(i); i = i + 1; } return i;");
}

#[test]
fn classes_match_node() {
    if !node_available() {
        return;
    }
    assert_matches_node(
        "class C { constructor(v){ this.v = v; } inc(b){ this.v = this.v + b; return this.v; } } \
         let c = new C(10); c.inc(5); return c.inc(2);",
    );
}
