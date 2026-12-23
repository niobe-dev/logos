// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Code a generator wrote from a Protobuf schema joined to the schema,
//! best effort: the compiler names what a use reaches, and where that is
//! something a generated file defines — no part of the tree, since a
//! generated file is read as its schema's and never as code — the use is
//! one of the schema's part the generator named it after, or of the schema
//! itself where no part's name says.
//!
//! The schema is the one the generated file's first comments name, found
//! among the schemas read by that path's end, since the generator was run
//! from a root of its own; or, where they name none, the schema of the
//! file's own name. Where two are found, the one sharing the most
//! directories with the generated file is it, and where two share as many,
//! neither. A generated file whose bytes are no longer those the compiler
//! read joins nothing.
//!
//! A generated name is the part's, `PingRequest`, or the part's with
//! something after it at a word's start: a nested part after `_` as
//! protoc-gen-go writes `Outer_Inner`, a service's `PingServiceClient`, an
//! RPC's `PingServicePingProcedure`, protobuf-es's `PingRequestSchema`;
//! or one of those after what a plugin writes before a service,
//! `NewPingServiceClient`. A member the compiler names under it, a
//! client's `Ping()`, is the RPC of its name where the part has one.

use std::collections::HashMap;

use niobe_logos_core::node::{NodeId, Tree};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{Label, RepoPath, Symbol};
use niobe_logos_index::GeneratedFile;
use niobe_logos_scip::Role;
use niobe_logos_syntax::{Item, Rule};

use super::{Compiled, File, placed};

/// What a plugin writes before a service's name: Go's constructors and
/// registrations, their servers' embeddable stand-ins, Python's
/// registration.
const PREFIXES: &[&str] = &["New", "Register", "Unimplemented", "Unsafe", "add_"];

/// Where each symbol a generated file defines is joined to.
pub(super) struct Schemas {
    reached: HashMap<Symbol, (NodeId, bool)>,
    label: Option<Label>,
}

impl Schemas {
    /// The schemas of `files` the generated files `written` came from,
    /// each symbol the compiler's reading of a generated file in
    /// `compiled` defines joined to a node of `tree`, where the file holds
    /// the bytes the compiler read.
    pub(super) fn of(
        files: &[File<'_>],
        compiled: &HashMap<RepoPath, Compiled<'_>>,
        written: &[GeneratedFile],
        tree: &Tree,
    ) -> Self {
        let schemas: HashMap<&RepoPath, Parts<'_>> = files
            .iter()
            .filter(|file| file.path.as_str().ends_with(".proto"))
            .map(|file| (file.path, Parts::of(file.items.items())))
            .collect();
        let none = Parts::of(&[]);
        let paths: Vec<&RepoPath> = schemas.keys().copied().collect();
        let mut reached = HashMap::new();
        for generated in written {
            let Some(read) = compiled
                .get(&generated.path)
                .filter(|read| read.content == generated.content)
            else {
                continue;
            };
            let Some(schema) = schema_of(generated, &paths) else {
                continue;
            };
            let parts = schemas.get(schema).unwrap_or(&none);
            for occurrence in read.document.occurrences() {
                if occurrence.role() != Role::Definition {
                    continue;
                }
                let symbol = read.document.symbol(occurrence);
                if reached.contains_key(symbol) {
                    continue;
                }
                if let Some(to) = target(parts, symbol, schema, tree) {
                    reached.insert(symbol.clone(), to);
                }
            }
        }
        Self {
            reached,
            label: Rule::GeneratedFrom.label(),
        }
    }

    /// The node a use of `symbol` reaches in the schema it was generated
    /// from, whether it is the part itself, and the rule that joined it.
    pub(super) fn reached(&self, symbol: &Symbol) -> Option<(NodeId, bool, Label)> {
        let (to, itself) = self.reached.get(symbol)?;
        Some((to.clone(), *itself, self.label.clone()?))
    }
}

/// A schema's parts and their names.
struct Parts<'a> {
    names: Names<'a>,
    items: &'a [Item],
}

impl<'a> Parts<'a> {
    fn of(items: &'a [Item]) -> Self {
        let names: Vec<Vec<&str>> = items
            .iter()
            .map(|item| below_namespaces(item.symbol()))
            .collect();
        Self {
            names: Names::new(&names),
            items,
        }
    }
}

/// Each of a schema's parts by the names of the types and the method below
/// the schema's package that it is, found by its own name under the part
/// holding it, so that a generated name is matched in as many lookups as
/// it has words rather than one look at every part.
struct Names<'a> {
    under: HashMap<(Option<usize>, &'a str), usize>,
}

