// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The one shape there is.

use super::Shape;

/// A square, by the length of its side.
pub struct Square {
    /// How long each side is.
    pub side: u32,
}

impl Square {
    /// A square with sides of `side`.
    pub fn new(side: u32) -> Self {
        Self { side }
    }
}

impl Shape for Square {
    fn area(&self) -> u32 {
        self.side * self.side
    }

    fn sides() -> u32 {
        4
    }
}
