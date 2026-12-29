use alloc::vec::Vec;

use crate::Encoding;
use crate::error::{BuildError, BytesParserError, Constraint};
use crate::read::{Filled, Out, Points, read};
use crate::sink::Sink;
use crate::write::write;

/// 16 MiB, the most octets that a format admits where no option says otherwise.
const DEFAULT_MAX: u64 = 16 * 1024 * 1024;
/// 128 MiB, the most that any option may be, and the most octets where `length` alone is set.
const UPPER_BOUND: u64 = 128 * 1024 * 1024;

/// Reads and writes the octets of one encoding, under options that limit how many there are.
///
/// [`STANDARD`](Self::STANDARD) is base64 with no option set, [`new`](Self::new) the format of an
/// encoding with none, and [`builder`](Self::builder) makes one with options.
///
/// The options of length are the library's and no standard's, and RFC 4648 bounds no text. Each
/// is a whole number of octets, from 0 to 128 MiB, which is 134,217,728:
///
/// | Option | Admits | Where it is not set |
/// |---|---|---|
/// | `min_length` | at least this many octets | any number |
/// | `max_length` | at most this many | 16 MiB, which is 16,777,216, or 128 MiB where `length` is set |
/// | `length` | exactly this many | any number |
/// | `allow_missing_padding` | in base64 and base64url, a last quantum whose padding is absent or short | off |
///
/// The options of length are judged before any character is judged, from the size of the text:
/// its code points, each maximal subpart of ill-formed UTF-8 one, less the `=` that end it, up to
/// two in base64 and base64url, six in base32 and none in base16, that many characters of 6, 6, 5
/// and 4 bits to the whole octet. For a text of the encoding that is the number of octets read. For
/// any other it decides alone whether the options or the form refuse it. A text that is of the
/// encoding is ASCII, so its bytes are its code points, and a read counts the code points only of
/// a text it refuses. Where the number breaks more than one option, the first of `min_length`,
/// `max_length` and `length` is named.
///
/// A `max_length` of 0 admits the empty text. A `length` needs no `max_length` beside it, so a
/// `length` of 20 MiB makes a format, and a `min_length` of 20 MiB makes one only with a
/// `max_length` of as much.
///
/// Under `allow_missing_padding` a text of base64 or base64url is read as the text that `=` added
/// at its end makes a whole number of quanta, as RFC 9651 reads a Byte Sequence: `TQ` and `TQ=` as
/// `TQ==`, `TWE` as `TWE=`. A text of 4n + 1 characters that does not end in `=` is still refused
/// for [`Reason::Length`](crate::Reason::Length), and every other fault at its place. A write pads
/// always.
///
/// A write is held to the options of length as a read is: octets that the read of their text would
/// refuse for their number are refused, and nothing is written.
///
/// Two formats are equal when they hold the same encoding and the same options in force: a
/// `max_length` given as 16 MiB makes a format equal to one given none.
///
/// ```
/// use ltr8_bytes::{BytesFormat, Encoding};
///
/// // Exactly 16 octets, and no more, a key's.
/// let key = BytesFormat::builder().encoding(Encoding::Base64Url).length(16).build()?;
/// assert!(key.read("AAECAwQFBgcICQoLDA0ODw==").is_ok());
/// assert!(key.read("AAECAwQFBgcICQoLDA0=").is_err());
/// # Ok::<(), ltr8_bytes::BuildError>(())
/// ```
///
/// Its fields are private, so that a format is made by `build` alone, which judges its options:
///
/// ```compile_fail,E0451
/// use ltr8_bytes::{BytesFormat, Encoding};
/// let _ = BytesFormat {
///     encoding: Encoding::Base64,
///     length: None,
///     min_length: 9,
///     max_length: 1,
///     allow_missing_padding: false,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BytesFormat {
    encoding: Encoding,
    length: Option<u64>,
    min_length: u64,
    max_length: u64,
    allow_missing_padding: bool,
}

/// The options of a [`BytesFormat`], set one at a time, from [`BytesFormat::builder`]. A setter
/// that is called twice keeps the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct BytesFormatBuilder {
    encoding: Encoding,
    length: Option<u64>,
    min_length: Option<u64>,
    max_length: Option<u64>,
    allow_missing_padding: bool,
}

