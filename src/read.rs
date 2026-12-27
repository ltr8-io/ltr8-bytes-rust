//! Reads a text to octets, or says whether it is of the encoding. The text is bytes, and an index
//! counts them.
//!
//! The text is judged as the hub's README says: its length in characters first, which are its code
//! points, each maximal subpart of ill-formed UTF-8 one, as ltr8-unicode-units counts them; then,
//! in base32, the run of `=` that ends it; then from the left. No byte beyond ASCII is in an
//! alphabet, so the first one is a fault, and every byte before it stands at its character's place.

use alloc::vec;
use alloc::vec::Vec;

use ltr8_unicode_units::code_point_length;

use crate::Encoding;
use crate::error::Reason;

/// A refusal of the syntax: the reason and the index, which a refusal of length has none of.
pub(crate) type Fault = (Reason, Option<usize>);

/// Where the octets go, or nowhere, for a read that makes none.
pub(crate) trait Out {
    /// Room for this many octets, asked once the text's length is known to be right.
    fn reserve(&mut self, octets: usize);
    /// A whole group of octets.
    fn put<const N: usize>(&mut self, octets: [u8; N]);
    /// The octets of a last, shorter group.
    fn put_slice(&mut self, octets: &[u8]);
}

/// Octets written by index into a buffer of the size that the text's size promises, after what
/// the buffer held. A read of a text of the encoding gives no more, since the characters judged are
/// no more than its bytes less its padding, and an index in place of a push for each group is
/// faster.
#[derive(Debug)]
pub(crate) struct Filled<'b> {
    buffer: &'b mut Vec<u8>,
    at: usize,
}

impl<'b> Filled<'b> {
    /// Octets to be written after what `buffer` holds.
    pub(crate) fn onto(buffer: &'b mut Vec<u8>) -> Self {
        let at = buffer.len();
        Self { buffer, at }
    }

    /// Cuts the buffer to the octets written, which are all of its room for a text of the
    /// encoding.
    pub(crate) fn finish(self) {
        self.buffer.truncate(self.at);
    }
}

impl Out for Filled<'_> {
    fn reserve(&mut self, octets: usize) {
        if self.buffer.capacity() == 0 {
            // A buffer of zeros from the allocator, which is faster than one filled.
            *self.buffer = vec![0; octets];
        } else {
            self.buffer.resize(self.at + octets, 0);
        }
    }

    // Inlined, since the call for each group costs more than the copy: 1.3 ns a byte against 0.8.
    #[inline(always)]
    fn put<const N: usize>(&mut self, octets: [u8; N]) {
        self.put_slice(&octets);
    }

    #[inline(always)]
    fn put_slice(&mut self, octets: &[u8]) {
        self.buffer[self.at..self.at + octets.len()].copy_from_slice(octets);
        self.at += octets.len();
    }
}

impl Out for () {
    fn reserve(&mut self, _: usize) {}

    fn put<const N: usize>(&mut self, _: [u8; N]) {}

    fn put_slice(&mut self, _: &[u8]) {}
}

/// What a byte is in no alphabet. A value of an alphabet is below 64.
const NONE: u8 = 0xFF;

const fn table(alphabet: &[u8], more: &[(u8, u8)]) -> [u8; 256] {
    let mut table = [NONE; 256];
    let mut at = 0;
    while at < alphabet.len() {
        table[alphabet[at] as usize] = at as u8;
        at += 1;
    }
    let mut at = 0;
    while at < more.len() {
        table[more[at].0 as usize] = more[at].1;
        at += 1;
    }
    table
}

