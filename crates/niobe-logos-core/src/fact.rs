// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A fact about a part of the code: the shape every facet is stored in, so
//! that data of a kind Logos does not know can be stored beside its own.
//!
//! Logos's own facets are facts in the `logos` namespace, written by Logos
//! alone. A fact in any other namespace is kept and read back as it was
//! given, and summed nowhere: Logos cannot know whether adding two of them
//! means anything, so a `Fact` is no [`Total`](crate::node::Total).

use std::fmt;

use crate::label::{Label, LabelError};
use crate::node::NodeId;
use crate::provenance::Provenance;
use crate::text::Text;
use crate::time::Timestamp;

/// The namespace Logos's own facets are stored in.
pub const LOGOS: &str = "logos";

/// A text value: at most this many bytes.
pub const TEXT_VALUE: usize = 4 * 1024;

/// A list value: at most this many items.
pub const LIST: usize = 64;

/// Whose keys a fact's key is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Namespace(Label);

impl Namespace {
    /// A namespace of one's own: any label but [`LOGOS`], whose keys Logos
    /// alone writes.
    pub fn new(name: &str) -> Result<Self, NamespaceError> {
        let label = Label::new(name).map_err(NamespaceError::Label)?;
        if label.as_str() == LOGOS {
            return Err(NamespaceError::Logos);
        }
        Ok(Self(label))
    }

    /// The namespace of Logos's own facets.
    #[must_use]
    pub fn logos() -> Self {
        Self(Label::fixed(LOGOS))
    }

    /// Whether this is Logos's own namespace.
    #[must_use]
    pub fn is_logos(&self) -> bool {
        self.0.as_str() == LOGOS
    }

    /// The namespace's name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Why a namespace could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamespaceError {
    /// The name is not a label.
    Label(LabelError),
    /// The name is Logos's own.
    Logos,
}

impl fmt::Display for NamespaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Label(error) => write!(f, "a namespace is a label: {error:?}"),
            Self::Logos => write!(f, "the {LOGOS} namespace is written by Logos alone"),
        }
    }
}

impl std::error::Error for NamespaceError {}

/// One value a fact holds, or one item of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scalar {
    /// Text, at most [`TEXT_VALUE`] bytes.
    Text(Text),
    /// A whole number.
    Integer(i64),
    /// Yes or no.
    Flag(bool),
}

/// What a fact holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// One value.
    One(Scalar),
    /// At most [`LIST`] values, in order.
    List(Vec<Scalar>),
}

/// A fact about a part of the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    subject: NodeId,
    namespace: Namespace,
    key: Label,
    value: Value,
    provenance: Provenance,
    at: Timestamp,
}

impl Fact {
    /// A fact that `subject`'s `key`, in `namespace`, holds `value`, known
    /// as `provenance` says, at `at`; refused where the value is past its
    /// bounds.
    pub fn new(
        subject: NodeId,
        namespace: Namespace,
        key: Label,
        value: Value,
        provenance: Provenance,
        at: Timestamp,
    ) -> Result<Self, FactError> {
        match &value {
            Value::One(one) => within(one)?,
            Value::List(many) if many.len() > LIST => return Err(FactError::TooMany),
            Value::List(many) => many.iter().try_for_each(within)?,
        }
        Ok(Self {
            subject,
            namespace,
            key,
            value,
            provenance,
            at,
        })
    }

    /// The part the fact is about.
    #[must_use]
    pub const fn subject(&self) -> &NodeId {
        &self.subject
    }

    /// Whose key it is.
    #[must_use]
    pub const fn namespace(&self) -> &Namespace {
        &self.namespace
    }

    /// The key.
    #[must_use]
    pub const fn key(&self) -> &Label {
        &self.key
    }

    /// What it holds.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// How it is known.
    #[must_use]
    pub const fn provenance(&self) -> Provenance {
        self.provenance
    }

    /// When.
    #[must_use]
    pub const fn at(&self) -> Timestamp {
        self.at
    }
}

/// Refuses a text past [`TEXT_VALUE`].
fn within(scalar: &Scalar) -> Result<(), FactError> {
    match scalar {
        Scalar::Text(text) if text.as_str().len() > TEXT_VALUE => Err(FactError::TextTooLong),
        Scalar::Text(_) | Scalar::Integer(_) | Scalar::Flag(_) => Ok(()),
    }
}

