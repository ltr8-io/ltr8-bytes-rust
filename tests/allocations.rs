//! What allocates, held by an allocator that counts: a check makes no error and allocates
//! nothing, and answers true exactly where the read or the write succeeds; a refused write and a
//! write of the text as given allocate nothing but what the sink grows by; and a read allocates as
//! its documentation says.

// An allocator of the test's own is unsafe to implement. The library forbids unsafe code.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ltr8_bytes::{BytesFormat, BytesParserError, Encoding};

/// The system's allocator, counting the allocations of each thread, so that the tests of this
/// file, which run on threads of their own, count each its own.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

fn counted() {
    // A thread being torn down has no counter left, and its allocations are no test's.
    let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
}

// SAFETY: every call is passed to the system's allocator unchanged, and the count touches no
// memory of the allocation.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        counted();
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        counted();
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        counted();
        // SAFETY: the caller's contract, passed on.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Runs `f` and answers what it answered and how many allocations it made on this thread.
fn allocations<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOCATIONS.with(Cell::get);
    let answer = f();
    (answer, ALLOCATIONS.with(Cell::get) - before)
}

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

/// The formats asked: of every encoding, with and without each option.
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
            base.length(10),
        ] {
            formats.push(builder.build().unwrap());
            if missing {
                formats.push(builder.allow_missing_padding(true).build().unwrap());
            }
        }
    }
    formats
}

/// Texts of every encoding's characters, of padding, of characters beyond ASCII and past U+FFFF,
/// and of octets that are no UTF-8, valid and broken, generated the same in every run.
fn texts(random: &mut Random, count: usize) -> Vec<Vec<u8>> {
    let pieces: &[&[u8]] = &[
        b"A",
        b"Q",
        b"z",
        b"0",
        b"7",
        b"+",
        b"/",
        b"-",
        b"_",
        b"=",
        b"==",
        b"$",
        b" ",
        b"f",
        b"TWFu",
        b"MZXW6YQ=",
        "\u{e9}".as_bytes(),
        "\u{1F600}".as_bytes(),
        b"\xFF",
        b"\xE2\x82",
        b"\xED\xA0\x80",
    ];
    (0..count)
        .map(|_| {
            let mut text = Vec::new();
            for _ in 0..random.below(16) {
                text.extend_from_slice(pieces[random.below(pieces.len())]);
            }
            text
        })
        .collect()
}

/// `is_valid` and `is_writable_str` allocate nothing and answer true exactly where `read` and
/// `write_str` succeed, over generated texts under every format; so do `read_str` and
/// `try_read_str`, which answer the caller's own text.
#[test]
fn the_checks_of_a_text_allocate_nothing_and_answer_as_the_read_does() {
    let mut random = Random(0x5eed_00a1);
    let texts = texts(&mut random, 3000);
    let (mut accepted, mut refused) = (0, 0);
    for format in formats() {
        for text in &texts {
            let read = format.read(text.as_slice());
            if read.is_ok() {
                accepted += 1;
            } else {
                refused += 1;
            }
            let (valid, made) = allocations(|| format.is_valid(text.as_slice()));
            assert_eq!((valid, made), (read.is_ok(), 0), "{format:?} {text:?}");
            let (own, made) = allocations(|| format.read_str(text.as_slice()).map(str::len));
            assert_eq!(made, 0, "read_str {format:?} {text:?}");
            assert_eq!(own.is_ok(), read.is_ok());
            let (own, made) = allocations(|| format.try_read_str(text.as_slice()).is_some());
            assert_eq!((own, made), (read.is_ok(), 0), "{format:?} {text:?}");
            if let Ok(text) = std::str::from_utf8(text) {
                let (writable, made) = allocations(|| format.is_writable_str(text));
                assert_eq!((writable, made), (read.is_ok(), 0), "{format:?} {text:?}");
                // A refused write of a text allocates nothing, and one that writes grows its sink
                // alone, which has room made for it here.
                let mut sink = String::with_capacity(text.len());
                let (written, made) = allocations(|| format.write_str(&mut sink, text));
                assert_eq!(written.is_ok(), read.is_ok());
                assert_eq!(made, 0, "write_str {format:?} {text:?}");
            }
        }
    }
    assert!(accepted > 3000 && refused > 100_000, "{accepted} {refused}");
}

