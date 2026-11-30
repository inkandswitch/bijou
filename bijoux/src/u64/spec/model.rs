//! The bijou64 format as mathematics.
//!
//! This module transcribes the [bijou64 specification][spec] into Verus
//! `spec fn`s. Each definition names the section it comes from.
//!
//! Facts about these definitions live in [`lemma`]. This module has no
//! `broadcast use` of its own, on purpose. The table lemmas at the
//! bottom unfold `offset`, and Verus does not allow a broadcast lemma to
//! be in scope of the definitions its own proof unfolds. Consumers
//! broadcast them instead.
//!
//! [spec]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md

use vstd::{
    arithmetic::{power::pow, power2::pow2},
    prelude::*,
};

pub mod lemma;

verus! {

// ---------------------------------------------------------------------
// Tiers
// ---------------------------------------------------------------------

/// Values below this encode as a single byte equal to the value. Tags at
/// or above it introduce a multi-byte tier, with `tier = tag - 247`.
/// See [§ Tag Byte][spec-tag-byte].
///
/// [spec-tag-byte]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#tag-byte
pub open spec fn threshold() -> int {
    248
}

/// The number of multi-byte tiers. Their tags are `0xF8..=0xFF`.
pub open spec fn num_tiers() -> int {
    8
}

/// Tier indices are `0..=8`. Tier 0 is the single-byte tier.
pub open spec fn valid_tier(t: int) -> bool {
    0 <= t <= num_tiers()
}

/// The first value that needs tier `t`. See [§ Offset Table][spec-offset-table]:
///
/// ```text
/// OFFSET[0] = 0
/// OFFSET[1] = 248
/// OFFSET[n] = OFFSET[n-1] + 256^(n-1)    for n >= 2
/// ```
///
/// Spec fns are total, so this is defined for every `int`. The
/// `recommends` clause records the intended domain.
///
/// [spec-offset-table]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#offset-table
pub open spec fn offset(t: int) -> int
    recommends
        valid_tier(t),
    decreases t,
{
    if t <= 0 {
        0
    } else if t == 1 {
        threshold()
    } else {
        offset(t - 1) + pow(256, (t - 1) as nat)
    }
}

/// The first value past tier `t`. For tiers 0 to 7 this is the next
/// tier's offset. Tier 8's code space overshoots `u64`, so its bound is
/// `2^64`, and the decoder reports `Overflow` for anything above
/// `u64::MAX`.
pub open spec fn bound(t: int) -> int
    recommends
        valid_tier(t),
{
    // `pow2` returns `nat`. Casting to `int` is lossless.
    if t == num_tiers() {
        pow2(64) as int
    } else {
        offset(t + 1)
    }
}

/// Whether `v` belongs to tier `t`.
pub open spec fn in_tier(v: int, t: int) -> bool {
    valid_tier(t) && offset(t) <= v < bound(t)
}

/// The tier of `v`.
///
/// This is defined by the property a tier must have rather than by a
/// computation. `choose` picks some `t` with `in_tier(v, t)`, and only
/// says anything useful once such a `t` is known to exist. See
/// [`lemma::tier_exists_unique`].
pub open spec fn tier_of(v: int) -> int
    recommends
        0 <= v <= u64::MAX,
{
    choose|t: int| in_tier(v, t)
}

/// The tag byte that introduces tier `t`, which is `threshold + t - 1`.
///
/// Verus has no refinement types, so this names the one place the `u8`
/// cast happens. [`lemma::tag_byte_range`] pins its range and inverse.
pub open spec fn tag_byte(t: int) -> u8
    recommends
        1 <= t <= 8,
{
    (threshold() + t - 1) as u8
}

/// The total encoding length implied by a tag byte. See
/// [§ Tag Byte][spec-tag-byte].
///
/// [spec-tag-byte]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#tag-byte
pub open spec fn required_len(tag: u8) -> nat {
    let threshold = threshold();
    if tag < threshold {
        1
    } else {
        (tag - threshold) as nat + 2
    }
}

// ---------------------------------------------------------------------
// Big-endian payloads
// ---------------------------------------------------------------------

/// The `n`-byte big-endian spelling of `x`, most significant byte first.
///
/// This peels the low byte off first, so the solver only ever sees
/// division and modulus by the literal 256.
pub open spec fn be_bytes(x: int, n: nat) -> Seq<u8>
    recommends
        0 <= x < pow(256, n),
    decreases n,
{
    if n == 0 {
        seq![]
    } else {
        be_bytes(x / 256, (n - 1) as nat).push((x % 256) as u8)
    }
}

/// The value of a big-endian byte sequence. This is the inverse of
/// [`be_bytes`].
pub open spec fn be_value(s: Seq<u8>) -> int
    decreases s.len(),
{
    if s.len() == 0 {
        0
    } else {
        be_value(s.drop_last()) * 256 + s.last()
    }
}

/// A sequence of `k` zero bytes.
pub open spec fn zeros(k: nat) -> Seq<u8> {
    Seq::new(k, |_| 0u8)
}

// ---------------------------------------------------------------------
// The format
// ---------------------------------------------------------------------

/// The encoding of `v`. See [§ Encoding][spec-encoding].
///
/// [spec-encoding]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#encoding
pub open spec fn encode(v: u64) -> Seq<u8> {
    let t = tier_of(v as int);
    if t == 0 {
        seq![v as u8]
    } else {
        seq![tag_byte(t)] + be_bytes(v - offset(t), t as nat)
    }
}

/// The result of decoding. Either the value and the number of bytes
/// consumed, or one of the two errors in
/// [§ Error Conditions][spec-error-conditions].
///
/// [spec-error-conditions]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#error-conditions
#[allow(missing_debug_implementations)]
#[derive(Clone, Copy)]
pub enum DecodeOutcome {
    Ok(int, nat),
    TooShort,
    Overflow,
}

/// The decoding of `s`. This follows [§ Decoding][spec-decoding] step
/// by step.
///
/// [spec-decoding]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#decoding
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {
    if s.len() == 0 {
        DecodeOutcome::TooShort
    } else {
        let tag = s.first();
        if tag < threshold() {
            DecodeOutcome::Ok(tag as int, 1)
        } else {
            let t = tag - threshold() + 1;
            let length = t + 1;
            if s.len() < length {
                DecodeOutcome::TooShort
            } else {
                let payload = be_value(s.subrange(1, length));
                let value = offset(t) + payload;
                if value > u64::MAX {
                    DecodeOutcome::Overflow
                } else {
                    DecodeOutcome::Ok(value, length as nat)
                }
            }
        }
    }
}

// ---------------------------------------------------------------------
// Tables
// ---------------------------------------------------------------------
//
// These are broadcast lemmas. They are defined here and `broadcast use`d
// by consumers, so that whenever `offset(t)` or `bound(t)` appears in a
// proof with `t` in range, its concrete value is known.

/// The offset table from [§ Offset Table][spec-offset-table].
///
/// `pow` is opaque in vstd because its body is nonlinear, so evaluating
/// the recurrence needs an explicit reveal. This lemma does that once, so
/// consumers do not have to.
///
/// [spec-offset-table]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#offset-table
pub broadcast proof fn offset_table(t: int)
    requires
        0 <= t <= 8,
    ensures
        #[trigger] offset(t) == (if t == 0 {
            0int
        } else if t == 1 {
            248
        } else if t == 2 {
            504
        } else if t == 3 {
            66_040
        } else if t == 4 {
            16_843_256
        } else if t == 5 {
            4_311_810_552
        } else if t == 6 {
            1_103_823_438_328
        } else if t == 7 {
            282_578_800_148_984
        } else {
            72_340_172_838_076_920
        }),
{
    reveal_with_fuel(offset, 9);
    reveal_with_fuel(pow, 8);
}

/// The upper bound of each tier. This is the companion to
/// [`offset_table`].
pub broadcast proof fn bound_table(t: int)
    requires
        0 <= t <= 8,
    ensures
        #[trigger] bound(t) == (if t == 8 {
            0x1_0000_0000_0000_0000int
        } else {
            offset(t + 1)
        }),
{
    vstd::arithmetic::power2::lemma2_to64();
}

} // verus!
