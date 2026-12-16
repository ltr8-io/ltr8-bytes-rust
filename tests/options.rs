//! The options: which make a parser, how they are judged, and what a parser is.

use ltr8_bytes::{BytesParser, BytesParserBuilder, BytesParserError, Constraint, Encoding};

const MIB: usize = 1024 * 1024;

fn built(
    options: impl Fn(ltr8_bytes::BytesParserBuilder) -> ltr8_bytes::BytesParserBuilder,
) -> Result<BytesParser, String> {
    options(BytesParser::builder(Encoding::Base64))
        .build()
        .map_err(|e| e.to_string())
}

/// Options that admit nothing make no parser, and the message says which, first of the three
/// judged: a number above 128 MiB, a `min_length` above the `max_length`, a `length` outside them.
#[test]
fn options_that_admit_nothing_make_no_parser() {
    let refusals = [
        (
            built(|b| b.length(128 * MIB + 1)),
            "length is above 128 MiB, which is 134217728",
        ),
        (
            built(|b| b.min_length(128 * MIB + 1)),
            "min_length is above 128 MiB, which is 134217728",
        ),
        (
            built(|b| b.max_length(128 * MIB + 1)),
            "max_length is above 128 MiB, which is 134217728",
        ),
        (
            built(|b| b.max_length(usize::MAX)),
            "max_length is above 128 MiB, which is 134217728",
        ),
        (
            built(|b| b.min_length(3).max_length(2)),
            "min_length is above max_length",
        ),
        (
            built(|b| b.min_length(16 * MIB + 1)),
            "min_length is above max_length",
        ),
        (
            built(|b| b.min_length(1).max_length(0)),
            "min_length is above max_length",
        ),
        (
            built(|b| b.min_length(3).length(2)),
            "length is below min_length",
        ),
        (
            built(|b| b.max_length(3).length(4)),
            "length is above max_length",
        ),
        (
            built(|b| b.min_length(3).max_length(5).length(6)),
            "length is above max_length",
        ),
        (
            built(|b| b.min_length(3).max_length(5).length(2)),
            "length is below min_length",
        ),
    ];
    for (made, message) in refusals {
        assert_eq!(made.map(|_| ()), Err(message.to_owned()));
    }
}

/// An option is a `usize`, and one past 32 bits is above 128 MiB where a `usize` holds it.
#[cfg(target_pointer_width = "64")]
#[test]
fn an_option_past_32_bits_is_refused_and_not_cut() {
    for number in [1usize << 32, (1 << 32) + 5, usize::MAX] {
        for refused in [
            built(|b| b.length(number)),
            built(|b| b.min_length(number)),
            built(|b| b.max_length(number)),
        ] {
            assert!(refused.is_err(), "{number}");
        }
    }
}

/// Options that admit something make a parser, at the edges of what they may be.
#[test]
fn options_that_admit_something_make_a_parser() {
    let all = [
        built(|b| b),
        built(|b| b.max_length(0)),
        built(|b| b.length(0)),
        built(|b| b.min_length(0).max_length(0).length(0)),
        built(|b| b.max_length(128 * MIB)),
        built(|b| b.min_length(128 * MIB).max_length(128 * MIB)),
        built(|b| b.length(128 * MIB)),
        // A `length` needs no `max_length`, and a `min_length` of as much as the default does.
        built(|b| b.length(20 * MIB)),
        built(|b| b.min_length(20 * MIB).length(20 * MIB)),
        built(|b| b.min_length(16 * MIB)),
        built(|b| b.min_length(20 * MIB).max_length(20 * MIB)),
        built(|b| b.min_length(20 * MIB).length(21 * MIB).max_length(22 * MIB)),
    ];
    for made in all {
        assert!(made.is_ok(), "{made:?}");
    }
}

