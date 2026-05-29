//! VM-level traps (VM-SPEC §7.7).
//!
//! Traps abort the current script task cleanly and are reported via the debug
//! channel; they never produce undefined behavior. They are distinct from
//! language-level exceptions (`throw`), which unwind frames (§8.6).

/// A clean, reported VM trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trap {
    /// A handle failed generation validation (stale/dangling), §8.4.
    BadHandle,
    /// A module/feature for a tier this build cannot honor, §2.3.
    TierViolation,
    /// The frame stack exceeded its configured bound, §7B.3.
    StackOverflow,
    /// An out-of-memory condition propagated as a trap when uncatchable.
    OutOfMemory,
    /// The program counter left the prototype's code.
    PcOutOfRange,
    /// An unknown extension opcode with no registered handler, §5.8.
    UnknownOpcode(u8),
    /// A value was used where a different kind was required (e.g. calling a
    /// non-function). At full fidelity many of these become `TypeError`
    /// exceptions; the baseline reports them as a clean trap.
    TypeMismatch,
    /// A defined opcode whose full semantics are not yet implemented in this
    /// foundation build (e.g. dynamic prototype walk, generators).
    Unsupported,
}
