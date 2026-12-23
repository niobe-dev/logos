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
}
