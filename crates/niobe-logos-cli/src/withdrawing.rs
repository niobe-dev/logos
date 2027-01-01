// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos withdraw`: a decision taken back with nothing decided in its
//! place.
//!
//! What is done to its record turns on whether anyone else may hold it. A
//! record in no commit was never handed on, so its file is deleted and
//! nothing is left of it. One a commit holds is never changed, so a
//! withdrawal naming it is recorded beside it, which every clone then reads.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;

use niobe_logos_cli::store::{self, Records};
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_core::{Author, RepoPath, Sha256, Timestamp, Withdrawal};
use niobe_logos_proto::answer::{TakenBack, Undone, Withdrawn};
use niobe_logos_proto::ask;
use niobe_logos_records::{FILE, Recorded, name_of, write_withdrawal};
use niobe_logos_repo::{Limits, Removed, Root};

use crate::claims::{Claims, Hidden, Sources};
use crate::deciding::{self, Refused, WHAT_SHOWN, shared_dir, short};
use crate::origin::{Origin, Origins};
use crate::{Failure, PATH_SHOWN, Place, answering, failed, now, place};

/// The fewest digits of its name a record is found by.
const DIGITS: usize = 4;

/// Reads the arguments after `withdraw`: the record, and why.
pub(crate) fn parse(args: impl Iterator<Item = OsString>) -> Result<ask::Withdraw, Refused> {
    let (mut record, mut why) = (None, None);
    let mut args = args;
    while let Some(arg) = args.next() {
        let slot = match arg.to_str() {
            Some("--why") => &mut why,
            Some(text) if !text.starts_with("--") => &mut record,
            Some(_) | None => return Err(Refused::Argument(arg)),
        };
        if slot.is_some() {
            return Err(Refused::Argument(arg));
        }
        *slot = Some(match arg == "--why" {
            true => deciding::value(&mut args, &arg)?,
            false => arg.into_string().map_err(Refused::Argument)?,
        });
    }
    Ok(ask::Withdraw {
        record: record.ok_or(Refused::Missing)?,
        why,
        by: None,
    })
}

/// Takes back the decision `asked` names, as a person at the terminal, and
/// says what was done to its record.
pub(crate) fn run_withdraw(asked: &ask::Withdraw) -> Result<String, Failure> {
    let outcome = take_back(asked, Author::Person)?;
    let what =
        |recorded: &Recorded| defuse(recorded.decision().what().as_str(), Shape::Line, WHAT_SHOWN);
    let mut out = format!(
        "withdrawn {}: {}\n",
        short(&outcome.name),
        what(&outcome.recorded)
    );
    for done in &outcome.done {
        out.push_str(&format!("  {}: {}\n", done.said, done.path));
    }
    if let Some((name, recorded)) = &outcome.stands_again {
        out.push_str(&format!(
            "  stands again: {}: {}\n",
            short(name),
            what(recorded)
        ));
    }
    Ok(out)
}

/// Takes back the decision `asked` names, by whoever it says, as `logos
/// serve` answers.
pub(crate) fn withdraw(asked: &ask::Withdraw) -> Result<Withdrawn, Failure> {
    let outcome = take_back(asked, answering::author(asked.by.clone())?)?;
    Ok(Withdrawn {
        record: outcome.name,
        done: outcome.done,
        stands_again: outcome.stands_again.map(|(name, _)| name),
    })
}

/// What taking a decision back did.
struct Outcome {
    name: String,
    recorded: Recorded,
    /// What was done to each file the record is kept in.
    done: Vec<TakenBack>,
    /// The decision this one had replaced, where it stands again.
    stands_again: Option<(String, Recorded)>,
}

/// The records as they are kept now.
struct Read {
    shared: Records,
    private: Records,
}

impl Read {
    fn new(place: &Place) -> Result<Self, Failure> {
        let root = Root::open(&place.root).map_err(failed)?;
        Ok(Self {
            shared: store::read_all(&root, &shared_dir()).map_err(failed)?,
            private: deciding::private_records(&place.root)?,
        })
    }

    const fn from<'a>(&'a self, origins: &'a Origins) -> Sources<'a> {
        Sources {
            shared: &self.shared,
            private: &self.private,
            origins,
        }
    }
}

