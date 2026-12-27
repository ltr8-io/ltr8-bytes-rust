//! Asks the library every case of the hub's conformance suite but those of a lone surrogate.

mod suite;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ltr8_bytes::{BytesFormat, BytesParserError, Constraint, Encoding, Reason};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// The `max_length` where neither it nor `length` is set, and where `length` alone is, as the
/// hub's README, The options, states them.
const DEFAULT_MAX_LENGTH: u64 = 16 << 20;
const MAX_LENGTH_BESIDE_LENGTH: u64 = 128 << 20;

/// The kinds of refusal that the contract tells apart, of those this library gives: it has no
/// limit and no writer's reason.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Syntax,
    Constraint,
}

/// A refusal in the suite's terms: its kind, its reason or constraint, its index where it names
/// one, and its count and bound where it carries them.
#[derive(Debug, Clone, PartialEq)]
struct Refused {
    kind: Kind,
    name: &'static str,
    index: Option<usize>,
    count: Option<u64>,
    bound: Option<u64>,
}

/// What a read answers, in the suite's terms. An accepted text gives its octets as base16, and a
/// read that answers a verdict alone gives `Valid` or `Invalid`.
#[derive(Debug, Clone, PartialEq)]
enum Said {
    Accepted(String),
    Valid,
    Refused(Refused),
    Invalid,
    /// An answer that is none of a read's: a refused read that appended to the caller's octets, a
    /// text answered that is not the caller's own, a value function called other than once.
    Wrong(String),
}

/// How a case's options come out.
enum Made {
    Format(BytesFormat),
    Refused,
    /// An option that a `u64` holds no value for, so that no program can give it.
    Unspeakable,
}

#[derive(Debug, PartialEq)]
enum Asking {
    Asked,
    Unspeakable,
    /// A text refused for an option of length that is not of the format, so that no read gives
    /// its value, and no write of it is asked.
    NoValue,
}

/// What a write is to answer: a text, or a refusal.
#[derive(Debug)]
enum Wanted {
    Written(String),
    Refused(Refused),
}

/// What sinks held before a write, and the caller's octets before a read into them, so that what
/// was appended is told from it.
const BEFORE: &str = "before ";

/// What each write of a value or a text answered, with the sink after it, which held [`BEFORE`];
/// and what each check of the write answered.
#[derive(Debug, Default)]
struct Writes {
    answers: Vec<(&'static str, Result<(), Refused>, String)>,
    checks: Vec<(&'static str, bool)>,
}

/// The cases run that state an option below 0, which no `u64` holds, so that they run as refusals
/// of the options: `options.<format>.refused.1` to `.3` of each format, as the README says.
const UNSPEAKABLE: usize = 12;

/// The cases run that are refused for an option of length and are not of the format, so that no
/// read gives the value that a write would be asked of.
const NO_VALUE: usize = 443;

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 18] = [
    ("alphabets", 554),
    ("beyond-ascii", 320),
    ("choice-length-limit", 471),
    ("choice-missing-padding", 985),
    ("choice-trailing-bits", 62),
    ("first-fault", 35),
    ("host-decoders", 149),
    ("lengths", 70),
    ("long-texts", 324),
    ("missing-padding", 942),
    ("module-tables", 48),
    ("no-utf8", 659),
    ("octets", 724),
    ("options", 226),
    ("padding", 145),
    ("rfc-vectors", 28),
    ("sampled", 600),
    ("writing", 424),
];

/// The formats and the cases of each.
const FORMATS: [(&str, usize); 4] = [
    ("base16", 1119),
    ("base32", 1074),
    ("base64", 2418),
    ("base64url", 2155),
];

/// The capabilities the port declares that it lacks, and the cases of each that it skips: no
/// `str` of Rust's holds a lone surrogate. Not `octets`, since every read takes bytes, nor
/// `allow_missing_padding`, which a format has. Nor `write_options`, `write_reasons` and `count`: a
/// write takes every option, and its refusal carries its constraint and its count.
const DECLARED: [(&str, usize); 1] = [("lone_surrogates", 64)];

/// The capabilities that a case marks, by its content.
fn marks(case: &Case) -> Vec<&'static str> {
    let mut marked = Vec::new();
    if matches!(case.asked, Asked::Octets(_)) {
        marked.push("octets");
    }
    if case.lone_surrogates {
        marked.push("lone_surrogates");
    }
    // The hub's own: an option of missing padding, set or `false`, or a case of its family.
    if case.options.contains_key("allow_missing_padding")
        || case.id.starts_with("choice-missing-padding.")
    {
        marked.push("allow_missing_padding");
    }
    if let Asked::Value(_) = &case.asked {
        // No option of this library is a writer's, so any option marks it.
        if !case.options.is_empty() {
            marked.push("write_options");
        }
        if !matches!(case.answer, Answer::Written(_)) {
            marked.push("write_reasons");
        }
    }
    if matches!(case.answer, Answer::Constraint(_, Some(_))) {
        marked.push("count");
    }
    marked
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-bytes", "LTR8_HUB_BYTES"));
    let mut failures = Vec::new();
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut marked: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut ran, mut octets, mut unspeakable, mut no_value) = (0, 0, 0, 0);
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        let family = case.id.split('.').next().expect("a family");
        *families.entry(family).or_default() += 1;
        *formats.entry(case.format.as_str()).or_default() += 1;
        let capabilities = marks(case);
        for capability in &capabilities {
            *marked.entry(capability).or_default() += 1;
        }
        // The port declares that it lacks these, and skips what they mark.
        if let Some(lacked) = capabilities
            .iter()
            .find(|name| DECLARED.iter().any(|(declared, _)| declared == *name))
        {
            *skipped.entry(lacked).or_default() += 1;
            continue;
        }
        ran += 1;
        if matches!(case.asked, Asked::Octets(_)) {
            octets += 1;
        }
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Ok(Asking::NoValue) => no_value += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let skips: usize = skipped.values().sum();
    println!(
        "{} files, {ran} cases run, {} passed, {skips} skipped ({skipped:?}), {} faults; \
         {unspeakable} of those run state an option that a u64 cannot hold, and {no_value} are \
         refused for a length and are of no value to write",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    // Every fault, every failure and every count that differs is reported at once, so that a
    // suite with several wrong things in it names each.
    let mut wrong: Vec<String> = suite.faults.clone();
    wrong.extend(failures);
    let mut held = |what: &str, same: bool, found: String| {
        if !same {
            wrong.push(format!("{what}: {found}"));
        }
    };
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    held(
        "the families",
        families == BTreeMap::from(FAMILIES),
        format!("{families:?}"),
    );
    held(
        "the formats",
        formats == BTreeMap::from(FORMATS),
        format!("{formats:?}"),
    );
    let counts = (suite.files, suite.cases.len(), ran, skips);
    held(
        "files, cases, run and skipped",
        counts == (18, 6766, 6702, 64),
        format!("{counts:?}"),
    );
    let table: BTreeMap<&str, usize> = suite
        .capabilities
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    wrong.extend(readme_differs(&table, &marked, &suite));
    let mut held = |what: &str, same: bool, found: String| {
        if !same {
            wrong.push(format!("{what}: {found}"));
        }
    };
    let pinned = BTreeMap::from([
        ("allow_missing_padding", 985),
        ("count", 932),
        ("lone_surrogates", 64),
        ("octets", 859),
        ("write_options", 508),
        ("write_reasons", 252),
    ]);
    held("the capabilities", table == pinned, format!("{table:?}"));
    held(
        "each skip is marked",
        skipped == BTreeMap::from(DECLARED),
        format!("{skipped:?}"),
    );
    held(
        "the cases of octets are run, and none is skipped",
        octets == 859,
        format!("{octets}"),
    );
    held(
        "the cases of an option below 0 are run, as refusals of the options",
        unspeakable == UNSPEAKABLE,
        format!("{unspeakable}"),
    );
    held(
        "the texts refused for a length that are of no value",
        no_value == NO_VALUE,
        format!("{no_value}"),
    );
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// Where the README's own parts differ from what the cases mark and from what this reader knows:
/// its table of capabilities is what the cases mark, so a declaration that marks no case fails and
/// so does a skip that none marks; and it lists no writer's reason, no writer's option and no
/// limit, since this reader gives a write no refusal of its own, takes every option of a write
/// and maps no refusal to a limit.
fn readme_differs(
    table: &BTreeMap<&str, usize>,
    marked: &BTreeMap<&str, usize>,
    suite: &suite::Suite,
) -> Vec<String> {
    let mut wrong = Vec::new();
    if table != marked {
        wrong.push(format!(
            "README.md: the table of capabilities is what the cases mark: {table:?} against \
             {marked:?}"
        ));
    }
    for (what, listed) in [
        ("the writer's reasons", &suite.writer_reasons),
        ("the writer's options", &suite.writer_options),
        ("the limits", &suite.limits),
    ] {
        if !listed.is_empty() {
            wrong.push(format!(
                "README.md: {what} are none, and it lists {listed:?}"
            ));
        }
    }
    wrong
}

/// The README's parts are held: a table that is not what the cases mark, a writer's reason, a
/// writer's option and a limit listed, each fails the reader by name.
#[test]
fn the_readme_is_held_to_the_cases_and_to_what_this_reader_knows() {
    let none = BTreeSet::new;
    let suite = |reasons: BTreeSet<String>, options: BTreeSet<String>, limits| suite::Suite {
        files: 0,
        cases: Vec::new(),
        capabilities: BTreeMap::new(),
        writer_reasons: reasons,
        writer_options: options,
        limits,
        faults: Vec::new(),
    };
    let one = |name: &str| BTreeSet::from([name.to_owned()]);
    let table = BTreeMap::from([("count", 2)]);
    assert!(readme_differs(&table, &table, &suite(none(), none(), none())).is_empty());
    let other = BTreeMap::from([("count", 3)]);
    let found = readme_differs(&table, &other, &suite(none(), none(), none()));
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("the table of capabilities"), "{found:?}");
    for (planted, words) in [
        (suite(one("LENGTH"), none(), none()), "the writer's reasons"),
        (
            suite(none(), one("max_length"), none()),
            "the writer's options",
        ),
        (suite(none(), none(), one("LENGTH")), "the limits"),
    ] {
        let found = readme_differs(&table, &table, &planted);
        assert_eq!(found.len(), 1, "{words}");
        assert!(found[0].contains(words), "{found:?}");
    }
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Err("the suite is of version 2 of the case format, and this reader reads 3".into())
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

fn text_case(format: &str, input: &str, answer: Answer, options: Value) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
        lone_surrogates: false,
    }
}

