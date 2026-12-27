//! Writes octets as text: padded always, base32 in upper case and base16 in lower case.
//!
//! The text is spelt into a buffer on the stack, a few hundred characters at a time, and each
//! piece is appended to the sink, so a write allocates nothing but what the sink grows by.

use crate::Encoding;
use crate::sink::Sink;

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const BASE16: &[u8; 16] = b"0123456789abcdef";

/// The characters of one piece, a whole number of quanta of every encoding.
const PIECE: usize = 640;

/// Spells octets into a buffer that has room for them, and answers the characters written.
type Spell = fn(&[u8], &mut [u8]) -> usize;

/// The number of characters that `octets` octets are written in, padding included, or `None`
/// where that is more than memory can address.
pub(crate) fn text_length(encoding: Encoding, octets: usize) -> Option<usize> {
    let (per, size) = match encoding {
        Encoding::Base64 | Encoding::Base64Url => (3, 4),
        Encoding::Base32 => (5, 8),
        Encoding::Base16 => (1, 2),
    };
    octets
        .div_ceil(per)
        .checked_mul(size)
        .filter(|&n| isize::try_from(n).is_ok())
}

/// Appends the text of `octets` to `sink`.
///
/// # Panics
///
/// Where the text would be longer than memory can address, which no format's bound admits.
pub(crate) fn write<S: Sink + ?Sized>(encoding: Encoding, octets: &[u8], sink: &mut S) {
    let length = text_length(encoding, octets.len())
        .expect("the text would be longer than memory can address");
    sink.reserve_bytes(length);
    let (per, spell): (usize, Spell) = match encoding {
        Encoding::Base64 => (PIECE / 4 * 3, |o, t| base64(o, BASE64, t)),
        Encoding::Base64Url => (PIECE / 4 * 3, |o, t| base64(o, BASE64URL, t)),
        Encoding::Base32 => (PIECE / 8 * 5, base32),
        Encoding::Base16 => (PIECE / 2, base16),
    };
    let mut piece = [0u8; PIECE];
    for octets in octets.chunks(per) {
        let written = spell(octets, &mut piece);
        let text = core::str::from_utf8(&piece[..written]).expect("every byte written is ASCII");
        sink.append(text);
    }
}

/// Spells `octets` into `text`, which has room for them, and answers the characters written.
fn base64(octets: &[u8], alphabet: &[u8; 64], text: &mut [u8]) -> usize {
    let letter = |bits: u32, shift: u32| alphabet[((bits >> shift) & 63) as usize];
    let mut at = 0;
    for group in octets.chunks(3) {
        let bits = group.iter().enumerate().fold(0, |bits, (at, &octet)| {
            bits | (u32::from(octet) << (16 - 8 * at))
        });
        text[at] = letter(bits, 18);
        text[at + 1] = letter(bits, 12);
        text[at + 2] = if group.len() > 1 {
            letter(bits, 6)
        } else {
            b'='
        };
        text[at + 3] = if group.len() > 2 {
            letter(bits, 0)
        } else {
            b'='
        };
        at += 4;
    }
    at
}

fn base32(octets: &[u8], text: &mut [u8]) -> usize {
    let mut at = 0;
    for group in octets.chunks(5) {
        let bits = group.iter().enumerate().fold(0u64, |bits, (at, &octet)| {
            bits | (u64::from(octet) << (32 - 8 * at))
        });
        // Octets of 1, 2, 3, 4 and 5 are written in 2, 4, 5, 7 and 8 characters.
        let written = (group.len() * 8).div_ceil(5);
        for place in 0..8 {
            text[at + place] = if place < written {
                BASE32[((bits >> (35 - 5 * place)) & 31) as usize]
            } else {
                b'='
            };
        }
        at += 8;
    }
    at
}

fn base16(octets: &[u8], text: &mut [u8]) -> usize {
    for (at, &octet) in octets.iter().enumerate() {
        text[2 * at] = BASE16[usize::from(octet >> 4)];
        text[2 * at + 1] = BASE16[usize::from(octet & 15)];
    }
    2 * octets.len()
}
