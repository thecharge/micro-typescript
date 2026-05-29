//! Tagged-union representation for non-FPU targets (VM-SPEC §6.3).
//!
//! Integers live inline as `i32` (the fast path), fractional `f64` values are
//! kept inline here for the host model (on a real device they would be boxed to
//! the heap and referenced by handle — a footprint choice that is not
//! observable). Both `Int` and `Float` are observably a Number.

use crate::{number_strict_eq, number_truthy, Handle, Tag, ValueRepr};

#[derive(Clone, Copy, Debug)]
pub enum Tagged {
    Int(i32),
    Float(f64),
    Bool(bool),
    Undef,
    Null,
    Handle(Handle),
}

impl ValueRepr for Tagged {
    #[inline]
    fn from_number(f: f64) -> Self {
        // Inline as an integer when it round-trips exactly (the smi fast path).
        // Avoids `f64::fract` (std-only): cast-and-compare instead.
        if f >= i32::MIN as f64 && f <= i32::MAX as f64 && !is_neg_zero(f) {
            let i = f as i32;
            if i as f64 == f {
                return Tagged::Int(i);
            }
        }
        Tagged::Float(f)
    }
    #[inline]
    fn from_bool(b: bool) -> Self {
        Tagged::Bool(b)
    }
    #[inline]
    fn undefined() -> Self {
        Tagged::Undef
    }
    #[inline]
    fn null() -> Self {
        Tagged::Null
    }
    #[inline]
    fn from_handle(h: Handle) -> Self {
        Tagged::Handle(h)
    }

    #[inline]
    fn tag(self) -> Tag {
        match self {
            Tagged::Int(_) | Tagged::Float(_) => Tag::Number,
            Tagged::Bool(_) => Tag::Bool,
            Tagged::Undef => Tag::Undef,
            Tagged::Null => Tag::Null,
            Tagged::Handle(_) => Tag::Handle,
        }
    }
    #[inline]
    fn as_number(self) -> f64 {
        match self {
            Tagged::Int(i) => i as f64,
            Tagged::Float(f) => f,
            _ => f64::NAN,
        }
    }
    #[inline]
    fn as_bool(self) -> bool {
        matches!(self, Tagged::Bool(true))
    }
    #[inline]
    fn as_handle(self) -> Handle {
        match self {
            Tagged::Handle(h) => h,
            _ => 0,
        }
    }

    #[inline]
    fn is_truthy(self) -> bool {
        match self {
            Tagged::Int(i) => i != 0,
            Tagged::Float(f) => number_truthy(f),
            Tagged::Bool(b) => b,
            Tagged::Undef | Tagged::Null => false,
            Tagged::Handle(_) => true,
        }
    }
    #[inline]
    fn strict_eq(self, other: Self) -> bool {
        match (self.tag(), other.tag()) {
            (Tag::Number, Tag::Number) => number_strict_eq(self.as_number(), other.as_number()),
            (Tag::Bool, Tag::Bool) => self.as_bool() == other.as_bool(),
            (Tag::Undef, Tag::Undef) => true,
            (Tag::Null, Tag::Null) => true,
            (Tag::Handle, Tag::Handle) => self.as_handle() == other.as_handle(),
            _ => false,
        }
    }
}

#[inline]
fn is_neg_zero(f: f64) -> bool {
    f == 0.0 && f.is_sign_negative()
}
