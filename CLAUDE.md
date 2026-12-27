# ltr8-bytes — RFC 4648 base encodings

A Rust library that reads and writes base64, base64url, base32 and base16, strictly.

`src/read.rs` reads a text, `src/write.rs` writes octets, and `src/encoding.rs` holds `Encoding`.
`src/format.rs` holds the format, its builder, its reads and writes and the judging of a size,
`src/sink.rs` the sealed trait a write appends through, `src/error.rs` the refusals, and
`src/lib.rs` the exports. `examples/measure.rs` measures time and memory.

`README.md` is the account a consumer reads.

This repository is the Rust port of the ltr8-bytes project, one library in several languages,
managed from its hub, `../ltr8-bytes` ([ltr8-io/ltr8-bytes](https://github.com/ltr8-io/ltr8-bytes)).
The hub holds what every port shares:

- the issues, for every port: this repository takes none and keeps no list of outstanding work;
- `conformance/` — the suite that says the ports agree;
- `docs/surface.md` — each question's name in each language;
- `docs/differences.md` — the differences that are deliberate;
- `docs/releasing.md` — the rules every release keeps.

Five rules are the project's:

- **No port is the reference.** RFC 4648 is. Where two ports differ is settled by reading the RFC,
  and never by what another port answers. What the hub does not answer is asked there.
- **The value's type is the language's, where it has one.** The octets are a `Vec<u8>` answered and
  a `&[u8]` taken, and the text is anything that gives its bytes. Rust's standard library has no
  base encoding, so the library reads and writes each itself, and never calls another's.
- **A read refuses with a typed error** that carries a stable reason and an index, or the option
  broken. They are the contract between ports; the message is this port's own. No read panics.
- **A change starts from an issue at the hub**, which a commit and a pull request name as
  `Refs ltr8-io/ltr8-bytes#N` and never close: an issue that names ports is closed at the hub, when
  its fix is released in every port it names. No issue is opened here, and no pull request is
  taken from outside the project (`CONTRIBUTING.md`): a change is made in every port at once.
- **The ports agree on `MAJOR.MINOR`, and the patch is this port's own.** `Cargo.toml` holds the
  version last agreed for release; publishing is the owner's act (Releasing).

## Build

**This list is the CI job, in order** (`.github/workflows/ci.yml`).

```bash
./scripts/fetch-references.sh    # the hub's suite, at its pinned commit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
./scripts/test-lowest.sh    # the tests, on the oldest serde_json that Cargo.toml admits
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. The
toolchains come from the `rustup` on the runner, and no action but the checkout is used. A
toolchain is named on the command line to run another than the default: `cargo +1.85 test`. The
tests of `tests/limits.rs` make texts of 128 MiB of octets, which run to 256 MiB, one at a time,
and ask each of every read and every write. Their peak memory was 2.9 to 3.5 GB, and they took 46
to 56 s, in three runs on macOS.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped.
`LTR8_HUB_BYTES` names another checkout of the hub, so that the port is tested on a change to the
suite before the pin moves. `scripts/test-planted.sh` copies the suite with wrong answers in it
four times, and fails unless the reader fails and names each one: the hub's own
(`conformance/tools/ltr8cases.py plant --kind answer`), one wrong answer of each member the reader
compares, a count, a value written under options and refused, and a row in each of the README's
tables that this hub leaves empty (`scripts/plant-answers.py`), the hub's faults of version 3's
parts (`plant --kind write`), and a fault of layout in two files. The reader's own tests are in
`tests/hub/main.rs`: each comparison it makes fails a wrong answer put in place of the port's.

**Time and memory are measured, and no test holds a clock.** `cargo build --release --example
measure`, then `measure <encoding> <what> <octets>` under `/usr/bin/time -l` (macOS) or `-v`
(Linux). The README's figures are from it. Run it again before the README's figures are changed.

`Cargo.lock` is committed, so that a dependency's new version breaks no build here. A change moves
it. Those who use the library resolve their own.

## A change

All work goes through a pull request: a branch off `main`, a pull request against `main`, and
nothing committed to `main` directly. A commit to a branch waits for nothing. A pull request of code
is reviewed by someone who did not write it. Whoever writes a change does not merge it.

Before a pull request, run these and report the results:

1. **The CI job, every step and in its order** (Build), on both versions of Rust. Count the tests
   that ran, and the suite's cases.
2. **A fix's test fails without the fix.** Undo the change in the working tree, run the new test,
   watch it fail, restore.
3. **Comments in every edited file say why, never what** (Conventions).
4. **`README.md` and `CHANGELOG.md` say what the library now does**, where a caller can see the
   change.
5. **Each invariant below still names the test that holds it**, and each is broken once to see
   that test fail.
6. **A change to the surface** is a change to the hub's `docs/surface.md` too.

A commit ends with `Refs ltr8-io/ltr8-bytes#N`, where the hub has an issue, then the co-author line.
CI is matched to the head commit: `gh run list --commit "$(git rev-parse HEAD)"`.

## Releasing

A release waits for the owner's word, and publishing is the owner's own act. A published version is
permanent: crates.io makes a version public at once and holds nothing for a review, and a yank
stops new dependents and deletes nothing. So the owner approves before it is published. A minor or
major version is the project's, released in every port together under the hub's
`docs/releasing.md`; a patch is this port's alone.

1. A pull request sets `version` in `Cargo.toml` and `Cargo.lock` to the release, removes
   `publish = false`, gives `CHANGELOG.md`'s section its version and day, and takes from the README
   that nothing is released, with the `cargo add ltr8-bytes` line in its place. Once CI is green for
   its merge commit on `main`, matched by SHA, that commit is tagged `v<version>`, on the owner's
   word.
2. The owner reviews `cargo package --list`, which names the files of the archive, and the archive
   itself in `target/package/`, which `cargo package --locked` writes.
3. From the tagged commit, the owner runs `cargo publish --locked` by hand, with a token of their
   own. crates.io has no pending publisher, so the first version cannot be published by a workflow,
   and nothing but publishing takes the name.
4. Trusted publishing and a `release.yml` on a pushed tag `v*` follow for the second version, as
   the standards' `docs/port-setup.md` lists under Rust, Release.

## Conventions

- One runtime dependency, ltr8-unicode-units 1.0, and `serde_json` the only dev-dependency, at
  1.0.30, the oldest that is tested (`scripts/test-lowest.sh`). `#![no_std]` with `alloc`, and no
  unsafe code, which `Cargo.toml` forbids.
- **A comment says why, never what.** Present tense, current contract: no dates, no "used to", no
  "no longer". An edit deletes the comments it makes untrue. The public surface is the one place a
  comment says what.
- A behaviour is pinned by a test that asserts results exactly: the whole answer, not that it
  contains or is shorter than.
- No literal control, BOM, NEL, LS or PS character in source or tests: an escape.
- Prose wraps at 100 columns, tables and URLs apart, in `CLAUDE.md`, `NOTICE` and the workflow too.
  `rustfmt` wraps no comment, so the length of one is checked by hand.
- Every public type has `Debug`, which `Cargo.toml`'s lint holds.
- An operator of a shift beside `|` or `&` is parenthesized, which Rust 1.85's `clippy` asks.

## Invariants

Each is easy to break silently; the test that holds it is named.

- **Every case of the hub's suite, of version 3 of the case format, runs and passes, but the 64 of
  `lone_surrogates`**, which the port declares it lacks: no `&str` of Rust's holds one. It declares
  none of `write_options`, `write_reasons` and `count`: a write takes every option, and its refusal
  carries its constraint and its count. The 859 of `octets` run too, since a read takes bytes that
  are no UTF-8, and so do the 985 of `allow_missing_padding` (`tests/hub`). The counts are asserted
  by family, by format and in all, and so is the README's table of capabilities, so a change of the
  pin changes them; the README's writer's reasons, writer's options and limits are held to be none
  (`the_readme_is_held_to_the_cases_and_to_what_this_reader_knows`). The 12 cases that state an
  option below 0 run as refusals of the options, since a `u64` cannot hold one, and the 443 texts
  refused for a length that are not of the format ask no write, and both numbers are asserted
  (`the_port_answers_every_case`). Each case is asked of every read of its format, each held to the
  case, and of every write: a value read or stated is written into a `String` and a `Vec<u8>` and
  from a range of a larger array, and checked, each writing `written` and reading it back or
  refusing as the case says, its kind, constraint, count and bound compared, with nothing
  appended; a text is written as given or refused with the read's refusal, its index among it; and
  the value of a text refused for a length is read again with no option of length and refused by
  every write with the case's constraint and count (`judge_asking`, `judge_value`,
  `value_read_again`, `ask`, `writes_of`, `write_str_of`). Each comparison fails a wrong answer put
  in place of the port's (`each_comparison_of_a_read_fails_a_wrong_answer_in_place_of_the_ports`,
  `each_comparison_of_a_write_fails_a_wrong_answer_in_place_of_the_ports`), no question is left out
  of a kind of case (`each_kind_of_case_asks_every_question`), and a format of no option is the
  plain one (`a_format_of_no_option_is_held_to_the_plain_ones`). Each of the reader's checks
  outside the contract's list fails a wrong answer too: a read into the caller's octets that
  appended where it refused, a text answered that is not the caller's, a value's function called
  other than once, the text written read back as other octets, the index of the write of a text,
  a format of no option that is not the plain one, and the bound of a length by the README's rule
  (`each_check_of_the_reader_fails_a_wrong_answer_in_place_of_the_ports`). A case of an option
  that the reader does not know fails (`a_case_of_an_option_not_known_fails`), a wrong answer in a
  case is found (`a_wrong_answer_fails`, `scripts/test-planted.sh`), a stated index past the end of
  its text is a fault of the suite and not a clamp
  (`an_index_past_the_end_of_its_text_is_a_fault`), and so is a count or an index out of its place
  (`a_count_or_an_index_out_of_its_place_is_a_fault`), a suite not fetched fails
  (`a_suite_that_is_not_fetched_fails`), and one of another version is refused by name
  (`a_suite_of_another_version_is_refused_by_name`).
