//! The signed bijou formats: zigzag composed with the unsigned ones.
//!
//! The bijou‹N›s specifications map a signed integer onto an unsigned
//! one by interleaving around zero (`0, -1, 1, -2, 2, …` becomes
//! `0, 1, 2, 3, 4, …`) and encode the result with bijou‹N›. Zigzag is a
//! bijection between the signed range and the unsigned one, so the
//! signed formats inherit round-trip and canonicality from
//! [`super::properties`].
use vstd::prelude::*;

use super::{
    model::{lemma::*, *},
    properties,
};

verus! {

/// Zigzag: non-negative `n` to `2n`, negative `n` to `-2n - 1`.
pub open spec fn zigzag(n: int) -> int {
    if n >= 0 {
        2 * n
    } else {
        -2 * n - 1
    }
}

/// The inverse of [`zigzag`].
pub open spec fn unzigzag(u: int) -> int {
    if u % 2 == 0 {
        u / 2
    } else {
        -((u + 1) / 2)
    }
}

/// The signed range of the format: `[-capacity/2, capacity/2)`, which is
/// `iN::MIN..=iN::MAX`.
pub open spec fn in_signed_range(tiers: nat, n: int) -> bool {
    -(capacity(tiers) / 2) <= n < capacity(tiers) / 2
}

/// The encoding of a signed `n`.
pub open spec fn encode_s(tiers: nat, n: int) -> Seq<u8> {
    encode(tiers, zigzag(n))
}

/// The decoding of `s` as a signed value.
pub open spec fn decode_s(tiers: nat, s: Seq<u8>) -> DecodeOutcome {
    match decode(tiers, s) {
        DecodeOutcome::Ok(u, k) => DecodeOutcome::Ok(unzigzag(u), k),
        other => other,
    }
}

/// The capacity is even, so the signed range splits it exactly in half.
pub proof fn capacity_even(tiers: nat)
    requires
        valid_tiers(tiers),
    ensures
        capacity(tiers) % 2 == 0,
        capacity(tiers) >= 256,
{
    capacity_ge_256(tiers);
    pow256_succ((tiers - 1) as nat);
}

/// Zigzag maps the signed range onto the unsigned one, and back.
pub proof fn zigzag_bijection(tiers: nat, n: int, u: int)
    requires
        valid_tiers(tiers),
    ensures
        in_signed_range(tiers, n) <==> 0 <= zigzag(n) < capacity(tiers),
        unzigzag(zigzag(n)) == n,
        u >= 0 ==> zigzag(unzigzag(u)) == u,
        0 <= u < capacity(tiers) ==> in_signed_range(tiers, unzigzag(u)),
{
    capacity_even(tiers);
}

/// Decoding a signed encoding gives back the value, and consumes the
/// whole encoding.
pub proof fn roundtrip_s(tiers: nat, n: int)
    requires
        valid_tiers(tiers),
        in_signed_range(tiers, n),
    ensures
        decode_s(tiers, encode_s(tiers, n)) == DecodeOutcome::Ok(n, encode_s(tiers, n).len()),
{
    zigzag_bijection(tiers, n, 0);
    properties::roundtrip(tiers, zigzag(n));
}

/// Every successful signed decode re-encodes to exactly the bytes it
/// consumed.
pub proof fn canonical_s(tiers: nat, s: Seq<u8>)
    requires
        valid_tiers(tiers),
    ensures
        decode_s(tiers, s) matches DecodeOutcome::Ok(n, k) ==> in_signed_range(tiers, n)
            && encode_s(tiers, n) =~= s.subrange(0, k as int),
{
    properties::canonical(tiers, s);
    if let DecodeOutcome::Ok(u, k) = decode(tiers, s) {
        zigzag_bijection(tiers, 0, u);
    }
}

} // verus!
