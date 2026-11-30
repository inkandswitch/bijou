//! Concrete facts the model must agree with at 16 tiers, taken from the
//! [bijou128 specification][spec]: the offset table, the worked example,
//! and every encode, decode and error test vector.
//!
//! Generated from `specs/bijou128.md`. These are proof fns with no
//! `ensures`. They pass when their assertions are provable. Their job is
//! to check that the model says what the specification says.
//!
//! The decode side is evaluated by Verus's interpreter (`by (compute)`).
//! The encode side follows from it: [`vector`] turns a successful decode
//! of a whole byte string into the statement that the string is the
//! encoding, using [`canonical`](crate::spec::properties::canonical).
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou128.md
use vstd::{arithmetic::power::pow, prelude::*};

use super::{capacity_is_max, decode, encode, tiers};
use crate::spec::{
    model::{DecodeOutcome, be_bytes, be_value, offset},
    properties,
};

verus! {

/// If `s` decodes to `v` and consumes all of `s`, then `s` is the
/// encoding of `v`.
proof fn vector(v: u128, s: Seq<u8>)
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
    assert(offset(tiers(), 1) == 240) by (compute_only);
    assert(offset(tiers(), 2) == 496) by (compute_only);
    assert(offset(tiers(), 3) == 66_032) by (compute_only);
    assert(offset(tiers(), 4) == 16_843_248) by (compute_only);
    assert(offset(tiers(), 5) == 4_311_810_544) by (compute_only);
    assert(offset(tiers(), 6) == 1_103_823_438_320) by (compute_only);
    assert(offset(tiers(), 7) == 282_578_800_148_976) by (compute_only);
    assert(offset(tiers(), 8) == 72_340_172_838_076_912) by (compute_only);
    assert(offset(tiers(), 9) == 18_519_084_246_547_628_528) by (compute_only);
    assert(offset(tiers(), 10) == 4_740_885_567_116_192_842_224) by (compute_only);
    assert(offset(tiers(), 11) == 1_213_666_705_181_745_367_548_400) by (compute_only);
    assert(offset(tiers(), 12) == 310_698_676_526_526_814_092_329_456) by (compute_only);
    assert(offset(tiers(), 13) == 79_538_861_190_790_864_407_636_279_792) by (compute_only);
    assert(offset(tiers(), 14) == 20_361_948_464_842_461_288_354_887_565_808) by (compute_only);
    assert(offset(tiers(), 15) == 5_212_658_806_999_670_089_818_851_216_785_904) by (compute_only);
    assert(offset(tiers(), 16) == 1_334_440_654_591_915_542_993_625_911_497_130_480)
        by (compute_only);
}

/// The worked example from § Encoding: a payload of 968 in tier 3 is
/// `00 03 C8`.
proof fn worked_example() {
    assert(be_bytes(968, 3) =~= seq![0x00u8, 0x03u8, 0xC8u8]) by (compute_only);
    assert(be_value(seq![0x00u8, 0x03u8, 0xC8u8]) == 968) by (compute_only);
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
    assert(decode(seq![0xEFu8]) == DecodeOutcome::Ok(239, 1)) by (compute_only);
    vector(239, seq![0xEFu8]);
    assert(decode(seq![0xF0u8, 0x00u8]) == DecodeOutcome::Ok(240, 2)) by (compute_only);
    vector(240, seq![0xF0u8, 0x00u8]);
    assert(decode(seq![0xF0u8, 0x01u8]) == DecodeOutcome::Ok(241, 2)) by (compute_only);
    vector(241, seq![0xF0u8, 0x01u8]);
    assert(decode(seq![0xF0u8, 0xFFu8]) == DecodeOutcome::Ok(495, 2)) by (compute_only);
    vector(495, seq![0xF0u8, 0xFFu8]);
    assert(decode(seq![0xF1u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(496, 3)) by (compute_only);
    vector(496, seq![0xF1u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xF1u8, 0xFEu8, 0x0Fu8]) == DecodeOutcome::Ok(65_535, 3)) by (compute_only);
    vector(65_535, seq![0xF1u8, 0xFEu8, 0x0Fu8]);
    assert(decode(seq![0xF1u8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(66_031, 3)) by (compute_only);
    vector(66_031, seq![0xF1u8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xF2u8, 0x00u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(66_032, 4))
        by (compute_only);
    vector(66_032, seq![0xF2u8, 0x00u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xF2u8, 0x00u8, 0x03u8, 0xC8u8]) == DecodeOutcome::Ok(67_000, 4))
        by (compute_only);
    vector(67_000, seq![0xF2u8, 0x00u8, 0x03u8, 0xC8u8]);
    assert(decode(seq![0xF2u8, 0xFFu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(16_843_247, 4))
        by (compute_only);
    vector(16_843_247, seq![0xF2u8, 0xFFu8, 0xFFu8, 0xFFu8]);
    assert(decode(seq![0xF3u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(16_843_248, 5))
        by (compute_only);
    vector(16_843_248, seq![0xF3u8, 0x00u8, 0x00u8, 0x00u8, 0x00u8]);
    assert(decode(seq![0xF3u8, 0xFEu8, 0xFEu8, 0xFEu8, 0x0Fu8]) == DecodeOutcome::Ok(
        4_294_967_295,
        5,
    )) by (compute_only);
    vector(4_294_967_295, seq![0xF3u8, 0xFEu8, 0xFEu8, 0xFEu8, 0x0Fu8]);
    assert(decode(seq![0xF7u8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0x0Fu8])
        == DecodeOutcome::Ok(18_446_744_073_709_551_615, 9)) by (compute_only);
    vector(
        18_446_744_073_709_551_615,
        seq![0xF7u8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0xFEu8, 0x0Fu8],
    );
    assert(decode(
        seq![
            0xFFu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0x0Fu8,
        ],
    ) == DecodeOutcome::Ok(340_282_366_920_938_463_463_374_607_431_768_211_455, 17))
        by (compute_only);
    vector(
        340_282_366_920_938_463_463_374_607_431_768_211_455,
        seq![
            0xFFu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0xFEu8,
            0x0Fu8,
        ],
    );
}

/// § Error Test Vectors.
proof fn error_vectors() {
    reveal(pow);
    assert(decode(seq![]) == DecodeOutcome::TooShort) by (compute_only);
    assert(decode(seq![0xF1u8, 0x00u8]) == DecodeOutcome::TooShort) by (compute_only);
    assert(decode(
        seq![
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
            0xFFu8,
        ],
    ) == DecodeOutcome::Overflow) by (compute_only);
}

} // verus!
