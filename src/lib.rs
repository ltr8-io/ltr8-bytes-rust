//! Reads and writes the base encodings of RFC 4648: base64, base64url, base32 and base16.
//!
//! - [`Encoding`] is one of the four.
//! - [`BytesFormat`] reads and writes one encoding, and limits the octets a text may hold:
//!   [`BytesFormat::read`], [`BytesFormat::is_valid`] and [`BytesFormat::write`], into a
//!   [`Sink`], a `String` or a `Vec<u8>`.
//! - [`BytesParserError`] says why a text or a write is refused, and where.
//!
//! The octets are a `Vec<u8>` and a `&[u8]`, and the text is anything that gives its bytes. The
//! library reads and writes each encoding itself. Its one dependency is ltr8-unicode-units, which
//! counts code points; it needs `alloc`, through that crate as well.
//!
//! ```
//! use ltr8_bytes::{BytesFormat, Encoding};
//!
//! let octets = BytesFormat::STANDARD.read("Zm9vYg==")?;
//! assert_eq!(octets, b"foob");
//! let mut text = String::new();
//! BytesFormat::new(Encoding::Base32).write(&mut text, &octets)?;
//! assert_eq!(text, "MZXW6YQ=");
//! let mut octets_of_text = Vec::new();
//! BytesFormat::new(Encoding::Base16).write(&mut octets_of_text, &octets)?;
//! assert_eq!(octets_of_text, b"666f6f62");
//! # Ok::<(), ltr8_bytes::BytesParserError>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

// The tests count with a thread-local, which the standard library has.
#[cfg(test)]
extern crate std;

mod encoding;
mod error;
mod format;
mod read;
mod sink;
mod write;

pub use encoding::Encoding;
pub use error::{BuildError, BytesParserError, Constraint, Reason};
pub use format::{BytesFormat, BytesFormatBuilder};
pub use sink::Sink;

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
