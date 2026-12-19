// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What others keep in a record beside Logos's own keys: one table under
//! `[x.<namespace>]` each, of keys and the values a fact holds.

use std::collections::BTreeMap;

use niobe_logos_core::Label;
use niobe_logos_core::fact::{FactError, LIST, Namespace, Scalar, TEXT_VALUE, Value};
use niobe_logos_core::text::Bound;

/// How far a text value in a namespaced table may run: as a fact's.
pub const EXTENSION_TEXT: Bound = Bound::Lines(TEXT_VALUE);

/// The tables a record keeps under `[x.<namespace>]`, kept as given and read
/// back unchanged; Logos interprets none of it and sums none of it.
///
/// Keys are held in order, so a record written twice is written alike.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extensions(BTreeMap<Namespace, BTreeMap<Label, Value>>);

impl Extensions {
    /// No tables.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps `value` under `key` in `namespace`'s table, replacing what the
    /// key held; refused where a text runs past [`EXTENSION_TEXT`] or a list
    /// holds more than a fact's [`LIST`].
    pub fn insert(
        &mut self,
        namespace: Namespace,
        key: Label,
        value: Value,
    ) -> Result<(), FactError> {
        match &value {
            Value::One(one) => within(one)?,
            Value::List(many) if many.len() > LIST => return Err(FactError::TooMany),
            Value::List(many) => many.iter().try_for_each(within)?,
        }
        self.0.entry(namespace).or_default().insert(key, value);
        Ok(())
    }

    /// What `key` holds in `namespace`'s table.
    #[must_use]
    pub fn get(&self, namespace: &Namespace, key: &Label) -> Option<&Value> {
        self.0.get(namespace)?.get(key)
    }

    /// Each namespace's table, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&Namespace, &BTreeMap<Label, Value>)> {
        self.0.iter()
    }

    /// Whether no table is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Refuses a text past [`EXTENSION_TEXT`].
fn within(scalar: &Scalar) -> Result<(), FactError> {
    match scalar {
        Scalar::Text(text) if text.as_str().len() > TEXT_VALUE => Err(FactError::TextTooLong),
        Scalar::Text(_) | Scalar::Integer(_) | Scalar::Flag(_) => Ok(()),
    }
}
