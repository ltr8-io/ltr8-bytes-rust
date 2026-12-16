//! Asks the library every case of the hub's conformance suite but those of a lone surrogate.

mod suite;

use std::collections::BTreeMap;
use std::path::Path;

use ltr8_bytes::{BytesParser, BytesParserError, Constraint, Encoding, Reason};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// What a read answers, in the suite's terms. An accepted text gives its octets as base16.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(String),
    Reason(&'static str, Option<usize>),
    Constraint(&'static str),
}

/// How a case's options come out.
enum Made {
    Parser(BytesParser),
    Refused,
    /// An option that a `usize` holds no value for, so that no program can give it.
    Unspeakable,
}

#[derive(Debug)]
enum Asking {
    Asked,
    Unspeakable,
}

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 14] = [
    ("alphabets", 554),
    ("beyond-ascii", 320),
    ("choice-length-limit", 411),
    ("choice-trailing-bits", 62),
    ("first-fault", 35),
    ("host-decoders", 149),
    ("lengths", 70),
    ("module-tables", 48),
    ("no-utf8", 555),
    ("octets", 724),
    ("options", 226),
    ("padding", 145),
    ("rfc-vectors", 28),
    ("sampled", 600),
];

/// The formats and the cases of each.
const FORMATS: [(&str, usize); 4] = [
    ("base16", 962),
    ("base32", 916),
    ("base64", 1156),
    ("base64url", 893),
];

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-bytes", "LTR8_HUB_BYTES"));
    let mut failures = Vec::new();
    let mut skipped = 0;
    let mut octets = 0;
    let mut unspeakable = 0;
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        let family = case.id.split('.').next().expect("a family");
        *families.entry(family).or_default() += 1;
        *formats.entry(case.format.as_str()).or_default() += 1;
        if matches!(case.asked, Asked::LoneSurrogates) {
            skipped += 1;
            continue;
        }
        if matches!(case.asked, Asked::Octets(_)) {
            octets += 1;
        }
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let ran = suite.cases.len() - skipped;
    println!(
        "{} files, {ran} cases run, {} passed, {skipped} skipped for lone_surrogates, {} faults; \
         {unspeakable} of those run state an option that a usize cannot hold",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        failures.is_empty(),
        "{} failed: {failures:#?}",
        failures.len()
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    assert_eq!(families, BTreeMap::from(FAMILIES));
    assert_eq!(formats, BTreeMap::from(FORMATS));
    assert_eq!(
        (suite.files, suite.cases.len(), ran, skipped),
        (14, 3927, 3863, 64)
    );
    // The README's table of capabilities is held to the cases that mark each.
    assert_eq!(
        suite.capabilities,
        BTreeMap::from([
            ("lone_surrogates".to_owned(), 64),
            ("octets".to_owned(), 555)
        ])
    );
    assert_eq!(
        octets, 555,
        "the cases of octets are run, and none is skipped"
    );
    assert_eq!(
        unspeakable, 12,
        "the cases of an option below 0 are run, as refusals of the options"
    );
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Err("the suite is of version 3 of the case format, and this reader reads 2".into())
    );
    assert_eq!(
        suite::check_version("# The suite\n"),
        Err("the suite's README states no version of the case format".into())
    );
}

/// A suite that is not fetched fails the tests, and is never skipped.
#[test]
#[should_panic(expected = "run scripts/fetch-references.sh")]
fn a_suite_that_is_not_fetched_fails() {
    suite::cases_in(Path::new("/nonexistent/hub"));
}

