//! Measures a read and a write at a size: `measure <encoding> <what> <octets>`, where `what` is
//! one of `read`, `is_valid`, `write`, `fault`, `fault-last`, `size` and `size-zero`. Run it in
//! release mode, under `/usr/bin/time -l` on macOS or `-v` on Linux for the peak memory.
//!
//! - `read`, `is_valid`: a text of that many octets, read.
//! - `write`: that many octets, written into a `String`.
//! - `fault`, `fault-last`: the same text with a byte out of the alphabet at its start, or at its
//!   end, refused. A last byte that replaces padding adds an octet to the count, so the text of
//!   a padded encoding can be refused for its size and not read.
//! - `size`: a text of one more octet than the largest that the options admit, refused. The options
//!   admit `octets`.
//! - `size-zero`: the same, of bytes that are zero, which are read to count.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use ltr8_bytes::{BytesFormat, Encoding};

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, encoding, what, octets] = &args[..] else {
        panic!("measure <encoding> <what> <octets>");
    };
    let encoding = match encoding.as_str() {
        "base64" => Encoding::Base64,
        "base64url" => Encoding::Base64Url,
        "base32" => Encoding::Base32,
        "base16" => Encoding::Base16,
        other => panic!("{other} is no encoding"),
    };
    let octets: usize = octets.parse().expect("a number");
    let format = BytesFormat::builder()
        .encoding(encoding)
        .max_length(octets as u64)
        .build()
        .expect("a format");
    let data: Vec<u8> = (0..octets).map(|n| (n * 7 + n / 251) as u8).collect();
    let mut text = spelt(encoding, &data).into_bytes();
    let (answer, nanos, size) = match what.as_str() {
        "read" => run(
            text.len(),
            5,
            || format.read(&text),
            |read| format!("{} octets", read.as_ref().expect("read").len()),
        ),
        "is_valid" => run(
            text.len(),
            5,
            || format.is_valid(&text),
            |read| format!("{read}"),
        ),
        "write" => run(
            text.len(),
            5,
            || {
                let mut text = String::new();
                format.write(&mut text, &data).expect("written");
                text
            },
            |text| format!("{} characters", text.len()),
        ),
        "fault" | "fault-last" => {
            let at = if what == "fault" { 0 } else { text.len() - 1 };
            text[at] = b'$';
            run(
                text.len(),
                5,
                || format.read(&text),
                |read| format!("{:?}", read.as_ref().expect_err("refused")),
            )
        }
        "size" | "size-zero" => {
            let more = if what == "size" {
                spelt(encoding, &octets_plus(&data)).into_bytes()
            } else {
                vec![0; text.len() + 8]
            };
            // A refusal for size counts the code points of the text, so few turns time it.
            run(
                more.len(),
                20,
                || format.read(&more),
                |read| format!("{:?}", read.as_ref().expect_err("refused")),
            )
        }
        other => panic!("{other} is no measure"),
    };
    println!(
        "{what} {octets} octets, a text of {size} bytes: {answer}, {nanos:.1} ns, {:.3} ns a byte",
        nanos / size as f64
    );
}

fn octets_plus(data: &[u8]) -> Vec<u8> {
    let mut more = data.to_vec();
    more.push(0);
    more
}

/// The time of one call, the best of five runs of `turns` calls each. The answer is shown after
/// the clock has stopped, and is of the last call.
fn run<T>(
    size: usize,
    turns: u32,
    mut call: impl FnMut() -> T,
    show: impl Fn(&T) -> String,
) -> (String, f64, usize) {
    let mut best = f64::MAX;
    let mut last = None;
    for _ in 0..5 {
        // The last answer of the run before is dropped before this one starts, so that only one
        // answer is held when the memory is read.
        last = None;
        let start = Instant::now();
        for turn in 0..turns {
            let answer = black_box(call());
            if turn + 1 == turns {
                last = Some(answer);
            }
        }
        best = best.min(start.elapsed().as_nanos() as f64 / f64::from(turns));
    }
    (show(&last.expect("a call")), best, size)
}

/// The text of any number of octets: written by the format of no option in pieces of 15 MiB,
/// which it admits, and whose texts are whole quanta of every encoding.
fn spelt(encoding: Encoding, octets: &[u8]) -> String {
    let mut text = String::new();
    for piece in octets.chunks(15 << 20) {
        BytesFormat::new(encoding)
            .write(&mut text, piece)
            .expect("octets the format of no option writes");
    }
    text
}
