<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Records

A record is one file holding one thing Logos keeps that no analysis of the code can derive again:
a decision, or the withdrawal of one. It is a TOML header between two `+++` lines, then a markdown
body. This page is the format; `niobe-logos-core`'s `decision.rs`, `withdrawal.rs` and `anchor.rs`
are the values it holds and the bounds they are checked against, and `niobe-logos-records` writes and reads it.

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
part = "item"
signature = "sha256:<64 lowercase hex digits>"
body = "sha256:<64 lowercase hex digits>"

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
  never changed in place: a decision changed is a new record that `supersedes` the old one, and a
  decision taken back is one a [withdrawal](#a-withdrawal) names.
- The first line is `+++`, and the header ends at the next line that is `+++`. Everything after
  that line is the body.

## The header

| Key | Holds | Bound |
| --- | --- | --- |
| `logos` | The format's version: `1`. | Required. |
| `kind` | What the record is: `"decision"`, whose keys these are, or `"withdrawal"`, [below](#a-withdrawal). | Required. |
| `at` | When, as a TOML date-time in UTC, ending `Z`. | Required. |
| `commit` | The commit checked out, 40 or 64 lowercase hex digits. | Absent in a repository with no commit yet and in a folder that is in no git repository. |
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
- `"root"`: nothing was named and nothing was changed, or there is no git repository to say what
  changed, so everything under the root. No other key.

A part is written with these keys:

| Key | Holds |
| --- | --- |
| `symbol` or `path` | The node: a symbol in Logos's form for a namespace, a type or a function, or a path inside the repository, `/`-separated, for a file or folder. Exactly one of the two. |
| `part` | `"item"` for a type or function, `"surface"` for a file or namespace, `"path"` for a file or folder held by its path alone. |
| `signature` | For `"item"`: `sha256:` and the hex of its signature's normalised tokens — its attributes, however far above it, and the item without its own name and its body. Required. |
| `body` | For `"item"`: the same of its body's tokens. Absent where it has none, as a unit struct or a trait's method declaration has none. |
| `hash` | For `"surface"`: the same of the public surface's tokens — each public item's attributes and signature, a function's body left out and a type whole, each impl block with a public method, or of a trait, by what it implements for which type and those methods' signatures, and each public module by its own surface. Required. |

A token is normalised by leaving out comments and spacing, and a comma directly before `}` or `]`,
which a formatter adds or takes away; a comma before `)` is kept, since `(x,)` is a tuple. A key
another kind of part has is refused.

The part's commit is the record's `commit`, and it has none where the record has none.

A symbol is SCIP's symbol grammar without its scheme and with the package version written `.`:
`<manager> <package> . <descriptors>`, such as `cargo example . header/Header#read().`.

### `[author]`

- `kind = "agent"`, with `model` and `session` each written only where the harness passed it.
- `kind = "person"`, with no other key. A person is never named in a record: git says who added it
  and when.

### `[rule]`

- `text`: the rule, one line of at most 300 characters.
- `held_by`: `"nothing"`, `"test"` with `test` naming the test, at most 300 characters, or
  `"proof"` with `proof` the path of its report inside the repository: a code-proof run's
  `REPORT.md`, or the run's folder, which a reader takes for the report in it.

## The body

The body is why the decision was made, in markdown, at most 8 KiB. An empty body, or one of nothing
but blank lines, means the decider gave no reason. The writer ends the body with a line break, and
the reader takes one line break off its end.

## A withdrawal

A decision taken back with nothing decided in its place is another record, which names it:

```toml
+++
logos = 1
kind = "withdrawal"
at = 2026-12-31T20:14:00.000Z
commit = "<40 or 64 lowercase hex digits>"
withdraws = "sha256:<64 lowercase hex digits>"

[author]
kind = "person"
+++
Why it was taken back, in markdown.
```

`withdraws` is the decision's record, `sha256:` and its file's hex name, and is required. `at`,
`commit`, `[author]` and the body are a decision's, by the same bounds. Any other key is refused, an
`[x.<namespace>]` table among them. A withdrawal is about no part of its own, and is never listed or
counted as a decision. A version of Logos from before withdrawals keeps one as a record of a kind it
does not know, and goes on listing the decision.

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
- Every part is held at the record's commit, or at none where it has none; a part held at another
  cannot be written.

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
- A record another `supersedes` is not listed by `logos decisions`, which counts it as hidden —
  but a record committed by someone else, by its commit's author's email against the operator's,
  hides none of the operator's: the operator's stays listed, saying which record claims to
  supersede it. A record a withdrawal names is hidden by the same rule and counted apart, as
  withdrawn. A decision that is itself withdrawn supersedes nothing, so the one it had replaced
  stands again — unless the withdrawn one was itself replaced: the last decision of that chain, where
  it still stands, stands for every one before it, however many replaced each other. Each listed record says who added it — `added by you in <commit>`, `added by
  someone else, <email>, in <commit>`, `not committed yet`, or private — and the operator's are
  listed before the others. In a folder that is in no git repository nothing says who added a
  shared record, so each is read as one that may be someone else's and hides none: the one it
  supersedes stays listed, saying so. A private record, which is the operator's, still hides one.
  What a record's words say of its author, its freshness or its confirmation gains it nothing: the
  author is the `[author]` table alone, which `logos decide` writes as a person, model and session
  unknown.

## Taking a decision back

`logos withdraw <record>` takes back a decision that stands, by the digits `logos decisions` shows,
its hash or its file's name. What it does turns on whether anyone else may already hold the record:

- **In no commit**: its file is deleted, and nothing is left of it. So is a private record's, and
  any record's in a folder that is in no git repository, where nothing says it was ever handed on.
- **Committed**: its file stays as it is, byte for byte, and a withdrawal is recorded beside it, to
  be committed with the code. Two branches that each withdraw one decision merge with no conflict.
- **Staged for a commit, or brought by a merge not yet concluded**: as a committed one, since the
  next commit would hold the record whatever became of its file.

It says which it did, where, and which older decision stands again. It refuses, writing nothing, a
record that is not there, one that is a link, one already withdrawn, and one already superseded,
naming the record that superseded it. A withdrawal is not itself withdrawn: the decision is recorded
anew. `logos history` shows a decision withdrawn among the commits, by when it was and with why.

## How a record's part reads now

A record is never rewritten to follow the code; each time it is read, `logos decisions` says how
each part it holds stands against the code as the index reads it then, uncommitted edits among it:

- **as it was** where the node is there and every hash matches;
- **its signature changed since** or **its body changed since** where the node is there and a hash
  differs, the signature first; **its surface changed since** for a file or namespace;
- **moved, unchanged, to** a node where the node is gone and the same hashes stand at exactly one
  other, as a function renamed or moved to another file with nothing else changed does;
- **gone; the same code stands at N parts** where they stand at several, so which it became is not
  guessed;
- **gone** where they stand nowhere;
- **not read now, so not compared** where the node is there but read as a part of another kind, as
  a file the index no longer reads is.

A folder, or a file the index does not read, is held by its path and is as it was while something
is there. What is compared is the part's own tokens: a change around it — an impl block's bounds,
an import that makes a name it uses mean another — is not a change to it. A record whose part
moved is counted where the part stands now.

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
