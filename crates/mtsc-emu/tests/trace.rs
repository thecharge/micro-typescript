//! Per-instruction trace + golden/determinism (VM-SPEC §10.2.3, §10.3).

use mtsc_core::isa::Op;
use mtsc_emu::run_source_traced;

fn op_names(trace: &[(u32, u32, u8)]) -> Vec<&'static str> {
    trace.iter().map(|&(_, _, op)| op_name(op)).collect()
}
fn op_name(raw: u8) -> &'static str {
    match Op::from_u8(raw) {
        Some(Op::LoadK) => "LoadK",
        Some(Op::Add) => "Add",
        Some(Op::Mul) => "Mul",
        Some(Op::Return) => "Return",
        Some(Op::Jmp) => "Jmp",
        Some(Op::Test) => "Test",
        Some(_) => "Other",
        None => "Ext",
    }
}

#[test]
fn trivial_program_has_expected_trace() {
    let (res, trace) = run_source_traced("return 5;", 64).unwrap();
    assert_eq!(res.result, Some(5.0));
    // load the constant, then return it.
    assert_eq!(op_names(&trace), vec!["LoadK", "Return"]);
}

#[test]
fn trace_is_deterministic() {
    let prog = "let s = 0; let i = 1; while (i <= 3) { s = s + i; i = i + 1; } return s;";
    let (_, t1) = run_source_traced(prog, 4096).unwrap();
    let (_, t2) = run_source_traced(prog, 4096).unwrap();
    assert_eq!(t1, t2, "the same program must produce a byte-identical trace");
    assert!(!t1.is_empty());
}

#[test]
fn trace_is_bounded_by_cap() {
    // A loop that runs many more instructions than the cap; recording stops
    // at the cap while the program still completes.
    let (res, trace) =
        run_source_traced("let i = 0; while (i < 1000) { i = i + 1; } return i;", 50).unwrap();
    assert_eq!(res.result, Some(1000.0));
    assert_eq!(trace.len(), 50, "trace must stop at the cap");
}
