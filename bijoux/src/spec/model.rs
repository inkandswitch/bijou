//! The bijou family as mathematics.
//!
//! This module transcribes the bijou specifications ([bijou32], [bijou64],
//! [bijou128]) into Verus `spec fn`s. The three formats differ only in
//! their number of multi-byte tiers, so every definition takes that count,
//! `tiers`, as its first argument: 4 for bijou32, 8 for bijou64 and 16 for
//! bijou128. Everything else, including the tag threshold `256 - tiers`,
//! follows from it.
//!
//! Facts about these definitions live in [`lemma`].
//!
//! [bijou32]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou32.md
//! [bijou64]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md
//! [bijou128]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou128.md
use vstd::{arithmetic::power::pow, prelude::*};

pub mod lemma;

verus! {

// ---------------------------------------------------------------------
// Tiers
// ---------------------------------------------------------------------
/// A tier count describes a bijou format. There must be at least one
/// multi-byte tier, and the tags `threshold..=255` must leave the
/// threshold itself above zero.
pub open spec fn valid_tiers(tiers: nat) -> bool {
    1 <= tiers <= 255
}

/// Values below this encode as a single byte equal to the value. Tags at
/// or above it introduce a multi-byte tier, with `tier = tag - threshold + 1`.
/// See § Tag Byte.
pub open spec fn threshold(tiers: nat) -> int {
    256 - tiers
}

/// The number of values the format can encode: `2^(8 · tiers)`. The
/// largest encodable value is `capacity - 1`, the integer type's `MAX`.
pub open spec fn capacity(tiers: nat) -> int {
    pow(256, tiers)
}

/// Tier indices are `0..=tiers`. Tier 0 is the single-byte tier.
pub open spec fn valid_tier(tiers: nat, t: int) -> bool {
    0 <= t <= tiers
}

/// The first value that needs tier `t`. See § Offset Table:
///
/// ```text
/// OFFSET[0] = 0
/// OFFSET[1] = threshold
/// OFFSET[n] = OFFSET[n-1] + 256^(n-1)    for n >= 2
/// ```
///
/// Spec fns are total, so this is defined for every `int`.
pub open spec fn offset(tiers: nat, t: int) -> int
    decreases t,
{
    if t <= 0 {
        0
    } else if t == 1 {
        threshold(tiers)
    } else {
        offset(tiers, t - 1) + pow(256, (t - 1) as nat)
    }
}

/// The first value past tier `t`. Below the top tier this is the next
/// tier's offset. The top tier's code space overshoots the integer type,
/// so its bound is `capacity`, and the decoder reports `Overflow` for
/// anything at or above it.
pub open spec fn bound(tiers: nat, t: int) -> int {
    if t == tiers {
        capacity(tiers)
    } else {
        offset(tiers, t + 1)
    }
}

/// Whether `v` belongs to tier `t`.
pub open spec fn in_tier(tiers: nat, v: int, t: int) -> bool {
    valid_tier(tiers, t) && offset(tiers, t) <= v < bound(tiers, t)
}

/// The tier of `v`.
///
/// This is defined by the property a tier must have rather than by a
/// computation. `choose` picks some `t` with `in_tier(tiers, v, t)`, and
/// only says anything useful once such a `t` is known to exist. See
/// [`lemma::tier_exists_unique`].
pub open spec fn tier_of(tiers: nat, v: int) -> int {
    choose|t: int| in_tier(tiers, v, t)
}

/// The tag byte that introduces tier `t`, which is `threshold + t - 1`.
pub open spec fn tag_byte(tiers: nat, t: int) -> u8 {
    (threshold(tiers) + t - 1) as u8
}

/// The total encoding length implied by a tag byte. See § Tag Byte.
pub open spec fn required_len(tiers: nat, tag: u8) -> nat {
    if tag < threshold(tiers) {
        1
    } else {
        (tag - threshold(tiers) + 2) as nat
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
/// The encoding of `v`. See § Encoding.
pub open spec fn encode(tiers: nat, v: int) -> Seq<u8> {
    let t = tier_of(tiers, v);
    if t == 0 {
        seq![v as u8]
    } else {
        seq![tag_byte(tiers, t)] + be_bytes(v - offset(tiers, t), t as nat)
    }
}

/// The result of decoding. Either the value and the number of bytes
/// consumed, or one of the two errors in § Error Conditions.
#[allow(missing_debug_implementations)]
#[derive(Clone, Copy)]
pub enum DecodeOutcome {
    Ok(int, nat),
    TooShort,
    Overflow,
}

/// The decoding of `s`. This follows § Decoding step by step.
pub open spec fn decode(tiers: nat, s: Seq<u8>) -> DecodeOutcome {
    if s.len() == 0 {
        DecodeOutcome::TooShort
    } else {
        let tag = s.first();
        if tag < threshold(tiers) {
            DecodeOutcome::Ok(tag as int, 1)
        } else {
            let t = tag - threshold(tiers) + 1;
            let length = t + 1;
            if s.len() < length {
                DecodeOutcome::TooShort
            } else {
                let value = offset(tiers, t) + be_value(s.subrange(1, length));
                if value >= capacity(tiers) {
                    DecodeOutcome::Overflow
                } else {
                    DecodeOutcome::Ok(value, length as nat)
                }
            }
        }
    }
}

} // verus!
