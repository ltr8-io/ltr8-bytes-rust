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
use ltr8_bytes::{BytesFormat, BytesParserError, Constraint, Encoding, Reason};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The octets are a `Vec<u8>`, and a text is a `str` or any bytes.
    let octets: Vec<u8> = BytesFormat::STANDARD.read("Zm9vYmFy")?;
    assert_eq!(octets, b"foobar");

    // A text is written padded, base32 in upper case and base16 in lower case, into a `String`
    // or a `Vec<u8>`.
    let mut text = String::new();
    BytesFormat::STANDARD.write(&mut text, b"foob")?;
    assert_eq!(text, "Zm9vYg==");
    let mut octets_of_text: Vec<u8> = Vec::new();
    BytesFormat::new(Encoding::Base32).write(&mut octets_of_text, b"foob")?;
    assert_eq!(octets_of_text, b"MZXW6YQ=");
    let base16 = BytesFormat::new(Encoding::Base16);
    assert_eq!(base16.read("666F6f62")?, b"foob"); // either case is read

    // A text refused says why, and where in bytes.
    assert!(matches!(
        BytesFormat::STANDARD.read("Zm9v YmFy"),
        Err(BytesParserError::Syntax { reason: Reason::Length, index: None, .. })
    ));
    assert!(matches!(
        BytesFormat::STANDARD.read("Zm9 YmFy"),
        Err(BytesParserError::Syntax { reason: Reason::Character, index: Some(3), .. })
    ));

    // A format with a length: a key of 16 octets, in a `static` if the program likes.
    static KEY: BytesFormat =
        match BytesFormat::builder().encoding(Encoding::Base64Url).length(16).build() {
            Ok(format) => format,
            Err(_) => panic!("no such format"),
        };
    assert!(KEY.read("AAECAwQFBgcICQoLDA0ODw==").is_ok());
    assert!(matches!(
        KEY.read("AAECAwQFBgcICQoLDA0="),
        Err(BytesParserError::Length { constraint: Constraint::Length, count: 14, bound: 16, .. })
    ));
    assert!(!KEY.is_valid("AAECAwQFBgcICQoLDA0="));
    // A write is held to the options as a read is.
    assert!(KEY.write(&mut String::new(), b"short").is_err());
    Ok(())
}
```

The octets are a `Vec<u8>` answered and a `&[u8]` taken: the language's own type, and the library
defines none. Rust's standard library has no base encoding, so the library reads and writes each by
itself.

## The format

A `BytesFormat` is one encoding and its options. It reads a text and writes octets under them, and
it is a small `Copy` value that a `const` or a `static` holds and that threads share.

```rust
use ltr8_bytes::{BytesFormat, Encoding};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let format = BytesFormat::builder()
        .encoding(Encoding::Base64Url)
        .allow_missing_padding(true)
        .max_length(64)
        .build()?;

    // The reads: the octets, or `None` with no error made; the text as given, borrowed; the
    // octets handed to a function; octets appended to a buffer the caller holds; or whether.
    assert_eq!(format.read("TQ")?, b"M");
    assert_eq!(format.try_read("TQ$"), None);
    let given = "TWE";
    let text: &str = format.read_str(given)?;
    assert!(std::ptr::eq(text, given));
    let length = format.read_value("TWFu", |octets| octets.len())?;
    assert_eq!(length, 3);
    let mut buffer = Vec::with_capacity(64);
    format.read_into(&mut buffer, "TWFu")?;
    format.read_into(&mut buffer, "TQ==")?;
    assert_eq!(buffer, b"ManM");
    assert!(format.is_valid("TWE="));

    // A range of a larger text is a slice of it, and its index counts from the slice.
    let line = b"key=TWFu;";
    assert_eq!(format.read(&line[4..8])?, b"Man");

    // The writes: the octets, padded always; the text as given, where `read_str` reads it.
    let mut out = String::new();
    format.write(&mut out, b"M")?;
    out.push(' ');
    format.write_str(&mut out, "TQ")?;
    assert_eq!(out, "TQ== TQ");
    assert!(format.is_writable(b"M") && format.is_writable_str("TQ"));
    Ok(())
}
```

| The format | Reads | Answers |
|---|---|---|
| `read(text)` | the octets | `Result<Vec<u8>, BytesParserError>` |
| `try_read(text)` | the same | `Option<Vec<u8>>`; no error is made, and no code point is counted |
| `read_into(&mut octets, text)`, `try_read_into` | the octets, appended to the caller's `Vec<u8>` after what it holds; a refused text appends nothing | `Result<(), BytesParserError>`, `bool` |
| `read_str(text)`, `try_read_str` | the text as given, borrowed from the caller, where `read` reads it | `Result<&str, _>`, `Option<&str>` |
| `read_value(text, f)`, `try_read_value` | `f` of the octets, called once, for a text read | `Result<V, _>`, `Option<V>` |
| `is_valid(text)` | whether `read` reads it; nothing is made, and nothing allocated | `bool` |
| `write(&mut sink, octets)` | appends the text of the octets, padded, to a `String` or a `Vec<u8>` | `Result<(), BytesParserError>` |
| `write_str(&mut sink, text)` | appends the text as given, where `read_str` reads it | the same |
| `is_writable(octets)`, `is_writable_str(text)` | whether the write would succeed | `bool` |

Every read of a format reads exactly the same texts and refuses each with the same error, and a
test holds that over the hub's suite. **A write is held to the format's options of length as a
read is**: octets that a read of their text would refuse for their number are refused with the same
error, and nothing is appended. The write's one spelling is padded, base32 in upper case, base16 in
lower case, and the bits after the last octet zero, so what a format writes it reads back to the
same octets, under every option.

The sink is a `String` or a `Vec<u8>`, through the trait `Sink`, which no other type implements:
neither can fail, so a write that is refused appends nothing and one that is not appends all. A
caller that writes to a `core::fmt::Write` writes to a `String` first.

## A caller's own error

The library's error holds what a refusal is: the reason and the index, or the option of length, the
number of octets and the bound. A caller that wants an error of its own, one that holds the text or
names its field, makes it from the library's at the call, where it holds the text, the slice and
the format:

```rust
use ltr8_bytes::{BytesFormat, BytesParserError};

