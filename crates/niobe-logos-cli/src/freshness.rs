// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How the parts a record holds stand against the code as the index reads
//! it now.
//!
//! A part still at its node is read as that node's part now, compared hash
//! for hash; one gone from its node is looked for by its hashes among every
//! other node's — a function renamed or moved to another file with nothing
//! else changed is found, and one found at several nodes is ambiguous
//! rather than guessed. A folder, or a file the index does not read, is
//! held by its path and asked of the disk. Nothing here is a guess at
//! freshness: what cannot be compared is read as not compared, never as
//! fresh.
//!
//! What is compared is the part's own tokens: a change around it — an impl
//! block's bounds, an import that makes a name it uses mean another — is
//! not a change to it.

use std::collections::HashMap;

use niobe_logos_core::{Anchor, NodeId, NonEmpty, Part, RepoPath, Seen};
use niobe_logos_syntax::{FileItems, Item};

use crate::anchoring::OnDisk;

/// Every part the index reads now, by its node and by its hashes.
#[derive(Debug, Clone, Default)]
pub struct Now {
    by_node: HashMap<NodeId, Part>,
    by_hashes: HashMap<Part, Vec<NodeId>>,
}

impl Now {
    /// The parts of `files`: each file by its surface, and each of its
    /// items by the hashes a decision holds it by. A node read twice keeps
    /// the part it was read as first, as the index keeps the first of a
    /// name written twice.
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a RepoPath, &'a FileItems)>) -> Self {
        let mut now = Self::default();
        for (path, file) in files {
            now.add(NodeId::Path(path.clone()), Part::Surface(*file.surface()));
            for item in file.items() {
                now.add(NodeId::from(item.symbol().clone()), held(item));
            }
        }
        now
    }

    fn add(&mut self, node: NodeId, part: Part) {
        if self.by_node.contains_key(&node) {
            return;
        }
        self.by_hashes.entry(part).or_default().push(node.clone());
        self.by_node.insert(node, part);
    }

    /// What is seen now of `anchor`'s part; what is at a path the index
    /// reads no file for is asked of `on_disk`.
    pub fn seen(&self, anchor: &Anchor, on_disk: impl Fn(&RepoPath) -> OnDisk) -> Seen {
        let node = anchor.node();
        if let Some(part) = self.by_node.get(node) {
            return Seen::Here(*part);
        }
        if let NodeId::Path(path) = node {
            match on_disk(path) {
                OnDisk::Folder | OnDisk::File => return Seen::Here(Part::Path),
                OnDisk::Nothing => {}
            }
        }
        let found = match anchor.part() {
            Part::Item { .. } | Part::Surface(_) => self
                .by_hashes
                .get(anchor.part())
                .map(|nodes| nodes.iter().filter(|at| *at != node).cloned().collect())
                .unwrap_or_default(),
            Part::Path => Vec::new(),
        };
        NonEmpty::from_vec(found).map_or(Seen::Nowhere, Seen::Elsewhere)
    }
}

/// An item, by the hashes a decision holds it by: a namespace by its
/// surface, a function or a type by its signature and body.
#[must_use]
pub fn held(item: &Item) -> Part {
    match item.surface_hash() {
        Some(surface) => Part::Surface(*surface),
        None => Part::Item {
            signature: *item.signature_hash(),
            body: item.body_hash().copied(),
        },
    }
}

#[cfg(test)]
mod tests {
    use niobe_logos_core::{CommitId, Freshness};
    use niobe_logos_syntax::read_rust;

    use super::*;

    fn path(written: &str) -> RepoPath {
        RepoPath::new(written).expect("a path")
    }

    fn file(source: &str) -> FileItems {
        read_rust(source, "example", &["header"]).expect("the source reads")
    }

    fn anchor_on(files: &[(RepoPath, FileItems)], node: &str) -> Anchor {
        let commit = CommitId::new(&"a".repeat(40)).expect("40 hex digits");
        let item = files
            .iter()
            .flat_map(|(_, items)| items.items())
            .find(|item| item.symbol().to_string() == node)
            .expect("the part is read");
        Anchor::new(
            NodeId::from(item.symbol().clone()),
            held(item),
            Some(commit),
        )
        .expect("it fits")
    }

    fn read(now: &Now, anchor: &Anchor) -> Freshness {
        anchor.freshness(&now.seen(anchor, |_| OnDisk::Nothing))
    }

    #[test]
    fn a_node_read_twice_is_held_as_it_was_read_first_and_found_once() {
        let first = [
            (path("src/header.rs"), file("pub fn open() { 1 }\n")),
            (path("src/other.rs"), file("pub fn open() { 2 }\n")),
        ];
        let now = Now::new(first.iter().map(|(at, items)| (at, items)));
        let held = anchor_on(&first[..1], "cargo example . header/open().");
        assert_eq!(read(&now, &held), Freshness::Fresh);
        let renamed = [(path("src/header.rs"), file("pub fn shut() { 1 }\n"))];
        let gone = anchor_on(&first[1..], "cargo example . header/open().");
        let now = Now::new(renamed.iter().map(|(at, items)| (at, items)));
        assert_eq!(
            read(&now, &held),
            Freshness::Moved(NodeId::from(
                niobe_logos_core::Symbol::parse("cargo example . header/shut().")
                    .expect("a symbol")
            ))
        );
        assert_eq!(read(&now, &gone), Freshness::Gone);
    }

    #[test]
    fn a_path_is_asked_of_the_disk_where_the_index_reads_no_file_there() {
        let commit = CommitId::new(&"a".repeat(40)).expect("40 hex digits");
        let folder = Anchor::new(NodeId::Path(path("src")), Part::Path, Some(commit.clone()))
            .expect("a folder by its path");
        let surface = Anchor::new(
            NodeId::Path(path("src/header.rs")),
            Part::Surface(*file("pub fn open() {}\n").surface()),
            Some(commit),
        )
        .expect("a file by its surface");
        let now = Now::default();
        let there = |_: &RepoPath| OnDisk::File;
        assert_eq!(
            folder.freshness(&now.seen(&folder, there)),
            Freshness::Fresh
        );
        assert_eq!(
            surface.freshness(&now.seen(&surface, there)),
            Freshness::Unread
        );
        assert_eq!(read(&now, &folder), Freshness::Gone);
        assert_eq!(read(&now, &surface), Freshness::Gone);
    }
}
