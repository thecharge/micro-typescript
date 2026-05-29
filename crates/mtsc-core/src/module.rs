//! The `.mtb` module container (VM-SPEC §5.1, §5.5, §5.6, §5.7).
//!
//! A flat, position-independent blob: header, constant pool, interned string
//! table, function prototypes, and a relocation table. Provides a binary
//! serializer/deserializer with a round-trippable layout and a single-pass
//! linker that resolves forward references by slot id.

extern crate alloc;

use crate::isa::Instr;
use alloc::string::String;
use alloc::vec::Vec;

/// Container magic, "MTS1".
pub const MAGIC: [u8; 4] = *b"MTS1";
/// Container format version.
pub const VERSION: u16 = 1;

/// Conformance tier recorded in the header (VM-SPEC §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tier {
    Core = 0,
    Extended = 1,
    HostEmu = 2,
}

impl Tier {
    fn from_u8(v: u8) -> Option<Tier> {
        match v {
            0 => Some(Tier::Core),
            1 => Some(Tier::Extended),
            2 => Some(Tier::HostEmu),
            _ => None,
        }
    }
    /// Can a build of `self` tier honor a module compiled for `module` tier?
    /// (VM-SPEC §2.3 / §3.4: refuse Extended bytecode on a Core-only build.)
    pub fn can_run(self, module: Tier) -> bool {
        (self as u8) >= (module as u8)
    }
}

/// Which representation a module's fast paths assume (VM-SPEC §5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReprMode {
    NaNBox = 0,
    Tagged = 1,
    Either = 2,
}

impl ReprMode {
    fn from_u8(v: u8) -> Option<ReprMode> {
        match v {
            0 => Some(ReprMode::NaNBox),
            1 => Some(ReprMode::Tagged),
            2 => Some(ReprMode::Either),
            _ => None,
        }
    }
}

/// A constant-pool entry (VM-SPEC §5.5).
#[derive(Clone, Debug, PartialEq)]
pub enum Const {
    /// A raw IEEE-754 number.
    Number(f64),
    /// A string, by intern id into the module's string table.
    Str(u32),
    /// A layout descriptor: per-field representation tags (number/handle/bool).
    Layout(Layout),
}

/// A struct layout: field count and per-field representation tag (VM-SPEC §3.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub field_reprs: Vec<FieldRepr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FieldRepr {
    Number = 0,
    Handle = 1,
    Bool = 2,
}

/// A captured-variable descriptor for a closure (VM-SPEC §5.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpvalDesc {
    /// True if captured from the enclosing frame's register (open); false if
    /// captured from the enclosing closure's own upvalue.
    pub in_stack: bool,
    /// Register index or upvalue index in the enclosing context.
    pub index: u8,
}

/// A function prototype (VM-SPEC §5.1).
#[derive(Clone, Debug, PartialEq)]
pub struct Proto {
    pub num_params: u8,
    pub num_regs: u8,
    pub is_async: bool,
    pub code: Vec<Instr>,
    pub upvals: Vec<UpvalDesc>,
}

impl Proto {
    pub fn new(num_params: u8, num_regs: u8) -> Self {
        Proto { num_params, num_regs, is_async: false, code: Vec::new(), upvals: Vec::new() }
    }
}

/// A forward-reference fixup (VM-SPEC §5.7): patch `Bx` at `site_pc` in
/// prototype `site_proto` once `callee_slot` resolves to a prototype index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reloc {
    pub site_proto: u32,
    pub site_pc: u32,
    pub callee_slot: u32,
}

/// A loaded module.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub version: u16,
    pub tier: Tier,
    pub repr_mode: ReprMode,
    pub flags: u8,
    pub strings: Vec<String>,
    pub constants: Vec<Const>,
    pub protos: Vec<Proto>,
    pub relocs: Vec<Reloc>,
}

impl Module {
    pub fn new(tier: Tier, repr_mode: ReprMode) -> Self {
        Module {
            version: VERSION,
            tier,
            repr_mode,
            flags: 0,
            strings: Vec::new(),
            constants: Vec::new(),
            protos: Vec::new(),
            relocs: Vec::new(),
        }
    }

    /// Intern a string, returning its id; deduplicates (VM-SPEC §5.5, §3.2).
    pub fn intern(&mut self, s: &str) -> u32 {
        if let Some(i) = self.strings.iter().position(|e| e == s) {
            return i as u32;
        }
        let id = self.strings.len() as u32;
        self.strings.push(String::from(s));
        id
    }

    /// Single-pass linker: resolve each relocation's callee slot id to a
    /// prototype index and patch the `Bx` field (VM-SPEC §5.7).
    pub fn link<F>(&mut self, mut slot_to_proto: F) -> Result<(), LinkError>
    where
        F: FnMut(u32) -> Option<u32>,
    {
        for r in &self.relocs {
            let target =
                slot_to_proto(r.callee_slot).ok_or(LinkError::UnresolvedSlot(r.callee_slot))?;
            let proto = self.protos.get_mut(r.site_proto as usize).ok_or(LinkError::BadSite)?;
            let instr = proto.code.get_mut(r.site_pc as usize).ok_or(LinkError::BadSite)?;
            *instr = instr.with_bx(target);
        }
        self.relocs.clear();
        Ok(())
    }
}

/// Linker failure modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    UnresolvedSlot(u32),
    BadSite,
}

