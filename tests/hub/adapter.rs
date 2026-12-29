//! What ltr8-bytes states to the shared reader of case format version 3: its four formats, each a
//! `BytesFormat` of one encoding, how each is made from a case's options, every entry point, its
//! values both ways, its refusals, and the figures of a run of the hub's suite. This is the one
//! file of the suite's reader that names the library.

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};

use ltr8_bytes::{BuildError, BytesFormat, BytesParserError, Constraint, Encoding, Reason};
use serde_json::{Value, json};

#[path = "counts.rs"]
mod counts;

use crate::asks;
use crate::reader::adapter::{
    Adapter, Handed, Kind, Listing, Made, MadeRefusal, Options, Pin, PortError, Refusal, Said,
    Section, Unstated, WriteEntry, WriteText, boolean_shape, integer_shape, text_shape,
};
use crate::reader::json::Json;
use crate::reader::judge::{Asks, Format};

// The format of no option is a `const` item, which this compiles only where it is.
const _: BytesFormat = BytesFormat::STANDARD;

/// The adapter of the port.
pub fn adapter() -> Adapter {
    Adapter {
        hub: "ltr8-bytes",
        source: &["src"],
        crate_name: "ltr8_bytes",
        variable: "LTR8_HUB_BYTES",
        pin: Pin {
            script: "scripts/fetch-references.sh",
            name: "HUB_PIN",
        },
        formats: vec![
            format("base64", Encoding::Base64),
            format("base64url", Encoding::Base64Url),
            format("base32", Encoding::Base32),
            format("base16", Encoding::Base16),
        ],
        declared: vec![(
            "lone_surrogates",
            "a Rust text is UTF-8 or octets, and neither holds a lone surrogate",
        )],
        own: vec![("allow_missing_padding", |case| {
            case.id.starts_with("choice-missing-padding.")
                || case
                    .options
                    .as_ref()
                    .is_some_and(|o| o.contains_key("allow_missing_padding"))
        })],
        sections: vec![
            (
                "The formats",
                Section::Nothing(
                    "its table names the four formats, their alphabets, quanta and padding, and \
                     its rules of a text, its length and octets that are no UTF-8 are the answers \
                     the cases of each family state, judged as every case is",
                ),
            ),
            (
                "The reasons",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways; \
                     its order of judgement and its indexes are the cases' answers",
                ),
            ),
            (
                "What a refusal holds",
                Section::Nothing(
                    "it states again the contract's rule that a refusal holds nothing of the \
                     text, which the reader holds of every refusal",
                ),
            ),
            (
                "The options",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways; the \
                     texts and octets of 16 MiB and more that it states, which no case holds, are \
                     held by the port's own tests in tests/limits.rs",
                ),
            ),
            (
                "A write",
                Section::Nothing(
                    "it states the contract's rule of a write for these formats, which the reader \
                     holds of every value case and every text written",
                ),
            ),
            (
                "Missing padding",
                Section::Nothing(
                    "its order of judging is the answers of the cases of missing-padding and \
                     choice-missing-padding; its table works the rules through texts after a \
                     whole quantum, of which 18 of the 29 are no case, and no reader asks a table",
                ),
            ),
            (
                "The choices",
                Section::Nothing(
                    "its table names the cases that rest on a choice outside the families of \
                     choice-, each judged by its stated answer as every case is",
                ),
            ),
            (
                "The tools",
                Section::Nothing("it states how the hub writes and checks its suite"),
            ),
        ],
        differences: vec![],
        counts: counts::COUNTS,
        untabled: vec![],
        uncased: vec![],
        set_aside: vec![],
        debug_by_hand: vec![],
        debug_in_macro: vec![],
        port_tests: vec![
            (
                "the texts and octets of 16 MiB and more of the section The options, by default",
                "sixteen_mib_of_octets_are_read_and_written_by_default_and_one_more_is_refused",
            ),
            (
                "the texts and octets of 128 MiB and more of the section The options, under a \
                 max_length of 128 MiB",
                "a_max_length_of_128_mib_reads_and_writes_that_many_octets_and_refuses_one_more",
            ),
            (
                "the texts and octets of 128 MiB and more of the section The options, under a \
                 length of 10",
                "a_length_of_10_refuses_128_mib_for_length_and_one_more_for_max_length",
            ),
            (
                "a refused read_into and try_read_into, which leave the caller's Vec as it was \
                 given",
                "every_read_of_a_text_answers_alike_and_write_str_goes_with_read_str",
            ),
        ],
        value_members: vec![],
    }
}