#[derive(Debug)]
struct FieldError {
    field: &'static str,
    text: String,
    error: BytesParserError,
}

fn key(text: &str) -> Result<Vec<u8>, FieldError> {
    BytesFormat::STANDARD.read(text).map_err(|error| FieldError {
        field: "key",
        text: text.to_owned(),
        error,
    })
}

fn main() {
    let refused = key("TQ=$").unwrap_err();
    assert_eq!(refused.text, "TQ=$");
    assert_eq!(refused.field, "key");
    assert!(matches!(refused.error, BytesParserError::Syntax { .. }));
}
```

The function is called for a refusal alone, never by `try_read` or `is_valid`, and costs nothing
where the text is read. There is no refusal to give the builder: `map_err`, or `?` with a `From` of
the caller's own, is that.

## The public surface

| Name | What it does |
|---|---|
| `Encoding` | One of `Base64`, `Base64Url`, `Base32` and `Base16`; `Encoding::ALL`, a slice, has them in the RFC's order |
| `BytesFormat::STANDARD` | Base64 with no option set; `BytesFormat::default()` is the same |
| `BytesFormat::new(encoding)` | The format of an encoding with no option set |
| `BytesFormat::builder()` | Begins a format with options: `encoding(e)`, base64 where unset; `length(n)`, `min_length(n)`, `max_length(n)`; `allow_missing_padding(bool)`; then `build()` |
| `encoding()`, `length()`, `min_length()`, `max_length()`, `allow_missing_padding()` | The options in force: `length()` is an `Option<u64>`, `min_length()` 0 where unset, `max_length()` 16 MiB where unset, or 128 MiB where `length` is set |
| The reads and the writes | The table of The format |
| `Sink` | What a write appends to: `String` and `Vec<u8>` |
| `BytesParserError` | Every refusal of a read or a write: `Syntax { reason, index }` or `Length { constraint, count, bound }` |
| `Reason` | `Length`, `Character`, `Padding`, `Trailing` |
| `Constraint` | `MinLength`, `MaxLength`, `Length` |
| `BuildError` | Options that make no format, with a message that says why |

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or bytes
that may be no UTF-8. A range of a larger text is read from a slice of it, and nothing is copied.
An index counts bytes from the start of what is given, and stands before a character. Where the
text is UTF-8, the same text gives the same answer as `str` and as bytes. `BytesFormat` is `Copy`,
`Send`, `Sync` and `const`. The enums are `#[non_exhaustive]`: a minor version may add a reason, a
constraint or an encoding, and a caller that matches every one keeps a default arm. A number of
octets, an option's and a refusal's, is a `u64`.

## From 1.0

Every reader and writer of 1.0 is a call on a format now, and nothing of 1.0's is kept beside it.

