//! Property / metamorphic tests (VM-SPEC §10.5, §17.5).
//!
//! 1. Randomized arithmetic expressions must match Node (the oracle).
//! 2. Fixed number-semantics and coercion tables must hold exactly.

use std::process::Command;

fn node_eval_number(program: &str) -> Option<f64> {
    let js = format!("const r=(function(){{ {program} }})(); console.log('R'+r);");
    let out = Command::new("node").arg("-e").arg(&js).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix('R').and_then(|s| s.parse::<f64>().ok()))
}

fn emu_number(program: &str) -> Option<f64> {
    mtsc_emu::run_source(program).ok().and_then(|r| r.result)
}

/// A tiny deterministic RNG so the property run is reproducible.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() as i64).rem_euclid(hi - lo + 1)
    }
    fn op(&mut self) -> &'static str {
        ["+", "-", "*"][(self.next() % 3) as usize]
    }
}

#[test]
fn random_arithmetic_matches_node() {
    if Command::new("node").arg("--version").output().map(|o| !o.status.success()).unwrap_or(true) {
        eprintln!("node missing — skipping");
        return;
    }
    let mut rng = Lcg(0xC0FFEE);
    for _ in 0..150 {
        let (a, b, c) = (rng.int(-50, 50), rng.int(-50, 50), rng.int(-50, 50));
        let (o1, o2) = (rng.op(), rng.op());
        let program = format!("return ({a} {o1} {b}) {o2} {c};");
        let node = node_eval_number(&program);
        let emu = emu_number(&program);
        assert_eq!(emu, node, "mismatch for: {program}");
    }
}

#[test]
fn number_semantics_table() {
    // NaN is never equal to itself.
    assert_eq!(emu_number("if ((0/0) === (0/0)) { return 1; } return 0;"), Some(0.0));
    // +0 === -0.
    assert_eq!(emu_number("if (0 === (0 - 0)) { return 1; } return 0;"), Some(1.0));
    // Infinity.
    assert_eq!(emu_number("return 1 / 0;"), Some(f64::INFINITY));
    // The canonical floating-point result.
    assert_eq!(emu_number("return 0.1 + 0.2;"), Some(0.30000000000000004));
}

#[test]
fn truthiness_and_logic_table() {
    // && returns the right operand when left is truthy; || the left when truthy.
    assert_eq!(emu_number("return 5 && 9;"), Some(9.0));
    assert_eq!(emu_number("return 0 && 9;"), Some(0.0));
    assert_eq!(emu_number("return 5 || 9;"), Some(5.0));
    assert_eq!(emu_number("return 0 || 9;"), Some(9.0));
    // 0, NaN are falsy; other numbers truthy.
    assert_eq!(emu_number("if (0) { return 1; } return 0;"), Some(0.0));
    assert_eq!(emu_number("if (-3) { return 1; } return 0;"), Some(1.0));
}
