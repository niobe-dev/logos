// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Which way a level's links go in its drawing. Parts are put in an order
//! that sends as few uses as it can against it — a part above the parts it
//! uses — and a link that still goes against the order rises in the
//! drawing. A link that goes with it but that a path through other such
//! links already shows is implied, and left out of the picture: the path
//! says the same and the picture keeps fewer lines.

use std::collections::BTreeSet;

/// A link between two parts of a level, by their places in it, and how
/// many uses it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Weighed {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) uses: u64,
}

/// Where each part stands and which links the drawing shows how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ordered {
    /// The parts, the first at the top.
    pub(crate) order: Vec<usize>,
    /// The links, by their place in the list given, that go against the
    /// order.
    pub(crate) rising: BTreeSet<usize>,
    /// The links that go with the order and that a path through other such
    /// links implies.
    pub(crate) implied: BTreeSet<usize>,
}

/// Rounds of moving one part at a time to where it sends the fewest uses
/// upward; a round that moves none ends it sooner.
const ROUNDS: usize = 8;

/// The order of `parts` parts joined by `links`: Eades' heuristic for the
/// fewest uses against it — parts nothing uses go first, parts that use
/// nothing last, otherwise the part that is used least for what it uses —
/// then each part moved where it costs least.
pub(crate) fn ordered(parts: usize, links: &[Weighed]) -> Ordered {
    let weight = weights(parts, links);
    let mut order = first_order(parts, &weight);
    for _ in 0..ROUNDS {
        if !moved_one_round(&mut order, &weight) {
            break;
        }
    }
    let mut place = vec![0; parts];
    for (at, &part) in order.iter().enumerate() {
        place[part] = at;
    }
    let rising: BTreeSet<usize> = links
        .iter()
        .enumerate()
        .filter(|(_, link)| place[link.from] > place[link.to])
        .map(|(index, _)| index)
        .collect();
    let implied = implied(parts, links, &rising);
    Ordered {
        order,
        rising,
        implied,
    }
}

/// The uses from each part to each other, summed where a level lists one
/// pair twice; a part's uses of itself count for nothing.
fn weights(parts: usize, links: &[Weighed]) -> Vec<Vec<u64>> {
    let mut weight = vec![vec![0u64; parts]; parts];
    for link in links.iter().filter(|link| link.from != link.to) {
        let cell = &mut weight[link.from][link.to];
        *cell = cell.saturating_add(link.uses);
    }
    weight
}

fn first_order(parts: usize, weight: &[Vec<u64>]) -> Vec<usize> {
    let mut left = Left::new(parts, weight);
    let (mut head, mut tail) = (Vec::new(), Vec::new());
    while !left.parts.is_empty() {
        let sinks: Vec<usize> = left.matching(|left, part| left.uses[part] == 0);
        if !sinks.is_empty() {
            for &part in &sinks {
                left.remove(part);
            }
            tail.splice(0..0, sinks);
            continue;
        }
        let sources: Vec<usize> = left.matching(|left, part| left.used[part] == 0);
        if !sources.is_empty() {
            for &part in &sources {
                left.remove(part);
            }
            head.extend(sources);
            continue;
        }
        let mut best: Option<(i128, usize)> = None;
        for &part in &left.parts {
            let gives = left.balance[part];
            if best.is_none_or(|(most, _)| gives > most) {
                best = Some((gives, part));
            }
        }
        if let Some((_, part)) = best {
            left.remove(part);
            head.push(part);
        }
    }
    head.extend(tail);
    head
}

/// The parts not yet ordered, each with how many of them it uses, how many
/// use it and the uses it gives them less those it takes, kept as parts
/// leave, so each step reads them rather than counting them again.
struct Left<'a> {
    weight: &'a [Vec<u64>],
    parts: BTreeSet<usize>,
    uses: Vec<usize>,
    used: Vec<usize>,
    balance: Vec<i128>,
}

impl<'a> Left<'a> {
    fn new(parts: usize, weight: &'a [Vec<u64>]) -> Self {
        let mut left = Self {
            weight,
            parts: (0..parts).collect(),
            uses: vec![0; parts],
            used: vec![0; parts],
            balance: vec![0; parts],
        };
        for (part, row) in weight.iter().enumerate() {
            for (other, &gives) in row.iter().enumerate() {
                if gives == 0 || other == part {
                    continue;
                }
                left.uses[part] += 1;
                left.used[other] += 1;
                left.balance[part] += i128::from(gives);
                left.balance[other] -= i128::from(gives);
            }
        }
        left
    }

