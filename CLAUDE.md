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
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. The
toolchains come from the `rustup` on the runner, and no action is used but the checkout and the
Python for the hub's tool. A toolchain is named on the command line to run another than the
default: `cargo +1.85 test`. The tests of `tests/limits.rs` make texts of 128 MiB of octets, which
run to 256 MiB, one at a time, and compare the octets read in place, with no copy. At
`opt-level = 1` the file takes about 50 seconds on two threads, and its peak memory on macOS was
1.99 GB.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped.
`LTR8_HUB_BYTES` names another checkout of the hub, so that the port is tested on a change to the
suite before the pin moves; a checkout at another commit than the pin, or changed from its commit,
is a fault and skips nothing.

The suite's reader is `tests/reader/`, the reader of case format version 3 that every Rust port
shares: its files are the same bytes in each, name no library, and are copied, never edited here
alone. `tests/hub/adapter.rs` is this port's adapter, the one file of the reader that names the
library, and `tests/hub/counts.rs` the figures of a run at the pin, which the run holds exactly;
`LTR8_WRITE_COUNTS=<file> cargo test --test hub` writes them after a change. The test `hub` has a
runner of its own, which runs every test or none: a filter, `--skip`, `--exact` and `--ignored` fail
the run. So `cargo test <filter>` fails, at the target `hub`, whatever the filter matches elsewhere;
a filter is given to one target, as `cargo test --lib <filter>` or `cargo test --test <name>
<filter>`, and `--shuffle` is taken. Its tests plant wrong answers in the port's answers, in the
README and, through the hub's own tool (`conformance/tools/ltr8cases.py plant`), in a copy of the
suite, and fail unless the reader fails; and each hold of the reader, turned off by its name, is
proved by a plant that passes only then (`each_hold_turned_off_lets_a_plant_pass`). The hub's tool
runs on the Python that `LTR8_HUB_TOOLS_PYTHON` names, or `python3`, which must be 3.13 or later; an
older one fails the tests that ask it. A copy is made under the temporary directory, which `TMPDIR`
names. The tests build at `opt-level = 1`, by `[profile.test]` in `Cargo.toml`, which changes no
build that a dependent of the crate makes; the test `hub` takes about 45 seconds on two threads.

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
  unsafe code, which `src/lib.rs` forbids. `Cargo.toml` denies it in every target, and
  `tests/allocations.rs` alone allows it, for the allocator that counts.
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

- **Every case of the hub's suite runs and passes, but the 64 of `lone_surrogates`**, which the
  port declares it lacks: no `&str` of Rust's holds one, and the run still asks each and holds
  that the port does not answer every one as the hub states. The 859 of `octets` run, since a read
  takes bytes that are no UTF-8, and so do the 985 of `allow_missing_padding`. The cases run and
  skipped, and every question asked, are held exactly to `tests/hub/counts.rs`, and the README's
  table of capabilities to the cases each marks. The 12 cases that state an option below 0 run as
  refusals of the options, since a `u64` cannot hold one, and the run lists them under `NOT HELD`
  (`the_suite_passes`). Each case is asked of every entry point its shape requires, which
  `tests/hub/adapter.rs` states and `tests/hub/counts.rs` counts exactly: every read of a text, its
  octets and a range of each, `read_into` and `try_read_into` into a `Vec` that holds an octet
  already, every quiet read and check, every read by a value function, every write and the write
  of a text into a `String` and a `Vec<u8>`, and the read back of what is written. A wrong answer
  of each entry point, a figure of a refusal, a write, a question left unasked and each plant of
  the hub's tool are found (`tests/reader/hub_tests.rs`), and so is each hold of the reader turned
  off (`each_hold_turned_off_lets_a_plant_pass`). The sizes of 16 MiB and more, which no case
  holds, are `tests/limits.rs`'s, which the adapter names; a refused `read_into` and
  `try_read_into`, which leave the caller's `Vec` as it was given, are
  `every_read_of_a_text_answers_alike_and_write_str_goes_with_read_str`'s.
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
  own text (the suite, through every entry of `tests/hub/adapter.rs`;
  `every_read_of_a_text_answers_alike_and_write_str_goes_with_read_str`,
  `the_text_as_given_is_borrowed_from_the_caller`, `a_read_into_octets_appends_or_leaves_them`).
