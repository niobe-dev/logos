<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Logos Engineering Principles

This document is the **binding standard** for every change to Logos. `AGENTS.md` says how to work
and what the code is; this file says what *good* looks like, operationally: every principle has a
*trigger* (when it applies) and a *check* (how you verify it). The skill under `.claude/skills/`
and the reviewers under `.claude/agents/` grade a change against it, by section. Where this file
and a habit disagree, this file wins; where it and `AGENTS.md` §2 disagree, §2 wins.

Much of what it governs is not built yet. A principle binds the change that builds the thing it
speaks of.

---

## 0. Reading guide

- **MUST / NEVER** — non-negotiable. A change violating one is rejected at review.
- **SHOULD** — strong default. Deviating needs one sentence of justification in the commit body.
- **CONSIDER** — judgment call. Write the decision down where it is made, in the code's own terms.

Every section ends with a **Self-check**. The reviewer walks them; so do you, before asking for
review.

§1–§7 describe a finished change; §11 is the order it is made in — make it work, then make it
right, then practise.

---

## 1. Architecture: the crate graph is the architecture

Dependencies point one way, and `cargo xtask layering` fails the build when they do not
(`AGENTS.md` §1.1). What a crate *may* name is what it *may know*.

### 1.1 What crosses a boundary (MUST)

- **`niobe-logos-core` is the vocabulary.** A thing two crates both need to name — a symbol, a fact, a
  provenance, how fresh a fact is — lives there, in terms that belong to no parser, no storage
  engine and no protocol, or the two crates cannot talk.
- **A tool's own shapes stay in the crate that reads them.** A syntax tree's node, an indexer's
  record, a database row, a protocol's message: each is read as what it *means* in the crate that
  reads it, and the meaning is handed across as a core type.
- **`niobe-logos-cli` is the only place two ends meet.** It names every other crate; none of them names
  it or each other.

### 1.2 Self-check

- [ ] `cargo xtask layering` is green, and the table was widened only on purpose.
- [ ] Nothing that crosses a crate boundary carries a tool's own type or field names.
- [ ] A new shared concept went into `niobe-logos-core`, not into two crates in parallel.

---

## 2. Facts: derived, recorded or asserted

A reader of Logos — a person or an agent — acts on what it says. A claim that reads like a reading
of the code is indistinguishable from one, which is the whole product gone (`AGENTS.md` §2).

### 2.1 Provenance (MUST)

- Every fact carries its `Provenance`, set where the fact is made and shown wherever the fact is.
- **Derived** facts are made from the code and never stored as anyone's claim; nothing lets an
  agent or a person write one.
- **Asserted** facts name who asserted them and when, and what they were asserted about, exactly
  enough that a later reader can tell whether that code is still the same.
- What nobody knows is absent: `None`, never an empty string, a zero or a neighbour's value. An
  answer says whether it is exact or a best effort, and whether it is everything or what was found.

### 2.2 Freshness (MUST)

- Whether an asserted fact still holds for the code as it is now is worked out each time the fact
  is read, from the code, by a rule that needs no judgement. It is never stored as a flag that a
  later edit could leave wrong.
- A fact that no longer matches its code is still served, marked, with the reason. It is never
  dropped and never edited: a correction is a new record that supersedes the old, and one the
  operator takes back is named by a record that withdraws it. Only a record no commit holds nor
  is about to, which nothing says was ever handed on, is deleted when the operator takes it back.

### 2.3 Self-check

- [ ] The new fact's provenance is set where it is made, and shown in every output that carries it.
- [ ] No `unwrap_or_default()` or empty value stands in for something unknown.
- [ ] No stored flag says "fresh"; no code path rewrites or deletes a record.
- [ ] An answer that may be incomplete says so.

---

## 3. The index is a cache, and reading is deterministic

### 3.1 Derive, never keep what can be derived (MUST)