impl BytesFormat {
    /// Base64 with no option set.
    pub const STANDARD: Self = Self::new(Encoding::Base64);

    /// The format of an encoding with no option set.
    pub const fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            length: None,
            min_length: 0,
            max_length: DEFAULT_MAX,
            allow_missing_padding: false,
        }
    }

    /// Begins a format whose options are set one at a time: base64, until an encoding is given.
    pub const fn builder() -> BytesFormatBuilder {
        BytesFormatBuilder {
            encoding: Encoding::Base64,
            length: None,
            min_length: None,
            max_length: None,
            allow_missing_padding: false,
        }
    }

    /// The encoding the format reads and writes.
    #[must_use]
    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The exact number of octets the format admits, where one is set.
    #[must_use]
    pub const fn length(&self) -> Option<u64> {
        self.length
    }

    /// The fewest octets the format admits: 0 where `min_length` is not set.
    #[must_use]
    pub const fn min_length(&self) -> u64 {
        self.min_length
    }

    /// The most octets the format admits: what `max_length` was given, else 16 MiB, or 128 MiB
    /// where `length` is set.
    #[must_use]
    pub const fn max_length(&self) -> u64 {
        self.max_length
    }

    /// Whether a last quantum of base64 or base64url may be short of its padding.
    #[must_use]
    pub const fn allow_missing_padding(&self) -> bool {
        self.allow_missing_padding
    }

    /// Reads the text to its octets.
    ///
    /// A text is anything that gives its bytes, a `str` or bytes that may be no UTF-8, and an index
    /// counts bytes from its start; a range of a larger text is a slice of it. The empty text is no
    /// octets. Bits in the last character past the last octet need not be zero: `TR==` reads as the
    /// octet `TQ==` names.
    ///
    /// It makes the octets' buffer, of the number the text's size holds, before it scans the text,
    /// so that one pass reads it; a text that the options admit and the scan refuses frees the
    /// buffer it made. That is one allocation, of at most three quarters of the text's bytes in
    /// base64 and base64url, five eighths in base32 and half in base16.
    ///
    /// # Errors
    ///
    /// The text holds a number of octets that the options refuse, which is judged first, or it is
    /// not of the encoding.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Vec<u8>, BytesParserError> {
        let mut octets = Vec::new();
        self.read_into(&mut octets, text)?;
        Ok(octets)
    }

    /// The octets of the text, or `None` where [`read`](Self::read) refuses it. It makes no error,
    /// and counts no code points, since it answers no reason and states no number. Like `read`, it
    /// makes the octets' buffer before it scans, and frees it where the scan refuses the text.
    #[must_use]
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<Vec<u8>> {
        let mut octets = Vec::new();
        self.try_read_into(&mut octets, text).then_some(octets)
    }

    /// Reads the text and appends its octets to `octets`, which a caller may have made room in.
    /// A text that is refused appends nothing.
    ///
    /// It grows `octets` by the number the text's size holds before it scans, as `read` makes its
    /// buffer, and cuts it back to its length before where the scan refuses the text, keeping the
    /// room it made.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_into<T: AsRef<[u8]> + ?Sized>(
        &self,
        octets: &mut Vec<u8>,
        text: &T,
    ) -> Result<(), BytesParserError> {
        let start = octets.len();
        let mut filled = Filled::onto(octets);
        let read = self.judged(text.as_ref(), &mut filled);
        filled.finish();
        if read.is_err() {
            octets.truncate(start);
        }
        read
    }

    /// As [`read_into`](Self::read_into), and `false` in place of an error. It counts no code
    /// points.
    #[must_use]
    pub fn try_read_into<T: AsRef<[u8]> + ?Sized>(&self, octets: &mut Vec<u8>, text: &T) -> bool {
        let start = octets.len();
        let mut filled = Filled::onto(octets);
        let read = self.quiet(text.as_ref(), &mut filled);
        filled.finish();
        if !read {
            octets.truncate(start);
        }
        read
    }

    /// The text as given, borrowed, where [`read`](Self::read) reads it. It makes no octets. A text
    /// of the encoding is ASCII, so it is a `str`.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, BytesParserError> {
        let text = text.as_ref();
        self.judged(text, &mut ())?;
        Ok(ascii(text))
    }

    /// As [`read_str`](Self::read_str), and `None` in place of an error. It counts no code points,
    /// and allocates nothing.
    #[must_use]
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.quiet(text, &mut ()).then(|| ascii(text))
    }

    /// Reads the text and hands its octets to `value`, whose answer it answers. `value` is called
    /// once, for a text that is read, and never for one refused. It allocates as `read` does.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn read_value<V, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
        value: impl FnOnce(Vec<u8>) -> V,
    ) -> Result<V, BytesParserError> {
        self.read(text).map(value)
    }

    /// As [`read_value`](Self::read_value), and `None` in place of an error. It counts no code
    /// points, and allocates as `try_read` does.
    pub fn try_read_value<V, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
        value: impl FnOnce(Vec<u8>) -> V,
    ) -> Option<V> {
        self.try_read(text).map(value)
    }

    /// Whether the text is one that [`read`](Self::read) reads. It makes no octets, allocates
    /// nothing, judges the options from the text's size alone, and counts no code points.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.quiet(text.as_ref(), &mut ())
    }

    /// Appends the text of the octets to `sink`: padded always, base32 in upper case and base16 in
    /// lower case, and the bits after the last octet zero. [`read`](Self::read) reads it back to
    /// the same octets. A range of octets is a slice of them.
    ///
    /// # Errors
    ///
    /// The number of octets is one that the options refuse. Nothing is appended.
    pub fn write<S: Sink>(&self, sink: &mut S, octets: &[u8]) -> Result<(), BytesParserError> {
        self.judge(octets.len())?;
        write(self.encoding, octets, sink);
        Ok(())
    }

    /// Appends `text` to `sink` as given, where [`read_str`](Self::read_str) reads it.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) of the text. Nothing is appended.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), BytesParserError> {
        self.judged(text.as_bytes(), &mut ())?;
        sink.append(text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes the octets: whether the options admit their number.
    #[must_use]
    pub fn is_writable(&self, octets: &[u8]) -> bool {
        self.judge(octets.len()).is_ok()
    }

    /// Whether [`write_str`](Self::write_str) writes the text.
    #[must_use]
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }

    /// Judges a text and reads it into `out`, with the error of the first rule it breaks. A text
    /// that the options admit at the octets its bytes would hold is read at once, and only one
    /// refused is counted, since a text beyond ASCII may hold fewer, which the options judge
    /// first. Any other is counted, so that the number of a refusal is exact. A text is counted
    /// once at most, by the read and the judging of its refusal together.
    fn judged<O: Out>(&self, text: &[u8], out: &mut O) -> Result<(), BytesParserError> {
        let tail = tail(text);
        let most = octets_of(self.encoding, text.len(), tail);
        let mut points = Points::of(text);
        if self.judge(most).is_ok() {
            let read = read(
                self.encoding,
                text,
                most,
                self.allow_missing_padding,
                &mut points,
                out,
            );
            return read.map_err(|fault| {
                let counted = points.count();
                match self.judge(octets_of(self.encoding, counted, tail)) {
                    Err(length) => length,
                    Ok(()) => syntax(fault),
                }
            });
        }
        let counted = points.count();
        let count = octets_of(self.encoding, counted, tail);
        self.judge(count)?;
        read(
            self.encoding,
            text,
            count,
            self.allow_missing_padding,
            &mut points,
            out,
        )
        .map_err(syntax)
    }

    /// Whether [`judged`](Self::judged) reads the text, with no count. A text that the options
    /// refuse at the octets its bytes would hold is either refused for them or beyond ASCII, and so
    /// refused either way; and a quiet read counts nothing in the read either (`Points::quiet`).
    fn quiet<O: Out>(&self, text: &[u8], out: &mut O) -> bool {
        let most = octets_of(self.encoding, text.len(), tail(text));
        self.judge(most).is_ok()
            && read(
                self.encoding,
                text,
                most,
                self.allow_missing_padding,
                &mut Points::quiet(text),
                out,
            )
            .is_ok()
    }

    /// Judges a number of octets by the options.
    fn judge(&self, count: usize) -> Result<(), BytesParserError> {
        let n = count as u64;
        let (constraint, bound) = if n < self.min_length {
            (Constraint::MinLength, self.min_length)
        } else if n > self.max_length {
            (Constraint::MaxLength, self.max_length)
        } else {
            match self.length {
                Some(length) if n != length => (Constraint::Length, length),
                _ => return Ok(()),
            }
        };
        Err(BytesParserError::Length {
            constraint,
            count: n,
            bound,
        })
    }
}

