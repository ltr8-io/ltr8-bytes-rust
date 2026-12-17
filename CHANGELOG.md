# Changelog

What each version of `ltr8-bytes` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## 1.0.0 - 2026-12-17

The first release. It reads and writes the base encodings of RFC 4648: base64, base64url, base32
and base16. The octets are a `Vec<u8>` answered and a `&[u8]` taken, and a text is a `str` or any
bytes. It needs `alloc` and not the standard library, and its one dependency is ltr8-unicode-units
1.0, which counts a text's code points, so a `no_std` program that uses it needs `alloc` through
that crate too.

- `Encoding` is one of `Base64`, `Base64Url`, `Base32` and `Base16`, and `Encoding::ALL` lists them.
  `parse` reads a text strictly, as section 3.3 requires, `is_valid` answers whether, and `text`
  writes octets padded.
- `BytesParser` holds a text to `min_length`, `max_length` and `length`, in octets counted from the
  text's code points before it is read, each maximal subpart of an ill-formed sequence of UTF-8
  one. A text of more than 16 MiB of octets is refused unless a parser raises that, to 128 MiB at
  most. The builder and `build` are `const`, so a parser with options can be a `static`. Options
  that admit nothing are a `BuildError`.
- A refusal is a `BytesParserError`: `Syntax`, with a `Reason` and an `index` in bytes, or
  `Constraint`, with the `Constraint`, the `count` of octets and the `bound` it was held to. The
  enums are `#[non_exhaustive]`, so a `match` on one keeps an arm for the rest. A refusal holds
  nothing of the text, and has no source.
