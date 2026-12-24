<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# attention

Two sessions recorded twice over: once by Niobe, in `niobe-sessions.sql`, and once by the
`claude` CLI that Niobe ran, in the transcripts under `claude/`. Both runs were `niobe -p`
against a stand-in Messages API. The stand-in answered each request of a scripted turn with
the call and the usage written below, so every count is one the script chose. `{root}`
stands for the repository's root, which the test lays out from `repo/`. In `repo/`,
`src/shapes.py` is as the turn's edit left it.

- `niobe-sessions.sql` is `sqlite3 .dump` of the `.niobe/sessions.db` the runs wrote.
- The transcripts keep only their `user` and `assistant` records. The rest is the CLI's
  own bookkeeping, mostly its requests' bodies, which hold its system prompt and are read by
  nothing here.

## The turns

Session 1, "Fix the area", on `claude-opus-5-5`. Each row is a request: the call it made,
then its input, output, cache-write and cache-read tokens.

| Call | Input | Output | Cache writes | Cache reads |
| --- | ---: | ---: | ---: | ---: |
| `Read src/shapes.py`, lines 1–2 | 100 | 20 | 1,000 | 0 |
| `Edit src/shapes.py`, its new text on line 5 | 10 | 30 | 0 | 1,100 |
| `Agent` "Count the callers of area" | 6 | 25 | 0 | 1,120 |
| `Bash grep -n area src/report.py` | 5 | 15 | 50 | 1,150 |
| none, the reply | 2 | 40 | 0 | 1,200 |
| **opus** | **123** | **130** | **1,050** | **4,570** |

The sub-agent ran on `claude-haiku-5-5`:

| Call | Input | Output | Cache writes | Cache reads |
| --- | ---: | ---: | ---: | ---: |
| `Grep area` in `src` | 11 | 12 | 13 | 14 |
| none, the reply | 1 | 2 | 3 | 4 |
| **haiku** | **12** | **14** | **16** | **18** |

Session 2, "Say hello": one request on opus, 7 / 9 / 0 / 300, with no call, so it is not
tied to code.

## The places

Turn 1's calls worked on four places, one each:

- `src/shapes.py`: lines 1–2 are its header, and no part holds them.
- `area()`: the edit's new text is on line 5, which is `area()`'s.
- `src/report.py`: the only path the shell command names that git lists.
- `src`: the sub-agent's search.

The `Agent` call names no place. The places come in the order the tree sorts them: the
paths first (`src`, `src/report.py`, `src/shapes.py`), then `area()`. Each count is shared
by largest remainder: each place gets the whole part of its quarter, and the tokens left
over go one each to the places in that order, since every quarter's remainder is the same.

| | `src` | `src/report.py` | `src/shapes.py` | `area()` |
| --- | ---: | ---: | ---: | ---: |
| opus input 123: 30.75 each, 3 left | 31 | 31 | 31 | 30 |
| opus output 130: 32.5 each, 2 left | 33 | 33 | 32 | 32 |
| opus cache writes 1,050: 262.5 each, 2 left | 263 | 263 | 262 | 262 |
| opus cache reads 4,570: 1,142.5 each, 2 left | 1,143 | 1,143 | 1,142 | 1,142 |
| haiku input 12: 3 each | 3 | 3 | 3 | 3 |
| haiku output 14: 3.5 each, 2 left | 4 | 4 | 3 | 3 |
| haiku cache writes 16: 4 each | 4 | 4 | 4 | 4 |
| haiku cache reads 18: 4.5 each, 2 left | 5 | 5 | 4 | 4 |

`src/shapes.py` with the part under it holds its own figures and `area()`'s: opus 61 / 64 /
524 / 2,284 and haiku 6 / 6 / 8 / 8. `src` with everything under it holds the turn's whole
spend. Measured across the repository: opus 130 / 139 / 1,050 / 4,870, of which
7 / 9 / 0 / 300 is not tied to code; haiku 12 / 14 / 16 / 18, all of it tied.

## The edits

The turn's one edit replaced `return width + height` with `return width * height` in
`src/shapes.py`. Niobe's store records it as a `file_change` of 1 line added and 1 removed, and
the CLI's transcript keeps the call's result with a patch of one `-` line and one `+` line, so
either record gives `src/shapes.py` one edit, +1 −1, and `src` and the root the same with the
parts under them. `area()`, the part the edit's text is in, has none of its own: an edit is its
file's. No edit was to a file outside the checkout, so none is untied.