| 1.0 | Now |
|---|---|
| `Encoding::Base64.parse(text)` | `BytesFormat::STANDARD.read(text)`, or `BytesFormat::new(encoding).read(text)` |
| `Encoding::Base64.is_valid(text)` | `BytesFormat::new(encoding).is_valid(text)` |
| `Encoding::Base64.text(octets)` | `BytesFormat::new(encoding).write(&mut text, octets)?`, which is held to the format's `max_length`, 16 MiB where unset |
| `BytesParser` and `BytesParserBuilder` | `BytesFormat` and `BytesFormatBuilder` |
| `BytesParser::new(encoding)` | `BytesFormat::new(encoding)` |
| `BytesParser::builder(encoding)` | `BytesFormat::builder().encoding(encoding)` |
| `parser.parse(text)`, `parser.is_valid(text)` | `format.read(text)`, `format.is_valid(text)` |
| `parser.violation(octets)` | `format.is_writable(octets)`, and the `constraint` of the error that `format.write` answers |
| `BytesParserError::Constraint { constraint, count, bound }`, `count` a `usize` and `bound` an `Option<usize>` | `BytesParserError::Length { constraint, count, bound }`, each a `u64` |
| `length(n)`, `min_length(n)`, `max_length(n)` of a `usize` | the same, of a `u64` |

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

Under `allow_missing_padding`, a format of base64 or base64url reads a last quantum whose padding
is absent or short, as RFC 9651 reads a Byte Sequence, "synthesizing padding if necessary": as the
text that `=` added at its end makes a whole number of quanta. So `TQ` and `TQ=` read as `TQ==`,
and `TWE` as `TWE=`. A text of 4n + 1 characters that does not end in `=` is still refused for
`Length`, since its last quantum is one character, which holds no octet; one that ends in `=` is
read on and refused at its first fault: `TWFu=` for `Padding` at 4, and `TWFuTQ===` for `Trailing`
at 8. A format of base32 or base16 is made with it only where it is `false`. A write pads always.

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
| `Length` | the length is not a whole number of quanta; under `allow_missing_padding`, a text of 4n + 1 characters that does not end in `=` | `None` |
| `Character` | a character outside the alphabet where one belongs, a `=` among them where no padding can be | that character |
| `Padding` | in base64 and base64url, a `=` that begins a quantum, follows its first character, or follows its second without a second `=`; in base32, a run of `=` of a length with no quantum, at its first | the `=` |
| `Trailing` | a character after the padding, in base64 and base64url | that character |

Base32 gives no `Trailing`, and base16 only `Length` and `Character`. The reason and the index name
the same place in every port of the project, and here the index counts bytes, where another port's
may count another unit. The message is this port's own and holds nothing of the text,
so a `BytesParserError` is safe to log. A refusal under `allow_missing_padding` is of the same
four reasons, and the option names no constraint.

## The limits

A read refuses a text of more octets than its `max_length`, which is 16 MiB where it is not set, and
a format can raise that to 128 MiB at most. The limits are the library's and no standard's, since
RFC 4648 bounds no text. They count the octets decoded, and not the characters. A text of more
than 128 MiB of octets is for a decoder of one's own. A write is held to the same options, by the
number of octets it is given.

| Option | Admits | Where it is not set | Upper bound |
|---|---|---|---|
| `max_length` | at most this many octets | 16 MiB (16,777,216), or 128 MiB where `length` is set | 128 MiB (134,217,728) |
| `min_length` | at least this many | any number | 128 MiB |
| `length` | exactly this many | any number | 128 MiB |

```rust
use ltr8_bytes::{BytesFormat, BytesParserError, Constraint};

fn main() -> Result<(), ltr8_bytes::BuildError> {
    let format = BytesFormat::builder().max_length(64 * 1024 * 1024).build()?;
    assert!(format.is_valid("TWFu"));
    // A format of at most 2 octets refuses a text of 3, from its size, and not as malformed,
    // and refuses to write 3 octets with the same error.
    let small = BytesFormat::builder().max_length(2).build()?;
    assert!(matches!(
        small.read("TWFu"),
        Err(BytesParserError::Length { constraint: Constraint::MaxLength, count: 3, bound: 2, .. })
    ));
    assert_eq!(small.write(&mut String::new(), b"Man"), small.read("TWFu").map(|_| ()));
    Ok(())
}
```

The number of octets is counted from the size of the text: its code points, less the `=` that end
it, up to two in base64 and base64url, six in base32 and none in base16, that many characters of 6,
6, 5 and 4 bits to the whole octet. For a text of the encoding that is the number of octets read.
For any other it decides alone whether the options or the form refuse it. A text of n bytes holds
n/4 code points at least and n at most, so a text that the options admit at both is judged from its
length and its last six bytes, and is not read for them. A text that an option refuses, or that
falls between, is counted once by a read that answers an error, which reads it, since the refusal
states the number; `is_valid` and the `try_` forms count none. A `BytesParserError::Length` names
the option broken, the first of `MinLength`, `MaxLength` and `Length`, the number counted and the
bound. A malformed text is a `BytesParserError::Syntax`, and the two are told apart by the variant.