static BASE64: [u8; 256] = table(
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
    &[],
);
static BASE64URL: [u8; 256] = table(
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
    &[],
);
static BASE32: [u8; 256] = table(b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567", &[]);
static BASE16: [u8; 256] = table(
    b"0123456789ABCDEF",
    &[
        (b'a', 10),
        (b'b', 11),
        (b'c', 12),
        (b'd', 13),
        (b'e', 14),
        (b'f', 15),
    ],
);

/// The code points of `text`, as ltr8-unicode-units counts them. Every count of a text's code
/// points goes through here, so that a test can hold how often a text is counted.
pub(crate) fn code_points(text: &[u8]) -> usize {
    #[cfg(test)]
    counted::COUNTS.with(|counts| counts.set(counts.get() + 1));
    code_point_length(text)
}

/// The code points of a text, counted once at most, and only by a read that answers a refusal's
/// reason.
///
/// A quiet read answers no reason, and every text whose reason the count decides is refused
/// whatever it is: one whose size is no whole number of quanta is refused by the scan too, and a
/// fault the scan finds is a refusal either way. So a quiet read counts nothing.
#[derive(Debug)]
pub(crate) struct Points<'t> {
    text: &'t [u8],
    /// `None` for a quiet read; else the count, once it is made.
    counted: Option<Option<usize>>,
}

impl<'t> Points<'t> {
    /// For a read that answers a refusal's reason.
    pub(crate) fn of(text: &'t [u8]) -> Self {
        Self {
            text,
            counted: Some(None),
        }
    }

    /// For a read that answers no reason, which counts nothing.
    pub(crate) fn quiet(text: &'t [u8]) -> Self {
        Self {
            text,
            counted: None,
        }
    }

    /// The code points, counted the first time they are asked; `None` for a quiet read.
    pub(crate) fn get(&mut self) -> Option<usize> {
        self.counted.is_some().then(|| self.count())
    }

    /// The code points, counted the first time they are asked, for the judging of a refusal.
    pub(crate) fn count(&mut self) -> usize {
        let text = self.text;
        *self
            .counted
            .get_or_insert(None)
            .get_or_insert_with(|| code_points(text))
    }
}

/// Reads `text`, whose size the options have judged, and puts its octets in `out`. `count` is the
/// number of octets that its size says it holds, and `points` the text's code points, which only a
/// refused text needs.
///
/// A text that is of the encoding is ASCII, and its code points are its bytes, so only a refused
/// text needs them counted. A text whose size is no whole number of quanta is refused if its code
/// points are no whole number either, and else it holds a byte beyond ASCII, which the scan finds.
/// Of one whose size is whole, the scan comes first, and a fault it finds is a refusal for the
/// length where the code points are not whole.
///
/// `missing` is the option `allow_missing_padding`, which only base64 and base64url are read with
/// ([`unpadded`]).
pub(crate) fn read<O: Out>(
    encoding: Encoding,
    text: &[u8],
    count: usize,
    missing: bool,
    points: &mut Points<'_>,
    out: &mut O,
) -> Result<(), Fault> {
    let quantum = match encoding {
        Encoding::Base64 | Encoding::Base64Url => 4,
        Encoding::Base32 => 8,
        Encoding::Base16 => 2,
    };
    if missing {
        let table = match encoding {
            Encoding::Base64 => &BASE64,
            Encoding::Base64Url => &BASE64URL,
            Encoding::Base32 | Encoding::Base16 => {
                unreachable!("a format of base32 or base16 is not made with missing padding")
            }
        };
        return unpadded(text, table, count, points, out);
    }
    let whole = text.len() % quantum == 0;
    // A quiet read has no count, and refuses the text here as the scan would.
    if !whole && points.get().is_none_or(|n| n % quantum != 0) {
        return Err((Reason::Length, None));
    }
    let read = match encoding {
        Encoding::Base64 => base64(text, &BASE64, count, false, out),
        Encoding::Base64Url => base64(text, &BASE64URL, count, false, out),
        Encoding::Base32 => base32(text, count, out),
        Encoding::Base16 => base16(text, count, out),
    };
    match read {
        Err(_) if whole && points.get().is_some_and(|n| n % quantum != 0) => {
            Err((Reason::Length, None))
        }
        read => read,
    }
}

