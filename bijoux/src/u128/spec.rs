//! The bridge between `u128.rs` and the bijou model, at 16 tiers.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`. It is generated
//! from one template for all three unsigned widths.
//!
//! The format itself, and the theorems that make it a bijection, live in
//! [`crate::spec`] and hold for every tier count. This module fixes the
//! count at 16 and supplies what is particular to `u128`:
//!
//! - the `OFFSETS` and `BOUNDS` tables are the model's;
//! - `EncodedU128` as a byte sequence;
//! - `u128::leading_zeros` brackets the value between powers of two, and
//!   `<<` on a `u128` is multiplication;
//! - the specification's test vectors, in [`tests`].
//!
//! The functions `encoded_len`, `encoded_bytes`, `as_slice` and `decode`
//! in `u128.rs` carry postconditions in terms of [`encode`] and
//! [`decode`] below. Through [`crate::spec::properties`], the
//! implementation is a bijection.
//!
//! # What is trusted
//!
//! The `to_be_bytes` and `from_be_bytes` wrappers in `u128.rs` are `external_body`, which means Verus
//! accepts their postconditions without reading their bodies.
//! `to_be_bytes` asserts that `u128::to_be_bytes` agrees with
//! `be_bytes` at width 16, and `from_be_bytes` asserts that
//! `u128::from_be_bytes` agrees with `be_value`. Both are facts about
//! `core` and can be checked against its documentation. `vstd` does not specify `u128::leading_zeros`, so a third
//! `external_body` wrapper, `leading_zeros`, asserts that it computes
//! [`u128_leading_zeros`].
//! Everything else is proved.
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::{
    arithmetic::{
        power::pow,
        power2::{lemma_pow2_unfold, pow2},
    },
    bits::{lemma_u128_shl_is_mul, lemma_unsigned_int_max_is_pow2_minus_1},
    prelude::*,
};

use crate::spec::{exec, model::lemma, properties};

mod tests;

pub use crate::spec::model::{self, DecodeOutcome, be_value, zeros};

verus! {

/// bijou128 has 16 multi-byte tiers.
pub open spec fn tiers() -> nat {
    16
}

/// The encoding of `v`.
pub open spec fn encode(v: u128) -> Seq<u8> {
    model::encode(tiers(), v as int)
}

/// The decoding of `s`.
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {
    model::decode(tiers(), s)
}

/// The tier of `v`.
pub open spec fn tier_of(v: u128) -> int {
    model::tier_of(tiers(), v as int)
}

/// The model's values are exactly the `u128`s.
pub proof fn capacity_is_max()
    ensures
        model::capacity(tiers()) == u128::MAX + 1,
        model::valid_tiers(tiers()),
{
    exec::pow2_bytes(16);
    lemma_unsigned_int_max_is_pow2_minus_1();
}

// ---------------------------------------------------------------------
// The exec tables are the model's tables
// ---------------------------------------------------------------------
/// `OFFSETS[i]` is `offset(i)`, and `BOUNDS[i]` is `bound(i)`, with one
/// exception. `bound(16)` is `2^128`, which does not fit in a `u128`, so
/// `BOUNDS[16]` holds `u128::MAX` and the code compares against it with
/// `<`.
///
/// This is a broadcast lemma so that exec proofs see `OFFSETS[t]` as
/// `offset(t)` as soon as the term appears.
pub(super) broadcast proof fn offset_table_matches(i: int)
    requires
        0 <= i <= 16,
    ensures
        #[trigger] super::OFFSETS[i] as int == model::offset(tiers(), i),
        #[trigger] super::BOUNDS[i] as int == if i == 16 {
            u128::MAX as int
        } else {
            model::bound(tiers(), i)
        },
{
    offsets_concrete();
}

