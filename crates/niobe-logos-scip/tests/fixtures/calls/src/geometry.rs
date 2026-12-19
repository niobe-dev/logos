// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a shape is, and a sum over shapes of any one kind.

pub mod square;

/// Anything with an area and a number of sides.
pub trait Shape {
    /// How much room it takes.
    fn area(&self) -> u32;

    /// How many sides every shape of the kind has.
    fn sides() -> u32
    where
        Self: Sized;
}

/// The areas of `all` added up, and the sides of one of them.
pub fn total<T: Shape>(all: &[T]) -> u32 {
    let areas: u32 = all.iter().map(|one| one.area()).sum();
    areas + T::sides()
}