- **The options are judged first, from the code points of the text, and no character is judged**
  (`the_options_are_judged_before_the_form_from_the_size`,
  `a_text_of_any_size_is_refused_for_its_size_alone`, and the suite's `options` and
  `choice-length-limit`). A limit counts code points and not bytes, at the limit and either side,
  for each width and each subpart (`a_limit_counts_code_points_and_not_bytes`).
- **A text that the options admit is not read for them**: `octets_of` is given the length and the
  last six bytes and no more, and asserts it, and `judged` reads a text that the options admit at
  the octets its bytes would hold at once, and counts its code points only where it refuses it, or
  where the options refuse that number, so that a refusal states the number of the code points; its
  answer is that of counting first (`a_text_is_judged_as_if_its_code_points_were_counted_first`,
  `the_size_is_judged_from_the_length_and_the_last_bytes_alone`,
  `more_than_the_last_bytes_are_refused`, unit tests of `src/format.rs`). A text past a limit is
  counted, and its cost, 0.31 ns a byte, is in the README: `examples/measure.rs` with `size-zero`.
- **An accepted text is not counted in code points, and a refused one is counted once, by a read
  that makes an error alone**: a text of the encoding is ASCII, so every read scans it first and
  counts only a refused text, and `Points` keeps the count for the judging of the refusal. A quiet
  read, `is_valid`, the `try_` forms and `is_writable_str`, judges the options from the size alone
  and counts nothing, since every text whose reason the count decides is refused whatever its
  count. A counter of the thread under `cfg(test)`, which every count goes through, holds all
  three (`an_accepted_text_is_not_counted_and_a_refused_one_by_a_read_that_makes_an_error_alone`,
  `reading_before_counting_gives_the_verdict_of_counting_first`, unit tests of `src/format.rs`),
  and `a_text_is_judged_as_if_its_code_points_were_counted_first` holds the quiet verdict to it.
