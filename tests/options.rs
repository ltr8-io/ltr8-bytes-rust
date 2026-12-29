//! The options: which make a format, how they are judged, and what a format is.

use ltr8_bytes::{BytesFormat, BytesFormatBuilder, BytesParserError, Constraint, Encoding};

const MIB: u64 = 1024 * 1024;

fn built(
    options: impl Fn(ltr8_bytes::BytesFormatBuilder) -> ltr8_bytes::BytesFormatBuilder,
) -> Result<BytesFormat, String> {
    options(BytesFormat::builder().encoding(Encoding::Base64))
        .build()
        .map_err(|e| e.to_string())
}

/// Options that admit nothing make no format, and the message says which, first of the three
/// judged: a number above 128 MiB, a `min_length` above the `max_length`, a `length` outside them.
#[test]
fn options_that_admit_nothing_make_no_format() {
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
            built(|b| b.max_length(u64::MAX)),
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

/// An option is a `u64`, and one past 32 bits is above 128 MiB, and refused, on every target.
#[test]
fn an_option_past_32_bits_is_refused_and_not_cut() {
    for number in [1u64 << 32, (1 << 32) + 5, u64::MAX] {
        for refused in [
            built(|b| b.length(number)),
            built(|b| b.min_length(number)),
            built(|b| b.max_length(number)),
        ] {
            assert!(refused.is_err(), "{number}");
        }
    }
}

/// Options that admit something make a format, at the edges of what they may be.
#[test]
fn options_that_admit_something_make_a_format() {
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
    let both = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .min_length(3)
        .max_length(6)
        .length(4)
        .build()
        .unwrap();
    let octets = |n: u64| vec![0; usize::try_from(n).expect("a size of memory")];
    assert_eq!(violation(&both, &octets(2)), Some(Constraint::MinLength));
    assert_eq!(violation(&both, &octets(3)), Some(Constraint::Length));
    assert_eq!(violation(&both, &octets(4)), None);
    assert_eq!(violation(&both, &octets(5)), Some(Constraint::Length));
    assert_eq!(violation(&both, &octets(7)), Some(Constraint::MaxLength));
    let exact = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .length(4)
        .build()
        .unwrap();
    assert_eq!(violation(&exact, &octets(3)), Some(Constraint::Length));
    assert_eq!(violation(&exact, &octets(5)), Some(Constraint::Length));
    // `max_length` has no default where `length` is set, and has one where it is not.
    assert_eq!(violation(&exact, &[]), Some(Constraint::Length));
    let default = BytesFormat::new(Encoding::Base16);
    assert_eq!(violation(&default, &octets(16 * MIB)), None);
    assert_eq!(
        violation(&default, &octets(16 * MIB + 1)),
        Some(Constraint::MaxLength)
    );
    let long = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .length(20 * MIB)
        .build()
        .unwrap();
    assert_eq!(violation(&long, &octets(20 * MIB)), None);
    let min = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .min_length(1)
        .build()
        .unwrap();
    assert_eq!(violation(&min, &[]), Some(Constraint::MinLength));
    assert_eq!(
        violation(&min, &octets(16 * MIB + 1)),
        Some(Constraint::MaxLength)
    );
}

/// The options are judged from the size of the text, before any character, and the refusal says
/// the number counted.
#[test]
fn the_options_are_judged_before_the_form_from_the_size() {
    let refused = |format: &BytesFormat, text: &str| match format.read(text) {
        Err(BytesParserError::Length {
            constraint, count, ..
        }) => Some((constraint, count)),
        _ => None,
    };
    let two = BytesFormat::builder()
        .encoding(Encoding::Base64)
        .length(2)
        .build()
        .unwrap();
    assert_eq!(refused(&two, "TWE="), None);
    // `TW$=` is of 3 characters and counts 2: refused for its `$`, and for its length at 3.
    assert_eq!(refused(&two, "TW$="), None);
    assert!(matches!(
        two.read("TW$="),
        Err(BytesParserError::Syntax { .. })
    ));
    let three = BytesFormat::builder()
        .encoding(Encoding::Base64)
        .length(3)
        .build()
        .unwrap();
    assert_eq!(refused(&three, "TW$="), Some((Constraint::Length, 2)));
    // Padding is counted to two in base64, six in base32 and none in base16.
    assert_eq!(refused(&three, "===="), Some((Constraint::Length, 1)));
    assert_eq!(refused(&three, "======"), None);
    let one = BytesFormat::builder()
        .encoding(Encoding::Base32)
        .length(1)
        .build()
        .unwrap();
    assert_eq!(refused(&one, "========"), None);
    assert_eq!(refused(&one, "=========="), Some((Constraint::Length, 2)));
    assert_eq!(
        refused(&one, "$$$$$$$$$$$$$$$="),
        Some((Constraint::Length, 9))
    );
    let none = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .length(0)
        .build()
        .unwrap();
    assert_eq!(refused(&none, "=="), Some((Constraint::Length, 1)));
    // A refused text is of the size of its code points, which are fewer than its bytes.
    let six = BytesFormat::builder()
        .encoding(Encoding::Base64)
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
            matches!(six.read(text), Err(BytesParserError::Syntax { .. })),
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
            let format = BytesFormat::builder()
                .encoding(Encoding::Base16)
                .max_length(m as u64)
                .build()
                .unwrap();
            for (n, over) in [
                (2 * m, false),
                (2 * m + 1, false),
                (2 * m + 2, true),
                (2 * m + 3, true),
            ] {
                let text = one.repeat(n);
                let refused = match format.read(&text) {
                    Err(BytesParserError::Length {
                        constraint, count, ..
                    }) => Some((constraint, count)),
                    _ => None,
                };
                let want = over.then_some((Constraint::MaxLength, (n * 4 / 8) as u64));
                assert_eq!(refused, want, "{name} x {n}, max_length {m}");
                assert!(!over || !format.is_valid(&text), "{name} x {n}");
            }
        }
    }
    let exact = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .length(2)
        .build()
        .unwrap();
    for (_, one) in characters {
        for (n, over) in [(3usize, true), (4, false), (5, false), (7, true), (8, true)] {
            let refused = matches!(
                exact.read(&one.repeat(n)),
                Err(BytesParserError::Length { .. })
            );
            assert_eq!(refused, over, "{one:02X?} x {n}");
        }
    }
}