/// Binary decode failure modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    BadMagic,
    UnexpectedEof,
    BadTier,
    BadRepr,
    BadEnum,
    BadUtf8,
}

// ---------------------------------------------------------------------------
// Binary serialization (little-endian, length-prefixed).
// ---------------------------------------------------------------------------

struct Writer {
    buf: Vec<u8>,
}
impl Writer {
    fn new() -> Self {
        Writer { buf: Vec::new() }
    }
    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.buf.extend_from_slice(b);
    }
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Reader { buf, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(n).ok_or(DecodeError::UnexpectedEof)?;
        let s = self.buf.get(self.pos..end).ok_or(DecodeError::UnexpectedEof)?;
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn f64(&mut self) -> Result<f64, DecodeError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(f64::from_bits(u64::from_le_bytes(a)))
    }
    fn bytes(&mut self) -> Result<&'a [u8], DecodeError> {
        let n = self.u32()? as usize;
        self.take(n)
    }
}

impl Module {
    /// Serialize to the `.mtb` byte format.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.buf.extend_from_slice(&MAGIC);
        w.u16(self.version);
        w.u8(self.tier as u8);
        w.u8(self.flags);
        w.u8(self.repr_mode as u8);

        // String table.
        w.u32(self.strings.len() as u32);
        for s in &self.strings {
            w.bytes(s.as_bytes());
        }
        // Constants.
        w.u32(self.constants.len() as u32);
        for c in &self.constants {
            match c {
                Const::Number(n) => {
                    w.u8(0);
                    w.f64(*n);
                }
                Const::Str(id) => {
                    w.u8(1);
                    w.u32(*id);
                }
                Const::Layout(l) => {
                    w.u8(2);
                    w.u32(l.field_reprs.len() as u32);
                    for fr in &l.field_reprs {
                        w.u8(*fr as u8);
                    }
                }
            }
        }
        // Prototypes.
        w.u32(self.protos.len() as u32);
        for p in &self.protos {
            w.u8(p.num_params);
            w.u8(p.num_regs);
            w.u8(p.is_async as u8);
            w.u32(p.code.len() as u32);
            for instr in &p.code {
                w.u32(instr.0);
            }
            w.u32(p.upvals.len() as u32);
            for u in &p.upvals {
                w.u8(u.in_stack as u8);
                w.u8(u.index);
            }
        }
        // Relocations.
        w.u32(self.relocs.len() as u32);
        for r in &self.relocs {
            w.u32(r.site_proto);
            w.u32(r.site_pc);
            w.u32(r.callee_slot);
        }
        w.buf
    }

    /// Deserialize from the `.mtb` byte format.
    pub fn from_bytes(bytes: &[u8]) -> Result<Module, DecodeError> {
        let mut r = Reader::new(bytes);
        if r.take(4)? != MAGIC {
            return Err(DecodeError::BadMagic);
        }
        let version = r.u16()?;
        let tier = Tier::from_u8(r.u8()?).ok_or(DecodeError::BadTier)?;
        let flags = r.u8()?;
        let repr_mode = ReprMode::from_u8(r.u8()?).ok_or(DecodeError::BadRepr)?;

        let nstrings = r.u32()? as usize;
        let mut strings = Vec::with_capacity(nstrings);
        for _ in 0..nstrings {
            let b = r.bytes()?;
            strings.push(String::from(core::str::from_utf8(b).map_err(|_| DecodeError::BadUtf8)?));
        }

        let nconst = r.u32()? as usize;
        let mut constants = Vec::with_capacity(nconst);
        for _ in 0..nconst {
            match r.u8()? {
                0 => constants.push(Const::Number(r.f64()?)),
                1 => constants.push(Const::Str(r.u32()?)),
                2 => {
                    let nf = r.u32()? as usize;
                    let mut field_reprs = Vec::with_capacity(nf);
                    for _ in 0..nf {
                        field_reprs.push(match r.u8()? {
                            0 => FieldRepr::Number,
                            1 => FieldRepr::Handle,
                            2 => FieldRepr::Bool,
                            _ => return Err(DecodeError::BadEnum),
                        });
                    }
                    constants.push(Const::Layout(Layout { field_reprs }));
                }
                _ => return Err(DecodeError::BadEnum),
            }
        }

        let nproto = r.u32()? as usize;
        let mut protos = Vec::with_capacity(nproto);
        for _ in 0..nproto {
            let num_params = r.u8()?;
            let num_regs = r.u8()?;
            let is_async = r.u8()? != 0;
            let ncode = r.u32()? as usize;
            let mut code = Vec::with_capacity(ncode);
            for _ in 0..ncode {
                code.push(Instr(r.u32()?));
            }
            let nup = r.u32()? as usize;
            let mut upvals = Vec::with_capacity(nup);
            for _ in 0..nup {
                upvals.push(UpvalDesc { in_stack: r.u8()? != 0, index: r.u8()? });
            }
            protos.push(Proto { num_params, num_regs, is_async, code, upvals });
        }

        let nreloc = r.u32()? as usize;
        let mut relocs = Vec::with_capacity(nreloc);
        for _ in 0..nreloc {
            relocs.push(Reloc { site_proto: r.u32()?, site_pc: r.u32()?, callee_slot: r.u32()? });
        }

        Ok(Module { version, tier, repr_mode, flags, strings, constants, protos, relocs })
    }
}
