//! What is true of every bijou format.
//!
//! [`roundtrip`] and [`canonical`] together say that `encode` and
//! `decode` are mutually inverse, so each bijou format is a bijection
//! between its integer type and its encodings. This is the
//! specifications' _canonical by construction_ claim. The other three
//! lemmas are the § Properties that follow from the tag byte.
//!
//! Every theorem here takes the tier count as a parameter, so it holds
//! for bijou32, bijou64 and bijou128 at once.
use vstd::prelude::*;

use super::model::{lemma::*, *};

verus! {

/// Decoding an encoding gives back the value, and consumes the whole
/// encoding.
pub proof fn roundtrip(tiers: nat, v: int)
    requires
        valid_tiers(tiers),
        0 <= v < capacity(tiers),
    ensures
        decode(tiers, encode(tiers, v)) == DecodeOutcome::Ok(v, encode(tiers, v).len()),
{
    tier_exists_unique(tiers, v);
    encode_len(tiers, v);
    let t = tier_of(tiers, v);
    if t > 0 {
        tag_byte_range(tiers, t);
        tier_width(tiers, t);
        let p = v - offset(tiers, t);
        be_len(p, t as nat);
        be_roundtrip(p, t as nat);
        assert(encode(tiers, v).subrange(1, t + 1) =~= be_bytes(p, t as nat));
    }
}

/// Every successful decode re-encodes to exactly the bytes it consumed.
///
/// This is what § No Overlong Encodings means: a byte sequence that
/// decodes is the encoding of its value, so there is nothing left for a
/// decoder to reject.
pub proof fn canonical(tiers: nat, s: Seq<u8>)
    requires
        valid_tiers(tiers),
    ensures
        decode(tiers, s) matches DecodeOutcome::Ok(v, n) ==> 0 <= v < capacity(tiers) && encode(
            tiers,
            v,
        ) =~= s.subrange(0, n as int),
{
    if let DecodeOutcome::Ok(v, n) = decode(tiers, s) {
        let tag = s[0];
        if tag < threshold(tiers) {
            capacity_ge_256(tiers);
            tier_exists_unique(tiers, v);
            assert(in_tier(tiers, v, 0));
        } else {
            let t = tag - threshold(tiers) + 1;
            let payload = s.subrange(1, t + 1);
            be_value_bound(payload);
            offset_nonneg(tiers, t);
            if t < tiers {
                offset_succ(tiers, t);
            }
            assert(in_tier(tiers, v, t));
            tier_exists_unique(tiers, v);
            be_bytes_of_value(payload);
            tag_byte_range(tiers, t);
            assert(v - offset(tiers, t) == be_value(payload));
            assert(encode(tiers, v) =~= seq![s[0]] + payload);
            assert(seq![s[0]] + payload =~= s.subrange(0, n as int));
        }
    }
}

/// An encoding is `tier + 1` bytes long, so between 1 and `tiers + 1`.
pub proof fn encode_len(tiers: nat, v: int)
    requires
        valid_tiers(tiers),
        0 <= v < capacity(tiers),
    ensures
        encode(tiers, v).len() == tier_of(tiers, v) + 1,
        1 <= encode(tiers, v).len() <= tiers + 1,
{
    let t = tier_of(tiers, v);
    tier_exists_unique(tiers, v);
    be_len(v - offset(tiers, t), t as nat);
}

/// Values below the threshold are their own encoding.
pub proof fn small_identity(tiers: nat, v: int)
    requires
        valid_tiers(tiers),
        0 <= v < threshold(tiers),
    ensures
        encode(tiers, v) =~= seq![v as u8],
{
    capacity_ge_256(tiers);
    tier_exists_unique(tiers, v);
    assert(in_tier(tiers, v, 0));
}

/// The first byte alone determines the length of an encoding.
pub proof fn length_from_first_byte(tiers: nat, v: int)
    requires
        valid_tiers(tiers),
        0 <= v < capacity(tiers),
    ensures
        required_len(tiers, encode(tiers, v)[0]) == encode(tiers, v).len(),
{
    tier_exists_unique(tiers, v);
    encode_len(tiers, v);
    let t = tier_of(tiers, v);
    if t > 0 {
        tag_byte_range(tiers, t);
    }
}

} // verus!
