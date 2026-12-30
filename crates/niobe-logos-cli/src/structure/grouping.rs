// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Modules put into groups by the uses between them, where nobody wrote
//! which belong together: modules that use each other more than the rest do
//! end up in one group. What a quarter of the modules use says nothing of
//! which of them belong together, and nor does what uses a quarter of them,
//! so each of those two is a group of its own.
//!
//! Every step is in whole numbers and every tie goes to the first module,
//! so the same uses give the same groups.

use std::collections::BTreeMap;

/// The most rounds modules are moved in; each round that moves one raises
/// the measure, and a few rounds settle it.
const ROUNDS: usize = 32;

/// Modules put into groups.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Groups {
    /// The groups, each its modules in order: first those that use a
    /// quarter of the others, then those a quarter of the others use.
    pub together: Vec<Vec<usize>>,
    /// The modules that belong with no other.
    pub alone: Vec<usize>,
}

/// `modules` modules, joined by `uses` from the first of a pair to the
/// second, put into groups, every module in one.
pub fn grouped(modules: usize, uses: &BTreeMap<(usize, usize), u64>) -> Groups {
    let mut used_by = vec![0_usize; modules];
    let mut uses_of = vec![0_usize; modules];
    for &(from, to) in uses.keys() {
        if let Some(count) = uses_of.get_mut(from) {
            *count = count.saturating_add(1);
        }
        if let Some(count) = used_by.get_mut(to) {
            *count = count.saturating_add(1);
        }
    }
    let many = |count: usize| count.saturating_mul(4) > modules;
    let base: Vec<usize> = (0..modules).filter(|&one| many(used_by[one])).collect();
    let top: Vec<usize> = (0..modules)
        .filter(|&one| many(uses_of[one]) && !many(used_by[one]))
        .collect();
    let between: Vec<usize> = (0..modules)
        .filter(|&one| !many(used_by[one]) && !many(uses_of[one]))
        .collect();
    let mut together = vec![top, base];
    let mut alone = Vec::new();
    for group in joined(&between, uses, modules) {
        match group.as_slice() {
            [one] => alone.push(*one),
            _ => together.push(group),
        }
    }
    together.retain(|group| !group.is_empty());
    Groups { together, alone }
}

/// `between` in the groups that moving each to the one it is joined to most,
/// over what chance would join it to, settles on; then the groups so found
/// moved the same way, until none joins another; then each one again, since
/// one that joined before the groups were there may belong in another.
fn joined(
    between: &[usize],
    uses: &BTreeMap<(usize, usize), u64>,
    modules: usize,
) -> Vec<Vec<usize>> {
    let mut place: Vec<Option<usize>> = vec![None; modules];
    for (at, &one) in between.iter().enumerate() {
        place[one] = Some(at);
    }
    let mut near: Vec<BTreeMap<usize, i64>> = vec![BTreeMap::new(); between.len()];
    for (&(from, to), &count) in uses {
        let (Some(from), Some(to)) = (place[from], place[to]) else {
            continue;
        };
        if from == to {
            continue;
        }
        // The first use says two modules belong together; the hundredth
        // says little more.
        let weight = i64::from(count.max(1).ilog2()).saturating_add(1);
        for (one, other) in [(from, to), (to, from)] {
            let held = near[one].entry(other).or_default();
            *held = held.saturating_add(weight);
        }
    }
    let degree: Vec<i64> = near
        .iter()
        .map(|near| near.values().copied().fold(0, i64::saturating_add))
        .collect();
    let all = degree.iter().copied().fold(0, i64::saturating_add).max(1);
    let found = together(&near, &degree, all);
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (&one, group) in between.iter().zip(settled(&near, &degree, all, found)) {
        groups.entry(group).or_default().push(one);
    }
    let mut groups: Vec<Vec<usize>> = groups.into_values().collect();
    groups.sort_unstable();
    groups
}