- Everything the index holds can be made again from the repository and its records. Deleting it
  changes no answer.
- The same bytes give the same facts, on any machine, in any order of arrival. Nothing that
  decides a fact reads the clock, the environment, a random source or a hash map's order.
- An operation that writes state is idempotent: run twice, or again after a crash halfway, it ends
  in the same state.

### 3.2 Self-check

- [ ] A test builds the index twice, and once more from nothing, and compares the answers.
- [ ] No time, environment variable or unordered iteration reaches a fact.
- [ ] A write that was interrupted leaves the old state or the new, never half of each.

---

## 4. Design

- **Single responsibility (MUST).** A module answers one question. **Trigger to split**: the
  module doc needs an "and", or a function's name does.
- **Open for a new language, a new tool, a new kind of fact (SHOULD).** Adding one is a new module
  or crate and one registration, not an `if` in code that already works.
- **Contracts are written on the trait (MUST).** An implementor honours them, and a stand-in in a
  test is a legal implementor too.
- **Take what you need (SHOULD).** A function that needs a symbol's name takes the name, not the
  whole index.
- **Model the domain so illegal states cannot be written (MUST).** A provenance is an enum, never
  a flag; an absent value is `None`; a state machine is an enum of states, not three `bool`s.

**Self-check**

- [ ] One verb per function name; no `foo_and_bar`.
- [ ] A test constructs the subject without the binary, a repository on disk or another process,
      where the subject does not need one.

---

## 5. Clean code

`AGENTS.md` §3 carries the standards; these are the checks.

- **Functions (MUST).** Default ceiling 40 lines of body, hard ceiling 80; over 80, split, or say
  in the commit body why not. One level of abstraction. At most four arguments; above, a struct
  with a name. No flag arguments: a `bool` that changes behaviour is two functions. Guard clauses
  over nesting.
- **Naming (MUST).** Functions are verbs, types are nouns, predicates read as predicates. Test
  names are sentences stating the behaviour.
- **Comments (MUST).** Why, not what. A comment an edit made false is fixed in the same change. No
  banners, no planning references, no `FIXME`/`HACK`/`XXX` — `cargo xtask audit` refuses them.
- **Errors (MUST).** Library and binary code propagates with `?` and a typed error that names the
  file and the place in it where there is one. `unwrap` and `expect` are clippy errors outside
  tests; in a test, `expect`'s message says why it cannot fail.
- **Matching (MUST).** Exhaustive `match` on every enum the workspace defines. A `_ =>` is
  acceptable only on a foreign enum the code deliberately ignores most of.

**Self-check**

- [ ] No function in the diff exceeds 80 lines, or the commit body says why.
- [ ] No new `_ =>` over an enum this workspace defines.
- [ ] Every public item has a doc comment that says what it is for and what a caller must keep.

---

## 6. Hostile input

Logos reads bytes it did not write — source files, records that arrived with a clone, a version
control tool's output, an indexer's output — and what it says ends up in two places that can be
hurt: a terminal, which executes what it is sent, and an agent's context, which may follow what it
reads.

### 6.1 Every reader is bounded and fails with a notice (MUST)

- A reader checks it has a regular file before it reads, reads only up to a stated size, and never
  waits on a FIFO. A path is held inside the repository by its parts, and a link is not followed
  out of it.
- Bytes that are not UTF-8, a record cut off mid-line, a file too large, a shape nobody expected:
  each is passed over **with a notice**, and the rest still reads. Nothing a repository can hold
  may panic, hang or stall the process.
- Reading is linear in what is read. A reader that goes back over its input is a way to stall the
  process with a file.

### 6.2 What Logos says is a sink (MUST)

- Text that came from a repository is printed through one place that shows a control character or
  an escape as something that says where it was.
- Text that came from a repository and is handed to an agent is data: marked as quoted, bounded in
  length, attributed to where it came from. A record cannot raise its own standing — its author,
  its provenance and its freshness are worked out by Logos, never read from the record's own
  words.

