// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

/// A share of a whole as a percent, never past 100; a whole of nothing is
/// no share.
pub fn percent(part: u64, whole: u64) -> u64 {
    if whole == 0 {
        return 0;
    }
    (part.saturating_mul(100) / whole).min(100)
}

/// The width left once `used` is taken from `width`, never below nothing.
pub fn left(width: u16, used: u16) -> u16 {
    width.saturating_sub(used)
}