impl<'a> Names<'a> {
    /// The lookup of `names`, each part's index its place there.
    fn new(names: &[Vec<&'a str>]) -> Self {
        let mut at: HashMap<&[&str], usize> = HashMap::new();
        for (index, one) in names.iter().enumerate() {
            at.entry(one.as_slice()).or_insert(index);
        }
        let mut under = HashMap::new();
        for (index, one) in names.iter().enumerate() {
            if let Some(key) = keyed(one, &at) {
                under.entry(key).or_insert(index);
            }
        }
        Self { under }
    }
}

/// The key a part named `names` is found by: the part holding it, by its
/// place in `at`, none for one at the schema's top, and its own name. A
/// part under none of them has none, though the syntax tier names no such
/// part.
fn keyed<'a>(names: &[&'a str], at: &HashMap<&[&str], usize>) -> Option<(Option<usize>, &'a str)> {
    let (last, owner) = names.split_last()?;
    let owner = match owner.is_empty() {
        true => None,
        false => Some(*at.get(owner)?),
    };
    Some((owner, *last))
}

/// The names of `symbol`'s types, terms and methods, its namespaces —
/// the package's — left out.
fn below_namespaces(symbol: &Symbol) -> Vec<&str> {
    symbol
        .descriptors()
        .iter()
        .filter_map(|descriptor| match descriptor {
            Descriptor::Type(name) | Descriptor::Term(name) => Some(name.as_str()),
            Descriptor::Method { name, .. } => Some(name.as_str()),
            Descriptor::Namespace(_)
            | Descriptor::TypeParameter(_)
            | Descriptor::Parameter(_)
            | Descriptor::Meta(_)
            | Descriptor::Macro(_) => None,
        })
        .collect()
}

/// The schema of `schemas` the generated file came from: the one its
/// comments name, by that path's end, or else the one of its stem's name,
/// the nearest of several.
fn schema_of<'a>(generated: &GeneratedFile, schemas: &[&'a RepoPath]) -> Option<&'a RepoPath> {
    let found: Vec<&RepoPath> = match &generated.schema {
        Some(named) => {
            let named = named.as_str();
            schemas
                .iter()
                .copied()
                .filter(|schema| {
                    let schema = schema.as_str();
                    schema == named
                        || schema
                            .strip_suffix(named)
                            .is_some_and(|above| above.ends_with('/'))
                })
                .collect()
        }
        None => {
            let stem = niobe_logos_syntax::generated::stem(&generated.path)?;
            let name = format!("{stem}.proto");
            schemas
                .iter()
                .copied()
                .filter(|schema| schema.name() == Some(name.as_str()))
                .collect()
        }
    };
    nearest(&generated.path, &found)
}

/// The one of `found` sharing the most directories with `path`; none where
/// two share as many.
fn nearest<'a>(path: &RepoPath, found: &[&'a RepoPath]) -> Option<&'a RepoPath> {
    let shared = |schema: &RepoPath| {
        directories(path)
            .zip(directories(schema))
            .take_while(|(one, other)| one == other)
            .count()
    };
    let most = found.iter().map(|schema| shared(schema)).max()?;
    let mut nearest = found.iter().filter(|schema| shared(schema) == most);
    match (nearest.next(), nearest.next()) {
        (Some(one), None) => Some(*one),
        _ => None,
    }
}

/// The directories `path` is in, from the root down.
fn directories(path: &RepoPath) -> impl Iterator<Item = &str> {
    path.as_str()
        .rsplit_once('/')
        .map(|(directories, _)| directories)
        .into_iter()
        .flat_map(|directories| directories.split('/'))
}

/// The node of `tree` a use of the generated `symbol` reaches in the
/// schema at `schema`, whose parts are `parts`, and whether it is the part
/// itself: the part the generator named it after, or else the schema.
fn target(
    parts: &Parts<'_>,
    symbol: &Symbol,
    schema: &RepoPath,
    tree: &Tree,
) -> Option<(NodeId, bool)> {
    let names = below_namespaces(symbol);
    named(&parts.names, &names)
        .and_then(|(at, itself)| Some((parts.items.get(at)?, itself)))
        .and_then(|(part, itself)| Some((placed(tree, schema, part.symbol())?, itself)))
        .or_else(|| {
            let file = NodeId::Path(schema.clone());
            tree.get(&file).is_some().then_some((file, false))
        })
}