/// An option the reader passed over would leave a case that passes for another reason.
#[test]
fn a_case_of_an_option_not_known_fails() {
    let judged = |options: Value| {
        judge(&Case {
            id: "a-case".into(),
            format: "base64".into(),
            options: options.as_object().expect("an object").clone(),
            asked: Asked::Options,
            answer: Answer::Options,
        })
        .map(|_| ())
    };
    assert_eq!(judged(json!({ "max_length": 5, "min_length": 6 })), Ok(()));
    let refusal = judged(json!({ "max_length": 5, "allow_space": true })).expect_err("a fault");
    assert!(refusal.contains("does not know"), "{refusal}");
    let refusal = judged(json!({ "max_length": "5" })).expect_err("a fault");
    assert!(refusal.contains("no whole number"), "{refusal}");
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| Case {
        id: "a-case".into(),
        format: "base64".into(),
        options: Map::new(),
        asked: Asked::Text("T$Fu".into()),
        answer: Answer::Reason("CHARACTER".into(), Some(index)),
    };
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(5)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each kind, is found by the reader. `ltr8cases.py plant` does the
/// same to a copy of the whole suite, which `scripts/test-planted.sh` runs.
#[test]
fn a_wrong_answer_fails() {
    let case = |format: &str, input: &str, answer: Answer, options: Value| Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
    };
    let reason = |reason: &str, index| Answer::Reason(reason.into(), index);
    let constraint = |name: &str| Answer::Constraint(name.into());
    let accepted =
        |octets: &str, written: &str| Answer::Accepted(json!(octets), Some(written.into()));
    let none = || json!({});

    // The right answers, so that each wrong one below fails for what it plants.
    assert!(judge(&case("base64", "TWE", reason("LENGTH", None), none())).is_ok());
    assert!(judge(&case("base64", "TW=u", reason("PADDING", Some(2)), none())).is_ok());
    assert!(
        judge(&case(
            "base64",
            "TQ==TQ==",
            reason("TRAILING", Some(4)),
            none()
        ))
        .is_ok()
    );
    assert!(judge(&case("base64", "TWFu", accepted("4d616e", "TWFu"), none())).is_ok());
    assert!(judge(&case("base16", "4D", accepted("4d", "4d"), none())).is_ok());
    assert!(
        judge(&case(
            "base64",
            "TWFu",
            constraint("max_length"),
            json!({ "max_length": 2 })
        ))
        .is_ok()
    );

    // The reason, the index, the constraint, the octets, the written text and the verdict.
    let wrong = [
        case("base64", "TWE", reason("CHARACTER", None), none()),
        case("base64", "TWE", reason("LENGTH", Some(0)), none()),
        case("base64", "TW=u", reason("PADDING", Some(3)), none()),
        case("base64", "TW=u", reason("TRAILING", Some(2)), none()),
        case("base64", "TQ==TQ==", reason("TRAILING", None), none()),
        case("base64", "TWFu", accepted("4d616f", "TWFu"), none()),
        case("base64", "TWFu", accepted("4d616e", "TWFv"), none()),
        case("base16", "4D", accepted("4d", "4D"), none()),
        case("base64", "TWFu", reason("LENGTH", None), none()),
        case("base64", "TWFu", Answer::Options, none()),
        case(
            "base64",
            "TWFu",
            constraint("min_length"),
            json!({ "max_length": 2 }),
        ),
        case(
            "base64",
            "TWFu",
            constraint("max_length"),
            json!({ "max_length": 3 }),
        ),
        case(
            "base64",
            "TWFu",
            Answer::Options,
            json!({ "max_length": 2 }),
        ),
    ];
    for case in wrong {
        let input = match &case.asked {
            Asked::Text(text) => text.clone(),
            _ => unreachable!(),
        };
        assert!(judge(&case).is_err(), "{input}");
    }
}

