<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# A repository's history, counted by hand

`tests/history.rs` builds this repository in a scratch directory named `repo`, so the package is
`repo`, commit by commit, each made by `A` on the day given, and checks what Logos reads of it
against the counts below. Every count here was worked out from the files and changes as the test
writes them, not from Logos.

## The commits

| # | Day        | Subject                                    | Type        | What it changed                                                    |
| - | ---------- | ------------------------------------------ | ----------- | ------------------------------------------------------------------ |
| 1 | 2026-01-01 | `feat: add the units`                      | feature     | adds `Cargo.toml` (2 lines), `src/lib.rs` (8) and `src/time.rs` (11) |
| 2 | 2026-01-02 | `fix(time): divide minutes as Euclid does` | bug fix     | `src/time.rs`: one line of `minutes` replaced, +1 −1                |
| 3 | 2026-01-03 | `🐛 divide hours as Euclid does`           | bug fix     | `src/time.rs`: one line of `hours` replaced, +1 −1                  |
| 4 | 2026-01-04 | `refactor: name the module clock`          | refactoring | renames `src/time.rs` to `src/clock.rs` unchanged; `src/lib.rs`'s `pub mod time;` becomes `pub mod clock;`, +1 −1 |
| 5 | 2026-01-05 | `Move hours beside kibibytes`              | unknown     | moves `hours` with its doc comment and the blank line above it from `src/clock.rs` to the end of `src/lib.rs`: −5 there, +5 here |
| 6 | 2026-01-06 | `docs: record how minutes divide`          | docs        | `logos decide "Minutes divide as Euclid does." --about src/clock.rs:4` and the files it wrote under `.logos/records/`, +17 |
| 7 | an hour after the test runs | `perf: divide minutes by a constant` | performance | `src/clock.rs`: one line of `minutes` replaced, +1 −1 |

Commit 3's type is its emoji's: 🐛 is gitmoji's bug fix. Commit 5 opens with no conventional type
and no emoji, so its type is unknown. Commit 6 is made before commit 7 and dated before it, and the
decision is recorded as the test runs, so `logos history` lists the decision between commits 7
and 6.

In each commit `git log --numstat -M` counts the same lines added and removed in all, which the
test checks commit by commit: 21/0, 1/1, 1/1, 1/1, 5/5, 17/0, 1/1.

## Where the lines are

At commit 1, `src/time.rs` is: the module's doc comment (line 1), a blank line (2), `minutes` with
its doc comment (3–6), a blank line (7) and `hours` with its doc comment (8–11). `src/lib.rs` is
its doc comment (1), a blank line (2), `pub mod time;` (3), a blank line (4) and `kibibytes` with
its doc comment (5–8); a `mod` declaration is not a part of its own, so its line is the file's.
`Cargo.toml` is not Rust and is in no part under the root, so its lines are the root's own.

A line goes to the narrowest part holding it: removed lines to what held them before the commit,
added lines to what holds them after it. A part renamed or moved is followed to where it is now:
`time.rs`'s `minutes` is `clock.rs`'s, and `hours`, moved by commit 5, is `src/lib.rs`'s, its
history from `src/time.rs` and `src/clock.rs` with it. Commit 5's lines on `hours` are 4 added and
4 removed; its blank line taken out stays with `src/clock.rs`, and the one put in goes to
`src/lib.rs`.

A commit counts once on a part however many of the parts under it it changed; lines add up.

## The counts

Each row is the type of work, the commits, the lines added and the lines removed. "Own" is what
landed on the part itself, "with the parts under it" adds every part under it.

| Part                            | Own                                              | With the parts under it |
| ------------------------------- | ------------------------------------------------ | ----------------------- |
| the root                        | feature 1 +2 −0; docs 1 +17 −0                   | feature 1 +21 −0; bug fix 2 +2 −2; performance 1 +1 −1; refactoring 1 +1 −1; docs 1 +17 −0; unknown 1 +5 −5 |
| `src`                           | nothing                                          | feature 1 +19 −0; bug fix 2 +2 −2; performance 1 +1 −1; refactoring 1 +1 −1; unknown 1 +5 −5 |
| `src/lib.rs`                    | feature 1 +4 −0; refactoring 1 +1 −1; unknown 1 +1 −0 | feature 1 +12 −0; bug fix 1 +1 −1; refactoring 1 +1 −1; unknown 1 +5 −4 |
| `src/clock.rs`                  | feature 1 +3 −0; refactoring 1 +0 −0; unknown 1 +0 −1 | feature 1 +7 −0; bug fix 1 +1 −1; performance 1 +1 −1; refactoring 1 +0 −0; unknown 1 +0 −1 |
| `cargo repo . hours().`         | feature 1 +4 −0; bug fix 1 +1 −1; unknown 1 +4 −4 | the same                |
| `cargo repo . kibibytes().`     | feature 1 +4 −0                                  | the same                |
| `cargo repo . clock/minutes().` | feature 1 +4 −0; bug fix 1 +1 −1; performance 1 +1 −1 | the same           |

Worked through:

- `src/lib.rs` own: commit 1's lines 1–4 (+4), commit 4's `mod` line (+1 −1), commit 5's blank line
  (+1). With the parts under it, add `kibibytes` (+4) and `hours`: commit 1's 4 lines in
  `src/time.rs`, commit 3 (+1 −1) and commit 5 (+4 −4). Feature 4 + 4 + 4 = 12; unknown 1 + 4 = 5
  added, 4 removed.
- `src/clock.rs` own: commit 1's lines 1, 2 and 7 (+3), commit 4's rename, which changed no line of
  it (+0 −0), and commit 5's blank line (−1). With `minutes`: commit 1 (+4), commit 2 (+1 −1) and
  commit 7 (+1 −1).
- `src`: `src/lib.rs` and `src/clock.rs` together, commits 2 and 3 being two bug-fix commits.
  Feature 12 + 7 = 19; unknown 5 added, 4 + 1 removed.
- The root: `src` and `Cargo.toml`'s 2 lines, and commit 6's 17 lines under `.logos/`, which is in
  no part, so both are the root's own.

## The decision

The decision is recorded on `minutes` as it stands after commit 5 and committed by commit 6. Commit
7 changes `minutes`' body after that, so the decision stands on changed code, and its
`changed_since` names commit 7 alone, with its type, author and subject; nothing is left out.
`logos history src/clock.rs` lists commits 7, 5, 4, 2 and 1 — commit 3 changed `hours`, which is
`src/lib.rs`'s now, and commit 6 changed no Rust file — with the decision between 7 and 5.
