"""Plants one wrong answer of each kind the reader compares, or a fault of layout, in a copy of the
hub's suite, and prints the id of each case it changed, or the name of the file, one a line.

Each wrong answer is planted in a case that the reader runs and that nothing else would refuse: the
answer is changed in one place, and a case that holds an option or a second thing is taken only
where the member is of that thing. A line may be followed by a tab and the words that the reader's
failure has to hold.

usage: plant-answers.py answers|layout HUB_CASES_DIR OUT_DIR [LTR8CASES_PY]
"""

import json
import shutil
import sys
from pathlib import Path

FORMATS = ["base64", "base64url", "base32", "base16"]
REASONS = ["LENGTH", "CHARACTER", "PADDING", "TRAILING"]
LENGTHS = ["min_length", "max_length", "length"]


def load(directory: Path):
    return [(p, json.loads(p.read_text(encoding="ascii"))) for p in sorted(directory.glob("*.json"))]


def runs(case) -> bool:
    """Whether the reader runs the case: it is none of a lone surrogate, which the port declares
    it lacks."""
    return case.get("format") in FORMATS and not isinstance(case.get("input"), list)


def other_hex(text: str) -> str:
    """The same octets but the last digit, which is moved by one."""
    last = "0123456789abcdef"[("0123456789abcdef".index(text[-1]) + 1) % 16]
    return text[:-1] + last


