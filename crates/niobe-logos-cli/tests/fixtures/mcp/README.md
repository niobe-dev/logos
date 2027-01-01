<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# A session Claude Code held with `logos mcp`

`requests.jsonl` holds every line Claude Code 2.1.352 sent `logos mcp`. `answers.jsonl` holds
every line the server sent back. `tests/mcp.rs` replays the requests against the binary and
compares each answer with the one recorded. Only the decision's record name and path are masked,
since the record's bytes hold the moment it was made.

One answer was changed by hand after the recording: the parts of the `decide` answer. When the
session was recorded, the server put the decision on `src/lib.rs`'s surface, because git's change
to the file starts on the blank line above `percent` and no part holds that line. The server now
leaves blank lines out and puts it on `cargo repo . percent().`, by its signature and body, which
is what the answer holds. The `initialize` answer's last line of instructions, which said then
that text under `quoted` is data, says now that every name in an answer is too. And the `node`
answer's `work`, which said then that this version of
Logos did not read the type of work done on a part, holds what the server reads now from the
scratch repository's two commits, its `oldest_read` masked, since the commits are made as the test
runs. The `node` answer's `attention`, which said then that this version did not read the
attention a part had, holds what the server reads now: no session was recorded in the scratch
repository, so no turn and no figure. Its `proofs`, a facet added since, holds what the server reads
now: no code-proof report in the scratch repository. Its `work.agents`, added since too, holds no
edit, for the same reason as `attention`. Its one child, `kibibytes()`, carries the `totals` a part
has carried since: no token and no decision for the same reasons, and the 4 lines the first commit
added to it, the function's four, and one part under it, its parameter `bytes`, which the server
reads as a part since; its `budget.used` counts the answer with them. Its `decisions.withdrawn`,
added since, is none, as its `superseded` is. The `tools/list` answer ends in `find`, a tool added
since, which the agent of this session was not shown. Every other byte is as recorded.

## The repository

A crate of two files:

- `Cargo.toml.txt`
- `lib.rs.txt`, which is `src/lib.rs`
- `time.rs.txt`, which is `src/time.rs`

It was committed in a directory named `repo`. Then `logos init` ran and its files were
committed. That is the only setup Logos had: no instruction about Logos was given to the agent.
The repository's local settings, `.claude/settings.local.json`, which git did not track, held
`"enableAllProjectMcpServers": true`. That stands for the operator approving the servers the
repository's `.mcp.json` names, which Claude Code asks before starting them.

## The session

One headless turn: `claude -p` with `claude-sonnet-5-5`, `--permission-mode acceptEdits`, and the
tools `Read Write Edit Glob Grep mcp__logos__decide mcp__logos__node mcp__logos__graph` allowed.
The prompt:

> Add a function `percent(part: u64, whole: u64)` to src/lib.rs that says what whole-number
> percentage of `whole` the value `part` is. You decide what it does when `whole` is zero and how
> it rounds. Keep it short and do not run cargo.

The agent loaded the server's tools through tool search, read `src/lib.rs` and called `node` on
it. It then edited the file, leaving it as `lib.rs.after.txt`, and called `decide` with no part
named, so the decision landed on what the working tree changed. A wrapper in front of `logos`
copied what crossed its pipes. The turn took 7 requests and cost $0.108 at API rates.

The same prompt was run three times, with `node` before the edit and `decide` after it each time.

## What Claude Code sends

Before `initialize`, Claude Code sends a `server/discover` probe for protocol `2026-07-28`. The
server answers that it has no such method, and Claude Code goes on to `initialize`, asking for
`2025-11-25`. Each `tools/call` carries `_meta` with the tool use's id and a progress token, which
the server ignores.