/// Why a fact's value could not be held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactError {
    /// A text, alone or in a list, longer than [`TEXT_VALUE`] bytes.
    TextTooLong,
    /// A list of more than [`LIST`] values.
    TooMany,
}

impl fmt::Display for FactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TextTooLong => write!(f, "a text value is longer than {TEXT_VALUE} bytes"),
            Self::TooMany => write!(f, "a list holds more than {LIST} values"),
        }
    }
}

impl std::error::Error for FactError {}

#[cfg(test)]
mod tests {
    use super::{Fact, FactError, LIST, Namespace, NamespaceError, Scalar, TEXT_VALUE, Value};
    use crate::label::Label;
    use crate::node::NodeId;
    use crate::path::RepoPath;
    use crate::provenance::Provenance;
    use crate::text::{Bound, Text};
    use crate::time::Timestamp;

    fn subject() -> NodeId {
        NodeId::Path(RepoPath::new("src/lib.rs").expect("a plain path"))
    }

    fn key(name: &str) -> Label {
        Label::new(name).expect("a plain label")
    }

    fn text(written: &str) -> Scalar {
        Scalar::Text(Text::new(written, Bound::Lines(1 << 20)).expect("plain text"))
    }

    fn fact(namespace: Namespace, value: Value) -> Result<Fact, FactError> {
        Fact::new(
            subject(),
            namespace,
            key("owner-team"),
            value,
            Provenance::Asserted,
            Timestamp::from_millis(1_797_000_000_000),
        )
    }

    #[test]
    fn a_fact_in_a_namespace_logos_does_not_know_reads_back_as_given() {
        let acme = Namespace::new("acme").expect("a namespace of one's own");
        let value = Value::List(vec![
            text("compilers"),
            Scalar::Integer(-3),
            Scalar::Flag(true),
        ]);
        let stored = fact(acme.clone(), value.clone()).expect("within bounds");
        assert_eq!(stored.subject(), &subject());
        assert_eq!(stored.namespace(), &acme);
        assert!(!stored.namespace().is_logos());
        assert_eq!(stored.key().as_str(), "owner-team");
        assert_eq!(stored.value(), &value);
        assert_eq!(stored.provenance(), Provenance::Asserted);
        assert_eq!(stored.at(), Timestamp::from_millis(1_797_000_000_000));
    }

    #[test]
    fn logos_own_namespace_holds_to_the_rules_of_a_label() {
        assert_eq!(Label::new(super::LOGOS).ok(), Some(Namespace::logos().0));
    }

    #[test]
    fn no_namespace_from_outside_writes_logos_keys() {
        assert_eq!(Namespace::new("logos"), Err(NamespaceError::Logos));
        assert!(matches!(
            Namespace::new("Logos"),
            Err(NamespaceError::Label(_))
        ));
        assert!(matches!(Namespace::new(""), Err(NamespaceError::Label(_))));
        assert!(Namespace::new("logos-extra").is_ok());
        let own = Namespace::logos();
        assert!(own.is_logos());
        assert_eq!(own.as_str(), "logos");
    }

    #[test]
    fn a_value_past_its_bounds_is_refused() {
        let acme = || Namespace::new("acme").expect("a namespace of one's own");
        let longest = "a".repeat(TEXT_VALUE);
        assert!(fact(acme(), Value::One(text(&longest))).is_ok());
        let longer = format!("{longest}a");
        assert_eq!(
            fact(acme(), Value::One(text(&longer))).err(),
            Some(FactError::TextTooLong)
        );
        assert_eq!(
            fact(
                acme(),
                Value::List(vec![Scalar::Flag(false), text(&longer)])
            )
            .err(),
            Some(FactError::TextTooLong)
        );
        assert!(fact(acme(), Value::List(vec![Scalar::Integer(1); LIST])).is_ok());
        assert_eq!(
            fact(acme(), Value::List(vec![Scalar::Integer(1); LIST + 1])).err(),
            Some(FactError::TooMany)
        );
    }
}
