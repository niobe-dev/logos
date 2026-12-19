// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A crate of shapes, read by the syntax tier's tests.

pub mod read;

use std::fmt;

/// The most sides a shape may have.
pub const MOST: u32 = 12;

/// A plain shape.
#[derive(Debug, Clone)]
pub struct Square {
    /// How long each side is.
    pub side: u32,
}

impl Square {
    /// A square of `side`.
    pub fn new(side: u32) -> Self {
        Self { side }
    }

    pub fn area(&self) -> u32 {
        fn times(a: u32, b: u32) -> u32 {
            a * b
        }
        times(self.side, self.side)
    }
}

impl fmt::Display for Square {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "square of {}", self.side)
    }
}

pub trait Shape {
    const SIDES: u32;
    fn area(&self) -> u32;
    fn twice(&self) -> u32 {
        self.area() * 2
    }
}

impl Shape for Square {
    const SIDES: u32 = 4;
    fn area(&self) -> u32 {
        Square::area(self)
    }
}

pub enum Kind {
    Flat,
    Solid,
}

pub union Bits {
    whole: u32,
    half: [u16; 2],
}

pub type Pair = (Square, Square);

pub struct Wrap<T>(pub T);

impl<T: Clone> Wrap<T> {
    pub fn get(&self) -> T {
        self.0.clone()
    }
}

macro_rules! side {
    ($s:expr) => {
        $s.side
    };
}

pub fn free() -> u32 {
    side!(Square::new(2))
}

mod inner {
    pub fn deep() {}

    pub mod again {
        pub struct Bottom;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::free(), 2);
    }
}
