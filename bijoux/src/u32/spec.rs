//! The bridge between `u32.rs` and the bijou model, at 4 tiers.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`. It is generated
//! from one template for all three unsigned widths.
//!
//! The format itself, and the theorems that make it a bijection, live in
//! [`crate::spec`] and hold for every tier count. This module fixes the
//! count at 4 and supplies what is particular to `u32`:
//!
//! - the `OFFSETS` and `BOUNDS` tables are the model's;
//! - `EncodedU32` as a byte sequence;
//! - `u32::leading_zeros` brackets the value between powers of two, and
//!   `<<` on a `u32` is multiplication;
//! - the specification's test vectors, in [`tests`].
//!
//! The functions `encoded_len`, `encoded_bytes`, `as_slice` and `decode`
//! in `u32.rs` carry postconditions in terms of [`encode`] and
//! [`decode`] below. Through [`crate::spec::properties`], the
//! implementation is a bijection.
//!
//! # What is trusted
//!
//! The `to_be_bytes` and `from_be_bytes` wrappers in `u32.rs` are `external_body`, which means Verus
//! accepts their postconditions without reading their bodies.
//! `to_be_bytes` asserts that `u32::to_be_bytes` agrees with
//! `be_bytes` at width 4, and `from_be_bytes` asserts that
//! `u32::from_be_bytes` agrees with `be_value`. Both are facts about
//! `core` and can be checked against its documentation. `vstd` specifies `u32::leading_zeros`.
//! Everything else is proved.
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::{
    arithmetic::{
        div_mod::lemma_fundamental_div_mod,
        power::pow,
        power2::{lemma_pow2_pos, pow2},
    },
    bits::{lemma_u32_shl_is_mul, lemma_u32_shr_is_div, lemma_unsigned_int_max_is_pow2_minus_1},
    prelude::*,
    std_specs::bits::{axiom_u32_leading_zeros, u32_leading_zeros},
};

use crate::spec::{exec, model::lemma, properties};

mod tests;

pub use crate::spec::model::{self, DecodeOutcome, be_value, zeros};

