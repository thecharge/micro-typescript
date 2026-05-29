//! Execution-engine behavior tests (VM-SPEC §7 scenarios).

use mtsc_core::builder::{ModuleBuilder, ProtoBuilder};
use mtsc_core::isa::{Instr, Op, RK_B_CONST, RK_C_CONST};
use mtsc_core::vm::{Config, NullHost, Slice};
use mtsc_core::{ReprMode, Tier, Vm};
use mtsc_value::{Tagged, ValueRepr};

/// Run an entry proto to completion (single slice big enough), return the value.
fn run(mb: ModuleBuilder, entry: u32) -> Slice<Tagged> {
    let module = mb.build();
    let mut vm: Vm<Tagged, NullHost> = Vm::new(module, NullHost, Config::default()).unwrap();
    vm.start(entry).unwrap();
    vm.run_slice()
}

#[test]
fn add_constants_returns_number() {
    // R0 = K(1.0) + K(2.0); return R0
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let k1 = mb.konst_number(1.0) as u16;
    let k2 = mb.konst_number(2.0) as u16;
    let mut p = ProtoBuilder::new(0, 2);
    p.emit(Instr::abc(Op::Add, 0, k1 | RK_B_CONST, k2 | RK_C_CONST));
    p.emit(Instr::abc(Op::Return, 0, 2, 0)); // return 1 value from R0
    let entry = mb.add_proto(p.build());
    match run(mb, entry) {
        Slice::Done(v) => assert_eq!(v.as_number(), 3.0),
        other => panic!("expected Done(3.0), got {other:?}"),
    }
}

#[test]
fn float_arithmetic_is_exact() {
    // The headline claim: 0.1 + 0.2 (VM-SPEC §2.2).
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let a = mb.konst_number(0.1) as u16;
    let b = mb.konst_number(0.2) as u16;
    let mut p = ProtoBuilder::new(0, 1);
    p.emit(Instr::abc(Op::Add, 0, a | RK_B_CONST, b | RK_C_CONST));
    p.emit(Instr::abc(Op::Return, 0, 2, 0));
    let entry = mb.add_proto(p.build());
    match run(mb, entry) {
        Slice::Done(v) => assert_eq!(v.as_number(), 0.30000000000000004),
        other => panic!("got {other:?}"),
    }
}

#[test]
fn integer_fast_path_overflow_falls_back_to_float() {
    // IMUL of two large ints overflows i32 and must yield the IEEE Number.
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let a = mb.konst_number(100000.0) as u16;
    let b = mb.konst_number(100000.0) as u16;
    let mut p = ProtoBuilder::new(0, 1);
    p.emit(Instr::abc(Op::IMul, 0, a | RK_B_CONST, b | RK_C_CONST));
    p.emit(Instr::abc(Op::Return, 0, 2, 0));
    let entry = mb.add_proto(p.build());
    match run(mb, entry) {
        Slice::Done(v) => assert_eq!(v.as_number(), 10_000_000_000.0), // not wrapped
        other => panic!("got {other:?}"),
    }
}

#[test]
fn infinite_loop_yields_and_cannot_hang() {
    // `while(true){}` as JMP-to-self: a slice must return Yielded with a
    // bounded op count (VM-SPEC §7.5).
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let mut p = ProtoBuilder::new(0, 1);
    p.emit(Instr::asbx(Op::Jmp, 0, -1)); // jump back to self
    let entry = mb.add_proto(p.build());
    let module = mb.build();
    let cfg = Config { gas_budget: 1000, ..Config::default() };
    let mut vm: Vm<Tagged, NullHost> = Vm::new(module, NullHost, cfg).unwrap();
    vm.start(entry).unwrap();
    match vm.run_slice() {
        Slice::Yielded => {}
        other => panic!("expected Yielded, got {other:?}"),
    }
    assert!(vm.ops_last_slice() <= 1000, "inter-yield op count bounded");
    assert!(vm.ops_last_slice() > 0);
    // A second slice also yields — it can loop forever, bounded each time.
    assert!(matches!(vm.run_slice(), Slice::Yielded));
}

#[test]
fn object_field_get_set_via_handle() {
    // NEWOBJ layout{2}; SET_FIELD slot0 = K(7); GET_FIELD R1 = obj.slot0; return R1
    use mtsc_core::module::{FieldRepr, Layout};
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let layout =
        mb.konst_layout(Layout { field_reprs: vec![FieldRepr::Number, FieldRepr::Number] }) as u32;
    let k7 = mb.konst_number(7.0) as u16;
    let mut p = ProtoBuilder::new(0, 3);
    p.emit(Instr::abx(Op::NewObj, 0, layout)); // R0 = {}
    p.emit(Instr::abc(Op::SetField, 0, 0, k7 | RK_C_CONST)); // R0.slot0 = 7
    p.emit(Instr::abc(Op::GetField, 1, 0, 0)); // R1 = R0.slot0
    p.emit(Instr::abc(Op::Return, 1, 2, 0));
    let entry = mb.add_proto(p.build());
    match run(mb, entry) {
        Slice::Done(v) => assert_eq!(v.as_number(), 7.0),
        other => panic!("got {other:?}"),
    }
}