/// A setter called twice keeps the second.
#[test]
fn an_option_given_twice_is_the_second() {
    let twice = BytesFormat::builder()
        .encoding(Encoding::Base32)
        .max_length(1)
        .max_length(5)
        .length(2)
        .length(3);
    let once = BytesFormat::builder()
        .encoding(Encoding::Base32)
        .max_length(5)
        .length(3);
    assert_eq!(twice.build(), once.build());
}

/// Two formats are equal when they hold the same encoding and options in force, so that one that
/// states the default is one that does not, and admits the same texts.
#[test]
fn two_formats_are_equal_when_they_hold_the_same_options() {
    let made = |encoding, max| {
        BytesFormat::builder()
            .encoding(encoding)
            .max_length(max)
            .build()
            .unwrap()
    };
    assert_eq!(made(Encoding::Base64, 5), made(Encoding::Base64, 5));
    assert_ne!(made(Encoding::Base64, 5), made(Encoding::Base64, 6));
    assert_ne!(made(Encoding::Base64, 5), made(Encoding::Base64Url, 5));
    assert_eq!(
        BytesFormat::new(Encoding::Base16),
        BytesFormat::builder()
            .encoding(Encoding::Base16)
            .build()
            .unwrap()
    );
    assert_eq!(
        BytesFormat::new(Encoding::Base16),
        made(Encoding::Base16, 16 * MIB)
    );
    assert_eq!(
        BytesFormat::new(Encoding::Base64),
        BytesFormat::builder().min_length(0).build().unwrap()
    );
    assert_ne!(
        BytesFormat::new(Encoding::Base64),
        BytesFormat::builder()
            .allow_missing_padding(true)
            .build()
            .unwrap()
    );
    // Where `length` is set, the most in force is 128 MiB, given or not.
    assert_eq!(
        BytesFormat::builder().length(3).build(),
        BytesFormat::builder()
            .length(3)
            .max_length(128 * MIB)
            .build()
    );
    assert_eq!(BytesFormat::default(), BytesFormat::STANDARD);
    assert_eq!(BytesFormat::STANDARD, BytesFormat::new(Encoding::Base64));
}

