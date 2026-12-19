// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A list that holds at least one thing.

/// At least one `T`, in order: where an empty list would be a state with no
/// meaning, such as the candidates of an ambiguous match.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonEmpty<T> {
    first: T,
    rest: Vec<T>,
}

impl<T> NonEmpty<T> {
    /// A list of `first` alone.
    #[must_use]
    pub const fn one(first: T) -> Self {
        Self {
            first,
            rest: Vec::new(),
        }
    }

    /// The things in `all`, in order, or `None` where there are none.
    #[must_use]
    pub fn from_vec(all: Vec<T>) -> Option<Self> {
        let mut all = all.into_iter();
        let first = all.next()?;
        Some(Self {
            first,
            rest: all.collect(),
        })
    }

    /// The first thing.
    #[must_use]
    pub const fn first(&self) -> &T {
        &self.first
    }

    /// The last thing, which is the first where there is one.
    #[must_use]
    pub fn last(&self) -> &T {
        self.rest.last().unwrap_or(&self.first)
    }

    /// How many things there are, never 0.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rest.len().saturating_add(1)
    }

    /// Never true: here so that a list type reads as one.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// The things, in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.first).chain(self.rest.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::NonEmpty;

    #[test]
    fn an_empty_list_cannot_be_made_and_any_other_keeps_its_order() {
        assert_eq!(NonEmpty::<u8>::from_vec(Vec::new()), None);
        let three = NonEmpty::from_vec(vec![3, 1, 2]).expect("three things");
        assert_eq!(three.first(), &3);
        assert_eq!(three.last(), &2);
        assert_eq!(NonEmpty::one(7).last(), &7);
        assert_eq!(three.len(), 3);
        assert_eq!(three.iter().copied().collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!(NonEmpty::one(7).len(), 1);
    }
}