/// Which of the parts `names` names a generated symbol whose names below
/// its namespaces are `written` was named after, and whether it is that
/// part itself — a message's or a nested message's type, or a client's
/// method of an RPC's name — rather than something written for it, as a
/// getter, a client or a constant is.
fn named(names: &Names<'_>, written: &[&str]) -> Option<(usize, bool)> {
    let first = written.first()?;
    let ((part, rest), whole) = std::iter::once((*first, true))
        .chain(
            PREFIXES
                .iter()
                .filter_map(|prefix| Some((first.strip_prefix(prefix)?, false))),
        )
        .find_map(|(name, whole)| Some((within(names, None, name)?, whole)))?;
    let member = written.get(1).and_then(|member| {
        let under = |name: &str| names.under.get(&(Some(part), name)).copied();
        under(member).or_else(|| under(&capitalised(member)?))
    });
    Some(match member {
        Some(member) => (member, true),
        None => (part, whole && rest.is_empty() && written.len() == 1),
    })
}

/// Which part directly under `owner` — the schema, where it is none —
/// `name` opens with, the longest, and then which part under that one what
/// follows it names, as far down as one does, with what follows the last
/// part's name.
fn within<'n>(names: &Names<'_>, owner: Option<usize>, name: &'n str) -> Option<(usize, &'n str)> {
    let (part, rest) = word_ends(name).find_map(|end| {
        let (opening, rest) = name.split_at(end);
        names.under.get(&(owner, opening)).map(|part| (*part, rest))
    })?;
    within(names, Some(part), rest.strip_prefix('_').unwrap_or(rest)).or(Some((part, rest)))
}

/// `name` with its first letter a capital, where it is a small one: the
/// RPC's name a client method protobuf-es or gRPC's Java writes in lower
/// camel case is written from.
fn capitalised(name: &str) -> Option<String> {
    let mut letters = name.chars();
    let first = letters.next().filter(char::is_ascii_lowercase)?;
    Some(first.to_ascii_uppercase().to_string() + letters.as_str())
}

