//! Bijective variable-length encoding for signed 32-bit integers.
//!
//! bijou32s composes the standard [zigzag] bijection with the
//! [`bijou32`](crate::u32) wire format:
//!
//! ```text
//! encode(n) = bijou32_encode(zigzag(n))      zigzag(n) = (n << 1) ^ (n >> 31)
//! ```
//!
//! Small-magnitude values of either sign get short encodings; all
//! structural properties (canonicality, length from the first byte,
//! 1–5 byte range) are inherited from bijou32.
//!
//! See the [specification](https://github.com/inkandswitch/bijou/blob/main/specs/bijou32s.md)
//! for the full format definition and test vectors.
//!
//! # Encoding
//!
//! Single-byte window: `[-126, +125]` (bijou32's 252 single-byte codes,
//! interleaved around zero).
//!
//! # Ordering caveat
//!
//! Byte-lexicographic order is **zigzag order, not numeric order**
//! (`0, -1, 1, -2, 2, …`). See [`crate::i64`]'s module docs for the
//! full discussion; it applies identically here.
//!
//! # Examples
//!
//! ```
//! let mut buf = Vec::new();
//! bijoux::i32::encode(-1, &mut buf);
//! assert_eq!(buf, [0x01]);
//!
//! let (value, len) = bijoux::i32::decode(&buf).unwrap();
//! assert_eq!((value, len), (-1, 1));
//! ```
//!
//! [zigzag]: https://en.wikipedia.org/wiki/Variable-length_quantity#Zigzag_encoding

pub use crate::u32::{DecodeError, MAX_BYTES};

/// Verus bridge to the signed bijou model, at 16 tiers (ghost code only).
///
/// Gated on `verus_only` as well as the feature. See [`crate::spec`].
#[cfg(all(feature = "verus", verus_only))]
pub mod spec;

#[cfg(feature = "verus")]
use vstd::prelude::*;

use alloc::vec::Vec;

/// Stack-only encoded form of a bijou32s value.
///
/// A distinct type from [`crate::u32::EncodedU32`] even though the byte
/// container is identical (a bijou32s encoding *is* a u32-format encoding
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
// Same container, signed interpretation: bijou32s is defined as
// zigzag ∘ bijou32, so this wraps the unsigned encoder's output and
// adds only the type-level domain distinction (see module docs).
pub struct EncodedI32(crate::u32::EncodedU32);

/// Delegates to the unsigned generator (uniform over tiers).
///
/// bijou32s is zigzag ∘ bijou32, and zigzag is a bijection, so every
/// bijou32 encoding is the encoding of exactly one `i32`. Wrapping the
/// unsigned arbitrary encoding is therefore valid and canonical by
/// construction.
#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for EncodedI32 {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        <crate::u32::EncodedU32 as arbitrary::Arbitrary>::arbitrary(u).map(Self)
    }
}

#[cfg_attr(feature = "verus", verus_verify)]
impl EncodedI32 {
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

impl core::ops::Deref for EncodedI32 {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

impl AsRef<[u8]> for EncodedI32 {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

impl core::borrow::Borrow<[u8]> for EncodedI32 {
    #[inline]
    fn borrow(&self) -> &[u8] {
        self.0.as_slice()
    }
}

#[cfg_attr(feature = "verus", verus_verify(external))]
impl IntoIterator for EncodedI32 {
    type Item = u8;
    type IntoIter = <crate::u32::EncodedU32 as IntoIterator>::IntoIter;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a EncodedI32 {
    type Item = &'a u8;
    type IntoIter = <&'a crate::u32::EncodedU32 as IntoIterator>::IntoIter;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        (&self.0).into_iter()
    }
}

/// Map an `i32` onto a `u32` by interleaving around zero:
/// `0, -1, 1, -2, 2, … → 0, 1, 2, 3, 4, …`.
#[inline]
#[must_use]
#[allow(clippy::cast_sign_loss)] // reinterpreting the bits is the point
#[cfg_attr(feature = "verus", verus_spec(z =>
    ensures z as int == spec::zigzag(n as int),
))]
pub const fn zigzag(n: i32) -> u32 {
    proof! {
        spec::zigzag_bits(n);
    }
    ((n << 1) ^ (n >> 31)) as u32
}