fn take_back(asked: &ask::Withdraw, author: Author) -> Result<Outcome, Failure> {
    let mut place = place()?;
    let read = Read::new(&place)?;
    let origins = deciding::origins(place.git.as_ref(), &place.root, &read.shared)?;
    let kept = read.from(&origins);
    let name = named(&asked.record, &read, &place)?;
    let claims = Claims::of(&kept);
    if let Some(hidden) = claims.hides(&name) {
        return Err(failed(stands_no_longer(&name, &hidden)));
    }
    let copies: Vec<(&Recorded, Origin)> = kept
        .decisions()
        .filter(|(held, _, _)| *held == name)
        .map(|(_, recorded, origin)| (recorded, origin))
        .collect();
    let (Some((recorded, _)), Some(hash)) = (copies.first(), store::record_named(&name)) else {
        return Err(no_record(&asked.record));
    };
    let withdrawal = Withdrawal::new(
        hash,
        asked.why.clone(),
        author,
        Timestamp::from_millis(now() / 1_000_000),
        match &place.git {
            Some(git) => git.head(&place.root, Limits::default()).map_err(failed)?,
            None => None,
        },
    )
    .map_err(|why| failed(format!("why it is withdrawn: {why}")))?;
    let mut done: Vec<TakenBack> = Vec::with_capacity(copies.len());
    for (_, origin) in &copies {
        match undone(&place, &name, origin, &withdrawal) {
            Ok(one) => done.push(one),
            Err(why) => return Err(halfway(&done, why)),
        }
    }
    let stands_again = match recorded.decision().supersedes() {
        Some(older) => {
            let after = Read::new(&place)?;
            stands_again(older, &claims, &after.from(&origins))
        }
        None => None,
    };
    crate::telling::again(&mut place);
    Ok(Outcome {
        recorded: (*recorded).clone(),
        name,
        done,
        stands_again,
    })
}

/// Why a decision kept in two places was not taken back in both: `why` alone
/// where nothing was done, and what was done first where something was.
fn halfway(done: &[TakenBack], why: Failure) -> Failure {
    match done.first() {
        None => why,
        Some(one) => failed(format!(
            "it is kept in two places, and taken back in one: {} ({}); not in the other: {why}",
            one.said, one.path
        )),
    }
}

/// The one record `written` names, by its file's name: whole, or by its
/// first digits as a listing shows them.
fn named(written: &str, read: &Read, place: &Place) -> Result<String, Failure> {
    let hex = store::hex_of(written);
    let is_hex = hex
        .bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if hex.len() < DIGITS || !is_hex {
        return Err(no_record(written));
    }
    let both = [&read.shared, &read.private];
    let decisions: BTreeSet<&String> = both
        .iter()
        .flat_map(|records| records.decisions.iter().map(|(name, _)| name))
        .filter(|name| name.starts_with(hex))
        .collect();
    let others: BTreeMap<&String, String> = both
        .iter()
        .flat_map(|records| no_decisions(records))
        .filter(|(name, _)| name.starts_with(hex))
        .collect();
    match (decisions.first(), others.first_key_value()) {
        (Some(name), None) if decisions.len() == 1 => Ok((*name).clone()),
        (None, Some((name, why))) if others.len() == 1 => Err(failed(format!(
            "{} {}",
            short(name),
            defuse(why, Shape::Line, PATH_SHOWN)
        ))),
        (None, None) if linked(hex, place) => Err(failed(format!(
            "{} is a link, which is not followed",
            short(hex)
        ))),
        (None, None) => Err(no_record(written)),
        (Some(_), _) | (None, Some(_)) => Err(failed(format!(
            "`{hex}` begins the names of {} records: give more of its digits",
            decisions.len().saturating_add(others.len())
        ))),
    }
}