### 6.3 Nothing of the repository's runs unasked (MUST)

- Logos starts a program only by a path found on the operator's `PATH`'s absolute entries, never
  one a repository could supply by a relative entry or a file it carries.
- A program that builds or evaluates the repository's code is started only where the operator's
  own configuration allows it for that repository (`AGENTS.md` §2.5). A file in the repository
  cannot grant that.
- Every child has no terminal, a deadline and a bound on what is read from it, and ends with the
  process that started it.

### 6.4 The line (NEVER)

Logos never opens a connection, never reads a coding agent's token files, never calls a model
(`AGENTS.md` §2.3).

### 6.5 Self-check

- [ ] The new reader refuses a non-regular file and stops at its size limit, and a test shows both.
- [ ] A truncated, a non-UTF-8 and an over-long input each yield a notice and a working process.
- [ ] New output that carries a repository's text goes through the one place that defuses it, and
      a test hands it a payload of controls and escapes.
- [ ] A new child process has a deadline, no terminal, and is ended with its parent.

---

## 7. Tests are the specification

`AGENTS.md` §6 mandates RED → GREEN → REFACTOR and says where tests live. These are the traps.

- **Expected facts come from outside the code under test (MUST).** Worked out by hand from a
  fixture small enough to read, or taken from the language's own compiler, with the derivation in
  the fixture's README. Never read an expected value off the reader being tested.
- **Error paths and hostile inputs are tests, not comments (MUST).** Every notice a reader can
  emit has a test that provokes it; every refusal has a test that shows the refusal and its words.
- **Timing tests are timed in release, on a binary of their own (MUST)**, asserting the median or
  the fastest of several runs, and a linear-time claim as a ratio between two input sizes.
- **Test behaviour, not implementation (MUST).** The test calls the code the way its user does and
  checks what that user would see. If the test would still pass when every function under it
  returned nothing, throw it out.

**Self-check**

- [ ] The RED run was seen failing for the stated reason before any code changed.
- [ ] No expected fact was read from the code under test; the derivation is written down.
- [ ] Each new error path and each new reader limit has a test.

---

## 8. Change-risk tiers

Review effort follows risk, decided by triggers, not by feeling. When unsure between two tiers,
pick the higher.

### 8.1 Major-risk triggers (any one → **Major**)

- A new or changed type in `niobe-logos-core`, or a change to what a provenance or a freshness means.
- The format of anything written to disk that is not a cache, or anything that decides whether an
  asserted fact still holds.
- Anything that starts a process, or decides whether one may be started.
- A new reader of bytes from a repository, or a new place a repository's text is printed or handed
  to an agent.
- The shape of anything another program reads from Logos: a command's output meant for a program,
  a protocol message.
- The layering table, a new dependency, any `#[allow(unsafe_code)]`, the release profile.

### 8.2 Tier definitions

| Tier         | What it is                                                                 | Review it earns                                                    |
| ------------ | -------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| **Trivial**  | Typo, comment, doc, rename; at most two files; no logic; no §8.1 path.       | The gate (`cargo xtask ci`). No reviewer.                          |
| **Standard** | One feature or fix; no §8.1 trigger.                                        | TDD, a self-review through every lens of §1–§7, then the gate.     |
| **Major**    | Any §8.1 trigger.                                                          | A design note agreed first, TDD, `logos-reviewer`, a fix loop until no critical or major is open, then the gate. |

Mechanical checks belong to the gate and are not re-grepped by any reviewer. Record the tier and
the trigger that set it in the task's report.

---

## 9. Severity rubric (canonical)

Every review cites this scale. **Critical and major block; minor may defer with a recorded
follow-up.**

