//! Bijective variable-length encoding for signed 64-bit integers.
//!
//! bijou64s (**BIJ**ective **O**ffset **U64**, **s**igned) encodes `i64`
//! values into 1–9 bytes by composing the standard [zigzag] bijection
//! with the [`bijou64`](crate::u64) wire format:
//!
//! ```text
//! encode(n) = bijou64_encode(zigzag(n))      zigzag(n) = (n << 1) ^ (n >> 63)
//! ```
//!
//! Zigzag interleaves the signed integers around zero (`0, -1, 1, -2,
//! 2, …` → `0, 1, 2, 3, 4, …`), so small-magnitude values of **either
//! sign** get short encodings. Everything structural is inherited from
//! bijou64: one byte for the 248 smallest mapped values, length
//! determined by the first byte alone, structural canonicality (each
//! `i64` has exactly one encoding and vice versa).
//!
//! See the [specification](https://github.com/inkandswitch/bijou/blob/main/specs/bijou64s.md)
//! for the full format definition and test vectors.
//!
//! # Encoding
//!
//! Single-byte window: `[-124, +123]`. Tier boundaries in signed terms:
//!
//! ```text
//! ┌───────┬─────────────────────────────────────────────┐
//! │ Bytes │ Signed range                                │
//! ├───────┼─────────────────────────────────────────────┤
//! │ 1     │ -124 ..= 123                                │
//! │ 2     │ -252 ..= -125  and  124 ..= 251             │
//! │ 3     │ -33_020 ..= -253  and  252 ..= 33_019       │
//! │ ⋮     │ (each bijou64 tier, split around zero)      │
//! │ 9     │ down to i64::MIN and up to i64::MAX         │
//! └───────┴─────────────────────────────────────────────┘
//! ```
//!
//! # Ordering caveat
//!
//! Unlike the unsigned formats, **byte-lexicographic order is _not_
//! numeric order** for bijou64s — it is zigzag order (`0, -1, 1, -2,
//! 2, …`, i.e. by magnitude, negatives first within equal magnitude).
//! [`EncodedI64`]' `Ord` therefore compares in zigzag order too. If
//! you need memcomparable signed keys, this is not the format for you.
//!
//! # Examples
//!
//! ```
//! let mut buf = Vec::new();
//! bijoux::i64::encode(-1, &mut buf);
//! assert_eq!(buf, [0x01]); // zigzag(-1) = 1
//!
//! let (value, len) = bijoux::i64::decode(&buf).unwrap();
//! assert_eq!((value, len), (-1, 1));
//! ```
//!
//! [zigzag]: https://en.wikipedia.org/wiki/Variable-length_quantity#Zigzag_encoding

pub use crate::u64::{DecodeError, MAX_BYTES};

/// Verus bridge to the signed bijou model, at 8 tiers (ghost code only).
///
/// Gated on `verus_only` as well as the feature. See [`crate::spec`].
#[cfg(all(feature = "verus", verus_only))]
pub mod spec;

#[cfg(feature = "verus")]
use vstd::prelude::*;

/// Stack-only encoded form of a bijou64s value.
///
/// A distinct type from [`crate::u64::EncodedU64`] even though the byte
/// container is identical (a bijou64s encoding *is* a u64-format encoding
/// of the zigzag-mapped value): keeping the types separate makes
/// signed/unsigned mix-ups — e.g. inserting a signed encoding into a
/// map keyed by unsigned ones — a compile error instead of a silent
/// logic bug.
///
/// `Ord`/`PartialOrd` compare byte-lexicographically, which for this
/// signed format is **zigzag order, not numeric order** (see the
/// module docs). `Eq`/`Hash`/`Borrow<[u8]>` are byte-wise and
/// mutually consistent.
#[cfg_attr(feature = "verus", verus_verify(external_derive))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(transparent)]
// Same container, signed interpretation: bijou64s is defined as
// `zigzag ∘ bijou64`, so this wraps the unsigned encoder's output and
// adds only the type-level domain distinction (see module docs).
pub struct EncodedI64(crate::u64::EncodedU64);

/// Delegates to the unsigned generator (uniform over tiers).
///
/// bijou64s is zigzag ∘ bijou64, and zigzag is a bijection, so every
/// bijou64 encoding is the encoding of exactly one `i64`. Wrapping the
/// unsigned arbitrary encoding is therefore valid and canonical by
/// construction.
#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for EncodedI64 {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        <crate::u64::EncodedU64 as arbitrary::Arbitrary>::arbitrary(u).map(Self)
    }
}