- **Every read of a format agrees**: `read`, `try_read`, `read_into`, `try_read_into`, `read_str`,
  `try_read_str`, `read_value`, `try_read_value` and `is_valid` read the same texts and refuse each
  with the same error, a refused `read_into` appends nothing, and `read_str` answers the caller's
  own text (`ask` in `tests/hub/main.rs`, over the suite;
  `every_read_of_a_text_answers_alike_and_write_str_goes_with_read_str`,
  `the_text_as_given_is_borrowed_from_the_caller`, `a_read_into_octets_appends_or_leaves_them`).
- **A write is held to the options of length as a read is**: what a format writes it reads back to
  the same octets, octets its options refuse it refuses to write with the error the read of their
  text gives, and a refused write appends nothing, into a `String` and a `Vec<u8>` alike
  (`what_a_format_writes_it_reads_back_and_what_it_refuses_to_read_it_refuses_to_write`, and the
  suite, whose every accepted case, every value and every value of a text refused for a length is
  written by its format).
  `write_str` writes the text that `read_str` reads, as given, and refuses the rest with the same
  error (`every_read_of_a_text_answers_alike_and_write_str_goes_with_read_str`).
- **`allow_missing_padding` reads as the hub's README, Missing padding, says**, in base64 and
  base64url, and makes no format of base32 or base16 where it is set (the suite's
  `missing-padding` and `choice-missing-padding`, `the_table_of_missing_padding_is_answered`,
  `missing_padding_is_counted_as_the_padded_quantum`,
  `a_build_refusal_says_why_and_a_format_shows_its_options`). No fault is at a `=` it adds
  (`reading_before_counting_gives_the_verdict_of_counting_first`).
- **A caller binds each type to one read and one write of a format**, its own type through
  `read_value`, and makes its own error with `map_err` (`tests/tie.rs`).
