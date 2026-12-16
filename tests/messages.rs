//! The messages and the `Debug` of the refusals, whole. A message is each port's own and is for
//! reading, but it holds nothing of the text, and a test that compared less would let a refused
//! byte into it.

use core::error::Error;

use ltr8_bytes::{BytesParser, BytesParserError, Encoding};

/// Each refusal of the syntax, by the text refused: its message, and its `Debug`.
#[test]
fn a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text() {
    let cases: [(Encoding, &str, &str, &str); 8] = [
        (
            Encoding::Base64,
            "TWE",
            "the text is not a whole number of quanta",
            "Syntax { reason: Length, index: None }",
        ),
        (
            Encoding::Base32,
            "MZXW6YT\u{e9}\u{e9}",
            "the text is not a whole number of quanta",
            "Syntax { reason: Length, index: None }",
        ),
        (
            Encoding::Base64,
            "TW$u",
            "no character of the alphabet at byte 2",
            "Syntax { reason: Character, index: Some(2) }",
        ),
        (
            Encoding::Base16,
            "4d\u{20ac}\u{20ac}",
            "no character of the alphabet at byte 2",
            "Syntax { reason: Character, index: Some(2) }",
        ),
        (
            Encoding::Base64Url,
            "TW=u",
            "padding cannot be at byte 2",
            "Syntax { reason: Padding, index: Some(2) }",
        ),
        (
            Encoding::Base32,
            "MZXW6YT\u{e9}",
            "no character of the alphabet at byte 7",
            "Syntax { reason: Character, index: Some(7) }",
        ),
        (
            Encoding::Base32,
            "MZXW6Y==",
            "padding cannot be at byte 6",
            "Syntax { reason: Padding, index: Some(6) }",
        ),
        (
            Encoding::Base64,
            "TQ==TQ==",
            "a character after the padding at byte 4",
            "Syntax { reason: Trailing, index: Some(4) }",
        ),
    ];
    for (encoding, text, message, debug) in cases {
        let refusal = encoding.parse(text).expect_err(text);
        assert_eq!(refusal.to_string(), message, "{text:?}");
        assert_eq!(format!("{refusal:?}"), debug, "{text:?}");
    }
}

/// A refusal of an option says which, and the number of octets counted. It holds no text.
#[test]
fn a_refusal_of_an_option_names_the_option_and_the_number() {
    let parser = |min, max, length| {
        let mut builder = BytesParser::builder(Encoding::Base64);
        if let Some(min) = min {
            builder = builder.min_length(min);
        }
        if let Some(max) = max {
            builder = builder.max_length(max);
        }
        if let Some(length) = length {
            builder = builder.length(length);
        }
        builder.build().unwrap()
    };
    let cases = [
        (
            parser(Some(4), None, None),
            "TWE=",
            "2 octets are fewer than min_length",
            "Constraint { constraint: MinLength, count: 2, bound: Some(4) }",
        ),
        (
            parser(None, Some(1), None),
            "TWE=",
            "2 octets are more than max_length",
            "Constraint { constraint: MaxLength, count: 2, bound: Some(1) }",
        ),
        (
            parser(None, None, Some(3)),
            "TWE=",
            "2 octets are not the length",
            "Constraint { constraint: Length, count: 2, bound: Some(3) }",
        ),
    ];
    for (parser, text, message, debug) in cases {
        let refusal = parser.parse(text).expect_err(text);
        assert_eq!(refusal.to_string(), message);
        assert_eq!(format!("{refusal:?}"), debug);
    }
}