/// The group of each place `near` joins, the groups themselves joined while
/// that raises the measure.
fn together(near: &[BTreeMap<usize, i64>], degree: &[i64], all: i64) -> Vec<usize> {
    let mut found: Vec<usize> = (0..near.len()).collect();
    let (mut near, mut degree) = (near.to_vec(), degree.to_vec());
    loop {
        let settled = settled(&near, &degree, all, (0..near.len()).collect());
        let mut merged: BTreeMap<usize, usize> = BTreeMap::new();
        for &group in &settled {
            let next = merged.len();
            merged.entry(group).or_insert(next);
        }
        if merged.len() == near.len() {
            return found;
        }
        let into = |at: usize| merged[&settled[at]];
        let mut joined: Vec<BTreeMap<usize, i64>> = vec![BTreeMap::new(); merged.len()];
        let mut degrees = vec![0_i64; merged.len()];
        for (at, near) in near.iter().enumerate() {
            let to = into(at);
            degrees[to] = degrees[to].saturating_add(degree[at]);
            for (&other, &weight) in near.iter().filter(|(other, _)| into(**other) != to) {
                let held = joined[to].entry(into(other)).or_default();
                *held = held.saturating_add(weight);
            }
        }
        for group in &mut found {
            *group = into(*group);
        }
        (near, degree) = (joined, degrees);
    }
}

/// The group each of the places `near` joins settles in, moved one at a time
/// from the `group` it is in.
fn settled(
    near: &[BTreeMap<usize, i64>],
    degree: &[i64],
    all: i64,
    mut group: Vec<usize>,
) -> Vec<usize> {
    let mut held = vec![0_i64; near.len()];
    for (&group, &degree) in group.iter().zip(degree) {
        held[group] = held[group].saturating_add(degree);
    }
    for _ in 0..ROUNDS {
        let mut moved = false;
        for one in 0..near.len() {
            let here = group[one];
            held[here] = held[here].saturating_sub(degree[one]);
            let mut joins: BTreeMap<usize, i64> = BTreeMap::from([(here, 0)]);
            for (&other, &weight) in &near[one] {
                let sum = joins.entry(group[other]).or_default();
                *sum = sum.saturating_add(weight);
            }
            let score = |to: usize, weight: i64| {
                weight
                    .saturating_mul(all)
                    .saturating_sub(degree[one].saturating_mul(held[to]))
            };
            let mut best = (here, score(here, joins[&here]));
            for (&to, &weight) in &joins {
                let found = score(to, weight);
                if found > best.1 {
                    best = (to, found);
                }
            }
            group[one] = best.0;
            held[best.0] = held[best.0].saturating_add(degree[one]);
            moved |= best.0 != here;
        }
        if !moved {
            break;
        }
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twelve modules: 0 uses every other, every other uses 1, 2 to 5 use
    /// each other round, 6 to 9 do, and 10 and 11 use nothing else.
    fn uses() -> BTreeMap<(usize, usize), u64> {
        let mut uses = BTreeMap::new();
        for one in 1..12 {
            uses.insert((0, one), 3);
            if one > 1 {
                uses.insert((one, 1), 2);
            }
        }
        for ring in [[2, 3, 4, 5], [6, 7, 8, 9]] {
            for (at, one) in ring.iter().enumerate() {
                uses.insert((*one, ring[(at + 1) % 4]), 5);
            }
        }
        uses.insert((5, 6), 1);
        uses
    }

    #[test]
    fn modules_that_use_each_other_are_a_group_apart_from_what_all_of_them_use() {
        assert_eq!(
            grouped(12, &uses()),
            Groups {
                together: vec![vec![0], vec![1], vec![2, 3, 4, 5], vec![6, 7, 8, 9]],
                alone: vec![10, 11],
            }
        );
    }

    #[test]
    fn modules_each_using_the_next_two_of_seven_are_one_group_and_not_pairs() {
        let mut uses = BTreeMap::from([((0, 7), 3)]);
        for round in [0, 7] {
            for at in 0..7 {
                for next in [1, 2] {
                    uses.insert((round + at, round + (at + next) % 7), 3);
                }
            }
        }
        assert_eq!(
            grouped(14, &uses),
            Groups {
                together: vec![(0..7).collect(), (7..14).collect()],
                alone: Vec::new(),
            }
        );
    }

    #[test]
    fn every_module_is_in_one_group_whatever_uses_what() {
        let mut state = 7_u64;
        let mut next = |below: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(state >> 33).expect("31 bits") % below
        };
        for _ in 0..200 {
            let modules = next(40) + 1;
            let uses: BTreeMap<(usize, usize), u64> = (0..next(200))
                .map(|_| ((next(modules), next(modules)), next(900) as u64))
                .collect();
            let groups = grouped(modules, &uses);
            let mut all: Vec<usize> = groups
                .together
                .iter()
                .flatten()
                .chain(&groups.alone)
                .copied()
                .collect();
            all.sort_unstable();
            assert_eq!(all, (0..modules).collect::<Vec<_>>());
            assert_eq!(groups, grouped(modules, &uses));
        }
    }
}