/// Inverse of [`zigzag`].
#[inline]
#[must_use]
#[allow(clippy::cast_possible_wrap)] // the wrap is the point
#[cfg_attr(feature = "verus", verus_spec(n =>
    ensures n as int == spec::unzigzag(u as int),
))]
pub const fn unzigzag(u: u32) -> i32 {
    proof! {
        spec::unzigzag_bits(u);
        assert(u & 1 <= 1) by (bit_vector);
        assert(u >> 1 <= i32::MAX) by (bit_vector);
    }
    ((u >> 1) as i32) ^ -((u & 1) as i32)
}

/// Returns the number of bytes needed to encode `value` (1..=5).
///
/// # Examples
///
/// ```
/// assert_eq!(bijoux::i32::encoded_len(0), 1);
/// assert_eq!(bijoux::i32::encoded_len(-126), 1);
/// assert_eq!(bijoux::i32::encoded_len(125), 1);
/// assert_eq!(bijoux::i32::encoded_len(126), 2);
/// assert_eq!(bijoux::i32::encoded_len(i32::MIN), 5);
/// ```
#[inline]
#[must_use]
#[cfg_attr(feature = "verus",
    verus_spec(n => ensures n == spec::encode(value).len())
)]
pub const fn encoded_len(value: i32) -> usize {
    crate::u32::encoded_len(zigzag(value))
}

/// Encodes `value`, appending the bytes to `buf`.
#[inline]
pub fn encode(value: i32, buf: &mut Vec<u8>) {
    crate::u32::encode(zigzag(value), buf);
}

/// Encodes `value` without allocating, returning an [`EncodedI32`].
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
pub const fn encoded_bytes(value: i32) -> EncodedI32 {
    let encoded = EncodedI32(crate::u32::encoded_bytes(zigzag(value)));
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
/// Returns [`DecodeError::BufferTooShort`] on truncated input, or
/// [`DecodeError::Overflow`] if a 5-byte payload exceeds the `u32`
/// (zigzag) range.
#[inline]
#[cfg_attr(feature = "verus", verus_spec(r =>
    ensures
        r matches Ok((v, n)) ==> spec::decode(buf@) == crate::spec::model::DecodeOutcome::Ok(v as int, n as nat),
        r matches Err(DecodeError::BufferTooShort) ==> spec::decode(buf@) is TooShort,
        r matches Err(DecodeError::Overflow) ==> spec::decode(buf@) is Overflow,
))]
pub const fn decode(buf: &[u8]) -> Result<(i32, usize), DecodeError> {
    match crate::u32::decode(buf) {
        Ok((value, consumed)) => Ok((unzigzag(value), consumed)),
        Err(err) => Err(err),
    }
}

/// Returns a lazy iterator decoding every value in `buf`; fuses after
/// the first error.
#[must_use]
pub const fn decode_iter(buf: &[u8]) -> DecodeIter<'_> {
    DecodeIter {
        inner: crate::u32::decode_iter(buf),
    }
}

/// Lazy decoding iterator returned by [`decode_iter`].
#[derive(Debug)]
pub struct DecodeIter<'a> {
    inner: crate::u32::DecodeIter<'a>,
}

impl Iterator for DecodeIter<'_> {
    type Item = Result<i32, DecodeError>;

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