#[cfg_attr(feature = "verus", verus_verify)]
impl EncodedI64 {
    /// Length of the encoding in bytes (always in `1..=MAX_BYTES`).
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// Always `false`; bijou encodings are never empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// The encoded bytes as a `&[u8]` of the correct length.
    #[inline]
    #[must_use]
    #[cfg_attr(feature = "verus", verus_spec(s =>
        requires self.wf(),
        ensures s@ =~= self.view(),
    ))]
    pub const fn as_slice(&self) -> &[u8] {
        proof! {
            self.lemma_fields();
        }
        self.0.as_slice()
    }
}

impl core::ops::Deref for EncodedI64 {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

impl AsRef<[u8]> for EncodedI64 {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

impl core::borrow::Borrow<[u8]> for EncodedI64 {
    #[inline]
    fn borrow(&self) -> &[u8] {
        self.0.as_slice()
    }
}

#[cfg_attr(feature = "verus", verus_verify(external))]
impl IntoIterator for EncodedI64 {
    type Item = u8;
    type IntoIter = <crate::u64::EncodedU64 as IntoIterator>::IntoIter;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a EncodedI64 {
    type Item = &'a u8;
    type IntoIter = <&'a crate::u64::EncodedU64 as IntoIterator>::IntoIter;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        (&self.0).into_iter()
    }
}

use alloc::vec::Vec;

/// Map an `i64` onto a `u64` by interleaving around zero:
/// `0, -1, 1, -2, 2, … → 0, 1, 2, 3, 4, …`.
///
/// Branchless; the arithmetic right shift smears the sign bit into a
/// mask that flips all bits of `n << 1` exactly when `n` is negative.
#[inline]
#[must_use]
#[allow(clippy::cast_sign_loss)] // reinterpreting the bits is the point
#[cfg_attr(feature = "verus", verus_spec(z =>
    ensures z as int == spec::zigzag(n as int),
))]
pub const fn zigzag(n: i64) -> u64 {
    proof! {
        spec::zigzag_bits(n);
    }
    ((n << 1) ^ (n >> 63)) as u64
}

/// Inverse of [`zigzag`].
#[inline]
#[must_use]
#[allow(clippy::cast_possible_wrap)] // the wrap is the point
#[cfg_attr(feature = "verus", verus_spec(n =>
    ensures n as int == spec::unzigzag(u as int),
))]
pub const fn unzigzag(u: u64) -> i64 {
    proof! {
        spec::unzigzag_bits(u);
        assert(u & 1 <= 1) by (bit_vector);
        assert(u >> 1 <= i64::MAX) by (bit_vector);
    }
    ((u >> 1) as i64) ^ -((u & 1) as i64)
}

/// Returns the number of bytes needed to encode `value` (1..=9).
///
/// # Examples
///
/// ```
/// assert_eq!(bijoux::i64::encoded_len(0), 1);
/// assert_eq!(bijoux::i64::encoded_len(-124), 1);
/// assert_eq!(bijoux::i64::encoded_len(123), 1);
/// assert_eq!(bijoux::i64::encoded_len(-125), 2);
/// assert_eq!(bijoux::i64::encoded_len(124), 2);
/// assert_eq!(bijoux::i64::encoded_len(i64::MIN), 9);
/// assert_eq!(bijoux::i64::encoded_len(i64::MAX), 9);
/// ```
#[inline]
#[must_use]
#[cfg_attr(feature = "verus",
    verus_spec(n => ensures n == spec::encode(value).len())
)]
pub const fn encoded_len(value: i64) -> usize {
    crate::u64::encoded_len(zigzag(value))
}

/// Encodes `value`, appending the bytes to `buf`.
///
/// # Examples
///
/// ```
/// let mut buf = Vec::new();
/// bijoux::i64::encode(0, &mut buf);
/// bijoux::i64::encode(-1, &mut buf);
/// bijoux::i64::encode(1, &mut buf);
/// assert_eq!(buf, [0x00, 0x01, 0x02]);
/// ```
#[inline]
pub fn encode(value: i64, buf: &mut Vec<u8>) {
    crate::u64::encode(zigzag(value), buf);
}

