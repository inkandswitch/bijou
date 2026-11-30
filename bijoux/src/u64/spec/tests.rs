//! Concrete facts the model must agree with at 8 tiers, taken from the
//! [bijou64 specification][spec]: the offset table, the worked example,
//! and every encode, decode and error test vector.
//!
//! Generated from `specs/bijou64.md`. These are proof fns with no
//! `ensures`. They pass when their assertions are provable. Their job is
//! to check that the model says what the specification says.
//!
//! The decode side is evaluated by Verus's interpreter (`by (compute)`).
//! The encode side follows from it: [`vector`] turns a successful decode
//! of a whole byte string into the statement that the string is the
//! encoding, using [`canonical`](crate::spec::properties::canonical).
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md
use vstd::{arithmetic::power::pow, prelude::*};

use super::{capacity_is_max, decode, encode, tiers};
use crate::spec::{
    model::{DecodeOutcome, be_bytes, be_value, offset},
    properties,
};

verus! {

/// If `s` decodes to `v` and consumes all of `s`, then `s` is the
/// encoding of `v`.
proof fn vector(v: u64, s: Seq<u8>)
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
    assert(offset(tiers(), 1) == 248) by (compute_only);
    assert(offset(tiers(), 2) == 504) by (compute_only);
    assert(offset(tiers(), 3) == 66_040) by (compute_only);
    assert(offset(tiers(), 4) == 16_843_256) by (compute_only);
    assert(offset(tiers(), 5) == 4_311_810_552) by (compute_only);
    assert(offset(tiers(), 6) == 1_103_823_438_328) by (compute_only);
    assert(offset(tiers(), 7) == 282_578_800_148_984) by (compute_only);
    assert(offset(tiers(), 8) == 72_340_172_838_076_920) by (compute_only);
}

/// The worked example from § Encoding: a payload of 960 in tier 3 is
/// `00 03 C0`.
proof fn worked_example() {
    assert(be_bytes(960, 3) =~= seq![0x00u8, 0x03u8, 0xC0u8]) by (compute_only);
    assert(be_value(seq![0x00u8, 0x03u8, 0xC0u8]) == 960) by (compute_only);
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
    assert(decode(seq![0xF8u8, 0x00u8]) == DecodeOutcome::Ok(248, 2)) by (compute_only);
    vector(248, seq![0xF8u8, 0x00u8]);
    assert(decode(seq![0xF8u8, 0x34u8]) == DecodeOutcome::Ok(300, 2)) by (compute_only);
    vector(300, seq![0xF8u8, 0x34u8]);
    assert(decode(seq![0xF8u8, 0xFFu8]) == DecodeOutcome::Ok(503, 2)) by (compute_only);
    vector(503, seq![0xF8u8, 0xFFu8]);
    assert(decode(seq![0xF9u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(504, 3)) by (compute_only);
    vector(504, seq![0xF9u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xF9u8, 0x01u8, 0xF0u8]) == DecodeOutcome::Ok(1_000, 3)) by (compute_only);
    vector(1_000, seq![0xF9u8, 0x01u8, 0xF0u8]);
    assert(decode(seq![0xF9u8, 0xFEu8, 0x07u8]) == DecodeOutcome::Ok(65_535, 3)) by (compute_only);
    vector(65_535, seq![0xF9u8, 0xFEu8, 0x07u8]);
    assert(decode(seq![0xF9u8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(66_039, 3)) by (compute_only);
    vector(66_039, seq![0xF9u8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xFAu8, 0x00u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(66_040, 4))
        by (compute_only);
    vector(66_040, seq![0xFAu8, 0x00u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xFAu8, 0x00u8, 0x03u8, 0xC0u8]) == DecodeOutcome::Ok(67_000, 4))
        by (compute_only);
    vector(67_000, seq![0xFAu8, 0x00u8, 0x03u8, 0xC0u8]);
    assert(decode(seq![0xFAu8, 0xFFu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(16_843_255, 4))
        by (compute_only);
    vector(16_843_255, seq![0xFAu8, 0xFFu8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xFBu8, 0x00u8, 0x00u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(16_843_256, 5))
        by (compute_only);
    vector(16_843_256, seq![0xFBu8, 0x00u8, 0x00u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xFBu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(
        4_311_810_551,
        5,
    )) by (compute_only);
    vector(4_311_810_551, seq![0xFBu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xFFu8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8])
        == DecodeOutcome::Ok(72_340_172_838_076_920, 9)) by (compute_only);
    vector(
        72_340_172_838_076_920,
        seq![0xFFu8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8],
    );
    assert(decode(seq![0xFFu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0x07u8])
        == DecodeOutcome::Ok(18_446_744_073_709_551_615, 9)) by (compute_only);
    vector(
        18_446_744_073_709_551_615,
        seq![0xFFu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0x07u8],
    );
}

/// § Error Test Vectors.
proof fn error_vectors() {
    reveal(pow);
    assert(decode(seq![]) == DecodeOutcome::TooShort) by (compute_only);
    assert(decode(seq![0xF9u8, 0x00u8]) == DecodeOutcome::TooShort) by (compute_only);
    assert(decode(seq![0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8])
        == DecodeOutcome::Overflow) by (compute_only);
}

} // verus!
