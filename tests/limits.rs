//! The limits at their sizes: 16,777,216 octets and one more by default, and 134,217,728 and one
//! more where `max_length` is that. The suite holds no text of that size.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ltr8_bytes::{BytesParser, BytesParserError, Constraint, Encoding};

const MIB: usize = 1024 * 1024;

/// The tests hold texts of hundreds of MiB, so they run one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner)
}

fn octets(count: usize) -> Vec<u8> {
    (0..count).map(|n| (n * 7 + n / 251) as u8).collect()
}

fn refused_for(error: BytesParserError) -> (Constraint, usize) {
    match error {
        BytesParserError::Constraint {
            constraint, count, ..
        } => (constraint, count),
        other => panic!("{other:?} is no refusal of an option"),
    }
}

/// A read of `limit` octets gives them, and of one more refuses them for `max_length` and the
/// number counted, through every read that the parser has. One by one so that one text is held at
/// a time.
fn at(limit: usize, parser: impl Fn(Encoding) -> BytesParser) {
    for encoding in Encoding::ALL.iter().copied() {
        let parser = parser(encoding);
        // One text at a time: the first is dropped before the second is made.
        let mut data = octets(limit);
        {
            let text = encoding.text(&data);
            assert_eq!(
                parser.parse(&text).as_deref(),
                Ok(&data[..]),
                "{encoding:?}"
            );
            assert!(parser.is_valid(&text));
        }
        assert_eq!(parser.violation(&data), None);
        data.push(0);
        let more = encoding.text(&data);
        let refusal = parser.parse(&more).expect_err("one octet more");
        assert_eq!(
            refused_for(refusal),
            (Constraint::MaxLength, limit + 1),
            "{encoding:?}"
        );
        assert!(!parser.is_valid(&more));
        assert_eq!(parser.violation(&data), Some(Constraint::MaxLength));
    }
}

#[test]
fn a_text_of_16_mib_of_octets_is_read_and_one_more_is_refused_by_default() {
    let _alone = alone();
    at(16 * MIB, BytesParser::new);
    // The plain read of an encoding has the same limit.
    let more = Encoding::Base64.text(&octets(16 * MIB + 1));
    assert_eq!(
        refused_for(Encoding::Base64.parse(&more).unwrap_err()),
        (Constraint::MaxLength, 16 * MIB + 1)
    );
    assert!(!Encoding::Base64.is_valid(&more));
}

#[test]
fn a_text_of_128_mib_of_octets_is_read_where_max_length_is_that_and_one_more_is_refused() {
    let _alone = alone();
    at(128 * MIB, |encoding| {
        BytesParser::builder(encoding)
            .max_length(128 * MIB)
            .build()
            .unwrap()
    });
}

/// The same with `length`, which needs no `max_length`.
#[test]
fn a_length_of_128_mib_reads_that_many_and_refuses_one_more_for_length() {
    let _alone = alone();
    for encoding in [Encoding::Base64, Encoding::Base16] {
        let parser = BytesParser::builder(encoding)
            .length(128 * MIB)
            .build()
            .unwrap();
        let mut data = octets(128 * MIB);
        assert_eq!(
            parser.parse(&encoding.text(&data)).as_deref(),
            Ok(&data[..])
        );
        data.push(0);
        let more = encoding.text(&data);
        assert_eq!(
            refused_for(parser.parse(&more).unwrap_err()),
            (Constraint::Length, 128 * MIB + 1)
        );
    }
}

/// A text of any size past a limit is refused from its size and its last bytes, and its middle is
/// not read. One GiB of zero bytes, which are no text, are refused for their size, and not for
/// the first byte that is out of the alphabet. The memory is never touched, since it is zero.
#[cfg(target_pointer_width = "64")]
#[test]
fn a_text_of_any_size_is_refused_for_its_size_alone() {
    let _alone = alone();
    let size = 1usize << 30;
    let text = vec![0u8; size];
    for (encoding, bits) in [
        (Encoding::Base64, 6),
        (Encoding::Base64Url, 6),
        (Encoding::Base32, 5),
        (Encoding::Base16, 4),
    ] {
        let said = encoding.parse(&text).unwrap_err();
        assert_eq!(
            refused_for(said),
            (Constraint::MaxLength, size * bits / 8),
            "{encoding:?}"
        );
        assert!(!encoding.is_valid(&text));
        let all = BytesParser::builder(encoding)
            .max_length(128 * MIB)
            .build()
            .unwrap();
        assert_eq!(
            refused_for(all.parse(&text).unwrap_err()),
            (Constraint::MaxLength, size * bits / 8)
        );
    }
    // What ends the text counts, and nothing else of it: its padding, to two, six and none.
    let mut padded = text;
    padded[size - 6..].fill(b'=');
    let counted = [
        (Encoding::Base64, (size - 2) * 6 / 8),
        (Encoding::Base32, (size - 6) * 5 / 8),
        (Encoding::Base16, size * 4 / 8),
    ];
    for (encoding, count) in counted {
        assert_eq!(
            refused_for(encoding.parse(&padded).unwrap_err()),
            (Constraint::MaxLength, count)
        );
    }
}
