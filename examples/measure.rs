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
        "parse" => run(text.len(), || {
            format!("{} octets", parser.parse(&text).expect("read").len())
        }),
        "is_valid" => run(text.len(), || format!("{}", parser.is_valid(&text))),
        "text" => run(text.len(), || {
            format!("{} characters", encoding.text(&data).len())
        }),
        "fault" | "fault-last" => {
            let at = if what == "fault" { 0 } else { text.len() - 1 };
            text[at] = b'$';
            run(text.len(), || {
                format!("{:?}", parser.parse(&text).expect_err("refused"))
            })
        }
        "size" | "size-zero" => {
            let more = if what == "size" {
                encoding.text(&octets_plus(&data)).into_bytes()
            } else {
                vec![0; text.len() + 8]
            };
            run(more.len(), || {
                format!("{:?}", parser.parse(&more).expect_err("refused"))
            })
        }
        other => panic!("{other} is no measure"),
    };
    println!(
        "{what} {octets} octets, a text of {size} bytes: {answer}, {nanos} ns, {:.3} ns a byte",
        nanos as f64 / size as f64
    );
}

fn octets_plus(data: &[u8]) -> Vec<u8> {
    let mut more = data.to_vec();
    more.push(0);
    more
}

/// The best of five runs.
fn run(size: usize, mut work: impl FnMut() -> String) -> (String, u128, usize) {
    let mut best = u128::MAX;
    let mut answer = String::new();
    for _ in 0..5 {
        let start = Instant::now();
        answer = work();
        best = best.min(start.elapsed().as_nanos());
    }
    (answer, best, size)
}
