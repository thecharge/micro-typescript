//! A small programmatic bytecode builder (test/codegen convenience).
//!
//! The host backend (`mtsc-backend`) is the production producer of `.mtb`; this
//! builder lets the core's own tests and early tools assemble prototypes without
//! the full front-end.

extern crate alloc;

use alloc::vec::Vec;

use crate::isa::Instr;
use crate::module::{Const, Module, Proto, ReprMode, Tier};

/// Builds a single [`Proto`] by appending instructions.
pub struct ProtoBuilder {
    proto: Proto,
}

impl ProtoBuilder {
    pub fn new(num_params: u8, num_regs: u8) -> Self {
        ProtoBuilder { proto: Proto::new(num_params, num_regs) }
    }
    pub fn with_async(mut self, yes: bool) -> Self {
        self.proto.is_async = yes;
        self
    }
    /// Append an instruction; returns its pc (for relocations/jumps).
    pub fn emit(&mut self, i: Instr) -> usize {
        let pc = self.proto.code.len();
        self.proto.code.push(i);
        pc
    }
    pub fn build(self) -> Proto {
        self.proto
    }
}

/// Builds a [`Module`] (constants + prototypes).
pub struct ModuleBuilder {
    module: Module,
}

impl ModuleBuilder {
    pub fn new(tier: Tier, repr: ReprMode) -> Self {
        ModuleBuilder { module: Module::new(tier, repr) }
    }
    /// Add a number constant, returning its pool index.
    pub fn konst_number(&mut self, n: f64) -> usize {
        let idx = self.module.constants.len();
        self.module.constants.push(Const::Number(n));
        idx
    }
    /// Intern a string and add a string constant, returning its pool index.
    pub fn konst_str(&mut self, s: &str) -> usize {
        let id = self.module.intern(s);
        let idx = self.module.constants.len();
        self.module.constants.push(Const::Str(id));
        idx
    }
    /// Add a layout descriptor constant, returning its pool index.
    pub fn konst_layout(&mut self, layout: crate::module::Layout) -> usize {
        let idx = self.module.constants.len();
        self.module.constants.push(Const::Layout(layout));
        idx
    }
    /// Add a prototype, returning its index.
    pub fn add_proto(&mut self, p: Proto) -> u32 {
        let idx = self.module.protos.len() as u32;
        self.module.protos.push(p);
        idx
    }
    pub fn constants(&self) -> &[Const] {
        &self.module.constants
    }
    pub fn protos_len(&self) -> usize {
        self.module.protos.len()
    }
    pub fn build(self) -> Module {
        self.module
    }
}

impl Default for ModuleBuilder {
    fn default() -> Self {
        ModuleBuilder::new(Tier::Core, ReprMode::Either)
    }
}

/// Convenience: collect instructions into a proto's code directly.
pub fn proto_from(num_params: u8, num_regs: u8, code: Vec<Instr>) -> Proto {
    let mut p = Proto::new(num_params, num_regs);
    p.code = code;
    p
}
