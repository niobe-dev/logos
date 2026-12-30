<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# What a repository is made of

`logos structure` draws a repository above its files and folders: its components, each with what
it is for, and the uses between the code they hold. `logos structure <component>` draws what is
inside one, and so on down to modules, whose insides `logos graph` draws. `--json` gives the level
with its drawing, and `logos serve` answers a program the same as `structure`.

The links are read off the code. The names and what each component is for are not: they are what
somebody wrote, and every answer says who.

## `.logos/structure.toml`

A person or an agent writes this file, and it is reviewed like code:

```toml
[[component]]
name = "shell"
purpose = "The terminal UI: what is on screen and what a key does."
holds = ["crates/shell"]

[[component]]
name = "editor"
within = "shell"
purpose = "The repository's files, read and edited."
holds = ["crates/shell/src/editor.rs", "crates/shell/src/editor"]
```

| Key       | What it says                                                                         |
| --------- | ------------------------------------------------------------------------------------ |
| `name`    | What it is called: one line of at most 40 characters, no other component's.          |
| `purpose` | What it is for: one line of at most 160 characters. May be left out.                 |
| `holds`   | The folders and files it is made of, by their paths from the repository's root.      |
| `within`  | The component, or the package, it is inside of. Left out, it is at the top.          |

A file or folder two components hold belongs to the one naming it by the longer path. Any other
key, a name twice, or a component inside itself refuses the whole file, which is then passed over:
the level is read without it and the answer says why.

A box shows the name and the first sentence of the purpose, cut at three rows, so the first
sentence is the one to write well.

The file can fall behind the code, and `logos structure` says where: a path no code is under any
more, a component written within one that is not there, and a path outside the component it is
within. Code no component holds is drawn as one more, `everything else`, so no use is left out
without a word.

## Without the file

- **The top** is the packages the manifests name — `Cargo.toml`, `package.json`, `pyproject.toml`
  and `go.mod` — each with its own description as what it is for. A repository of one package
  starts from its modules.
- **Inside a component nothing is written about** are its modules: each file, and each folder with
  the file of its name beside it. Folders that only hold the code, such as `src`, are passed
  through.
- **More than twelve modules** are put into groups by the uses between them, so modules that use
  each other more than they use the rest stand together. A group is called by its largest module
  and how many are with it (`parser +4`), since the code says that they belong together and not
  what for. Modules that belong with no other are one group, `other modules`.

## What is left out

Tests, benchmarks, examples and fixtures are told by the folder they are in (`tests`, `examples`
and the like) or by their name (`test_a.py`, `a.test.ts`). Their files are counted and their uses
left out: a test uses whatever it checks, which says nothing of how the code is laid out.