- **The default maximum is 16,777,216 octets and the upper bound 134,217,728**, each read and
  written at its size and one more, and both beside a `length` of 10, through every read and every
  write, as the hub's `docs/adding-a-port.md` states them
  (`sixteen_mib_of_octets_are_read_and_written_by_default_and_one_more_is_refused`,
  `a_max_length_of_128_mib_reads_and_writes_that_many_octets_and_refuses_one_more`,
  `a_length_of_10_refuses_128_mib_for_length_and_one_more_for_max_length`); and a `length` of 128
  MiB reads that many and refuses one more
  (`a_length_of_128_mib_reads_that_many_and_refuses_one_more_for_max_length`).
- **Options that admit nothing make no format**, with the message that says which, and options that
  admit something do (`options_that_admit_nothing_make_no_format`,
  `options_that_admit_something_make_a_format`).
- **The constraint named is the first broken of `min_length`, `max_length` and `length`**, and
  `max_length` is 128 MiB where `length` alone is set (`the_first_option_that_is_broken_is_named`,
  `a_length_of_128_mib_reads_that_many_and_refuses_one_more_for_max_length`).
- **The length is counted in code points, each maximal subpart of ill-formed UTF-8 one**, whether
  the text is UTF-8 or not (`octets_that_are_no_utf8_are_counted_as_the_contract_says`,
  `the_count_of_code_points_is_table_3_7s`, and the suite's `beyond-ascii` and `no-utf8`).
- **A refusal holds nothing of the text**: no run of three bytes and no fault is in its message or
  its `Debug`, and it has no source (`a_refusal_holds_nothing_of_the_text_on_every_path`).
- **The order of judging is the length, then in base32 the run of `=`, then the characters from the
  left** (the suite's `first-fault` and `padding`, and
  `random_texts_are_read_as_a_second_reading_reads_them`).
- **An index counts bytes from the start of what is given**, and stands before a character (the
  suite, which converts each stated index to bytes, and `tests/second_reading.rs`). A range of a
  larger text is read as if it were alone, which the type of a slice guarantees and
  `a_range_of_a_larger_text_is_read_as_if_it_were_alone` asks of every encoding.
- **Bits beyond the last octet are not judged**, and the writer writes them as zeros
  (`bits_past_the_last_octet_are_not_judged`, and the suite's `choice-trailing-bits`).
- **A text is written padded, base32 in upper case and base16 in lower case**, and read back
  (`the_texts_of_the_rfc_are_written_and_read`,
  `random_octets_are_written_as_a_second_writer_writes_them_and_read_back`).
- **Every read agrees with a second reading** of random and of every short text, written from the
  characters and a string of bits, and with a second formula for the size
  (`tests/second_reading.rs`, all four tests).
- **The octets answered are exactly those read, in a `Vec` of exactly that capacity**
  (`the_octets_are_exactly_those_read`). That `is_valid` makes no octets is held by its code
  alone, `read(.., &mut ())`, and by the measurement: its memory is the text's.
- **A refusal says what it says, and holds nothing of the text**: each message and each `Debug` is
  compared whole (`a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text`,
  `a_refusal_of_an_option_names_the_option_and_the_number`,
  `a_build_refusal_says_why_and_a_format_shows_its_options`).
- **Two formats are equal when they hold the same encoding and options in force**, and one built
  again from its accessors is equal to it (`two_formats_are_equal_when_they_hold_the_same_options`,
  `a_format_built_again_from_its_accessors_is_equal`), and `BytesFormat::new` and the builder are
  `const`, so that a format with options is a `static` (`a_format_and_a_builder_can_be_constants`).
- **`Encoding`, `Reason`, `Constraint` and `BytesParserError` are `#[non_exhaustive]`**, and so are
  the two variants of `BytesParserError`, which a `compile_fail` doctest on the type holds: a
  program cannot make one. `BuildError`'s field is private, held by a `compile_fail` doctest
  (`the_errors_and_their_enums_may_gain_a_member`).
- **`Encoding::ALL` is a slice**, so that an encoding added later changes no type
  (`the_encodings_are_the_four_of_the_rfc_in_its_order`).
- **Each option is a `u64`, and one past 32 bits is refused and not cut**
  (`an_option_past_32_bits_is_refused_and_not_cut`).
- **Every setter, `build` and `new` are `const`**, so a `static` holds a format that uses all three
  options (`a_format_and_a_builder_can_be_constants`). Every public type is `Copy`, `Eq` and
  `Hash` (`every_public_type_is_copy_eq_and_hash`).
- **Every public type is `Send`, `Sync`, `UnwindSafe` and `RefUnwindSafe`**
  (`the_types_are_send_sync_unwind_safe_and_debug`), and a refusal has no `source`
  (`a_refusal_is_one_error_with_no_source`).
- **The library's one dependency is ltr8-unicode-units 1.0**
  (`the_library_depends_on_ltr8_unicode_units_alone`), and it needs no standard library but `alloc`:
  CI builds for `thumbv7m-none-eabi`.
