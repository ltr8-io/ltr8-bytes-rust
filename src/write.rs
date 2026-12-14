//! Writes octets as text: padded always, base32 in upper case and base16 in lower case.

use alloc::string::String;
use alloc::vec::Vec;

use crate::Encoding;

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const BASE16: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn write(encoding: Encoding, octets: &[u8]) -> String {
    let text = match encoding {
        Encoding::Base64 => base64(octets, BASE64),
        Encoding::Base64Url => base64(octets, BASE64URL),
        Encoding::Base32 => base32(octets),
        Encoding::Base16 => base16(octets),
    };
    String::from_utf8(text).expect("every byte written is ASCII")
}

/// A buffer for `groups` of `size` characters each. It panics, as `Vec` does, where that is more
/// than memory can address.
fn buffer(octets: usize, per: usize, size: usize) -> Vec<u8> {
    let groups = octets.div_ceil(per);
    let length = groups
        .checked_mul(size)
        .filter(|&n| isize::try_from(n).is_ok());
    Vec::with_capacity(length.expect("the text would be longer than memory can address"))
}

fn base64(octets: &[u8], alphabet: &[u8; 64]) -> Vec<u8> {
    let mut text = buffer(octets.len(), 3, 4);
    let letter = |bits: u32, shift: u32| alphabet[((bits >> shift) & 63) as usize];
    for group in octets.chunks(3) {
        let bits = group.iter().enumerate().fold(0, |bits, (at, &octet)| {
            bits | (u32::from(octet) << (16 - 8 * at))
        });
        text.extend_from_slice(&[letter(bits, 18), letter(bits, 12)]);
        text.push(if group.len() > 1 {
            letter(bits, 6)
        } else {
            b'='
        });
        text.push(if group.len() > 2 {
            letter(bits, 0)
        } else {
            b'='
        });
    }
    text
}

fn base32(octets: &[u8]) -> Vec<u8> {
    let mut text = buffer(octets.len(), 5, 8);
    for group in octets.chunks(5) {
        let bits = group.iter().enumerate().fold(0u64, |bits, (at, &octet)| {
            bits | (u64::from(octet) << (32 - 8 * at))
        });
        // Octets of 1, 2, 3, 4 and 5 are written in 2, 4, 5, 7 and 8 characters.
        let written = (group.len() * 8).div_ceil(5);
        for place in 0..8 {
            text.push(if place < written {
                BASE32[((bits >> (35 - 5 * place)) & 31) as usize]
            } else {
                b'='
            });
        }
    }
    text
}

fn base16(octets: &[u8]) -> Vec<u8> {
    let mut text = Vec::with_capacity(
        octets
            .len()
            .checked_mul(2)
            .filter(|&n| isize::try_from(n).is_ok())
            .expect("the text would be longer than memory can address"),
    );
    for &octet in octets {
        text.extend_from_slice(&[
            BASE16[usize::from(octet >> 4)],
            BASE16[usize::from(octet & 15)],
        ]);
    }
    text
}