/// What a quantum of base64 holds, from the left: how many `=` end it, or its first fault. `at` is
/// where the quantum starts. A quantum cut short is one of a text with a character beyond ASCII,
/// which is a fault before its end.
fn quantum64(quantum: &[u8], at: usize, table: &[u8; 256]) -> Result<usize, Fault> {
    let mut place = 0;
    while place < 4 {
        let Some(&byte) = quantum.get(place) else {
            return Err((Reason::Length, None));
        };
        let here = at + place;
        if table[byte as usize] != NONE {
            place += 1;
            continue;
        }
        if byte != b'=' {
            return Err((Reason::Character, Some(here)));
        }
        return match place {
            0 | 1 => Err((Reason::Padding, Some(here))),
            2 if quantum.get(3) == Some(&b'=') => Ok(2),
            2 => Err((Reason::Padding, Some(here))),
            _ => Ok(1),
        };
    }
    Ok(0)
}

/// Reads base64 or base64url under `allow_missing_padding`, as the hub's README, Missing padding,
/// says: as the text that `=` added at its end makes a whole number of quanta.
///
/// A text of 4n + 1 code points that does not end in `=` is refused for its length: its last
/// quantum is one character, which holds no octet. Any other is read from the left with its last
/// quantum padded, so a fault is at the first character that breaks the rules of a padded text. No
/// fault is at a `=` added: the one text whose added `=` would be its first fault is all of the
/// alphabet and of 4n + 1 characters, which is refused for its length first.
fn unpadded<O: Out>(
    text: &[u8],
    table: &[u8; 256],
    count: usize,
    points: &mut Points<'_>,
    out: &mut O,
) -> Result<(), Fault> {
    let ends_in_padding = text.last() == Some(&b'=');
    if !ends_in_padding
        && text.len() % 4 == 1
        // A text of ASCII of this size is refused for its length here, which spares the scan that
        // would find a fault in its last quantum, and one beyond ASCII may not be; a quiet read
        // has no count, and refuses it here as the scan would.
        && points.get().is_none_or(|n| n % 4 == 1)
    {
        return Err((Reason::Length, None));
    }
    match base64(text, table, count, true, out) {
        Err(_) if !ends_in_padding && points.get().is_some_and(|n| n % 4 == 1) => {
            Err((Reason::Length, None))
        }
        read => read,
    }
}

/// Reads base64 or base64url. Where `pad` is set, a last quantum cut short is read as if `=`
/// completed it.
fn base64<O: Out>(
    text: &[u8],
    table: &[u8; 256],
    count: usize,
    pad: bool,
    out: &mut O,
) -> Result<(), Fault> {
    out.reserve(count);
    let short = text.len() % 4;
    // The last quantum may end in padding, and any other may not, so it is kept for the end.
    let split = if short == 0 && !text.is_empty() {
        text.len() - 4
    } else {
        text.len() / 4 * 4
    };
    let (body, last) = text.split_at(split);
    let mut padded = [b'='; 4];
    let last = if pad && short != 0 {
        padded[..short].copy_from_slice(last);
        &padded[..]
    } else {
        last
    };
    for (number, quantum) in body.chunks_exact(4).enumerate() {
        let [a, b, c, d] = [0, 1, 2, 3].map(|at| table[quantum[at] as usize]);
        if (a | b | c | d) < 64 {
            let bits =
                (u32::from(a) << 18) | (u32::from(b) << 12) | (u32::from(c) << 6) | u32::from(d);
            let [_, x, y, z] = bits.to_be_bytes();
            out.put([x, y, z]);
            continue;
        }
        let at = number * 4;
        // A padded quantum with a text after it: the padding is a fault, and where it is.
        quantum64(quantum, at, table)?;
        return Err((Reason::Trailing, Some(at + 4)));
    }
    if last.is_empty() {
        return Ok(());
    }
    let pads = quantum64(last, split, table)?;
    // The padding is not a character, and holds no bits.
    let [a, b, c, d] = [0, 1, 2, 3].map(|at| u32::from(table[last[at] as usize] & 63));
    let (c, d) = match pads {
        0 => (c, d),
        1 => (c, 0),
        _ => (0, 0),
    };
    let bits = (a << 18) | (b << 12) | (c << 6) | d;
    out.put_slice(&bits.to_be_bytes()[1..4 - pads]);
    Ok(())
}

