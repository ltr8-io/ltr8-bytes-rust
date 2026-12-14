use alloc::vec::Vec;

use crate::Encoding;
use crate::error::{BuildError, BytesError, Constraint};
use crate::read::{Filled, read};

/// 16 MiB, the most octets that a read admits where no option says otherwise.
const DEFAULT_MAX: u64 = 16 * 1024 * 1024;
/// 128 MiB, the most that any option may be.
const UPPER_BOUND: u64 = 128 * 1024 * 1024;

/// A reader of one encoding, whose options limit the octets that a text may hold.
///
/// The options are the library's and no standard's, and RFC 4648 bounds no text. Each is a whole
/// number of octets, from 0 to 128 MiB, which is 134,217,728:
///
/// | Option | Admits | Where it is not set |
/// |---|---|---|
/// | `min_length` | at least this many octets | any number |
/// | `max_length` | at most this many | 16 MiB, which is 16,777,216, or any number where `length` is set |
/// | `length` | exactly this many | any number |
///
/// They are judged before any character is read, from the size of the text: its bytes, less the
/// `=` that end it, up to two in base64 and base64url, six in base32 and none in base16, that
/// many characters of 6, 6, 5 and 4 bits to the whole octet. For a text of the encoding that is
/// the number of octets read. For any other it decides alone whether the options or the form
/// refuse it. So a text past a limit is refused without being read, whatever its size, and the
/// text of more than 128 MiB of octets is refused by every parser. Where the number breaks more
/// than one option, the first of `min_length`, `max_length` and `length` is named.
///
/// A `max_length` of 0 admits the empty text. A `length` needs no `max_length` beside it, so a
/// `length` of 20 MiB makes a parser, and a `min_length` of 20 MiB makes one only with a
/// `max_length` of as much.
///
/// Two parsers are equal when they were made of the same encoding and the same options. A
/// `max_length` that is given as 16 MiB makes a parser that admits what one with none admits, and
/// is not equal to it.
///
/// ```
/// use ltr8_bytes::{BytesParser, Encoding};
///
/// // Exactly 16 octets, and no more, a key's.
/// let key = BytesParser::builder(Encoding::Base64Url).length(16).build()?;
/// assert!(key.parse("AAECAwQFBgcICQoLDA0ODw==").is_ok());
/// assert!(key.parse("AAECAwQFBgcICQoLDA0=").is_err());
/// # Ok::<(), ltr8_bytes::BuildError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BytesParser {
    encoding: Encoding,
    length: Option<usize>,
    min_length: Option<usize>,
    max_length: Option<usize>,
}

/// The options of a [`BytesParser`], set one at a time. A setter that is called twice keeps the
/// second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct BytesParserBuilder {
    parser: BytesParser,
}

impl BytesParser {
    /// The parser of an encoding with no option set, which [`Encoding::parse`] reads with.
    pub const fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            length: None,
            min_length: None,
            max_length: None,
        }
    }

    /// Begins a parser of the encoding whose options are set one at a time.
    pub const fn builder(encoding: Encoding) -> BytesParserBuilder {
        BytesParserBuilder {
            parser: Self::new(encoding),
        }
    }

    /// Reads the text to its octets, and refuses one whose octets the options leave out.
    ///
    /// A text is anything that gives its bytes, as [`Encoding::parse`] says.
    ///
    /// # Errors
    ///
    /// The text holds a number of octets that the options refuse, or it is not of the encoding.
    /// The options are judged first.
    pub fn parse<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Vec<u8>, BytesError> {
        let text = text.as_ref();
        let count = octets_of(self.encoding, text.len(), tail(text));
        self.judge(count)?;
        let mut octets = Filled::default();
        read(self.encoding, text, count, &mut octets).map_err(syntax)?;
        Ok(octets.finish())
    }

    /// Whether the text is one that [`parse`](Self::parse) reads. It makes no octets.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        let text = text.as_ref();
        let count = octets_of(self.encoding, text.len(), tail(text));
        self.judge(count)
            .is_ok_and(|()| read(self.encoding, text, count, &mut ()).is_ok())
    }

    /// The option that these octets break, if any: the first of `min_length`, `max_length` and
    /// `length`.
    #[must_use]
    pub fn violation(&self, octets: &[u8]) -> Option<Constraint> {
        match self.judge(octets.len()) {
            Err(BytesError::Constraint { constraint, .. }) => Some(constraint),
            _ => None,
        }
    }

    /// Judges a number of octets by the options. Every number is compared as a `u64`, which a
    /// `usize` and the limits both fit.
    fn judge(&self, count: usize) -> Result<(), BytesError> {
        let n = count as u64;
        let max = match (self.max_length, self.length) {
            (None, None) => Some(DEFAULT_MAX),
            (max, _) => max.map(|max| max as u64),
        };
        let constraint = if self.min_length.is_some_and(|min| n < min as u64) {
            Constraint::MinLength
        } else if max.is_some_and(|max| n > max) {
            Constraint::MaxLength
        } else if self.length.is_some_and(|length| n != length as u64) {
            Constraint::Length
        } else {
            return Ok(());
        };
        Err(BytesError::Constraint { constraint, count })
    }
}

