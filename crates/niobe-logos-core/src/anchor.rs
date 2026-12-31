// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Where a record holds on to the code, and whether the code it held on to
//! is still the same.
//!
//! A record is about a part as it stood: the hashes of what it is written
//! as — a function's or type's signature and body, a file's or namespace's
//! public surface — taken at the commit checked out. Read later against an index, the anchor
//! says whether that part is as it was, changed, moved or gone. With no
//! index to read against there is no answer, which a caller holds as `None`
//! and never as fresh.

use std::fmt;

use crate::ids::{CommitId, Sha256};
use crate::node::NodeId;
use crate::non_empty::NonEmpty;
use crate::symbol::Descriptor;

/// Which part of a node an anchor holds, with the hashes of its normalised
/// tokens; a folder, which has no tokens, is held by its path alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// A function or a type, whole: its signature with its attributes and
    /// without its own name, which its node already says, so that it is
    /// found again under another; and its body, where it has one.
    Item {
        /// The signature's hash.
        signature: Sha256,
        /// The body's hash; `None` where it has none, as a unit struct or a
        /// trait's method declaration has none.
        body: Option<Sha256>,
    },
    /// The signatures of a file's or namespace's public items.
    Surface(Sha256),
    /// A folder, or a file the index does not read, by its path.
    Path,
}

impl Part {
    /// The part's name as a record writes it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Item { .. } => "item",
            Self::Surface(_) => "surface",
            Self::Path => "path",
        }
    }
}

/// A part of a node, as it stood when it was held, and the commit then
/// checked out where there was one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    node: NodeId,
    part: Part,
    commit: Option<CommitId>,
}

impl Anchor {
    /// An anchor on `part` of `node` at `commit`, none before the first and
    /// where there is no repository, where the part is one the
    /// node has: a surface or a path for a file or folder, a surface for a
    /// namespace, the item itself for a type or function.
    pub fn new(node: NodeId, part: Part, commit: Option<CommitId>) -> Result<Self, AnchorError> {
        if !fits(&node, &part) {
            return Err(AnchorError::Unfit { part: part.name() });
        }
        Ok(Self { node, part, commit })
    }

    /// The node held.
    #[must_use]
    pub const fn node(&self) -> &NodeId {
        &self.node
    }

    /// The part of it held, with its hash.
    #[must_use]
    pub const fn part(&self) -> &Part {
        &self.part
    }

    /// The commit checked out when it was held, where one was.
    #[must_use]
    pub const fn commit(&self) -> Option<&CommitId> {
        self.commit.as_ref()
    }

    /// How the part stands now, by what an index sees of it.
    #[must_use]
    pub fn freshness(&self, seen: &Seen) -> Freshness {
        match seen {
            Seen::Here(now) => compared(&self.part, now),
            Seen::Elsewhere(found) if found.len() == 1 => Freshness::Moved(found.first().clone()),
            Seen::Elsewhere(found) => Freshness::Ambiguous(found.clone()),
            Seen::Nowhere => Freshness::Gone,
        }
    }
}

/// What an index sees now of an anchor's part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// The node is still there, read now as this part.
    Here(Part),
    /// The node is gone from its id, and its part's hash was found at these
    /// nodes instead.
    Elsewhere(NonEmpty<NodeId>),
    /// The node is gone and its part's hash is found nowhere.
    Nowhere,
}

/// How an anchor's part stands now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Freshness {
    /// As it was.
    Fresh,
    /// Its signature, or a surface's public signatures, changed.
    SignatureChanged,
    /// Its body changed.
    BodyChanged,
    /// Gone from its id and found, unchanged, at one other.
    Moved(NodeId),
    /// Gone, and found nowhere.
    Gone,
    /// Gone from its id and found, unchanged, at several others, so which
    /// it became is not known.
    Ambiguous(NonEmpty<NodeId>),
    /// Still there, but read now as a part of another kind, as a file the
    /// index no longer reads is, so it cannot be compared.
    Unread,
}

/// How the part `was` stands against what its node is read as `now`.
fn compared(was: &Part, now: &Part) -> Freshness {
    match (was, now) {
        (Part::Path, _) => Freshness::Fresh,
        (
            Part::Item { signature, body },
            Part::Item {
                signature: signature_now,
                body: body_now,
            },
        ) => match (signature == signature_now, body == body_now) {
            (false, _) => Freshness::SignatureChanged,
            (true, false) => Freshness::BodyChanged,
            (true, true) => Freshness::Fresh,
        },
        (Part::Surface(surface), Part::Surface(surface_now)) => match surface == surface_now {
            true => Freshness::Fresh,
            false => Freshness::SignatureChanged,
        },
        (
            Part::Item { .. } | Part::Surface(_),
            Part::Item { .. } | Part::Surface(_) | Part::Path,
        ) => Freshness::Unread,
    }
}

/// Why an anchor could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorError {
    /// The part is not one the node has.
    Unfit {
        /// The part's name.
        part: &'static str,
    },
}

impl fmt::Display for AnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unfit { part } => write!(f, "the node has no {part} to anchor to"),
        }
    }
}

impl std::error::Error for AnchorError {}

