//! The limits at their sizes: 16,777,216 octets and one more by default, 134,217,728 and one more
//! where `max_length` is that, and both beside a `length`, as the hub's `docs/adding-a-port.md`
//! states them. The suite holds no text of that size.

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

/// The constraint, the count and the bound of a refusal for an option of length.
fn refusal_of(error: BytesParserError) -> (Constraint, u64, u64) {
    match error {
        BytesParserError::Length {
            constraint,
            count,
            bound,
            ..
        } => (constraint, count, bound),
        other => panic!("{other:?} is no refusal of an option"),
    }
}

/// A sink and a caller's octets hold this before a write or a read into them, so that what is
/// appended is told from it.
const BEFORE: &str = "before ";

/// The hub's `docs/adding-a-port.md` asks each port to hold, of each of the four formats, `count`
/// octets each 0 and the text the format writes for them, through each read and each write: of a
/// text, of octets, of a range of a larger one and into the caller's octets, and the checks of a
/// read and of a write. Where `refused` is `None` each reads the octets and writes the text; where
/// it is a constraint and a bound, each refuses with it and with `count` as its count, and appends
/// nothing. What is made is dropped once asked, so that one large text and one more value are held
/// at a time.
fn every_read_and_write_of(format: &BytesFormat, count: usize, refused: Option<(Constraint, u64)>) {
    let encoding = format.encoding();
    let wanted = refused.map(|(constraint, bound)| (constraint, count as u64, bound));
    // The text, inside a larger one whose range it is: a `$` either side is outside every
    // alphabet. It is written in pieces, as `text` writes it, into room made for it at once.
    let larger = {
        let quanta = |octets: usize, characters: usize| count.div_ceil(octets) * characters;
        let length = match encoding {
            Encoding::Base32 => quanta(5, 8),
            Encoding::Base16 => quanta(1, 2),
            _ => quanta(3, 4),
        };
        let mut larger = String::with_capacity(length + 2);
        larger.push('$');
        let piece = vec![0u8; 15 * MIB];
        for start in (0..count).step_by(piece.len()) {
            let octets = &piece[..piece.len().min(count - start)];
            BytesFormat::new(encoding)
                .write(&mut larger, octets)
                .expect("octets the format of no option writes");
        }
        larger.push('$');
        assert_eq!(
            larger.len(),
            length + 2,
            "{encoding:?}: the length of a text"
        );
        larger
    };
    let text = &larger[1..larger.len() - 1];
    let read = |of: &str| format!("{encoding:?}, {count} octets, a read of {of}");
    every_read_of(format, &read("a text"), text, count, wanted);
    every_read_of(format, &read("octets"), text.as_bytes(), count, wanted);
    let range = &larger.as_bytes()[1..larger.len() - 1];
    every_read_of(format, &read("a range"), range, count, wanted);

    let write = |of: &str| format!("{encoding:?}, {count} octets, a write of {of}");
    let zeros = vec![0u8; count];
    every_write_of(format, &write("octets"), &zeros, text, wanted);
    drop(zeros);
    let mut around = vec![0xFF; count + 2];
    around[1..=count].fill(0);
    every_write_of(format, &write("a range"), &around[1..=count], text, wanted);
    drop(around);
    let mut sink = String::from(BEFORE);
    let answer = format.write_str(&mut sink, text);
    written(&write("the text"), answer, sink.as_bytes(), text, wanted);
    drop(sink);
    let writable = format.is_writable_str(text);
    assert_eq!(writable, wanted.is_none(), "{}", write("the text"));
}

/// Every read of the text given, each reading `count` octets each 0 or each refusing with
/// `wanted`.
fn every_read_of<T: AsRef<[u8]> + ?Sized>(
    format: &BytesFormat,
    what: &str,
    given: &T,
    count: usize,
    wanted: Option<(Constraint, u64, u64)>,
) {
    let zeros = |octets: &[u8]| octets.len() == count && octets.iter().all(|&octet| octet == 0);
    let accepted = wanted.is_none();
    match (format.read(given), wanted) {
        (Ok(octets), None) => assert!(zeros(&octets), "{what}"),
        (Err(error), Some(wanted)) => assert_eq!(refusal_of(error), wanted, "{what}"),
        (other, _) => panic!("{what}: read answered {:?}", other.map(|o| o.len())),
    }
    assert_eq!(format.is_valid(given), accepted, "{what}: is_valid");
    let quiet = format.try_read(given);
    assert_eq!(
        quiet.as_deref().is_some_and(zeros),
        accepted,
        "{what}: try_read"
    );
    drop(quiet);
    let mut octets = BEFORE.as_bytes().to_vec();
    match (format.read_into(&mut octets, given), wanted) {
        (Ok(()), None) => {}
        (Err(error), Some(wanted)) => assert_eq!(refusal_of(error), wanted, "{what}: read_into"),
        (other, _) => panic!("{what}: read_into answered {other:?}"),
    }
    let appended = octets.strip_prefix(BEFORE.as_bytes());
    let none: &[u8] = &[];
    let read = if accepted {
        appended.filter(|o| zeros(o))
    } else {
        appended.filter(|o| o == &none)
    };
    assert!(
        read.is_some(),
        "{what}: read_into appended {:?}",
        appended.map(<[u8]>::len)
    );
    drop(octets);
    let mut octets = BEFORE.as_bytes().to_vec();
    let answer = format.try_read_into(&mut octets, given);
    assert_eq!(answer, accepted, "{what}: try_read_into");
    let appended = octets.strip_prefix(BEFORE.as_bytes());
    let read = if accepted {
        appended.filter(|o| zeros(o))
    } else {
        appended.filter(|o| o == &none)
    };
    assert!(
        read.is_some(),
        "{what}: try_read_into appended {:?}",
        appended.map(<[u8]>::len)
    );
    drop(octets);
    match (format.read_str(given), wanted) {
        (Ok(own), None) => assert!(core::ptr::eq(own.as_bytes(), given.as_ref()), "{what}"),
        (Err(error), Some(wanted)) => assert_eq!(refusal_of(error), wanted, "{what}: read_str"),
        (other, _) => panic!("{what}: read_str answered {:?}", other.map(str::len)),
    }
    let own = format.try_read_str(given);
    let own = own.is_some_and(|own| core::ptr::eq(own.as_bytes(), given.as_ref()));
    assert_eq!(own, accepted, "{what}: try_read_str");
    let called = core::cell::Cell::new(0);
    let value = |octets: Vec<u8>| {
        called.set(called.get() + 1);
        zeros(&octets)
    };
    match (format.read_value(given, value), wanted) {
        (Ok(read), None) => assert!(read, "{what}: read_value"),
        (Err(error), Some(wanted)) => assert_eq!(refusal_of(error), wanted, "{what}: read_value"),
        (other, _) => panic!("{what}: read_value answered {other:?}"),
    }
    let quiet = format.try_read_value(given, value);
    assert_eq!(quiet, accepted.then_some(true), "{what}: try_read_value");
    assert_eq!(
        called.get(),
        2 * usize::from(accepted),
        "{what}: the value function"
    );
}

