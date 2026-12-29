//! The format's reads and writes: that they agree, that a write is held to the options as a read
//! is, that what is written reads back, and the hub's table of missing padding.

use ltr8_bytes::{BytesFormat, BytesParserError, Constraint, Encoding, Reason};

/// A source of numbers that is the same in every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The formats a test asks: of every encoding, with and without each option.
fn formats() -> Vec<BytesFormat> {
    let mut formats = Vec::new();
    for &encoding in Encoding::ALL {
        let base = BytesFormat::builder().encoding(encoding);
        let missing = matches!(encoding, Encoding::Base64 | Encoding::Base64Url);
        for builder in [
            base,
            base.min_length(3),
            base.max_length(5),
            base.min_length(2).max_length(7),
            base.length(4),
            base.max_length(0),
        ] {
            formats.push(builder.build().unwrap());
            if missing {
                formats.push(builder.allow_missing_padding(true).build().unwrap());
            }
        }
    }
    formats
}

/// What a format writes of octets that its options admit, it reads back to the same octets, into
/// a `String` and a `Vec<u8>` alike; and octets its options refuse it refuses to write, with the
/// error the read of their text gives, and writes nothing.
#[test]
fn what_a_format_writes_it_reads_back_and_what_it_refuses_to_read_it_refuses_to_write() {
    let mut random = Random(0x5eed_0001);
    let wide = |encoding| {
        BytesFormat::builder()
            .encoding(encoding)
            .max_length(128 << 20)
            .build()
            .unwrap()
    };
    for format in formats() {
        for size in 0..40 {
            let octets: Vec<u8> = (0..size).map(|_| random.next() as u8).collect();
            let mut text = String::from("ab");
            let mut bytes = b"ab".to_vec();
            let written = format.write(&mut text, &octets);
            assert_eq!(format.write(&mut bytes, &octets), written);
            assert_eq!(format.is_writable(&octets), written.is_ok());
            assert_eq!(text.as_bytes(), bytes);
            let mut spelt = String::new();
            wide(format.encoding()).write(&mut spelt, &octets).unwrap();
            match written {
                Ok(()) => {
                    assert_eq!(&text[2..], spelt, "{format:?}");
                    assert_eq!(format.read(&text[2..]), Ok(octets), "{format:?}");
                }
                Err(refusal) => {
                    assert_eq!(text, "ab", "a refused write appends nothing");
                    assert_eq!(format.read(&spelt), Err(refusal), "{format:?}");
                    assert!(matches!(refusal, BytesParserError::Length { count, .. }
                        if count == size as u64));
                }
            }
        }
    }
}

/// Every read of a format answers alike of a text, over generated texts of every encoding: the
/// octets, the quiet read, the text as given, the octets handed to a function, the octets
/// appended, the check; and `write_str` writes the text that `read_str` reads, and refuses the
/// rest with the same error.
#[test]
fn every_read_of_a_text_answers_alike_and_write_str_goes_with_read_str() {
    let alphabet: &[&[u8]] = &[
        b"A",
        b"Q",
        b"z",
        b"0",
        b"+",
        b"/",
        b"-",
        b"_",
        b"=",
        b"$",
        b" ",
        b"7",
        b"f",
        b"F",
        "\u{e9}".as_bytes(),
        b"\xFF",
    ];
    let mut random = Random(0x5eed_0002);
    for format in formats() {
        for _ in 0..400 {
            let mut text = Vec::new();
            for _ in 0..random.below(14) {
                text.extend_from_slice(alphabet[random.below(alphabet.len())]);
            }
            let read = format.read(&text);
            let verdict = read.as_ref().map(|_| ()).map_err(|error| *error);
            assert_eq!(format.try_read(&text), read.clone().ok());
            assert_eq!(format.is_valid(&text), read.is_ok());
            assert_eq!(format.read_str(&text).map(|_| ()), verdict);
            assert_eq!(format.try_read_str(&text).is_some(), read.is_ok());
            assert_eq!(format.read_value(&text, |octets| octets), read);
            assert_eq!(
                format.try_read_value(&text, |octets| octets),
                read.clone().ok()
            );
            let mut into = b"xy".to_vec();
            assert_eq!(format.read_into(&mut into, &text), verdict);
            let mut want = b"xy".to_vec();
            want.extend(read.as_deref().unwrap_or_default());
            assert_eq!(into, want);
            let mut quiet = b"xy".to_vec();
            assert_eq!(format.try_read_into(&mut quiet, &text), read.is_ok());
            assert_eq!(quiet, want);
            if let Ok(text) = std::str::from_utf8(&text) {
                let mut sink = String::from("ab");
                assert_eq!(format.write_str(&mut sink, text), verdict);
                assert_eq!(format.is_writable_str(text), read.is_ok());
                let want = if read.is_ok() {
                    format!("ab{text}")
                } else {
                    "ab".into()
                };
                assert_eq!(sink, want);
            }
        }
    }
}

