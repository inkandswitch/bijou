//! Lemmas that serve the Rust functions, for every tier count.
//!
//! The three unsigned modules share one algorithm: find the tier with
//! `leading_zeros`, shift the payload into the top bytes of the integer
//! before spelling it out, and read each tier's payload back with
//! `from_be_bytes`. The facts that algorithm needs are proved here once.
//! What is left to each width's bridge module is its integer type: its
//! `leading_zeros`, its shift and its table literals.
use vstd::{
    arithmetic::{
        power::{lemma_pow_adds, lemma_pow_increases, lemma_pow_multiplies, pow},
        power2::{lemma_pow2, lemma_pow2_strictly_increases, pow2},
    },
    prelude::*,
};

use super::model::{lemma::*, *};

verus! {

/// `2^(8k) = 256^k`. This connects the bit widths that `leading_zeros`
/// reports to the byte widths of the model.
pub proof fn pow2_bytes(k: nat)
    ensures
        pow2(8 * k) == pow(256, k),
{
    lemma_pow2(8 * k);
    lemma_pow_multiplies(2, 8, k);
    reveal_with_fuel(pow, 9);
}

/// `2^a <= 2^b` when `a <= b`.
pub proof fn pow2_monotone(a: nat, b: nat)
    requires
        a <= b,
    ensures
        pow2(a) <= pow2(b),
{
    if a < b {
        lemma_pow2_strictly_increases(a, b);
    }
}

/// The length candidate `c = (bw-1)/8 + 2` that `encoded_len` computes
/// from the bit width `bw` is either the answer or one too high, because
/// each tier offset sits just above a power of 256. A single comparison
/// against `bound(c - 2)` decides which.
pub proof fn candidate_tier(tiers: nat, v: int, bw: int)
    requires
        valid_tiers(tiers),
        threshold(tiers) <= v < capacity(tiers),
        1 <= bw <= 8 * tiers,
        pow2((bw - 1) as nat) <= v < pow2(bw as nat),
    ensures
        ({
            let c = (bw - 1) / 8 + 2;
            let t = tier_of(tiers, v);
            &&& 2 <= c <= tiers + 1
            &&& t + 1 == c - 1 || t + 1 == c
            &&& (v < bound(tiers, c - 2)) <==> (t + 1 == c - 1)
        }),
{
    let k = (bw - 1) / 8;
    tier_exists_unique(tiers, v);
    let t = tier_of(tiers, v);

    // 256^k <= v < 256^(k+1)
    pow2_bytes(k as nat);
    pow2_bytes((k + 1) as nat);
    pow2_monotone((8 * k) as nat, (bw - 1) as nat);
    pow2_monotone(bw as nat, (8 * (k + 1)) as nat);

    // The tier is at least k: tiers below k end below 256^k.
    assert(t >= k) by {
        if t < k {
            offset_monotone(tiers, t + 1, k);
            offset_range(tiers, k);
        }
    }
    // The tier is at most k + 1: tiers from k + 2 start at 256^(k+1).
    assert(t <= k + 1) by {
        if t >= k + 2 {
            offset_monotone(tiers, k + 2, t);
            offset_range(tiers, k + 2);
        }
    }
}

/// A `t`-byte payload, shifted up by `tiers - t` bytes, still fits in
/// the integer type.
pub proof fn shifted_fits(tiers: nat, p: int, t: nat)
    requires
        t <= tiers,
        0 <= p < pow(256, t),
    ensures
        0 <= p * pow(256, (tiers - t) as nat) < capacity(tiers),
{
    lemma_pow_adds(256, t, (tiers - t) as nat);
    pow256_succ((tiers - t) as nat);
    assert(p * pow(256, (tiers - t) as nat) < pow(256, t) * pow(256, (tiers - t) as nat))
        by (nonlinear_arith)
        requires
            0 <= p < pow(256, t),
            pow(256, (tiers - t) as nat) > 0,
    ;
    assert(0 <= p * pow(256, (tiers - t) as nat)) by (nonlinear_arith)
        requires
            0 <= p,
            pow(256, (tiers - t) as nat) > 0,
    ;
}

/// The shift trick. Spelling `p · 256^(tiers-t)` in `tiers` big-endian
/// bytes and keeping the first `t` of them gives the `t`-byte spelling of
/// `p`.
pub proof fn shifted_prefix(tiers: nat, p: int, t: nat)
    requires
        t <= tiers,
        0 <= p < pow(256, t),
    ensures
        be_bytes(p * pow(256, (tiers - t) as nat), tiers).subrange(0, t as int) =~= be_bytes(p, t),
{
    be_bytes_shift(p, t, (tiers - t) as nat);
    be_len(p, t);
}

/// What one arm of `decode` computes, in the model's terms. A tag and
/// payload read from `buf` decode to `offset(t) + payload`, unless that
/// reaches `capacity`. The two `ensures` clauses correspond to the
/// `Some` and `None` arms of `checked_add`.
pub proof fn decode_arm(tiers: nat, buf: Seq<u8>, t: int, payload: int)
    requires
        valid_tiers(tiers),
        1 <= t <= tiers,
        buf.len() >= t + 1,
        buf[0] == tag_byte(tiers, t),
        payload == be_value(buf.subrange(1, t + 1)),
    ensures
        offset(tiers, t) + payload < capacity(tiers) ==> decode(tiers, buf) == DecodeOutcome::Ok(
            offset(tiers, t) + payload,
            (t + 1) as nat,
        ),
        offset(tiers, t) + payload >= capacity(tiers) ==> decode(tiers, buf) is Overflow,
{
    tag_byte_range(tiers, t);
}

/// A payload read from `t` bytes left-padded with zeros to the integer's
/// width has the value of those `t` bytes. This is what each `decode`
/// arm's `from_be_bytes` computes.
pub proof fn padded_payload(tiers: nat, padded: Seq<u8>, rest: Seq<u8>, t: int)
    requires
        1 <= t <= tiers,
        rest.len() >= t,
        padded =~= zeros((tiers - t) as nat) + rest.subrange(0, t),
    ensures
        be_value(padded) == be_value(rest.subrange(0, t)),
{
    be_value_leading_zeros((tiers - t) as nat, rest.subrange(0, t));
}

/// `pow(256, n)` grows with `n`.
pub proof fn pow256_monotone(a: nat, b: nat)
    requires
        a <= b,
    ensures
        pow(256, a) <= pow(256, b),
{
    lemma_pow_increases(256, a, b);
}

} // verus!