/// Every write of the octets, into a `String` and into a `Vec<u8>`, one at a time, and the check,
/// each writing `text` or each refusing with `wanted`.
fn every_write_of(
    format: &BytesFormat,
    what: &str,
    octets: &[u8],
    text: &str,
    wanted: Option<(Constraint, u64, u64)>,
) {
    let mut sink = String::from(BEFORE);
    let answer = format.write(&mut sink, octets);
    written(
        &format!("{what} into a String"),
        answer,
        sink.as_bytes(),
        text,
        wanted,
    );
    drop(sink);
    let mut sink = BEFORE.as_bytes().to_vec();
    let answer = format.write(&mut sink, octets);
    written(&format!("{what} into a Vec"), answer, &sink, text, wanted);
    drop(sink);
    assert_eq!(
        format.is_writable(octets),
        wanted.is_none(),
        "{what}: is_writable"
    );
}

/// A write appended `text` after what its sink held, or refused with `wanted` and appended
/// nothing.
fn written(
    what: &str,
    answer: Result<(), BytesParserError>,
    sink: &[u8],
    text: &str,
    wanted: Option<(Constraint, u64, u64)>,
) {
    let appended = sink.strip_prefix(BEFORE.as_bytes());
    match (answer, wanted) {
        (Ok(()), None) => assert!(appended == Some(text.as_bytes()), "{what}"),
        (Err(error), Some(wanted)) => {
            assert_eq!(refusal_of(error), wanted, "{what}");
            assert_eq!(appended, Some(&[][..]), "{what}: a refused write appended");
        }
        (other, _) => panic!("{what}: answered {other:?}"),
    }
}

/// With no option: 16,777,216 octets read and written, and 16,777,217 refused for `max_length`,
/// with a bound of 16,777,216 and a count of 16,777,217, through every read and write.
#[test]
fn sixteen_mib_of_octets_are_read_and_written_by_default_and_one_more_is_refused() {
    let _alone = alone();
    for &encoding in Encoding::ALL {
        let format = BytesFormat::new(encoding);
        every_read_and_write_of(&format, 16 * MIB, None);
        let refused = Some((Constraint::MaxLength, 16 << 20));
        every_read_and_write_of(&format, 16 * MIB + 1, refused);
    }
}

/// With a `max_length` of 134,217,728: that many octets read and written, and 134,217,729 refused
/// for `max_length`, with a bound of 134,217,728 and a count of 134,217,729.
#[test]
fn a_max_length_of_128_mib_reads_and_writes_that_many_octets_and_refuses_one_more() {
    let _alone = alone();
    for &encoding in Encoding::ALL {
        let format = BytesFormat::builder()
            .encoding(encoding)
            .max_length(128 << 20)
            .build()
            .unwrap();
        every_read_and_write_of(&format, 128 * MIB, None);
        let refused = Some((Constraint::MaxLength, 128 << 20));
        every_read_and_write_of(&format, 128 * MIB + 1, refused);
    }
}

/// With a `length` of 10 and no `max_length`: 134,217,728 octets refused for `length`, with a
/// bound of 10, and 134,217,729 for `max_length`, with a bound of 134,217,728, each with its
/// number of octets as its count, read and written.
#[test]
fn a_length_of_10_refuses_128_mib_for_length_and_one_more_for_max_length() {
    let _alone = alone();
    for &encoding in Encoding::ALL {
        let format = BytesFormat::builder()
            .encoding(encoding)
            .length(10)
            .build()
            .unwrap();
        every_read_and_write_of(&format, 128 * MIB, Some((Constraint::Length, 10)));
        let refused = Some((Constraint::MaxLength, 128 << 20));
        every_read_and_write_of(&format, 128 * MIB + 1, refused);
    }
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
