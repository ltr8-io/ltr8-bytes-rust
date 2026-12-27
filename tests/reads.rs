//! What the suite cannot hold: octets that are no UTF-8, a range of a larger text, and the
//! writer's answer for every length of octets.

use ltr8_bytes::{BytesFormat, BytesParserError, Encoding, Reason};

fn refusal(encoding: Encoding, text: &[u8]) -> (Reason, Option<usize>) {
    match BytesFormat::new(encoding).read(text) {
        Err(BytesParserError::Syntax { reason, index, .. }) => (reason, index),
        other => panic!("{text:?}: {other:?}"),
    }
}

/// Octets that are no UTF-8 are judged by the same count as a text: each maximal subpart of an
/// ill-formed sequence (Unicode section 3.9) is one character, so that `E2 82` is one, and `ED A0
/// 80`, the octets of an encoded surrogate, three.
#[test]
fn octets_that_are_no_utf8_are_counted_as_the_contract_says() {
    use Reason::{Character, Length};
    // Four octets that continue nothing are four characters: the length is whole, and each is
    // outside.
    assert_eq!(refusal(Encoding::Base64, &[0x80; 4]), (Character, Some(0)));
    assert_eq!(refusal(Encoding::Base16, &[0xBF; 6]), (Character, Some(0)));
    assert_eq!(refusal(Encoding::Base64, &[0xFF; 4]), (Character, Some(0)));
    assert_eq!(refusal(Encoding::Base64Url, &[0xC0; 3]), (Length, None));
    // BF alone is one character, so the length is not whole, and a fifth octet breaks it.
    assert_eq!(refusal(Encoding::Base64, b"TWFu\x80"), (Length, None));
    assert_eq!(refusal(Encoding::Base64, b"TWF\x80"), (Character, Some(3)));
    assert_eq!(refusal(Encoding::Base64, b"TW\x80Fu"), (Length, None));
    assert_eq!(refusal(Encoding::Base64, b"TW\x80F"), (Character, Some(2)));
    assert_eq!(refusal(Encoding::Base64, b"TWF\xFF\x80"), (Length, None));
    // One that begins a character and is cut is one subpart, with what it holds of it.
    assert_eq!(refusal(Encoding::Base64, b"TWF\xC3"), (Character, Some(3)));
    assert_eq!(
        refusal(Encoding::Base64, b"TWF\xE2\x82"),
        (Character, Some(3))
    );
    assert_eq!(refusal(Encoding::Base64, b"TW\xE2\x82"), (Length, None));
    assert_eq!(
        refusal(Encoding::Base64, b"TWF\xF0\x9F\x98"),
        (Character, Some(3))
    );
    // An encoded surrogate is three, and an overlong form two.
    assert_eq!(
        refusal(Encoding::Base64, b"T\xED\xA0\x80"),
        (Character, Some(1))
    );
    assert_eq!(refusal(Encoding::Base64, b"TW\xED\xA0\x80"), (Length, None));
    assert_eq!(
        refusal(Encoding::Base64, b"TW\xC0\x80"),
        (Character, Some(2))
    );
    assert_eq!(refusal(Encoding::Base64, b"T\xC0\x80"), (Length, None));
    assert_eq!(
        refusal(Encoding::Base32, b"MZXW6YT\xC3"),
        (Character, Some(7))
    );
    assert_eq!(
        refusal(Encoding::Base32, b"MZXW6YT\x80"),
        (Character, Some(7))
    );
    assert_eq!(refusal(Encoding::Base32, b"MZXW6YT\x80A"), (Length, None));
    assert_eq!(
        refusal(Encoding::Base16, b"4d\xFF\xFE"),
        (Character, Some(2))
    );
    assert_eq!(refusal(Encoding::Base16, b"4\xFF"), (Character, Some(1)));
    assert_eq!(refusal(Encoding::Base16, b"4\xFF1"), (Length, None));
    // The same bytes are the same text as a `str` where they are UTF-8.
    for (octets, text) in [
        (&b"\xC3\xA9AAA"[..], "\u{e9}AAA"),
        (b"AAA\xE2\x82\xAC\xE2\x82\xAC", "AAA\u{20ac}\u{20ac}"),
    ] {
        assert_eq!(
            BytesFormat::new(Encoding::Base64).read(octets),
            BytesFormat::new(Encoding::Base64).read(text)
        );
    }
    assert_eq!(
        refusal(Encoding::Base64, b"\xC3\xA9AAA"),
        (Character, Some(0))
    );
    assert_eq!(
        refusal(Encoding::Base64, b"AAA\xE2\x82\xAC\xE2\x82\xAC"),
        (Length, None)
    );
}

