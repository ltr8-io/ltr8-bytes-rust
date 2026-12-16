# Changelog

What each version of `ltr8-bytes` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

- Changed: the enum of a refusal is `BytesParserError`, the base of a parse's two kinds, `Syntax` and
  `Constraint`, and was `BytesError` (Refs ltr8-io/ltr8-bytes#44). It stays `#[non_exhaustive]`; a
  later version may add a kind, so a `match` on it keeps an arm for the rest.
- Added: `Constraint` carries `bound: Option<usize>`, the figure the octets were held to, `min_length`,
  `max_length` or `length`. `count` stays. A refusal still holds nothing of the text.
- Changed: the options and the default maximum count the octets that a text's code points stand
  for, and not its bytes, so the figures, 16 MiB and 128 MiB at most, hold in every language. Each
  maximal subpart of an ill-formed sequence of UTF-8 is one code point, as ltr8-unicode-units counts
  it (Unicode section 3.9). No accepted text changes, since an accepted text is ASCII. A text that
  an option refuses is now counted, which reads it, since a `BytesParserError::Constraint` states the
  number; a text that the options admit is still not read for them. The crate depends on
  ltr8-unicode-units 1.0, so a `no_std` program that uses it needs `alloc` through that crate too.
  The suite is pinned at ltr8-io/ltr8-bytes `481fae9` (Refs ltr8-io/ltr8-bytes#32).
- Confirmed: a refusal holds nothing of the text. `BytesParserError` is a reason and an index, or an
  option and a count, and has no source; a test holds it on every path (Refs ltr8-io/ltr8-bytes#34).

- Added: the base encodings of RFC 4648, base64, base64url, base32 and base16, read strictly to
  octets and written padded, with a refusal that gives a reason and an index. A parser may limit
  the octets a text holds, with a `max_length` of 16 MiB by default and 128 MiB at most.
  Refs ltr8-io/ltr8-bytes#24
