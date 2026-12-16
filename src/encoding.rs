use alloc::string::String;
use alloc::vec::Vec;

use crate::error::BytesParserError;
use crate::parser::BytesParser;
use crate::write::write;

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
/// The methods read with the default options: a text of more than 16 MiB of octets is refused, as
/// [`BytesParser`] says. A parser with other options is made of an encoding.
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

    /// Reads the text to its octets.
    ///
    /// A text is anything that gives its bytes, a `str` or bytes that may be no UTF-8, and an index
    /// counts bytes from its start. The empty text is no octets. Bits in the last character past
    /// the last octet need not be zero: `TR==` reads as the octet `TQ==` names.
    ///
    /// # Errors
    ///
    /// The text is of more than 16 MiB of octets, or it is not of the encoding.
    pub fn parse<T: AsRef<[u8]> + ?Sized>(self, text: &T) -> Result<Vec<u8>, BytesParserError> {
        BytesParser::new(self).parse(text)
    }

    /// Whether the text is one that [`parse`](Self::parse) reads. It makes no octets.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(self, text: &T) -> bool {
        BytesParser::new(self).is_valid(text)
    }

    /// The text of the octets, padded: base32 in upper case and base16 in lower case. Writing is
    /// not limited.
    ///
    /// # Panics
    ///
    /// The text would be longer than memory can address, as a `Vec` panics.
    #[must_use]
    pub fn text(self, octets: &[u8]) -> String {
        write(self, octets)
    }
}