| Severity     | Definition                                                           | Examples                                                                                                                                                                                                                              |
| ------------ | -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **critical** | A product invariant (`AGENTS.md` §2) broken, or the reader misled.   | An asserted fact shown as derived; a stale fact served as current; a guessed value where the answer is unknown; a record rewritten or deleted; a repository's text printed with its escapes intact or handed to an agent as an instruction; a program of the repository's run unasked; bytes a repository can hold that panic, hang or stall the process; a connection opened; a reader that escapes the repository. |
| **major**    | A real defect or debt that must be fixed before ship.                | A `_ =>` over a workspace enum; a changed path with no test; an expected fact read off the code under test; a reader without a size limit; a missing error-path test; a function past 80 lines without a reason; a comment or doc an edit made false; a result that depends on the order files arrived in. |
| **minor**    | Style, idiom, defence in depth.                                      | A naming nit; an avoidable clone off a hot path; a doc comment that could say more.                                                                                                                                                   |

A finding that cannot be reproduced at a cited `file:line` is not a finding.

---

## 10. Smells

| Smell                                                          | Why it is bad                                              | Fix                                                        |
| -------------------------------------------------------------- | ---------------------------------------------------------- | ---------------------------------------------------------- |
| A fact with no provenance, or one set far from where it is made | The reader cannot tell a claim from a reading.             | Set it at construction; make the type require it.          |
| `unwrap_or_default()` on something that may be unknown         | A made-up value reads as known.                            | Carry the `Option`; say it is not known.                   |
| A stored "fresh" or "valid" flag                               | The next edit to the code leaves it wrong.                 | Work it out at read time from the code.                    |
| A committed record edited or removed                           | History that others already read is rewritten.             | A new record that supersedes or withdraws it.              |
| A tool's type or field name outside the crate that reads it    | The vocabulary now speaks that tool.                       | Read the meaning there; cross with a core type.            |
| A reader with no size limit or regular-file check              | A FIFO or a vast file hangs or fills the process.          | Regular file, bounded read, a notice.                      |
| A repository's text printed or handed on as it came            | It can act on a terminal or instruct an agent.             | The one place that defuses it; a test with a payload.      |
| A fact that depends on iteration order, the clock or the env   | Two machines disagree about the same bytes.                | A defined order; the time handed in.                       |
| `_ =>` over an enum the workspace defines                      | A new variant compiles and is silently ignored.            | Exhaustive match.                                          |
| An expected value copied from the code under test              | The reader checks itself.                                  | Derive it by hand or from the compiler; write down how.    |
| A timing assertion in a binary that also does other work       | Measures the other tests' load.                            | A binary of its own, timed in `--release`.                 |
| A `TODO` with no "what" and "why", or any `FIXME`/`HACK`/`XXX` | A gap nobody can act on.                                   | Say what is missing and why, or delete it.                 |
| A comment naming a milestone, task, phase or plan              | The reader has no plan.                                    | Describe the behaviour and its reason.                     |
| A rule spelled in a second module                              | Two places decide; the next change updates one.            | Call the one place, or move the rule there.                |
| A new requirement as a `bool` on an old function               | A bolt-on; the old design now lies about what it does.     | Redesign as if it had been there from the start.           |
| A third fix on a premise two fixes already failed on           | Churn; the premise is what is wrong.                       | Write the premise down, remove the assignment.             |

---

## 11. The order of work: make it work, make it right, then practise

§1–§7 say what a finished change looks like. This section says the order a change is made in, so
that the same standard is reached the cheap way rather than by repair. It is adapted from Robert C.
Martin's [ub-mode](https://github.com/unclebob/ub-mode) (MIT).

### 11.1 Make it work (MUST)

- **One decision lives in one place.** **Check**: grep for the rule's other spelling before adding
  yours; call the one place, or move the rule there.
- **Ship the smallest edit that solves the problem.** No drive-by refactor, no speculative
  generality, no option nobody asked for.
- **Get the data shape right before the logic.** A new fact is a core type first — the `Option`
  that says "not known", the provenance it carries — and only then the code that makes it and the
  code that reads it.