/// The model's offsets, evaluated by Verus's interpreter.
proof fn offsets_concrete()
    ensures
        model::offset(tiers(), 0) == 0x0,
        model::offset(tiers(), 1) == 0xf0,
        model::offset(tiers(), 2) == 0x1f0,
        model::offset(tiers(), 3) == 0x101f0,
        model::offset(tiers(), 4) == 0x10101f0,
        model::offset(tiers(), 5) == 0x1010101f0,
        model::offset(tiers(), 6) == 0x101010101f0,
        model::offset(tiers(), 7) == 0x10101010101f0,
        model::offset(tiers(), 8) == 0x1010101010101f0,
        model::offset(tiers(), 9) == 0x101010101010101f0,
        model::offset(tiers(), 10) == 0x10101010101010101f0,
        model::offset(tiers(), 11) == 0x1010101010101010101f0,
        model::offset(tiers(), 12) == 0x101010101010101010101f0,
        model::offset(tiers(), 13) == 0x10101010101010101010101f0,
        model::offset(tiers(), 14) == 0x1010101010101010101010101f0,
        model::offset(tiers(), 15) == 0x101010101010101010101010101f0,
        model::offset(tiers(), 16) == 0x10101010101010101010101010101f0,
{
    reveal(pow);
    assert(model::offset(tiers(), 0) == 0x0) by (compute_only);
    assert(model::offset(tiers(), 1) == 0xf0) by (compute_only);
    assert(model::offset(tiers(), 2) == 0x1f0) by (compute_only);
    assert(model::offset(tiers(), 3) == 0x101f0) by (compute_only);
    assert(model::offset(tiers(), 4) == 0x10101f0) by (compute_only);
    assert(model::offset(tiers(), 5) == 0x1010101f0) by (compute_only);
    assert(model::offset(tiers(), 6) == 0x101010101f0) by (compute_only);
    assert(model::offset(tiers(), 7) == 0x10101010101f0) by (compute_only);
    assert(model::offset(tiers(), 8) == 0x1010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 9) == 0x101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 10) == 0x10101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 11) == 0x1010101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 12) == 0x101010101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 13) == 0x10101010101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 14) == 0x1010101010101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 15) == 0x101010101010101010101010101f0) by (compute_only);
    assert(model::offset(tiers(), 16) == 0x10101010101010101010101010101f0) by (compute_only);
}

// ---------------------------------------------------------------------
// `EncodedU128` as a sequence of bytes
// ---------------------------------------------------------------------
impl super::EncodedU128 {
    /// The slice `buf[..len]` is in bounds.
    pub closed spec fn wf(&self) -> bool {
        1 <= self.len <= 17
    }

    /// The encoded bytes, `buf[..len]`, as a sequence.
    ///
    /// This is `closed` because `buf` and `len` are private, and a
    /// `pub open` spec fn may not touch private fields. Public specs on
    /// `EncodedU128`'s methods are stated in terms of this view.
    pub closed spec fn view(&self) -> Seq<u8> {
        self.buf@.subrange(0, self.len as int)
    }

    /// The length of the view.
    pub closed spec fn spec_len(&self) -> int {
        self.len as int
    }

    /// Opens the closed spec fns for the parent module, which owns the
    /// private fields. It has no precondition, so it serves both
    /// construction sites, which establish `wf` from `len`, and use
    /// sites, which get `len` from `wf`.
    pub(super) proof fn lemma_fields(&self)
        ensures
            self.wf() <==> 1 <= self.len <= 17,
            self.spec_len() == self.len as int,
            self.view() == self.buf@.subrange(0, self.len as int),
    {
    }
}

// ---------------------------------------------------------------------
// The model's facts, at 16 tiers
// ---------------------------------------------------------------------
/// Every `u128` has exactly one tier, and its encoding is `tier + 1`
/// bytes.
pub proof fn encode_len(v: u128)
    ensures
        model::in_tier(tiers(), v as int, tier_of(v)),
        forall|t: int| model::in_tier(tiers(), v as int, t) ==> t == tier_of(v),
        encode(v).len() == tier_of(v) + 1,
        1 <= encode(v).len() <= 17,
{
    capacity_is_max();
    lemma::tier_exists_unique(tiers(), v as int);
    properties::encode_len(tiers(), v as int);
}

/// Values below the threshold are their own encoding.
pub proof fn small_identity(v: u128)
    requires
        v < 240,
    ensures
        encode(v) =~= seq![v as u8],
{
    capacity_is_max();
    properties::small_identity(tiers(), v as int);
}

/// A tier's payload fits in `t` bytes.
pub proof fn tier_width(t: int)
    requires
        1 <= t <= 16,
    ensures
        model::bound(tiers(), t) <= model::offset(tiers(), t) + pow(256, t as nat),
{
    capacity_is_max();
    lemma::tier_width(tiers(), t);
}

// ---------------------------------------------------------------------
// Serving `encoded_len` and `encoded_bytes`
// ---------------------------------------------------------------------
/// The number of leading zero bits of `i`, defined the way vstd defines
/// `u64_leading_zeros`: halving `i` adds one leading zero.
pub open spec fn u128_leading_zeros(i: u128) -> int
    decreases i,
{
    if i == 0 {
        128
    } else {
        u128_leading_zeros(i / 2) - 1
    }
}