/// Of the 256 octets, those that a quantum accepts in its first place are the alphabet's, no more
/// and no fewer.
#[test]
fn each_octet_in_each_place_is_in_its_alphabet_or_refused_there() {
    for &encoding in Encoding::ALL {
        let alphabet: Vec<u8> = (0..=255u8)
            .filter(|&byte| BytesFormat::new(encoding).is_valid(&padded(encoding, byte)))
            .collect();
        let expected: &[u8] = match encoding {
            Encoding::Base64 => b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
            Encoding::Base64Url => {
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
            }
            Encoding::Base32 => b"234567ABCDEFGHIJKLMNOPQRSTUVWXYZ",
            _ => b"0123456789ABCDEFabcdef",
        };
        let mut sorted = expected.to_vec();
        sorted.sort_unstable();
        assert_eq!(alphabet, sorted, "{encoding:?}");
    }
}

/// A whole quantum that holds the octet in its first place and `A` or `0` after it.
fn padded(encoding: Encoding, byte: u8) -> Vec<u8> {
    let (fill, size) = match encoding {
        Encoding::Base64 | Encoding::Base64Url => (b'A', 4),
        Encoding::Base32 => (b'A', 8),
        _ => (b'0', 2),
    };
    let mut text = vec![fill; size];
    text[0] = byte;
    text
}

/// A text inside a larger one is read from a slice of it, and what stands before and after changes
/// no answer. An index counts from the start of the slice.
#[test]
fn a_range_of_a_larger_text_is_read_as_if_it_were_alone() {
    for &encoding in Encoding::ALL {
        for text in [
            "",
            "TWFu",
            "TQ==",
            "TQ=A",
            "MZXW6YQ=",
            "4d6",
            "4d$1",
            "TW\u{e9}u",
            "======",
        ] {
            let alone = BytesFormat::new(encoding).read(text);
            for (before, after) in [
                ("", ""),
                ("TWFu", "TWFu"),
                ("=", "="),
                ("\u{e9}", "\u{e9}"),
                ("$", "$"),
            ] {
                let larger = format!("{before}{text}{after}");
                let range = &larger.as_bytes()[before.len()..before.len() + text.len()];
                assert_eq!(
                    BytesFormat::new(encoding).read(range),
                    alone,
                    "{encoding:?} {before}{text}{after}"
                );
                assert_eq!(BytesFormat::new(encoding).is_valid(range), alone.is_ok());
            }
        }
    }
}

/// Bits past the last octet need not be zero, so that two texts read to one value, and the writer
/// writes the one with zeros.
#[test]
fn bits_past_the_last_octet_are_not_judged() {
    assert_eq!(
        BytesFormat::new(Encoding::Base64).read("TR=="),
        Ok(vec![0x4D])
    );
    assert_eq!(text(Encoding::Base64, &[0x4D]), "TQ==");
    assert_eq!(
        BytesFormat::new(Encoding::Base64).read("TWF="),
        Ok(vec![0x4D, 0x61])
    );
    assert_eq!(
        BytesFormat::new(Encoding::Base32).read("MZ======"),
        Ok(vec![0x66])
    );
    assert_eq!(
        BytesFormat::new(Encoding::Base32).read("M7======"),
        Ok(vec![0x67])
    );
    assert_eq!(text(Encoding::Base32, &[0x67]), "M4======");
}

/// RFC 4648 section 10's vectors, in each direction, and the base16 of upper and lower case.
#[test]
fn the_texts_of_the_rfc_are_written_and_read() {
    let vectors: [(&str, &str, &str, &str); 7] = [
        ("", "", "", ""),
        ("f", "Zg==", "MY======", "66"),
        ("fo", "Zm8=", "MZXQ====", "666f"),
        ("foo", "Zm9v", "MZXW6===", "666f6f"),
        ("foob", "Zm9vYg==", "MZXW6YQ=", "666f6f62"),
        ("fooba", "Zm9vYmE=", "MZXW6YTB", "666f6f6261"),
        ("foobar", "Zm9vYmFy", "MZXW6YTBOI======", "666f6f626172"),
    ];
    for (octets, base64, base32, base16) in vectors {
        let octets = octets.as_bytes();
        assert_eq!(text(Encoding::Base64, octets), base64);
        assert_eq!(text(Encoding::Base64Url, octets), base64);
        assert_eq!(text(Encoding::Base32, octets), base32);
        assert_eq!(text(Encoding::Base16, octets), base16);
        assert_eq!(
            BytesFormat::new(Encoding::Base16)
                .read(&base16.to_uppercase())
                .as_deref(),
            Ok(octets)
        );
        for (encoding, text) in [
            (Encoding::Base64, base64),
            (Encoding::Base32, base32),
            (Encoding::Base16, base16),
        ] {
            assert_eq!(BytesFormat::new(encoding).read(text).as_deref(), Ok(octets));
        }
    }
}

