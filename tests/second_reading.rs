//! An independent check: random texts and octets against a second reading, written another way.
//!
//! The library scans bytes against tables. The second reading holds the text as characters,
//! finds the first `=`, the run of `=` at the end and the first character outside the alphabet by
//! searching the alphabet's string, and makes octets from a string of bits. The second writer
//! makes the text from the same string of bits. Neither shares a line with the library.

mod random;

use ltr8_bytes::{BytesFormat, BytesParserError, Constraint, Encoding, Reason};
use random::Random;

/// What the second reading says of a text.
#[derive(Debug, PartialEq)]
enum Expected {
    Octets(Vec<u8>),
    Refused(Reason, Option<usize>),
}

fn alphabet(encoding: Encoding) -> &'static str {
    match encoding {
        Encoding::Base64 => "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
        Encoding::Base64Url => "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
        Encoding::Base32 => "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
        Encoding::Base16 => "0123456789abcdef",
        _ => unreachable!(),
    }
}

/// The bits per character and the characters of a quantum.
fn shape(encoding: Encoding) -> (usize, usize) {
    match encoding {
        Encoding::Base64 | Encoding::Base64Url => (6, 4),
        Encoding::Base32 => (5, 8),
        _ => (4, 2),
    }
}

/// The value of a character, which base16 reads in either case.
fn value(encoding: Encoding, c: char) -> Option<usize> {
    let c = if encoding == Encoding::Base16 {
        c.to_ascii_lowercase()
    } else {
        c
    };
    alphabet(encoding).find(c)
}

fn second_read(encoding: Encoding, text: &str) -> Expected {
    let chars: Vec<char> = text.chars().collect();
    let mut at = vec![0];
    for c in &chars {
        at.push(at.last().unwrap() + c.len_utf8());
    }
    let (bits, quantum) = shape(encoding);
    let refuse = |reason, index: usize| Expected::Refused(reason, Some(at[index]));
    if chars.len() % quantum != 0 {
        return Expected::Refused(Reason::Length, None);
    }
    // Where the characters of the alphabet end.
    let data = match encoding {
        Encoding::Base16 => chars.len(),
        Encoding::Base32 => {
            let run = chars.iter().rev().take_while(|&&c| c == '=').count();
            if ![0, 1, 3, 4, 6].contains(&run) {
                return refuse(Reason::Padding, chars.len() - run);
            }
            chars.len() - run
        }
        _ => {
            let first = chars.iter().position(|&c| c == '=').unwrap_or(chars.len());
            // A character outside the alphabet before the first `=` is met before it.
            if let Some(bad) = chars[..first]
                .iter()
                .position(|&c| value(encoding, c).is_none())
            {
                return refuse(Reason::Character, bad);
            }
            if first < chars.len() {
                let end = match first % 4 {
                    0 | 1 => return refuse(Reason::Padding, first),
                    2 if chars.get(first + 1) == Some(&'=') => first + 2,
                    2 => return refuse(Reason::Padding, first),
                    _ => first + 1,
                };
                if end < chars.len() {
                    return refuse(Reason::Trailing, end);
                }
            }
            first
        }
    };
    let mut stream = String::new();
    for (place, &c) in chars[..data].iter().enumerate() {
        match value(encoding, c) {
            Some(v) => stream.push_str(&format!("{v:0bits$b}")),
            None => return refuse(Reason::Character, place),
        }
    }
    let octets = (0..stream.len() / 8)
        .map(|n| u8::from_str_radix(&stream[n * 8..n * 8 + 8], 2).unwrap())
        .collect();
    Expected::Octets(octets)
}