/// Each record of `records` that is no decision to take back, and why not.
fn no_decisions(records: &Records) -> impl Iterator<Item = (&String, String)> {
    let withdrawals = records.withdrawals.iter().map(|(name, _)| {
        (
            name,
            "is a withdrawal, not a decision: to have what it took back stand again, record the decision anew".to_owned(),
        )
    });
    let others = records
        .other_kinds
        .iter()
        .map(|(name, _)| (name, "is of a kind this version does not know".to_owned()));
    let newer = records.newer.iter().map(|(name, _)| {
        (
            name,
            "was written by a newer version of logos than this".to_owned(),
        )
    });
    let unreadable = records
        .unreadable
        .iter()
        .map(|(name, why)| (name, format!("is not read: {why}")));
    withdrawals.chain(others).chain(newer).chain(unreadable)
}

/// Whether a link lies among the shared records under the name of `hex`,
/// which a listing of them passes over.
fn linked(hex: &str, place: &Place) -> bool {
    place
        .root
        .join(store::SHARED)
        .join(format!("{hex}.md"))
        .symlink_metadata()
        .is_ok_and(|found| found.is_symlink())
}

fn no_record(written: &str) -> Failure {
    failed(format!(
        "no record here is named `{}`: give the digits `logos decisions` shows, its hash or its file's name",
        defuse(written, Shape::Line, PATH_SHOWN)
    ))
}

/// Why a decision already hidden is not taken back.
fn stands_no_longer(name: &str, hidden: &Hidden<'_>) -> String {
    match hidden {
        Hidden::Withdrawn(_) => format!("{} is already withdrawn", short(name)),
        Hidden::Superseded(by) => format!(
            "{} is superseded by {}, so it stands no longer: withdraw that one",
            short(name),
            short(by)
        ),
    }
}

/// Takes back the copy of the record `name` that came from `origin`: its
/// file deleted where no commit holds it nor is about to, and `withdrawal`
/// recorded otherwise.
fn undone(
    place: &Place,
    name: &str,
    origin: &Origin,
    withdrawal: &Withdrawal,
) -> Result<TakenBack, Failure> {
    let shared = shared_dir().child(name).map_err(failed)?;
    match origin {
        Origin::Private => {
            let data = store::data_of_this_process().map_err(failed)?;
            let path = store::private(&place.root).child(name).map_err(failed)?;
            delete(&Root::open(&data).map_err(failed)?, &path)?;
            Ok(TakenBack {
                how: Undone::Deleted,
                place: answering::place_of(true),
                path: crate::shown(&data.join(path.as_str())),
                said: "kept on this machine alone, so its file is deleted".to_owned(),
            })
        }
        Origin::Unsaid => delete_shared(
            place,
            &shared,
            "no git repository here, so its file is deleted",
        ),
        Origin::Uncommitted if !staged(place, &shared)? => {
            delete_shared(place, &shared, "in no commit, so its file is deleted")
        }
        Origin::Uncommitted => record(
            place,
            withdrawal,
            "staged for a commit, so its file is left as it is and a withdrawal is recorded",
        ),
        Origin::Committed { .. } => record(
            place,
            withdrawal,
            "committed, so its file is left as it is and a withdrawal is recorded",
        ),
    }
}

/// Whether git's index holds the file at `path`, so that a commit made next
/// would hold it whatever became of the file.
fn staged(place: &Place, path: &RepoPath) -> Result<bool, Failure> {
    place.git.as_ref().map_or(Ok(false), |git| {
        git.in_index(&place.root, path, Limits::default())
            .map_err(failed)
    })
}

fn delete_shared(place: &Place, path: &RepoPath, said: &str) -> Result<TakenBack, Failure> {
    delete(&Root::open(&place.root).map_err(failed)?, path)?;
    Ok(TakenBack {
        how: Undone::Deleted,
        place: answering::place_of(false),
        path: path.as_str().to_owned(),
        said: said.to_owned(),
    })
}

/// Deletes the record at `path` under `root`, where it is still the one its
/// name says.
fn delete(root: &Root, path: &RepoPath) -> Result<(), Failure> {
    let most = u64::try_from(FILE).unwrap_or(u64::MAX);
    let bytes = root.read(path, most).map_err(failed)?;
    let changed = || {
        failed(format!(
            "{} changed while it was read, and is left as it is",
            path.as_str()
        ))
    };
    if path.name() != Some(name_of(&Sha256::of(&bytes)).as_str()) {
        return Err(changed());
    }
    match root.remove(path, &bytes).map_err(failed)? {
        Removed::Removed => Ok(()),
        Removed::Changed => Err(changed()),
    }
}

