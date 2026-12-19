// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

use crate::Square;

impl Square {
    pub fn read(&self) -> u32 {
        self.side
    }
}

pub mod uses;
