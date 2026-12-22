<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Contributing to Logos

Thank you for considering a contribution. Agents and engineers will take their understanding of a
codebase from Logos, so the bar is production quality from the first commit. This page is the
short version; the long one is `AGENTS.md` (how the code is laid out and how to work in it) and
`PRINCIPLES.md` (what good looks like, operationally).

## Getting started

You need Rust 1.95 or later, and `cmake`, which the WebAssembly runtime's build runs.

```sh
cargo build --release
cargo test --workspace
```

`cargo xtask ci` runs the whole gate that CI runs, in the same order, with warnings denied.

## Before you open a pull request

The gate has to be green on your machine. In order:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p niobe-logos-syntax --test linear
cargo xtask layering
cargo xtask headers
cargo xtask audit
cargo xtask version --check
cargo xtask size
```

Report the exact pass and fail counts in the pull request.

## The crate graph

Who may depend on whom is the architecture, and `cargo xtask layering` enforces it:

| Crate              | May depend on            |
| ------------------ | ------------------------ |
| `niobe-logos-core` | nothing in the workspace |
| `niobe-logos-cli`  | everything               |

A new crate depends on `niobe-logos-core` only. Widen the table only on purpose, and say why in the
commit. Every crate from outside the workspace is on `ALLOWED_CRATES` in `xtask/src/network.rs`,
added once it has been read.

## What a change keeps

The invariants in `AGENTS.md` §2 hold for every change, and breaking one is a bug even when the
suite is green:

- Every fact says where it came from. A claim is never shown as a reading of the code.
- Nothing that may be out of date is served as current, and what is not known is absent.
- Logos opens no connection, reads no coding agent's credentials and calls no model.
- A repository is hostile input: every reader is bounded, its text is data and never an
  instruction, and nothing of it runs unasked.

## How to work

- **Make it work, then make it right.** Get the data shape right before the logic, keep each
  decision in one place, take complexity out before adding any, and redesign rather than bolt a
  new requirement on. `PRINCIPLES.md` §11 has the whole order.
- **Test first.** Write the failing test, watch it fail for the right reason, then write the code.
- **Bugs are root-caused.** Reproduce as a failing test, trace the whole path, state the cause
  with a `file:line`, then fix at that layer (`AGENTS.md` §6.2).
- **Comments say why.** No banners, no planning references, no `FIXME`; `cargo xtask audit` refuses
  them. A `TODO` says what is missing and why.
- **Every file carries the SPDX header** in the form `AGENTS.md` §5 gives for its type.

## Commits

Conventional Commits: `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`. The subject says
what changed; the body says why it is right rather than restating the diff. The commit type is what
decides the next release's version (`AGENTS.md` §8), so a `fix:` that adds a feature is a bug in the
message. A contribution never touches the version: releasing is the maintainer's own commit.

## Working with an agent

If you work with a coding agent, the repository carries a skill under `.claude/skills/` and
reviewers under `.claude/agents/` that encode this page and `PRINCIPLES.md`. `logos-task` is the
path for a feature or fix.