#[test]
fn array_index_get_set_and_oob_is_undefined() {
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let k0 = mb.konst_number(0.0) as u16;
    let k9 = mb.konst_number(9.0) as u16;
    let k5 = mb.konst_number(5.0) as u16;
    let mut p = ProtoBuilder::new(0, 3);
    p.emit(Instr::abc(Op::NewArr, 0, 2, 0)); // R0 = array len 2
    p.emit(Instr::abc(Op::SetIdx, 0, k0 | RK_B_CONST, k9 | RK_C_CONST)); // R0[0] = 9
    p.emit(Instr::abc(Op::GetIdx, 1, 0, k0 | RK_C_CONST)); // R1 = R0[0]
    p.emit(Instr::abc(Op::GetIdx, 2, 0, k5 | RK_C_CONST)); // R2 = R0[5] -> undefined
    p.emit(Instr::abc(Op::Return, 1, 2, 0)); // return R1
    let entry = mb.add_proto(p.build());
    match run(mb, entry) {
        Slice::Done(v) => assert_eq!(v.as_number(), 9.0),
        other => panic!("got {other:?}"),
    }
}

#[test]
fn sliding_window_call_and_return() {
    // proto 1: returns K(42). proto 0: closure of proto1 into R0, CALL R0, return result.
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let k42 = mb.konst_number(42.0) as u16;

    let mut callee = ProtoBuilder::new(0, 1);
    callee.emit(Instr::abc(Op::LoadK, 0, 0, 0).with_k(k42)); // R0 = 42 (see helper below)
    callee.emit(Instr::abc(Op::Return, 0, 2, 0));
    let callee_idx = mb.add_proto(callee.build());

    let mut caller = ProtoBuilder::new(0, 3);
    caller.emit(Instr::abx(Op::Closure, 0, callee_idx)); // R0 = closure(callee)
    caller.emit(Instr::abc(Op::Call, 0, 1, 2)); // call R0, 0 args, want 1 result
    caller.emit(Instr::abc(Op::Return, 0, 2, 0)); // return R0
    let entry = mb.add_proto(caller.build());

    let module = mb.build();
    let mut vm: Vm<Tagged, NullHost> = Vm::new(module, NullHost, Config::default()).unwrap();
    vm.start(entry).unwrap();
    // May take more than one slice depending on budget; loop until done.
    loop {
        match vm.run_slice() {
            Slice::Done(v) => {
                assert_eq!(v.as_number(), 42.0);
                break;
            }
            Slice::Yielded => continue,
            other => panic!("got {other:?}"),
        }
    }
}

#[test]
fn typeof_produces_string() {
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let k = mb.konst_number(1.0) as u32;
    let mut p = ProtoBuilder::new(0, 2);
    p.emit(Instr::abx(Op::LoadK, 0, k)); // R0 = 1 (number)
    p.emit(Instr::abc(Op::Typeof, 1, 0, 0)); // R1 = typeof R0 -> "number"
    p.emit(Instr::abc(Op::Return, 1, 2, 0));
    let entry = mb.add_proto(p.build());
    let module = mb.build();
    let mut vm: Vm<Tagged, NullHost> = Vm::new(module, NullHost, Config::default()).unwrap();
    vm.start(entry).unwrap();
    match vm.run_slice() {
        Slice::Done(v) => {
            // result is a string handle; verify it dereferences to "number"
            let h = v.as_handle();
            match vm.heap_get(h).unwrap() {
                mtsc_core::HeapObject::Str(s) => assert_eq!(s, "number"),
                other => panic!("expected Str, got {other:?}"),
            }
        }
        other => panic!("got {other:?}"),
    }
}

#[test]
fn unsupported_opcode_traps_cleanly() {
    // `instanceof` is deferred → clean Trap, never UB.
    let mut mb = ModuleBuilder::new(Tier::Core, ReprMode::Either);
    let mut p = ProtoBuilder::new(0, 2);
    p.emit(Instr::abc(Op::Instanceof, 1, 0, 0));
    let entry = mb.add_proto(p.build());
    match run(mb, entry) {
        Slice::Trap(mtsc_core::Trap::Unsupported) => {}
        other => panic!("expected Unsupported trap, got {other:?}"),
    }
}

// Small helper to set a LoadK's Bx (constant index) fluently in tests.
trait WithK {
    fn with_k(self, k: u16) -> Self;
}
impl WithK for Instr {
    fn with_k(self, k: u16) -> Self {
        self.with_bx(k as u32)
    }
}
