//! End-to-end tests: compile real MTSC-TS *source* and run the bytecode on the
//! interpreter, asserting observable results. This is the proof that the system
//! runs TypeScript, not hand-written bytecode.

use mtsc_core::vm::{Config, NullHost, Slice};
use mtsc_core::Vm;
use mtsc_resident::compile;
use mtsc_value::{Tagged, ValueRepr};

/// Compile TS source, run to completion, return the numeric result.
fn eval(src: &str) -> f64 {
    let module = compile(src).unwrap_or_else(|e| panic!("compile error: {e}"));
    let mut vm: Vm<Tagged, NullHost> = Vm::new(module, NullHost, Config::default()).unwrap();
    vm.start(0).unwrap();
    loop {
        match vm.run_slice() {
            Slice::Done(v) => return v.as_number(),
            Slice::Yielded => continue,
            other => panic!("unexpected: {other:?}"),
        }
    }
}

fn eval_bool(src: &str) -> bool {
    let module = compile(src).unwrap();
    let mut vm: Vm<Tagged, NullHost> = Vm::new(module, NullHost, Config::default()).unwrap();
    vm.start(0).unwrap();
    loop {
        match vm.run_slice() {
            Slice::Done(v) => return v.is_truthy(),
            Slice::Yielded => continue,
            other => panic!("unexpected: {other:?}"),
        }
    }
}

#[test]
fn arithmetic_and_precedence() {
    assert_eq!(eval("return (2 * 2) + 1;"), 5.0);
    assert_eq!(eval("return 2 + 3 * 4;"), 14.0); // precedence
    assert_eq!(eval("return (2 + 3) * 4;"), 20.0);
    assert_eq!(eval("return 10 - 2 - 3;"), 5.0); // left assoc
    assert_eq!(eval("return 2 ** 3 ** 2;"), 512.0); // right assoc
    assert_eq!(eval("return 17 % 5;"), 2.0);
    assert_eq!(eval("return -5 + 8;"), 3.0);
}

#[test]
fn ieee_float_semantics() {
    // The headline conformance claim, from actual TypeScript source.
    assert_eq!(eval("let x = 0.1; let y = 0.2; return x + y;"), 0.30000000000000004);
    assert_eq!(eval("return 1 / 0;"), f64::INFINITY);
}

#[test]
fn let_const_and_assignment() {
    assert_eq!(eval("let a = 3; let b = 4; return a * b;"), 12.0);
    assert_eq!(eval("let a = 1; a = a + 10; a = a * 2; return a;"), 22.0);
    assert_eq!(eval("const k = 7; return k;"), 7.0);
}

#[test]
fn type_annotations_are_erased() {
    // TypeScript (not JS): annotations must be accepted and have no runtime effect.
    assert_eq!(eval("let x: number = 2; let y: number = 3; return x + y;"), 5.0);
    assert_eq!(eval("let z: number | undefined = 9; return z;"), 9.0);
    assert_eq!(eval("let a: number[] = undefined; return 1;"), 1.0); // ': T[]' parses and erases
}

#[test]
fn comparisons_and_logic() {
    assert!(eval_bool("return 3 < 5;"));
    assert!(!eval_bool("return 3 > 5;"));
    assert!(eval_bool("return 2 === 2;"));
    assert!(eval_bool("return 2 !== 3;"));
    assert!(eval_bool("return true && (1 < 2);"));
    assert!(!eval_bool("return false && (1 < 2);"));
    assert!(eval_bool("return false || (2 <= 2);"));
    assert!(!eval_bool("return !true;"));
}

#[test]
fn short_circuit_keeps_lhs_value() {
    // `a || b` yields a when a truthy; numeric truthiness.
    assert_eq!(eval("return 5 || 9;"), 5.0);
    assert_eq!(eval("return 0 || 9;"), 9.0);
    assert_eq!(eval("return 5 && 9;"), 9.0);
    assert_eq!(eval("return 0 && 9;"), 0.0);
}

#[test]
fn if_else_control_flow() {
    assert_eq!(eval("let x = 0; if (1 < 2) { x = 10; } else { x = 20; } return x;"), 10.0);
    assert_eq!(eval("let x = 0; if (1 > 2) { x = 10; } else { x = 20; } return x;"), 20.0);
    assert_eq!(eval("let x = 5; if (x > 3) x = x + 1; return x;"), 6.0);
}

#[test]
fn while_loop_sums() {
    // Exercises a back-edge (gas yield) and mutation.
    let src = "let sum = 0; let i = 0; while (i < 5) { sum = sum + i; i = i + 1; } return sum;";
    assert_eq!(eval(src), 10.0); // 0+1+2+3+4
    let src2 = "let n = 0; let i = 1; while (i <= 10) { n = n + i; i = i + 1; } return n;";
    assert_eq!(eval(src2), 55.0);
}

#[test]
fn nested_blocks_and_shadowing() {
    assert_eq!(eval("let x = 1; { let x = 2; } return x;"), 1.0);
    assert_eq!(eval("let x = 1; { let y = 41; x = x + y; } return x;"), 42.0);
}

#[test]
fn let_initializer_temp_does_not_clobber_destination() {
    // Regression: `let x = A + B` after other locals must not allocate the
    // right operand to x's own register (which produced `B + B`).
    assert_eq!(eval("let a = 1; let b = 2; let c = a + b; return c;"), 3.0);
    assert_eq!(eval("let a = 1; let approx = 0.1 + 0.2; return approx;"), 0.30000000000000004);
    // The full program shape that exposed it on hardware:
    let src = "let total = 0; let i = 1; while (i <= 10) { total = total + i; i = i + 1; } \
               let approx = 0.1 + 0.2; return approx;";
    assert_eq!(eval(src), 0.30000000000000004);
}

#[test]
fn comments_are_ignored() {
    assert_eq!(eval("// a line comment\nreturn 1 + /* inline */ 2;"), 3.0);
}

#[test]
fn syntax_errors_are_named_not_silent() {
    assert!(compile("let = 5;").is_err()); // missing name
    assert!(compile("return (1 + ;").is_err()); // missing operand
    assert!(compile("return 1 +").is_err()); // truncated
    assert!(compile("@").is_err()); // unexpected char
    let e = compile("return x;").unwrap_err(); // undefined variable
    assert!(format!("{e}").contains("undefined variable"));
}

#[test]
fn deeply_nested_parens_fail_cleanly_not_oom() {
    // Beyond MAX_NEST → clean compile error, never a stack overflow/OOM.
    let mut s = String::from("return ");
    for _ in 0..200 {
        s.push('(');
    }
    s.push('1');
    for _ in 0..200 {
        s.push(')');
    }
    s.push(';');
    assert!(compile(&s).is_err());
}
