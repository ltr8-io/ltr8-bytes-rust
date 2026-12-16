//! Reads and writes the base encodings of RFC 4648: base64, base64url, base32 and base16.
//!
//! - [`Encoding`] is one of the four, and reads and writes: [`Encoding::parse`],
//!   [`Encoding::is_valid`] and [`Encoding::text`].
//! - [`BytesParser`] reads one encoding and limits the octets a text may hold.
//! - [`BytesParserError`] says why a text is refused, and where.
//!
//! The octets are a `Vec<u8>` and a `&[u8]`, and the text is anything that gives its bytes. The
//! library reads and writes each encoding itself. Its one dependency is ltr8-unicode-units, which
//! counts code points; it needs `alloc`, through that crate as well.
//!
//! ```
//! use ltr8_bytes::Encoding;
//!
//! let octets = Encoding::Base64.parse("Zm9vYg==")?;
//! assert_eq!(octets, b"foob");
//! assert_eq!(Encoding::Base32.text(&octets), "MZXW6YQ=");
//! assert_eq!(Encoding::Base16.text(&octets), "666f6f62");
//! # Ok::<(), ltr8_bytes::BytesParserError>(())
//! ```

#![no_std]

extern crate alloc;

// The tests count with a thread-local, which the standard library has.
#[cfg(test)]
extern crate std;

mod encoding;
mod error;
mod parser;
mod read;
mod write;

pub use encoding::Encoding;
pub use error::{BuildError, BytesParserError, Constraint, Reason};
pub use parser::{BytesParser, BytesParserBuilder};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