/// `is_writable` allocates nothing and answers true exactly where `write` succeeds, over octets of
/// every length to 40 under every format; a refused write allocates nothing, and leaves its sink
/// as it was; and a write into a sink with room for its text allocates nothing.
#[test]
fn the_check_of_a_write_allocates_nothing_and_a_refused_write_nothing_either() {
    let mut random = Random(0x5eed_00a2);
    let (mut written, mut refused) = (0, 0);
    for format in formats() {
        for size in 0..=40 {
            let octets: Vec<u8> = (0..size).map(|_| random.next() as u8).collect();
            let (writable, made) = allocations(|| format.is_writable(&octets));
            assert_eq!(made, 0, "is_writable {format:?} {size}");
            for room in [0, 128] {
                let mut text = String::with_capacity(room);
                text.push_str("ab");
                let mut bytes = Vec::with_capacity(room);
                bytes.extend_from_slice(b"\xFFab");
                let (capacity, bytes_capacity) = (text.capacity(), bytes.capacity());
                let (into_text, made_text) = allocations(|| format.write(&mut text, &octets));
                let (into_bytes, made_bytes) = allocations(|| format.write(&mut bytes, &octets));
                assert_eq!(into_text, into_bytes);
                assert_eq!(into_text.is_ok(), writable, "{format:?} {size}");
                match into_text {
                    Ok(()) => {
                        written += 1;
                        if room > 0 {
                            assert_eq!((made_text, made_bytes), (0, 0), "{format:?} {size}");
                        }
                    }
                    Err(BytesParserError::Length { count, .. }) => {
                        refused += 1;
                        assert_eq!(count, size as u64);
                        assert_eq!((made_text, made_bytes), (0, 0), "{format:?} {size}");
                        assert_eq!((text.as_str(), text.capacity()), ("ab", capacity));
                        assert_eq!(
                            (&bytes[..], bytes.capacity()),
                            (&b"\xFFab"[..], bytes_capacity)
                        );
                    }
                    Err(other) => panic!("{other:?}"),
                }
            }
        }
    }
    assert!(written > 300 && refused > 1000, "{written} {refused}");
}

/// A read that refuses a text past `max_length` allocates nothing, whatever the text, and the
/// quiet reads of a text refused anywhere make no error: they allocate at most the one buffer of
/// the octets that `read` makes, which `read_into` into a `Vec` with room does not make.
#[test]
fn a_read_allocates_as_its_documentation_says() {
    let mut random = Random(0x5eed_00a3);
    let texts = texts(&mut random, 3000);
    for format in formats() {
        for text in &texts {
            let text = text.as_slice();
            let (read, made) = allocations(|| format.read(text).map(|octets| octets.len()));
            // The octets' own `Vec`, of exactly their number, and none for no octets; a refusal
            // makes no error that allocates, and frees the one buffer it may have made.
            match read {
                Ok(0) => assert_eq!(made, 0, "{format:?} {text:?}"),
                Ok(_) => assert_eq!(made, 1, "{format:?} {text:?}"),
                Err(_) => assert!(made <= 1, "{format:?} {text:?}"),
            }
            for (quiet, made) in [
                allocations(|| format.try_read(text).is_some()),
                allocations(|| format.try_read_value(text, |octets| octets.len()).is_some()),
            ] {
                assert_eq!(quiet, read.is_ok());
                assert!(made <= 1, "{format:?} {text:?}");
            }
            let mut room = Vec::with_capacity(text.len() + 8);
            room.push(7);
            let (into, made) = allocations(|| format.read_into(&mut room, text));
            assert_eq!(made, 0, "{format:?} {text:?}");
            assert_eq!(into.is_ok(), read.is_ok());
            if into.is_err() {
                assert_eq!(room, [7]);
            }
            let mut room = Vec::with_capacity(text.len() + 8);
            let (quiet, made) = allocations(|| format.try_read_into(&mut room, text));
            assert_eq!((quiet, made), (read.is_ok(), 0), "{format:?} {text:?}");
        }
    }
    // A text past the default bound, in every encoding, is refused for its size, with nothing
    // allocated.
    let over = vec![b'A'; 40 * 1024 * 1024];
    for &encoding in Encoding::ALL {
        let format = BytesFormat::new(encoding);
        let (refused, made) = allocations(|| format.read(&over).is_err());
        assert_eq!((refused, made), (true, 0), "{encoding:?}");
        let (refused, made) = allocations(|| format.try_read(&over).is_none());
        assert_eq!((refused, made), (true, 0), "{encoding:?}");
        let (refused, made) = allocations(|| format.read_into(&mut Vec::new(), &over).is_err());
        assert_eq!((refused, made), (true, 0), "{encoding:?}");
    }
}