- **Do first what helps every later phase.** The fixture and its README come before the code that
  reads them, because every test after leans on them.
- **Write the failing test before the code, see it fail for the reason you expect, make the
  smallest change that passes it.** If an honest test is impractical, do not write a bad one: say
  in the report what is unproven and why.
- **Redesign from first principles; do not bolt on.** Ask what the design would be had the
  requirement been there from the start, and deliver it in pieces, each green.
- **Subtract before you add.** Take out the dead branch, the duplicate rule, the adapter nobody
  needs, before putting anything in.
- **Attack the premise.** When two fixes that share one premise fail the same gate, stop. Write
  the premise in one sentence, name the actors that hold the imbalance, and remove the assignment
  that gave the thing to both. **No third fix starts before that sentence is written.**
- **Aim at the end state you can check.** The acceptance criterion is a test or a measured figure
  before it is code.
- **Build the lever.** Work that is not obvious at a glance gets a tool, as the headers, the
  comment sweep, the version sites and the layering check did (`xtask/`).
- **Check data where it enters; inside, trust it.** Bytes from outside are parsed once; the logic
  behind takes the parsed type and is a pure function of its inputs.
- **Do not silence the compiler.** No `#[allow]` without the comment that says why it is right, no
  `as` that can truncate, no `_ =>` that hides a new variant.
- **Separate before serializing shared state.** If two parts do not need the same mutable thing,
  each gets its own. If they do, one writer, enforced by the structure.

### 11.2 Then make it right (MUST)

- **Fix the root cause** (`AGENTS.md` §6.2). A guard that only hides the crash is not a fix.
- **Finish one small unit and check it, then start the next.**
- **Refactor under a pin.** Pin what the code does with a test that would catch a change, change
  the structure, prove the behaviour did not move — the same tests, unedited.
- **Measure the changed code** where the companion tools are installed —
  [crapper](https://github.com/unclebob/crapper) (`crapper --changed`, CRAP below 10),
  [dryer](https://github.com/unclebob/dryer) (`dryer --changed --threshold 0.8`, no new pair) and
  [mutator](https://github.com/unclebob/mutator) (`mutator --changed`, every covered mutant
  killed). Their snapshots go to `.metrics/`, which git ignores; they are not part of the gate.
  Where they are not installed, the report says so.

### 11.3 Then practise (SHOULD)

- **Keep a log**: every action taken and the reason for it, in order, reported when the task ends.
- **Guard the context window**: the gate runs in `logos-test-runner`, a wide search in
  `logos-explorer`, and the main thread keeps their summaries.
- **Clean up worktrees and scratch.** A worktree with uncommitted work waits for the maintainer.
- **Commit often, in small ordered commits** (`AGENTS.md` §7.9), each saying why, what changed and
  how it was proven.

### 11.4 Self-check

- [ ] The rule the change needed lives in one place, and the diff took something out where it could.
- [ ] The type came before the logic; an unknown value is `None`, an illegal state unwritable.
- [ ] No new requirement rides on a flag argument or a special case beside the old design.
- [ ] Every new test would fail if the code under it returned nothing.
- [ ] An operation that writes state was run twice in a test and ended the same.
- [ ] The report carries the log of actions and reasons.

---

## 12. How this document is enforced

- **The gate** (`cargo xtask ci`, `AGENTS.md` §6.1) mechanizes what can be: format, the clippy
  lints, every test, the crate graph and the credential and network names (`layering`), the
  headers, the comment sweep (`audit`), the version sites and the size budget.
- **`logos-task`** is the path for a feature or fix: one agent, TDD, a self-review through every
  lens of §1–§7, the gate, then landing.
- **`logos-reviewer`** is the independent reviewer a Major-tier change earns.

When in doubt, optimize for the next reader. In this repository the next reader is someone — a
person or an agent — about to act on what Logos told them.
