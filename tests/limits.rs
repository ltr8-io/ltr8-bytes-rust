//! The limits at their sizes: 16,777,216 octets and one more by default, and 134,217,728 and one
//! more where `max_length` is that. The suite holds no text of that size.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ltr8_bytes::{BytesFormat, BytesParserError, Constraint, Encoding};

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
        BytesParserError::Length {
            constraint, count, ..
        } => (
            constraint,
            usize::try_from(count).expect("a count of memory"),
        ),
        other => panic!("{other:?} is no refusal of an option"),
    }
}

/// A read of `limit` octets gives them, and of one more refuses them for `max_length` and the
/// number counted, through every read that the format has. One by one so that one text is held at
/// a time.
fn at(limit: usize, format: impl Fn(Encoding) -> BytesFormat) {
    for encoding in Encoding::ALL.iter().copied() {
        let format = format(encoding);
        // One text at a time: the first is dropped before the second is made.
        let mut data = octets(limit);
        {
            let text = text(encoding, &data);
            assert_eq!(format.read(&text).as_deref(), Ok(&data[..]), "{encoding:?}");
            assert!(format.is_valid(&text));
        }
        assert_eq!(violation(&format, &data), None);
        data.push(0);
        let more = text(encoding, &data);
        let refusal = format.read(&more).expect_err("one octet more");
        assert_eq!(
            refused_for(refusal),
            (Constraint::MaxLength, limit + 1),
            "{encoding:?}"
        );
        assert!(!format.is_valid(&more));
        assert_eq!(violation(&format, &data), Some(Constraint::MaxLength));
    }
}

#[test]
fn a_text_of_16_mib_of_octets_is_read_and_one_more_is_refused_by_default() {
    let _alone = alone();
    at(16 * MIB, BytesFormat::new);
    // The plain read of an encoding has the same limit.
    let more = text(Encoding::Base64, &octets(16 * MIB + 1));
    assert_eq!(
        refused_for(BytesFormat::new(Encoding::Base64).read(&more).unwrap_err()),
        (Constraint::MaxLength, 16 * MIB + 1)
    );
    assert!(!BytesFormat::new(Encoding::Base64).is_valid(&more));
}

#[test]
fn a_text_of_128_mib_of_octets_is_read_where_max_length_is_that_and_one_more_is_refused() {
    let _alone = alone();
    at(128 * MIB, |encoding| {
        BytesFormat::builder()
            .encoding(encoding)
            .max_length(128 << 20)
            .build()
            .unwrap()
    });
}

/// The same with `length`, which needs no `max_length`: where `length` alone is set the most is
/// 128 MiB, and a text of more is refused for `max_length` with that bound, by the hub's rule
/// (ltr8-io/ltr8-bytes#58).
#[test]
fn a_length_of_128_mib_reads_that_many_and_refuses_one_more_for_max_length() {
    let _alone = alone();
    for encoding in [Encoding::Base64, Encoding::Base16] {
        let format = BytesFormat::builder()
            .encoding(encoding)
            .length(128 << 20)
            .build()
            .unwrap();
        let mut data = octets(128 * MIB);
        assert_eq!(
            format.read(&text(encoding, &data)).as_deref(),
            Ok(&data[..])
        );
        data.push(0);
        let more = text(encoding, &data);
        let refusal = format.read(&more).unwrap_err();
        assert_eq!(refused_for(refusal), (Constraint::MaxLength, 128 * MIB + 1));
        assert!(matches!(
            refusal,
            BytesParserError::Length {
                bound: 134_217_728,
                ..
            }
        ));
        assert_eq!(violation(&format, &data), Some(Constraint::MaxLength));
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
        let said = BytesFormat::new(encoding).read(&text).unwrap_err();
        assert_eq!(
            refused_for(said),
            (Constraint::MaxLength, size * bits / 8),
            "{encoding:?}"
        );
        assert!(!BytesFormat::new(encoding).is_valid(&text));
        let all = BytesFormat::builder()
            .encoding(encoding)
            .max_length(128 << 20)
            .build()
            .unwrap();
        assert_eq!(
            refused_for(all.read(&text).unwrap_err()),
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
            refused_for(BytesFormat::new(encoding).read(&padded).unwrap_err()),
            (Constraint::MaxLength, count)
        );
    }
}

/// The text of the octets in the encoding, of any number of them: written by the format of no
/// option in pieces of 15 MiB, which it admits, and whose texts are whole quanta of every
/// encoding, so that the pieces' texts make the whole's.
fn text(encoding: Encoding, octets: &[u8]) -> String {
    let mut text = String::new();
    for piece in octets.chunks(15 * MIB) {
        BytesFormat::new(encoding)
            .write(&mut text, piece)
            .expect("octets the format of no option writes");
    }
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