- **A write is held to the options of length as a read is**: what a format writes it reads back to
  the same octets, octets its options refuse it refuses to write with the error the read of their
  text gives, and a refused write appends nothing, into a `String` and a `Vec<u8>` alike
  (`what_a_format_writes_it_reads_back_and_what_it_refuses_to_read_it_refuses_to_write`, and the
  suite, whose every `value` case and every text read is written by its format).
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
  written at its size and refused at one more, and 134,217,728 octets refused for `length` and one
  more for `max_length` under a `length` of 10, as the hub's `docs/adding-a-port.md` lists them, in
  each encoding, through every read of a text, of octets and of a range, every write into a
  `String` and a `Vec<u8>` of octets and of a range, `write_str` and the checks, each refusal held
  to its constraint, its count and its bound, and a refused write appending nothing
  (`tests/limits.rs`, all five tests).
- **What a caller hands a write is written or refused as the hub says**: no octets, every octet
  value, the format of no option however it is made, a sink that holds text beyond ASCII or bytes
  that are no UTF-8, and a text that is not of the encoding; a write changes nothing the sink held,
  and a refused one leaves it as it was given
  (`what_a_caller_hands_a_write_is_written_or_refused_as_the_hub_says`). A format is made by
  `build` alone, whose fields are private, which a `compile_fail` doctest on `BytesFormat` holds.
- **An index and a count are exact past U+FFFF and past octets that are no UTF-8**, through every
  read, of a range too, and `write_str`
  (`an_index_and_a_count_are_exact_past_the_bmp_and_past_octets_that_are_no_utf8`).
- **Options that admit nothing make no format**, with the message that says which, and options that
  admit something do (`options_that_admit_nothing_make_no_format`,
  `options_that_admit_something_make_a_format`).
- **The constraint named is the first broken of `min_length`, `max_length` and `length`**, and
  `max_length` is 128 MiB where `length` alone is set (`the_first_option_that_is_broken_is_named`,
  `a_length_of_128_mib_reads_that_many_and_refuses_one_more_for_max_length`).
- **The length is counted in code points, each maximal subpart of ill-formed UTF-8 one**, whether
  the text is UTF-8 or not (`octets_that_are_no_utf8_are_counted_as_the_contract_says`,
  `the_count_of_code_points_is_table_3_7s`, and the suite's `beyond-ascii` and `no-utf8`).
- **A refusal holds nothing of the text or the octets**: no run of three bytes and no fault is in
  its message or its `Debug`, and it has no source, of a read of bytes and of a `str`, of
  `write_str`, and of a write of octets, which holds nothing of them or of their text
  (`a_refusal_holds_nothing_of_the_text_on_every_path`).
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
  (`the_octets_are_exactly_those_read`).
- **A check makes no error and allocates nothing, and answers true exactly where the read or the
  write succeeds**: `is_valid`, `is_writable`, `is_writable_str`, `read_str` and `try_read_str`
  allocate nothing; a refused write and a refused `write_str` allocate nothing and leave the sink
  as it was, its capacity too; a read allocates the octets' one `Vec`, a refused one at most that
  buffer, and a text past `max_length` nothing; `read_into` into a `Vec` with room allocates
  nothing. An allocator of the test's own counts each thread's allocations (`tests/allocations.rs`,
  all three tests).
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
- **The suite's reader refuses what the contract says it must fail**: an option it does not know,
  an unknown member of a case, a README whose tables part from the adapter's listing, and a
  checkout at another commit than the pin, each a fault of the run and never a skip
  (`tests/reader/`).
