<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Records

A record is one file holding one thing Logos keeps that no analysis of the code can derive again:
for now, a decision. It is a TOML header between two `+++` lines, then a markdown body. This page is
the format; `niobe-logos-core`'s `decision.rs` and `anchor.rs` are the values it holds and the
bounds they are checked against, and `niobe-logos-records` writes and reads it.

```toml
+++
logos = 1
kind = "decision"
at = 2026-12-19T14:02:00Z
commit = "<40 or 64 lowercase hex digits>"
what = "Refuse a header longer than 4 KiB."
turned_down = ["Cut the header at 4 KiB."]

[about]
anchored = "named"
symbol = "cargo example . header/read()."
part = "body"
hash = "sha256:<64 lowercase hex digits>"

[author]
kind = "agent"
model = "<model id>"
session = "<session id>"

[rule]
text = "A header longer than 4 KiB is refused."
held_by = "test"
test = "a_header_past_its_bound_is_refused"
+++
Why it was decided, in markdown.
```

## The file

- The whole file is at most 32 KiB of UTF-8.
- It is named by the SHA-256 of its bytes, in lowercase hex, with `.md` after it, so a record is
  never changed in place: a decision changed is a new record that `supersedes` the old one.
- The first line is `+++`, and the header ends at the next line that is `+++`. Everything after
  that line is the body.

## The header

| Key | Holds | Bound |
| --- | --- | --- |
| `logos` | The format's version: `1`. | Required. |
| `kind` | What the record is: `"decision"`. | Required. |
| `at` | When, as a TOML date-time in UTC, ending `Z`. | Required. |
| `commit` | The commit checked out, 40 or 64 lowercase hex digits. | Required. |
| `what` | What was decided, one line. | Required, at most 300 characters. |
| `turned_down` | The options turned down, each one line. | At most 8, each at most 300 characters. |
| `supersedes` | The record this one replaces, `sha256:` and its file's hex name. | Optional. |
| `[about]` | The part the decision is about. | Required. |
| `[author]` | Who decided. | Required. |
| `[rule]` | A rule the decision set. | Optional. |

No text holds a control character but the body's line breaks and tabs.

### `[about]`

`anchored` says how the part was found, and is always written:

- `"named"`: the decider named the part. The table holds that part's keys, below.
- `"diff"`: nothing was named, so the parts the uncommitted change touched, one `[[about.parts]]`
  table each, at least one.
- `"root"`: nothing was named and nothing was changed, so the whole repository. No other key.

A part is written with these keys:

| Key | Holds |
| --- | --- |
| `symbol` or `path` | The node: a symbol in Logos's form for a namespace, a type or a function, or a path inside the repository, `/`-separated, for a file or folder. Exactly one of the two. |
| `part` | `"signature"` or `"body"` for a type or function, `"surface"` for a file or namespace, `"path"` for a file or folder held by its path alone. |
| `hash` | `sha256:` and the hex of the part's normalised tokens. Absent for `"path"`, required otherwise. |

The part's commit is the record's `commit`.

A symbol is SCIP's symbol grammar without its scheme and with the package version written `.`:
`<manager> <package> . <descriptors>`, such as `cargo example . header/Header#read().`.

### `[author]`

- `kind = "agent"`, with `model` and `session` each written only where the harness passed it.
- `kind = "person"`, with no other key. A person is never named in a record: git says who added it
  and when.

### `[rule]`

- `text`: the rule, one line of at most 300 characters.
- `held_by`: `"nothing"`, `"test"` with `test` naming the test, at most 300 characters, or
  `"proof"` with `proof` the path of its report inside the repository.

## The body

The body is why the decision was made, in markdown, at most 8 KiB. An empty body, or one of nothing
but blank lines, means the decider gave no reason. The writer ends the body with a line break, and
the reader takes one line break off its end.

## Tables of one's own

A table under `[x.<namespace>]` holds keys of one's own, each a label — a lowercase ASCII letter,
then lowercase letters, digits, `-`, `_` and `.`, at most 64 bytes — and each value what a fact
holds: a string of at most 4 KiB that is not blank, a whole number that fits in 64 bits, `true` or
`false`, or a list of at most 64 of them. A namespace is a label too, quoted where it holds a `.`:
`[x."my.team"]`. A table inside one, a fractional number or a date-time is refused.

## One form

The same decision is written as the same bytes, and so under the same name, on every machine:

- The keys come in the order of the example above: `logos`, `kind`, `at`, `commit`, `what`,
  `turned_down` where any option was turned down, `supersedes` where the record replaces one, then
  `[about]`, `[author]`, `[rule]` where a rule was set, and the `[x.<namespace>]` tables in the
  order of their names, each one's keys in theirs. A table is set off by a blank line.
- A string is a TOML basic string, with `"` and `\` escaped, a line break as `\n`, a tab as `\t`,
  and every other character as it is.
- `at` is written to the millisecond, `2026-12-19T14:02:00.123Z`; the reader takes a time to the
  second as well, and refuses one finer than a millisecond or with another offset than `Z`.
- Every part is held at the record's commit; a part held at another cannot be written.

## Where records live

- `.logos/records/` in the repository holds the shared ones, committed with the code: a record
  there is as public as the repository. `logos init` lays the directory out with a README and a
  `.gitattributes` marking `*.md` as `-text`, so that no checkout rewrites a record's line endings
  and with them the hash it is named by. Two branches that each add records merge with no
  conflict, since no file is ever changed and two records of the same bytes are one file.
- `logos decide --private` keeps a record on this machine alone, under the data directory —
  `LOGOS_DATA_DIR`, else `$XDG_DATA_HOME/logos`, else `~/Library/Application Support/logos` on
  macOS and `~/.local/share/logos` elsewhere — in `private/<SHA-256 of the repository's root
  path>/records/`, readable by its owner alone. A data directory inside the repository is refused.
- A record is added and never written over: it is staged under a name nobody can guess, flushed,
  and linked under its own name, each directory on the way opened without following a link, so a
  link a clone planted is refused rather than written through.
- A record another `supersedes` is not listed by `logos decisions`, which counts it as hidden.
  What a record's words say of its author, its freshness or its confirmation gains it nothing: the
  author is the `[author]` table alone, which `logos decide` writes as a person, model and session
  unknown.

## Reading a record

A record is read as bytes that could have come from anyone: a file larger than 32 KiB is refused
before anything in it is parsed, one that is not UTF-8 is refused, and one whose name is not the
SHA-256 of its bytes is refused, so that a record changed in place is never read as the one that
was written.

## Reading a record Logos does not know

- A `kind` the reader does not know is kept and listed as unknown, not refused.
- A table under `[x.<namespace>]`, where the namespace is a label of one's own and not `logos`, is
  kept as written and read back unchanged. Logos does not interpret it or sum it.
- Any other key the reader does not know, in a record whose `logos` it reads, is refused: a new key
  comes with a new version, so a record is never read with part of it silently dropped.
- A `logos` version newer than the reader's is listed as unreadable by this version, not refused
  as broken.
