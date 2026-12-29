/// One of the four encodings of RFC 4648.
///
/// A minor version may add an encoding; a caller that matches every one keeps a default arm.
///
/// Each writes octets as characters of an alphabet of ASCII letters, digits and signs, padded with
/// `=` to a whole quantum, and reads that text back. The text is the alphabet and its padding and
/// nothing else: a space, a line break and a character of another alphabet are refused, as section
/// 3.3 requires.
///
/// | | Alphabet | Quantum | Padding |
/// |---|---|---|---|
/// | `Base64` | section 4 | 4 characters | the last quantum is 4 characters, 3 and `=`, or 2 and `==` |
/// | `Base64Url` | section 5 | 4 characters | as `Base64` |
/// | `Base32` | section 6, upper case | 8 characters | the run of `=` that ends the text is 0, 1, 3, 4 or 6 long |
/// | `Base16` | section 8, in either case | 2 characters | none |
///
/// An encoding is read and written by a [`BytesFormat`](crate::BytesFormat) of it:
/// `BytesFormat::new(encoding)` with no option, or one built with the options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Encoding {
    /// Section 4: `A`-`Z`, `a`-`z`, `0`-`9`, `+` and `/`.
    Base64,
    /// Section 5: as `Base64`, with `-` and `_` in place of `+` and `/`.
    Base64Url,
    /// Section 6: `A`-`Z` and `2`-`7`.
    Base32,
    /// Section 8: `0`-`9` and `A`-`F`, read in either case.
    Base16,
}

impl Encoding {
    /// Every encoding, in the order of the RFC. It is a slice and not an array, so that an
    /// encoding added later changes no type.
    pub const ALL: &[Self] = &[Self::Base64, Self::Base64Url, Self::Base32, Self::Base16];
}
