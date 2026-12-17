# ltr8-bytes

`ltr8-bytes` is a Rust library that reads and writes the base encodings of
[RFC 4648](https://www.rfc-editor.org/rfc/rfc4648): base64, base64url, base32 and base16. It reads
a text strictly, as the RFC requires, and refuses it with a reason and a place. Its one dependency
is [ltr8-unicode-units](https://crates.io/crates/ltr8-unicode-units) 1.0, which counts code points.
It needs no standard library but needs `alloc`, since ltr8-unicode-units does, and uses no
`unsafe`.

It is the Rust port of the ltr8-bytes project, one library in several languages, whose hub is
[ltr8-io/ltr8-bytes](https://github.com/ltr8-io/ltr8-bytes). The documentation of the ltr8 libraries
is published at https://ltr8.io.

## Install

```sh
cargo add ltr8-bytes
```

Or in `Cargo.toml`:

```toml
[dependencies]
ltr8-bytes = "1.0"
```

## Use

```rust
use ltr8_bytes::{BytesParser, BytesParserError, Constraint, Encoding, Reason};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The octets are a `Vec<u8>`, and a text is a `str` or any bytes.
    let octets: Vec<u8> = Encoding::Base64.parse("Zm9vYmFy")?;
    assert_eq!(octets, b"foobar");

    // A text is written padded, base32 in upper case and base16 in lower case.
    assert_eq!(Encoding::Base64.text(b"foob"), "Zm9vYg==");
    assert_eq!(Encoding::Base32.text(b"foob"), "MZXW6YQ=");
    assert_eq!(Encoding::Base16.text(b"foob"), "666f6f62");
    assert_eq!(Encoding::Base16.parse("666F6f62")?, b"foob"); // either case is read

    // A text refused says why, and where in bytes.
    assert!(matches!(
        Encoding::Base64.parse("Zm9v YmFy"),
        Err(BytesParserError::Syntax { reason: Reason::Length, index: None, .. })
    ));
    assert!(matches!(
        Encoding::Base64.parse("Zm9 YmFy"),
        Err(BytesParserError::Syntax { reason: Reason::Character, index: Some(3), .. })
    ));

    // A parser with a length: a key of 16 octets, in a `static` if the program likes.
    static KEY: BytesParser = match BytesParser::builder(Encoding::Base64Url).length(16).build() {
        Ok(parser) => parser,
        Err(_) => panic!("no such parser"),
    };
    assert!(KEY.parse("AAECAwQFBgcICQoLDA0ODw==").is_ok());
    assert!(matches!(
        KEY.parse("AAECAwQFBgcICQoLDA0="),
        Err(BytesParserError::Constraint { constraint: Constraint::Length, count: 14, .. })
    ));
    assert!(!KEY.is_valid("AAECAwQFBgcICQoLDA0="));
    Ok(())
}
```

The octets are a `Vec<u8>` answered and a `&[u8]` taken: the language's own type, and the library
defines none. Rust's standard library has no base encoding, so the library reads and writes each by
itself.

## The public surface

| Name | What it does |
|---|---|
| `Encoding` | One of `Base64`, `Base64Url`, `Base32` and `Base16`; `Encoding::ALL`, a slice, has them in the RFC's order |
| `Encoding::parse(text)` | Reads a text to its octets, or refuses it with a `BytesParserError` |
| `Encoding::is_valid(text)` | Whether `parse` reads it, and makes no octets |
| `Encoding::text(octets)` | The text of octets, padded |
| `BytesParser::new(encoding)` | The parser with no option set, which `Encoding::parse` reads with |
| `BytesParser::builder(encoding)` | Begins a parser with options: `length(n)`, `min_length(n)`, `max_length(n)`, then `build()` |
| `BytesParser::parse(text)`, `is_valid(text)` | The same two reads, under the options |
| `BytesParser::violation(octets)` | The `Constraint` that a number of octets breaks, or `None` |
| `BytesParserError` | The base of every refusal of a parse: `Syntax { reason, index }` or `Constraint { constraint, count, bound }` |
| `Reason` | `Length`, `Character`, `Padding`, `Trailing` |
| `Constraint` | `MinLength`, `MaxLength`, `Length` |
| `BuildError` | Options that make no parser, with a message that says why |

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or bytes
that may be no UTF-8. A range of a larger text is read from a slice of it, and nothing is copied.
An index counts bytes from the start of what is given, and stands before a character. Where the
text is UTF-8, the same text gives the same answer as `str` and as bytes. `BytesParser` is `Copy`
and `const`. The enums are `#[non_exhaustive]`: a minor version may add a reason, a constraint or
an encoding, and a caller that matches every one keeps a default arm.

## What is read

A text holds the encoding's alphabet and its padding and nothing else. A space, a line break, a
character beyond ASCII and a character of another alphabet are each refused, as section 3.3 of the
RFC requires.

| Encoding | Alphabet | Quantum | Padding |
|---|---|---|---|
| `Base64` | `A`-`Z` `a`-`z` `0`-`9` `+` `/` | 4 | the last quantum is 4 characters, 3 and `=`, or 2 and `==` |
| `Base64Url` | `A`-`Z` `a`-`z` `0`-`9` `-` `_` | 4 | as `Base64` |
| `Base32` | `A`-`Z` `2`-`7`, upper case only | 8 | the run of `=` that ends the text is 0, 1, 3, 4 or 6 long |
| `Base16` | `0`-`9` `A`-`F` `a`-`f`, either case | 2 | none |

Bits beyond the last octet in the final character need not be zero, so `TR==` reads as the octet
that `TQ==` names. Section 3.5 of the RFC lets a decoder refuse them, and this library does not.
Writing pads always. Section 8 of the RFC writes base16 in upper case, and the library writes it in
lower case.

## What it refuses

A text is judged in this order, and refused for the first thing wrong:

1. **The options**, from the size of the text and, where the size does not settle them, its code
   points: a text that they admit at every count its size allows is not read for them (below).
2. **The length**, in characters, which has to be a whole number of quanta. A character is a code
   point, and each maximal subpart of an ill-formed sequence of UTF-8 (the Unicode Standard, section
   3.9) is one, as ltr8-unicode-units counts it: `E2 82` is one character, and `ED A0 80`, the
   octets of an encoded surrogate, three.
3. In base32, **the run of `=` that ends the text**.
4. **Each character, from the left.**

| `Reason` | What is wrong | `index` |
|---|---|---|
| `Length` | the length is not a whole number of quanta | `None` |
| `Character` | a character outside the alphabet where one belongs, a `=` among them where no padding can be | that character |
| `Padding` | in base64 and base64url, a `=` that begins a quantum, follows its first character, or follows its second without a second `=`; in base32, a run of `=` of a length with no quantum, at its first | the `=` |
| `Trailing` | a character after the padding, in base64 and base64url | that character |

Base32 gives no `Trailing`, and base16 only `Length` and `Character`. The reason and the index name
the same place in every port of the project, and here the index counts bytes, where another port's
may count another unit. The message is this port's own and holds nothing of the text,
so a `BytesParserError` is safe to log.

## The limits

A read refuses a text of more octets than its `max_length`, which is 16 MiB where it is not set, and
a parser can raise that to 128 MiB at most. The limits are the library's and no standard's, since
RFC 4648 bounds no text. They count the octets decoded, and not the characters. A text of more
than 128 MiB of octets is for a decoder of one's own. Writing is not limited.

| Option | Admits | Where it is not set | Upper bound |
|---|---|---|---|
| `max_length` | at most this many octets | 16 MiB (16,777,216), or any number where `length` is set | 128 MiB (134,217,728) |
| `min_length` | at least this many | any number | 128 MiB |
| `length` | exactly this many | any number | 128 MiB |

```rust
use ltr8_bytes::{BytesParser, Constraint, Encoding};

fn main() -> Result<(), ltr8_bytes::BuildError> {
    let parser = BytesParser::builder(Encoding::Base64).max_length(64 * 1024 * 1024).build()?;
    assert!(parser.is_valid("TWFu"));
    // A parser of at most 2 octets refuses a text of 3, from its size, and not as malformed.
    let small = BytesParser::builder(Encoding::Base64).max_length(2).build()?;
    assert!(matches!(
        small.parse("TWFu"),
        Err(ltr8_bytes::BytesParserError::Constraint {
            constraint: Constraint::MaxLength,
            count: 3,
            ..
        })
    ));
    Ok(())
}
```

The number of octets is counted from the size of the text: its code points, less the `=` that end
it, up to two in base64 and base64url, six in base32 and none in base16, that many characters of 6,
6, 5 and 4 bits to the whole octet. For a text of the encoding that is the number of octets read.
For any other it decides alone whether the options or the form refuse it. A text of n bytes holds
n/4 code points at least and n at most, so a text that the options admit at both is judged from its
length and its last six bytes, and is not read for them. A text that an option refuses, or that
falls between, is counted once, which reads it, since the refusal states the number. A
`BytesParserError::Constraint` names the option
broken, the first of `MinLength`, `MaxLength` and `Length`, and the number counted. A malformed
text is a `BytesParserError::Syntax`, and the two are told apart by the variant.

Options that admit nothing make no parser, and `build` says why in a `BuildError`: an option above
128 MiB, a `min_length` above the `max_length` set or by default, and a `length` outside them. A
`max_length` of 0 admits the empty text alone. A `length` needs no `max_length` beside it, so a
`length` of 20 MiB makes a parser, and a `min_length` of 20 MiB makes one only with a `max_length`
of as much. A setter called twice keeps the second. An option is a `usize`, so a number below 0
cannot be given.

Two parsers are equal when they were made of the same encoding and options. One given a
`max_length` of 16 MiB admits what one with none admits, and is not equal to it.

## How much it costs

Measured with `examples/measure.rs`, a release build on one arm64 laptop that other work was
sharing, the best of five runs, at the greatest size the options admit: 128 MiB of octets, in a
text of 171 to 256 MiB. The times of one run move by a tenth or more with the load.

| | base64 | base32 | base16 |
|---|---:|---:|---:|
| `parse`, time a byte of the text | 0.63 ns | 0.53 ns | 0.43 ns |
| `is_valid`, time a byte of the text | 0.43 ns | 0.35 ns | 0.42 ns |
| `text`, time a byte of the text | 0.47 ns | 0.53 ns | 0.26 ns |
| `parse`, memory beyond the text | 128 MiB | 128 MiB | 128 MiB |
| `is_valid`, memory beyond the text | none | none | none |

A text within the limits costs a comparison on its length and its last six bytes. A text past a
limit is counted in code points, since the refusal states the number: 0.31 ns a byte, so 55 ms for
the 179 MB of base64 that is one octet past 128 MiB, 66 ms for base32 and 84 ms for base16, timed
over 20 calls on a text of zero bytes with the answer shown after the clock stops. A test holds the
answer for 1 GiB of them, and a test holds no clock, so the cost is measured and not tested.

A text that is of the encoding is ASCII, so its code points are its bytes and a read does not count
them: it scans, and only a text that is refused is counted, to tell a refusal for the length from
one for a fault. A text whose size is no whole number of quanta is counted first, and any other is
counted after the scan finds a fault in it, so a text with a fault at the first character costs the
scan to it and then the count, and one at the last character reads the whole text and counts it.
`is_valid` judges the options from the size alone, since a text that it accepts is ASCII, so it
reads nothing of a text that an option refuses. A test holds with a counter that an accepted text
is not counted, and that `is_valid` counts no text for a limit. `parse` reserves the octets that the
size says before it scans, so the `Vec` it answers has exactly that capacity.

## Requirements

- Rust 1.85 or later, edition 2024.
- The library needs `alloc` and not the standard library, and builds for `thumbv7m-none-eabi`.
  ltr8-unicode-units 1.0, with its default `alloc` feature, which this crate keeps, declares
  `extern crate alloc`, so a `no_std` program that uses this library needs a global allocator
  through it as well. Its one dependency is ltr8-unicode-units 1.0.

## Building

```sh
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest serde_json that Cargo.toml admits
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make
texts of 128 MiB of octets, which run to 256 MiB, one at a time. Their peak memory was 1.1 to 1.4 GB
in three runs on macOS. The suite is read from the hub at the commit the script pins.

## Issues and contributions

Every port of the project answers the same questions. The ports agree on `MAJOR.MINOR`, and the
patch is each port's own, so every port at `1.0.x` gives the answers of the suite at `1.0`, but for
the [differences the hub
lists](https://github.com/ltr8-io/ltr8-bytes/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-bytes/issues), whichever port it concerns. Pull requests
are not accepted here: the ports must answer alike, so a change is made by the project across
every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-bytes/blob/main/CONTRIBUTING.md) gives the
policy in full.

## Origin

`ltr8-bytes` is written for [TSON](https://tson.io) (Typed Schema Object Notation), whose values
include octets. It knows nothing of TSON and is useful without it. This port was written from the
hub's documents and its conformance suite, and from RFC 4648.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](https://github.com/ltr8-io/ltr8-bytes-rust/blob/main/LICENSE).