/// The constraint is the first of `min_length`, `max_length` and `length` that the number breaks.
#[test]
fn the_first_option_that_is_broken_is_named() {
    let both = BytesParser::builder(Encoding::Base16)
        .min_length(3)
        .max_length(6)
        .length(4)
        .build()
        .unwrap();
    let octets = |n: usize| vec![0; n];
    assert_eq!(both.violation(&octets(2)), Some(Constraint::MinLength));
    assert_eq!(both.violation(&octets(3)), Some(Constraint::Length));
    assert_eq!(both.violation(&octets(4)), None);
    assert_eq!(both.violation(&octets(5)), Some(Constraint::Length));
    assert_eq!(both.violation(&octets(7)), Some(Constraint::MaxLength));
    let exact = BytesParser::builder(Encoding::Base16)
        .length(4)
        .build()
        .unwrap();
    assert_eq!(exact.violation(&octets(3)), Some(Constraint::Length));
    assert_eq!(exact.violation(&octets(5)), Some(Constraint::Length));
    // `max_length` has no default where `length` is set, and has one where it is not.
    assert_eq!(exact.violation(&[]), Some(Constraint::Length));
    let default = BytesParser::new(Encoding::Base16);
    assert_eq!(default.violation(&octets(16 * MIB)), None);
    assert_eq!(
        default.violation(&octets(16 * MIB + 1)),
        Some(Constraint::MaxLength)
    );
    let long = BytesParser::builder(Encoding::Base16)
        .length(20 * MIB)
        .build()
        .unwrap();
    assert_eq!(long.violation(&octets(20 * MIB)), None);
    let min = BytesParser::builder(Encoding::Base16)
        .min_length(1)
        .build()
        .unwrap();
    assert_eq!(min.violation(&[]), Some(Constraint::MinLength));
    assert_eq!(
        min.violation(&octets(16 * MIB + 1)),
        Some(Constraint::MaxLength)
    );
}

/// The options are judged from the size of the text, before any character, and the refusal says
/// the number counted.
#[test]
fn the_options_are_judged_before_the_form_from_the_size() {
    let refused = |parser: &BytesParser, text: &str| match parser.parse(text) {
        Err(BytesParserError::Constraint {
            constraint, count, ..
        }) => Some((constraint, count)),
        _ => None,
    };
    let two = BytesParser::builder(Encoding::Base64)
        .length(2)
        .build()
        .unwrap();
    assert_eq!(refused(&two, "TWE="), None);
    // `TW$=` is of 3 characters and counts 2: refused for its `$`, and for its length at 3.
    assert_eq!(refused(&two, "TW$="), None);
    assert!(matches!(
        two.parse("TW$="),
        Err(BytesParserError::Syntax { .. })
    ));
    let three = BytesParser::builder(Encoding::Base64)
        .length(3)
        .build()
        .unwrap();
    assert_eq!(refused(&three, "TW$="), Some((Constraint::Length, 2)));
    // Padding is counted to two in base64, six in base32 and none in base16.
    assert_eq!(refused(&three, "===="), Some((Constraint::Length, 1)));
    assert_eq!(refused(&three, "======"), None);
    let one = BytesParser::builder(Encoding::Base32)
        .length(1)
        .build()
        .unwrap();
    assert_eq!(refused(&one, "========"), None);
    assert_eq!(refused(&one, "=========="), Some((Constraint::Length, 2)));
    assert_eq!(
        refused(&one, "$$$$$$$$$$$$$$$="),
        Some((Constraint::Length, 9))
    );
    let none = BytesParser::builder(Encoding::Base16)
        .length(0)
        .build()
        .unwrap();
    assert_eq!(refused(&none, "=="), Some((Constraint::Length, 1)));
    // A refused text is of the size of its code points, which are fewer than its bytes.
    let six = BytesParser::builder(Encoding::Base64)
        .max_length(6)
        .min_length(6)
        .build()
        .unwrap();
    assert_eq!(
        refused(&six, "AAA\u{e9}\u{e9}"),
        Some((Constraint::MinLength, 3))
    );
    // Eight characters are six octets, whatever their bytes, and then the form refuses them.
    for text in [
        "AAAAAA\u{e9}\u{e9}",
        "AAAAAA\u{20ac}\u{20ac}",
        "A\u{1F600}\u{1F600}AAAAA",
    ] {
        assert!(
            matches!(six.parse(text), Err(BytesParserError::Syntax { .. })),
            "{text}"
        );
    }
}

