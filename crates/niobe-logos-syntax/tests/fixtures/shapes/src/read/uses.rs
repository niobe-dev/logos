// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Uses of the crate's parts, each worked out by hand in the README.

use super::super::Kind;
use crate::inner::{again::Bottom as Floor, deep};
use std::fmt::Write;

/// Makes a square, using a part by each rule.
pub fn make(kind: Kind) -> crate::Square {
    deep();
    let _floor: Option<Floor> = None;
    helper(kind);
    crate::Square::new(2)
}

fn helper(_: Kind) {
    let mut text = String::new();
    let _ = write!(text, "{}", 1);
    let _ = super::super::free();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn made() {
        make(Kind::Flat);
    }
}