/// Records `withdrawal` among the shared records.
fn record(place: &Place, withdrawal: &Withdrawal, said: &str) -> Result<TakenBack, Failure> {
    let written = write_withdrawal(withdrawal).map_err(failed)?;
    let kept = deciding::keep_shared(&place.root, &written)?;
    Ok(TakenBack {
        how: Undone::Recorded,
        place: answering::place_of(false),
        path: kept.path,
        said: said.to_owned(),
    })
}

/// The decision that stands again now that one superseding `older` is taken
/// back: `older`, or, where that was taken back too, the one it had
/// replaced in turn; none where it stood `before` as well.
fn stands_again(
    older: &Sha256,
    before: &Claims<'_>,
    after: &Sources<'_>,
) -> Option<(String, Recorded)> {
    let claims = Claims::of(after);
    let held: BTreeMap<&str, &Recorded> = after
        .decisions()
        .map(|(name, recorded, _)| (name, recorded))
        .collect();
    let mut older = Some(*older);
    // Each step is to another record, so there are no more than are held.
    for _ in 0..held.len() {
        let name = name_of(&older?);
        let recorded = held.get(name.as_str())?;
        if claims.hides(&name).is_none() {
            let stood = before.hides(&name).is_none();
            return (!stood).then(|| (name, (*recorded).clone()));
        }
        older = recorded.decision().supersedes().copied();
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "tests: a failed expectation is the test failing"
    )]

    use super::*;

    #[test]
    fn a_file_that_no_longer_holds_the_record_it_is_named_for_is_not_deleted() {
        let at = std::env::temp_dir().join(format!("logos-withdrawing-{}", std::process::id()));
        std::fs::create_dir_all(&at).expect("a directory is made");
        let root = Root::open(&at).expect("it opens");
        let name = name_of(&Sha256::of(b"as recorded"));
        let path = RepoPath::new(&name).expect("a name is a path");

        std::fs::write(at.join(&name), b"written over since").expect("written");
        let refused = delete(&root, &path).map_err(|why| why.to_string());
        let left = std::fs::read(at.join(&name));
        std::fs::write(at.join(&name), b"as recorded").expect("written");
        let deleted = delete(&root, &path).map_err(|why| why.to_string());
        let gone = !at.join(&name).exists();
        let _ = std::fs::remove_dir_all(&at);

        assert_eq!(
            refused,
            Err(format!(
                "{name} changed while it was read, and is left as it is"
            ))
        );
        assert_eq!(left.expect("it is still there"), b"written over since");
        assert_eq!((deleted, gone), (Ok(()), true), "as recorded, it is");
    }

    #[test]
    fn a_decision_taken_back_in_one_of_its_two_places_says_which() {
        assert_eq!(
            halfway(&[], failed("it is locked")).to_string(),
            "it is locked"
        );
        let one = TakenBack {
            how: Undone::Deleted,
            place: answering::place_of(true),
            path: "/data/a.md".to_owned(),
            said: "its file is deleted".to_owned(),
        };
        assert_eq!(
            halfway(&[one], failed("it is locked")).to_string(),
            "it is kept in two places, and taken back in one: its file is deleted (/data/a.md); \
             not in the other: it is locked"
        );
    }

    fn parsed(args: &[&str]) -> Result<ask::Withdraw, Refused> {
        parse(args.iter().map(OsString::from))
    }

    #[test]
    fn the_arguments_of_withdraw_are_the_record_and_why_each_once() {
        let asked = parsed(&["3fa1b2c4d5e6", "--why", "No longer so."]).expect("read");
        assert_eq!(asked.record, "3fa1b2c4d5e6");
        assert_eq!(asked.why.as_deref(), Some("No longer so."));
        let argument = |text: &str| Err(Refused::Argument(OsString::from(text)));
        assert_eq!(parsed(&[]), Err(Refused::Missing));
        assert_eq!(parsed(&["--why", "x"]), Err(Refused::Missing));
        assert_eq!(parsed(&["a", "b"]), argument("b"));
        assert_eq!(parsed(&["a", "--why"]), argument("--why"));
        assert_eq!(parsed(&["a", "--private"]), argument("--private"));
    }
}