impl Default for BytesFormat {
    /// [`BytesFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl BytesFormatBuilder {
    /// The encoding read and written.
    pub const fn encoding(mut self, encoding: Encoding) -> Self {
        self.encoding = encoding;
        self
    }

    /// Admits exactly this many octets.
    pub const fn length(mut self, octets: u64) -> Self {
        self.length = Some(octets);
        self
    }

    /// Admits at least this many octets.
    pub const fn min_length(mut self, octets: u64) -> Self {
        self.min_length = Some(octets);
        self
    }

    /// Admits at most this many octets.
    pub const fn max_length(mut self, octets: u64) -> Self {
        self.max_length = Some(octets);
        self
    }

    /// Reads a last quantum of base64 or base64url whose padding is absent or short, where `true`.
    /// A format of base32 or base16 is made with it only where it is `false`.
    pub const fn allow_missing_padding(mut self, allow: bool) -> Self {
        self.allow_missing_padding = allow;
        self
    }

    /// The format of these options.
    ///
    /// # Errors
    ///
    /// `allow_missing_padding` is set for base32 or base16; an option is above 128 MiB; or the
    /// options together admit no number of octets.
    pub const fn build(self) -> Result<BytesFormat, BuildError> {
        let Self {
            encoding,
            length,
            min_length,
            max_length,
            allow_missing_padding,
        } = self;
        if allow_missing_padding {
            match encoding {
                Encoding::Base64 | Encoding::Base64Url => {}
                Encoding::Base32 => {
                    return Err(BuildError(
                        "allow_missing_padding is an option of base64 and base64url, and base32 \
                         does not take it",
                    ));
                }
                Encoding::Base16 => {
                    return Err(BuildError(
                        "allow_missing_padding is an option of base64 and base64url, and base16 \
                         does not take it",
                    ));
                }
            }
        }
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
        // Where `length` is set it is the one size, and the most is the upper bound.
        let max = match (max_length, length) {
            (Some(max), _) => max,
            (None, None) => DEFAULT_MAX,
            (None, Some(_)) => UPPER_BOUND,
        };
        let min = match min_length {
            Some(min) => min,
            None => 0,
        };
        if min > max {
            return Err(BuildError("min_length is above max_length"));
        }
        if let Some(length) = length {
            if length < min {
                return Err(BuildError("length is below min_length"));
            }
            if length > max {
                return Err(BuildError("length is above max_length"));
            }
        }
        Ok(BytesFormat {
            encoding,
            length,
            min_length: min,
            max_length: max,
            allow_missing_padding,
        })
    }
}

