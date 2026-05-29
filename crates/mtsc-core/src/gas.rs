//! Gas cost table (VM-SPEC §7.5, Appendix B).
//!
//! Gas counts *weighted* work so the inter-yield wall-clock bound holds even
//! when a slice contains a few heavy ops. The table is data and is identical on
//! device and emulator so timing is reproducible.

use crate::isa::Op;

/// The default per-slice budget; a slice ends when cumulative gas ≥ budget.
pub const DEFAULT_GAS_BUDGET: u32 = 1000;

/// Weighted gas cost of one core opcode (Appendix B).
pub const fn cost(op: Op) -> u32 {
    match op {
        // field (monomorphic)
        Op::GetField | Op::SetField | Op::GetIdx | Op::SetIdx => 2,
        // alloc (+1 per field/element is added by the executor)
        Op::NewObj | Op::NewArr => 4,
        // call
        Op::Call | Op::TailCall | Op::Return | Op::Closure => 4,
        // dynamic property (prototype walk): base 8 (+ chain depth at runtime)
        Op::GetProp | Op::SetProp => 8,
        // host dispatch (the await is separate)
        Op::HalCall => 4,
        // everything else is trivial
        _ => 1,
    }
}

/// Cost of an extension opcode (conservative default; an extension may override
/// via its handler).
pub const EXT_DEFAULT_COST: u32 = 1;
