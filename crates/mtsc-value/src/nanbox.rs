//! NaN-boxing representation for FPU targets (VM-SPEC §6.2).
//!
//! Every value is a 64-bit slot. Non-NaN doubles are themselves; all other
//! types live in the payload of a quiet NaN. A value is "boxed" (non-number)
//! iff the exponent is all ones, the quiet bit is set, and at least one of the
//! three tag bits (50..48) is set — so a genuine number NaN (tag bits zero) is
//! still decoded as a Number. `as_number` on a non-boxed slot is the identity.

use crate::{number_strict_eq, number_truthy, Handle, Tag, ValueRepr};

/// Exponent all-ones plus the quiet bit (bit 51).
const EXP_QUIET: u64 = 0x7ff8_0000_0000_0000;
/// Tag bits 50..48 — must be nonzero to mark a boxed (non-number) value.
const TAG_BITS: u64 = 0x0007_0000_0000_0000;
const TAG_SHIFT: u64 = 48;
/// Low 48 bits available for the payload.
const PAYLOAD: u64 = 0x0000_ffff_ffff_ffff;

const TAG_BOOL: u64 = 1;
const TAG_UNDEF: u64 = 2;
const TAG_NULL: u64 = 3;
const TAG_HANDLE: u64 = 4;

/// Canonical quiet NaN used to represent the Number value `NaN` (tag bits 0).
const CANON_NAN: u64 = 0x7ff8_0000_0000_0000;

#[derive(Clone, Copy)]
pub struct NanBox(u64);

impl NanBox {
    #[inline]
    fn boxed(tag: u64, payload: u64) -> Self {
        NanBox(EXP_QUIET | (tag << TAG_SHIFT) | (payload & PAYLOAD))
    }
    #[inline]
    fn is_boxed(self) -> bool {
        (self.0 & EXP_QUIET) == EXP_QUIET && (self.0 & TAG_BITS) != 0
    }
    #[inline]
    fn tag_bits(self) -> u64 {
        (self.0 & TAG_BITS) >> TAG_SHIFT
    }
    /// Raw 64-bit slot (for the emulator/snapshotter).
    #[inline]
    pub fn bits(self) -> u64 {
        self.0
    }
}

impl core::fmt::Debug for NanBox {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.tag() {
            Tag::Number => write!(f, "Number({})", self.as_number()),
            Tag::Bool => write!(f, "Bool({})", self.as_bool()),
            Tag::Undef => write!(f, "Undef"),
            Tag::Null => write!(f, "Null"),
            Tag::Handle => write!(f, "Handle({})", self.as_handle()),
        }
    }
}

impl ValueRepr for NanBox {
    #[inline]
    fn from_number(f: f64) -> Self {
        if f.is_nan() {
            NanBox(CANON_NAN)
        } else {
            NanBox(f.to_bits())
        }
    }
    #[inline]
    fn from_bool(b: bool) -> Self {
        NanBox::boxed(TAG_BOOL, b as u64)
    }
    #[inline]
    fn undefined() -> Self {
        NanBox::boxed(TAG_UNDEF, 0)
    }
    #[inline]
    fn null() -> Self {
        NanBox::boxed(TAG_NULL, 0)
    }
    #[inline]
    fn from_handle(h: Handle) -> Self {
        NanBox::boxed(TAG_HANDLE, h as u64)
    }

    #[inline]
    fn tag(self) -> Tag {
        if !self.is_boxed() {
            return Tag::Number;
        }
        match self.tag_bits() {
            TAG_BOOL => Tag::Bool,
            TAG_UNDEF => Tag::Undef,
            TAG_NULL => Tag::Null,
            TAG_HANDLE => Tag::Handle,
            _ => Tag::Number,
        }
    }
    #[inline]
    fn as_number(self) -> f64 {
        f64::from_bits(self.0)
    }
    #[inline]
    fn as_bool(self) -> bool {
        (self.0 & 1) != 0
    }
    #[inline]
    fn as_handle(self) -> Handle {
        (self.0 & 0xffff) as Handle
    }

    #[inline]
    fn is_truthy(self) -> bool {
        match self.tag() {
            Tag::Number => number_truthy(self.as_number()),
            Tag::Bool => self.as_bool(),
            Tag::Undef | Tag::Null => false,
            Tag::Handle => true,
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