/// Decodes every value in `buf` as a `Vec<i32>` (all-or-nothing).
///
/// # Errors
///
/// Returns the first [`DecodeError`] encountered.
pub fn decode_all(buf: &[u8]) -> Result<Vec<i32>, DecodeError> {
    decode_iter(buf).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = core::result::Result<(), DecodeError>;

    const VECTORS: &[(i32, &[u8])] = &[
        (0, &[0x00]),
        (-1, &[0x01]),
        (1, &[0x02]),
        (125, &[0xFA]),        // zigzag = 250
        (-126, &[0xFB]),       // zigzag = 251, last 1-byte
        (126, &[0xFC, 0x00]),  // zigzag = 252, first 2-byte
        (-127, &[0xFC, 0x01]), // zigzag = 253
        (253, &[0xFC, 0xFE]),
        (-254, &[0xFC, 0xFF]),
        (254, &[0xFD, 0x00, 0x00]),
        (i32::MAX, &[0xFF, 0xFE, 0xFE, 0xFE, 0x02]),
        (i32::MIN, &[0xFF, 0xFE, 0xFE, 0xFE, 0x03]),
    ];

    #[test]
    fn spec_vectors_round_trip() -> TestResult {
        for &(value, expected) in VECTORS {
            let mut buf = Vec::new();
            encode(value, &mut buf);
            assert_eq!(buf, expected, "encode({value})");
            assert_eq!(encoded_len(value), expected.len());
            assert_eq!(decode(expected)?, (value, expected.len()));
        }

        Ok(())
    }

    #[test]
    fn definitional_equivalence_and_extremes() -> TestResult {
        for value in [
            0i32,
            -1,
            1,
            -126,
            125,
            -127,
            126,
            -33_022,
            33_021,
            i32::MIN,
            i32::MAX,
            i32::MIN + 1,
            i32::MAX - 1,
        ] {
            let z = zigzag(value);
            assert_eq!(unzigzag(z), value);
            assert_eq!(
                encoded_bytes(value).as_slice(),
                crate::u32::encoded_bytes(z).as_slice()
            );
            let (decoded, consumed) = decode(encoded_bytes(value).as_slice())?;
            assert_eq!(decoded, value);
            assert_eq!(consumed, encoded_len(value));
        }
        assert_eq!(zigzag(i32::MIN), u32::MAX);
        assert_eq!(encoded_len(i32::MIN), MAX_BYTES);
        assert_eq!(encoded_len(i32::MAX), MAX_BYTES);

        Ok(())
    }

    /// Both signs on both sides of every tier edge (see `i64.rs`'s
    /// twin for the derivation).
    #[test]
    fn tier_edges_both_signs() -> TestResult {
        const THRESHOLD: u32 = 252;
        const TIERS: u32 = 4;

        let mut offset: u32 = THRESHOLD;
        for n in 1..=TIERS {
            let below = n as usize;
            let at = n as usize + 1;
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
                offset += 1u32 << (8 * n);
            }
        }

        assert_eq!(encoded_len(unzigzag(u32::MAX)), MAX_BYTES);
        assert_eq!(encoded_len(unzigzag(u32::MAX - 1)), MAX_BYTES);

        Ok(())
    }

    #[test]
    fn errors_propagate() {
        assert_eq!(decode(&[]), Err(DecodeError::BufferTooShort));
        assert_eq!(decode(&[0xFC]), Err(DecodeError::BufferTooShort));
        assert_eq!(
            decode(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF]),
            Err(DecodeError::Overflow)
        );
    }

    #[test]
    fn decode_iter_and_all() -> TestResult {
        let mut buf = Vec::new();
        for v in [-2i32, -1, 0, 1, 2, i32::MIN, i32::MAX] {
            encode(v, &mut buf);
        }
        assert_eq!(decode_all(&buf)?, [-2, -1, 0, 1, 2, i32::MIN, i32::MAX]);

        Ok(())
    }

    /// `size_hint`: (0, Some(0)) on empty/fused, (1, Some(len)) otherwise.
    #[test]
    fn size_hint() {
        assert_eq!(decode_iter(&[]).size_hint(), (0, Some(0)));
        assert_eq!(decode_iter(&[0x42, 0x99]).size_hint(), (1, Some(2)));

        // A multi-byte tag with no payload errors, then fuses.
        let mut errored = decode_iter(&[0xFC]);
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
                .with_arbitrary::<EncodedI32>()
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
                .with_arbitrary::<EncodedI32>()
                .for_each(|enc| {
                    let (value, consumed) = decode(enc).unwrap();
                    assert_eq!(consumed, enc.len());
                    assert_eq!(encoded_bytes(value), *enc);
                });
        }

        #[test]
        #[cfg_attr(miri, ignore)]
        fn round_trip() {
            bolero::check!().with_arbitrary::<i32>().for_each(|&value| {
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
