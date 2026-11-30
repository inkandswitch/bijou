#!/usr/bin/env python3
"""Generate bijoux/src/u{32,64,128}/spec.rs, the per-width Verus bridges.

The three bridges differ only in the tier count and in how the width's
`leading_zeros` is specified, so they are stamped from one template.

Usage: run scripts/verus/generate.sh from the repository root.
"""
import pathlib

LZ = {
    32: '''/// The bit width of `v`, as a bound. For `v > 0`, with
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
''',
    64: '''/// The bit width of `v`, as a bound. For `v > 0`, with
/// `bw = 64 - leading_zeros(v)`, `2^(bw-1) <= v < 2^bw`.
///
/// The proof is by induction on `v / 2`, following vstd's definition of
/// `u64_leading_zeros`.
pub proof fn bit_width_bounds(v: u64)
    requires
        v > 0,
    ensures
        ({
            let bw = 64 - u64_leading_zeros(v);
            1 <= bw <= 64 && pow2((bw - 1) as nat) <= v < pow2(bw as nat)
        }),
    decreases v,
{
    broadcast use lemma_pow2_unfold;

    if v == 1 {
        reveal_with_fuel(u64_leading_zeros, 2);
        vstd::arithmetic::power::lemma_pow0(2);
        vstd::arithmetic::power::lemma_pow1(2);
    } else {
        reveal(u64_leading_zeros);
        bit_width_bounds(v / 2);
    }
}
''',
    128: '''/// The number of leading zero bits of `i`, defined the way vstd defines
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
''',
}

LZ_IMPORTS = {
    32: """    arithmetic::{
        div_mod::lemma_fundamental_div_mod,
        power::pow,
        power2::{lemma_pow2_pos, pow2},
    },
    bits::{lemma_u32_shl_is_mul, lemma_u32_shr_is_div, lemma_unsigned_int_max_is_pow2_minus_1},
    prelude::*,
    std_specs::bits::{axiom_u32_leading_zeros, u32_leading_zeros},""",
    64: """    arithmetic::{
        power::pow,
        power2::{lemma_pow2_unfold, pow2},
    },
    bits::{lemma_u64_shl_is_mul, lemma_unsigned_int_max_is_pow2_minus_1},
    prelude::*,
    std_specs::bits::u64_leading_zeros,""",
    128: """    arithmetic::{
        power::pow,
        power2::{lemma_pow2_unfold, pow2},
    },
    bits::{lemma_u128_shl_is_mul, lemma_unsigned_int_max_is_pow2_minus_1},
    prelude::*,""",
}

TRUST = {
    32: "`vstd` specifies `u32::leading_zeros`.",
    64: "`vstd` specifies `u64::leading_zeros`.",
    128: "`vstd` does not specify `u128::leading_zeros`, so a third\n"
         "//! `external_body` wrapper, `leading_zeros`, asserts that it computes\n"
         "//! [`u128_leading_zeros`].",
}

