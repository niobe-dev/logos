<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# proofs

A crate of two functions, in `repo/`, and three runs of
[code-proof](https://github.com/facebookresearch/code-proof)'s breeze lane on it, in `runs/`.
code-proof did not make these runs: each was written by hand to the shape of the report template
its breeze lane fills in, and of the runs it made on another repository's functions — an
`INPUT.md` naming the source file, the commit and the file's SHA-256, and a `REPORT.md` whose
headline names the entry checked and the outcome, with a `## What was checked` section of bullets.
They end in `.txt` because they are recorded text and not this repository's documentation;
`tests/proofs.rs` lays each out under `.code-proof/breeze/<run>/` as the name code-proof gives it.

- `percent` checks `percent` and ends `no bug found in the encoding`. `{commit}` and `{sha256}`
  stand for the commit the test makes and the SHA-256 of `repo/src/lib.rs` as committed; the test
  copies that file into the run as code-proof copies the source it checked.
- `percent-of-left` names `percent` and `left` in its headline and ends `bug suspected`. Its
  `INPUT.md` writes the commit as a revision and the SHA-256 bare, as a run may; the test puts
  only an altered copy of the source beside it, which matches no SHA-256, so the run is read by
  its file.
- `no-headline` opens with no headline of the template's shape and is reported as not read.