/// The two alphabets that differ: base64 writes `+` and `/` where base64url writes `-` and `_`,
/// and each refuses the other's.
#[test]
fn base64_and_base64url_differ_in_two_characters() {
    let octets = [0xFB, 0xFF, 0xBF];
    assert_eq!(text(Encoding::Base64, &octets), "+/+/");
    assert_eq!(text(Encoding::Base64Url, &octets), "-_-_");
    assert_eq!(
        BytesFormat::new(Encoding::Base64)
            .read("-_-_")
            .unwrap_err()
            .to_string(),
        "no character of the alphabet at byte 0"
    );
    assert_eq!(
        BytesFormat::new(Encoding::Base64Url)
            .read("+/+/")
            .unwrap_err()
            .to_string(),
        "no character of the alphabet at byte 0"
    );
}

/// A read answers with a new `Vec`, which the caller owns, of exactly the octets.
#[test]
fn the_octets_are_exactly_those_read() {
    let octets: Vec<u8> = (0..=249).collect();
    for &encoding in Encoding::ALL {
        let text = text(encoding, &octets);
        let read = BytesFormat::new(encoding).read(&text).unwrap();
        assert_eq!(read, octets);
        assert_eq!(
            read.capacity(),
            octets.len(),
            "{encoding:?}: a read reserves what it needs"
        );
    }
}

/// The count of code points that the library takes is Table 3-7's, which this reads a second time
/// with no code of the library's: a lead byte and the continuation bytes that its table admits,
/// and what stops short is one subpart. Every run of up to four octets of 25 values that begin,
/// continue and break a sequence, and 20,000 of up to 40.
#[test]
fn the_count_of_code_points_is_table_3_7s() {
    fn subparts(octets: &[u8]) -> usize {
        let (mut at, mut count) = (0, 0);
        while at < octets.len() {
            let lead = octets[at];
            at += 1;
            count += 1;
            let rest: &[(u8, u8)] = match lead {
                0xC2..=0xDF => &[(0x80, 0xBF)],
                0xE0 => &[(0xA0, 0xBF), (0x80, 0xBF)],
                0xED => &[(0x80, 0x9F), (0x80, 0xBF)],
                0xE1..=0xEF => &[(0x80, 0xBF), (0x80, 0xBF)],
                0xF0 => &[(0x90, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
                0xF1..=0xF3 => &[(0x80, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
                0xF4 => &[(0x80, 0x8F), (0x80, 0xBF), (0x80, 0xBF)],
                _ => &[],
            };
            for &(low, high) in rest {
                match octets.get(at) {
                    Some(&b) if (low..=high).contains(&b) => at += 1,
                    _ => break,
                }
            }
        }
        count
    }
    let values = [
        0x00u8, 0x41, 0x7F, 0x80, 0x8F, 0x90, 0x9F, 0xA0, 0xBF, 0xC0, 0xC1, 0xC2, 0xDF, 0xE0, 0xE1,
        0xEC, 0xED, 0xEE, 0xEF, 0xF0, 0xF1, 0xF3, 0xF4, 0xF5, 0xFF,
    ];
    let mut octets = Vec::new();
    let every = |octets: &[u8]| {
        assert_eq!(
            ltr8_unicode_units::code_point_length(octets),
            subparts(octets),
            "{octets:02X?}"
        );
    };
    for size in 0..=4usize {
        for n in 0..values.len().pow(size as u32) {
            octets.clear();
            let mut rest = n;
            for _ in 0..size {
                octets.push(values[rest % values.len()]);
                rest /= values.len();
            }
            every(&octets);
        }
    }
    let mut state = 0x7AB1E_u64;
    for _ in 0..20_000 {
        octets.clear();
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        for _ in 0..(state >> 40) % 40 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            octets.push(values[((state >> 33) as usize) % values.len()]);
        }
        every(&octets);
    }
}

/// The text of the octets in the encoding, as its format of no option writes it.
fn text(encoding: Encoding, octets: &[u8]) -> String {
    let mut text = String::new();
    BytesFormat::new(encoding)
        .write(&mut text, octets)
        .expect("octets the format of no option writes");
    text
}