/// Where a word of `name` ends, the last first: its end, and before each
/// `_` or capital, its start among them, where no part's empty name is.
fn word_ends(name: &str) -> impl Iterator<Item = usize> + '_ {
    std::iter::once(name.len()).chain(
        name.char_indices()
            .rev()
            .filter(|(_, next)| *next == '_' || next.is_ascii_uppercase())
            .map(|(at, _)| at),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(written: &str) -> RepoPath {
        RepoPath::new(written).expect("a path from the test is a repository path")
    }

    fn generated(at: &str, schema: Option<&str>) -> GeneratedFile {
        GeneratedFile {
            path: path(at),
            content: niobe_logos_core::Sha256::of(b""),
            schema: schema.map(path),
        }
    }

    fn of<'a>(at: &str, schema: Option<&str>, schemas: &[&'a RepoPath]) -> Option<&'a RepoPath> {
        schema_of(&generated(at, schema), schemas)
    }

    #[test]
    fn the_schema_named_is_found_by_its_paths_end_or_whole() {
        let ping = path("proto/connect/ping/v1/ping.proto");
        let other = path("proto/connect/other/v1/ping.proto");
        let schemas = [&ping, &other];
        assert_eq!(
            of(
                "gen/ping.pb.go",
                Some("connect/ping/v1/ping.proto"),
                &schemas
            ),
            Some(&ping)
        );
        assert_eq!(
            of(
                "gen/ping.pb.go",
                Some("proto/connect/ping/v1/ping.proto"),
                &schemas
            ),
            Some(&ping)
        );
        assert_eq!(of("gen/ping.pb.go", Some("v1/ping.proto"), &schemas), None);
        assert_eq!(
            of("gen/ping.pb.go", Some("g/v1/ping.proto"), &schemas),
            None
        );
        assert_eq!(of("gen/ping.pb.go", Some("absent.proto"), &schemas), None);
    }

    #[test]
    fn a_schema_named_nowhere_is_found_by_the_files_stem_and_a_named_one_never_is() {
        let ping = path("proto/ping.proto");
        let schemas = [&ping];
        assert_eq!(of("gen/ping_grpc.pb.go", None, &schemas), Some(&ping));
        assert_eq!(of("gen/pong.pb.go", None, &schemas), None);
        assert_eq!(
            of("gen/ping.pb.go", Some("elsewhere/ping.proto"), &schemas),
            None
        );
    }

    #[test]
    fn of_two_schemas_found_the_one_sharing_the_most_directories_is_it() {
        let near = path("api/v1/ping.proto");
        let far = path("legacy/ping.proto");
        let schemas = [&far, &near];
        assert_eq!(of("api/v1/gen/ping.pb.go", None, &schemas), Some(&near));
        let one = path("a/ping.proto");
        let two = path("b/ping.proto");
        assert_eq!(of("c/ping.pb.go", None, &[&one, &two]), None);
        assert_eq!(of("ping.pb.go", None, &[&one]), Some(&one));
        let shallow = path("api/ping.proto");
        let deep = path("other/x/y/ping.proto");
        assert_eq!(
            of("api/v1/gen/ping.pb.go", None, &[&deep, &shallow]),
            Some(&shallow),
            "directories shared from the root, not how deep either is"
        );
    }

    #[test]
    fn a_generated_name_is_the_part_it_opens_with_at_a_words_start() {
        let list = vec![
            vec!["Ping"],
            vec!["PingRequest"],
            vec!["PingRequest", "Inner"],
            vec!["PingService"],
            vec!["PingService", "Ping"],
            vec!["PingService", "PingStream"],
            vec!["Kind"],
        ];
        let parts = Names::new(&list);
        let at = |names: &[&str]| named(&parts, names).map(|(at, _)| list[at].join("."));
        assert_eq!(at(&["Ping"]).as_deref(), Some("Ping"));
        assert_eq!(at(&["PingRequest"]).as_deref(), Some("PingRequest"));
        assert_eq!(
            at(&["PingRequest", "GetText"]).as_deref(),
            Some("PingRequest")
        );
        assert_eq!(
            at(&["PingRequest_Inner"]).as_deref(),
            Some("PingRequest.Inner")
        );
        assert_eq!(
            at(&["PingRequest_Inner_Deeper"]).as_deref(),
            Some("PingRequest.Inner")
        );
        assert_eq!(at(&["PingRequestSchema"]).as_deref(), Some("PingRequest"));
        assert_eq!(at(&["PingServiceClient"]).as_deref(), Some("PingService"));
        assert_eq!(
            at(&["NewPingServiceClient"]).as_deref(),
            Some("PingService")
        );
        assert_eq!(
            at(&["add_PingServiceServicer_to_server"]).as_deref(),
            Some("PingService")
        );
        assert_eq!(
            at(&["PingServiceClient", "Ping"]).as_deref(),
            Some("PingService.Ping")
        );
        assert_eq!(
            at(&["PingServiceClient", "Close"]).as_deref(),
            Some("PingService")
        );
        assert_eq!(
            at(&["PingService", "pingStream"]).as_deref(),
            Some("PingService.PingStream")
        );
        assert_eq!(
            at(&["PingService", "Pingstream"]).as_deref(),
            Some("PingService")
        );
        assert_eq!(
            at(&["PingService", "_ping"]).as_deref(),
            Some("PingService")
        );
        assert_eq!(
            at(&["PingServicePingProcedure"]).as_deref(),
            Some("PingService.Ping")
        );
        assert_eq!(
            at(&["PingServicePingStreamProcedure"]).as_deref(),
            Some("PingService.PingStream")
        );
        assert_eq!(at(&["Kind_KIND_ROUND"]).as_deref(), Some("Kind"));
        assert_eq!(at(&["Pingback"]), None);
        assert_eq!(at(&["NewPingback"]), None);
        assert_eq!(at(&["File_ping_proto"]), None);
        assert_eq!(at(&[]), None);
    }

    #[test]
    fn a_generated_name_is_the_part_itself_only_where_it_names_it_whole() {
        let list = vec![
            vec!["PingRequest"],
            vec!["PingRequest", "Inner"],
            vec!["PingService"],
            vec!["PingService", "Ping"],
        ];
        let parts = Names::new(&list);
        let itself = |names: &[&str]| named(&parts, names).map(|(_, itself)| itself);
        assert_eq!(itself(&["PingRequest"]), Some(true));
        assert_eq!(itself(&["PingRequest_Inner"]), Some(true));
        assert_eq!(itself(&["PingServiceClient", "Ping"]), Some(true));
        assert_eq!(itself(&["PingRequest", "GetText"]), Some(false));
        assert_eq!(itself(&["PingRequestSchema"]), Some(false));
        assert_eq!(itself(&["PingRequest_Inner_Deeper"]), Some(false));
        assert_eq!(itself(&["PingServiceClient"]), Some(false));
        assert_eq!(itself(&["PingServicePingProcedure"]), Some(false));
        assert_eq!(itself(&["NewPingService"]), Some(false));
    }
}