/// The text as given is the caller's own, borrowed, and nothing is copied.
#[test]
fn the_text_as_given_is_borrowed_from_the_caller() {
    let given = String::from("TWFuTQ==");
    let text = BytesFormat::STANDARD.read_str(&given).unwrap();
    assert!(std::ptr::eq(text.as_ptr(), given.as_ptr()));
    assert_eq!(text.len(), given.len());
    let bytes = given.as_bytes();
    let slice = BytesFormat::STANDARD.read_str(&bytes[0..4]).unwrap();
    assert!(std::ptr::eq(slice.as_ptr(), bytes.as_ptr()));
    assert_eq!(slice, "TWFu");
}

/// The value function is called once for a text read, and never for one refused.
#[test]
fn the_value_function_is_called_once_and_never_for_a_refusal() {
    let mut calls = 0;
    let read = BytesFormat::STANDARD.read_value("TWFu", |octets| {
        calls += 1;
        octets.len()
    });
    assert_eq!((read, calls), (Ok(3), 1));
    let refused = BytesFormat::STANDARD.read_value("TWF$", |_| {
        calls += 1;
    });
    assert!(refused.is_err());
    assert!(
        BytesFormat::STANDARD
            .try_read_value("TWF$", |_| calls += 1)
            .is_none()
    );
    assert_eq!(calls, 1);
}

