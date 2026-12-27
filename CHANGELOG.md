# Changelog

What each version of `ltr8-bytes` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

What a caller of 1.0.0 gains, loses and must change. The README's "From 1.0" gives the call on a
format for each removed name.

Removed:

- `BytesParser` and `BytesParserBuilder`, with `BytesParser::new`, `builder`, `parse`, `is_valid`
  and `violation`.
- `Encoding::parse`, `Encoding::is_valid` and `Encoding::text`. `Encoding` keeps its variants and
  `ALL`.
- `BytesParserError::Constraint`, which is now `BytesParserError::Length` (Changed).

Added:

- `BytesFormat`, which reads and writes one encoding under its options, and `BytesFormatBuilder`,
  from `BytesFormat::builder()`: `encoding`, base64 until given; `length`, `min_length` and
  `max_length`, 1.0.0's options; and `allow_missing_padding`. `BytesFormat::STANDARD` is base64
  with no option set, and `BytesFormat::new(encoding)` an encoding with none; each is `const`, and
  so are the setters and `build`. A format answers its options by `encoding()`, `length()`,
  `min_length()`, `max_length()` and `allow_missing_padding()`, and is `Default` as `STANDARD`.
  (ltr8-io/ltr8-io-standards#99)
- Its reads, each of a text or of octets, a range of either a slice of it: `read`, `read_into` into
  the caller's `Vec<u8>` after what it holds, `read_str`, which answers the caller's own text,
  borrowed, and `read_value`, which hands the octets to a function; beside each a `try_` form,
  which makes no error, and `is_valid`.
- Its writes, which append to a `String` or a `Vec<u8>` through the sealed trait `Sink`:
  `write(sink, octets)`, padded always, and `write_str(sink, text)`, which appends the text as given
  where `read_str` reads it; and `is_writable(octets)` and `is_writable_str(text)`, which say
  whether a write would succeed.
- `allow_missing_padding(bool)`, off unless it is set: a text of base64 or base64url whose last
  quantum is short of its padding is read as its padded quantum, `TQ` and `TQ=` as `TQ==`, as RFC
  9651 and RFC 7515 write it. A text of 4n + 1 characters that does not end in `=` is still refused
  for `Length`, and every other fault at its place. `build()` refuses it set for base32 or base16
  (ltr8-io/ltr8-bytes#55).

Changed:

- A write is held to the format's `min_length`, `max_length` and `length`, as a read is, by the
  number of octets it is given, so `BytesFormat::STANDARD` refuses to write more than 16 MiB of
  octets, which `Encoding::text` wrote. The refusal is a `BytesParserError::Length`, and nothing is
  written.
- `BytesParserError::Constraint { constraint, count, bound }` is `BytesParserError::Length {
  constraint, count, bound }`. `count` is a `u64`, and was a `usize`; `bound` is a `u64`, and was
  an `Option<usize>`.
- `length`, `min_length` and `max_length` take a `u64`, and took a `usize`.
- Under an exact `length` and no `max_length`, a text of more than 134,217,728 octets is refused for
  `MaxLength` with that bound, by the hub's rule (ltr8-io/ltr8-bytes#58). 1.0.0 refused it for
  `Length`.
- A format given the default `max_length`, or a `min_length` of 0, is equal to one given none, and
  a format given a `length` is equal to one given that and a `max_length` of 128 MiB. Two parsers
  so made were unequal.
- A refusal's message of a length names the bound: "2 octets are fewer than min_length, 4", which
  was "2 octets are fewer than min_length". One octet is in the singular: "1 octet is fewer than
  min_length, 2", which was "1 octets are fewer than min_length".
- The hub's suite is read at ltr8-io/ltr8-bytes's `23b552a`, written to version 3 of the case
  format, which states writes under options and the count of every refusal for a length: 6,766
  cases in 18 files, of which 6,702 are run. The 64 of a lone surrogate are skipped.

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
