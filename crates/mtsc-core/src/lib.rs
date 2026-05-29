#![no_std]
//! `mtsc-core`: the shared VM core — instruction decoder, dispatch loop,
//! frames, gas, the `.mtb` module container, and the bytecode builder
//! (VM-SPEC §5, §7). It depends only on the `ValueRepr` trait (via
//! `mtsc-value`) and the memory model (`mtsc-mem`); the same logic compiles
//! against either value representation and for both device and emulator.

extern crate alloc;

pub mod builder;
pub mod gas;
pub mod halop;
pub mod isa;
pub mod module;
pub mod trap;
pub mod vm;

pub use isa::{Instr, Op};
pub use module::{
    Const, DecodeError, FieldRepr, Layout, LinkError, Module, Proto, Reloc, ReprMode, Tier,
    UpvalDesc,
};
pub use trap::Trap;
pub use vm::{Config, HeapObject, Host, NullHost, Slice, Vm};
