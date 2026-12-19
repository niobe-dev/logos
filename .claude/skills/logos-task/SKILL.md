---
name: logos-task
description: Single-agent end-to-end execution of a Logos task — no subagents. Classifies the change's risk tier (PRINCIPLES.md §8), then makes it work, makes it right and practises (PRINCIPLES.md §11) — implements it yourself with TDD (Red-Green-Refactor), self-reviews the diff through every lens (the crate graph, facts and their provenance, determinism, hostile input, Rust idiom, test honesty), runs the whole gate and lands the work. Use for features and fixes, or /logos-task <task>.
---

<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Logos task — single-agent path

**You do the whole task yourself, in the main thread.** One engineer who implements, reviews their
own diff through every lens, tries to break it, and refuses to call it done until the gate is green
and the work is landed. You keep the context; you own the result.

**Binding standard: `PRINCIPLES.md` and `AGENTS.md` at the repository root.** Read the sections the
change touches before writing code. If `AGENTS.local.md` exists, read it first and follow it
(`AGENTS.md` §0.1).

If the task trips a Major-risk trigger (`PRINCIPLES.md` §8.1 — a type in `niobe-logos-core`, a format
written to disk, what decides whether a fact still holds, a process started, a new reader of a
repository's bytes, a shape another program reads, the layering table or a dependency), agree a
design note with the maintainer before code, and have `logos-reviewer` review the diff before the
gate.

## Procedure

The steps fall in the three phases of `PRINCIPLES.md` §11, in order. Keep the log as you go
(§11.3): each action and the reason for it, one line each. The final report carries it.

### Make it work

1. **Understand and challenge.** Restate the task and its acceptance criteria in your own words, as
   end states you can check. Ask where scope, semantics or success are ambiguous. Challenge the
   request where it makes practical sense: a fact that would have no provenance, an answer that
   would guess, a tool's shape that would reach the vocabulary, a simpler design. Do not code until
   scope is confirmed.
2. **Classify the tier** (`PRINCIPLES.md` §8) and name the trigger that set it. Re-confirm it after
   implementation, since the real diff may trip a trigger the plan did not.
3. **Map the change** before any code:
   - **Find the one place** the decision belongs; call it or move the rule there.
   - **Subtract first.** Name what the change can take out, and take it out before adding.
   - **Redesign rather than bolt on.** If the requirement would ride on a `bool` or a special
     case, say what the design would be had it been there from the start.
   - **Shape the data first.** The core type, the `Option` for "not known", the enum that makes
     the illegal state unwritable — then the logic. Parse outside data once, where it enters.
   - Every dependent test, fixture, doc and call site is listed now, not found one breakage at a
     time (`AGENTS.md` §7.5).
4. **Implement with TDD, gated (never skipped).** For a **bug**, the root-cause protocol first
   (`AGENTS.md` §6.2): a failing repro, the full path traced, the cause stated as `the bug is X at
   file:line, proven by Y` before any edit. Then, per acceptance criterion:
   - **RED** — the failing test first. Run it. It must fail for the stated reason; a test that
     passes at once is wrong. If an honest test is impractical, write none and say in the report
     what is unproven and why.
   - **GREEN** — the smallest change that passes.
   - Cover the error path and the hostile input (`PRINCIPLES.md` §6, §7): the notice, the refusal,
     the truncated record, the file that is not a file. An operation that writes state runs twice
     in a test and ends the same.

### Then make it right

5. **Refactor under the pin.** Names, extraction, duplication, with the same tests green and
   unedited after each step.
6. **Measure the changed code** where the companion tools are installed (`PRINCIPLES.md` §11.2);
   where they are absent, say so.
7. **Self-review through every lens**, fixing as you go:
   - **Architecture** (§1) — the crate graph is honoured; what crosses a boundary is a core type.
   - **Facts** (§2) — every fact carries its provenance; nothing unknown is filled in; no stored
     freshness; no record rewritten; an incomplete answer says so.
   - **Determinism** (§3) — no clock, environment or unordered iteration reaches a fact; the index
     rebuilt from nothing answers the same.
   - **Hostile input** (§6) — every reader bounded and refusing a non-regular file; a repository's
     text defused wherever it is printed or handed to an agent; no process started unasked; nothing
     names a credentials file, a user agent or a network program.
   - **Matching** — exhaustive over every workspace enum.
   - **Rust** — no needless clone on a hot path, iterators over index loops, `?` over long-hand
     matches, nothing quadratic in what is read.
   - **Docs** — every doc comment the change made false is fixed; `AGENTS.md` §1 describes what now
     exists (`AGENTS.md` §7.8).
8. **Mechanical-transform safety.** After any `sed`, bulk rename or header insertion, re-read the
   touched files and build.
9. **Adversarial self-QA.** Try to break it: the empty repository, the file of one vast line, a
   record cut mid-character, a link out of the repository, a name holding an escape sequence.
   Audit your own tests: an expected fact read off the code under test, a test that would still
   pass if the code under it returned nothing. Add what is missing; delete what asserts nothing.
10. **Run the gate yourself and report exact counts** (`AGENTS.md` §6.1); `cargo xtask ci` is the
    whole of it — in `logos-test-runner` where its output would crowd the main thread.
11. **Loop tight, and attack the premise.** When two fixes that share one premise fail the same
    gate, stop and write the premise down (§11.1). No third fix before that sentence.

### Then practise

12. **Follow-ups.** Record what you found and did not do where the maintainer-local instructions
    say (`AGENTS.md` §0.1, §7.7). Never a paragraph in the commit message, never a planning
    identifier in the tree.
13. **Land it** (`AGENTS.md` §7.9). Gate green → stage exactly the files you touched, by name →
    commit in Conventional Commits, small and ordered, each with a body that says why, what
    changed and how it was proven → push when asked or when the maintainer-local instructions say
    so. The version is not part of this commit, and no release is proposed (`AGENTS.md` §8).
14. **Clean up** worktrees whose work is landed and scratch nothing still needs.
15. **Final report** (format below), with the log.

## Final report format

```
# Logos Task — <task>
Status: DONE | NOT DONE (blockers open)
Tier: Trivial | Standard | Major  (trigger: <PRINCIPLES.md §8.1 trigger, or "none">)
Scope delivered: <bullets>
Gate: fmt <clean> | clippy <clean> | test <was N → now M passing / K ignored> | layering <ok> | headers <ok> | audit <ok> | version <ok> | size <bytes>
Landed: <commit SHA>   (DONE requires this line, or the reason it is withheld)

## Implementation
<diff summary; what was subtracted; RED → GREEN → REFACTOR log per criterion; for a bug, the
root-cause sentence>

## Self-review (lenses applied)
Architecture <ok/notes> · Facts <ok> · Determinism <ok> · Hostile input <ok> · Rust <ok> · Docs <ok>

## Follow-ups recorded but NOT done

## Log
<each action taken and the reason for it, in order>
```

## Hard rules

- **Done only when the whole gate is green, the self-QA leaves no open critical or major
  (`PRINCIPLES.md` §9), and the work is landed** as `AGENTS.md` §7.9 and the maintainer-local
  instructions allow. Never claim done on inference.
- **Never** skip RED → GREEN → REFACTOR per criterion.
- **Never** `unwrap()`/`expect()` in library or binary code; never a `_ =>` over a workspace enum.
- **Never** a fact without provenance, a guess where the answer is unknown, or a record rewritten.
- **Never** widen scope beyond what was confirmed; record discoveries as follow-ups.
- **Never** `git add -A`, `git add .` or `git stash`. Never open a pull request unless asked.
  Never touch the version.
- No planning identifiers anywhere in the tree or the commit (`AGENTS.md` §4).
