use alloc::vec::Vec;

use crate::Encoding;
use crate::error::{BuildError, BytesParserError, Constraint};
use crate::read::{Filled, code_points, read};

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
/// They are judged before any character is judged, from the size of the text: its code points, each
/// maximal subpart of ill-formed UTF-8 one, less the `=` that end it, up to two in base64 and
/// base64url, six in base32 and none in base16, that many characters of 6, 6, 5 and 4 bits to the
/// whole octet. For a text of the encoding that is the number of octets read. For any other it
/// decides alone whether the options or the form refuse it. A text of n bytes holds n/4 code points
/// at least and n at most, so a text that the options admit at both is judged from its length and
/// its last bytes, and is not read for them. A text that an option refuses, or that falls between,
/// is counted once, which reads it, since the refusal states the number. The text of more than
/// 128 MiB of octets is refused by every parser. Where the number breaks more than one option, the
/// first of `min_length`, `max_length` and `length` is named.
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
    pub fn parse<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Vec<u8>, BytesParserError> {
        let text = text.as_ref();
        let count = self.judge_text(text)?;
        let mut octets = Filled::default();
        read(self.encoding, text, count, &mut octets).map_err(syntax)?;
        Ok(octets.finish())
    }

    /// Whether the text is one that [`parse`](Self::parse) reads. It makes no octets. A text that
    /// `read` accepts is ASCII, and its code points are its bytes, so the options are judged from
    /// the size alone and a text that they refuse is refused unread.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        let text = text.as_ref();
        let count = octets_of(self.encoding, text.len(), tail(text));
        self.judge(count).is_ok() && read(self.encoding, text, count, &mut ()).is_ok()
    }

    /// The option that these octets break, if any: the first of `min_length`, `max_length` and
    /// `length`.
    #[must_use]
    pub fn violation(&self, octets: &[u8]) -> Option<Constraint> {
        match self.judge(octets.len()) {
            Err(BytesParserError::Constraint { constraint, .. }) => Some(constraint),
            _ => None,
        }
    }

    /// Judges a text by the options and answers the octets that its code points stand for. A text
    /// that the options admit at both the fewest code points that its bytes hold and the most is
    /// not read, and the number answered is the greatest it can be: no text of the encoding has
    /// fewer.
    /// Any other is counted, so that the number of a refusal is exact.
    fn judge_text(&self, text: &[u8]) -> Result<usize, BytesParserError> {
        let tail = tail(text);
        let padded = padding(self.encoding, tail);
        let most = octets_of(self.encoding, text.len(), tail);
        let fewest = padded + (text.len() - padded).div_ceil(4);
        let least = octets_of(self.encoding, fewest, tail);
        if self.judge(least).is_ok() && self.judge(most).is_ok() {
            return Ok(most);
        }
        let count = octets_of(self.encoding, code_points(text), tail);
        self.judge(count)?;
        Ok(count)
    }

    /// Judges a number of octets by the options. Every number is compared as a `u64`, which a
    /// `usize` and the limits both fit.
    fn judge(&self, count: usize) -> Result<(), BytesParserError> {
        let n = count as u64;
        let max = match (self.max_length, self.length) {
            (None, None) => Some(DEFAULT_MAX),
            (max, _) => max.map(|max| max as u64),
        };
        let (constraint, bound) = if self.min_length.is_some_and(|min| n < min as u64) {
            (Constraint::MinLength, self.min_length)
        } else if max.is_some_and(|max| n > max) {
            (Constraint::MaxLength, max.map(|max| max as usize))
        } else if self.length.is_some_and(|length| n != length as u64) {
            (Constraint::Length, self.length)
        } else {
            return Ok(());
        };
        Err(BytesParserError::Constraint {
            constraint,
            count,
            bound,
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

/// The last bytes of a text that its size is judged by: the `=` that end it, which are six at most
/// that count.
fn tail(text: &[u8]) -> &[u8] {
    &text[text.len().saturating_sub(PADDING_READ)..]
}

/// The most bytes at the end of a text that `octets_of` reads.
const PADDING_READ: usize = 6;

/// The number of octets that a text of this many code points holds if it is of the encoding: them
/// less the `=` that end it, in characters of 6, 6, 5 and 4 bits, to the whole octet. It is given
/// the size and the last bytes of the text, and no more, so that a text of any size costs the same.
fn octets_of(encoding: Encoding, size: usize, tail: &[u8]) -> usize {
    let bits = match encoding {
        Encoding::Base64 | Encoding::Base64Url => 6,
        Encoding::Base32 => 5,
        Encoding::Base16 => 4,
    };
    let characters = size - padding(encoding, tail);
    // The same as `characters * bits / 8`, which could overflow a `usize` where this cannot.
    characters / 8 * bits + characters % 8 * bits / 8
}

/// The `=` that end a text, no more than the encoding's padding may be, from its last bytes. Each
/// is a code point of its own, whatever the bytes before it.
fn padding(encoding: Encoding, tail: &[u8]) -> usize {
    assert!(
        tail.len() <= PADDING_READ,
        "the size of a text is judged by its last {PADDING_READ} bytes at most"
    );
    let most = match encoding {
        Encoding::Base64 | Encoding::Base64Url => 2,
        Encoding::Base32 => 6,
        Encoding::Base16 => 0,
    };
    tail.iter()
        .rev()
        .take(most)
        .take_while(|&&byte| byte == b'=')
        .count()
}

fn syntax((reason, index): crate::read::Fault) -> BytesParserError {
    BytesParserError::Syntax { reason, index }
}

#[cfg(test)]
mod tests {
    use ltr8_unicode_units::code_point_length;

    use super::*;
    use crate::error::Reason;
    use crate::read::counted;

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

    /// The verdict of a text is the exact count's, and an exact number is stated where one refuses.
    /// A text that the options admit at the fewest and the most is not counted: the number it gets
    /// is the greatest its bytes can stand for.
    #[test]
    fn a_text_is_judged_as_its_code_points_are_and_counted_only_where_that_matters() {
        let pieces: [&[u8]; 8] = [
            b"A",
            "\u{e9}".as_bytes(),
            "\u{20ac}".as_bytes(),
            "\u{1F600}".as_bytes(),
            b"\x80",
            b"\xE2\x82",
            b"=",
            b"\xED\xA0\x80",
        ];
        let mut texts: Vec<Vec<u8>> = Vec::new();
        for i in 0..400usize {
            let mut text = Vec::new();
            for j in 0..i % 37 {
                text.extend_from_slice(pieces[(i * 7 + j * j + j / 3) % pieces.len()]);
            }
            text.extend(core::iter::repeat_n(b'=', i % 9));
            texts.push(text);
        }
        let limits = [
            (None, None, None),
            (None, Some(3), None),
            (Some(2), Some(3), None),
            (Some(1), Some(9), Some(4)),
            (None, None, Some(5)),
            (Some(3), None, Some(3)),
            (None, Some(0), Some(0)),
            (None, Some(1), None),
            (Some(4), Some(12), None),
        ];
        for &encoding in Encoding::ALL {
            for (min, max, length) in limits {
                let mut builder = BytesParser::builder(encoding);
                if let Some(min) = min {
                    builder = builder.min_length(min);
                }
                if let Some(max) = max {
                    builder = builder.max_length(max);
                }
                if let Some(length) = length {
                    builder = builder.length(length);
                }
                let Ok(parser) = builder.build() else {
                    continue;
                };
                for text in &texts {
                    let exact = octets_of(encoding, code_point_length(text), tail(text));
                    let most = octets_of(encoding, text.len(), tail(text));
                    match (parser.judge_text(text), parser.judge(exact)) {
                        (Ok(said), Ok(())) => assert!(said == exact || said == most, "{text:?}"),
                        (Err(said), Err(want)) => assert_eq!(said, want, "{text:?}"),
                        (said, want) => panic!("{text:?}: {said:?}, wanted {want:?}"),
                    }
                }
            }
        }
        // Not counted: four characters of two bytes are 4 octets of base16 by their bytes, and 2
        // by their code points, and a maximum of 100 admits both.
        let parser = BytesParser::new(Encoding::Base16);
        assert_eq!(
            parser.judge_text("\u{e9}\u{e9}\u{e9}\u{e9}".as_bytes()),
            Ok(4)
        );
        // Counted, since a maximum of 3 is between the two.
        let parser = BytesParser::builder(Encoding::Base16)
            .max_length(3)
            .build()
            .unwrap();
        assert_eq!(
            parser.judge_text("\u{e9}\u{e9}\u{e9}\u{e9}".as_bytes()),
            Ok(2)
        );
        assert_eq!(
            parser.judge_text("\u{e9}".repeat(8).as_bytes()),
            Err(BytesParserError::Constraint {
                constraint: Constraint::MaxLength,
                count: 4,
                bound: Some(3)
            })
        );
    }

    #[test]
    #[should_panic(expected = "judged by its last 6 bytes at most")]
    fn more_than_the_last_bytes_are_refused() {
        octets_of(Encoding::Base32, 7, b"=======");
    }

    /// A text that is accepted is not counted, by `parse` or by `is_valid`, and a text that is
    /// refused is counted once at most by each, and by `is_valid` never for a limit: it judges the
    /// options from the size alone. The count is held by a counter of the thread.
    #[test]
    fn an_accepted_text_is_not_counted_and_is_valid_counts_no_text_for_a_limit() {
        let small = |encoding| {
            BytesParser::builder(encoding)
                .max_length(3)
                .build()
                .unwrap()
        };
        for (encoding, accepted) in [
            (Encoding::Base64, "QUJD"),
            (Encoding::Base64Url, "QQ=="),
            (Encoding::Base32, "MFRGG==="),
            (Encoding::Base16, "414243"),
        ] {
            let parser = BytesParser::new(encoding);
            assert_eq!(counted::during(|| parser.is_valid(accepted)), (true, 0));
            assert_eq!(
                counted::during(|| parser.parse(accepted).is_ok()),
                (true, 0)
            );
        }
        // A fault in a text of whole size is counted once, to tell it from a length.
        let parser = BytesParser::new(Encoding::Base64);
        assert_eq!(counted::during(|| parser.is_valid("QU$D")), (false, 1));
        assert_eq!(
            counted::during(|| parser.is_valid("QUJDQUJD\u{e9}")),
            (false, 1)
        );
        // A size that is no whole number of quanta is counted, since it may be only a length.
        assert_eq!(counted::during(|| parser.is_valid("QUJ")), (false, 1));
        // A text past a limit is refused by `is_valid` unread, and counted once by `parse`.
        for (encoding, over) in [
            (Encoding::Base64, "QUJDQUJD"),
            (Encoding::Base32, "MFRGGZDFMFRGGZDF"),
            (Encoding::Base16, "41424344"),
        ] {
            let parser = small(encoding);
            assert_eq!(
                counted::during(|| parser.is_valid(over)),
                (false, 0),
                "{encoding:?}"
            );
            let (refused, counts) = counted::during(|| parser.parse(over));
            assert!(
                matches!(refused, Err(BytesParserError::Constraint { .. })),
                "{encoding:?}"
            );
            assert_eq!(counts, 1, "{encoding:?}");
        }
        // And a text of the encoding that a limit admits is judged from its size, uncounted.
        assert_eq!(
            counted::during(|| small(Encoding::Base64).parse("QUJD").is_ok()),
            (true, 0)
        );
    }

    /// The verdicts are those of counting first, over texts of every width of UTF-8 and of
    /// ill-formed subparts, under the options: a text is refused for its length where its code
    /// points are no whole number of quanta, whatever else is wrong with it.
    #[test]
    fn reading_before_counting_gives_the_verdict_of_counting_first() {
        let pieces: [&[u8]; 8] = [
            b"A",
            b"=",
            b"\xC3\xA9",
            b"\xE2\x82\xAC",
            b"\xF0\x9F\x98\x80",
            b"\xFF",
            b"\xE2\x82",
            b"Q",
        ];
        for encoding in [
            Encoding::Base64,
            Encoding::Base64Url,
            Encoding::Base32,
            Encoding::Base16,
        ] {
            let quantum = match encoding {
                Encoding::Base64 | Encoding::Base64Url => 4,
                Encoding::Base32 => 8,
                Encoding::Base16 => 2,
            };
            for i in 0..2000usize {
                let mut text = Vec::new();
                for j in 0..(i % 19) {
                    text.extend_from_slice(pieces[(i * 5 + j * j + j / 2) % pieces.len()]);
                }
                let mut counted_first = None;
                if code_point_length(&text) % quantum != 0 {
                    counted_first = Some((Reason::Length, None));
                }
                let got = read(encoding, &text, text.len(), &mut ()).err();
                if let Some(want) = counted_first {
                    assert_eq!(got, Some(want), "{encoding:?}, {text:?}");
                } else if let Some((reason, _)) = got {
                    assert_ne!(reason, Reason::Length, "{encoding:?}, {text:?}");
                }
            }
        }
    }
}
