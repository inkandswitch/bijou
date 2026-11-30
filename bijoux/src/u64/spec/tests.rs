//! Concrete facts the model must agree with, taken from the
//! [specification][spec]: the offset table, the worked example, and the
//! encode, decode and error test vectors.
//!
//! These are proof fns with no `ensures`. They pass when their assertions
//! are provable. Their job is to check that the model says what the
//! specification says.
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md

use vstd::{arithmetic::power::pow, prelude::*};

use super::{
    exec,
    model::{lemma::*, *},
};

verus! {

broadcast use {super::model::offset_table, super::model::bound_table};

/// The table from [§ Tag Byte][spec-tag-byte].
///
/// | First byte      | Total length | Offset (decimal)       | Offset (hex)        |
/// |-----------------|--------------|------------------------|---------------------|
/// | `0x00` – `0xF7` | 1            | 0                      | `0x00`              |
/// | `0xF8`          | 2            | 248                    | `0xF8`              |
/// | `0xF9`          | 3            | 504                    | `0x1F8`             |
/// | `0xFA`          | 4            | 66,040                 | `0x101F8`           |
/// | `0xFB`          | 5            | 16,843,256             | `0x10101F8`         |
/// | `0xFC`          | 6            | 4,311,810,552          | `0x1010101F8`       |
/// | `0xFD`          | 7            | 1,103,823,438,328      | `0x101010101F8`     |
/// | `0xFE`          | 8            | 282,578,800,148,984    | `0x10101010101F8`   |
/// | `0xFF`          | 9            | 72,340,172,838,076,920 | `0x1010101010101F8` |
///
/// [spec-tag-byte]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#tag-byte
proof fn offsets_concrete() {
    assert(offset(0) == 0);
    assert(offset(1) == 248);
    assert(offset(2) == 504);
    assert(offset(3) == 66_040);
    assert(offset(4) == 16_843_256);
    assert(offset(5) == 4_311_810_552);
    assert(offset(6) == 1_103_823_438_328);
    assert(offset(7) == 282_578_800_148_984);
    assert(offset(8) == 72_340_172_838_076_920);
    assert(bound(0) == 248);
    assert(bound(7) == 72_340_172_838_076_920);
    assert(bound(8) == 0x1_0000_0000_0000_0000);
}

proof fn tier_of_examples() {
    tier_exists_unique(247);
    assert(tier_of(247) == 0);
    tier_exists_unique(248);
    assert(tier_of(248) == 1);
    tier_exists_unique(67_000);
    assert(tier_of(67_000) == 3);
    tier_exists_unique(u64::MAX as int);
    assert(tier_of(u64::MAX as int) == 8);
}

proof fn required_len_concrete() {
    assert(required_len(0x00u8) == 1);
    assert(required_len(0xF8u8) == 2);
    assert(required_len(0xFCu8) == 6);
    assert(required_len(0xFFu8) == 9);
}

/// The [worked example][spec-worked-example]: a payload of 960 in tier 3
/// is `00 03 C0`.
///
/// [spec-worked-example]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#worked-example
proof fn be_bytes_example() {
    reveal_with_fuel(be_bytes, 4);
    reveal_with_fuel(be_value, 4);
    assert(be_bytes(960, 3) =~= seq![0x00u8, 0x3u8, 0xC0u8]);
    assert(be_value(seq![0x00u8, 0x03u8, 0xC0u8]) == 960);
}

proof fn be_value_leading_zeros_example() {
    reveal_with_fuel(be_value, 8);
    be_value_leading_zeros(5, seq![0x03, 0xC0]);
    assert(be_value(zeros(5) + seq![0x03, 0xC0]) == 960);
}

/// The shift trick on the worked example: 960 shifted into the top three
/// bytes of a `u64`, spelled out and truncated, is `00 03 C0` again.
proof fn shifted_prefix_example() {
    reveal_with_fuel(be_bytes, 9);
    reveal_with_fuel(pow, 9);
    exec::encode::shifted_prefix(960, 3);
    assert(be_bytes(960 * pow(256, 5), 8).subrange(0, 3) =~= seq![0x00u8, 0x03u8, 0xC0u8]);
}

/// The encode side of [§ Test Vectors][spec-test-vectors].
///
/// [spec-test-vectors]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#test-vectors
proof fn encode_vectors() {
    reveal_with_fuel(be_bytes, 10);

    tier_exists_unique(42);
    assert(encode(42) =~= seq![0x2Au8]);

    tier_exists_unique(300);
    assert(encode(300) =~= seq![0xF8u8, 0x34u8]);

    tier_exists_unique(67_000);
    assert(encode(67_000) =~= seq![0xFAu8, 0x00u8, 0x03u8, 0xC0u8]);

    tier_exists_unique(u64::MAX as int);
    assert(encode(u64::MAX) =~= seq![
        0xFFu8,
        0xFEu8,
        0xFEu8,
        0xFEu8,
        0xFEu8,
        0xFEu8,
        0xFEu8,
        0xFEu8,
        0x07u8,
    ]);
}

/// The decode side of [§ Test Vectors][spec-test-vectors], and
/// [§ Error Test Vectors][spec-error-test-vectors].
///
/// [spec-test-vectors]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#test-vectors
/// [spec-error-test-vectors]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#error-test-vectors
proof fn decode_vectors() {
    reveal_with_fuel(be_value, 10);
    assert(decode(seq![0x00u8]) == DecodeOutcome::Ok(0, 1));
    assert(decode(seq![0x01u8]) == DecodeOutcome::Ok(1, 1));
    assert(decode(seq![0x2Au8]) == DecodeOutcome::Ok(42, 1));
    assert(decode(seq![0xF8u8, 0x00u8]) == DecodeOutcome::Ok(248, 2));
    assert(decode(seq![0xF9u8, 0x00u8, 0x00u8]) == DecodeOutcome::Ok(504, 3));
    assert(decode(seq![0xFAu8, 0xFFu8, 0xFFu8, 0xFFu8]) == DecodeOutcome::Ok(16_843_255, 4));

    assert(decode(seq![]) == DecodeOutcome::TooShort);
    assert(decode(seq![0xF9u8, 0x00]) == DecodeOutcome::TooShort);
    assert(decode(seq![0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8, 0xFFu8])
        == DecodeOutcome::Overflow);
}

} // verus!
