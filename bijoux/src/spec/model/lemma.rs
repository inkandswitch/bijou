//! Facts about the definitions in [`super`], for every tier count.
//!
//! These are proved by induction rather than by evaluation, so they hold
//! for bijou32, bijou64 and bijou128 alike.
use vstd::{
    arithmetic::power::{lemma_pow_increases, lemma_pow_positive, lemma_pow0, lemma_pow1, pow},
    prelude::*,
};

use super::*;

verus! {

// ---------------------------------------------------------------------
// Powers of 256
// ---------------------------------------------------------------------
/// `256^(n+1) = 256 · 256^n`, and every power of 256 is positive.
pub proof fn pow256_succ(n: nat)
    ensures
        pow(256, n + 1) == 256 * pow(256, n),
        pow(256, n) > 0,
{
    reveal(pow);
    lemma_pow_positive(256, n);
}

/// Every format can hold at least the 256 single-byte values.
pub proof fn capacity_ge_256(tiers: nat)
    requires
        valid_tiers(tiers),
    ensures
        capacity(tiers) >= 256,
{
    lemma_pow1(256);
    lemma_pow_increases(256, 1, tiers);
}

// ---------------------------------------------------------------------
// Offsets
// ---------------------------------------------------------------------
/// The recurrence from § Offset Table, in the direction proofs use it.
pub proof fn offset_succ(tiers: nat, t: int)
    requires
        t >= 1,
    ensures
        offset(tiers, t + 1) == offset(tiers, t) + pow(256, t as nat),
{
}

/// Offsets above tier 0 lie in `[256^(t-1), 256^t)`. The upper bound
/// is what makes each tier's payload fit in `t` bytes. The lower bound
/// is what lets `leading_zeros` find the tier.
pub proof fn offset_range(tiers: nat, t: int)
    requires
        valid_tiers(tiers),
        t >= 1,
    ensures
        pow(256, (t - 1) as nat) <= offset(tiers, t) < pow(256, t as nat),
    decreases t,
{
    pow256_succ((t - 1) as nat);
    if t == 1 {
        lemma_pow0(256);
    } else {
        offset_range(tiers, t - 1);
        pow256_succ((t - 2) as nat);
    }
}

/// Offsets are non-negative.
pub proof fn offset_nonneg(tiers: nat, t: int)
    requires
        valid_tiers(tiers),
    ensures
        offset(tiers, t) >= 0,
{
    if t >= 1 {
        offset_range(tiers, t);
        lemma_pow_positive(256, (t - 1) as nat);
    }
}

/// Offsets strictly increase with the tier.
pub proof fn offset_increasing(tiers: nat, s: int, t: int)
    requires
        valid_tiers(tiers),
        0 <= s < t,
    ensures
        offset(tiers, s) < offset(tiers, t),
    decreases t - s,
{
    if t - 1 > s {
        offset_increasing(tiers, s, t - 1);
    }
    if t >= 2 {
        pow256_succ((t - 1) as nat);
        offset_nonneg(tiers, t - 1);
    }
}

/// Offsets do not decrease with the tier.
pub proof fn offset_monotone(tiers: nat, s: int, t: int)
    requires
        valid_tiers(tiers),
        0 <= s <= t,
    ensures
        offset(tiers, s) <= offset(tiers, t),
{
    if s < t {
        offset_increasing(tiers, s, t);
    }
}

// ---------------------------------------------------------------------
// Tiers
// ---------------------------------------------------------------------
/// Starting from tier `t`, whose offset `v` has reached, some tier at or
/// above `t` holds `v`.
proof fn tier_from(tiers: nat, v: int, t: int) -> (w: int)
    requires
        valid_tiers(tiers),
        0 <= t <= tiers,
        offset(tiers, t) <= v < capacity(tiers),
    ensures
        in_tier(tiers, v, w),
    decreases tiers - t,
{
    if t == tiers || v < offset(tiers, t + 1) {
        t
    } else {
        tier_from(tiers, v, t + 1)
    }
}

/// Every encodable value lies in exactly one tier.
///
/// This is what makes `tier_of`, and so `encode`, a function. A proof
/// that mentions `tier_of(tiers, v)` must call this lemma for that `v`,
/// because `choose` tells the solver nothing until a witness is known to
/// exist.
pub proof fn tier_exists_unique(tiers: nat, v: int)
    requires
        valid_tiers(tiers),
        0 <= v < capacity(tiers),
    ensures
        in_tier(tiers, v, tier_of(tiers, v)),
        forall|t: int| in_tier(tiers, v, t) ==> t == tier_of(tiers, v),
{
    let w = tier_from(tiers, v, 0);
    assert forall|t: int| in_tier(tiers, v, t) implies t == w by {
        // The lower tier's bound is at most the upper tier's offset, so
        // `v` cannot lie in both.
        if t < w {
            offset_monotone(tiers, t + 1, w);
        } else if w < t {
            offset_monotone(tiers, w + 1, t);
        }
    }
    assert(in_tier(tiers, v, tier_of(tiers, v)));
}

/// Each tier above 0 holds at most `256^t` values, so its payload fits
/// in `t` bytes. Tiers below the top hold exactly that many. The top
/// tier is cut off by `capacity`, which is where `Overflow` comes from.
pub proof fn tier_width(tiers: nat, t: int)
    requires
        valid_tiers(tiers),
        1 <= t <= tiers,
    ensures
        bound(tiers, t) <= offset(tiers, t) + pow(256, t as nat),
{
    if t == tiers {
        offset_nonneg(tiers, t);
    }
}

/// The tag byte lies in `threshold..=255`, and the decoder's
/// `tag - threshold + 1` recovers the tier.
pub proof fn tag_byte_range(tiers: nat, t: int)
    requires
        valid_tiers(tiers),
        1 <= t <= tiers,
    ensures
        threshold(tiers) <= tag_byte(tiers, t) <= 255,
        tag_byte(tiers, t) - threshold(tiers) + 1 == t,
{
}

// ---------------------------------------------------------------------
// Big-endian payloads
// ---------------------------------------------------------------------
/// `be_bytes(x, n)` has exactly `n` bytes.
pub proof fn be_len(x: int, n: nat)
    ensures
        be_bytes(x, n).len() == n,
    decreases n,
{
    if n > 0 {
        be_len(x / 256, (n - 1) as nat);
    }
}

/// An `n`-byte sequence has a value below `256^n`.
pub proof fn be_value_bound(s: Seq<u8>)
    ensures
        0 <= be_value(s) < pow(256, s.len()),
    decreases s.len(),
{
    if s.len() == 0 {
        lemma_pow0(256);
    } else {
        reveal(pow);
        be_value_bound(s.drop_last());
    }
}

/// Spelling a value and reading it back gives the value.
pub proof fn be_roundtrip(x: int, n: nat)
    requires
        0 <= x < pow(256, n),
    ensures
        be_value(be_bytes(x, n)) == x,
    decreases n,
{
    if n == 0 {
        lemma_pow0(256);
    } else {
        reveal(pow);
        be_roundtrip(x / 256, (n - 1) as nat);
        let s = be_bytes(x / 256, (n - 1) as nat);
        let b = (x % 256) as u8;
        assert(s.push(b).drop_last() =~= s);
    }
}

/// Reading a byte sequence and spelling the result gives the sequence
/// back. A byte sequence is the unique spelling of its own value.
pub proof fn be_bytes_of_value(s: Seq<u8>)
    ensures
        be_bytes(be_value(s), s.len()) =~= s,
    decreases s.len(),
{
    if s.len() > 0 {
        be_bytes_of_value(s.drop_last());
    }
}

/// Multiplying by `256^k` appends `k` zero bytes.
pub proof fn be_bytes_shift(p: int, t: nat, k: nat)
    requires
        0 <= p < pow(256, t),
    ensures
        be_bytes(p * pow(256, k), t + k) =~= be_bytes(p, t) + zeros(k),
    decreases k,
{
    if k == 0 {
        lemma_pow0(256);
    } else {
        be_bytes_shift(p, t, (k - 1) as nat);
        reveal(pow);
        let P = pow(256, (k - 1) as nat);
        let q = p * P;
        // Rearranging a product of two symbolic factors needs nonlinear
        // arithmetic, so this step is isolated with its own context.
        assert(p * pow(256, k) == q * 256) by (nonlinear_arith)
            requires
                pow(256, k) == 256 * P,
                q == p * P,
        ;
    }
}

/// Leading zero bytes do not change the value.
pub proof fn be_value_leading_zeros(k: nat, s: Seq<u8>)
    ensures
        be_value(zeros(k) + s) == be_value(s),
    decreases s.len(),
{
    if s.len() == 0 {
        be_value_zeros_is_zero(k);
        assert(zeros(k) + s =~= zeros(k));
    } else {
        be_value_leading_zeros(k, s.drop_last());
        assert((zeros(k) + s).drop_last() =~= zeros(k) + s.drop_last());
    }
}

/// A run of zero bytes has value zero.
pub proof fn be_value_zeros_is_zero(k: nat)
    ensures
        be_value(zeros(k)) == 0,
    decreases k,
{
    if k > 0 {
        be_value_zeros_is_zero((k - 1) as nat);
        assert(zeros(k).drop_last() =~= zeros((k - 1) as nat));
    }
}

} // verus!
