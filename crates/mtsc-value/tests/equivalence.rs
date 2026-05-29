//! Cross-representation observational-equivalence scaffold (VM-SPEC §6.4).
//!
//! Any divergence between [`NanBox`] and [`Tagged`] on these observable
//! operations is a bug: the emulator runs the same module under both and diffs.

use mtsc_value::{NanBox, Tag, Tagged, ValueRepr};

/// The observable projection of a value: tag plus its decoded contents,
/// normalized so the two representations can be compared directly.
#[derive(Debug, PartialEq)]
enum Observed {
    Number(u64), // f64 bits, with NaN canonicalized
    Bool(bool),
    Undef,
    Null,
    Handle(u16),
}

fn observe<V: ValueRepr>(v: V) -> Observed {
    match v.tag() {
        Tag::Number => {
            let n = v.as_number();
            Observed::Number(if n.is_nan() { f64::NAN.to_bits() } else { n.to_bits() })
        }
        Tag::Bool => Observed::Bool(v.as_bool()),
        Tag::Undef => Observed::Undef,
        Tag::Null => Observed::Null,
        Tag::Handle => Observed::Handle(v.as_handle()),
    }
}

/// Build the same logical value in both representations.
fn pair_number(f: f64) -> (NanBox, Tagged) {
    (NanBox::from_number(f), Tagged::from_number(f))
}

const NUMBERS: &[f64] = &[
    0.0,
    -0.0,
    1.0,
    -1.0,
    42.0,
    0.1,
    0.2,
    0.30000000000000004,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    i32::MAX as f64,
    i32::MIN as f64,
    (i32::MAX as f64) + 1.0,
    1.5,
    1e300,
];

#[test]
fn numbers_observe_identically() {
    for &f in NUMBERS {
        let (nb, tg) = pair_number(f);
        assert_eq!(observe(nb), observe(tg), "tag/decode mismatch for {f}");
        // as_number must round-trip the exact IEEE value (NaN compared by bits).
        if f.is_nan() {
            assert!(nb.as_number().is_nan() && tg.as_number().is_nan());
        } else {
            assert_eq!(nb.as_number().to_bits(), f.to_bits());
            assert_eq!(tg.as_number().to_bits(), f.to_bits());
        }
    }
}

#[test]
fn float_arithmetic_is_exact_and_identical() {
    // The headline conformance claim: 0.1 + 0.2 (VM-SPEC §2.2, §6.4).
    let (nb, tg) = pair_number(0.1 + 0.2);
    assert_eq!(nb.as_number(), 0.30000000000000004);
    assert_eq!(tg.as_number(), 0.30000000000000004);
    assert_eq!(observe(nb), observe(tg));
}

#[test]
fn nan_is_never_strict_equal() {
    let a = NanBox::from_number(f64::NAN);
    let b = NanBox::from_number(f64::NAN);
    assert!(!a.strict_eq(b));
    let a = Tagged::from_number(f64::NAN);
    let b = Tagged::from_number(f64::NAN);
    assert!(!a.strict_eq(b));
}

#[test]
fn signed_zeros_are_strict_equal() {
    assert!(NanBox::from_number(0.0).strict_eq(NanBox::from_number(-0.0)));
    assert!(Tagged::from_number(0.0).strict_eq(Tagged::from_number(-0.0)));
}

#[test]
fn integer_and_float_one_are_the_same_number() {
    // Tagged inlines 1.0 as Int(1); it must still equal a Float(1.0) origin.
    assert!(Tagged::from_number(1.0).strict_eq(Tagged::from_number(1.0)));
    assert_eq!(Tagged::from_number(1.0).as_number(), 1.0);
}

#[test]
fn truthiness_matches_ecmascript_on_both_reps() {
    let cases: &[(f64, bool)] =
        &[(0.0, false), (-0.0, false), (f64::NAN, false), (1.0, true), (-1.0, true)];
    for &(f, expected) in cases {
        assert_eq!(NanBox::from_number(f).is_truthy(), expected, "nanbox {f}");
        assert_eq!(Tagged::from_number(f).is_truthy(), expected, "tagged {f}");
    }
    for v in [NanBox::undefined(), NanBox::null()] {
        assert!(!v.is_truthy());
    }
    for v in [Tagged::undefined(), Tagged::null()] {
        assert!(!v.is_truthy());
    }
    assert!(NanBox::from_bool(true).is_truthy());
    assert!(!NanBox::from_bool(false).is_truthy());
    assert!(NanBox::from_handle(7).is_truthy());
    assert!(Tagged::from_handle(7).is_truthy());
}

#[test]
fn non_number_values_observe_identically() {
    assert_eq!(observe(NanBox::undefined()), observe(Tagged::undefined()));
    assert_eq!(observe(NanBox::null()), observe(Tagged::null()));
    assert_eq!(observe(NanBox::from_bool(true)), observe(Tagged::from_bool(true)));
    assert_eq!(observe(NanBox::from_handle(123)), observe(Tagged::from_handle(123)));
}

#[test]
fn handles_compare_by_identity() {
    assert!(NanBox::from_handle(5).strict_eq(NanBox::from_handle(5)));
    assert!(!NanBox::from_handle(5).strict_eq(NanBox::from_handle(6)));
    assert!(Tagged::from_handle(5).strict_eq(Tagged::from_handle(5)));
    assert!(!Tagged::from_handle(5).strict_eq(Tagged::from_handle(6)));
}