/// Encodes `value` without allocating, returning an [`EncodedI64`].
///
/// Note that [`EncodedI64`]' `Ord` is byte-lexicographic, which for
/// this signed format is **zigzag order, not numeric order** (see the
/// module docs).
///
/// # Examples
///
/// ```
/// let enc = bijoux::i64::encoded_bytes(-1);
/// assert_eq!(enc.as_slice(), &[0x01]);
/// ```
#[inline]
#[must_use]
// The `let encoded = ..` binding exists so that the ghost block after it
// can name the value. Without the feature the block erases, and clippy
// sees a `let` immediately returned.
#[allow(clippy::let_and_return)]
#[cfg_attr(feature = "verus", verus_spec(e =>
    ensures
        e.wf(),
        e.view() =~= spec::encode(value),
))]
pub const fn encoded_bytes(value: i64) -> EncodedI64 {
    let encoded = EncodedI64(crate::u64::encoded_bytes(zigzag(value)));
    proof! {
        encoded.lemma_fields();
    }
    encoded
}

/// Decodes one value from the front of `buf`, returning it along with
/// the number of bytes consumed.
///
/// # Errors
///
/// Returns [`DecodeError::BufferTooShort`] if `buf` is shorter than
/// the encoding indicated by its first byte, or
/// [`DecodeError::Overflow`] if a 9-byte encoding's payload exceeds
/// the `u64` (zigzag) range.
///
/// # Examples
///
/// ```
/// let (v, n) = bijoux::i64::decode(&[0x01]).unwrap();
/// assert_eq!((v, n), (-1, 1));
///
/// // Trailing bytes are ignored:
/// let (v, n) = bijoux::i64::decode(&[0x02, 0xFF]).unwrap();
/// assert_eq!((v, n), (1, 1));
/// ```
#[inline]
#[cfg_attr(feature = "verus", verus_spec(r =>
    ensures
        r matches Ok((v, n)) ==> spec::decode(buf@) == crate::spec::model::DecodeOutcome::Ok(v as int, n as nat),
        r matches Err(DecodeError::BufferTooShort) ==> spec::decode(buf@) is TooShort,
        r matches Err(DecodeError::Overflow) ==> spec::decode(buf@) is Overflow,
))]
pub const fn decode(buf: &[u8]) -> Result<(i64, usize), DecodeError> {
    match crate::u64::decode(buf) {
        Ok((value, consumed)) => Ok((unzigzag(value), consumed)),
        Err(err) => Err(err),
    }
}

/// Returns a lazy iterator decoding every value in `buf`.
///
/// The iterator yields `Result<i64, DecodeError>` and fuses after the
/// first error (matching [`crate::u64::decode_iter`]).
///
/// # Examples
///
/// ```
/// let mut buf = Vec::new();
/// for v in [-2i64, -1, 0, 1, 2] {
///     bijoux::i64::encode(v, &mut buf);
/// }
/// let decoded: Result<Vec<i64>, _> = bijoux::i64::decode_iter(&buf).collect();
/// assert_eq!(decoded.unwrap(), [-2, -1, 0, 1, 2]);
/// ```
#[must_use]
pub const fn decode_iter(buf: &[u8]) -> DecodeIter<'_> {
    DecodeIter {
        inner: crate::u64::decode_iter(buf),
    }
}

/// Lazy decoding iterator returned by [`decode_iter`].
///
/// Wraps [`crate::u64::DecodeIter`], un-zigzagging each value.
#[derive(Debug)]
pub struct DecodeIter<'a> {
    inner: crate::u64::DecodeIter<'a>,
}