impl BytesParserBuilder {
    /// Admits exactly this many octets.
    pub const fn length(mut self, octets: usize) -> Self {
        self.parser.length = Some(octets);
        self
    }

    /// Admits at least this many octets.
    pub const fn min_length(mut self, octets: usize) -> Self {
        self.parser.min_length = Some(octets);
        self
    }

    /// Admits at most this many octets.
    pub const fn max_length(mut self, octets: usize) -> Self {
        self.parser.max_length = Some(octets);
        self
    }

    /// Makes the parser.
    ///
    /// # Errors
    ///
    /// The options admit nothing, so they make no parser: an option above 128 MiB, a `min_length`
    /// above the `max_length` set or by default, or a `length` outside the two. The error says
    /// which, and names the first it finds.
    pub const fn build(self) -> Result<BytesParser, BuildError> {
        let BytesParser {
            length,
            min_length,
            max_length,
            ..
        } = self.parser;
        if above(length) {
            return Err(BuildError("length is above 128 MiB, which is 134217728"));
        }
        if above(min_length) {
            return Err(BuildError(
                "min_length is above 128 MiB, which is 134217728",
            ));
        }
        if above(max_length) {
            return Err(BuildError(
                "max_length is above 128 MiB, which is 134217728",
            ));
        }
        // Where `length` is set it is the one size, and `max_length` has no default.
        let max = match (max_length, length) {
            (None, None) => DEFAULT_MAX,
            (None, Some(_)) => UPPER_BOUND,
            (Some(max), _) => max as u64,
        };
        let min = match min_length {
            Some(min) => min as u64,
            None => 0,
        };
        if min > max {
            return Err(BuildError("min_length is above max_length"));
        }
        if let Some(length) = length {
            if (length as u64) < min {
                return Err(BuildError("length is below min_length"));
            }
            if (length as u64) > max {
                return Err(BuildError("length is above max_length"));
            }
        }
        Ok(self.parser)
    }
}

const fn above(option: Option<usize>) -> bool {
    match option {
        Some(octets) => octets as u64 > UPPER_BOUND,
        None => false,
    }
}

/// The last bytes of a text that its size is judged by: the `=` that end it, which are six at most
/// that count.
fn tail(text: &[u8]) -> &[u8] {
    &text[text.len().saturating_sub(PADDING_READ)..]
}

/// The most bytes at the end of a text that `octets_of` reads.
const PADDING_READ: usize = 6;

/// The number of octets that a text of this size holds if it is of the encoding: its bytes less
/// the `=` that end it, in characters of 6, 6, 5 and 4 bits, to the whole octet. It is given the
/// size and the last bytes of the text, and no more, so that a text of any size costs the same.
fn octets_of(encoding: Encoding, size: usize, tail: &[u8]) -> usize {
    assert!(
        tail.len() <= PADDING_READ,
        "the size of a text is judged by its last {PADDING_READ} bytes at most"
    );
    let (bits, padding) = match encoding {
        Encoding::Base64 | Encoding::Base64Url => (6, 2),
        Encoding::Base32 => (5, 6),
        Encoding::Base16 => (4, 0),
    };
    let padded = tail
        .iter()
        .rev()
        .take(padding)
        .take_while(|&&byte| byte == b'=')
        .count();
    let characters = size - padded;
    // The same as `characters * bits / 8`, which could overflow a `usize` where this cannot.
    characters / 8 * bits + characters % 8 * bits / 8
}

fn syntax((reason, index): crate::read::Fault) -> BytesError {
    BytesError::Syntax { reason, index }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The size of a text is judged from its length and its last bytes, so that a text of any
    /// length is counted at once: the text itself is not given, and a length no memory holds is
    /// counted without overflow.
    #[test]
    fn the_size_is_judged_from_the_length_and_the_last_bytes_alone() {
        for (encoding, bits, most) in [
            (Encoding::Base64, 6, 2),
            (Encoding::Base64Url, 6, 2),
            (Encoding::Base32, 5, 6),
            (Encoding::Base16, 4, 0),
        ] {
            for size in [6, 7, 8, 1 << 40, usize::MAX] {
                for padding in 0..=6 {
                    let tail = [b'='; 6];
                    let tail = &tail[..padding];
                    let padded = padding.min(most);
                    let expected = (size - padded) as u128 * bits / 8;
                    assert_eq!(octets_of(encoding, size, tail) as u128, expected);
                }
            }
        }
    }

    #[test]
    #[should_panic(expected = "judged by its last 6 bytes at most")]
    fn more_than_the_last_bytes_are_refused() {
        octets_of(Encoding::Base32, 7, b"=======");
    }
}
