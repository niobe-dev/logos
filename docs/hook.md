<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Decisions handed to the agent

`logos mcp` gives an agent tools to ask with, and an agent often does not ask. `logos hook` tells
it unasked: as Claude Code's agent opens a file, it is handed the decisions recorded on that file,
on its parts, and on the folders holding it, beside the file itself.

```sh
logos hooks install --agent   # in the repository
logos hooks remove --agent    # takes them out
```

It is off until you install it. The hooks are written into `.claude/settings.local.json`, beside
whatever that file holds. They name the `logos` on this machine, so keep the file out of commits.

## When the agent is told

| The agent's call | When the text reaches the model |
| --- | --- |
| `Read`, `Grep` on one file, or a shell command naming a file | with the result, so before it writes an edit |
| `Edit`, `Write` or a shell command that changes the file | with the result, so after the edit is made |

Most edits follow a read, so most are made with the decision already in hand. An edit of a file
nobody opened first is not held back: the agent hears of the decision right after it.

A shell command is not run or understood to find the files it opens: every word of it that is a
file counts, and so does a file's name alone where only one file with a decision ends with it. A
file named by a glob, a variable or `~/`, or whose path holds a space, is missed, and told of at
the next call that names it plainly. Of a command naming more than 16 files the first 16 count,
and of one naming files of two repositories, the first's.

Each decision is told once a session (calls made at the same moment on a busy machine may repeat
one), and once to each sub-agent, whose context is its own. After a compaction or `/clear` they are
told again. One that replaces it is another decision, and is told; one whose code alone changed is
not told a second time. Code with no decision on it adds no text at all.

## What it is told

A few sentences of Logos' own, then the records as JSON:

```json
{"decisions":[{"record":"3f0c9a1b2d4e","on":["cargo notes . header/impl#[Header]read()."],
  "whose":"user","code":"changed_since",
  "quoted":{"what":"Count from one.","rule":"A size is never zero.","held_by":"the test sizes_hold"}}],
 "left_out":0}
```

- `quoted` is what a person or an agent wrote, cut to 600 bytes each. It is data, and the text
  says so.
- `whose` is `user` (committed under your email, which anyone can write into a commit, or kept on
  this machine alone), `recorded_here` (in this checkout, brought by no commit), `someone_else` or
  `not_known`. Your own come first.
- `code` is how the part reads now against how it read when it was decided: `as_decided`;
  `changed_since`; `not_found` where nothing carries its name any more, told with the file it was
  last known in; or `not_compared` where that was not checked — the files the call opens that
  changed come to more than 32 KiB, one is over 1 MiB or in a language you added, or it is a file
  Logos reads no parts of, such as a README.
- `left_out` counts the decisions that did not fit in 6,000 bytes. The next call that opens the
  file tells more of them, and of someone else's no more than 32 in all to one session.

A decision another supersedes, or one withdrawn, is never told. A record that supersedes or
withdraws one stops it being told as soon as it is there, whoever wrote it; whether someone else's
may is weighed as the decisions are next prepared.

A clone can bring any number of records. The newest 2,000 of other people's are prepared beside
all of yours, and where there are more the text says how many were not. Where more than 64 records
arrive after the decisions were prepared, or one that a newer Logos wrote, no decision is told
until the next prompt: the agent is told once that there are some on the code, and how to list
them. A part that was gone before its decision was first prepared here may have no file it is known
to have been in, and is then not told: `logos decisions` lists it.

## What it costs

- **Time.** A call waits under 30 ms, with two thousand decisions recorded and every file it opens
  changed since; `hook_budget.rs` measures it. The decisions are prepared behind the agent's work,
  at the session's start and at each prompt. The first time in a repository Logos has not indexed
  takes seconds — three in one of 300,000 lines — and a file opened before it is done is told of at
  the next call that opens it. `logos hooks install --agent` prepares them at once.
- **Tokens.** About 200 for Logos' own words, each time there is something to tell, and the
  records themselves.
- **Nothing else.** It never refuses or allows a call. Where `logos` is gone or fails, or has not
  answered in five seconds, the agent goes on without it.

What is prepared is kept in the cache (`LOGOS_CACHE_DIR`), readable by you alone, and removing it
loses only which file a part no longer in the code was last seen in. A record that arrives while
the agent works, as a pull brings one, is told from the next prompt on, and so are the decisions on
a file renamed since under its new name.

Whether an agent that is told then keeps to the decision is not something this shows.
