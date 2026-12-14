//! Measures a read and a write at a size: `measure <encoding> <what> <octets>`, where `what` is
//! one of `parse`, `is_valid`, `text`, `fault`, `fault-last`, `size` and `size-zero`. Run it in
//! release mode, under `/usr/bin/time -l` on macOS or `-v` on Linux for the peak memory.
//!
//! - `parse`, `is_valid`: a text of that many octets, read.
//! - `text`: that many octets, written.
//! - `fault`, `fault-last`: the same text with a byte out of the alphabet at its start, or at its
//!   end, refused. A last byte that replaces padding adds an octet to the count, so the text of
//!   a padded encoding can be refused for its size and not read.
//! - `size`: a text of one more octet than the largest that the options admit, refused. The options
//!   admit `octets`.
//! - `size-zero`: the same, of bytes that are zero, so that no page of it is touched unless read.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use ltr8_bytes::{BytesParser, Encoding};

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
    let parser = BytesParser::builder(encoding)
        .max_length(octets)
        .build()
        .expect("a parser");
    let data: Vec<u8> = (0..octets).map(|n| (n * 7 + n / 251) as u8).collect();
    let mut text = encoding.text(&data).into_bytes();
    let (answer, nanos, size) = match what.as_str() {
        "parse" => run(
            text.len(),
            5,
            || parser.parse(&text),
            |read| format!("{} octets", read.as_ref().expect("read").len()),
        ),
        "is_valid" => run(
            text.len(),
            5,
            || parser.is_valid(&text),
            |read| format!("{read}"),
        ),
        "text" => run(
            text.len(),
            5,
            || encoding.text(&data),
            |text| format!("{} characters", text.len()),
        ),
        "fault" | "fault-last" => {
            let at = if what == "fault" { 0 } else { text.len() - 1 };
            text[at] = b'$';
            run(
                text.len(),
                5,
                || parser.parse(&text),
                |read| format!("{:?}", read.as_ref().expect_err("refused")),
            )
        }
        "size" | "size-zero" => {
            let more = if what == "size" {
                encoding.text(&octets_plus(&data)).into_bytes()
            } else {
                vec![0; text.len() + 8]
            };
            // A refusal for size takes nanoseconds, so it is timed over many turns.
            run(
                more.len(),
                2_000_000,
                || parser.parse(&more),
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