/// The hub's table of what a text answers after the whole quantum `TWFu`, with
/// `allow_missing_padding` unset and set, in base64 and base64url, from its README, Missing
/// padding.
#[test]
fn the_table_of_missing_padding_is_answered() {
    enum Said {
        Octets(&'static str),
        Length,
        At(Reason, usize),
    }
    use Said::{At, Length, Octets};
    let table = [
        ("TWFu", Octets("4d616e"), Octets("4d616e")),
        ("TWFu=", Length, At(Reason::Padding, 4)),
        ("TWFu==", Length, At(Reason::Padding, 4)),
        ("TWFu===", Length, At(Reason::Padding, 4)),
        ("TWFuT", Length, Length),
        ("TWFuT=", Length, At(Reason::Padding, 5)),
        ("TWFuT==", Length, At(Reason::Padding, 5)),
        ("TWFuT===", At(Reason::Padding, 5), At(Reason::Padding, 5)),
        ("TWFuTQ", Length, Octets("4d616e4d")),
        ("TWFuTQ=", Length, Octets("4d616e4d")),
        ("TWFuTQ==", Octets("4d616e4d"), Octets("4d616e4d")),
        ("TWFuTQ===", Length, At(Reason::Trailing, 8)),
        ("TWFuTR", Length, Octets("4d616e4d")),
        ("TWFuTR=", Length, Octets("4d616e4d")),
        ("TWFuTR==", Octets("4d616e4d"), Octets("4d616e4d")),
        ("TWFuTWE", Length, Octets("4d616e4d61")),
        ("TWFuTWE=", Octets("4d616e4d61"), Octets("4d616e4d61")),
        ("TWFuTWE==", Length, At(Reason::Trailing, 8)),
        ("TWFuTWE===", Length, At(Reason::Trailing, 8)),
        ("TWFuTWF", Length, Octets("4d616e4d61")),
        ("TWFuTWF=", Octets("4d616e4d61"), Octets("4d616e4d61")),
        ("TWFuTQ=A", At(Reason::Padding, 6), At(Reason::Padding, 6)),
        ("TWFuTQ=$", At(Reason::Padding, 6), At(Reason::Padding, 6)),
        (
            "TWFuTWE=TWFu",
            At(Reason::Trailing, 8),
            At(Reason::Trailing, 8),
        ),
        ("TWFu$", Length, Length),
        ("TWFu$=", Length, At(Reason::Character, 4)),
        ("TWFuT$", Length, At(Reason::Character, 5)),
        ("$WFuT", Length, Length),
        ("$WFuTQ", Length, At(Reason::Character, 0)),
    ];
    let hex = |octets: &[u8]| {
        let mut text = String::new();
        BytesFormat::new(Encoding::Base16)
            .write(&mut text, octets)
            .unwrap();
        text
    };
    for encoding in [Encoding::Base64, Encoding::Base64Url] {
        let unset = BytesFormat::new(encoding);
        let set = BytesFormat::builder()
            .encoding(encoding)
            .allow_missing_padding(true)
            .build()
            .unwrap();
        for (text, off, on) in &table {
            for (format, said) in [(unset, off), (set, on)] {
                let read = format.read(text);
                match (said, &read) {
                    (Octets(want), Ok(octets)) => assert_eq!(hex(octets), *want, "{text}"),
                    (Length, Err(BytesParserError::Syntax { reason, index, .. })) => {
                        assert_eq!((*reason, *index), (Reason::Length, None), "{text}");
                    }
                    (At(want, at), Err(BytesParserError::Syntax { reason, index, .. })) => {
                        assert_eq!((*reason, *index), (*want, Some(*at)), "{text}");
                    }
                    _ => panic!("{text}, {format:?}: {read:?}"),
                }
            }
        }
    }
    // The empty text is no octets, and a write pads always.
    let set = BytesFormat::builder()
        .allow_missing_padding(true)
        .build()
        .unwrap();
    assert_eq!(set.read(""), Ok(Vec::new()));
    let mut text = String::new();
    set.write(&mut text, b"M").unwrap();
    assert_eq!(text, "TQ==");
}

/// Missing padding counts the octets of a text as its padded quantum holds them, for the options
/// of length.
#[test]
fn missing_padding_is_counted_as_the_padded_quantum() {
    let one = BytesFormat::builder()
        .allow_missing_padding(true)
        .length(1)
        .build()
        .unwrap();
    for text in ["TQ", "TQ=", "TQ=="] {
        assert_eq!(one.read(text), Ok(b"M".to_vec()), "{text}");
    }
    assert!(matches!(
        one.read("TWE"),
        Err(BytesParserError::Length {
            constraint: Constraint::Length,
            count: 2,
            bound: 1,
            ..
        })
    ));
}

/// What a caller hands a write is written as the hub says, or refused, and nothing panics: no
/// octets, every octet value, the format of no option however it is made, a sink that already
/// holds text beyond ASCII or bytes that are no UTF-8, and a text to write that is not of the
/// encoding. A write appends after what the sink holds and changes none of it, and a refused write
/// leaves the sink as it was given.
#[test]
fn what_a_caller_hands_a_write_is_written_or_refused_as_the_hub_says() {
    // The format of no option is the same, made by any of the four ways.
    let built = BytesFormat::builder().build().unwrap();
    assert_eq!(built, BytesFormat::STANDARD);
    assert_eq!(BytesFormat::default(), BytesFormat::STANDARD);
    assert_eq!(BytesFormat::new(Encoding::Base64), BytesFormat::STANDARD);
    let every_value: Vec<u8> = (0..=255).collect();
    let small = |encoding| {
        BytesFormat::builder()
            .encoding(encoding)
            .max_length(0)
            .build()
            .unwrap()
    };
    for &encoding in Encoding::ALL {
        let format = BytesFormat::new(encoding);
        for octets in [&[][..], &every_value, &[0], &[255; 7]] {
            // A sink of text beyond ASCII, and one of bytes that are no UTF-8.
            let mut text = String::from("\u{e9}\u{1F600}");
            let mut bytes = b"\xFF\xED\xA0\x80".to_vec();
            format.write(&mut text, octets).unwrap();
            format.write(&mut bytes, octets).unwrap();
            let written = text.strip_prefix("\u{e9}\u{1F600}").expect("what it held");
            assert_eq!(
                bytes.strip_prefix(b"\xFF\xED\xA0\x80"),
                Some(written.as_bytes())
            );
            assert_eq!(written.is_empty(), octets.is_empty());
            assert_eq!(format.read(written).as_deref(), Ok(octets), "{encoding:?}");
            assert!(format.is_writable(octets));
            // Refused, the sinks are as they were given.
            let small = small(encoding);
            let (held_text, held_bytes) = (text.clone(), bytes.clone());
            let refused = small.write(&mut text, octets);
            assert_eq!(refused.is_err(), !octets.is_empty());
            assert_eq!(small.write(&mut bytes, octets), refused);
            if refused.is_err() {
                assert_eq!((&text, &bytes), (&held_text, &held_bytes));
                assert!(!small.is_writable(octets));
            }
        }
        // A text to write that is not of the encoding is refused as its read is, and the sinks
        // are as they were given; the empty text is written as nothing.
        for given in ["", "\u{e9}", "\u{1F600}AAA", "TQ", "TWFu\n", "TWFu=", "$$"] {
            let read = format.read(given).map(|_| ());
            let mut text = String::from("\u{e9}");
            let mut bytes = b"\xFF".to_vec();
            assert_eq!(format.write_str(&mut text, given), read, "{given:?}");
            assert_eq!(format.write_str(&mut bytes, given), read, "{given:?}");
            assert_eq!(format.is_writable_str(given), read.is_ok());
            let (want_text, want_bytes) = if read.is_ok() {
                (
                    format!("\u{e9}{given}"),
                    [b"\xFF", given.as_bytes()].concat(),
                )
            } else {
                ("\u{e9}".into(), b"\xFF".to_vec())
            };
            assert_eq!((text, bytes), (want_text, want_bytes), "{given:?}");
        }
    }
}