verus! {

/// bijou32 has 4 multi-byte tiers.
pub open spec fn tiers() -> nat {
    4
}

/// The encoding of `v`.
pub open spec fn encode(v: u32) -> Seq<u8> {
    model::encode(tiers(), v as int)
}

/// The decoding of `s`.
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {
    model::decode(tiers(), s)
}

/// The tier of `v`.
pub open spec fn tier_of(v: u32) -> int {
    model::tier_of(tiers(), v as int)
}

/// The model's values are exactly the `u32`s.
pub proof fn capacity_is_max()
    ensures
        model::capacity(tiers()) == u32::MAX + 1,
        model::valid_tiers(tiers()),
{
    exec::pow2_bytes(4);
    lemma_unsigned_int_max_is_pow2_minus_1();
}

// ---------------------------------------------------------------------
// The exec tables are the model's tables
// ---------------------------------------------------------------------
/// `OFFSETS[i]` is `offset(i)`, and `BOUNDS[i]` is `bound(i)`, with one
/// exception. `bound(4)` is `2^32`, which does not fit in a `u32`, so
/// `BOUNDS[4]` holds `u32::MAX` and the code compares against it with
/// `<`.
///
/// This is a broadcast lemma so that exec proofs see `OFFSETS[t]` as
/// `offset(t)` as soon as the term appears.
pub(super) broadcast proof fn offset_table_matches(i: int)
    requires
        0 <= i <= 4,
    ensures
        #[trigger] super::OFFSETS[i] as int == model::offset(tiers(), i),
        #[trigger] super::BOUNDS[i] as int == if i == 4 {
            u32::MAX as int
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
        model::offset(tiers(), 1) == 0xfc,
        model::offset(tiers(), 2) == 0x1fc,
        model::offset(tiers(), 3) == 0x101fc,
        model::offset(tiers(), 4) == 0x10101fc,
{
    reveal(pow);
    assert(model::offset(tiers(), 0) == 0x0) by (compute_only);
    assert(model::offset(tiers(), 1) == 0xfc) by (compute_only);
    assert(model::offset(tiers(), 2) == 0x1fc) by (compute_only);
    assert(model::offset(tiers(), 3) == 0x101fc) by (compute_only);
    assert(model::offset(tiers(), 4) == 0x10101fc) by (compute_only);
}

// ---------------------------------------------------------------------
// `EncodedU32` as a sequence of bytes
// ---------------------------------------------------------------------
impl super::EncodedU32 {
    /// The slice `buf[..len]` is in bounds.
    pub closed spec fn wf(&self) -> bool {
        1 <= self.len <= 5
    }

    /// The encoded bytes, `buf[..len]`, as a sequence.
    ///
    /// This is `closed` because `buf` and `len` are private, and a
    /// `pub open` spec fn may not touch private fields. Public specs on
    /// `EncodedU32`'s methods are stated in terms of this view.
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
            self.wf() <==> 1 <= self.len <= 5,
            self.spec_len() == self.len as int,
            self.view() == self.buf@.subrange(0, self.len as int),
    {
    }
}

// ---------------------------------------------------------------------
// The model's facts, at 4 tiers
// ---------------------------------------------------------------------
/// Every `u32` has exactly one tier, and its encoding is `tier + 1`
/// bytes.
pub proof fn encode_len(v: u32)
    ensures
        model::in_tier(tiers(), v as int, tier_of(v)),
        forall|t: int| model::in_tier(tiers(), v as int, t) ==> t == tier_of(v),
        encode(v).len() == tier_of(v) + 1,
        1 <= encode(v).len() <= 5,
{
    capacity_is_max();
    lemma::tier_exists_unique(tiers(), v as int);
    properties::encode_len(tiers(), v as int);
}

/// Values below the threshold are their own encoding.
pub proof fn small_identity(v: u32)
    requires
        v < 252,
    ensures
        encode(v) =~= seq![v as u8],
{
    capacity_is_max();
    properties::small_identity(tiers(), v as int);
}

/// A tier's payload fits in `t` bytes.
pub proof fn tier_width(t: int)
    requires
        1 <= t <= 4,
    ensures
        model::bound(tiers(), t) <= model::offset(tiers(), t) + pow(256, t as nat),
{
    capacity_is_max();
    lemma::tier_width(tiers(), t);
}

// ---------------------------------------------------------------------
// Serving `encoded_len` and `encoded_bytes`
// ---------------------------------------------------------------------
/// The bit width of `v`, as a bound. For `v > 0`, with
/// `bw = 32 - leading_zeros(v)`, `2^(bw-1) <= v < 2^bw`.
///
/// vstd's `u32_leading_zeros` is closed, so this works from its axiom:
/// the bit at `bw - 1` is set and everything from `bw` up is clear.
pub proof fn bit_width_bounds(v: u32)
    requires
        v > 0,
    ensures
        ({
            let bw = 32 - u32_leading_zeros(v);
            1 <= bw <= 32 && pow2((bw - 1) as nat) <= v < pow2(bw as nat)
        }),
{
    axiom_u32_leading_zeros(v);
    let lz = u32_leading_zeros(v);

    let lo = (31 - lz) as u32;
    assert(v >> lo != 0u32) by (bit_vector)
        requires
            (v >> lo) & 1u32 != 0u32,
    ;
    lemma_u32_shr_is_div(v, lo);
    lemma_pow2_pos(lo as nat);
    div_bounds(v as nat, pow2(lo as nat));

    if lz == 0 {
        lemma_unsigned_int_max_is_pow2_minus_1();
    } else {
        let hi = (32 - lz) as u32;
        lemma_u32_shr_is_div(v, hi);
        lemma_pow2_pos(hi as nat);
        div_bounds(v as nat, pow2(hi as nat));
    }
}

/// `x / d` is zero exactly when `x < d`.
proof fn div_bounds(x: nat, d: nat)
    requires
        d > 0,
    ensures
        x / d == 0 <==> x < d,
{
    lemma_fundamental_div_mod(x as int, d as int);
    assert(x / d == 0 <==> x < d) by (nonlinear_arith)
        requires
            d > 0,
            x == d * (x / d) + (x % d),
            0 <= x % d < d,
            x / d >= 0,
    ;
}

/// The length candidate `c = (bw-1)/8 + 2` that `encoded_len` computes
/// is either the answer or one too high, and `BOUNDS[c - 2]` decides
/// which.
pub proof fn candidate_tier(v: u32)
    requires
        v >= 252,
    ensures
        ({
            let bw = 32 - u32_leading_zeros(v);
            let c = (bw - 1) / 8 + 2;
            let t = tier_of(v);
            &&& 2 <= c <= 5
            &&& t + 1 == c - 1 || t + 1 == c
            &&& (v < model::bound(tiers(), c - 2)) <==> (t + 1 == c - 1)
        }),
{
    capacity_is_max();
    bit_width_bounds(v);
    exec::candidate_tier(tiers(), v as int, 32 - u32_leading_zeros(v));
}

/// Shifting the payload into the high bytes multiplies it by
/// `256^(4-t)`, and this does not overflow.
pub proof fn payload_shift(p: u32, t: nat)
    requires
        1 <= t <= 4,
        p < pow(256, t),
    ensures
        p * pow(256, (4 - t) as nat) <= u32::MAX,
        (p << (8 * (4 - t)) as u32) == p * pow(256, (4 - t) as nat),
{
    capacity_is_max();
    exec::shifted_fits(tiers(), p as int, t);
    exec::pow2_bytes((4 - t) as nat);
    lemma_u32_shl_is_mul(p, (8 * (4 - t)) as u32);
}

/// The shift trick: the first `t` of the 4 big-endian bytes of
/// `p · 256^(4-t)` spell `p` in `t` bytes.
pub proof fn shifted_prefix(p: int, t: nat)
    requires
        1 <= t <= 4,
        0 <= p < pow(256, t),
    ensures
        model::be_bytes(p * pow(256, (4 - t) as nat), 4).subrange(0, t as int) =~= model::be_bytes(
            p,
            t,
        ),
{
    exec::shifted_prefix(tiers(), p, t);
}

// ---------------------------------------------------------------------
// Serving `decode`
// ---------------------------------------------------------------------
/// A tier-`t` payload left-padded with zeros to 4 bytes has the value of
/// its `t` bytes.
pub proof fn padded_payload(padded: Seq<u8>, rest: Seq<u8>, t: int)
    requires
        1 <= t <= 4,
        rest.len() >= t,
        padded =~= zeros((4 - t) as nat) + rest.subrange(0, t),
    ensures
        be_value(padded) == be_value(rest.subrange(0, t)),
{
    exec::padded_payload(tiers(), padded, rest, t);
}

/// What one arm of `decode` computes. The two `ensures` clauses
/// correspond to the `Some` and `None` arms of `checked_add`.
pub proof fn decode_arm(buf: Seq<u8>, t: int, payload: int)
    requires
        1 <= t <= 4,
        buf.len() >= t + 1,
        buf[0] == model::tag_byte(tiers(), t),
        payload == be_value(buf.subrange(1, t + 1)),
    ensures
        model::offset(tiers(), t) + payload <= u32::MAX ==> decode(buf) == DecodeOutcome::Ok(
            model::offset(tiers(), t) + payload,
            (t + 1) as nat,
        ),
        model::offset(tiers(), t) + payload > u32::MAX ==> decode(buf) is Overflow,
{
    capacity_is_max();
    exec::decode_arm(tiers(), buf, t, payload);
}

} // verus!