/// The sum of the values of five bits each, of a quantum of base32 or of part of one, as far as
/// they are all of the alphabet; or the place of the first byte that is not.
fn five_bits(chars: &[u8], at: usize) -> Result<u64, Fault> {
    let mut bits = 0u64;
    for (place, &byte) in chars.iter().enumerate() {
        let value = BASE32[byte as usize];
        if value == NONE {
            return Err((Reason::Character, Some(at + place)));
        }
        bits = (bits << 5) | u64::from(value);
    }
    Ok(bits)
}

fn base32<O: Out>(text: &[u8], count: usize, out: &mut O) -> Result<(), Fault> {
    // A run of `=` that no quantum ends in is a fault at its first, before any other.
    let run = text.iter().rev().take_while(|&&byte| byte == b'=').count();
    let data = text.len() - run;
    // The characters of the last quantum that the padding leaves.
    let last = match run {
        0 => 0,
        1 => 7,
        3 => 5,
        4 => 4,
        6 => 2,
        _ => return Err((Reason::Padding, Some(data))),
    };
    out.reserve(count);
    let (body, rest) = text[..data].split_at(data / 8 * 8);
    for (number, quantum) in body.chunks_exact(8).enumerate() {
        let values = [0, 1, 2, 3, 4, 5, 6, 7].map(|at| BASE32[quantum[at] as usize]);
        if values.iter().fold(0, |all, &value| all | value) < 32 {
            let bits = values
                .iter()
                .fold(0u64, |bits, &value| (bits << 5) | u64::from(value));
            let [_, _, _, a, b, c, d, e] = bits.to_be_bytes();
            out.put([a, b, c, d, e]);
        } else {
            five_bits(quantum, number * 8)?;
        }
    }
    let bits = five_bits(rest, body.len())?;
    if rest.len() != last {
        // Unreachable for a text of whole characters: a byte beyond ASCII was a fault above.
        return Err((Reason::Length, None));
    }
    // The characters give `rest.len() * 5` bits, and the whole octets are the first of them.
    let octets = rest.len() * 5 / 8;
    let bits = bits >> (rest.len() * 5 - octets * 8);
    out.put_slice(&bits.to_be_bytes()[8 - octets..]);
    Ok(())
}

fn base16<O: Out>(text: &[u8], count: usize, out: &mut O) -> Result<(), Fault> {
    out.reserve(count);
    for (number, pair) in text.chunks(2).enumerate() {
        let [high, low] = [0, 1].map(|at| pair.get(at).map_or(NONE, |&b| BASE16[b as usize]));
        if (high | low) < 16 {
            out.put([(high << 4) | low]);
            continue;
        }
        let at = number * 2;
        return Err(if high == NONE {
            (Reason::Character, Some(at))
        } else if low == NONE && pair.len() == 2 {
            (Reason::Character, Some(at + 1))
        } else {
            // Unreachable for a text whose length is whole in characters: an odd number of bytes
            // has a byte beyond ASCII, which was a fault above.
            (Reason::Length, None)
        });
    }
    Ok(())
}

/// How often the thread has counted a text, for the tests.
#[cfg(test)]
pub(crate) mod counted {
    use std::cell::Cell;
    use std::thread_local;

    thread_local! {
        pub(crate) static COUNTS: Cell<usize> = const { Cell::new(0) };
    }

    /// Runs `f` and answers how many times it counted a text.
    pub(crate) fn during<T>(f: impl FnOnce() -> T) -> (T, usize) {
        let before = COUNTS.with(Cell::get);
        let answer = f();
        (answer, COUNTS.with(Cell::get) - before)
    }
}
