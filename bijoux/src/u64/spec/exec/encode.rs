//! Lemmas that serve `encoded_len` and `encoded_bytes` in `u64.rs`.
//!
//! Everything here is about those two algorithms: finding the tier with
//! `leading_zeros`, and shifting the payload into the top bytes of a
//! `u64` before spelling it out.

use vstd::{
    arithmetic::{power::pow, power2::pow2},
    prelude::*,
};

use super::super::model::{lemma::*, *};

verus! {

broadcast use {super::super::model::offset_table, super::super::model::bound_table};

/// The bit width of `v`, as a bound. For `v > 0`, with
/// `bw = 64 - leading_zeros(v)`, `2^(bw-1) <= v < 2^bw`.
///
/// The proof is by induction on `v / 2`, following vstd's definition of
/// `u64_leading_zeros`.
pub proof fn bit_width_bounds(v: u64)
    requires
        v > 0,
    ensures
        ({
            let bw = 64 - vstd::std_specs::bits::u64_leading_zeros(v);
            1 <= bw <= 64 && pow2((bw - 1) as nat) <= v < pow2(bw as nat)
        }),
    decreases v,
{
    broadcast use vstd::arithmetic::power2::lemma_pow2_unfold;

    if v == 1 {
        reveal_with_fuel(vstd::std_specs::bits::u64_leading_zeros, 2);
        vstd::arithmetic::power::lemma_pow0(2);
        vstd::arithmetic::power::lemma_pow1(2);
    } else {
        reveal(vstd::std_specs::bits::u64_leading_zeros);
        bit_width_bounds(v / 2);
    }
}

/// The length candidate `c = (bw-1)/8 + 2` that `encoded_len` computes
/// from the bit width is either the answer or one too high, because each
/// tier offset sits just above a power of 256. A single comparison
/// against `BOUNDS[c - 2]` decides which.
pub proof fn candidate_tier(v: u64)
    requires
        v >= 248,
    ensures
        ({
            let bw = 64 - vstd::std_specs::bits::u64_leading_zeros(v);
            let c = (bw - 1) / 8 + 2;
            let t = tier_of(v as int);
            &&& 2 <= c <= 9
            &&& t + 1 == c - 1 || t + 1 == c
            &&& (v < bound(c - 2)) <==> (t + 1 == c - 1)
        }),
{
    vstd::arithmetic::power2::lemma2_to64();
    vstd::arithmetic::power2::lemma2_to64_rest();
    bit_width_bounds(v);
    tier_exists_unique(v as int);
}

/// Shifting the payload into the high bytes multiplies it by `256^(8-t)`,
/// and this does not overflow.
///
/// This lives in its own lemma rather than in `encoded_bytes`. With the
/// tables, the reveals and this arithmetic all in one context, the
/// solver ran out of budget.
pub proof fn payload_shift(p: u64, t: nat)
    requires
        1 <= t <= 8,
        p < pow(256, t),
    ensures
        p * pow(256, (8 - t) as nat) <= u64::MAX,
        (p << (8 * (8 - t)) as u64) == p * pow(256, (8 - t) as nat),
{
    vstd::arithmetic::power2::lemma2_to64();
    vstd::arithmetic::power2::lemma2_to64_rest();
    reveal_with_fuel(pow, 9);
    // pow(256, t) * pow(256, 8-t) == pow(256, 8) == 2^64, so
    // p * pow(256, 8-t) < 2^64.
    vstd::arithmetic::power::lemma_pow_adds(256, t, (8 - t) as nat);
    assert(p * pow(256, (8 - t) as nat) < pow(256, 8)) by (nonlinear_arith)
        requires
            p < pow(256, t),
            pow(256, t) * pow(256, (8 - t) as nat) == pow(256, 8),
            pow(256, (8 - t) as nat) > 0,
    ;
    vstd::bits::lemma_u64_shl_is_mul(p, (8 * (8 - t)) as u64);
}

/// The shift trick. Spelling `p * 256^(8-t)` in 8 big-endian bytes and
/// keeping the first `t` of them gives the `t`-byte spelling of `p`.
pub proof fn shifted_prefix(p: int, t: nat)
    requires
        1 <= t <= 8,
        0 <= p < pow(256, t),
    ensures
        be_bytes(p * pow(256, (8 - t) as nat), 8).subrange(0, t as int) =~= be_bytes(p, t),
{
    reveal_with_fuel(be_bytes, 9);
    reveal_with_fuel(pow, 9);
    be_bytes_shift(p, t, (8 - t) as nat);
}

} // verus!