fn reason_name(reason: Reason) -> &'static str {
    match reason {
        Reason::Length => "LENGTH",
        Reason::Character => "CHARACTER",
        Reason::Padding => "PADDING",
        Reason::Trailing => "TRAILING",
        _ => "a reason this adapter does not know",
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        Constraint::Length => "length",
        _ => "a constraint this adapter does not know",
    }
}

impl PortError for BytesParserError {
    fn said(&self) -> Said {
        match *self {
            BytesParserError::Syntax { reason, index, .. } => {
                let said = Said::new(Kind::Syntax, reason_name(reason));
                match index {
                    Some(index) => said.index(index),
                    None => said,
                }
            }
            BytesParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(Some(count))
                .bound(json!(bound)),
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

/// The two variants of the one error type, each with its kind.
fn refusals() -> Vec<Refusal> {
    let row = |kind, variant| Refusal {
        kind,
        type_name: "BytesParserError",
        variant,
        names: &[],
        stands: false,
    };
    vec![row(Kind::Syntax, "Syntax"), row(Kind::Constraint, "Length")]
}

/// A case's options are below 0 where a `u64` of the library's cannot hold them.
const UNSTATED: Unstated = Unstated::BelowZero { ty: "u64" };

/// The format of an encoding made from a case's options, or their refusal.
fn make(encoding: Encoding, options: Option<&Options>) -> Made<BytesFormat> {
    let mut b = BytesFormat::builder().encoding(encoding);
    for (name, value) in options.into_iter().flatten() {
        let octets = || {
            let n = value
                .as_i64()
                .unwrap_or_else(|| panic!("{name} is {value}, no integer"));
            u64::try_from(n).ok()
        };
        b = match name.as_str() {
            "min_length" => match octets() {
                Some(n) => b.min_length(n),
                None => return Made::Unstated(UNSTATED),
            },
            "max_length" => match octets() {
                Some(n) => b.max_length(n),
                None => return Made::Unstated(UNSTATED),
            },
            "length" => match octets() {
                Some(n) => b.length(n),
                None => return Made::Unstated(UNSTATED),
            },
            "allow_missing_padding" => b.allow_missing_padding(
                value
                    .as_bool()
                    .unwrap_or_else(|| panic!("allow_missing_padding is {value}, no boolean")),
            ),
            other => panic!("the option {other} is none this adapter knows"),
        };
    }
    made(b.build())
}

fn made(built: Result<BytesFormat, BuildError>) -> Made<BytesFormat> {
    match built {
        Ok(format) => Made::Format(format),
        Err(error) => Made::Refused(MadeRefusal::of(&error)),
    }
}

/// The octets of a value as the hub states them: lower-case base16, two digits an octet.
fn octets_of(value: &Json) -> Result<Vec<u8>, &'static str> {
    let text = value.as_str().ok_or("a value that is no text")?;
    if text.len() % 2 != 0 {
        return Err("a value of an odd number of digits");
    }
    (0..text.len())
        .step_by(2)
        .map(|at| {
            text.get(at..at + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .ok_or("a value that is no base16")
        })
        .collect()
}

fn hex(octets: &[u8]) -> Json {
    let mut text = String::with_capacity(octets.len() * 2);
    for octet in octets {
        text.push_str(&format!("{octet:02x}"));
    }
    Value::String(text)
}

#[allow(clippy::ptr_arg)]
fn octets_fields(octets: &Vec<u8>) -> Json {
    hex(octets)
}

/// What a caller's `Vec` holds before a read into it: an octet that is no UTF-8, and room.
const HELD: u8 = 0xC3;

thread_local! {
    /// The caller's `Vec` of the last read into one, put here when the read's call ends.
    static INTO: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// A caller's `Vec` that holds an octet already, which a read appends to. It is a temporary of
/// the entry's call, and it puts what it holds where `Appended` finds it when the call ends.
struct Into(Vec<u8>);

fn into() -> Into {
    let mut held = Vec::with_capacity(64);
    held.push(HELD);
    Into(held)
}

impl Deref for Into {
    type Target = Vec<u8>;
    fn deref(&self) -> &Vec<u8> {
        &self.0
    }
}

impl DerefMut for Into {
    fn deref_mut(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

impl Drop for Into {
    fn drop(&mut self) {
        let held = std::mem::take(&mut self.0);
        INTO.with(|into| *into.borrow_mut() = Some(held));
    }
}

/// The answer of a read into a caller's `Vec`: what it appended, read once its call has ended.
struct Appended;

/// The octets a read into a caller's `Vec` appended after what it held, or what tells that it
/// changed what it held.
fn appended_fields(_: &Appended) -> Json {
    match INTO.with(|into| into.borrow_mut().take()) {
        Some(held) => match held.split_first() {
            Some((&HELD, octets)) => hex(octets),
            _ => json!("the octets the Vec held before the read were changed"),
        },
        None => json!("no Vec was handed back"),
    }
}

/// The figure of the first three options, as a refusal holds it.
fn option_figure(_: &str, value: &Json) -> Option<Json> {
    value.as_u64().map(|n| json!(n))
}

fn listing(encoding: Encoding) -> Listing {
    let reasons: &[&'static str] = match encoding {
        Encoding::Base32 => &["LENGTH", "CHARACTER", "PADDING"],
        Encoding::Base16 => &["LENGTH", "CHARACTER"],
        _ => &["LENGTH", "CHARACTER", "PADDING", "TRAILING"],
    };
    Listing {
        options: vec![
            ("min_length", integer_shape),
            ("max_length", integer_shape),
            ("length", integer_shape),
            ("allow_missing_padding", boolean_shape),
        ],
        reasons: reasons.iter().map(|r| (*r, *r != "LENGTH")).collect(),
        constraints: vec!["min_length", "max_length", "length"],
        value: Some(text_shape),
        defaults: vec!["max_length"],
        writes: true,
        writes_value: true,
        reads_text: true,
        value_lengths: vec!["min_length", "max_length", "length"],
        ..Listing::default()
    }
}

/// The accessors and the builder of a format, which make and rebuilt ask, and no entry point.
const MADE_BY: &str = "made by the builder, and read back by rebuilt from its accessors";

fn format(name: &'static str, encoding: Encoding) -> Box<dyn Asks> {
    let make: fn(Option<&Options>) -> Made<BytesFormat> = match encoding {
        Encoding::Base64 => |o| make(Encoding::Base64, o),
        Encoding::Base64Url => |o| make(Encoding::Base64Url, o),
        Encoding::Base32 => |o| make(Encoding::Base32, o),
        _ => |o| make(Encoding::Base16, o),
    };
    let mut f = Format::new(name, listing(encoding), make, octets_of, octets_fields);
    f.options_refusal = "BuildError";
    if encoding == Encoding::Base64 {
        f.standard = Some(("STANDARD", BytesFormat::STANDARD));
    }
    f.rebuilt = Some(|f| {
        let mut b = BytesFormat::builder()
            .encoding(f.encoding())
            .min_length(f.min_length())
            .max_length(f.max_length())
            .allow_missing_padding(f.allow_missing_padding());
        if let Some(n) = f.length() {
            b = b.length(n);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = vec![
        asks!(read_str, octets_fields => |f, t| f.read(t)),
        asks!(read_octets, octets_fields => |f, t| f.read(t)),
        asks!(quiet_str, octets_fields => |f, t| f.try_read(t)),
        asks!(quiet_octets, octets_fields => |f, t| f.try_read(t)),
        asks!(narrower_str, appended_fields => |f, t| f.read_into(&mut into(), t).map(|()| Appended)),
        asks!(narrower_octets, appended_fields => |f, t| f.read_into(&mut into(), t).map(|()| Appended)),
        asks!(quiet_str, appended_fields => |f, t| f.try_read_into(&mut into(), t).then_some(Appended)),
        asks!(quiet_octets, appended_fields => |f, t| f.try_read_into(&mut into(), t).then_some(Appended)),
        asks!(check_str => |f, t| f.is_valid(t)),
        asks!(check_octets => |f, t| f.is_valid(t)),
        asks!(borrowed_str => |f, t| f.read_str(t)),
        asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
        asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
        asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
        asks!(by_value_str(Handed::ValueAlone) => |f, t, k| f.read_value(t, |octets| k(hex(&octets)))),
        asks!(by_value_octets(Handed::ValueAlone) => |f, t, k| f.read_value(t, |octets| k(hex(&octets)))),
        asks!(quiet_by_value_str(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |octets| k(hex(&octets)))),
        asks!(quiet_by_value_octets(Handed::ValueAlone) => |f, t, k| f.try_read_value(t, |octets| k(hex(&octets)))),
    ];
    let write: WriteEntry<BytesFormat, Vec<u8>> = asks!(write | f, v, s | f.write(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(v)));
    let text: WriteText<BytesFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals();
    f.option_figure = option_figure;
    f.unasked = [
        "builder",
        "new",
        "STANDARD",
        "encoding",
        "length",
        "min_length",
        "max_length",
        "allow_missing_padding",
    ]
    .iter()
    .map(|m| (*m, MADE_BY))
    .collect();
    f.reaches = vec![
        "BytesFormatBuilder",
        "BuildError",
        "Sink",
        "Encoding",
        "Reason",
        "Constraint",
    ];
    Box::new(f)
}
