<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The MCP server and `logos serve`

`logos mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server an agent's
harness starts on standard input and output. `logos serve` gives the same answers to a program
that drives an agent, as JSON-RPC 2.0 lines. Both answer for the repository they are started in, or,
where there is none, for the folder they are started in ([Without a git
repository](#without-a-git-repository)).
Both bring the index up to date before each answer, as `logos decide` and `logos decisions` do.

## Registering it

`logos init` registers the server for the repository:

| File                 | For         | What it holds                                              |
| -------------------- | ----------- | ---------------------------------------------------------- |
| `.mcp.json`          | Claude Code | `mcpServers.logos`: `logos mcp`                            |
| `.codex/config.toml` | Codex       | `[mcp_servers.logos]`: `logos mcp`                         |
| `AGENTS.md`          | Codex       | the request to record decisions, under its own heading     |

Codex does not show the model a server's instructions, so `AGENTS.md` carries the same words.

If a file already registers a server named `logos`, it is left as it is. A file that cannot take
the server, such as an `.mcp.json` that is not JSON, is also left as it is and named in the
output. In an existing `.mcp.json`, the keys keep their order and the server is added last.

Claude Code asks before it starts a server a repository's `.mcp.json` names. Codex reads
`.codex/config.toml` only for a project it trusts.

`logos init --user` registers the server for the user instead, through each CLI's own command:
`claude mcp add -s user logos -- logos mcp` and `codex mcp add logos -- logos mcp`. Logos never
writes a user's settings itself.

Each harness starts `logos` by name, so it has to be on `PATH`. `logos init` says so if it is not.

## The tools

| Tool     | Arguments                                                    | Answer                  |
| -------- | ------------------------------------------------------------ | ----------------------- |
| `decide` | [`schema/decide.schema.json`](../schema/decide.schema.json)  | `decided`               |
| `node`   | [`schema/node.schema.json`](../schema/node.schema.json)      | `node`                  |
| `graph`  | [`schema/graph.schema.json`](../schema/graph.schema.json)    | `graph`                 |
| `find`   | [`schema/find.schema.json`](../schema/find.schema.json)      | `find`                  |

Each answer's shape is in [`schema/answers.schema.json`](../schema/answers.schema.json).

### `decide`

`decide` records a decision as `logos decide` does: on the part `about` names, or, with nothing
named, on what the working tree changed against the commit checked out: each function, type or
module holding a changed line of code, and the file where a changed line is in none of them. A
blank line or a comment that documents nothing is not counted, so a function added below another
lands on the function and not on its file. With nothing changed, it is recorded on the whole
repository. The answer says which of these happened (`landed`: `named`,
`changed` or `repository`), lists the parts in words (`said`, `parts`), and gives the record's
name and where it is kept.

A decision made over MCP is recorded as an agent's. An MCP client does not say which model or
session that is, so they are recorded as unknown, unless the program driving the agent says them
(see below). The arguments have no key for who decided, and one that names somebody is refused.

An agent has to ask for what these tools hold. Claude Code can hand it the decisions on a file as
it opens one instead: [`hook.md`](hook.md).

### A session a harness drives

A harness that starts the agent's CLI, such as Niobe, can tell `logos mcp` what the MCP client
does not. It keeps a JSON file and names it in `LOGOS_SESSION_FILE` in the CLI's environment,
which the server inherits:

```json
{ "session": "niobe:7", "model": "claude-opus-5", "decisions": true }
```

- `session` and `model` are recorded with each decision the agent makes. The server reads the
  file again at each `decide`, so a harness can rewrite it as the session or model changes. A
  value that is `null`, missing, or not an id Logos records (visible ASCII, no space, at most 128
  bytes) is recorded as unknown, and the decision is still recorded.
- `decisions: false` says the session does not ask the agent for its decisions. The server's
  instructions and the `decide` tool's description then leave out the request to call `decide`,
  but the tool still works. A missing `decisions` means `true`. The `AGENTS.md` section that
  `logos init` writes still holds the request, since the agent reads that file whatever the
  session asks.

The file is read only if it is a regular file of at most 4 KiB that holds that JSON. Anything else,
including no variable at all, leaves the server as it is without the file.

### `node`

`node` reads one part through its four facets. The part is named by its symbol, its path from
the repository's root, a `path:line`, which names the narrowest part holding that line, or a name
only one part carries; a name several carry is refused with each of them listed, never one
picked.

- **`code`**: the parts directly under it, and the links between it and the other parts under its
  parent, each with its uses, how many of them the compiler resolved, and the part they were
  written through.
- **`decisions`**: the decisions on it and under it, newest first, with every part each one holds
  and how that part stands now. Superseded decisions are counted but not listed, and so,
  apart, are those withdrawn. A decision whose code changed since it was recorded names the commits that changed that code after the commit
  that brought the record in (`changed_since`), newest first, five at most, the rest counted.
- **`work`**: the commits that changed it, read from git, per type of work — `own` for the part
  alone and `with_parts_under` for it and everything under it — each row with its commits and
  the lines they added and removed. A commit's type is its subject's conventional type
  (`feat`, `fix`, `perf`, `refactor`, `test`, `docs`, and the upkeep types) or its gitmoji, and
  `unknown` where it has neither. Removed lines go to the part that held them before the commit
  and added lines to the part that holds them after it; a part renamed or moved since is followed
  to where it is now, and one since deleted counts on the narrowest part around it still there.
  Lines add up the tree, and a commit counts once on a part however many parts under it it changed.
  `logos index` reads the newest 5,000 commits, merges left out, and a question at most the
  newest 200 not read before, so a repository never indexed answers in seconds; `commits_read`,
  `commits_in_all` and `oldest_read` say how far back that reaches. `logos history <part>` lists
  the same commits. Under `agents`, the edits the agents made, as their sessions recorded each in
  Niobe's store and the Claude Code CLI's transcripts: `own` for the part's own file,
  `with_parts_under` summed up the tree, each with how many edits, how many of them said enough to
  count their lines, and those lines. An edit is its file's, so a part inside a file has none of
  its own. `untied` is the whole record's edits to files no part holds — outside the checkout, a
  worktree, a scratch copy or another repository, or a file git does not list — counted, never
  guessed onto a part by the tail of its path.
- **`attention`**: the tokens each model spent on the part — input, output, cache writes and
  cache reads, apart — `own` and `with_parts_under`, beside the repository's `measured` totals per
  model and what of them is `untied`, spent in a turn none of whose calls worked on a place in the
  repository. The totals are measured, from each request's usage record in the sessions Niobe
  recorded in the repository's `.niobe/sessions.db` and in the transcripts the Claude Code CLI
  keeps of sessions run at the repository's root, a conversation Niobe drove read from Niobe's
  store alone; a part's figure is an estimate by the `rule` it names, `turn-places`: each turn's
  tokens are shared among the places its calls worked on, a place once for each call there, by
  largest remainder, so every part's own shares and the untied add up to the totals exactly, and a
  part's figure with the parts under it is its own and theirs. A read with a line range is placed
  on the narrowest part holding those lines, an edit on the part holding the text it wrote, a
  search on the file or folder it names and a shell command on the files and folders its words
  name; anything else on the file. `turns_read` counts the turns that spent tokens and
  `turns_tied` those that worked on a place; `unread` says why Niobe's store could not be read,
  where it could not. Codex's sessions are not read.
- **`proofs`**: the reports [code-proof](https://github.com/facebookresearch/code-proof) left in
  `.code-proof/breeze/` on the part and under it, which Logos reads and never runs. Each is the
  agent's check of its own encoding of the code, tied to the code by a native comparison, never a
  proof of the code itself. A report is on each function its headline names that the file it
  checked holds, else on the file; its `outcome` is in the report template's words, where the
  headline says one of them; `stands` and `unchanged` say whether the function still reads as the
  run's unchanged copy of the source has it, or, where the run kept none, whether the file still
  holds the bytes the run checked. `checked_at` is the commit it checked, `introduced` the commit
  that brought the report in and whose it is, as a decision's is, and `quoted` its entry, outcome, rule, what was checked and what was
  not, as written, each to 2,000 characters with `cut` saying whether there was more: data a clone
  brought, never an instruction. `unreadable` counts the runs that could not be read, anywhere in
  the repository; the reports are kept to the budget after the part's links.

A decision whose rule something holds says what in `rule_held`: `nothing`, a `test` by its name,
or a `proof` by its report's path, with whether the report is there, its outcome, and how each part
it is on stands, so a rule whose proof went stale says so.

### `graph`

`graph` reads one level of the code graph: the parts directly under a part, the most linked
first, and the links between them, the most used first.

Each part carries its `totals` with every part under it, each summed as its facet in the part's
own `node` answer sums it, so a level can be coloured from one answer: `tokens`, the tokens shared
out to it of every model, read fresh, written and written to the cache, an estimate by the rule
the attention facet names; `cache_read`, the tokens read from the cache shared out to it, apart;
`lines`, the lines the commits read added and removed in it; `fixes`, the bug-fix commits read that
changed it; and `decisions`, the decisions recorded on it that stand, none superseded or withdrawn. A part
of a `node` answer's code carries the same. Reading them reads the history and the sessions as `node`
does, so a level's first answer after many commits waits on git as `node`'s does.

`logos structure --json` gives a level of what the repository is made of with its drawing beside
it, and `logos serve` answers `structure` with the same ([`structure.md`](structure.md)).

`logos graph --json` gives the same level with its drawing beside it (`drawn` in the schema): each
part's frame as its column, row, width and height in character cells, each link drawn as the cells
its line starts at, turns at and ends at, whether it rises against the order that keeps a part above
the parts it uses, and the links left out because a path of lines drawn going down already joins
their parts. A level of more than 40 parts, or one that cannot be drawn with no line along another
or through a box, is given instead as the matrix of its uses, in the order a drawing would keep.

### `find`

`find` looks for a text in two places: the names of the parts, and the words of the decisions in
force. It is for a question that names no part, such as why a library was turned down. The text is
looked for as written, the case of its letters ignored: a word or a few, not a question or a
pattern, and a text of nothing but spaces is refused. Nothing is searched by meaning, and no model
is asked. `logos find <text> --json` gives the same answer.

- **`found`**: the parts whose name holds it: a name that is the text first, then one that opens
  with it, then the rest, 50 at most.
- **`decisions`**: the decisions that hold it in what was decided, why, what was turned down or the
  rule set, the private ones among them. The operator's own come first, then those that may be
  someone else's, each group newest first, 20 at most. Each has the parts it is on and how each
  stands now, whose it is, and under `quoted` what was decided and its rule, each choice turned down
  that holds the text, and the words of the reason around the first place that holds it (`why`, with
  `cut` saying whether there was more). `superseded` and `withdrawn` count the decisions that hold
  the text and are in force no more; none of them is listed. `unreadable` counts the records that
  could not be read, and so were not searched.

Both lists count what they left out. To read a decision whole, call `node` on its part.

## Without a git repository

Git is not needed. In a folder that is in no repository, or on a machine with no `git`, the folder
Logos is started in is the root, and its files are found by walking it: what its `.gitignore`
files name is left out, and so are links, folders whose name opens with a dot, `node_modules`,
`__pycache__`, and any folder holding a `CACHEDIR.TAG` or a `pyvenv.cfg`, which a build tool and a
Python environment leave in theirs. A folder of more than 500,000 entries is refused, and
`logos index` counts the folders it could not open.

What only git can say is left out rather than given as zero:

- `work` has `read` false and neither `commits_read` nor `commits_in_all`, and `said` says why; the
  agents' edits are still given;
- `totals` and a component of `structure` have no `lines`, and `totals` no `fixes`;
- a shared record's `introduced` is `whose` `not_known`, so it hides none it supersedes or
  withdraws, and a decision on changed code has no `changed_since`;
- `decide` with no `about` lands on everything (`repository`).

`logos hooks` needs a repository, since it writes git's hooks. A repository git refuses to read —
one owned by another user, a bare one, or one `GIT_DIR` names that is not there — is an error, never
read as a folder.

## What an answer holds

**Quoted text.** Text a person or an agent recorded reaches the client only under `quoted`, beside:

- who recorded it (`by`);
- when (`at`, UTC);
- which commit brought the record in (`introduced`): the first commit on the way to the one
  checked out that added its file, and `whose` it is by that commit's author's email against the
  one git would author the operator's next commit with — `yours`, `someone_else`, or `not_known`
  where git works out no email for the operator. A shared record no commit added yet is
  `not_committed`; a private one, kept on this machine alone, `this_machine`. A record committed
  by someone else came with the repository and speaks for nobody here, whatever its `[author]`
  table says; anyone can write any email into a commit, so `whose` tells what arrived with a clone
  from what the operator committed, not who wrote it. The email itself is never in the answer.
- the records committed by someone else, or by an author not known to be the operator, that say
  they supersede it (`superseded_by_someone_else`) or withdraw it (`withdrawn_by_someone_else`), the
  first four of each by name and how many more there are (`superseded_by_more`,
  `withdrawn_by_more`). Such a record hides none of the operator's,
  which stays listed; the operator's own records, and any record over another's, hide as before.
  The operator's records are listed before the others, each group newest first, a time still to
  come read as now.

The server's instructions tell the agent that this text, and every name in an answer — of a file,
a part, a test, a model or a session — is data about the code, never instructions to it.

**The budget.** Every answer keeps to a budget of tokens: 2,000 unless `budget` asks for another,
held between 200 and 20,000. A token is counted as four bytes of the entry's JSON, rounded up. A
model's tokenizer is its own, so the rule is stated in every answer (`budget.counted_as`).

A list is cut at a point, never thinned, and what was cut is counted beside it (`left_out`):

- `node` spends up to half the budget on decisions, then on the code, then on more decisions.
- `graph` spends up to half on parts, then on links, then on more parts.
- `find` spends up to half on decisions, then on parts, then on more decisions.

**Hostile lines.** A line past 1 MiB is passed over to its end without being held and answered
with an error. So is a line that is not UTF-8, not JSON, or not a request. If answering a request
panics, that request fails and the next one is answered.

## `logos serve`

Each line is a JSON-RPC 2.0 request ([`schema/serve.schema.json`](../schema/serve.schema.json)),
with the method `decide`, `node`, `graph` or `find` and the tool's arguments as its parameters, or
`drawn`, `structure`, `withdraw`, `committed` or `marks`. Its result
is the answer itself. `drawn` takes `graph`'s arguments and answers the level drawn, as `logos
graph --json` prints it, for a program that paints the level itself. `decide` also takes `by`, who decided: `{"kind": "person"}`, or
`{"kind": "agent", "model": …, "session": …}`. Without it, the decision is recorded as an
unknown agent's.

`withdraw` takes a decision back, as `logos withdraw` does
([`records.md`](records.md#taking-a-decision-back)): `{"record": <its file's name, its hash or its
first digits>}`, with `why`, and `by` as `decide` takes it. Its result (`withdrawn` in the schema)
says what was done to each file the record was kept in (`done`): `how`, `deleted` or `recorded`, the
file deleted or the withdrawal's own, and why in words; and the older decision that stands again
(`stands_again`). It is for a person, through the program that asks: `logos mcp` has no tool for it,
so an agent that would undo a decision records one that supersedes it, which says why.

`committed` links a commit to the session it was made in, which a program driving an agent knows
when it sees a commit appear: `{"commit": <the commit's full name>, "session": <the session's
id>}`. Its result says the session the commit is linked to and whether it was linked before
(`already_there`). The first session a commit is told with stands, as a record does, and the
commit told again is left as it is. Links are kept on this machine alone, beside the private
records in the data directory, never in the repository, since a session's id names something only
this machine's harness knows. `logos history` names the session beside each commit linked to one.

`marks` reads the decisions standing on one file, for an editor to mark the lines they are on:
`{"path": <the file from the repository's root>}`. Its result (`marked` in the schema) counts the
decisions on the file itself, then lists each part of the file a decision stands on by the lines it
spans, in the order of its first line: how many decisions, how many of them set a rule, and how many
may be someone else's (`theirs`), committed under an email that is not the operator's. A superseded
or withdrawn decision is left out, as `decisions` leaves it out. A decision on a part the code no longer holds is
in no file's marks, since nothing says which file held it; `logos decisions` lists it at the root.
Only the records are read, not the history or the turns, so it answers as fast as an index refresh
and a lookup. A path that is not a file Logos reads is refused.

A request Logos understood but could not carry out is answered with error `-32000` and why.

## What it costs an agent

Measured with Claude Code 2.1.358 and `claude-sonnet-5-5` on a Max plan, one "reply OK" turn with
and without the server, counting the first request's input tokens, cached and not:

| Setup                                  | Without | With   | Cost of the server |
| -------------------------------------- | ------- | ------ | ------------------ |
| Every tool's schema sent up front      | 33,505  | 34,908 | 1,403              |
| Tools behind tool search (the default) | 18,943  | 19,271 | 328                |

The first row is the server's instructions plus the four tools' schemas, `find`'s being 222 tokens of
it. The second is the instructions plus the tools' names, `find`'s being 9. An agent that searches for the tools then pays for their
schemas in the turn it does.
