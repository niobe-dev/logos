// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Code generated from a schema, named by where its generator writes it, so
//! that an index counts it as the schema's rather than reading it as code
//! someone wrote: its parts are the schema's own, which the schema's reader
//! names, and a generated message read as a type of its language would be a
//! second, wordier copy of each.
//!
//! A file is named by its path alone, never by its content, and only by the
//! names the generators themselves write, in their own case: `.pb.go`,
//! `_pb2.py`, a PHP class under `GPBMetadata/`. A generator whose output is
//! named as hand-written code is — protoc's Java and C# classes, gqlgen's
//! `generated.go` — is not named here, and its files are read as code.

use niobe_logos_core::RepoPath;

/// What a file's name ends in where a generator wrote it, and the schema
/// language it was written from.
const ENDINGS: &[(&str, &str)] = &[
    (".pb.go", PROTOBUF),
    (".pb.gw.go", PROTOBUF),
    (".pb.validate.go", PROTOBUF),
    (".connect.go", PROTOBUF),
    ("_pb2.py", PROTOBUF),
    ("_pb2_grpc.py", PROTOBUF),
    ("_pb2.pyi", PROTOBUF),
    (".pb.h", PROTOBUF),
    (".pb.cc", PROTOBUF),
    (".grpc.pb.h", PROTOBUF),
    (".grpc.pb.cc", PROTOBUF),
    ("_pb.js", PROTOBUF),
    ("_pb.d.ts", PROTOBUF),
    ("_grpc_pb.js", PROTOBUF),
    ("_grpc_pb.d.ts", PROTOBUF),
    ("_pb.ts", PROTOBUF),
    ("_connect.ts", PROTOBUF),
    (".pb.swift", PROTOBUF),
    (".grpc.swift", PROTOBUF),
    (".pbobjc.h", PROTOBUF),
    (".pbobjc.m", PROTOBUF),
];

/// A directory a generator writes every file under, and the schema
/// language it writes them from.
const DIRECTORIES: &[(&str, &str)] = &[("GPBMetadata", PROTOBUF), ("__generated__", GRAPHQL)];

/// A whole file name a generator writes, and the schema language.
const NAMES: &[(&str, &str)] = &[("models_gen.go", GRAPHQL)];

/// The schema language Protobuf, as its reader is named.
const PROTOBUF: &str = "Protobuf";

/// The schema language GraphQL, as its reader is named.
const GRAPHQL: &str = "GraphQL";

/// The schema language the file at `path` was generated from, where its
/// path is one a generator writes; `None` for any other file.
#[must_use]
pub fn source(path: &RepoPath) -> Option<&'static str> {
    let path = path.as_str();
    let (directories, name) = path.rsplit_once('/').unwrap_or(("", path));
    let named = |table: &[(&str, &'static str)], matches: &dyn Fn(&str) -> bool| {
        table
            .iter()
            .find(|(written, _)| matches(written))
            .map(|(_, from)| *from)
    };
    named(NAMES, &|written| name == written)
        .or_else(|| {
            named(ENDINGS, &|ending| {
                name.len() > ending.len() && name.ends_with(ending)
            })
        })
        .or_else(|| {
            named(DIRECTORIES, &|directory| {
                directories.split('/').any(|part| part == directory)
            })
        })
}

/// How much of the start of a generated file is looked through for the
/// schema it names, in bytes: every generator writes the name in the
/// comments it opens the file with, after the licence a project may add.
pub const HEAD: usize = 4096;

/// What a plugin adds to the schema's name before the generator's ending,
/// in the files a second plugin writes beside the first's.
const PLUGIN_SUFFIXES: &[&str] = &["_grpc", "_vtproto", ".grpc"];