fn octets_case(format: &str, octets: &[u8], answer: Answer, options: Value) -> Case {
    Case {
        asked: Asked::Octets(octets.to_vec()),
        ..text_case(format, "", answer, options)
    }
}

fn value_case(format: &str, value: &str, options: Value, answer: Answer) -> Case {
    Case {
        asked: Asked::Value(json!(value)),
        ..text_case(format, "", answer, options)
    }
}

fn accepted(octets: &str, written: &str) -> Answer {
    Answer::Accepted(json!(octets), Some(written.into()))
}

fn reason(reason: &str, index: Option<usize>) -> Answer {
    Answer::Reason(reason.into(), index)
}

fn length(name: &str, count: u64) -> Answer {
    Answer::Constraint(name.into(), Some(count))
}

/// What the format of these options reads of the text through `read`, in the suite's terms.
fn read_with(format: &str, options: Value, text: &str) -> Said {
    let encoding = encoding_named(format).expect("a format");
    let Ok(Made::Format(fmt)) = make(encoding, options.as_object().expect("an object")) else {
        panic!("options that make no format");
    };
    said_of(fmt.read(text))
}

fn refusal(said: Said) -> Refused {
    match said {
        Said::Refused(refused) => refused,
        other => panic!("{other:?} is no refusal"),
    }
}

/// A reader's own tests: each comparison that the reader makes of a read fails a wrong answer put
/// in place of the port's, one part of it at a time, and passes the right one. A comparison that
/// no wrong answer fails would compare nothing, and the suite passing could not show it.
#[test]
fn each_comparison_of_a_read_fails_a_wrong_answer_in_place_of_the_ports() {
    let fails = |expected: &Said, wrong: Said, what: &str| {
        assert!(
            read_differs(expected, &wrong).is_some(),
            "{what}: {wrong:?}"
        );
    };
    // A refusal for a length: its kind, its constraint, its count and its bound. `TWE=` holds two
    // octets.
    let length = Said::Refused(Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(2),
        bound: Some(1),
    });
    let answered = read_with("base64", json!({ "max_length": 1 }), "TWE=");
    assert_eq!(read_differs(&length, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Syntax,
                ..answered.clone()
            },
        ),
        (
            "another constraint",
            Refused {
                name: "min_length",
                ..answered.clone()
            },
        ),
        (
            "another count",
            Refused {
                count: Some(3),
                ..answered.clone()
            },
        ),
        (
            "no count",
            Refused {
                count: None,
                ..answered.clone()
            },
        ),
        (
            "another bound",
            Refused {
                bound: Some(2),
                ..answered.clone()
            },
        ),
        (
            "no bound",
            Refused {
                bound: None,
                ..answered.clone()
            },
        ),
        (
            "an index",
            Refused {
                index: Some(0),
                ..answered.clone()
            },
        ),
    ] {
        fails(&length, Said::Refused(wrong), what);
    }
    // The same wrong answers as the port gives them for other texts and options.
    fails(
        &length,
        read_with("base64", json!({ "max_length": 1 }), "TWFu"),
        "a count",
    );
    fails(
        &length,
        read_with("base64", json!({ "max_length": 0 }), "TWE="),
        "a bound",
    );
    fails(
        &length,
        read_with("base64", json!({ "min_length": 3 }), "TWE="),
        "a constraint",
    );
    assert_eq!(
        read_differs(
            &length,
            &read_with("base64", json!({ "max_length": 1 }), "TW$=")
        ),
        None,
        "the options are judged before the form"
    );
    fails(&length, read_with("base64", json!({}), "TWE="), "a verdict");

    // A refusal for a reason: its kind, its reason and its index.
    let character = Said::Refused(Refused {
        kind: Kind::Syntax,
        name: "CHARACTER",
        index: Some(1),
        count: None,
        bound: None,
    });
    let answered = read_with("base64", json!({}), "T$Fu");
    assert_eq!(read_differs(&character, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Constraint,
                ..answered.clone()
            },
        ),
        (
            "another reason",
            Refused {
                name: "PADDING",
                ..answered.clone()
            },
        ),
        (
            "another index",
            Refused {
                index: Some(2),
                ..answered.clone()
            },
        ),
        (
            "no index",
            Refused {
                index: None,
                ..answered.clone()
            },
        ),
        (
            "a count",
            Refused {
                count: Some(3),
                ..answered.clone()
            },
        ),
    ] {
        fails(&character, Said::Refused(wrong), what);
    }
    fails(
        &character,
        read_with("base64", json!({}), "TW$u"),
        "an index",
    );
    fails(
        &character,
        read_with("base64", json!({}), "T=Fu"),
        "a reason",
    );
    // A reason that names no position, and an index where the case states none.
    let length_of_text = Said::Refused(Refused {
        kind: Kind::Syntax,
        name: "LENGTH",
        index: None,
        count: None,
        bound: None,
    });
    assert_eq!(
        read_differs(&length_of_text, &read_with("base64", json!({}), "TWE")),
        None
    );
    fails(
        &length_of_text,
        Said::Refused(Refused {
            index: Some(0),
            ..refusal(length_of_text.clone())
        }),
        "an index where none is",
    );

    // The value read, and the verdict either way, of a read that gives a value, a verdict alone,
    // or an answer that is none of a read's.
    let man = Said::Accepted("4d616e".into());
    assert_eq!(
        read_differs(&man, &read_with("base64", json!({}), "TWFu")),
        None
    );
    assert_eq!(read_differs(&man, &Said::Valid), None);
    fails(
        &man,
        read_with("base64", json!({}), "TWFv"),
        "another value read",
    );
    fails(
        &man,
        read_with("base64", json!({}), "TWF$"),
        "a refusal of a text read",
    );
    fails(&man, Said::Invalid, "a quiet refusal of a text read");
    fails(
        &man,
        Said::Wrong("another text answered".into()),
        "an answer that is none of a read's",
    );
    assert_eq!(read_differs(&character, &Said::Invalid), None);
    fails(
        &character,
        read_with("base64", json!({}), "TWFu"),
        "a value read of a text refused",
    );
    fails(&character, Said::Valid, "a text refused, said to be valid");
    fails(
        &character,
        Said::Wrong("a refused read that appended".into()),
        "an answer that is none of a read's",
    );
}

