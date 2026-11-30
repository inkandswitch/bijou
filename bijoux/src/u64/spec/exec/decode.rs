//! Lemmas that serve `decode` in `u64.rs`.

use vstd::prelude::*;

use super::super::model::*;

verus! {

broadcast use {super::super::model::offset_table, super::super::model::bound_table};

/// What one arm of `decode` computes, in the model's terms. A tag and
/// payload read from `buf` decode to `offset(t) + payload`, unless that
/// overflows. The two `ensures` clauses correspond to the `Some` and
/// `None` arms of `checked_add`.
pub proof fn arm(buf: Seq<u8>, t: int, payload: int)
    requires
        1 <= t <= 8,
        buf.len() >= t + 1,
        buf[0] == tag_byte(t),
        payload == be_value(buf.subrange(1, t + 1)),
    ensures
        offset(t) + payload <= u64::MAX ==> decode(buf) == DecodeOutcome::Ok(
            offset(t) + payload,
            (t + 1) as nat,
        ),
        offset(t) + payload > u64::MAX ==> decode(buf) is Overflow,
{
}

} // verus!