/// The schema `head` — the start of a file a generator wrote — names as
/// the one it was written from, as written, from the include root the
/// generator was run with: the first comment saying `source:` (protoc's
/// plugins), `Source:` (connect-go's) or `@generated from file`
/// (protobuf-es's) before a `.proto` file's path below that root. `None`
/// where no comment names one.
#[must_use]
pub fn schema_named(head: &str) -> Option<&str> {
    head.lines().find_map(|line| {
        let line = line.trim_start();
        let comment = line
            .strip_prefix("//")
            .or_else(|| line.strip_prefix('#'))?
            .trim_start();
        let named = comment
            .strip_prefix("source:")
            .or_else(|| comment.strip_prefix("Source:"))
            .or_else(|| comment.strip_prefix("@generated from file "))?;
        let path = named.split_whitespace().next()?;
        below_the_root(path).then_some(path)
    })
}

/// Whether `path` is a `.proto` file's path below a root: relative, every
/// part named and none `..`.
fn below_the_root(path: &str) -> bool {
    path.len() > ".proto".len()
        && path.ends_with(".proto")
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The name of the schema the file at `path` was likely generated from,
/// less `.proto`: the file's name less a generator's ending it ends in and
/// a second plugin's suffix before that — a longer ending, `.grpc.pb.h`,
/// being a shorter one and such a suffix — as protoc
/// names each file after the schema it read — `shapes_grpc.pb.go` and
/// `shapes.connect.go` are both `shapes`. `None` where no ending names the
/// file.
#[must_use]
pub fn stem(path: &RepoPath) -> Option<&str> {
    let name = path.name()?;
    let ending = ENDINGS
        .iter()
        .map(|(ending, _)| *ending)
        .find(|ending| name.len() > ending.len() && name.ends_with(ending))?;
    let stem = name.get(..name.len() - ending.len())?;
    let stem = PLUGIN_SUFFIXES
        .iter()
        .find_map(|suffix| stem.strip_suffix(suffix))
        .unwrap_or(stem);
    (!stem.is_empty()).then_some(stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(path: &str) -> Option<&'static str> {
        source(&RepoPath::new(path).expect("a path from the test is a repository path"))
    }

    #[test]
    fn each_generator_is_named_by_what_its_files_end_in() {
        assert_eq!(of("api/v1/shapes.pb.go"), Some("Protobuf"));
        assert_eq!(of("api/v1/shapes_grpc.pb.go"), Some("Protobuf"));
        assert_eq!(of("gen/shapes_pb2.py"), Some("Protobuf"));
        assert_eq!(of("gen/shapes_pb2_grpc.py"), Some("Protobuf"));
        assert_eq!(of("web/src/shapes_pb.d.ts"), Some("Protobuf"));
        assert_eq!(of("Sources/Shapes.pb.swift"), Some("Protobuf"));
        assert_eq!(of("objc/Shapes.pbobjc.m"), Some("Protobuf"));
        assert_eq!(of("graph/model/models_gen.go"), Some("GraphQL"));
    }

    #[test]
    fn every_file_under_a_generators_directory_is_named() {
        assert_eq!(of("php/GPBMetadata/Acme/Shapes.php"), Some("Protobuf"));
        assert_eq!(
            of("src/components/__generated__/ShapeQuery.graphql.ts"),
            Some("GraphQL")
        );
        assert_eq!(of("__generated__/types.ts"), Some("GraphQL"));
    }

    #[test]
    fn a_file_named_like_hand_written_code_is_none() {
        assert_eq!(of("src/shapes.go"), None);
        assert_eq!(of("src/pb.go"), None);
        assert_eq!(of(".pb.go"), None);
        assert_eq!(of("src/Shapes.java"), None);
        assert_eq!(of("graph/generated.go"), None);
        assert_eq!(of("src/models_gen.go.bak"), None);
        assert_eq!(of("GPBMetadata.php"), None);
        assert_eq!(of("src/__generated__"), None);
    }

    #[test]
    fn a_generators_name_is_matched_in_its_own_case() {
        assert_eq!(of("api/shapes.PB.GO"), None);
        assert_eq!(of("gpbmetadata/Shapes.php"), None);
    }

    #[test]
    fn the_schema_a_generator_names_is_read_from_its_comments() {
        let go = "// Code generated by protoc-gen-go. DO NOT EDIT.\n// versions:\n// \tprotoc-gen-go v1.36.11\n// source: shapes/v1/shapes.proto\n\npackage shapesv1\n";
        assert_eq!(schema_named(go), Some("shapes/v1/shapes.proto"));
        let connect = "// Copyright 2021 The Authors\n//\n// Source: shapes/v1/shapes.proto\n\npackage shapesv1connect\n";
        assert_eq!(schema_named(connect), Some("shapes/v1/shapes.proto"));
        let python = "# -*- coding: utf-8 -*-\n# Generated by the protocol buffer compiler.  DO NOT EDIT!\n# source: shapes.proto\n\"\"\"Generated protocol buffer code.\"\"\"\n";
        assert_eq!(schema_named(python), Some("shapes.proto"));
        let es = "// @generated by protoc-gen-es v2.2.0 with parameter \"target=ts\"\n// @generated from file shapes/v1/shapes.proto (package shapes.v1, syntax proto3)\n/* eslint-disable */\n";
        assert_eq!(schema_named(es), Some("shapes/v1/shapes.proto"));
        assert_eq!(
            schema_named("  //   source:   a/b.proto  \n"),
            Some("a/b.proto")
        );
    }

    #[test]
    fn a_schema_is_named_only_by_a_comment_naming_a_proto_file_below_the_root() {
        assert_eq!(schema_named("package shapes\n"), None);
        assert_eq!(schema_named("source: shapes.proto\n"), None);
        assert_eq!(schema_named("// source: shapes.graphql\n"), None);
        assert_eq!(schema_named("// source: .proto\n"), None);
        assert_eq!(schema_named("// source:\n// next.proto\n"), None);
        assert_eq!(schema_named("// sources: shapes.proto\n"), None);
        assert_eq!(schema_named("// see source: shapes.proto\n"), None);
        assert_eq!(schema_named("// source: /abs/shapes.proto\n"), None);
        assert_eq!(schema_named("// source: ../up/shapes.proto\n"), None);
        assert_eq!(schema_named("// source: ./here/shapes.proto\n"), None);
        assert_eq!(schema_named("// source: a//b.proto\n"), None);
        assert_eq!(
            schema_named("// unrelated\n// source: first.proto\n// source: second.proto\n"),
            Some("first.proto")
        );
    }

    fn stem_of(path: &str) -> Option<String> {
        stem(&RepoPath::new(path).expect("a path from the test is a repository path"))
            .map(str::to_owned)
    }

    #[test]
    fn a_generated_files_stem_is_its_name_less_what_the_generator_added() {
        for path in [
            "gen/shapes/v1/shapes.pb.go",
            "gen/shapes_grpc.pb.go",
            "gen/shapes_vtproto.pb.go",
            "gen/shapes.pb.gw.go",
            "gen/v1connect/shapes.connect.go",
            "gen/shapes_pb2.py",
            "gen/shapes_pb2_grpc.py",
            "gen/shapes_pb2.pyi",
            "gen/shapes.grpc.pb.h",
            "web/shapes_pb.d.ts",
            "web/shapes_grpc_pb.js",
            "web/shapes_connect.ts",
        ] {
            assert_eq!(stem_of(path).as_deref(), Some("shapes"), "{path}");
        }
    }

    #[test]
    fn a_file_no_ending_names_has_no_stem() {
        assert_eq!(stem_of("php/GPBMetadata/Shapes.php"), None);
        assert_eq!(stem_of("graph/model/models_gen.go"), None);
        assert_eq!(stem_of("gen/shapes.go"), None);
        assert_eq!(stem_of("gen/_grpc.pb.go"), None);
        assert_eq!(stem_of("gen/.pb.go"), None);
    }
}