/// A limit counts the code points of the text and not its bytes: at the limit, one under and one
/// over, for a character of each width of UTF-8 and for the maximal subparts of ill-formed octets,
/// which are one each. In base16 two characters are an octet.
#[test]
fn a_limit_counts_code_points_and_not_bytes() {
    let characters: [(&str, &[u8]); 7] = [
        ("1 octet", b"A"),
        ("2 octets", "\u{e9}".as_bytes()),
        ("3 octets", "\u{20ac}".as_bytes()),
        ("4 octets", "\u{1F600}".as_bytes()),
        ("a lone octet", b"\xFF"),
        ("a cut sequence", b"\xE2\x82"),
        ("a cut sequence of four", b"\xF0\x9F\x98"),
    ];
    for (name, one) in characters {
        for m in [0usize, 1, 3, 100] {
            let parser = BytesParser::builder(Encoding::Base16)
                .max_length(m)
                .build()
                .unwrap();
            for (n, over) in [
                (2 * m, false),
                (2 * m + 1, false),
                (2 * m + 2, true),
                (2 * m + 3, true),
            ] {
                let text = one.repeat(n);
                let refused = match parser.parse(&text) {
                    Err(BytesParserError::Constraint {
                        constraint, count, ..
                    }) => Some((constraint, count)),
                    _ => None,
                };
                let want = over.then_some((Constraint::MaxLength, n * 4 / 8));
                assert_eq!(refused, want, "{name} x {n}, max_length {m}");
                assert!(!over || !parser.is_valid(&text), "{name} x {n}");
            }
        }
    }
    let exact = BytesParser::builder(Encoding::Base16)
        .length(2)
        .build()
        .unwrap();
    for (_, one) in characters {
        for (n, over) in [(3usize, true), (4, false), (5, false), (7, true), (8, true)] {
            let refused = matches!(
                exact.parse(&one.repeat(n)),
                Err(BytesParserError::Constraint { .. })
            );
            assert_eq!(refused, over, "{one:02X?} x {n}");
        }
    }
}

/// A setter called twice keeps the second.
#[test]
fn an_option_given_twice_is_the_second() {
    let twice = BytesParser::builder(Encoding::Base32)
        .max_length(1)
        .max_length(5)
        .length(2)
        .length(3);
    let once = BytesParser::builder(Encoding::Base32)
        .max_length(5)
        .length(3);
    assert_eq!(twice.build(), once.build());
}

/// Two parsers are equal when they were made of the same encoding and options, so that one that
/// states the default is not one that does not, though both admit the same texts.
#[test]
fn two_parsers_are_equal_when_made_of_the_same_options() {
    let made = |encoding, max| {
        BytesParser::builder(encoding)
            .max_length(max)
            .build()
            .unwrap()
    };
    assert_eq!(made(Encoding::Base64, 5), made(Encoding::Base64, 5));
    assert_ne!(made(Encoding::Base64, 5), made(Encoding::Base64, 6));
    assert_ne!(made(Encoding::Base64, 5), made(Encoding::Base64Url, 5));
    assert_eq!(
        BytesParser::new(Encoding::Base16),
        BytesParser::builder(Encoding::Base16).build().unwrap()
    );
    assert_ne!(
        BytesParser::new(Encoding::Base16),
        made(Encoding::Base16, 16 * MIB)
    );
    for text in ["", "AA", "AAAA"] {
        assert_eq!(
            BytesParser::new(Encoding::Base64).parse(text),
            made(Encoding::Base64, 16 * MIB).parse(text)
        );
    }
}