TEMPLATE = '''//! The bridge between `u{B}.rs` and the bijou model, at {T} tiers.
//!
//! This is ghost code. It is erased from the compiled output and checked
//! by `cargo verus verify -p bijoux --features verus`. It is generated
//! from one template for all three unsigned widths.
//!
//! The format itself, and the theorems that make it a bijection, live in
//! [`crate::spec`] and hold for every tier count. This module fixes the
//! count at {T} and supplies what is particular to `u{B}`:
//!
//! - the `OFFSETS` and `BOUNDS` tables are the model's;
//! - `EncodedU{B}` as a byte sequence;
//! - `u{B}::leading_zeros` brackets the value between powers of two, and
//!   `<<` on a `u{B}` is multiplication;
//! - the specification's test vectors, in [`tests`].
//!
//! The functions `encoded_len`, `encoded_bytes`, `as_slice` and `decode`
//! in `u{B}.rs` carry postconditions in terms of [`encode`] and
//! [`decode`] below. Through [`crate::spec::properties`], the
//! implementation is a bijection.
//!
//! # What is trusted
//!
//! The `to_be_bytes` and `from_be_bytes` wrappers in `u{B}.rs` are `external_body`, which means Verus
//! accepts their postconditions without reading their bodies.
//! `to_be_bytes` asserts that `u{B}::to_be_bytes` agrees with
//! `be_bytes` at width {T}, and `from_be_bytes` asserts that
//! `u{B}::from_be_bytes` agrees with `be_value`. Both are facts about
//! `core` and can be checked against its documentation. {TRUST}
//! Everything else is proved.
#![allow(missing_docs, unreachable_pub, clippy::all, clippy::pedantic)]

use vstd::{{
{IMPORTS}
}};

use crate::spec::{{exec, model::lemma, properties}};

mod tests;

pub use crate::spec::model::{{self, DecodeOutcome, be_value, zeros}};

verus! {{

/// bijou{B} has {T} multi-byte tiers.
pub open spec fn tiers() -> nat {{
    {T}
}}

/// The encoding of `v`.
pub open spec fn encode(v: u{B}) -> Seq<u8> {{
    model::encode(tiers(), v as int)
}}

/// The decoding of `s`.
pub open spec fn decode(s: Seq<u8>) -> DecodeOutcome {{
    model::decode(tiers(), s)
}}

/// The tier of `v`.
pub open spec fn tier_of(v: u{B}) -> int {{
    model::tier_of(tiers(), v as int)
}}

/// The model's values are exactly the `u{B}`s.
pub proof fn capacity_is_max()
    ensures
        model::capacity(tiers()) == u{B}::MAX + 1,
        model::valid_tiers(tiers()),
{{
    exec::pow2_bytes({T});
    lemma_unsigned_int_max_is_pow2_minus_1();
}}

// ---------------------------------------------------------------------
// The exec tables are the model's tables
// ---------------------------------------------------------------------

/// `OFFSETS[i]` is `offset(i)`, and `BOUNDS[i]` is `bound(i)`, with one
/// exception. `bound({T})` is `2^{B}`, which does not fit in a `u{B}`, so
/// `BOUNDS[{T}]` holds `u{B}::MAX` and the code compares against it with
/// `<`.
///
/// This is a broadcast lemma so that exec proofs see `OFFSETS[t]` as
/// `offset(t)` as soon as the term appears.
pub(super) broadcast proof fn offset_table_matches(i: int)
    requires
        0 <= i <= {T},
    ensures
        #[trigger] super::OFFSETS[i] as int == model::offset(tiers(), i),
        #[trigger] super::BOUNDS[i] as int == if i == {T} {{
            u{B}::MAX as int
        }} else {{
            model::bound(tiers(), i)
        }},
{{
    offsets_concrete();
}}

/// The model's offsets, evaluated by Verus's interpreter.
proof fn offsets_concrete()
    ensures
{OFFSET_ENSURES}
{{
    reveal(pow);
{OFFSET_ASSERTS}
}}

// ---------------------------------------------------------------------
// `EncodedU{B}` as a sequence of bytes
// ---------------------------------------------------------------------

impl super::EncodedU{B} {{
    /// The slice `buf[..len]` is in bounds.
    pub closed spec fn wf(&self) -> bool {{
        1 <= self.len <= {T1}
    }}

    /// The encoded bytes, `buf[..len]`, as a sequence.
    ///
    /// This is `closed` because `buf` and `len` are private, and a
    /// `pub open` spec fn may not touch private fields. Public specs on
    /// `EncodedU{B}`'s methods are stated in terms of this view.
    pub closed spec fn view(&self) -> Seq<u8> {{
        self.buf@.subrange(0, self.len as int)
    }}

    /// The length of the view.
    pub closed spec fn spec_len(&self) -> int {{
        self.len as int
    }}

    /// Opens the closed spec fns for the parent module, which owns the
    /// private fields. It has no precondition, so it serves both
    /// construction sites, which establish `wf` from `len`, and use
    /// sites, which get `len` from `wf`.
    pub(super) proof fn lemma_fields(&self)
        ensures
            self.wf() <==> 1 <= self.len <= {T1},
            self.spec_len() == self.len as int,
            self.view() == self.buf@.subrange(0, self.len as int),
    {{
    }}
}}

// ---------------------------------------------------------------------
// The model's facts, at {T} tiers
// ---------------------------------------------------------------------

/// Every `u{B}` has exactly one tier, and its encoding is `tier + 1`
/// bytes.
pub proof fn encode_len(v: u{B})
    ensures
        model::in_tier(tiers(), v as int, tier_of(v)),
        forall|t: int| model::in_tier(tiers(), v as int, t) ==> t == tier_of(v),
        encode(v).len() == tier_of(v) + 1,
        1 <= encode(v).len() <= {T1},
{{
    capacity_is_max();
    lemma::tier_exists_unique(tiers(), v as int);
    properties::encode_len(tiers(), v as int);
}}

/// Values below the threshold are their own encoding.
pub proof fn small_identity(v: u{B})
    requires
        v < {TH},
    ensures
        encode(v) =~= seq![v as u8],
{{
    capacity_is_max();
    properties::small_identity(tiers(), v as int);
}}

/// A tier's payload fits in `t` bytes.
pub proof fn tier_width(t: int)
    requires
        1 <= t <= {T},
    ensures
        model::bound(tiers(), t) <= model::offset(tiers(), t) + pow(256, t as nat),
{{
    capacity_is_max();
    lemma::tier_width(tiers(), t);
}}

// ---------------------------------------------------------------------
// Serving `encoded_len` and `encoded_bytes`
// ---------------------------------------------------------------------

{LZ}
/// The length candidate `c = (bw-1)/8 + 2` that `encoded_len` computes
/// is either the answer or one too high, and `BOUNDS[c - 2]` decides
/// which.
pub proof fn candidate_tier(v: u{B})
    requires
        v >= {TH},
    ensures
        ({{
            let bw = {B} - u{B}_leading_zeros(v);
            let c = (bw - 1) / 8 + 2;
            let t = tier_of(v);
            &&& 2 <= c <= {T1}
            &&& t + 1 == c - 1 || t + 1 == c
            &&& (v < model::bound(tiers(), c - 2)) <==> (t + 1 == c - 1)
        }}),
{{
    capacity_is_max();
    bit_width_bounds(v);
    exec::candidate_tier(tiers(), v as int, {B} - u{B}_leading_zeros(v));
}}

/// Shifting the payload into the high bytes multiplies it by
/// `256^({T}-t)`, and this does not overflow.
pub proof fn payload_shift(p: u{B}, t: nat)
    requires
        1 <= t <= {T},
        p < pow(256, t),
    ensures
        p * pow(256, ({T} - t) as nat) <= u{B}::MAX,
        (p << (8 * ({T} - t)) as u{B}) == p * pow(256, ({T} - t) as nat),
{{
    capacity_is_max();
    exec::shifted_fits(tiers(), p as int, t);
    exec::pow2_bytes(({T} - t) as nat);
    lemma_u{B}_shl_is_mul(p, (8 * ({T} - t)) as u{B});
}}

/// The shift trick: the first `t` of the {T} big-endian bytes of
/// `p · 256^({T}-t)` spell `p` in `t` bytes.
pub proof fn shifted_prefix(p: int, t: nat)
    requires
        1 <= t <= {T},
        0 <= p < pow(256, t),
    ensures
        model::be_bytes(p * pow(256, ({T} - t) as nat), {T}).subrange(0, t as int)
            =~= model::be_bytes(p, t),
{{
    exec::shifted_prefix(tiers(), p, t);
}}

// ---------------------------------------------------------------------
// Serving `decode`
// ---------------------------------------------------------------------

/// A tier-`t` payload left-padded with zeros to {T} bytes has the value of
/// its `t` bytes.
pub proof fn padded_payload(padded: Seq<u8>, rest: Seq<u8>, t: int)
    requires
        1 <= t <= {T},
        rest.len() >= t,
        padded =~= zeros(({T} - t) as nat) + rest.subrange(0, t),
    ensures
        be_value(padded) == be_value(rest.subrange(0, t)),
{{
    exec::padded_payload(tiers(), padded, rest, t);
}}

/// What one arm of `decode` computes. The two `ensures` clauses
/// correspond to the `Some` and `None` arms of `checked_add`.
pub proof fn decode_arm(buf: Seq<u8>, t: int, payload: int)
    requires
        1 <= t <= {T},
        buf.len() >= t + 1,
        buf[0] == model::tag_byte(tiers(), t),
        payload == be_value(buf.subrange(1, t + 1)),
    ensures
        model::offset(tiers(), t) + payload <= u{B}::MAX ==> decode(buf) == DecodeOutcome::Ok(
            model::offset(tiers(), t) + payload,
            (t + 1) as nat,
        ),
        model::offset(tiers(), t) + payload > u{B}::MAX ==> decode(buf) is Overflow,
{{
    capacity_is_max();
    exec::decode_arm(tiers(), buf, t, payload);
}}

}} // verus!
'''

def offset(tiers, t):
    return 0 if t == 0 else (256 - tiers) + sum(256**k for k in range(1, t))


for b in (32, 64, 128):
    t = b // 8
    offs = [offset(t, i) for i in range(t + 1)]
    out = TEMPLATE.format(
        B=b, T=t, T1=t + 1, TH=256 - t,
        IMPORTS=LZ_IMPORTS[b], LZ=LZ[b], TRUST=TRUST[b],
        OFFSET_ENSURES="\n".join(f"        model::offset(tiers(), {i}) == {o:#x}," for i, o in enumerate(offs)),
        OFFSET_ASSERTS="\n".join(f"    assert(model::offset(tiers(), {i}) == {o:#x}) by (compute_only);" for i, o in enumerate(offs)),
    )
    p = pathlib.Path(f"bijoux/src/u{b}/spec.rs")
    p.parent.mkdir(exist_ok=True)
    p.write_text(out)
    print("wrote", p)