/// Whether a node named `node` has `part`, from its id alone: a path names a
/// folder or a file, and a symbol's last descriptor says what it is.
fn fits(node: &NodeId, part: &Part) -> bool {
    match node {
        NodeId::Path(_) => matches!(part, Part::Surface(_) | Part::Path),
        NodeId::Symbol(symbol) => match symbol.descriptors().last() {
            Descriptor::Namespace(_) => matches!(part, Part::Surface(_)),
            Descriptor::Type(_) | Descriptor::Method { .. } => matches!(part, Part::Item { .. }),
            Descriptor::Term(_)
            | Descriptor::TypeParameter(_)
            | Descriptor::Parameter(_)
            | Descriptor::Meta(_)
            | Descriptor::Macro(_) => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Anchor, AnchorError, Freshness, Part, Seen};
    use crate::ids::{CommitId, Sha256};
    use crate::node::NodeId;
    use crate::non_empty::NonEmpty;
    use crate::path::RepoPath;
    use crate::symbol::Symbol;

    fn path(written: &str) -> NodeId {
        NodeId::Path(RepoPath::new(written).expect("a plain path"))
    }

    fn symbol(written: &str) -> NodeId {
        NodeId::from(Symbol::parse(written).expect("a symbol in the form"))
    }

    fn commit() -> CommitId {
        CommitId::new(&"ab".repeat(20)).expect("forty hex digits")
    }

    const fn hash(byte: u8) -> Sha256 {
        Sha256::from_bytes([byte; 32])
    }

    const fn item(signature: u8, body: Option<u8>) -> Part {
        Part::Item {
            signature: hash(signature),
            body: match body {
                Some(byte) => Some(hash(byte)),
                None => None,
            },
        }
    }

    fn anchor(node: &NodeId, part: Part) -> Anchor {
        Anchor::new(node.clone(), part, Some(commit())).expect("the part fits the node")
    }

    #[test]
    fn each_kind_of_node_is_held_by_the_parts_it_has() {
        let function = symbol("cargo example . header/read().");
        let kind = symbol("cargo example . header/Header#");
        let namespace = symbol("cargo example . header/");
        let file = path("src/header.rs");
        let fits = [
            (&function, item(1, Some(2)), true),
            (&function, item(1, None), true),
            (&function, Part::Surface(hash(1)), false),
            (&function, Part::Path, false),
            (&kind, item(1, Some(2)), true),
            (&namespace, Part::Surface(hash(1)), true),
            (&namespace, item(1, None), false),
            (&namespace, Part::Path, false),
            (&file, Part::Surface(hash(1)), true),
            (&file, Part::Path, true),
            (&file, item(1, None), false),
            (
                &symbol("cargo example . header/LIMIT."),
                item(1, Some(2)),
                false,
            ),
        ];
        for (node, part, fit) in fits {
            let made = Anchor::new(node.clone(), part, Some(commit()));
            let expected = if fit {
                Ok(())
            } else {
                Err(AnchorError::Unfit { part: part.name() })
            };
            assert_eq!(made.map(|_| ()), expected, "{node} {part:?}");
        }
    }

    #[test]
    fn a_part_hashing_as_it_did_is_fresh_and_one_hashing_otherwise_says_which_changed() {
        let function = symbol("cargo example . header/read().");
        let held = anchor(&function, item(1, Some(2)));
        let read = |now: Part| held.freshness(&Seen::Here(now));
        assert_eq!(read(item(1, Some(2))), Freshness::Fresh);
        assert_eq!(read(item(1, Some(3))), Freshness::BodyChanged);
        assert_eq!(read(item(1, None)), Freshness::BodyChanged);
        assert_eq!(read(item(3, Some(2))), Freshness::SignatureChanged);
        assert_eq!(read(item(3, Some(3))), Freshness::SignatureChanged);
        let declared = anchor(&function, item(1, None));
        assert_eq!(
            declared.freshness(&Seen::Here(item(1, Some(2)))),
            Freshness::BodyChanged
        );
        let surface = anchor(&path("src/header.rs"), Part::Surface(hash(1)));
        assert_eq!(
            surface.freshness(&Seen::Here(Part::Surface(hash(1)))),
            Freshness::Fresh
        );
        assert_eq!(
            surface.freshness(&Seen::Here(Part::Surface(hash(2)))),
            Freshness::SignatureChanged
        );
        assert_eq!(
            surface.freshness(&Seen::Here(Part::Path)),
            Freshness::Unread
        );
        let folder = anchor(&path("src"), Part::Path);
        assert_eq!(folder.freshness(&Seen::Here(Part::Path)), Freshness::Fresh);
    }

    #[test]
    fn a_part_gone_from_its_node_is_moved_ambiguous_or_gone_by_where_it_is_found() {
        let function = symbol("cargo example . header/read().");
        let held = anchor(&function, item(1, Some(2)));
        let one = symbol("cargo example . record/read().");
        let two = symbol("cargo example . store/read().");
        assert_eq!(
            held.freshness(&Seen::Elsewhere(NonEmpty::one(one.clone()))),
            Freshness::Moved(one.clone())
        );
        let both = NonEmpty::from_vec(vec![one, two]).expect("two nodes");
        assert_eq!(
            held.freshness(&Seen::Elsewhere(both.clone())),
            Freshness::Ambiguous(both)
        );
        assert_eq!(held.freshness(&Seen::Nowhere), Freshness::Gone);
    }
}