impl Iterator for DecodeIter<'_> {
    type Item = Result<i64, DecodeError>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match self.inner.next() {
            Some(Ok(value)) => Some(Ok(unzigzag(value))),
            Some(Err(err)) => Some(Err(err)),
            None => None,
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl core::iter::FusedIterator for DecodeIter<'_> {}

/// Decodes every `bijou64s`-encoded value in `buf`, returning them as
/// a `Vec<i64>`.
///
/// # Errors
///
/// Returns the first [`DecodeError`] encountered; values decoded
/// before the error are discarded (all-or-nothing).
///
/// # Examples
///
/// ```
/// use bijoux::i64::{decode_all, encode};
///
/// let mut buf = Vec::new();
/// for v in [0i64, -42, 300, i64::MIN, i64::MAX] {
///     encode(v, &mut buf);
/// }
/// assert_eq!(decode_all(&buf).unwrap(), vec![0, -42, 300, i64::MIN, i64::MAX]);
/// ```
pub fn decode_all(buf: &[u8]) -> Result<Vec<i64>, DecodeError> {
    decode_iter(buf).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = core::result::Result<(), DecodeError>;

    /// Spec test vectors: (value, encoding).
    const VECTORS: &[(i64, &[u8])] = &[
        (0, &[0x00]),
        (-1, &[0x01]),
        (1, &[0x02]),
        (-2, &[0x03]),
        (2, &[0x04]),
        (-124, &[0xF7]),            // zigzag = 247, last 1-byte
        (123, &[0xF6]),             // zigzag = 246
        (124, &[0xF8, 0x00]),       // zigzag = 248, first 2-byte
        (-125, &[0xF8, 0x01]),      // zigzag = 249
        (251, &[0xF8, 0xFE]),       // zigzag = 502, last 2-byte tier value pair
        (-252, &[0xF8, 0xFF]),      // zigzag = 503
        (252, &[0xF9, 0x00, 0x00]), // zigzag = 504, first 3-byte
        (
            i64::MAX,
            &[0xFF, 0xFE, 0xFE, 0xFE, 0xFE, 0xFE, 0xFE, 0xFE, 0x06],
        ), // zigzag = u64::MAX - 1; payload = (u64::MAX - 1) - OFFSET[8]
        (
            i64::MIN,
            &[0xFF, 0xFE, 0xFE, 0xFE, 0xFE, 0xFE, 0xFE, 0xFE, 0x07],
        ), // zigzag = u64::MAX; payload = u64::MAX - OFFSET[8]
    ];

    #[test]
    fn spec_vectors_encode() {
        for &(value, expected) in VECTORS {
            let mut buf = Vec::new();
            encode(value, &mut buf);
            assert_eq!(buf, expected, "encode({value})");
            assert_eq!(encoded_bytes(value).as_slice(), expected);
            assert_eq!(encoded_len(value), expected.len());
        }
    }

    #[test]
    fn spec_vectors_decode() -> TestResult {
        for &(expected, bytes) in VECTORS {
            let (value, consumed) = decode(bytes)?;
            assert_eq!(value, expected, "decode({bytes:02X?})");
            assert_eq!(consumed, bytes.len());
        }

        Ok(())
    }

    #[test]
    fn zigzag_bijection_at_extremes() {
        for value in [0i64, -1, 1, i64::MIN, i64::MAX, i64::MIN + 1, i64::MAX - 1] {
            assert_eq!(unzigzag(zigzag(value)), value);
        }
        assert_eq!(zigzag(i64::MIN), u64::MAX);
        assert_eq!(zigzag(i64::MAX), u64::MAX - 1);
    }

    #[test]
    fn tier_boundaries_round_trip() -> TestResult {
        // Signed preimages of every bijou64 tier edge, both signs.
        let unsigned_boundaries: &[u64] = &[
            0,
            247,
            248,
            503,
            504,
            66_039,
            66_040,
            16_843_255,
            16_843_256,
            4_311_810_551,
            4_311_810_552,
            1_103_823_438_327,
            1_103_823_438_328,
            282_578_800_148_983,
            282_578_800_148_984,
            72_340_172_838_076_919,
            72_340_172_838_076_920,
            u64::MAX,
        ];
        for &u in unsigned_boundaries {
            let value = unzigzag(u);
            let mut buf = Vec::new();
            encode(value, &mut buf);
            assert_eq!(buf.len(), crate::u64::encoded_len(u));
            let (decoded, consumed) = decode(&buf)?;
            assert_eq!(decoded, value);
            assert_eq!(consumed, buf.len());
        }

        Ok(())
    }

    /// Both signs on both sides of every tier edge, with lengths
    /// derived from the spec's offset recurrence (`O[1] = threshold`,
    /// `O[n+1] = O[n] + 256^n`). Consecutive zigzag values have
    /// opposite signs, so `{O-2, O-1, O, O+1}` pins both signs on both
    /// sides of each edge — validating the spec's signed tier table.
    #[test]
    fn tier_edges_both_signs() -> TestResult {
        const THRESHOLD: u64 = 248;
        const TIERS: u32 = 8;

        let mut offset: u64 = THRESHOLD;
        for n in 1..=TIERS {
            let below = n as usize; // tier n-1 total bytes (1 byte when n == 1)
            let at = n as usize + 1; // tier n total bytes
            for (z, expected_len) in [
                (offset - 2, below),
                (offset - 1, below),
                (offset, at),
                (offset + 1, at),
            ] {
                let value = unzigzag(z);
                assert_eq!(encoded_len(value), expected_len, "z={z} value={value}");
                let mut buf = Vec::new();
                encode(value, &mut buf);
                assert_eq!(buf.len(), expected_len);
                assert_eq!(decode(&buf)?, (value, expected_len));
            }
            if n < TIERS {
                offset += 1u64 << (8 * n);
            }
        }

        // Top of the range: i64::MIN / i64::MAX occupy the full width.
        assert_eq!(encoded_len(unzigzag(u64::MAX)), MAX_BYTES);
        assert_eq!(encoded_len(unzigzag(u64::MAX - 1)), MAX_BYTES);

        Ok(())
    }

    #[test]
    fn errors_propagate() {
        assert_eq!(decode(&[]), Err(DecodeError::BufferTooShort));
        assert_eq!(decode(&[0xF8]), Err(DecodeError::BufferTooShort));
        // Tier-8 payload above the u64 range.
        assert_eq!(
            decode(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]),
            Err(DecodeError::Overflow)
        );
    }

    #[test]
    fn decode_iter_fuses_and_decode_all_short_circuits() {
        let mut buf = Vec::new();
        encode(-42, &mut buf);
        buf.push(0xF8); // truncated encoding

        let mut iter = decode_iter(&buf);
        assert_eq!(iter.next(), Some(Ok(-42)));
        assert_eq!(iter.next(), Some(Err(DecodeError::BufferTooShort)));
        assert_eq!(iter.next(), None);

        assert_eq!(decode_all(&buf), Err(DecodeError::BufferTooShort));
    }

    #[test]
    fn byte_order_is_zigzag_order() {
        // Documented caveat: lex order interleaves signs by magnitude.
        let order = [0i64, -1, 1, -2, 2, -124, 124];
        let encoded: Vec<EncodedI64> = order.iter().map(|&v| encoded_bytes(v)).collect();
        for (a, b) in encoded.iter().zip(encoded.iter().skip(1)) {
            assert!(a < b, "zigzag order violated");
        }
    }

    /// `size_hint`: (0, Some(0)) on empty/fused, (1, Some(len)) otherwise.
    #[test]
    fn size_hint() {
        assert_eq!(decode_iter(&[]).size_hint(), (0, Some(0)));
        assert_eq!(decode_iter(&[0x42, 0x99]).size_hint(), (1, Some(2)));

        // A multi-byte tag with no payload errors, then fuses.
        let mut errored = decode_iter(&[0xF8]);
        assert!(matches!(errored.next(), Some(Err(_))));
        assert_eq!(errored.size_hint(), (0, Some(0)));
    }

    #[cfg(feature = "bolero")]
    #[allow(clippy::indexing_slicing, clippy::unwrap_used, clippy::panic)]
    mod property {
        use super::*;

        /// The slice-like surface (`is_empty`, `Borrow<[u8]>`, `&` into-iter)
        /// all expose exactly the encoded bytes.
        #[test]
        #[cfg_attr(miri, ignore)]
        fn slice_surface_matches_as_slice() {
            use core::borrow::Borrow;

            bolero::check!()
                .with_arbitrary::<EncodedI64>()
                .for_each(|enc| {
                    assert!(!enc.is_empty());
                    let borrowed: &[u8] = enc.borrow();
                    assert_eq!(borrowed, enc.as_slice());
                    let iterated: Vec<u8> = enc.into_iter().copied().collect();
                    assert_eq!(iterated, enc.as_slice());
                });
        }

        /// Every `Arbitrary` encoding decodes to a value that re-encodes
        /// to the same bytes.
        #[test]
        #[cfg_attr(miri, ignore)]
        fn arbitrary_encoded_is_canonical() {
            bolero::check!()
                .with_arbitrary::<EncodedI64>()
                .for_each(|enc| {
                    let (value, consumed) = decode(enc).unwrap();
                    assert_eq!(consumed, enc.len());
                    assert_eq!(encoded_bytes(value), *enc);
                });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn round_trip() {
            bolero::check!().with_arbitrary::<i64>().for_each(|&value| {
                let mut buf = Vec::new();
                encode(value, &mut buf);
                let (decoded, consumed) = decode(&buf).unwrap_or_else(|e| {
                    panic!("round-trip decode failed for {value}: {e}");
                });
                assert_eq!(decoded, value);
                assert_eq!(consumed, buf.len());
                assert_eq!(encoded_len(value), buf.len());
                assert_eq!(encoded_bytes(value).as_slice(), &buf[..]);
            });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn canonical_all_decodable_buffers_reencode_to_themselves() {
            bolero::check!()
                .with_arbitrary::<Vec<u8>>()
                .for_each(|bytes| {
                    if let Ok((value, consumed)) = decode(bytes) {
                        let mut re = Vec::new();
                        encode(value, &mut re);
                        assert_eq!(&bytes[..consumed], &re[..], "non-canonical decode");
                    }
                });
        }
    }
}
