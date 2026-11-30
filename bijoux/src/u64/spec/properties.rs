//! What is true of the bijou64 format.
//!
//! [`roundtrip`] and [`canonical`] together say that `encode` and
//! `decode` are mutually inverse, so bijou64 is a bijection between
//! `u64` and its encodings. This is the specification's
//! [canonical by construction][spec-canonicality] claim. The other three
//! lemmas are the [§ Properties][spec-properties] that follow from the
//! tag byte.
//!
//! These proofs are short. `tier_exists_unique` reduces each statement
//! about all of `u64` to nine concrete tiers, the broadcast tables give
//! every `offset` and `bound` a literal value, and fuel lets Z3 compute
//! `be_bytes` and `be_value` on payloads of at most eight bytes.
//!
//! [spec-canonicality]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#canonicality
//! [spec-properties]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#properties

use vstd::prelude::*;

use super::model::{lemma::*, *};

verus! {

broadcast use {super::model::offset_table, super::model::bound_table};

/// Decoding an encoding gives back the value, and consumes the whole
/// encoding.
pub proof fn roundtrip(v: u64)
    ensures
        decode(encode(v)) == DecodeOutcome::Ok(v as int, encode(v).len()),
{
    reveal_with_fuel(be_value, 10);
    reveal_with_fuel(be_bytes, 10);
    tier_exists_unique(v as int);
    encode_len(v);
}

/// Every successful decode re-encodes to exactly the bytes it consumed.
///
/// This is what [§ No Overlong Encodings][spec-no-overlong] means: a
/// byte sequence that decodes is the encoding of its value, so there is
/// nothing left for a decoder to reject.
///
/// [spec-no-overlong]: https://github.com/inkandswitch/bijou/blob/main/specs/bijou64.md#no-overlong-encodings
pub proof fn canonical(s: Seq<u8>)
    ensures
        decode(s) matches DecodeOutcome::Ok(v, n) ==> 0 <= v <= u64::MAX && encode(v as u64)
            =~= s.subrange(0, n as int),
{
    if let DecodeOutcome::Ok(v, n) = decode(s) {
        let tag = s[0];
        if tag < 248 {
            tier_exists_unique(v);
        } else {
            reveal_with_fuel(be_value, 10);

            // The decoded value lands in exactly one tier, and the payload
            // bytes are the unique spelling of their own value.
            let t = tier_of(v);
            tier_exists_unique(v);

            let payload = s.subrange(1, t + 1);
            be_bytes_of_value(payload);
        }
    }
}

/// An encoding is `tier + 1` bytes long, so between 1 and 9 bytes.
pub proof fn encode_len(v: u64)
    ensures
        encode(v).len() == tier_of(v as int) + 1,
        1 <= encode(v).len() <= 9,
{
    let t = tier_of(v as int);
    tier_exists_unique(v as int);
    be_len(v - offset(t), t as nat);
}

/// Values below the threshold are their own encoding.
pub proof fn small_identity(v: u64)
    requires
        v < 248,
    ensures
        encode(v) =~= seq![v as u8],
{
    tier_exists_unique(v as int);
}

/// The first byte alone determines the length of an encoding.
pub proof fn length_from_first_byte(v: u64)
    ensures
        required_len(encode(v)[0]) == encode(v).len(),
{
    tier_exists_unique(v as int);
    encode_len(v);
}

} // verus!