/// A parser with options is made where the program is compiled, and is held in a `static`.
#[test]
fn a_parser_and_a_builder_can_be_constants() {
    static KEY: BytesParser = match BytesParser::builder(Encoding::Base64Url).length(16).build() {
        Ok(parser) => parser,
        Err(_) => panic!("no such parser"),
    };
    // Each setter is a `const fn`, and so is `build`.
    static RANGE: BytesParser = match BytesParser::builder(Encoding::Base32)
        .min_length(1)
        .max_length(9)
        .length(5)
        .build()
    {
        Ok(parser) => parser,
        Err(_) => panic!("no such parser"),
    };
    const BUILDER: BytesParserBuilder = BytesParser::builder(Encoding::Base16)
        .min_length(2)
        .max_length(4)
        .length(3);
    assert!(RANGE.is_valid("MZXW6YTB"));
    assert!(!RANGE.is_valid("MZXW6==="));
    assert_eq!(
        BUILDER.build(),
        BytesParser::builder(Encoding::Base16)
            .min_length(2)
            .max_length(4)
            .length(3)
            .build()
    );
    const ANY: BytesParser = BytesParser::new(Encoding::Base32);
    assert!(KEY.parse("AAECAwQFBgcICQoLDA0ODw==").is_ok());
    assert!(KEY.parse("AAECAwQFBgcICQoLDA0=").is_err());
    assert!(ANY.is_valid("MZXW6YTB"));
}

/// The parsers of the encodings, and `Encoding`'s own reads, are one read.
#[test]
fn an_encodings_read_is_its_parser_with_no_option() {
    for &encoding in Encoding::ALL {
        let parser = BytesParser::new(encoding);
        for text in ["", "TWFu", "MZXW6===", "4d", "4D6", "====", "TQ=="] {
            assert_eq!(encoding.parse(text), parser.parse(text));
            assert_eq!(encoding.is_valid(text), parser.is_valid(text));
        }
    }
}

/// `is_valid` judges the options from the size alone, since a text that is read is ASCII: it
/// answers what `parse` does for texts of every width of UTF-8 and of ill-formed subparts, under
/// options that the text's size, its code points and its padding each decide.
#[test]
fn is_valid_answers_what_parse_does_under_every_option() {
    let pieces: [&[u8]; 9] = [
        b"A",
        b"=",
        b"AA",
        b"\xC3\xA9",
        b"\xE2\x82\xAC",
        b"\xF0\x9F\x98\x80",
        b"\xFF",
        b"\xE2\x82",
        b"QUJD",
    ];
    let mut texts: Vec<Vec<u8>> = vec![Vec::new(), b"QUJD".to_vec(), b"QQ==".to_vec()];
    for i in 0..300usize {
        let mut text = Vec::new();
        for j in 0..(i % 23) {
            text.extend_from_slice(pieces[(i * 7 + j * j + j / 3) % pieces.len()]);
        }
        texts.push(text);
    }
    for encoding in [
        Encoding::Base64,
        Encoding::Base64Url,
        Encoding::Base32,
        Encoding::Base16,
    ] {
        let mut parsers = vec![BytesParser::new(encoding)];
        for (min, max) in [(0, 0), (0, 1), (1, 3), (2, 9), (3, 3), (0, 100)] {
            parsers.push(
                BytesParser::builder(encoding)
                    .min_length(min)
                    .max_length(max)
                    .build()
                    .unwrap(),
            );
        }
        parsers.push(BytesParser::builder(encoding).length(3).build().unwrap());
        for parser in &parsers {
            for text in &texts {
                assert_eq!(
                    parser.is_valid(text),
                    parser.parse(text).is_ok(),
                    "{encoding:?}, {text:?}"
                );
            }
        }
    }
}