/// The accessors answer the options in force, and a format built again from them is equal to the
/// first.
#[test]
fn a_format_built_again_from_its_accessors_is_equal() {
    let formats = [
        BytesFormat::STANDARD,
        BytesFormat::new(Encoding::Base32),
        BytesFormat::builder().length(16).build().unwrap(),
        BytesFormat::builder()
            .encoding(Encoding::Base64Url)
            .min_length(2)
            .max_length(9)
            .allow_missing_padding(true)
            .build()
            .unwrap(),
        BytesFormat::builder()
            .encoding(Encoding::Base16)
            .min_length(3)
            .length(5)
            .build()
            .unwrap(),
    ];
    for format in formats {
        let mut builder = BytesFormat::builder()
            .encoding(format.encoding())
            .min_length(format.min_length())
            .max_length(format.max_length())
            .allow_missing_padding(format.allow_missing_padding());
        if let Some(length) = format.length() {
            builder = builder.length(length);
        }
        assert_eq!(builder.build(), Ok(format));
    }
    let standard = BytesFormat::STANDARD;
    assert_eq!(
        (
            standard.encoding(),
            standard.length(),
            standard.min_length(),
            standard.max_length(),
            standard.allow_missing_padding()
        ),
        (Encoding::Base64, None, 0, 16 * MIB, false)
    );
    assert_eq!(
        BytesFormat::builder()
            .length(16)
            .build()
            .unwrap()
            .max_length(),
        128 * MIB
    );
}

/// A format with options is made where the program is compiled, and is held in a `static`.
#[test]
fn a_format_and_a_builder_can_be_constants() {
    static KEY: BytesFormat = match BytesFormat::builder()
        .encoding(Encoding::Base64Url)
        .length(16)
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    // Each setter is a `const fn`, and so is `build`.
    static RANGE: BytesFormat = match BytesFormat::builder()
        .encoding(Encoding::Base32)
        .min_length(1)
        .max_length(9)
        .length(5)
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    const BUILDER: BytesFormatBuilder = BytesFormat::builder()
        .encoding(Encoding::Base16)
        .min_length(2)
        .max_length(4)
        .length(3);
    assert!(RANGE.is_valid("MZXW6YTB"));
    assert!(!RANGE.is_valid("MZXW6==="));
    assert_eq!(
        BUILDER.build(),
        BytesFormat::builder()
            .encoding(Encoding::Base16)
            .min_length(2)
            .max_length(4)
            .length(3)
            .build()
    );
    const ANY: BytesFormat = BytesFormat::new(Encoding::Base32);
    assert!(KEY.read("AAECAwQFBgcICQoLDA0ODw==").is_ok());
    assert!(KEY.read("AAECAwQFBgcICQoLDA0=").is_err());
    assert!(ANY.is_valid("MZXW6YTB"));
}

/// The option of length that the octets break, by the format's write.
fn violation(format: &BytesFormat, octets: &[u8]) -> Option<Constraint> {
    if format.is_writable(octets) {
        return None;
    }
    match format.write(&mut String::new(), octets) {
        Err(BytesParserError::Length { constraint, .. }) => Some(constraint),
        other => panic!("a write refused for no length: {other:?}"),
    }
}

/// The cases the hub's suite gained after the commit this branch's reader pins, at the hub's `main`
/// `7fbb08b`, which that reader cannot read: a text of nine code points that ends in a run of `=`
/// too long for its encoding, under a bound its count passes and one it breaks, and a
/// `min_length` alone at 128 MiB and either side, above the default `max_length`.
#[test]
fn the_cases_the_suite_gained_after_the_pin_are_answered() {
    use ltr8_bytes::Reason;
    // The encoding, its count of "AAA======", and the bound of max_length its reason passes.
    let counts = [
        (Encoding::Base64, 5, 5),
        (Encoding::Base64Url, 5, 5),
        (Encoding::Base32, 1, 1),
        (Encoding::Base16, 4, 4),
    ];
    for (encoding, count, passed) in counts {
        let with = |options: fn(BytesFormatBuilder, u64) -> BytesFormatBuilder, n| {
            options(BytesFormat::builder().encoding(encoding), n)
                .build()
                .unwrap()
                .read("AAA======")
        };
        let syntax = with(|b, n| b.max_length(n), passed);
        assert!(
            matches!(
                syntax,
                Err(BytesParserError::Syntax {
                    reason: Reason::Length,
                    ..
                })
            ),
            "{encoding:?} {syntax:?}"
        );
        for (options, constraint, bound) in [
            (
                (|b, n| b.length(n)) as fn(BytesFormatBuilder, u64) -> BytesFormatBuilder,
                Constraint::Length,
                count + 1,
            ),
            (|b, n| b.max_length(n), Constraint::MaxLength, count - 1),
        ] {
            let refused = with(options, bound);
            assert!(
                matches!(
                    refused,
                    Err(BytesParserError::Length { constraint: c, count: n, bound: b, .. })
                        if c == constraint && n == count && b == bound
                ),
                "{encoding:?} {refused:?}"
            );
        }
        for min in [128 * MIB - 1, 128 * MIB, 128 * MIB + 1] {
            let made = BytesFormat::builder()
                .encoding(encoding)
                .min_length(min)
                .build();
            assert!(made.is_err(), "{encoding:?} {min}");
        }
    }
}
