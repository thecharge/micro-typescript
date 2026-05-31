//! Emulator end-to-end tests: TS source in, observable output out.

use mtsc_emu::run_source;

#[test]
fn console_log_is_captured_and_formatted() {
    let r = run_source("console.log(1 + 2); console.log(0.1 + 0.2); return 0;").unwrap();
    assert_eq!(r.console, vec!["3".to_string(), "0.30000000000000004".to_string()]);
    assert!(r.trap.is_none());
}

#[test]
fn console_log_booleans_and_undefined() {
    let r = run_source("console.log(1 < 2); console.log(undefined); return 0;").unwrap();
    assert_eq!(r.console, vec!["true".to_string(), "undefined".to_string()]);
}

#[test]
fn now_and_delay_advance_the_clock() {
    // `now()` is a Core built-in; the mock clock advances by `delay`.
    let r = run_source("let a = now(); delay(50); return now() - a;").unwrap();
    assert_eq!(r.result, Some(50.0));
    assert!(r.trap.is_none());
}

#[test]
fn while_loop_result_and_ops_counted() {
    let src = "let n = 0; let i = 0; while (i < 10) { n = n + i; i = i + 1; } return n;";
    let r = run_source(src).unwrap();
    assert_eq!(r.result, Some(45.0));
    assert!(r.ops > 0);
    assert!(r.trap.is_none());
}

#[test]
fn console_inside_loop() {
    let src = "let i = 0; while (i < 3) { console.log(i); i = i + 1; } return i;";
    let r = run_source(src).unwrap();
    assert_eq!(r.console, vec!["0".to_string(), "1".to_string(), "2".to_string()]);
    assert_eq!(r.result, Some(3.0));
}

#[test]
fn compile_error_is_reported() {
    let e = run_source("let = 1;").unwrap_err();
    assert!(e.contains("compile error"));
}

#[test]
fn unknown_function_is_named() {
    let e = run_source("foo(1);").unwrap_err();
    assert!(e.contains("unknown function"), "got: {e}");
}
