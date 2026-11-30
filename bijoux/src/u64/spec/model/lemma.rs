//! Facts about the definitions in [`super`].
//!
//! The offset and bound tables are broadcast here, so `offset(t)` and
//! `bound(t)` have concrete values in every proof below.

use vstd::{arithmetic::power::pow, prelude::*};

use super::*;

verus! {

broadcast use {super::offset_table, super::bound_table};

// ---------------------------------------------------------------------
// Tiers
// ---------------------------------------------------------------------

/// Every `u64` lies in exactly one tier.
///
/// This is what makes `tier_of`, and so `encode`, a function. A proof
/// that mentions `tier_of(v)` must call this lemma for that `v`, because
/// `choose` tells the solver nothing until a witness is known to exist.
pub proof fn tier_exists_unique(v: int)
    requires
        0 <= v <= u64::MAX,
    ensures
        in_tier(v, tier_of(v)),
        forall|t: int| in_tier(v, t) ==> t == tier_of(v),
{
    // Existence. Name the witness using the offset table.
    let t = if v < 248 {
        0
    } else if v < 504 {
        1
    } else if v < 66_040 {
        2
    } else if v < 16_843_256 {
        3
    } else if v < 4_311_810_552 {
        4
    } else if v < 1_103_823_438_328 {
        5
    } else if v < 282_578_800_148_984 {
        6
    } else if v < 72_340_172_838_076_920 {
        7
    } else {
        8
    };
    assert(in_tier(v, t));
    // Uniqueness. `t` ranges over a finite set with concrete bounds, so
    // Z3 splits the quantifier into cases by itself.
    assert(t == tier_of(v));
}

/// Each tier holds at most `256^t` values. Tiers 1 to 7 hold exactly
/// that many. Tier 8 is cut off by `u64::MAX`, which is where
/// `DecodeError::Overflow` comes from.
pub proof fn tier_width(t: int)
    requires
        1 <= t <= 8,
    ensures
        bound(t) <= offset(t) + pow(256, t as nat),
{
    reveal_with_fuel(pow, 9);
    vstd::arithmetic::power2::lemma2_to64_rest();
}

/// The tag byte lies in `0xF8..=0xFF`, and the decoder's `tag - 247`
/// recovers the tier.
pub proof fn tag_byte_range(t: int)
    requires
        1 <= t <= 8,
    ensures
        248 <= tag_byte(t) <= 255,
        tag_byte(t) - threshold() + 1 == t,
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
    if n == 0 {
    } else {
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
        vstd::arithmetic::power::lemma_pow0(256);
        assert(0 < pow(256, 0));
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
        vstd::arithmetic::power::lemma_pow0(256);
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
    if s.len() == 0 {
    } else {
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
        vstd::arithmetic::power::lemma_pow0(256);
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
    decreases s,
{
    if s.len() == 0 {
        be_value_zeros_is_zero(k);
    } else {
        be_value_leading_zeros(k, s.drop_last());
        assert((zeros(k) + s).drop_last() =~= zeros(k) + s.drop_last());
    }
}

pub proof fn be_value_zeros_is_zero(k: nat)
    ensures
        be_value(zeros(k)) == 0,
    decreases k,
{
    if k == 0 {
    } else {
        be_value_zeros_is_zero((k - 1) as nat);
        assert(zeros(k).drop_last() =~= zeros((k - 1) as nat));
    }
}

} // verus!