fn second_write(encoding: Encoding, octets: &[u8]) -> String {
    let (bits, quantum) = shape(encoding);
    let mut stream = String::new();
    for octet in octets {
        stream.push_str(&format!("{octet:08b}"));
    }
    while stream.len() % bits != 0 {
        stream.push('0');
    }
    let letters: Vec<char> = alphabet(encoding).chars().collect();
    let mut text: String = (0..stream.len() / bits)
        .map(|n| letters[usize::from_str_radix(&stream[n * bits..(n + 1) * bits], 2).unwrap()])
        .collect();
    if encoding == Encoding::Base32 {
        text = text.to_uppercase();
    }
    while text.len() % quantum != 0 {
        text.push('=');
    }
    text
}

/// The library's answer to a text through each read it has, which must all agree.
fn library(encoding: Encoding, text: &str) -> Expected {
    let answer = BytesFormat::new(encoding).read(text);
    let said = |answer: &Result<Vec<u8>, BytesParserError>| match answer {
        Ok(octets) => Expected::Octets(octets.clone()),
        Err(BytesParserError::Syntax { reason, index, .. }) => Expected::Refused(*reason, *index),
        Err(other) => panic!("{other:?} refuses a text with no option"),
    };
    let expected = said(&answer);
    assert_eq!(
        said(&BytesFormat::new(encoding).read(text.as_bytes())),
        expected,
        "{text:?}"
    );
    let format = BytesFormat::new(encoding);
    assert_eq!(said(&format.read(text)), expected, "{text:?}");
    let larger = format!("A{text}=");
    assert_eq!(
        said(&format.read(&larger.as_bytes()[1..=text.len()])),
        expected,
        "{text:?}"
    );
    assert_eq!(
        BytesFormat::new(encoding).is_valid(text),
        answer.is_ok(),
        "{text:?}"
    );
    assert_eq!(format.is_valid(text), answer.is_ok(), "{text:?}");
    expected
}

fn check(encoding: Encoding, text: &str) {
    assert_eq!(
        library(encoding, text),
        second_read(encoding, text),
        "{encoding:?} {text:?}"
    );
}

/// Every text of up to a few characters over a few, among them each kind of fault.
#[test]
fn every_short_text_over_a_small_alphabet_is_read_as_a_second_reading_reads_it() {
    let sets: [(Encoding, &[char], usize); 4] = [
        (Encoding::Base64, &['A', 'Q', '=', '$', 'é'], 6),
        (Encoding::Base64Url, &['_', 'Q', '=', '+', '\n'], 6),
        (Encoding::Base32, &['A', '7', '=', 'a', '€'], 8),
        (Encoding::Base16, &['0', 'F', 'f', '=', 'g', '😀'], 5),
    ];
    for (encoding, letters, longest) in sets {
        let mut texts = vec![String::new()];
        for _ in 0..longest {
            let more: Vec<String> = texts
                .iter()
                .flat_map(|t| letters.iter().map(move |c| format!("{t}{c}")))
                .collect();
            for text in &more {
                check(encoding, text);
            }
            texts = more;
        }
    }
}

fn random_octets(random: &mut Random) -> Vec<u8> {
    let length = match random.below(8) {
        0 => random.below(4),
        _ => random.below(41),
    };
    (0..length).map(|_| random.next() as u8).collect()
}

/// The octets written by the second writer are the library's text, and are read back.
#[test]
fn random_octets_are_written_as_a_second_writer_writes_them_and_read_back() {
    let mut random = Random(0x4B79_7465_5F42_3634);
    for &encoding in Encoding::ALL {
        for _ in 0..4000 {
            let octets = random_octets(&mut random);
            let text = text(encoding, &octets);
            assert_eq!(
                text,
                second_write(encoding, &octets),
                "{encoding:?} {octets:?}"
            );
            assert_eq!(
                BytesFormat::new(encoding).read(&text).as_deref(),
                Ok(&octets[..]),
                "{text}"
            );
            assert_eq!(
                second_read(encoding, &text),
                Expected::Octets(octets.clone())
            );
            if encoding == Encoding::Base16 {
                let upper = text.to_uppercase();
                assert_eq!(
                    BytesFormat::new(encoding).read(&upper).as_deref(),
                    Ok(&octets[..]),
                    "{upper}"
                );
            }
        }
    }
}

