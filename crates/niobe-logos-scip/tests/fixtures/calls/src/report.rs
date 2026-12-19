// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Reports, which name the shapes only through the facade.

use crate::facade::{Shape, Square};

/// A square of side three.
pub fn build() -> Square {
    Square::new(3)
}

/// The area of `square`, asked of the value.
pub fn describe(square: &Square) -> u32 {
    square.area()
}
