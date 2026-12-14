use alloc::vec::Vec;

use crate::Encoding;
use crate::error::{BuildError, BytesError, Constraint};
use crate::read::read;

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
        let count = self.judge(octets_of(self.encoding, text))?;
        let mut octets = Vec::new();
        read(self.encoding, text, count, &mut octets).map_err(syntax)?;
        Ok(octets)
    }

    /// Whether the text is one that [`parse`](Self::parse) reads. It makes no octets.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        let text = text.as_ref();
        self.judge(octets_of(self.encoding, text))
            .is_ok_and(|count| read(self.encoding, text, count, &mut ()).is_ok())
    }

    /// The option that these octets break, if any: the first of `min_length`, `max_length` and
    /// `length`.
    #[must_use]
    pub fn violation(&self, octets: &[u8]) -> Option<Constraint> {
        self.judge(octets.len() as u128)
            .err()
            .map(|refusal| match refusal {
                BytesError::Constraint { constraint, .. } => constraint,
                _ => unreachable!("only an option refuses a number"),
            })
    }

    /// Judges a number of octets by the options. It is as large as the size of the text can make
    /// it, so a number is judged as a `u128`.
    fn judge(&self, count: u128) -> Result<usize, BytesError> {
        let broken = |option: Option<usize>, refuses: fn(u128, u128) -> bool| {
            option.is_some_and(|limit| refuses(count, limit as u128))
        };
        let max = match (self.max_length, self.length) {
            (None, None) => Some(DEFAULT_MAX as usize),
            (max, _) => max,
        };
        let constraint = if broken(self.min_length, |n, min| n < min) {
            Constraint::MinLength
        } else if broken(max, |n, max| n > max) {
            Constraint::MaxLength
        } else if broken(self.length, |n, length| n != length) {
            Constraint::Length
        } else {
            // Within a limit that fits a `usize`, or no limit: a count past every limit that a
            // `usize` can hold is saturated, and only a parser with a `length` reaches here.
            return Ok(usize::try_from(count).unwrap_or(usize::MAX));
        };
        Err(BytesError::Constraint {
            constraint,
            count: usize::try_from(count).unwrap_or(usize::MAX),
        })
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

/// The number of octets that a text of this size holds if it is of the encoding: its bytes less
/// the `=` that end it, in characters of 6, 6, 5 and 4 bits, to the whole octet.
fn octets_of(encoding: Encoding, text: &[u8]) -> u128 {
    let (bits, padding) = match encoding {
        Encoding::Base64 | Encoding::Base64Url => (6, 2),
        Encoding::Base32 => (5, 6),
        Encoding::Base16 => (4, 0),
    };
    let padded = text
        .iter()
        .rev()
        .take(padding)
        .take_while(|&&byte| byte == b'=')
        .count();
    (text.len() - padded) as u128 * bits / 8
}

fn syntax((reason, index): crate::read::Fault) -> BytesError {
    BytesError::Syntax { reason, index }
}