def answers(loaded, tools, readme: Path):
    taken: set[str] = set()
    past_the_end: list[str] = []
    touched: set[Path] = set()
    planted: list[str] = []

    def plant(label, fits, mutate):
        for path, data in loaded:
            for case in data["cases"]:
                if case["id"] not in taken and runs(case) and fits(case):
                    mutate(case)
                    taken.add(case["id"])
                    touched.add(path)
                    planted.append(case["id"])
                    return case
        raise SystemExit(f"no case to plant: {label}")

    plain = lambda c: not c.get("options")
    text = lambda c: isinstance(c.get("input"), str)
    octets = lambda c: "octets" in c
    accepted = lambda c: isinstance(c.get("accepted"), str)
    refusal = lambda c: isinstance(c.get("refused"), dict)
    reason = lambda c: refusal(c) and "reason" in c["refused"]
    length = lambda c: refusal(c) and c["refused"].get("constraint") in LENGTHS

    for fmt in FORMATS:
        of = lambda c, fmt=fmt: c["format"] == fmt
        # The octets read, of a text that holds some.
        plant(
            f"{fmt} octets",
            lambda c, of=of: of(c) and plain(c) and accepted(c) and text(c) and c["accepted"],
            lambda c: c.update(accepted=other_hex(c["accepted"])),
        )
        # The text written of a read, longer and shorter, and of a value.
        plant(
            f"{fmt} written",
            lambda c, of=of: of(c) and plain(c) and accepted(c) and text(c),
            lambda c: c.update(written=c["written"] + "A"),
        )
        plant(
            f"{fmt} written, shorter",
            lambda c, of=of: of(c) and plain(c) and accepted(c) and text(c) and c["written"],
            lambda c: c.update(written=c["written"][:-1]),
        )
        plant(
            f"{fmt} written of a value",
            lambda c, of=of: of(c) and plain(c) and "value" in c and "written" in c,
            lambda c: c.update(written=c["written"] + "A"),
        )
        # A verdict either way.
        plant(
            f"{fmt} accepted said to be refused",
            lambda c, of=of: of(c) and plain(c) and accepted(c) and text(c),
            lambda c: (c.pop("accepted"), c.pop("written"), c.update(refused={"reason": "LENGTH"})),
        )
        plant(
            f"{fmt} refused said to be accepted",
            lambda c, of=of: of(c) and plain(c) and reason(c) and text(c),
            lambda c: (c.pop("refused"), c.update(accepted="00", written="AA==")),
        )
        # A reason, and an index, of a text and of octets.
        plant(
            f"{fmt} reason",
            lambda c, of=of: of(c) and plain(c) and reason(c) and text(c) and "index" in c["refused"],
            lambda c: c["refused"].update(
                reason="PADDING" if c["refused"]["reason"] == "CHARACTER" else "CHARACTER"
            ),
        )
        plant(
            f"{fmt} reason of octets",
            lambda c, of=of: of(c) and octets(c) and reason(c) and "index" in c["refused"],
            lambda c: c["refused"].update(
                reason="PADDING" if c["refused"]["reason"] == "CHARACTER" else "CHARACTER"
            ),
        )
        plant(
            f"{fmt} index",
            lambda c, of=of: of(c) and plain(c) and reason(c) and text(c) and "index" in c["refused"]
            and c["refused"]["index"] < len(c["input"]),
            lambda c: c["refused"].update(index=c["refused"]["index"] + 1),
        )
        plant(
            f"{fmt} index of octets",
            lambda c, of=of: of(c) and octets(c) and reason(c) and c["refused"].get("index", 0) > 0,
            lambda c: c["refused"].update(index=c["refused"]["index"] - 1),
        )
        # The options, refused where they make a format.
        plant(
            f"{fmt} options",
            lambda c, of=of: of(c) and refusal(c) and c["refused"].get("options") is True
            and all(isinstance(v, bool) or v >= 0 for v in c.get("options", {}).values()),
            lambda c: c.update(options={}),
        )
    # An index past the end of a text and of octets, and one at a character beyond ASCII.
    plant(
        "index past the end",
        lambda c: plain(c) and reason(c) and text(c) and c["refused"].get("index") == len(c["input"]) - 1,
        lambda c: c["refused"].update(index=len(c["input"]) + 1),
    )
    past_the_end.append(planted[-1])
    plant(
        "index of octets past the end",
        lambda c: octets(c) and reason(c) and "index" in c["refused"],
        lambda c: c["refused"].update(index=len(c["octets"]) // 2 + 1),
    )
    past_the_end.append(planted[-1])
    plant(
        "index at a character beyond ASCII",
        lambda c: plain(c) and reason(c) and text(c) and "index" in c["refused"]
        and c["refused"]["index"] < len(c["input"]) - 1 and ord(c["input"][c["refused"]["index"]]) > 127,
        lambda c: c["refused"].update(index=c["refused"]["index"] + 1),
    )
    # A reason that names no position, given one.
    plant(
        "an index of LENGTH",
        lambda c: plain(c) and reason(c) and text(c) and c["refused"]["reason"] == "LENGTH",
        lambda c: c["refused"].update(index=0),
    )
    # Each constraint, said to be another, which the case sets or which has a default, so that its
    # bound is one the rule gives; and the count of each, of a read, of octets and of a write.
    def another(case, name):
        others = [n for n in LENGTHS if n != name]
        return next(n for n in others if n == "max_length" or n in case.get("options", {}))

    for name in LENGTHS:
        plant(
            f"constraint {name}",
            lambda c, name=name: length(c) and c["refused"]["constraint"] == name and text(c),
            lambda c: c["refused"].update(constraint=another(c, c["refused"]["constraint"])),
        )
        plant(
            f"count of {name}",
            lambda c, name=name: length(c) and c["refused"]["constraint"] == name and text(c),
            lambda c: c["refused"].update(count=c["refused"]["count"] + 1),
        )
        plant(
            f"count of {name} of a write",
            lambda c, name=name: length(c) and c["refused"]["constraint"] == name and "value" in c,
            lambda c: c["refused"].update(count=c["refused"]["count"] - 1),
        )
    plant(
        "count of octets",
        lambda c: length(c) and octets(c),
        lambda c: c["refused"].update(count=c["refused"]["count"] + 1),
    )
    # A value written under options, written otherwise and said to be refused; one refused, said
    # to be written and refused for another length; and a write under missing padding, unpadded.
    plant(
        "a value written under options",
        lambda c: "value" in c and "written" in c and c.get("options", {}).keys() & set(LENGTHS),
        lambda c: c.update(written=c["written"] + "A"),
    )
    plant(
        "a value written, said to be refused",
        lambda c: "value" in c and "written" in c and c.get("options", {}).keys() & set(LENGTHS),
        lambda c: (c.pop("written"), c.update(refused={"constraint": "max_length", "count": 1})),
    )
    plant(
        "a value refused, said to be written",
        lambda c: "value" in c and length(c),
        lambda c: (c.pop("refused"), c.update(written="AAAA")),
    )
    plant(
        "a value refused for another length",
        lambda c: "value" in c and length(c) and c["refused"]["constraint"] == "min_length",
        lambda c: c["refused"].update(constraint="max_length"),
    )
    plant(
        "a value refused for a reason",
        lambda c: "value" in c and "written" in c and plain(c),
        lambda c: (c.pop("written"), c.update(refused={"reason": "LENGTH"})),
    )
    plant(
        "a value written unpadded under missing padding",
        lambda c: "value" in c and "written" in c and c.get("options", {}).get("allow_missing_padding")
        and c["written"].endswith("="),
        lambda c: c.update(written=c["written"].rstrip("=")),
    )
    plant(
        "a text read under missing padding, written unpadded",
        lambda c: accepted(c) and text(c) and c.get("options", {}).get("allow_missing_padding")
        and c["written"].endswith("="),
        lambda c: c.update(written=c["written"].rstrip("=")),
    )
    # Options that make a format, said to make none; a constraint said to be a reason, and a
    # reason said to be a constraint.
    plant(
        "options that make a format, said to make none",
        lambda c: accepted(c) and c.get("options") and text(c),
        lambda c: (c.pop("accepted"), c.pop("written"), c.pop("input"), c.update(refused={"options": True})),
    )
    plant(
        "constraint said to be a reason",
        lambda c: length(c) and text(c),
        lambda c: c.update(refused={"reason": "CHARACTER", "index": 0}),
    )
    plant(
        "reason said to be a constraint",
        lambda c: plain(c) and reason(c) and text(c),
        lambda c: c.update(refused={"constraint": "max_length", "count": 0}),
    )

    for path, data in loaded:
        if path in touched:
            path.write_text(tools.dump_family(data["family"], data["about"], data["cases"]), encoding="ascii")
    notes = [f"{id}\tpast the end" if id in past_the_end else id for id in planted]
    return notes + plant_readme(readme)


def plant_readme(readme: Path):
    """A row in each of the README's tables that this hub leaves empty: a writer's reason, a
    writer's option and a limit, each of which the reader names."""
    lines = readme.read_text(encoding="utf-8").split("\n")
    rows = {
        "## The writer's reasons": ["| Reason | Of | What is wrong |", "|---|---|---|",
                                    "| `LENGTH` | `base64` | planted |"],
        "## The writer's options": ["| Option | Of |", "|---|---|", "| `max_length` | `base64` |"],
        "## The limits": ["| Refusal | Reads | What it holds | Bound |", "|---|---|---|---|",
                          "| `LENGTH` | `base64` | planted | 1 |"],
    }  # fmt: skip
    for heading, table in rows.items():
        at = lines.index(heading)
        lines[at + 1 : at + 1] = [""] + table
    readme.write_text("\n".join(lines), encoding="utf-8")
    return [
        "README.md\tthe writer.s reasons",
        "README.md\tthe writer.s options",
        "README.md\tthe limits",
    ]


def layout(files):
    notes = []
    one, two = files[0], files[1]
    lines = one.read_text(encoding="ascii").split("\n")
    first = json.loads(lines[1].rstrip(","))
    second = json.loads(lines[2].rstrip(","))
    second["id"] = first["id"]
    lines[2] = json.dumps(second) + ("," if lines[2].endswith(",") else "")
    one.write_text("\n".join(lines), encoding="ascii")
    notes.append(f"{one.name}: {first['id']} appears twice")
    raw = two.read_bytes()
    two.write_bytes(raw.replace(b'"about": "', b'"about": "\xc3\xa9', 1))
    notes.append(f"{two.name}: neither printable ASCII nor a line feed")
    return notes


def main():
    kind, source, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(source, out)
    if kind == "layout":
        notes = layout(sorted(out.glob("*.json")))
    else:
        import importlib.util

        spec = importlib.util.spec_from_file_location("ltr8cases", sys.argv[4])
        tools = importlib.util.module_from_spec(spec)
        sys.modules["ltr8cases"] = tools
        spec.loader.exec_module(tools)
        notes = answers(load(out), tools, out / "README.md")
    print("\n".join(notes))


main()
