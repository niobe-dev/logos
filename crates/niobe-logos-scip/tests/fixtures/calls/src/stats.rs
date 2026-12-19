// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Sums over shapes, by their kind and by the trait alone.

use crate::geometry::square::Square;
use crate::geometry::{Shape, total};

/// The squares added up through the generic sum.
pub fn of_squares(all: &[Square]) -> u32 {
    total(all)
}

/// The largest area among shapes of any kind.
pub fn largest(all: &[&dyn Shape]) -> u32 {
    all.iter().map(|one| one.area()).max().unwrap_or(0)
}
