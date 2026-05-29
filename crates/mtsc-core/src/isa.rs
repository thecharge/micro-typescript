//! Instruction encoding and the opcode table (VM-SPEC §5.2, §5.4, Appendix A).
//!
//! Fixed 32-bit instructions, 7-bit opcode, three operand formats. Bit layout
//! (chosen so `op` and `A` each decode with a single mask/shift, A a full byte):
//!
//! ```text
//! iABC :  [ B:9 ][ C:8 ][ A:8 ][ op:7 ]      bits 23..32 | 15..23 | 7..15 | 0..7
//! iABx :  [    Bx:17    ][ A:8 ][ op:7 ]      bits 15..32 | 7..15 | 0..7
//! iAsBx:  [   sBx:17    ][ A:8 ][ op:7 ]      sBx = Bx - 65535 (signed)
//! ```
//!
//! B and C are RK operands: the field's high bit selects a constant-pool index
//! versus a register (VM-SPEC §5.2).

/// Number of opcode bits.
const OP_BITS: u32 = 7;
const OP_MASK: u32 = 0x7F;
const A_SHIFT: u32 = 7;
const A_MASK: u32 = 0xFF;
const C_SHIFT: u32 = 15;
const C_MASK: u32 = 0xFF;
const B_SHIFT: u32 = 23;
const B_MASK: u32 = 0x1FF;
const BX_SHIFT: u32 = 15;
const BX_MASK: u32 = 0x1_FFFF;
/// Bias applied to sBx so a 17-bit unsigned field encodes a signed jump.
pub const SBX_BIAS: i32 = 65535;

/// The RK high-bit flag for the 8-bit C operand (constant when set).
pub const RK_C_CONST: u16 = 0x80;
/// The RK high-bit flag for the 9-bit B operand (constant when set).
pub const RK_B_CONST: u16 = 0x100;

/// First opcode value reserved for vendor/extension use (VM-SPEC §5.8).
pub const EXT_BASE: u8 = 96;

/// A decoded 32-bit instruction word.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Instr(pub u32);

impl core::fmt::Debug for Instr {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Instr(op={}, A={}, B={}, C={}, Bx={})",
            self.raw_op(),
            self.a(),
            self.b(),
            self.c(),
            self.bx()
        )
    }
}

impl Instr {
    #[inline]
    pub fn raw_op(self) -> u8 {
        (self.0 & OP_MASK) as u8
    }
    #[inline]
    pub fn a(self) -> u8 {
        ((self.0 >> A_SHIFT) & A_MASK) as u8
    }
    #[inline]
    pub fn b(self) -> u16 {
        ((self.0 >> B_SHIFT) & B_MASK) as u16
    }
    #[inline]
    pub fn c(self) -> u16 {
        ((self.0 >> C_SHIFT) & C_MASK) as u16
    }
    #[inline]
    pub fn bx(self) -> u32 {
        (self.0 >> BX_SHIFT) & BX_MASK
    }
    #[inline]
    pub fn sbx(self) -> i32 {
        self.bx() as i32 - SBX_BIAS
    }

    /// Patch the Bx field (used by the linker, VM-SPEC §5.7).
    #[inline]
    pub fn with_bx(self, bx: u32) -> Instr {
        debug_assert!(bx <= BX_MASK);
        Instr((self.0 & !(BX_MASK << BX_SHIFT)) | ((bx & BX_MASK) << BX_SHIFT))
    }

    pub fn abc(op: Op, a: u8, b: u16, c: u16) -> Instr {
        debug_assert!(b as u32 <= B_MASK && c as u32 <= C_MASK);
        Instr(
            (op as u32 & OP_MASK)
                | ((a as u32 & A_MASK) << A_SHIFT)
                | ((c as u32 & C_MASK) << C_SHIFT)
                | ((b as u32 & B_MASK) << B_SHIFT),
        )
    }
    pub fn abx(op: Op, a: u8, bx: u32) -> Instr {
        debug_assert!(bx <= BX_MASK);
        Instr(
            (op as u32 & OP_MASK) | ((a as u32 & A_MASK) << A_SHIFT) | ((bx & BX_MASK) << BX_SHIFT),
        )
    }
    pub fn asbx(op: Op, a: u8, sbx: i32) -> Instr {
        let bx = (sbx + SBX_BIAS) as u32;
        Self::abx(op, a, bx)
    }
    /// Build a raw extension instruction with an opcode in the extension range.
    pub fn ext(opcode: u8, a: u8, b: u16, c: u16) -> Instr {
        debug_assert!(opcode >= EXT_BASE);
        Instr(
            (opcode as u32 & OP_MASK)
                | ((a as u32 & A_MASK) << A_SHIFT)
                | ((c as u32 & C_MASK) << C_SHIFT)
                | ((b as u32 & B_MASK) << B_SHIFT),
        )
    }