/// Texts of the alphabet and of everything near it, and the written text of random octets with a
/// change to one character, which is where a refusal is most often one place from an accepted text.
#[test]
fn random_texts_are_read_as_a_second_reading_reads_them() {
    let mut random = Random(0x5245_4144_494E_4732);
    let strays = [
        ' ', '\n', '\r', '\t', '=', '=', '=', '$', '-', '+', '_', '/', 'é', '€', '😀', 'a', 'Z',
        '0', '1',
    ];
    for &encoding in Encoding::ALL {
        let letters: Vec<char> = alphabet(encoding).chars().collect();
        let (_, quantum) = shape(encoding);
        for round in 0..6000 {
            let text: String = if round % 2 == 0 {
                let whole = random.below(5) * quantum
                    + if random.below(4) == 0 {
                        random.below(quantum)
                    } else {
                        0
                    };
                (0..whole)
                    .map(|_| {
                        if random.below(6) == 0 {
                            random.one_of(&strays)
                        } else {
                            random.one_of(&letters)
                        }
                    })
                    .collect()
            } else {
                let mut chars: Vec<char> = text(encoding, &random_octets(&mut random))
                    .chars()
                    .collect();
                for _ in 0..1 + random.below(2) {
                    let place = random.below(chars.len() + 1);
                    match random.below(4) {
                        0 if place < chars.len() => chars[place] = random.one_of(&strays),
                        1 => chars.insert(place, random.one_of(&strays)),
                        2 if place < chars.len() => drop(chars.remove(place)),
                        3 if place < chars.len() => chars[place] = '=',
                        _ => {}
                    }
                }
                chars.into_iter().collect()
            };
            check(encoding, &text);
        }
    }
}

/// The options are judged from the size of the text, which a second formula says: the code points
/// that are not padding, times their bits, over 8.
#[test]
fn the_options_judge_the_size_as_a_second_formula_does() {
    let mut random = Random(0x4F50_5449_4F4E_5321);
    for &encoding in Encoding::ALL {
        let (bits, _) = shape(encoding);
        for _ in 0..3000 {
            let octets = random_octets(&mut random);
            let mut text = text(encoding, &octets);
            if random.below(3) == 0 {
                text.push_str(["$", "é", "=", "=="][random.below(4)]);
            }
            let padding =
                text.bytes()
                    .rev()
                    .take_while(|&b| b == b'=')
                    .count()
                    .min(match encoding {
                        Encoding::Base16 => 0,
                        Encoding::Base32 => 6,
                        _ => 2,
                    });
            let count = (text.chars().count() - padding) * bits / 8;
            let [a, b, c] = [0, 1, 2].map(|_| random.below(count + 3));
            let format = BytesFormat::builder()
                .encoding(encoding)
                .min_length(a.min(b) as u64)
                .max_length(a.max(b) as u64)
                .length(c as u64)
                .build();
            let (min, max) = (a.min(b), a.max(b));
            let Ok(format) = format else {
                assert!(c < min || c > max, "{min} {max} {c}");
                continue;
            };
            let expected = if count < min {
                Some(Constraint::MinLength)
            } else if count > max {
                Some(Constraint::MaxLength)
            } else if count != c {
                Some(Constraint::Length)
            } else {
                None
            };
            match (format.read(&text), expected) {
                (
                    Err(BytesParserError::Length {
                        constraint,
                        count: said,
                        ..
                    }),
                    Some(want),
                ) => {
                    assert_eq!((constraint, said), (want, count as u64), "{text:?}");
                }
                (Err(BytesParserError::Syntax { .. }), None) | (Ok(_), None) => {
                    assert_eq!(violation(&format, &vec![0; count]), None);
                }
                (other, want) => panic!("{text:?} {min} {max} {c}: {other:?}, wanted {want:?}"),
            }
            assert_eq!(violation(&format, &vec![0; count]), expected);
        }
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