const fn above(option: Option<u64>) -> bool {
    match option {
        Some(octets) => octets > UPPER_BOUND,
        None => false,
    }
}

/// A text the format read, which is ASCII.
fn ascii(text: &[u8]) -> &str {
    core::str::from_utf8(text).expect("a text of the encoding is ASCII")
}

/// The last bytes of a text, from which its padding is judged.
fn tail(text: &[u8]) -> &[u8] {
    &text[text.len().saturating_sub(PADDING_READ)..]
}

/// The most `=` that end a text of any encoding, which is base32's.
const PADDING_READ: usize = 6;

/// The octets that a text of `size` characters holds, of which `tail` is the end: the characters
/// less the `=` that end it, up to two in base64 and base64url, six in base32 and none in base16,
/// of 6, 6, 5 and 4 bits each, to the whole octet.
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

/// The `=` that end the text, as many as the encoding's padding can be.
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
    use alloc::string::String;

    use ltr8_unicode_units::code_point_length;

    use super::*;
    use crate::error::Reason;
    use crate::read::counted;

    /// The number of octets is that of the characters less the padding, of every size a `usize`
    /// holds, with no overflow.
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

    /// Every read gives the answer of counting the code points first and judging the options by
    /// them, then reading: over texts of every width of UTF-8 and of ill-formed subparts, of every
    /// encoding, with and without missing padding, under options of every kind.
    #[test]
    fn a_text_is_judged_as_if_its_code_points_were_counted_first() {
        let pieces: [&[u8]; 9] = [
            b"A",
            b"Q",
            "\u{e9}".as_bytes(),
            "\u{20ac}".as_bytes(),
            "\u{1F600}".as_bytes(),
            b"\x80",
            b"\xE2\x82",
            b"=",
            b"\xED\xA0\x80",
        ];
        let mut texts: Vec<Vec<u8>> = Vec::new();
        for i in 0..600usize {
            let mut text = Vec::new();
            for j in 0..i % 37 {
                let piece = pieces[(i * 7 + j * j + j / 3) % pieces.len()];
                // Mostly ASCII of the alphabet, so that some texts are read.
                text.extend_from_slice(if (i + j) % 5 == 0 { piece } else { b"A" });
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
            for missing in [false, true] {
                for (min, max, length) in limits {
                    let mut builder = BytesFormat::builder()
                        .encoding(encoding)
                        .allow_missing_padding(missing);
                    if let Some(min) = min {
                        builder = builder.min_length(min);
                    }
                    if let Some(max) = max {
                        builder = builder.max_length(max);
                    }
                    if let Some(length) = length {
                        builder = builder.length(length);
                    }
                    let Ok(format) = builder.build() else {
                        continue;
                    };
                    for text in &texts {
                        let exact = octets_of(encoding, code_point_length(text), tail(text));
                        let want = format.judge(exact).and_then(|()| {
                            let mut points = Points::of(text);
                            read(encoding, text, text.len(), missing, &mut points, &mut ())
                                .map_err(syntax)
                        });
                        assert_eq!(format.judged(text, &mut ()), want, "{text:?}");
                        assert_eq!(format.quiet(text, &mut ()), want.is_ok(), "{text:?}");
                    }
                }
            }
        }
    }

    /// A text that is accepted is not counted, by any read, and a text that is refused is counted
    /// once by a read that makes an error, and by no other. The count is held by a counter of the
    /// thread.
    #[test]
    fn an_accepted_text_is_not_counted_and_a_refused_one_by_a_read_that_makes_an_error_alone() {
        let small = |encoding| {
            BytesFormat::builder()
                .encoding(encoding)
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
            for format in [BytesFormat::new(encoding), small(encoding)] {
                assert_eq!(counted::during(|| format.is_valid(accepted)), (true, 0));
                assert_eq!(counted::during(|| format.read(accepted).is_ok()), (true, 0));
                assert_eq!(
                    counted::during(|| format.read_str(accepted).is_ok()),
                    (true, 0)
                );
            }
        }
        // And under an option of the fewest octets, which the text's bytes alone would settle.
        let least = BytesFormat::builder().min_length(3).build().unwrap();
        assert_eq!(counted::during(|| least.read("QUJD").is_ok()), (true, 0));
        // A refused text is counted once by a read that makes an error, to tell a length from a
        // fault and to state the number of a limit, and by no quiet read, which refuses it either
        // way: a fault in a text of whole size, a size that is no whole number of quanta, a text
        // beyond ASCII, and under missing padding.
        let missing = BytesFormat::builder()
            .allow_missing_padding(true)
            .build()
            .unwrap();
        // The most octets of its bytes are past the bound, and those of its code points are not.
        let beyond = BytesFormat::builder().max_length(6).build().unwrap();
        for (format, text) in [
            (BytesFormat::STANDARD, "QU$D"),
            (BytesFormat::STANDARD, "QUJ"),
            (BytesFormat::STANDARD, "QUJDQUJD\u{e9}"),
            (BytesFormat::STANDARD, "QUJDQUJ\u{e9}"),
            (beyond, "QUJDQU\u{e9}\u{e9}"),
            (missing, "Q$A"),
            (missing, "QUJDQ"),
            (missing, "QUJD\u{e9}A"),
            (missing, "QU$D"),
        ] {
            assert_eq!(
                counted::during(|| format.read(text).is_ok()),
                (false, 1),
                "{text:?}"
            );
            let mut octets = Vec::new();
            assert_eq!(
                counted::during(|| format.read_into(&mut octets, text).is_ok()),
                (false, 1)
            );
            assert_eq!(
                counted::during(|| format.read_str(text).is_ok()),
                (false, 1)
            );
            assert_eq!(
                counted::during(|| format.write_str(&mut String::new(), text).is_ok()),
                (false, 1)
            );
            assert_eq!(counted::during(|| format.is_valid(text)), (false, 0));
            assert_eq!(counted::during(|| format.try_read(text)), (None, 0));
            assert_eq!(
                counted::during(|| format.try_read_into(&mut octets, text)),
                (false, 0)
            );
            assert_eq!(counted::during(|| format.try_read_str(text)), (None, 0));
            assert_eq!(
                counted::during(|| format.try_read_value(text, |octets| octets.len())),
                (None, 0)
            );
            assert_eq!(counted::during(|| format.is_writable_str(text)), (false, 0));
        }
        // A text past a limit is refused by a quiet read unread, and counted by `read`.
        for (encoding, over) in [
            (Encoding::Base64, "QUJDQUJD"),
            (Encoding::Base32, "MFRGGZDFMFRGGZDF"),
            (Encoding::Base16, "41424344"),
        ] {
            let format = small(encoding);
            assert_eq!(
                counted::during(|| format.is_valid(over)),
                (false, 0),
                "{encoding:?}"
            );
            assert_eq!(
                counted::during(|| format.try_read(over)),
                (None, 0),
                "{encoding:?}"
            );
            let (refused, counts) = counted::during(|| format.read(over));
            assert!(
                matches!(refused, Err(BytesParserError::Length { .. })),
                "{encoding:?}"
            );
            assert_eq!(counts, 1, "{encoding:?}");
        }
    }

    /// The verdicts are those of counting first, over texts of every width of UTF-8 and of
    /// ill-formed subparts: a text is refused for its length where its code points are no whole
    /// number of quanta, whatever else is wrong with it, and under missing padding where they are
    /// 4n + 1 and the text does not end in `=`.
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
        for (encoding, missing) in [
            (Encoding::Base64, false),
            (Encoding::Base64Url, false),
            (Encoding::Base32, false),
            (Encoding::Base16, false),
            (Encoding::Base64, true),
            (Encoding::Base64Url, true),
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
                let code_points = code_point_length(&text);
                let length = if missing {
                    code_points % 4 == 1 && text.last() != Some(&b'=')
                } else {
                    code_points % quantum != 0
                };
                let mut points = Points::of(&text);
                let got = read(encoding, &text, text.len(), missing, &mut points, &mut ()).err();
                if length {
                    assert_eq!(got, Some((Reason::Length, None)), "{encoding:?}, {text:?}");
                } else if let Some((reason, index)) = got {
                    assert_ne!(reason, Reason::Length, "{encoding:?}, {text:?}");
                    // No fault is past the text, at a `=` that missing padding adds.
                    assert!(index.is_some_and(|at| at < text.len()), "{text:?}");
                }
            }
        }
    }

    /// A refused read appends nothing to the caller's octets, and an accepted one appends its
    /// octets after them, in the room the caller made.
    #[test]
    fn a_read_into_octets_appends_or_leaves_them() {
        let format = BytesFormat::STANDARD;
        let mut octets = Vec::with_capacity(64);
        octets.extend_from_slice(b"ab");
        let room = octets.as_ptr();
        format.read_into(&mut octets, "Zm9vYg==").unwrap();
        assert_eq!(octets, b"abfoob");
        assert_eq!(octets.as_ptr(), room);
        assert!(format.read_into(&mut octets, "Zm9v$g==").is_err());
        assert!(!format.try_read_into(&mut octets, "Zm9vYg="));
        assert_eq!(octets, b"abfoob");
        assert!(format.try_read_into(&mut octets, "YQ=="));
        assert_eq!(octets, b"abfooba");
        let mut empty = Vec::new();
        format.read_into(&mut empty, "").unwrap();
        assert!(empty.is_empty());
        // Onto a `Vec` with no room, which the read fills with a buffer of its own, a text refused
        // after octets were read leaves it empty.
        let mut empty = Vec::new();
        assert_eq!(
            format.read_into(&mut empty, "Zm9v$g=="),
            Err(BytesParserError::Syntax {
                reason: Reason::Character,
                index: Some(4)
            })
        );
        assert!(empty.is_empty());
        let mut empty = Vec::new();
        assert!(!format.try_read_into(&mut empty, "Zm9v$g=="));
        assert!(empty.is_empty());
    }
}