/// The bit width of `v`, as a bound. For `v > 0`, with
/// `bw = 128 - leading_zeros(v)`, `2^(bw-1) <= v < 2^bw`.
///
/// The proof is by induction on `v / 2`.
pub proof fn bit_width_bounds(v: u128)
    requires
        v > 0,
    ensures
        ({
            let bw = 128 - u128_leading_zeros(v);
            1 <= bw <= 128 && pow2((bw - 1) as nat) <= v < pow2(bw as nat)
        }),
    decreases v,
{
    if v == 1 {
        reveal_with_fuel(u128_leading_zeros, 2);
        vstd::arithmetic::power::lemma_pow0(2);
        vstd::arithmetic::power::lemma_pow1(2);
    } else {
        // Halving drops one bit: bw(v) = bw(v / 2) + 1.
        let h = v / 2;
        bit_width_bounds(h);
        let bw = 128 - u128_leading_zeros(h);
        assert(128 - u128_leading_zeros(v) == bw + 1);
        // `h` is at most `u128::MAX / 2 < 2^127`, so `bw <= 127`.
        lemma_unsigned_int_max_is_pow2_minus_1();
        lemma_pow2_unfold(128);
        if bw == 128 {
            assert(false);
        }
        lemma_pow2_unfold(bw as nat);
        lemma_pow2_unfold((bw + 1) as nat);
    }
}

/// The length candidate `c = (bw-1)/8 + 2` that `encoded_len` computes
/// is either the answer or one too high, and `BOUNDS[c - 2]` decides
/// which.
pub proof fn candidate_tier(v: u128)
    requires
        v >= 240,
    ensures
        ({
            let bw = 128 - u128_leading_zeros(v);
            let c = (bw - 1) / 8 + 2;
            let t = tier_of(v);
            &&& 2 <= c <= 17
            &&& t + 1 == c - 1 || t + 1 == c
            &&& (v < model::bound(tiers(), c - 2)) <==> (t + 1 == c - 1)
        }),
{
    capacity_is_max();
    bit_width_bounds(v);
    exec::candidate_tier(tiers(), v as int, 128 - u128_leading_zeros(v));
}

/// Shifting the payload into the high bytes multiplies it by
/// `256^(16-t)`, and this does not overflow.
pub proof fn payload_shift(p: u128, t: nat)
    requires
        1 <= t <= 16,
        p < pow(256, t),
    ensures
        p * pow(256, (16 - t) as nat) <= u128::MAX,
        (p << (8 * (16 - t)) as u128) == p * pow(256, (16 - t) as nat),
{
    capacity_is_max();
    exec::shifted_fits(tiers(), p as int, t);
    exec::pow2_bytes((16 - t) as nat);
    lemma_u128_shl_is_mul(p, (8 * (16 - t)) as u128);
}

/// The shift trick: the first `t` of the 16 big-endian bytes of
/// `p · 256^(16-t)` spell `p` in `t` bytes.
pub proof fn shifted_prefix(p: int, t: nat)
    requires
        1 <= t <= 16,
        0 <= p < pow(256, t),
    ensures
        model::be_bytes(p * pow(256, (16 - t) as nat), 16).subrange(0, t as int)
            =~= model::be_bytes(p, t),
{
    exec::shifted_prefix(tiers(), p, t);
}

// ---------------------------------------------------------------------
// Serving `decode`
// ---------------------------------------------------------------------
/// A tier-`t` payload left-padded with zeros to 16 bytes has the value of
/// its `t` bytes.
pub proof fn padded_payload(padded: Seq<u8>, rest: Seq<u8>, t: int)
    requires
        1 <= t <= 16,
        rest.len() >= t,
        padded =~= zeros((16 - t) as nat) + rest.subrange(0, t),
    ensures
        be_value(padded) == be_value(rest.subrange(0, t)),
{
    exec::padded_payload(tiers(), padded, rest, t);
}

/// What one arm of `decode` computes. The two `ensures` clauses
/// correspond to the `Some` and `None` arms of `checked_add`.
pub proof fn decode_arm(buf: Seq<u8>, t: int, payload: int)
    requires
        1 <= t <= 16,
        buf.len() >= t + 1,
        buf[0] == model::tag_byte(tiers(), t),
        payload == be_value(buf.subrange(1, t + 1)),
    ensures
        model::offset(tiers(), t) + payload <= u128::MAX ==> decode(buf) == DecodeOutcome::Ok(
            model::offset(tiers(), t) + payload,
            (t + 1) as nat,
        ),
        model::offset(tiers(), t) + payload > u128::MAX ==> decode(buf) is Overflow,
{
    capacity_is_max();
    exec::decode_arm(tiers(), buf, t, payload);
}

} // verus!