    fn matching(&self, keep: impl Fn(&Self, usize) -> bool) -> Vec<usize> {
        self.parts
            .iter()
            .copied()
            .filter(|&part| keep(self, part))
            .collect()
    }

    fn remove(&mut self, gone: usize) {
        self.parts.remove(&gone);
        for &other in &self.parts {
            let (to_gone, from_gone) = (self.weight[other][gone], self.weight[gone][other]);
            self.uses[other] -= usize::from(to_gone > 0);
            self.used[other] -= usize::from(from_gone > 0);
            self.balance[other] -= i128::from(to_gone) - i128::from(from_gone);
        }
    }
}

/// Moves each part in turn to the place where the uses going up to it and
/// from it are fewest, the nearest such place where several tie; whether
/// any moved.
fn moved_one_round(order: &mut Vec<usize>, weight: &[Vec<u64>]) -> bool {
    let mut moved = false;
    let parts: Vec<usize> = order.clone();
    for part in parts {
        let Some(was) = order.iter().position(|&other| other == part) else {
            continue;
        };
        let mut rest = order.clone();
        rest.remove(was);
        let mut cost: i128 = rest
            .iter()
            .map(|&other| i128::from(weight[other][part]))
            .sum();
        let mut costs = vec![cost];
        for &other in &rest {
            cost += i128::from(weight[part][other]) - i128::from(weight[other][part]);
            costs.push(cost);
        }
        let best = (0..costs.len())
            .min_by_key(|&at| (costs[at], at.abs_diff(was)))
            .unwrap_or(was);
        if costs[best] < costs[was] {
            rest.insert(best, part);
            *order = rest;
            moved = true;
        }
    }
    moved
}

/// The links going with the order that another path of such links joins
/// the same two parts by.
fn implied(parts: usize, links: &[Weighed], rising: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut down: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); parts];
    for (index, link) in links.iter().enumerate() {
        if !rising.contains(&index) && link.from != link.to {
            down[link.from].insert(link.to);
        }
    }
    let beyond = |start: usize| -> BTreeSet<usize> {
        let mut seen = BTreeSet::new();
        let mut todo: Vec<usize> = down[start].iter().copied().collect();
        while let Some(next) = todo.pop() {
            for &further in &down[next] {
                if seen.insert(further) {
                    todo.push(further);
                }
            }
        }
        seen
    };
    let mut reached: Vec<Option<BTreeSet<usize>>> = vec![None; parts];
    links
        .iter()
        .enumerate()
        .filter(|(index, link)| !rising.contains(index) && link.from != link.to)
        .filter(|(_, link)| {
            reached[link.from]
                .get_or_insert_with(|| beyond(link.from))
                .contains(&link.to)
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(from: usize, to: usize, uses: u64) -> Weighed {
        Weighed { from, to, uses }
    }

    #[test]
    fn a_chain_is_ordered_user_first_and_nothing_rises() {
        let links = [link(2, 1, 1), link(1, 0, 1)];
        let ordered = ordered(3, &links);
        assert_eq!(ordered.order, [2, 1, 0]);
        assert!(ordered.rising.is_empty());
        assert!(ordered.implied.is_empty());
    }

    #[test]
    fn of_two_parts_that_use_each_other_the_fewer_uses_rise() {
        let links = [link(0, 1, 2), link(1, 0, 9)];
        let ordered = ordered(2, &links);
        assert_eq!(ordered.order, [1, 0]);
        assert_eq!(ordered.rising, BTreeSet::from([0]));
    }

    #[test]
    fn a_ring_of_many_parts_is_ordered_with_one_link_rising() {
        let parts = 600;
        let links: Vec<Weighed> = (0..parts)
            .map(|at| link(at, (at + 1) % parts, 1 + u64::from(at != parts - 1)))
            .collect();
        let ordered = ordered(parts, &links);
        assert_eq!(ordered.order, (0..parts).collect::<Vec<_>>());
        assert_eq!(ordered.rising, BTreeSet::from([parts - 1]));
    }

    #[test]
    fn a_link_a_longer_path_shows_is_implied_and_a_rising_one_never() {
        let links = [link(0, 1, 1), link(1, 2, 1), link(0, 2, 5), link(2, 0, 1)];
        let ordered = ordered(3, &links);
        assert_eq!(ordered.order, [0, 1, 2]);
        assert_eq!(ordered.rising, BTreeSet::from([3]));
        assert_eq!(ordered.implied, BTreeSet::from([2]));
    }
}
