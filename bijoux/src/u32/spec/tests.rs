//! Concrete facts the model must agree with at 4 tiers, taken from the
//! [bijou32 specification][spec]: the offset table, the worked example,
//! and every encode, decode and error test vector.
//!
//! Generated from `specs/bijou32.md`. These are proof fns with no
//! `ensures`. They pass when their assertions are provable. Their job is
//! to check that the model says what the specification says.
//!
//! The decode side is evaluated by Verus's interpreter (`by (compute)`).
//! The encode side follows from it: [`vector`] turns a successful decode
//! of a whole byte string into the statement that the string is the
//! encoding, using [`canonical`](crate::spec::properties::canonical).
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou32.md
use vstd::{arithmetic::power::pow, prelude::*};

use super::{capacity_is_max, decode, encode, tiers};
use crate::spec::{
    model::{DecodeOutcome, be_bytes, be_value, offset},
    properties,
};

verus! {

/// If `s` decodes to `v` and consumes all of `s`, then `s` is the
/// encoding of `v`.
proof fn vector(v: u32, s: Seq<u8>)
    requires
        decode(s) == DecodeOutcome::Ok(v as int, s.len()),
    ensures
        encode(v) =~= s,
{
    capacity_is_max();
    properties::canonical(tiers(), s);
    assert(s.subrange(0, s.len() as int) =~= s);
}

/// The offset table from § Tag Byte.
proof fn offsets_concrete() {
    reveal(pow);
    assert(offset(tiers(), 0) == 0) by (compute_only);
    assert(offset(tiers(), 1) == 252) by (compute_only);
    assert(offset(tiers(), 2) == 508) by (compute_only);
    assert(offset(tiers(), 3) == 66_044) by (compute_only);
    assert(offset(tiers(), 4) == 16_843_260) by (compute_only);
}

/// The worked example from § Encoding: a payload of 956 in tier 3 is
/// `00 03 BC`.
proof fn worked_example() {
    assert(be_bytes(956, 3) =~= seq![0x00u8, 0x03u8, 0xBCu8]) by (compute_only);
    assert(be_value(seq![0x00u8, 0x03u8, 0xBCu8]) == 956) by (compute_only);
}

/// § Test Vectors.
proof fn test_vectors() {
    reveal(pow);
    assert(decode(seq![0x00u8]) == DecodeOutcome::Ok(0, 1)) by (compute_only);
    vector(0, seq![0x00u8]);
    assert(decode(seq![0x01u8]) == DecodeOutcome::Ok(1, 1)) by (compute_only);
    vector(1, seq![0x01u8]);
    assert(decode(seq![0x2Au8]) == DecodeOutcome::Ok(42, 1)) by (compute_only);
    vector(42, seq![0x2Au8]);
    assert(decode(seq![0xF7u8]) == DecodeOutcome::Ok(247, 1)) by (compute_only);
    vector(247, seq![0xF7u8]);
    assert(decode(seq![0xFBu8]) == DecodeOutcome::Ok(251, 1)) by (compute_only);
    vector(251, seq![0xFBu8]);
    assert(decode(seq![0xFCu8, 0x00u8]) == DecodeOutcome::Ok(252, 2)) by (compute_only);
    vector(252, seq![0xFCu8, 0x00u8]);
    assert(decode(seq![0xFCu8, 0x30u8]) == DecodeOutcome::Ok(300, 2)) by (compute_only);
    vector(300, seq![0xFCu8, 0x30u8]);
    assert(decode(seq![0xFCu8, 0xFFu8]) == DecodeOutcome::Ok(507, 2)) by (compute_only);
    vector(507, seq![0xFCu8, 0xFFu8]);
    assert(decode(seq![0xFDu8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(508, 3)) by (compute_only);
    vector(508, seq![0xFDu8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xFDu8, 0x01u8, 0xECu8]) == DecodeOutcome::Ok(1_000, 3)) by (compute_only);
    vector(1_000, seq![0xFDu8, 0x01u8, 0xECu8]);
    assert(decode(seq![0xFDu8, 0xFEu8, 0x03u8]) == DecodeOutcome::Ok(65_535, 3)) by (compute_only);
    vector(65_535, seq![0xFDu8, 0xFEu8, 0x03u8]);
    assert(decode(seq![0xFDu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(66_043, 3)) by (compute_only);
    vector(66_043, seq![0xFDu8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xFEu8, 0x00u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(66_044, 4))
        by (compute_only);
    vector(66_044, seq![0xFEu8, 0x00u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xFEu8, 0x00u8, 0x03u8, 0xBCu8]) == DecodeOutcome::Ok(67_000, 4))
        by (compute_only);
    vector(67_000, seq![0xFEu8, 0x00u8, 0x03u8, 0xBCu8]);
    assert(decode(seq![0xFEu8, 0xFFu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(16_843_259, 4))
        by (compute_only);
    vector(16_843_259, seq![0xFEu8, 0xFFu8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xFFu8, 0x00u8, 0x00u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(16_843_260, 5))
        by (compute_only);
    vector(16_843_260, seq![0xFFu8, 0x00u8, 0x00u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xFFu8, 0xFEu8, 0xFEu8, 0xFEu8, 0x03u8]) == DecodeOutcome::Ok(
        4_294_967_295,
        5,
    )) by (compute_only);
    vector(4_294_967_295, seq![0xFFu8, 0xFEu8, 0xFEu8, 0xFEu8, 0x03u8]);
}

/// § Error Test Vectors.
proof fn error_vectors() {
    reveal(pow);
    assert(decode(seq![]) == DecodeOutcome::TooShort) by (compute_only);
    assert(decode(seq![0xFDu8, 0x00u8]) == DecodeOutcome::TooShort) by (compute_only);
    assert(decode(seq![0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Overflow)
        by (compute_only);
}

} // verus!
