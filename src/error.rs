use core::error::Error;
use core::fmt;

/// Why a text is refused as no text of the encoding.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
///
/// A reason and its index name the same place in every port of the project. Here the index counts
/// bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The text is not a whole number of the encoding's quanta, counted in characters. The
    /// refusal has no index.
    Length,
    /// A character outside the alphabet where one of it belongs. A `=` is outside it too, where
    /// no padding can be.
    Character,
    /// Padding that cannot end the text.
    Padding,
    /// A character after the padding. Base64 and base64url give it, and base32 and base16 do not.
    Trailing,
}

/// The option that a number of octets breaks.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// Fewer octets than `min_length`.
    MinLength,
    /// More octets than `max_length`, which is 16 MiB where it is not set.
    MaxLength,
    /// Not the `length`.
    Length,
}

/// A text refused, or a number of octets that a parser's options refuse.
///
/// A refusal holds nothing of the text, so it is safe to log.
///
/// Both variants are `#[non_exhaustive]`, so that a member can be added to either, and a program
/// cannot make one:
///
/// ```compile_fail,E0639
/// use ltr8_bytes::{BytesParserError, Reason};
/// let _ = BytesParserError::Syntax { reason: Reason::Length, index: None };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_bytes::{BytesParserError, Constraint};
/// let _ = BytesParserError::Constraint { constraint: Constraint::Length, count: 0, bound: None };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BytesParserError {
    /// The text is not of the encoding.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of what was read, which stands before a character. It
        /// is `None` for a refusal of length.
        index: Option<usize>,
    },
    /// The text holds a number of octets that the parser's options refuse.
    #[non_exhaustive]
    Constraint {
        /// The option that is broken: the first of `MinLength`, `MaxLength` and `Length` that is.
        constraint: Constraint,
        /// The number of octets, counted from the size of the text and, where the size does not
        /// settle the options, its code points: what the options judge before any character is
        /// read.
        count: usize,
        /// The figure the number of octets was held to: `min_length`, `max_length` or `length`.
        /// It is the option's figure, and nothing of the text.
        bound: Option<usize>,
    },
}

impl fmt::Display for BytesParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => match (reason, index) {
                (Reason::Length, _) => f.write_str("the text is not a whole number of quanta"),
                (Reason::Character, Some(at)) => {
                    write!(f, "no character of the alphabet at byte {at}")
                }
                (Reason::Padding, Some(at)) => write!(f, "padding cannot be at byte {at}"),
                (Reason::Trailing, Some(at)) => {
                    write!(f, "a character after the padding at byte {at}")
                }
                (_, None) => f.write_str("the text is not of the encoding"),
            },
            Self::Constraint {
                constraint, count, ..
            } => match constraint {
                Constraint::MinLength => write!(f, "{count} octets are fewer than min_length"),
                Constraint::MaxLength => write!(f, "{count} octets are more than max_length"),
                Constraint::Length => write!(f, "{count} octets are not the length"),
            },
        }
    }
}

impl Error for BytesParserError {}

/// Options that make no parser. Its message says why.
///
/// Its field is private, so that a program cannot make one, and a reason can be added:
///
/// ```compile_fail,E0423
/// let _ = ltr8_bytes::BuildError("no reason");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
