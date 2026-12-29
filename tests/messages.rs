//! The messages and the `Debug` of the refusals, whole. A message is each port's own and is for
//! reading, but it holds nothing of the text, and a test that compared less would let a refused
//! byte into it.

use core::error::Error;

use ltr8_bytes::{BytesFormat, BytesParserError, Encoding};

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
        let refusal = BytesFormat::new(encoding).read(text).expect_err(text);
        assert_eq!(refusal.to_string(), message, "{text:?}");
        assert_eq!(format!("{refusal:?}"), debug, "{text:?}");
    }
}

/// A refusal of an option says which, and the number of octets counted. It holds no text.
#[test]
fn a_refusal_of_an_option_names_the_option_and_the_number() {
    let format = |min, max, length| {
        let mut builder = BytesFormat::builder().encoding(Encoding::Base64);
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
            format(Some(4), None, None),
            "TWE=",
            "2 octets are fewer than min_length, 4",
            "Length { constraint: MinLength, count: 2, bound: 4 }",
        ),
        (
            format(None, Some(1), None),
            "TWE=",
            "2 octets are more than max_length, 1",
            "Length { constraint: MaxLength, count: 2, bound: 1 }",
        ),
        (
            format(None, None, Some(3)),
            "TWE=",
            "2 octets are not the length, 3",
            "Length { constraint: Length, count: 2, bound: 3 }",
        ),
        // One octet is spoken of in the singular, and none in the plural.
        (
            format(Some(2), None, None),
            "TQ==",
            "1 octet is fewer than min_length, 2",
            "Length { constraint: MinLength, count: 1, bound: 2 }",
        ),
        (
            format(None, Some(0), None),
            "TQ==",
            "1 octet is more than max_length, 0",
            "Length { constraint: MaxLength, count: 1, bound: 0 }",
        ),
        (
            format(None, None, Some(2)),
            "TQ==",
            "1 octet is not the length, 2",
            "Length { constraint: Length, count: 1, bound: 2 }",
        ),
        (
            format(Some(1), None, None),
            "",
            "0 octets are fewer than min_length, 1",
            "Length { constraint: MinLength, count: 0, bound: 1 }",
        ),
    ];
    for (format, text, message, debug) in cases {
        let refusal = format.read(text).expect_err(text);
        assert_eq!(refusal.to_string(), message);
        assert_eq!(format!("{refusal:?}"), debug);
        // A write of the octets is refused with the same error, and the same message.
        let octets = BytesFormat::STANDARD.read(text).unwrap();
        assert_eq!(format.write(&mut String::new(), &octets), Err(refusal));
    }
}

/// Options that make no format say why, whole, and a format shows its options.
#[test]
fn a_build_refusal_says_why_and_a_format_shows_its_options() {
    let refusal = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .min_length(2)
        .max_length(1)
        .build()
        .unwrap_err();
    assert_eq!(refusal.to_string(), "min_length is above max_length");
    assert_eq!(
        format!("{refusal:?}"),
        "BuildError(\"min_length is above max_length\")"
    );
    for (encoding, name) in [(Encoding::Base32, "base32"), (Encoding::Base16, "base16")] {
        let with = |allow| {
            BytesFormat::builder()
                .encoding(encoding)
                .allow_missing_padding(allow)
                .build()
        };
        assert_eq!(
            with(true).unwrap_err().to_string(),
            format!(
                "allow_missing_padding is an option of base64 and base64url, and {name} does not \
                 take it"
            )
        );
        assert_eq!(with(false), Ok(BytesFormat::new(encoding)));
    }
    let format = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .min_length(2)
        .length(3)
        .build()
        .unwrap();
    assert_eq!(
        format!("{format:?}"),
        "BytesFormat { encoding: Base16, length: Some(3), min_length: 2, max_length: 134217728, \
         allow_missing_padding: false }"
    );
    assert_eq!(
        format!(
            "{:?}",
            BytesFormat::builder()
                .encoding(Encoding::Base32)
                .max_length(7)
        ),
        "BytesFormatBuilder { encoding: Base32, length: None, min_length: None, max_length: Some(7), \
         allow_missing_padding: false }"
    );
    assert_eq!(
        format!("{:?}", Encoding::ALL),
        "[Base64, Base64Url, Base32, Base16]"
    );
}

/// A refusal holds nothing of the text: texts made of a key and one fault, of every reason, in
/// every encoding, with octets that are no UTF-8 among the faults, each read plain and by a format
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
    let (mut syntax, mut constraint, mut writes) = (0, 0, 0);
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
        let formats = [
            BytesFormat::new(encoding),
            BytesFormat::builder()
                .encoding(encoding)
                .length(1)
                .build()
                .unwrap(),
            BytesFormat::builder()
                .encoding(encoding)
                .min_length(1000)
                .build()
                .unwrap(),
            BytesFormat::builder()
                .encoding(encoding)
                .max_length(1)
                .build()
                .unwrap(),
            BytesFormat::builder()
                .encoding(encoding)
                .min_length(1)
                .max_length(100_000)
                .build()
                .unwrap(),
        ];
        for text in &texts {
            for format in &formats {
                let Err(refusal) = format.read(text.as_slice()) else {
                    continue;
                };
                // The same refusal of the text as a `str`, and of its write as given.
                if let Ok(text) = std::str::from_utf8(text) {
                    assert_eq!(format.read(text), Err(refusal));
                    assert_eq!(format.write_str(&mut String::new(), text), Err(refusal));
                    writes += 1;
                }
                match refusal {
                    BytesParserError::Syntax { .. } => syntax += 1,
                    BytesParserError::Length { .. } => constraint += 1,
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
    assert!(
        syntax > 100 && constraint > 100 && writes > 100,
        "{syntax} {constraint} {writes}"
    );
    // A refused write of octets holds none of them: the octets of a key, past a bound.
    let key = b"secretKey123456";
    for &encoding in Encoding::ALL {
        let format = BytesFormat::builder()
            .encoding(encoding)
            .max_length(4)
            .build()
            .unwrap();
        let mut sink = Vec::new();
        let refusal = format.write(&mut sink, key).unwrap_err();
        assert!(sink.is_empty());
        let mut spelt = String::new();
        BytesFormat::new(encoding).write(&mut spelt, key).unwrap();
        assert!(refusal.source().is_none());
        for shown in [refusal.to_string(), format!("{refusal:?}")] {
            for run in key.windows(3).chain(spelt.as_bytes().windows(3)) {
                let held = shown.as_bytes().windows(3).any(|at| at == run);
                assert!(!held, "{shown:?} holds {run:?}");
            }
        }
    }
}
