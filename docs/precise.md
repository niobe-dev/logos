<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# What `logos index --precise` runs

`logos index` reads the repository's files as text and runs none of them. `logos index --precise`
also runs each language's compiler-grade indexer over the repository. Some of those run code the
repository holds. Asking for `--precise` is consenting to that, so ask for it only in a repository
you would build.

Nothing else runs an indexer. Neither `serve`, `mcp`, nor any question asked of the index runs one.

## Rust: code the repository holds

`rust-analyzer scip .` runs in the repository's root. It builds the code with cargo, so it runs:

- **its build scripts** (`build.rs`);
- **its procedural macros**, which run inside rust-analyzer as it expands them;
- **what its `.cargo/config.toml` names** (or the older `.cargo/config`): a `rustc-wrapper`,
  `rustflags`, linkers and the environment it sets, the same file in every directory above the
  repository included, as cargo reads it;
- **the toolchain its `rust-toolchain.toml` names**, where the `cargo` on `PATH` is rustup's, which
  may fetch that toolchain if it is missing.

The build goes to a directory under Logos's cache (`CARGO_TARGET_DIR`), not to the repository's
`target`.

## The other built-in indexers: none of it

- **scip-python**, **scip-typescript** and **scip-go** read the code and run none of it. scip-go
  runs on the Go installed, never a toolchain a `go.mod` asks for.
- **scip-java** compiles Java with the JDK's `javac`, nothing of the project's on its classpath, and
  runs no Maven or Gradle build. It reads Kotlin the same way.
- **scip-clang** compiles C and C++ with the `clang` on `PATH`, from a compile database Logos writes
  from the files' paths, never the repository's own.
- **scip-dotnet** compiles C# with the .NET SDK, from a project Logos writes from the files' paths,
  with no package restored and none of the repository's projects or build files read.

## An added language's indexer: what it says

An added language's `[indexer]` names a program in your config directory, never the repository's.
It runs where its description says, the repository's root or a directory of its own, and does
what that program does with what the repository holds. See
[The indexer](languages.md#the-indexer).

## How each is run

Every indexer is found on the absolute entries of `PATH`, started with nothing on its input, in a
process group of its own, and ended past fifteen minutes. A whole `--precise` run is held to thirty
minutes, and names any indexer it had no time left to run.
