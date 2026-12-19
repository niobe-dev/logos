// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! When something happened.
//!
//! Nothing in this crate reads the clock: a time is handed in by whoever saw
//! the thing happen, so the same input always gives the same facts.

/// A moment, as milliseconds since 1970-01-01T00:00:00Z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    /// The moment `millis` milliseconds after the epoch, or before it where
    /// negative.
    #[must_use]
    pub const fn from_millis(millis: i64) -> Self {
        Self(millis)
    }

    /// Milliseconds since the epoch.
    #[must_use]
    pub const fn millis(self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::Timestamp;

    #[test]
    fn a_moment_reads_back_as_it_was_made_and_orders_by_time() {
        let earlier = Timestamp::from_millis(1_766_000_000_000);
        let later = Timestamp::from_millis(1_766_000_000_001);
        assert_eq!(earlier.millis(), 1_766_000_000_000);
        assert!(earlier < later);
    }
}