Options that admit nothing make no format, and `build` says why in a `BuildError`: an option above
128 MiB, a `min_length` above the `max_length` set or by default, a `length` outside them, and
`allow_missing_padding` set for base32 or base16. A `max_length` of 0 admits the empty text alone.
A `length` needs no `max_length` beside it, so a `length` of 20 MiB makes a format, and a
`min_length` of 20 MiB makes one only with a `max_length` of as much. Where `length` is set and
`max_length` is not, the most is 128 MiB, so a text of more octets is refused for `MaxLength` with
that bound (ltr8-io/ltr8-bytes#58). A setter called twice keeps the second. An option is a `u64`,
so a number below 0 cannot be given.

Two formats are equal when they hold the same encoding and the same options in force: one given a
`max_length` of 16 MiB is equal to one given none, and one built again from a format's accessors is
equal to it.

## How much it costs

Measured with `examples/measure.rs`, a release build on one arm64 laptop that other work was
sharing, the best of five runs, at the greatest size the options admit: 128 MiB of octets, in a
text of 171 to 256 MiB. The times of one run move by a tenth or more with the load. 1.0's `parse`,
`is_valid` and `text`, measured beside them under the same load, took the same within that.

| | base64 | base32 | base16 |
|---|---:|---:|---:|
| `read`, time a byte of the text | 0.72 ns | 0.54 ns | 0.44 ns |
| `is_valid`, time a byte of the text | 0.45 ns | 0.40 ns | 0.43 ns |
| `write`, time a byte of the text | 0.47 ns | 0.44 ns | 0.25 ns |
| `read`, memory beyond the text | 128 MiB | 128 MiB | 128 MiB |
| `is_valid`, memory beyond the text | none | none | none |

A text within the limits costs a comparison on its length and its last six bytes. A text past a
limit is counted in code points, since the refusal states the number: 0.31 ns a byte, so 55 ms for
the 179 MB of base64 that is one octet past 128 MiB, 66 ms for base32 and 84 ms for base16, timed
over 20 calls on a text of zero bytes with the answer shown after the clock stops. A test holds the
answer for 1 GiB of them, and a test holds no clock, so the cost is measured and not tested.

A text that is of the encoding is ASCII, so its code points are its bytes and a read does not count
them: it scans, and only a text that is refused is counted, once, to tell a refusal for the length
from one for a fault and to state the number of a limit. A text whose size is no whole number of
quanta is counted first, and any other is counted after the scan finds a fault in it, so a text
with a fault at the first character costs the scan to it and then the count, and one at the last
character reads the whole text and counts it. `is_valid` and the `try_` forms answer no reason and
state no number, so they count nothing: they judge the options from the size alone, since a text
that they accept is ASCII, and a text whose reason the count would decide is refused whatever its
count. A test holds with a counter that an accepted text is not counted by any read, that a refused
one is counted once by a read that answers an error, and that `is_valid` and the `try_` forms count
none.

`read`, `try_read`, `read_value` and `try_read_value` reserve the octets that the size says before
they scan, so the `Vec` that `read` answers has exactly that capacity and the text is read in one
pass. A text that the options admit and the scan refuses has then made that buffer, which the read
frees: one allocation, of at most three quarters of the text's bytes in base64 and base64url, five
eighths in base32 and half in base16. A read that judged the text before it allocated would scan it
twice, and the scan alone, which is `is_valid`, costs more than half a read (the table above).
`read_into` and `try_read_into` grow the caller's `Vec` by as much, in its own room where it has
enough, and cut it back to what it held where the text is refused, keeping the room. `is_valid`,
`read_str` and `try_read_str` allocate nothing, nor does any read of a text of more octets than
`max_length`, which is refused from its size. A write spells the text a few hundred characters at
a time on the stack, and allocates nothing but what the sink grows by.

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
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make
texts of 128 MiB of octets, which run to 256 MiB, one at a time. Their peak memory on macOS was
1.99 GB. The suite is read from the hub at the commit the script pins, by the reader of case format
version 3 that every Rust port shares, and the hub's own tool, which the tests run, needs Python
3.13 or later, as `python3` or where `LTR8_HUB_TOOLS_PYTHON` names it.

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
include octets. It knows nothing of TSON and is useful without it. This port was written from
[RFC 4648](https://www.rfc-editor.org/rfc/rfc4648) and from the hub's documents: its
[conformance suite](https://github.com/ltr8-io/ltr8-bytes/tree/main/conformance/cases) and the
contract in its README, its
[`docs/surface.md`](https://github.com/ltr8-io/ltr8-bytes/blob/main/docs/surface.md) and its
[`docs/differences.md`](https://github.com/ltr8-io/ltr8-bytes/blob/main/docs/differences.md).

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](https://github.com/ltr8-io/ltr8-bytes-rust/blob/main/LICENSE).
