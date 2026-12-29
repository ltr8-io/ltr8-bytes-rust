//! The public surface: what a program may rely on of the types.

// An arm for the rest is unreachable where an enum cannot gain a member, so it is an error here.
#![deny(unreachable_patterns)]

use std::error::Error;
use std::panic::{RefUnwindSafe, UnwindSafe};

use ltr8_bytes::{
    BuildError, BytesFormat, BytesFormatBuilder, BytesParserError, Constraint, Encoding, Reason,
};

fn send_sync_unwind_safe<T: Send + Sync + UnwindSafe + RefUnwindSafe + std::fmt::Debug>() {}

#[test]
fn the_types_are_send_sync_unwind_safe_and_debug() {
    send_sync_unwind_safe::<Encoding>();
    send_sync_unwind_safe::<BytesFormat>();
    send_sync_unwind_safe::<BytesFormatBuilder>();
    send_sync_unwind_safe::<BytesParserError>();
    send_sync_unwind_safe::<BuildError>();
    send_sync_unwind_safe::<Reason>();
    send_sync_unwind_safe::<Constraint>();
}

fn copy_eq_hash<T: Copy + Eq + std::hash::Hash>() {}

/// What a program may do with each type: copy it, compare it, and key a map by it.
#[test]
fn every_public_type_is_copy_eq_and_hash() {
    copy_eq_hash::<Encoding>();
    copy_eq_hash::<BytesFormat>();
    copy_eq_hash::<BytesFormatBuilder>();
    copy_eq_hash::<BytesParserError>();
    copy_eq_hash::<BuildError>();
    copy_eq_hash::<Reason>();
    copy_eq_hash::<Constraint>();
}

#[test]
fn a_refusal_is_one_error_with_no_source() {
    let syntax = BytesFormat::new(Encoding::Base64).read("TWE").unwrap_err();
    let option = BytesFormat::builder()
        .encoding(Encoding::Base64)
        .length(1)
        .build()
        .unwrap()
        .read("TWE=")
        .unwrap_err();
    let build = BytesFormat::builder()
        .encoding(Encoding::Base64)
        .min_length(1)
        .max_length(0)
        .build()
        .unwrap_err();
    for error in [&syntax as &dyn Error, &option, &build] {
        assert!(error.source().is_none());
    }
    // It is an error that a `?` boxes.
    fn read() -> Result<Vec<u8>, Box<dyn Error>> {
        Ok(BytesFormat::new(Encoding::Base16).read("zz")?)
    }
    assert!(read().is_err());
}

#[test]
fn the_encodings_are_the_four_of_the_rfc_in_its_order() {
    // A slice and not an array, so that an encoding added later changes no type.
    let all: &[Encoding] = Encoding::ALL;
    assert_eq!(
        all,
        [
            Encoding::Base64,
            Encoding::Base64Url,
            Encoding::Base32,
            Encoding::Base16
        ]
    );
}

/// The enums may gain a member, so that a `match` has an arm for the rest, and a refusal's
/// variants cannot be made by a program: a `compile_fail` doctest on `BytesParserError` holds that.
#[test]
fn the_errors_and_their_enums_may_gain_a_member() {
    let reason = |reason: Reason| match reason {
        Reason::Length | Reason::Character | Reason::Padding | Reason::Trailing => "known",
        _ => "another",
    };
    assert_eq!(reason(Reason::Length), "known");
    let constraint = |constraint: Constraint| match constraint {
        Constraint::MinLength | Constraint::MaxLength | Constraint::Length => "known",
        _ => "another",
    };
    assert_eq!(constraint(Constraint::Length), "known");
    let encoding = |encoding: Encoding| match encoding {
        Encoding::Base64 | Encoding::Base64Url | Encoding::Base32 | Encoding::Base16 => "known",
        _ => "another",
    };
    assert_eq!(encoding(Encoding::Base16), "known");
}

/// The library's one dependency is ltr8-unicode-units at 1.0, and nothing else is: the one
/// dev-dependency reads the suite.
#[test]
fn the_library_depends_on_ltr8_unicode_units_alone() {
    let manifest = include_str!("../Cargo.toml");
    let tables: Vec<&str> = manifest
        .lines()
        .filter(|line| line.starts_with('['))
        .collect();
    assert!(tables.contains(&"[dependencies]"), "{tables:?}");
    assert!(
        !tables
            .iter()
            .any(|table| table.starts_with("[dependencies.")),
        "{tables:?}"
    );
    assert!(
        !tables
            .iter()
            .any(|table| table.starts_with("[build-dependencies")),
        "{tables:?}"
    );
    let section = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .unwrap();
    let dependencies: Vec<&str> = section
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(dependencies, ["ltr8-unicode-units = \"1.0\""]);
    // The manifest's version is the one the newest heading of the changelog gives.
    let version = |line: &str| line.split('"').nth(1).map(str::to_owned);
    let manifest_version = manifest
        .lines()
        .find(|line| line.starts_with("version = \""))
        .and_then(version)
        .expect("a version");
    let changelog_version = include_str!("../CHANGELOG.md")
        .lines()
        .find_map(|line| {
            let (number, _) = line.strip_prefix("## ")?.split_once(" - ")?;
            let parts: Vec<&str> = number.split('.').collect();
            let numeric = parts.len() == 3
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            numeric.then(|| number.to_owned())
        })
        .expect("a heading of a version");
    assert_eq!(manifest_version, changelog_version);
}
