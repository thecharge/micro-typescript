//! `.mtb` container round-trip and linker tests (VM-SPEC §5.1, §5.5, §5.7).

use mtsc_core::isa::{Instr, Op};
use mtsc_core::module::{Const, FieldRepr, Layout, Reloc, UpvalDesc};
use mtsc_core::{Module, Proto, ReprMode, Tier};

#[test]
fn module_binary_roundtrip() {
    let mut m = Module::new(Tier::Core, ReprMode::Either);
    let s0 = m.intern("hello");
    let s1 = m.intern("hello"); // dedup
    assert_eq!(s0, s1);
    m.constants.push(Const::Number(0.30000000000000004));
    m.constants.push(Const::Str(s0));
    m.constants.push(Const::Layout(Layout {
        field_reprs: alloc_vec(&[FieldRepr::Number, FieldRepr::Handle, FieldRepr::Bool]),
    }));

    let mut p = Proto::new(1, 4);
    p.is_async = true;
    p.code.push(Instr::abc(Op::Move, 1, 0, 0));
    p.code.push(Instr::abx(Op::LoadK, 2, 0));
    p.code.push(Instr::abc(Op::Return, 1, 2, 0));
    p.upvals.push(UpvalDesc { in_stack: true, index: 3 });
    m.protos.push(p);
    m.relocs.push(Reloc { site_proto: 0, site_pc: 1, callee_slot: 7 });

    let bytes = m.to_bytes();
    let back = Module::from_bytes(&bytes).expect("decode");
    assert_eq!(m, back);
}

#[test]
fn bad_magic_is_rejected() {
    let err = Module::from_bytes(b"NOPEnope").unwrap_err();
    assert_eq!(err, mtsc_core::DecodeError::BadMagic);
}

#[test]
fn tier_gating() {
    // A Core-only build cannot run Extended bytecode; the reverse is fine.
    assert!(Tier::Extended.can_run(Tier::Core));
    assert!(!Tier::Core.can_run(Tier::Extended));
    assert!(Tier::Core.can_run(Tier::Core));
}

#[test]
fn linker_patches_forward_reference_by_slot() {
    let mut m = Module::new(Tier::Core, ReprMode::Either);
    // proto 0 calls slot 42 via a CLOSURE whose Bx must be patched to a proto idx.
    let mut p0 = Proto::new(0, 2);
    let pc = p0.code.len();
    p0.code.push(Instr::abx(Op::Closure, 0, 0)); // Bx placeholder
    m.protos.push(p0);
    m.protos.push(Proto::new(0, 1)); // proto index 1 is the callee
    m.relocs.push(Reloc { site_proto: 0, site_pc: pc as u32, callee_slot: 42 });

    m.link(|slot| if slot == 42 { Some(1) } else { None }).expect("link");
    assert_eq!(m.protos[0].code[pc].bx(), 1); // patched to proto index 1
    assert!(m.relocs.is_empty());
}

#[test]
fn linker_reports_unresolved_slot() {
    let mut m = Module::new(Tier::Core, ReprMode::Either);
    let mut p0 = Proto::new(0, 1);
    p0.code.push(Instr::abx(Op::Closure, 0, 0));
    m.protos.push(p0);
    m.relocs.push(Reloc { site_proto: 0, site_pc: 0, callee_slot: 99 });
    let err = m.link(|_| None).unwrap_err();
    assert_eq!(err, mtsc_core::LinkError::UnresolvedSlot(99));
}

fn alloc_vec(s: &[FieldRepr]) -> Vec<FieldRepr> {
    s.to_vec()
}