fn judge(case: &Case) -> Result<Asking, String> {
    let encoding = encoding_named(&case.format)?;
    if let Asked::Value(value) = &case.asked {
        // A value is octets, written as base16, and the writer writes them.
        let (Answer::Written(written), Some(octets)) = (&case.answer, value.as_str()) else {
            return Err("is no write that this port has".into());
        };
        let octets = unhex(octets)?;
        let wrote = encoding.text(&octets);
        return if wrote == *written {
            Ok(Asking::Asked)
        } else {
            Err(format!("expected {written}, wrote {wrote}"))
        };
    }
    let made = make(encoding, &case.options)?;
    let parser = match (made, &case.answer) {
        (Made::Parser(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Parser(parser), _) => parser,
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
        _ => return Err("the options are refused".into()),
    };
    let (text, units): (Vec<u8>, Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes().to_vec(), Some(text)),
        Asked::Octets(octets) => (octets.clone(), None),
        _ => return Err("asks nothing".into()),
    };
    let expected = match &case.answer {
        Answer::Accepted(octets, _) => Said::Accepted(octets.as_str().ok_or("no octets")?.into()),
        Answer::Reason(reason, index) => Said::Reason(
            reason_named(reason)?,
            index
                .map(|index| byte_index(units, &text, index))
                .transpose()?,
        ),
        Answer::Constraint(constraint) => Said::Constraint(constraint_named(constraint)?),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };
    let accepted = matches!(expected, Said::Accepted(_));

    // The same text inside a larger one, read from a slice of it, as if it were all there is.
    // What stands before and after changes no answer, and an index counts from the slice.
    let mut said = vec![("bytes", ask(&parser, &text))];
    for (before, after) in [
        ("", ""),
        ("A", "A"),
        ("=", "="),
        ("\u{e9}", "\u{e9}"),
        ("TWFu", ""),
    ] {
        let mut larger = before.as_bytes().to_vec();
        larger.extend(&text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        said.push(("a slice of bytes", ask(&parser, slice)));
    }
    if let Some(text) = units {
        said.push(("text", ask(&parser, text)));
        said.push(("owned text", ask(&parser, &text.to_owned())));
    }
    if case.options.is_empty() {
        said.push(("encoding.parse", said_of(encoding.parse(&text))));
        if units.is_some() {
            let text = String::from_utf8(text.clone()).map_err(|e| e.to_string())?;
            said.push(("encoding.parse of a str", said_of(encoding.parse(&text))));
        }
        let built = BytesParser::builder(encoding)
            .build()
            .map_err(|e| e.to_string())?;
        said.push(("a parser built with no option", ask(&built, &text)));
        if parser != BytesParser::new(encoding) || built != parser {
            return Err("a parser of no option is not the parser of the encoding".into());
        }
        if encoding.is_valid(&text) != accepted {
            return Err(format!("encoding.is_valid answered {}", !accepted));
        }
    }
    for (entry, said) in said {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    if parser.is_valid(&text) != accepted {
        return Err(format!("is_valid answered {}", !accepted));
    }

    // The value is judged by the options where a read gives it: the text read with no option.
    match (&case.answer, encoding.parse(&text)) {
        (Answer::Accepted(_, written), Ok(octets)) => {
            if parser.violation(&octets).is_some() {
                return Err("the options refuse the octets of an accepted text".into());
            }
            let written = written.as_deref().ok_or("states no written text")?;
            let wrote = encoding.text(&octets);
            if wrote != written {
                return Err(format!("expected the text {written}, wrote {wrote}"));
            }
        }
        (Answer::Constraint(constraint), Ok(octets)) => {
            let found = parser.violation(&octets).map(constraint_text);
            if found != Some(constraint_named(constraint)?) {
                return Err(format!("violation answered {found:?}"));
            }
        }
        (Answer::Accepted(..), Err(_)) => return Err("the read refuses an accepted text".into()),
        _ => {}
    }
    Ok(Asking::Asked)
}

/// The suite counts code points, and the library counts the bytes of a text, which is the same
/// text as UTF-8 or the octets of a case that states some.
fn byte_index(text: Option<&str>, octets: &[u8], index: usize) -> Result<usize, String> {
    match text {
        Some(text) => {
            if index > text.chars().count() {
                return Err(format!(
                    "states the index {index}, past the end of its text"
                ));
            }
            Ok(text.chars().take(index).map(char::len_utf8).sum())
        }
        None if index > octets.len() => Err(format!(
            "states the index {index}, past the end of its octets"
        )),
        None => Ok(index),
    }
}

fn make(encoding: Encoding, options: &Map<String, Value>) -> Result<Made, String> {
    let mut builder = BytesParser::builder(encoding);
    for (name, value) in options {
        if !matches!(name.as_str(), "length" | "min_length" | "max_length") {
            return Err(format!(
                "has the option {name}, which this reader does not know"
            ));
        }
        let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
        // A number below 0 cannot be given: the port is not asked it, and so refuses it.
        let Ok(number) = usize::try_from(number) else {
            return Ok(Made::Unspeakable);
        };
        builder = match name.as_str() {
            "length" => builder.length(number),
            "min_length" => builder.min_length(number),
            _ => builder.max_length(number),
        };
    }
    Ok(builder.build().map_or(Made::Refused, Made::Parser))
}

fn ask<T: AsRef<[u8]> + ?Sized>(parser: &BytesParser, text: &T) -> Said {
    said_of(parser.parse(text))
}

fn said_of(answer: Result<Vec<u8>, BytesParserError>) -> Said {
    match answer {
        Ok(octets) => Said::Accepted(hex(&octets)),
        Err(BytesParserError::Syntax { reason, index, .. }) => Said::Reason(
            match reason {
                Reason::Length => "LENGTH",
                Reason::Character => "CHARACTER",
                Reason::Padding => "PADDING",
                Reason::Trailing => "TRAILING",
                other => panic!("{other:?} is no reason of the suite"),
            },
            index,
        ),
        Err(BytesParserError::Constraint { constraint, .. }) => {
            Said::Constraint(constraint_text(constraint))
        }
        Err(other) => panic!("{other:?} is no refusal of the suite"),
    }
}

fn constraint_text(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        Constraint::Length => "length",
        other => panic!("{other:?} is no option of the suite"),
    }
}

fn encoding_named(name: &str) -> Result<Encoding, String> {
    Ok(match name {
        "base64" => Encoding::Base64,
        "base64url" => Encoding::Base64Url,
        "base32" => Encoding::Base32,
        "base16" => Encoding::Base16,
        other => {
            return Err(format!(
                "is of the format {other}, which this reader does not know"
            ));
        }
    })
}

fn reason_named(name: &str) -> Result<&'static str, String> {
    let known = ["LENGTH", "CHARACTER", "PADDING", "TRAILING"];
    let found = known.into_iter().find(|known| *known == name);
    found.ok_or(format!(
        "has the reason {name}, which this reader does not know"
    ))
}

fn constraint_named(name: &str) -> Result<&'static str, String> {
    let known = ["min_length", "max_length", "length"];
    let found = known.into_iter().find(|known| *known == name);
    found.ok_or(format!(
        "has the constraint {name}, which this reader does not know"
    ))
}

fn hex(octets: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::new();
    for octet in octets {
        text.push(char::from(DIGITS[usize::from(octet >> 4)]));
        text.push(char::from(DIGITS[usize::from(octet & 15)]));
    }
    text
}

fn unhex(text: &str) -> Result<Vec<u8>, String> {
    let digit = |byte: u8| char::from(byte).to_digit(16).ok_or("is no base16");
    let digits = text.as_bytes();
    if digits.len() % 2 != 0 {
        return Err("has an odd number of digits".into());
    }
    digits
        .chunks(2)
        .map(|pair| Ok(((digit(pair[0])? << 4) | digit(pair[1])?) as u8))
        .collect()
}
