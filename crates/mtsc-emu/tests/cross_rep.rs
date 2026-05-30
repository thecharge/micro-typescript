//! Cross-representation equivalence (VM-SPEC §6.4): the same program MUST
//! produce identical observable output under NaN-box and tagged-union.

use mtsc_emu::run_source_both;

fn assert_same(src: &str) {
    let (tagged, nanbox, same) = run_source_both(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    assert!(same, "rep mismatch for {src}\n tagged={tagged:?}\n nanbox={nanbox:?}");
}

#[test]
fn numbers_floats_and_ieee() {
    assert_same("return (2 * 2) + 1;");
    assert_same("let x = 0.1; let y = 0.2; console.log(x + y); return x + y;");
    assert_same("return 1 / 0;"); // Infinity
    assert_same("return 0 - 0;"); // signed zero handling
    assert_same("return 2 ** 10;");
}

#[test]
fn control_flow_and_functions() {
    assert_same("let s = 0; let i = 1; while (i <= 100) { s = s + i; i = i + 1; } return s;");
    assert_same("function f(n){ if (n <= 1) { return 1; } return n * f(n - 1); } return f(6);");
    assert_same("let x = 7; if (x > 3) { console.log(\"big\"); } else { console.log(\"small\"); } return x;");
}

#[test]
fn classes_strings_and_hal() {
    assert_same("class C { constructor(v){ this.v = v; } get(){ return this.v; } } let c = new C(9); return c.get();");
    assert_same("console.log(\"x=\" + 1 + \" ok=\" + true); return 0;");
    assert_same("analogWrite(25, 512); digitalWrite(13, 1); return 0;");
}
