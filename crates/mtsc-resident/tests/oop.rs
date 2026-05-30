//! Functions, classes, member access, and multi-file imports — compiled and run.

use mtsc_core::vm::{Config, NullHost, Slice};
use mtsc_core::Vm;
use mtsc_resident::{compile, compile_with_resolver};
use mtsc_value::{Tagged, ValueRepr};

fn eval_mod(m: mtsc_core::Module) -> f64 {
    let mut vm: Vm<Tagged, NullHost> = Vm::new(m, NullHost, Config::default()).unwrap();
    vm.start(0).unwrap();
    loop {
        match vm.run_slice() {
            Slice::Done(v) => return v.as_number(),
            Slice::Yielded => continue,
            other => panic!("{other:?}"),
        }
    }
}
fn eval(src: &str) -> f64 {
    eval_mod(compile(src).unwrap_or_else(|e| panic!("compile: {e}")))
}

#[test]
fn functions_and_recursion() {
    assert_eq!(eval("function add(a, b) { return a + b; } return add(2, 3);"), 5.0);
    assert_eq!(
        eval("function fact(n) { if (n <= 1) { return 1; } return n * fact(n - 1); } return fact(5);"),
        120.0
    );
    // mutual-ish: function calling another declared later (hoisted)
    assert_eq!(
        eval("function f(x){ return g(x) + 1; } function g(x){ return x * 2; } return f(10);"),
        21.0
    );
}

#[test]
fn object_property_round_trip() {
    // dynamic object via a class with no methods
    let src = "class Box { constructor(v) { this.v = v; } } let b = new Box(7); return b.v;";
    assert_eq!(eval(src), 7.0);
}

#[test]
fn class_method_uses_this() {
    let src = "class Counter { \
        constructor(start) { this.n = start; } \
        inc(by) { this.n = this.n + by; return this.n; } \
    } \
    let c = new Counter(10); \
    c.inc(5); \
    return c.inc(2);";
    assert_eq!(eval(src), 17.0);
}

#[test]
fn class_field_mutation_persists() {
    let src = "class Acc { constructor() { this.total = 0; } add(x) { this.total = this.total + x; } get() { return this.total; } } \
        let a = new Acc(); a.add(3); a.add(4); a.add(5); return a.get();";
    assert_eq!(eval(src), 12.0);
}

#[test]
fn multi_file_import_class() {
    let pwmled =
        "export class Doubler { constructor(k) { this.k = k; } apply(x) { return x * this.k; } }";
    let main = "import { Doubler } from \"./doubler\"; let d = new Doubler(3); return d.apply(14);";
    let mut resolver =
        |path: &str| if path == "./doubler" { Some(pwmled.to_string()) } else { None };
    let m = compile_with_resolver(main, &mut resolver).unwrap_or_else(|e| panic!("compile: {e}"));
    assert_eq!(eval_mod(m), 42.0);
}

#[test]
fn unresolved_import_errors() {
    let mut resolver = |_: &str| None;
    assert!(
        compile_with_resolver("import { X } from \"./missing\"; return 1;", &mut resolver).is_err()
    );
}

#[test]
fn reserved_names_cannot_be_declared() {
    assert!(compile("let board = 5; return board;").is_err());
    assert!(compile("class machine { } return 0;").is_err());
    assert!(compile("function os() { return 1; } return os();").is_err());
    // a normal name is fine
    assert_eq!(
        {
            let m = compile("let myled = 9; return myled;").unwrap();
            let mut vm: mtsc_core::Vm<mtsc_value::Tagged, mtsc_core::vm::NullHost> =
                mtsc_core::Vm::new(m, mtsc_core::vm::NullHost, mtsc_core::vm::Config::default())
                    .unwrap();
            vm.start(0).unwrap();
            loop {
                if let mtsc_core::vm::Slice::Done(v) = vm.run_slice() {
                    break mtsc_value::ValueRepr::as_number(v);
                }
            }
        },
        9.0
    );
}
