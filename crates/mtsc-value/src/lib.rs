#![no_std]
//! Value representation layer (VM-SPEC §6).
//!
//! The dispatch loop and every opcode are written against the [`ValueRepr`]
//! trait; the concrete encoding is chosen at build time per target. Two
//! variants are provided and MUST be observationally identical
//! (VM-SPEC §6.4): [`NanBox`] for FPU targets and [`Tagged`] for non-FPU
//! targets.

/// An object reference into the per-VM handle table (VM-SPEC §8.4).
pub type Handle = u16;

/// The observable kind of a value (VM-SPEC §6.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tag {
    Number,
    Bool,
    Undef,
    Null,
    Handle,
}

/// The representation-agnostic value contract (VM-SPEC §6.1).
///
/// Opcodes call only these methods; nothing in the interpreter assumes a
/// representation. Integer inlining (tagged) and immediate doubles (nanbox)
/// are internal and MUST NOT be observable.
pub trait ValueRepr: Copy + core::fmt::Debug {
    fn from_number(f: f64) -> Self;
    fn from_bool(b: bool) -> Self;
    fn undefined() -> Self;
    fn null() -> Self;
    fn from_handle(h: Handle) -> Self;

    fn tag(self) -> Tag;
    /// Valid iff `tag() == Tag::Number`; always yields the IEEE-754 value the
    /// program expects (VM-SPEC §6.4).
    fn as_number(self) -> f64;
    fn as_bool(self) -> bool;
    fn as_handle(self) -> Handle;

    /// ECMAScript truthiness. Note: at the value-repr layer a [`Tag::Handle`]
    /// is reported truthy (objects are truthy); string emptiness is refined by
    /// the engine, which can consult the heap.
    fn is_truthy(self) -> bool;
    /// ECMAScript `===` (strict equality). Numbers compare by IEEE value so
    /// `NaN !== NaN` and `+0 === -0`; handles compare by identity.
    fn strict_eq(self, other: Self) -> bool;
}

/// Number truthiness shared by both representations: false for `+0`, `-0`, NaN.
#[inline]
fn number_truthy(f: f64) -> bool {
    f != 0.0 && !f.is_nan()
}

/// Strict-equality of two numbers: IEEE `==` (NaN unequal, signed zeros equal).
#[inline]
fn number_strict_eq(a: f64, b: f64) -> bool {
    a == b
}

mod nanbox;
mod tagged;

pub use nanbox::NanBox;
pub use tagged::Tagged;

/// The representation selected for this build.
#[cfg(all(feature = "nanbox", not(feature = "tagged")))]
pub type DefaultValue = NanBox;
/// The representation selected for this build.
#[cfg(any(feature = "tagged", not(feature = "nanbox")))]
pub type DefaultValue = Tagged;