    /// Decode the opcode to a core [`Op`], or `None` for the extension range.
    #[inline]
    pub fn op(self) -> Option<Op> {
        Op::from_u8(self.raw_op())
    }
}

const _: () = assert!(OP_BITS == 7);

/// The core opcode table (VM-SPEC §5.4). Values `0..EXT_BASE` are core;
/// `EXT_BASE..128` are the vendor/extension range (§5.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
    // Data movement / constants
    Move = 0,
    LoadK,
    LoadBool,
    LoadNil,
    LoadUndef,
    // Arithmetic (semantic IEEE-754)
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Neg,
    // Arithmetic (typed integer fast path)
    IAdd,
    ISub,
    IMul,
    // Comparison / logic
    Eq,
    LooseEq,
    Lt,
    Le,
    Gt,
    Ge,
    Not,
    Typeof,
    Instanceof,
    // Control flow
    Jmp,
    Test,
    Call,
    TailCall,
    Return,
    Closure,
    // Objects / arrays / handles
    NewObj,
    NewArr,
    GetField,
    SetField,
    GetProp,
    SetProp,
    GetIdx,
    SetIdx,
    GetUpval,
    SetUpval,
    // Memory scoping
    EnterScope,
    LeaveScope,
    // Async
    Await,
    Yield,
    Resume,
    // Host
    HalCall,
}

impl Op {
    /// Total number of defined core opcodes.
    pub const COUNT: u8 = Op::HalCall as u8 + 1;

    pub fn from_u8(v: u8) -> Option<Op> {
        if v < Op::COUNT {
            // SAFETY: `Op` is `repr(u8)` with contiguous variants `0..COUNT`,
            // and `v` was just bounds-checked against that range.
            Some(unsafe { core::mem::transmute::<u8, Op>(v) })
        } else {
            None
        }
    }

    /// Whether an opcode value falls in the extension range (§5.8).
    pub fn in_extension_range(v: u8) -> bool {
        v >= EXT_BASE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abc_roundtrip() {
        let i = Instr::abc(Op::Add, 3, 257, 200);
        assert_eq!(i.op(), Some(Op::Add));
        assert_eq!(i.a(), 3);
        assert_eq!(i.b(), 257); // 9-bit field holds >255
        assert_eq!(i.c(), 200);
    }

    #[test]
    fn abx_roundtrip() {
        let i = Instr::abx(Op::LoadK, 7, 131071);
        assert_eq!(i.op(), Some(Op::LoadK));
        assert_eq!(i.a(), 7);
        assert_eq!(i.bx(), 131071);
    }

    #[test]
    fn signed_jump_roundtrip() {
        for s in [-65535, -1, 0, 1, 65535] {
            let i = Instr::asbx(Op::Jmp, 0, s);
            assert_eq!(i.sbx(), s, "sBx {s}");
        }
    }

    #[test]
    fn with_bx_patches_only_bx() {
        let i = Instr::abx(Op::Closure, 5, 1);
        let p = i.with_bx(42);
        assert_eq!(p.a(), 5);
        assert_eq!(p.op(), Some(Op::Closure));
        assert_eq!(p.bx(), 42);
    }

    #[test]
    fn extension_opcodes_decode_as_none() {
        let i = Instr::ext(EXT_BASE, 1, 2, 3);
        assert_eq!(i.op(), None);
        assert!(Op::in_extension_range(i.raw_op()));
    }

    #[test]
    fn op_from_u8_bounds() {
        assert_eq!(Op::from_u8(0), Some(Op::Move));
        assert_eq!(Op::from_u8(Op::COUNT - 1), Some(Op::HalCall));
        assert_eq!(Op::from_u8(Op::COUNT), None);
        assert_eq!(Op::from_u8(127), None);
    }
}
