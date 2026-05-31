//! Dialect conformance fixtures (foundation task 7.4): Core-tier programs are
//! accepted; out-of-tier / unsupported features are rejected with a *named*,
//! reasoned diagnostic — never a silent acceptance or a confusing parse error
//! (ts-dialect spec §7 / CLAUDE.md golden rule 4).

use mtsc_resident::compile;

/// The rejection message for a program that must not compile.
fn reject(src: &str) -> String {
    match compile(src) {
        Ok(_) => panic!("expected a compile error, but it compiled: {src}"),
        Err(e) => e.to_string(),
    }
}

// ---- Accepted: the Core tier ------------------------------------------------

#[test]
fn core_features_are_accepted() {
    // let/const, assignment, arithmetic, comparison, if/else, while, return.
    compile("let x = 1; const y = 2; if (x < y) { x = y; } while (x > 0) { x = x - 1; } return x;")
        .expect("core control flow");
    // functions + recursion.
    compile(
        "function fact(n){ if (n <= 1) { return 1; } return n * fact(n - 1); } return fact(5);",
    )
    .expect("functions");
    // classes: new / this / methods.
    compile("class C { constructor(n){ this.n = n; } inc(){ this.n = this.n + 1; return this.n; } } let c = new C(1); return c.inc();")
        .expect("classes");
    // strings + concatenation, booleans, undefined.
    compile("let s = \"x=\" + 1 + \" ok=\" + true; let z = undefined; return 0;")
        .expect("strings/bools");
}

// ---- Rejected: Extended-tier syntax, named ----------------------------------

#[test]
fn for_loop_is_named_extended() {
    let e = reject("for (let i = 0; i < 3; i = i + 1) { }");
    assert!(e.contains("'for' loop"), "got: {e}");
    assert!(e.contains("Extended"), "got: {e}");
}

#[test]
fn switch_and_do_are_named() {
    assert!(reject("switch (x) { }").contains("'switch'"));
    assert!(reject("do { } while (true)").contains("'do' loop"));
}

#[test]
fn try_catch_is_named() {
    let e = reject("try { return 1; } catch (e) { return 2; }");
    assert!(e.contains("try/catch/finally"), "got: {e}");
}

#[test]
fn async_await_is_named() {
    assert!(reject("async function f() { return 1; }").contains("'async'"));
}

#[test]
fn array_literal_is_named() {
    let e = reject("let a = [1, 2, 3]; return 0;");
    assert!(e.contains("array literals"), "got: {e}");
    assert!(e.contains("Extended"), "got: {e}");
}

#[test]
fn object_literal_is_named() {
    let e = reject("let o = { a: 1 }; return 0;");
    assert!(e.contains("object literals"), "got: {e}");
}

#[test]
fn template_literal_is_named() {
    let e = reject("let s = `hi`; return 0;");
    assert!(e.contains("template literals"), "got: {e}");
}

// ---- Rejected: out-of-tier built-ins / forbidden globals, named -------------

#[test]
fn map_is_named_extended() {
    let e = reject("let m = new Map(); return 0;");
    assert!(e.contains("'Map'"), "got: {e}");
    assert!(e.contains("Extended"), "got: {e}");
}

#[test]
fn dom_global_is_named_unsupported() {
    let e = reject("let w = window; return 0;");
    assert!(e.contains("'window'"), "got: {e}");
    assert!(e.contains("not supported"), "got: {e}");
}

#[test]
fn eval_is_named_host_only() {
    let e = reject("let r = eval(\"1\"); return 0;");
    assert!(e.contains("'eval'"), "got: {e}");
    assert!(e.contains("host/emulator-only"), "got: {e}");
}

#[test]
fn var_is_named_never() {
    let e = reject("var x = 1; return x;");
    assert!(e.contains("'var'"), "got: {e}");
}

// ---- A genuinely unknown name still gets the plain diagnostic ---------------

#[test]
fn unknown_user_name_is_not_misclassified() {
    let e = reject("return notAGlobal;");
    assert!(e.contains("undefined variable 'notAGlobal'"), "got: {e}");
}