/// A reader's own tests of a write: the text written, the verdict, the refusal part by part, a
/// refused write that appends to its sink, a sink written over, and the check of a write, each
/// wrong in place of the port's answer, fail; the right ones pass. An index is compared of the
/// write of a text alone.
#[test]
fn each_comparison_of_a_write_fails_a_wrong_answer_in_place_of_the_ports() {
    let writes = |answer: Result<(), Refused>, appended: &str, check: bool| Writes {
        answers: vec![("a write", answer, format!("{BEFORE}{appended}"))],
        checks: vec![("a check", check)],
    };
    let length = Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(2),
        bound: Some(1),
    };

    // A value written.
    let written = Wanted::Written("TWE=".into());
    assert_eq!(
        writes_differ(&written, &writes(Ok(()), "TWE=", true), false),
        None
    );
    for (what, wrong) in [
        ("another text", writes(Ok(()), "TWF=", true)),
        ("a text cut short", writes(Ok(()), "TWE", true)),
        (
            "a refusal of a value written",
            writes(Err(length.clone()), "", false),
        ),
        // The same, of a check that answers as the case does, so that the verdict alone fails it.
        (
            "a refusal of a value written, checked as writable",
            writes(Err(length.clone()), "", true),
        ),
        ("a check that answers false", writes(Ok(()), "TWE=", false)),
    ] {
        assert!(writes_differ(&written, &wrong, false).is_some(), "{what}");
    }
    let over = Writes {
        answers: vec![("a write", Ok(()), "TWE=".into())],
        checks: Vec::new(),
    };
    assert!(
        writes_differ(&written, &over, false).is_some(),
        "a sink written over"
    );

    // A value refused.
    let refused = Wanted::Refused(length.clone());
    assert_eq!(
        writes_differ(&refused, &writes(Err(length.clone()), "", false), false),
        None
    );
    for (what, wrong) in [
        (
            "a text written for a refusal",
            writes(Ok(()), "TWE=", false),
        ),
        (
            "a text written for a refusal, checked as not writable",
            writes(Ok(()), "TWE=", true),
        ),
        (
            "a refused write that appends",
            writes(Err(length.clone()), "T", false),
        ),
        (
            "a check that answers true",
            writes(Err(length.clone()), "", true),
        ),
        (
            "another kind",
            writes(
                Err(Refused {
                    kind: Kind::Syntax,
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another constraint",
            writes(
                Err(Refused {
                    name: "min_length",
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another count",
            writes(
                Err(Refused {
                    count: Some(3),
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "no count",
            writes(
                Err(Refused {
                    count: None,
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another bound",
            writes(
                Err(Refused {
                    bound: Some(2),
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
    ] {
        assert!(writes_differ(&refused, &wrong, false).is_some(), "{what}");
    }
    let over = Writes {
        answers: vec![("a write", Err(length.clone()), String::new())],
        checks: Vec::new(),
    };
    assert!(
        writes_differ(&refused, &over, false).is_some(),
        "a sink emptied by a refused write"
    );

    // An index is compared of a write of a text, as its read's, and of no write of a value.
    let character = Refused {
        kind: Kind::Syntax,
        name: "CHARACTER",
        index: Some(1),
        count: None,
        bound: None,
    };
    let at = Refused {
        index: Some(2),
        ..character.clone()
    };
    let refused = Wanted::Refused(character.clone());
    assert_eq!(
        writes_differ(&refused, &writes(Err(character.clone()), "", false), true),
        None
    );
    assert!(writes_differ(&refused, &writes(Err(at.clone()), "", false), true).is_some());
    assert_eq!(
        writes_differ(&refused, &writes(Err(at), "", false), false),
        None,
        "an index of a write of a value is not compared"
    );

    // The port's own writes, through the same comparison.
    let fmt = BytesFormat::builder().max_length(1).build().unwrap();
    let refused = Wanted::Refused(length.clone());
    assert_eq!(
        writes_differ(&refused, &writes_of(&fmt, b"Ma"), false),
        None
    );
    assert!(
        writes_differ(&refused, &writes_of(&fmt, b"Man"), false).is_some(),
        "a count of 3"
    );
    let written = Wanted::Written("TQ==".into());
    assert_eq!(writes_differ(&written, &writes_of(&fmt, b"M"), false), None);
    assert!(
        writes_differ(&written, &writes_of(&fmt, b"N"), false).is_some(),
        "another text"
    );
    let given = Wanted::Written("TQ".into());
    let missing = BytesFormat::builder()
        .allow_missing_padding(true)
        .build()
        .unwrap();
    assert_eq!(
        writes_differ(&given, &write_str_of(&missing, "TQ"), true),
        None
    );
    assert!(
        writes_differ(&given, &write_str_of(&BytesFormat::STANDARD, "TQ"), true).is_some(),
        "a text written as given that the format refuses"
    );
}

/// A format of no option of each encoding is the one `new`, the builder and, of base64,
/// `STANDARD` and `default` make; any other is found.
#[test]
fn a_format_of_no_option_is_held_to_the_plain_ones() {
    for &encoding in Encoding::ALL {
        assert_eq!(
            no_option_differs(encoding, &BytesFormat::new(encoding)),
            None
        );
        let other = BytesFormat::builder()
            .encoding(encoding)
            .max_length(1)
            .build()
            .unwrap();
        assert!(
            no_option_differs(encoding, &other).is_some(),
            "{encoding:?}"
        );
    }
    let base32 = BytesFormat::new(Encoding::Base32);
    assert!(no_option_differs(Encoding::Base64, &base32).is_some());
}

/// Each case asks every question that the contract asks of it: no read, no write and no read
/// again is left out, of each kind of case.
#[test]
fn each_kind_of_case_asks_every_question() {
    let asked = |case: Case| {
        let mut asked = Vec::new();
        let asking = judge_asking(&case, &mut asked).expect("a case the port answers");
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for entry in &asked {
            // An entry is a question and where it was asked: a read of a slice, a write of a
            // range. The question is what is counted.
            let question = entry.split(" of ").next().expect("a question").to_owned();
            *kinds.entry(question).or_default() += 1;
        }
        (asking, asked.len(), kinds)
    };
    let reads = [
        "is_valid",
        "read",
        "read_into",
        "read_str",
        "read_value",
        "try_read",
        "try_read_into",
        "try_read_str",
        "try_read_value",
    ];
    // Each read of a text is asked of its bytes, of five slices of larger bytes, of the text and of
    // an owned text: eight times; and of octets, six.
    let of_reads = |times: usize, more: &[(&str, usize)]| {
        let mut kinds: BTreeMap<String, usize> =
            reads.iter().map(|read| ((*read).into(), times)).collect();
        kinds.extend(more.iter().map(|(name, n)| ((*name).into(), *n)));
        kinds
    };
    let write_of_value = [
        ("write into text", 1),
        ("write into octets", 1),
        ("write", 1),
        ("check is_writable", 2),
    ];
    let write_of_text = [
        ("write_str into text", 1),
        ("write_str into octets", 1),
        ("write_str", 1),
        ("check is_writable_str", 2),
    ];
    // A case of no option is held to the plain formats, once.
    let plain = ("the plain formats", 1);
    let mut more: Vec<(&str, usize)> = write_of_value.to_vec();
    more.push(("read again", 1));
    more.extend(write_of_text);
    more.push(plain);
    assert_eq!(
        asked(text_case(
            "base64",
            "TWFu",
            accepted("4d616e", "TWFu"),
            json!({})
        )),
        (Asking::Asked, 72 + 5 + 1 + 5 + 1, of_reads(8, &more))
    );
    assert_eq!(
        asked(text_case(
            "base64",
            "T$Fu",
            reason("CHARACTER", Some(1)),
            json!({})
        )),
        (
            Asking::Asked,
            72 + 5 + 1,
            of_reads(8, &[&write_of_text[..], &[plain]].concat())
        )
    );
    let mut more: Vec<(&str, usize)> = vec![("read again with the options on the text", 1)];
    more.extend(write_of_value.iter().map(|(name, n)| match *name {
        "write into text" => ("write again into text", *n),
        "write into octets" => ("write again into octets", *n),
        "write" => ("write again", *n),
        _ => (*name, *n),
    }));
    more.extend(write_of_text);
    assert_eq!(
        asked(text_case(
            "base64",
            "TWFu",
            length("max_length", 3),
            json!({ "max_length": 2 })
        )),
        (Asking::Asked, 72 + 1 + 5 + 5, of_reads(8, &more))
    );
    let mut more_of_no_value: Vec<(&str, usize)> =
        vec![("read again with the options on the text", 1)];
    more_of_no_value.extend(write_of_text);
    assert_eq!(
        asked(text_case(
            "base64",
            "TWF$",
            length("max_length", 3),
            json!({ "max_length": 2 })
        )),
        (Asking::NoValue, 72 + 1 + 5, of_reads(8, &more_of_no_value))
    );
    let mut more: Vec<(&str, usize)> = write_of_value.to_vec();
    more.push(("read again", 1));
    more.push(plain);
    assert_eq!(
        asked(octets_case(
            "base64",
            b"TWFu",
            accepted("4d616e", "TWFu"),
            json!({})
        )),
        (Asking::Asked, 54 + 5 + 1 + 1, of_reads(6, &more))
    );
    assert_eq!(
        asked(value_case(
            "base64",
            "4d",
            json!({}),
            Answer::Written("TQ==".into())
        )),
        (
            Asking::Asked,
            5 + 1 + 1,
            more.iter().map(|(n, c)| ((*n).into(), *c)).collect()
        )
    );
    assert_eq!(
        asked(value_case(
            "base64",
            "4d61",
            json!({ "max_length": 1 }),
            length("max_length", 2)
        )),
        (
            Asking::Asked,
            5,
            write_of_value
                .iter()
                .map(|(n, c)| ((*n).into(), *c))
                .collect()
        )
    );
}

/// The reader's checks of what the contract's list of comparisons does not name, each wrong in
/// place of the port's answer, fail, and the right ones pass: a read into the caller's octets that
/// appended where it refused, or changed what they held; a text answered that is not the caller's;
/// a value's function called other than once for a text read, or at all for one refused; the text
/// written read back as other octets; the index of the write of a text; a format of no option
/// that is not the plain one; and the bound of a length by the README's rule.
#[test]
fn each_check_of_the_reader_fails_a_wrong_answer_in_place_of_the_ports() {
    let wrong = |said: &Said| matches!(said, Said::Wrong(_));
    let before = |more: &[u8]| [BEFORE.as_bytes(), more].concat();
    let error = BytesFormat::STANDARD.read("T$Fu").unwrap_err();
    assert_eq!(
        into_said(Ok(()), &before(b"M")),
        Said::Accepted("4d".into())
    );
    assert_eq!(into_said(Err(None), &before(b"")), Said::Invalid);
    assert_eq!(
        into_said(Err(Some(error)), &before(b"")),
        said_of(Err(error))
    );
    assert!(wrong(&into_said(Err(Some(error)), &before(b"M"))));
    assert!(wrong(&into_said(Err(None), &before(b"M"))));
    assert!(wrong(&into_said(Ok(()), b"M")));

    let given = String::from("TWFu");
    assert_eq!(own_text(&given, given.as_bytes()), Said::Valid);
    assert!(wrong(&own_text(&given.clone(), given.as_bytes())));

    let calls = Cell::new(1);
    let man = || Said::Accepted("4d616e".into());
    assert_eq!(called(man(), &calls), man());
    assert_eq!(calls.get(), 0);
    assert_eq!(called(Said::Invalid, &calls), Said::Invalid);
    for (said, times) in [
        (man(), 0),
        (man(), 2),
        (Said::Invalid, 1),
        (said_of(Err(error)), 1),
    ] {
        calls.set(times);
        assert!(wrong(&called(said, &calls)), "{times}");
    }

    let mut asked = Vec::new();
    let standard = BytesFormat::STANDARD;
    assert_eq!(read_again(&mut asked, &standard, "TWFu", b"Man"), Ok(()));
    assert!(read_again(&mut asked, &standard, "TWFu", b"Mao").is_err());
    assert!(read_again(&mut asked, &standard, "TWF$", b"Man").is_err());

    let refused = |index| {
        Wanted::Refused(Refused {
            kind: Kind::Syntax,
            name: "CHARACTER",
            index: Some(index),
            count: None,
            bound: None,
        })
    };
    assert_eq!(
        compare_write_str(&mut asked, &refused(1), &standard, "T$Fu"),
        Ok(())
    );
    let found = compare_write_str(&mut asked, &refused(2), &standard, "T$Fu");
    assert!(found.is_err_and(|found| found.contains("the index")));

    assert_eq!(
        compare_plain(&mut asked, Encoding::Base64, &standard),
        Ok(())
    );
    let base32 = BytesFormat::new(Encoding::Base32);
    assert!(compare_plain(&mut asked, Encoding::Base64, &base32).is_err());

    let options = |options: Value| options.as_object().cloned().expect("options");
    let bound = |of: Value, constraint| bound_by_rule(&options(of), constraint);
    assert_eq!(bound(json!({}), "max_length"), Ok(DEFAULT_MAX_LENGTH));
    assert_eq!(
        bound(json!({ "length": 10 }), "max_length"),
        Ok(MAX_LENGTH_BESIDE_LENGTH)
    );
    assert_eq!(bound(json!({ "length": 10 }), "length"), Ok(10));
    assert_eq!(
        bound(json!({ "max_length": 5, "length": 3 }), "max_length"),
        Ok(5)
    );
    assert!(bound(json!({}), "min_length").is_err());
    assert!(bound(json!({}), "length").is_err());
}

/// An option the reader passed over would leave a case that passes for another reason.
#[test]
fn a_case_of_an_option_not_known_fails() {
    let judged = |options: Value| {
        judge(&Case {
            asked: Asked::Options,
            ..text_case("base64", "", Answer::Options, options)
        })
        .map(|_| ())
    };
    assert_eq!(judged(json!({ "max_length": 5, "min_length": 6 })), Ok(()));
    let refusal = judged(json!({ "max_length": 5, "allow_space": true })).expect_err("a fault");
    assert!(refusal.contains("does not know"), "{refusal}");
    let refusal = judged(json!({ "max_length": "5" })).expect_err("a fault");
    assert!(refusal.contains("no whole number"), "{refusal}");
    let refusal = judged(json!({ "allow_missing_padding": 1 })).expect_err("a fault");
    assert!(refusal.contains("no boolean"), "{refusal}");
}

/// A count stands beside a refusal for a length and beside no other, a value is refused at no
/// index, and an index stands beside every reason but `LENGTH`: each other is a fault of the suite.
#[test]
fn a_count_or_an_index_out_of_its_place_is_a_fault() {
    let case = |members: Value| suite::read_case("f", members).map(|_| ());
    let refused = |refused: Value| {
        case(json!({ "id": "f.1", "format": "base64", "input": "TWFu", "refused": refused }))
    };
    assert_eq!(
        refused(json!({ "constraint": "max_length", "count": 3 })),
        Ok(())
    );
    let fault = refused(json!({ "constraint": "max_length" })).expect_err("a fault");
    assert!(fault.contains("no `count`"), "{fault}");
    let fault = refused(json!({ "constraint": "min", "count": 3 })).expect_err("a fault");
    assert!(fault.contains("bounds no length"), "{fault}");
    let fault =
        refused(json!({ "reason": "CHARACTER", "index": 0, "count": 4 })).expect_err("a fault");
    assert!(fault.contains("count"), "{fault}");
    let value = |refused: Value| {
        case(json!({ "id": "f.1", "format": "base64", "value": "4d", "refused": refused }))
    };
    assert_eq!(value(json!({ "reason": "LENGTH" })), Ok(()));
    let fault = value(json!({ "reason": "LENGTH", "index": 0 })).expect_err("a fault");
    assert!(fault.contains("at an index"), "{fault}");
    // Of the reasons of a read, `LENGTH` alone names no position.
    let judged = |answer: Answer| judge(&text_case("base64", "TWE", answer, json!({})));
    assert!(judged(reason("LENGTH", None)).is_ok());
    let fault = judged(reason("LENGTH", Some(0))).expect_err("a fault");
    assert!(fault.contains("names no position"), "{fault}");
    let fault = judge(&text_case(
        "base64",
        "T$Fu",
        reason("CHARACTER", None),
        json!({}),
    ))
    .expect_err("a fault");
    assert!(fault.contains("with no index"), "{fault}");
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| {
        text_case(
            "base64",
            "T$Fu",
            reason("CHARACTER", Some(index)),
            json!({}),
        )
    };
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(5)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    // An index counts code points, and is held to the text's own length.
    let case = |index| {
        text_case(
            "base64",
            "T\u{e9}Fu",
            reason("CHARACTER", Some(index)),
            json!({}),
        )
    };
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(5)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    let case = |index| {
        octets_case(
            "base16",
            b"4\xbf",
            reason("CHARACTER", Some(index)),
            json!({}),
        )
    };
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each kind, is found by the reader. `ltr8cases.py plant` does the
/// same to a copy of the whole suite, which `scripts/test-planted.sh` runs.
#[test]
fn a_wrong_answer_fails() {
    let none = || json!({});
    let written = |text: &str| Answer::Written(text.into());

    // The right answers, so that each wrong one below fails for what it plants.
    for right in [
        text_case("base64", "TWE", reason("LENGTH", None), none()),
        text_case("base64", "TW=u", reason("PADDING", Some(2)), none()),
        text_case("base64", "TQ==TQ==", reason("TRAILING", Some(4)), none()),
        text_case("base64", "TWFu", accepted("4d616e", "TWFu"), none()),
        text_case("base16", "4D", accepted("4d", "4d"), none()),
        text_case(
            "base64",
            "TQ",
            accepted("4d", "TQ=="),
            json!({ "allow_missing_padding": true }),
        ),
        text_case(
            "base64",
            "TWFu",
            length("max_length", 3),
            json!({ "max_length": 2 }),
        ),
        // A text not of the format is refused for its size first, and has no value to write.
        text_case(
            "base64",
            "TW$=",
            length("length", 2),
            json!({ "length": 3 }),
        ),
        octets_case(
            "base16",
            b"4\xe2\x82",
            length("max_length", 1),
            json!({ "max_length": 0 }),
        ),
        // Version 3's: a value written under its options, and refused for a length with its
        // count; and a write under missing padding, which pads.
        value_case("base64", "4d", none(), written("TQ==")),
        value_case("base64", "4d", json!({ "max_length": 1 }), written("TQ==")),
        value_case(
            "base64",
            "4d",
            json!({ "allow_missing_padding": true }),
            written("TQ=="),
        ),
        value_case(
            "base64",
            "4d61",
            json!({ "max_length": 1 }),
            length("max_length", 2),
        ),
        value_case(
            "base16",
            "4d61",
            json!({ "length": 3 }),
            length("length", 2),
        ),
    ] {
        assert_eq!(judge(&right).map(|_| ()), Ok(()), "{:?}", right.asked);
    }

    // The reason, the index, the constraint, the count, the octets, the written text and the
    // verdict, each wrong in one part.
    let wrong = [
        text_case("base64", "TWE", reason("CHARACTER", None), none()),
        text_case("base64", "TWE", reason("LENGTH", Some(0)), none()),
        text_case("base64", "TW=u", reason("PADDING", Some(3)), none()),
        text_case("base64", "TW=u", reason("TRAILING", Some(2)), none()),
        text_case("base64", "TQ==TQ==", reason("TRAILING", None), none()),
        text_case("base64", "TWFu", accepted("4d616f", "TWFu"), none()),
        text_case("base64", "TWFu", accepted("4d616e", "TWFv"), none()),
        text_case("base16", "4D", accepted("4d", "4D"), none()),
        text_case("base64", "TWFu", reason("LENGTH", None), none()),
        text_case("base64", "TWE", accepted("4d61", "TWE="), none()),
        text_case("base64", "TWFu", Answer::Options, none()),
        text_case(
            "base64",
            "TQ",
            accepted("4d", "TQ"),
            json!({ "allow_missing_padding": true }),
        ),
        text_case(
            "base64",
            "TWFu",
            length("min_length", 3),
            json!({ "max_length": 2 }),
        ),
        text_case(
            "base64",
            "TWFu",
            length("max_length", 4),
            json!({ "max_length": 2 }),
        ),
        text_case(
            "base64",
            "TWFu",
            length("max_length", 3),
            json!({ "max_length": 3 }),
        ),
        text_case(
            "base64",
            "TWFu",
            Answer::Options,
            json!({ "max_length": 2 }),
        ),
        text_case(
            "base64",
            "TW$=",
            length("length", 3),
            json!({ "length": 3 }),
        ),
        octets_case(
            "base16",
            b"4\xe2\x82",
            length("max_length", 3),
            json!({ "max_length": 0 }),
        ),
        value_case("base64", "4d", none(), written("TQ")),
        value_case("base64", "4d", none(), written("TR==")),
        value_case("base64", "4d", json!({ "min_length": 2 }), written("TQ==")),
        value_case(
            "base64",
            "4d",
            json!({ "allow_missing_padding": true }),
            written("TQ"),
        ),
        value_case(
            "base64",
            "4d61",
            json!({ "max_length": 1 }),
            length("max_length", 1),
        ),
        value_case(
            "base64",
            "4d61",
            json!({ "max_length": 1 }),
            length("length", 2),
        ),
        value_case(
            "base64",
            "4d61",
            json!({ "max_length": 1 }),
            written("TWE="),
        ),
        value_case("base64", "4d", none(), reason("LENGTH", None)),
        value_case("base64", "4", none(), written("")),
    ];
    for case in wrong {
        assert!(judge(&case).is_err(), "{:?} {:?}", case.options, case.asked);
    }
}

fn judge(case: &Case) -> Result<Asking, String> {
    judge_asking(case, &mut Vec::new())
}

/// Judges the case, and records in `asked` each question put to the port, by its entry.
fn judge_asking(case: &Case, asked: &mut Vec<String>) -> Result<Asking, String> {
    let encoding = encoding_named(&case.format)?;
    let format = match (make(encoding, &case.options)?, &case.answer) {
        (Made::Format(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Format(format), _) => format,
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
        _ => return Err("the options are refused".into()),
    };
    // A case of no option is asked of every format of no option, which are one value.
    if case.options.is_empty() {
        compare_plain(asked, encoding, &format)?;
    }
    if let Asked::Value(value) = &case.asked {
        judge_value(case, &format, value, asked)?;
        return Ok(Asking::Asked);
    }
    let (text, units): (Vec<u8>, Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes().to_vec(), Some(text)),
        Asked::Octets(octets) => (octets.clone(), None),
        _ => return Err("asks nothing".into()),
    };
    let expected = match &case.answer {
        Answer::Accepted(octets, _) => Said::Accepted(base16_of(octets)?),
        Answer::Reason(reason, index) => {
            let name = reason_named(reason)?;
            let index = match (name, index) {
                ("LENGTH", Some(_)) => {
                    return Err("states an index of LENGTH, which names no position".into());
                }
                ("LENGTH", None) => None,
                (_, None) => return Err(format!("states {reason} with no index")),
                (_, Some(index)) => Some(byte_index(units, &text, *index)?),
            };
            Said::Refused(Refused {
                kind: Kind::Syntax,
                name,
                index,
                count: None,
                bound: None,
            })
        }
        Answer::Constraint(constraint, count) => Said::Refused(Refused {
            kind: Kind::Constraint,
            name: constraint_named(constraint)?,
            index: None,
            count: *count,
            bound: Some(bound_by_rule(&case.options, constraint)?),
        }),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };

    // The same text inside a larger one, read from a slice of it, as if it were all there is.
    // What stands before and after changes no answer, and an index counts from the slice.
    let mut sources = vec![("bytes", ask(&format, &text[..]))];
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
        sources.push(("a slice of bytes", ask(&format, slice)));
    }
    if let Some(text) = units {
        sources.push(("text", ask(&format, text)));
        sources.push(("owned text", ask(&format, &text.to_owned())));
    }
    for (source, said) in sources {
        for (entry, said) in said {
            compare_read(asked, format!("{entry} of {source}"), &expected, &said)?;
        }
    }
    let mut asking = Asking::Asked;
    match (&case.answer, &expected) {
        (Answer::Accepted(_, written), Said::Accepted(octets)) => {
            // Every write of the case's format writes the octets read as `written`: an option of
            // length counts the octets, so no text the format reads is a spelling out of bounds.
            let written = written.as_deref().ok_or("states no written text")?;
            let octets = unhex(octets)?;
            let wanted = Wanted::Written(written.to_owned());
            compare_writes(asked, "write", &wanted, &writes_of(&format, &octets), false)?;
            read_again(asked, &format, written, &octets)?;
        }
        (Answer::Constraint(..), Said::Refused(refused))
            if !value_read_again(case, &format, &text, refused, asked)? =>
        {
            asking = Asking::NoValue;
        }
        _ => {}
    }
    // A text is written as given where it is read, and refused with the read's refusal where it
    // is not, its index among it.
    if let Some(given) = units {
        let wanted = match &expected {
            Said::Refused(refused) => Wanted::Refused(refused.clone()),
            _ => Wanted::Written(given.to_owned()),
        };
        compare_write_str(asked, &wanted, &format, given)?;
    }
    Ok(asking)
}

/// A `value` case: its octets written through every write of the case's format, each writing
/// `written` and reading it back as the octets, or each refusing as the case says.
fn judge_value(
    case: &Case,
    format: &BytesFormat,
    value: &Value,
    asked: &mut Vec<String>,
) -> Result<(), String> {
    let octets = unhex(&base16_of(value)?)?;
    let wanted = match &case.answer {
        Answer::Written(written) => Wanted::Written(written.clone()),
        // No format has a writer's reason, so a reason of a read is given with the syntax refusal,
        // which no write of octets gives.
        Answer::Reason(reason, _) => Wanted::Refused(Refused {
            kind: Kind::Syntax,
            name: reason_named(reason)?,
            index: None,
            count: None,
            bound: None,
        }),
        Answer::Constraint(constraint, count) => Wanted::Refused(Refused {
            kind: Kind::Constraint,
            name: constraint_named(constraint)?,
            index: None,
            count: *count,
            bound: Some(bound_by_rule(&case.options, constraint)?),
        }),
        _ => return Err("states no answer to a write".into()),
    };
    compare_writes(asked, "write", &wanted, &writes_of(format, &octets), false)?;
    if let Answer::Written(written) = &case.answer {
        read_again(asked, format, written, &octets)?;
    }
    Ok(())
}

/// The text written, read again by the format that wrote it, gives the octets written.
fn read_again(
    asked: &mut Vec<String>,
    format: &BytesFormat,
    written: &str,
    octets: &[u8],
) -> Result<(), String> {
    let expected = Said::Accepted(hex(octets));
    compare_read(
        asked,
        "read again of the text written".into(),
        &expected,
        &said_of(format.read(written)),
    )
}

/// What a format refuses to read for an option of length, it refuses to write: the text is read
/// again with no option of length, each of which counts the value, and its octets are written
/// through every write of the case's format, which refuses for the case's constraint with its
/// count. A text not of the format gives no value, and asks no write: answers whether one was.
fn value_read_again(
    case: &Case,
    format: &BytesFormat,
    text: &[u8],
    refused: &Refused,
    asked: &mut Vec<String>,
) -> Result<bool, String> {
    let on_the_text: Map<String, Value> = case
        .options
        .iter()
        .filter(|(option, _)| !matches!(option.as_str(), "min_length" | "max_length" | "length"))
        .map(|(option, value)| (option.clone(), value.clone()))
        .collect();
    let Made::Format(reader) = make(format.encoding(), &on_the_text)? else {
        return Err("the options on the text make no format".into());
    };
    asked.push("read again with the options on the text".into());
    let octets = match reader.read(text) {
        Ok(octets) => octets,
        Err(BytesParserError::Syntax { .. }) => return Ok(false),
        Err(error) => {
            return Err(format!(
                "the text does not read without the options of length: {error:?}"
            ));
        }
    };
    let wanted = Wanted::Refused(refused.clone());
    compare_writes(
        asked,
        "write again",
        &wanted,
        &writes_of(format, &octets),
        false,
    )
    .map_err(|difference| format!("the value read again: {difference}"))?;
    Ok(true)
}

/// Where the format of a case of no option is not the one that `new`, the builder and, of base64,
/// `STANDARD` and `default` make, which are the plain reads and writes of the encoding.
fn no_option_differs(encoding: Encoding, format: &BytesFormat) -> Option<String> {
    let built = BytesFormat::builder()
        .encoding(encoding)
        .build()
        .expect("no option makes a format");
    if *format != BytesFormat::new(encoding) || *format != built {
        return Some(format!(
            "a format of no option is not the format of {encoding:?}: {format:?}"
        ));
    }
    if encoding == Encoding::Base64
        && (*format != BytesFormat::STANDARD || *format != BytesFormat::default())
    {
        return Some(format!("the format of base64 is not STANDARD: {format:?}"));
    }
    None
}

/// Puts the format of a case of no option to the plain ones, and records it.
fn compare_plain(
    asked: &mut Vec<String>,
    encoding: Encoding,
    format: &BytesFormat,
) -> Result<(), String> {
    asked.push("the plain formats".into());
    no_option_differs(encoding, format).map_or(Ok(()), Err)
}

/// Puts the write of a text as given to the comparison, its index among it, and records it.
fn compare_write_str(
    asked: &mut Vec<String>,
    wanted: &Wanted,
    format: &BytesFormat,
    given: &str,
) -> Result<(), String> {
    compare_writes(
        asked,
        "write_str",
        wanted,
        &write_str_of(format, given),
        true,
    )
}

/// Puts a read's answer to the comparison, and records it.
fn compare_read(
    asked: &mut Vec<String>,
    entry: String,
    expected: &Said,
    said: &Said,
) -> Result<(), String> {
    let difference =
        read_differs(expected, said).map(|difference| format!("{entry}: {difference}"));
    asked.push(entry);
    difference.map_or(Ok(()), Err)
}

/// Puts each write and each check to the comparison, and records them.
fn compare_writes(
    asked: &mut Vec<String>,
    what: &str,
    wanted: &Wanted,
    writes: &Writes,
    index: bool,
) -> Result<(), String> {
    asked.extend(
        writes
            .answers
            .iter()
            .map(|(entry, ..)| format!("{what} {entry}")),
    );
    asked.extend(
        writes
            .checks
            .iter()
            .map(|(entry, _)| format!("check {entry}")),
    );
    writes_differ(wanted, writes, index).map_or(Ok(()), Err)
}

/// Every read of the format, each answering in the suite's terms: `read`, `try_read`, `is_valid`,
/// `read_into` and `try_read_into` after octets already held, `read_str` and `try_read_str`, which
/// answer the caller's own text, and `read_value` and `try_read_value`, whose function is called
/// once for a text read and never for one refused.
fn ask<T: AsRef<[u8]> + ?Sized>(format: &BytesFormat, text: &T) -> Vec<(&'static str, Said)> {
    let given = text.as_ref();
    let mut said = vec![
        ("read", said_of(format.read(text))),
        (
            "try_read",
            format
                .try_read(text)
                .map_or(Said::Invalid, |octets| Said::Accepted(hex(&octets))),
        ),
        (
            "is_valid",
            if format.is_valid(text) {
                Said::Valid
            } else {
                Said::Invalid
            },
        ),
    ];
    let mut octets = BEFORE.as_bytes().to_vec();
    let answer = format.read_into(&mut octets, text);
    said.push(("read_into", into_said(answer.map_err(Some), &octets)));
    let mut octets = BEFORE.as_bytes().to_vec();
    let answer = format.try_read_into(&mut octets, text);
    said.push((
        "try_read_into",
        into_said(answer.then_some(()).ok_or(None), &octets),
    ));
    let own = |answered: &str| own_text(answered, given);
    said.push((
        "read_str",
        format.read_str(text).map_or_else(|e| said_of(Err(e)), own),
    ));
    said.push((
        "try_read_str",
        format.try_read_str(text).map_or(Said::Invalid, own),
    ));
    let calls = Cell::new(0usize);
    let value = |octets: Vec<u8>| {
        calls.set(calls.get() + 1);
        octets
    };
    let answer = said_of(format.read_value(text, value));
    said.push(("read_value", called(answer, &calls)));
    let answer = format
        .try_read_value(text, value)
        .map_or(Said::Invalid, |octets| Said::Accepted(hex(&octets)));
    said.push(("try_read_value", called(answer, &calls)));
    said
}

/// A text that `read_str` answers is the caller's own, and not another of the same characters.
fn own_text(answered: &str, given: &[u8]) -> Said {
    match core::ptr::eq(answered.as_bytes(), given) {
        true => Said::Valid,
        false => Said::Wrong("answered another text than the one given".into()),
    }
}

/// A read of a value calls its function once for a text read and never for one refused: the
/// answer, where it did, and the times it did otherwise. The count is set to 0 again.
fn called(said: Said, calls: &Cell<usize>) -> Said {
    let once = usize::from(matches!(said, Said::Accepted(_)));
    match calls.replace(0) {
        n if n == once => said,
        n => Said::Wrong(format!("called its function {n} times")),
    }
}

/// A read into the caller's octets, which held [`BEFORE`]: what it appended, or its refusal where
/// it appended nothing.
fn into_said(answer: Result<(), Option<BytesParserError>>, octets: &[u8]) -> Said {
    let Some(appended) = octets.strip_prefix(BEFORE.as_bytes()) else {
        return Said::Wrong("changed the octets it was given".into());
    };
    match answer {
        Ok(()) => Said::Accepted(hex(appended)),
        Err(_) if !appended.is_empty() => {
            Said::Wrong(format!("refused, and appended {}", hex(appended)))
        }
        Err(Some(error)) => said_of(Err(error)),
        Err(None) => Said::Invalid,
    }
}

/// Every write of octets: into a `String` and a `Vec<u8>` that each hold [`BEFORE`] already, and
/// of a range of a larger array, which is a slice of it; and `is_writable` of each.
fn writes_of(format: &BytesFormat, octets: &[u8]) -> Writes {
    let mut writes = Writes::default();
    let mut text = String::from(BEFORE);
    let answer = format.write(&mut text, octets).map_err(|e| refused_of(&e));
    writes.answers.push(("into text", answer, text));
    let mut bytes = BEFORE.as_bytes().to_vec();
    let answer = format.write(&mut bytes, octets).map_err(|e| refused_of(&e));
    writes.answers.push(("into octets", answer, utf8(bytes)));
    let mut larger = vec![0xAA; 3];
    larger.extend(octets);
    larger.extend([0x55; 3]);
    let range = &larger[3..3 + octets.len()];
    let mut text = String::from(BEFORE);
    let answer = format.write(&mut text, range).map_err(|e| refused_of(&e));
    writes.answers.push(("of a range", answer, text));
    writes
        .checks
        .push(("is_writable", format.is_writable(octets)));
    writes
        .checks
        .push(("is_writable of a range", format.is_writable(range)));
    writes
}

/// The write of a text as given: into a `String` and a `Vec<u8>` that each hold [`BEFORE`]
/// already, and of a range of a larger text; and `is_writable_str` of each.
fn write_str_of(format: &BytesFormat, given: &str) -> Writes {
    let mut writes = Writes::default();
    let mut text = String::from(BEFORE);
    let answer = format
        .write_str(&mut text, given)
        .map_err(|e| refused_of(&e));
    writes.answers.push(("into text", answer, text));
    let mut bytes = BEFORE.as_bytes().to_vec();
    let answer = format
        .write_str(&mut bytes, given)
        .map_err(|e| refused_of(&e));
    writes.answers.push(("into octets", answer, utf8(bytes)));
    let larger = format!("TWFu{given}=");
    let range = &larger[4..4 + given.len()];
    let mut text = String::from(BEFORE);
    let answer = format
        .write_str(&mut text, range)
        .map_err(|e| refused_of(&e));
    writes.answers.push(("of a range", answer, text));
    writes
        .checks
        .push(("is_writable_str", format.is_writable_str(given)));
    writes
        .checks
        .push(("is_writable_str of a range", format.is_writable_str(range)));
    writes
}

/// The octets a write appended to, as text; octets that are no UTF-8 are shown as numbers, which
/// no case's text is.
fn utf8(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| format!("{:?}", e.into_bytes()))
}

/// Where a refusal answered differs from the one expected, each part compared alone: its kind, its
/// reason or constraint, its index where `index` says it is compared, its count, and its bound.
fn refusal_differs(expected: &Refused, answered: &Refused, index: bool) -> Option<String> {
    let what = format!("refused {answered:?}, where the case refuses {expected:?}");
    if answered.kind != expected.kind {
        return Some(format!("the kind: {what}"));
    }
    if answered.name != expected.name {
        return Some(format!("the reason or constraint: {what}"));
    }
    if index && answered.index != expected.index {
        return Some(format!("the index: {what}"));
    }
    if answered.count != expected.count {
        return Some(format!("the count: {what}"));
    }
    if answered.bound != expected.bound {
        return Some(format!("the bound: {what}"));
    }
    None
}

/// Where a read's answer differs from the case's: the verdict, the value read, or the refusal,
/// its index among it. A read that answers a verdict alone is held to the verdict.
fn read_differs(expected: &Said, answered: &Said) -> Option<String> {
    match (expected, answered) {
        (_, Said::Wrong(what)) => Some(what.clone()),
        (Said::Accepted(expected), Said::Accepted(answered)) => (answered != expected)
            .then(|| format!("the value read: {answered}, where the case reads {expected}")),
        (Said::Accepted(_), Said::Valid) | (Said::Refused(_), Said::Invalid) => None,
        (Said::Refused(expected), Said::Refused(answered)) => {
            refusal_differs(expected, answered, true)
        }
        (Said::Accepted(expected), answered) => Some(format!(
            "the verdict: {answered:?}, where the case reads {expected}"
        )),
        (Said::Refused(expected), answered) => Some(format!(
            "the verdict: {answered:?}, where the case refuses {expected:?}"
        )),
        (expected, _) => Some(format!("{expected:?} is no answer of a case")),
    }
}

/// Where the writes differ from what is wanted: the verdict, the text written, the refusal, a
/// refused write that appended to its sink, a sink written over, and the check of a write. An
/// index is compared where `index` says so.
fn writes_differ(wanted: &Wanted, writes: &Writes, index: bool) -> Option<String> {
    for (entry, answer, sink) in &writes.answers {
        let Some(appended) = sink.strip_prefix(BEFORE) else {
            return Some(format!("{entry} changed what its sink held: {sink}"));
        };
        match (wanted, answer) {
            (Wanted::Written(text), Ok(())) if appended == text => {}
            (Wanted::Written(text), Ok(())) => {
                return Some(format!(
                    "the text written: {entry} wrote {appended}, not {text}"
                ));
            }
            (Wanted::Written(text), Err(answered)) => {
                return Some(format!(
                    "the verdict: {entry} refused {answered:?}, where the case writes {text}"
                ));
            }
            (Wanted::Refused(expected), Ok(())) => {
                return Some(format!(
                    "the verdict: {entry} wrote {appended}, where the case refuses {expected:?}"
                ));
            }
            (Wanted::Refused(expected), Err(answered)) => {
                if !appended.is_empty() {
                    return Some(format!("{entry} refused, and appended {appended}"));
                }
                if let Some(difference) = refusal_differs(expected, answered, index) {
                    return Some(format!("{entry}: {difference}"));
                }
            }
        }
    }
    let written = matches!(wanted, Wanted::Written(_));
    for (entry, check) in &writes.checks {
        if *check != written {
            return Some(format!(
                "the check of a write: {entry} answered {check}, where the case {}",
                if written { "writes" } else { "refuses" }
            ));
        }
    }
    None
}

/// The bound that a refusal for an option of length carries, by the README's rule: the option as
/// the case sets it, or, of `max_length`, its default, which is 128 MiB beside a `length` and
/// 16 MiB otherwise. `min_length` and `length` refuse nothing where they are unset.
fn bound_by_rule(options: &Map<String, Value>, constraint: &str) -> Result<u64, String> {
    let set = |name: &str| options.get(name).and_then(Value::as_u64);
    match (constraint, set(constraint)) {
        (_, Some(bound)) => Ok(bound),
        ("max_length", None) if options.contains_key("length") => Ok(MAX_LENGTH_BESIDE_LENGTH),
        ("max_length", None) => Ok(DEFAULT_MAX_LENGTH),
        (constraint, None) => Err(format!(
            "is refused for {constraint}, which it does not set"
        )),
    }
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
    let mut builder = BytesFormat::builder().encoding(encoding);
    let mut unspeakable = false;
    for (name, value) in options {
        if name == "allow_missing_padding" {
            let allow = value.as_bool().ok_or(format!("{name} is no boolean"))?;
            builder = builder.allow_missing_padding(allow);
            continue;
        }
        if !matches!(name.as_str(), "length" | "min_length" | "max_length") {
            return Err(format!(
                "has the option {name}, which this reader does not know"
            ));
        }
        let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
        // A number below 0 cannot be given: the port is not asked it, and so refuses it.
        let Ok(number) = u64::try_from(number) else {
            unspeakable = true;
            continue;
        };
        builder = match name.as_str() {
            "length" => builder.length(number),
            "min_length" => builder.min_length(number),
            _ => builder.max_length(number),
        };
    }
    if unspeakable {
        return Ok(Made::Unspeakable);
    }
    Ok(builder.build().map_or(Made::Refused, Made::Format))
}

fn said_of(answer: Result<Vec<u8>, BytesParserError>) -> Said {
    match answer {
        Ok(octets) => Said::Accepted(hex(&octets)),
        Err(error) => Said::Refused(refused_of(&error)),
    }
}

/// A refusal of the library in the suite's terms, of each kind that a read or a write gives.
fn refused_of(error: &BytesParserError) -> Refused {
    match *error {
        BytesParserError::Syntax { reason, index, .. } => Refused {
            kind: Kind::Syntax,
            name: match reason {
                Reason::Length => "LENGTH",
                Reason::Character => "CHARACTER",
                Reason::Padding => "PADDING",
                Reason::Trailing => "TRAILING",
                other => panic!("{other:?} is no reason of the suite"),
            },
            index,
            count: None,
            bound: None,
        },
        BytesParserError::Length {
            constraint,
            count,
            bound,
            ..
        } => Refused {
            kind: Kind::Constraint,
            name: match constraint {
                Constraint::MinLength => "min_length",
                Constraint::MaxLength => "max_length",
                Constraint::Length => "length",
                other => panic!("{other:?} is no option of the suite"),
            },
            index: None,
            count: Some(count),
            bound: Some(bound),
        },
        other => panic!("{other:?} is no refusal of the suite"),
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

/// Octets as the README writes them: lower-case base16, two digits an octet.
fn base16_of(value: &Value) -> Result<String, String> {
    let text = value.as_str().ok_or(format!("{value} is no octets"))?;
    let octets = unhex(text)?;
    if hex(&octets) != text {
        return Err(format!("{text} is no lower-case base16"));
    }
    Ok(text.to_owned())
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