/// Options that make no parser say why, whole, and a parser shows its options.
#[test]
fn a_build_refusal_says_why_and_a_parser_shows_its_options() {
    let refusal = BytesParser::builder(Encoding::Base16)
        .min_length(2)
        .max_length(1)
        .build()
        .unwrap_err();
    assert_eq!(refusal.to_string(), "min_length is above max_length");
    assert_eq!(
        format!("{refusal:?}"),
        "BuildError(\"min_length is above max_length\")"
    );
    let parser = BytesParser::builder(Encoding::Base16)
        .min_length(2)
        .length(3)
        .build()
        .unwrap();
    assert_eq!(
        format!("{parser:?}"),
        "BytesParser { encoding: Base16, length: Some(3), min_length: Some(2), max_length: None }"
    );
    assert_eq!(
        format!("{:?}", BytesParser::builder(Encoding::Base32).max_length(7)),
        "BytesParserBuilder { parser: BytesParser { encoding: Base32, length: None, min_length: None, max_length: Some(7) } }"
    );
    assert_eq!(
        format!("{:?}", Encoding::ALL),
        "[Base64, Base64Url, Base32, Base16]"
    );
}

/// A refusal holds nothing of the text: texts made of a key and one fault, of every reason, in
/// every encoding, with octets that are no UTF-8 among the faults, each read plain and by a parser
/// of each option. No run of three bytes of the text, and no single fault, is in the message or the
/// `Debug`, and no refusal has a source.
#[test]
fn a_refusal_holds_nothing_of_the_text_on_every_path() {
    let keys = [
        (Encoding::Base64, "c2VjcmV0S2V5MTIzNDU2"),
        (Encoding::Base64Url, "c2VjcmV0LV9LZXk-Pz8_"),
        (Encoding::Base32, "ONSWG4TFOQWWK6ZRGI2TK==="),
        (Encoding::Base16, "7365637265744b6579313233"),
    ];
    let faults: [&[u8]; 9] = [
        b"$",
        "\u{e9}".as_bytes(),
        "\u{1F600}".as_bytes(),
        b"\xFF",
        b"\xE2\x82",
        b"\xED\xA0\x80",
        b"\n",
        b"=",
        b"A=",
    ];
    let (mut syntax, mut constraint) = (0, 0);
    for (encoding, key) in keys {
        let key = key.as_bytes();
        let mut texts: Vec<Vec<u8>> = vec![
            [key, b"A"].concat(),
            key[..key.len() - 1].to_vec(),
            [key, b"="].concat(),
            [key, b"=A"].concat(),
            [&key[..16], b"AAAAAA=="].concat(),
            [&key[..key.len() - 4], b"AA==", key].concat(),
        ];
        for fault in faults {
            texts.push([&key[..3], fault, &key[4..]].concat());
            texts.push([key, fault, key].concat());
            texts.push([&key[..3], fault, &key[3..]].concat());
        }
        let parsers = [
            BytesParser::new(encoding),
            BytesParser::builder(encoding).length(1).build().unwrap(),
            BytesParser::builder(encoding)
                .min_length(1000)
                .build()
                .unwrap(),
            BytesParser::builder(encoding)
                .max_length(1)
                .build()
                .unwrap(),
            BytesParser::builder(encoding)
                .min_length(1)
                .max_length(100_000)
                .build()
                .unwrap(),
        ];
        for text in &texts {
            for parser in &parsers {
                let Err(refusal) = parser.parse(text.as_slice()) else {
                    continue;
                };
                match refusal {
                    BytesParserError::Syntax { .. } => syntax += 1,
                    BytesParserError::Constraint { .. } => constraint += 1,
                    _ => panic!("{refusal:?}"),
                }
                assert!(refusal.source().is_none(), "{text:?}");
                for shown in [refusal.to_string(), format!("{refusal:?}")] {
                    for run in text.windows(3) {
                        assert!(
                            !shown.as_bytes().windows(3).any(|at| at == run),
                            "{text:?}: {shown:?} holds {run:?}"
                        );
                    }
                    for fault in [&b"$"[..], b"\xFF", b"\n", b"="] {
                        let held = shown.as_bytes().windows(fault.len()).any(|at| at == fault);
                        assert!(!held, "{text:?}: {shown:?} holds {fault:?}");
                    }
                    assert!(shown.is_ascii());
                }
            }
        }
    }
    assert!(syntax > 100 && constraint > 100, "{syntax} {constraint}");
}
