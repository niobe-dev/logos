// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A record written, read back and refused: the writer's bytes are one form
//! for one decision, named by their hash, and the reader takes from a file
//! no more than its header says in the keys it knows.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails loudly where a value it built cannot be built"
)]

use niobe_logos_core::decision::TestName;
use niobe_logos_core::fact::{Namespace, Scalar, Value};
use niobe_logos_core::text::{Bound, Text};
use niobe_logos_core::{
    About, Anchor, Author, CommitId, Decision, Draft, HeldBy, Label, ModelId, NodeId, NonEmpty,
    Part, RepoPath, Rule, SessionId, Sha256, Symbol, Timestamp, Withdrawal,
};
use niobe_logos_records::{
    Extensions, FILE, Read, ReadError, Recorded, WriteError, name_of, read, read_named, write,
    write_withdrawal,
};

/// A small generator, so a failing seed can be run again on its own.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).expect("a small bound"))
            .expect("below a usize")
    }

    fn chance(&mut self) -> bool {
        self.next().is_multiple_of(2)
    }

    fn hash(&mut self) -> Sha256 {
        let mut bytes = [0_u8; 32];
        for byte in &mut bytes {
            *byte = u8::try_from(self.next() % 256).expect("below 256");
        }
        Sha256::from_bytes(bytes)
    }

    /// Words of the kinds a writer must escape or carry: quotes,
    /// backslashes, a closing header line, wide characters and marks.
    fn words(&mut self, most: usize, lines: bool) -> String {
        const PIECES: &[&str] = &[
            "refuse",
            "the header",
            "\"quoted\"",
            "back\\slash",
            "+++",
            "[author]",
            "kind = \"person\"",
            "ünïcödé",
            "数据",
            "🦀",
            "a\u{301}",
            "'single'",
            "#",
            "=",
            "x = 1",
        ];
        let mut text = String::new();
        let count = 1 + self.below(most);
        for at in 0..count {
            if at > 0 {
                text.push_str(match (lines, self.below(4)) {
                    (true, 0) => "\n",
                    (true, 1) => "\t",
                    _ => " ",
                });
            }
            text.push_str(PIECES[self.below(PIECES.len())]);
        }
        text
    }
}

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn commit() -> CommitId {
    CommitId::new(COMMIT).expect("40 lowercase hex digits")
}

fn symbol(written: &str) -> NodeId {
    Symbol::parse(written)
        .expect("a symbol in Logos's form")
        .into()
}

fn path(written: &str) -> NodeId {
    RepoPath::new(written)
        .expect("a path inside the repository")
        .into()
}

fn anchor(random: &mut Seeded) -> Anchor {
    let hash = random.hash();
    let (node, part) = match random.below(6) {
        0 => (
            symbol("cargo example . header/Header#read()."),
            Part::Item {
                signature: hash,
                body: Some(random.hash()),
            },
        ),
        1 => (
            symbol("cargo example . header/Header#"),
            Part::Item {
                signature: hash,
                body: None,
            },
        ),
        2 => (symbol("cargo example . header/"), Part::Surface(hash)),
        3 => (path("src/header.rs"), Part::Surface(hash)),
        4 => (path("src/a dir/ünï"), Part::Path),
        _ => (path("src/\"quoted\" name.rs"), Part::Surface(hash)),
    };
    Anchor::new(node, part, Some(commit())).expect("a part the node has")
}

fn about(random: &mut Seeded) -> About {
    match random.below(3) {
        0 => About::Named(anchor(random)),
        1 => {
            let count = 1 + random.below(4);
            let parts = (0..count).map(|_| anchor(random)).collect();
            About::Diff(NonEmpty::from_vec(parts).expect("at least one part"))
        }
        _ => About::Root,
    }
}

fn author(random: &mut Seeded) -> Author {
    if random.chance() {
        return Author::Person;
    }
    Author::Agent {
        model: random
            .chance()
            .then(|| ModelId::new("claude-opus-5-5").expect("a model id")),
        session: random
            .chance()
            .then(|| SessionId::new("0f1e2d3c-session").expect("a session id")),
    }
}

fn rule(random: &mut Seeded) -> Option<Rule> {
    let held_by = match random.below(4) {
        0 => return None,
        1 => HeldBy::Nothing,
        2 => HeldBy::Test(TestName::new("a_header_past_its_bound_is_refused").expect("a name")),
        _ => HeldBy::Proof(RepoPath::new("proofs/header.md").expect("a path")),
    };
    Some(Rule::new(&random.words(6, false), held_by).expect("a rule within its bound"))
}

fn extensions(random: &mut Seeded) -> Extensions {
    let mut extensions = Extensions::new();
    for _ in 0..random.below(3) {
        let namespace = ["acme", "my.team", "x-y_z"][random.below(3)];
        let key = ["owner", "risk.level", "tags", "count"][random.below(4)];
        let scalar = |random: &mut Seeded| match random.below(3) {
            0 => Scalar::Text(
                Text::new(random.words(5, true), Bound::Lines(4 * 1024)).expect("text"),
            ),
            1 => Scalar::Integer(i64::try_from(random.next() >> 1).expect("positive") - (1 << 62)),
            _ => Scalar::Flag(random.chance()),
        };
        let value = if random.chance() {
            Value::One(scalar(random))
        } else {
            Value::List((0..random.below(4)).map(|_| scalar(random)).collect())
        };
        extensions
            .insert(
                Namespace::new(namespace).expect("a namespace of one's own"),
                Label::new(key).expect("a label"),
                value,
            )
            .expect("a value within its bounds");
    }
    extensions
}

fn recorded(random: &mut Seeded) -> Recorded {
    let turned_down = (0..random.below(9))
        .map(|_| random.words(6, false))
        .collect();
    // From the year 0 to the year 9999, the years a TOML date-time holds.
    let span = 253_402_300_799_999_i64 + 62_167_219_200_000;
    let at = i64::try_from(random.next() % u64::try_from(span).expect("positive"))
        .expect("within the span")
        - 62_167_219_200_000;
    let draft = Draft {
        what: random.words(8, false),
        why: random.chance().then(|| random.words(40, true)),
        turned_down,
        about: about(random),
        author: author(random),
        at: Timestamp::from_millis(at),
        commit: Some(commit()),
        rule: rule(random),
        supersedes: random.chance().then(|| random.hash()),
    };
    Recorded::new(
        Decision::new(draft).expect("a decision within its bounds"),
        extensions(random),
    )
}

fn decision_of(read: Read) -> Recorded {
    match read {
        Read::Decision(recorded) => *recorded,
        Read::Withdrawal(_) | Read::OtherKind { .. } | Read::Newer { .. } => {
            panic!("not read as a decision: {read:?}")
        }
    }
}

#[test]
fn every_decision_written_reads_back_as_itself() {
    for seed in 0..2_000 {
        let mut random = Seeded(seed);
        let recorded = recorded(&mut random);
        let written = write(&recorded).expect("a decision within its bounds is written");
        let back = read(written.bytes()).unwrap_or_else(|error| {
            panic!(
                "seed {seed}: {error:?}\n{}",
                String::from_utf8_lossy(written.bytes())
            )
        });
        assert_eq!(decision_of(back), recorded, "seed {seed}");
    }
}

#[test]
fn the_same_decision_written_twice_is_the_same_bytes_named_by_their_hash() {
    for seed in 0..200 {
        let one = write(&recorded(&mut Seeded(seed))).expect("written");
        let again = write(&recorded(&mut Seeded(seed))).expect("written");
        assert_eq!(one.bytes(), again.bytes(), "seed {seed}");
        assert_eq!(one.hash(), Sha256::of(one.bytes()), "seed {seed}");
        assert_eq!(one.name(), name_of(&one.hash()), "seed {seed}");
        assert_eq!(one.name().len(), 64 + 3, "seed {seed}");
        assert!(one.name().ends_with(".md"), "seed {seed}");
        read_named(&one.name(), one.bytes()).expect("a record read under its own name");
    }
}

fn plain() -> Recorded {
    let draft = Draft {
        what: "Refuse a header longer than 4 KiB.".to_owned(),
        why: Some("A header that long is not one a person wrote.".to_owned()),
        turned_down: vec!["Cut the header at 4 KiB.".to_owned()],
        about: About::Root,
        author: Author::Person,
        at: Timestamp::from_millis(1_797_689_520_123),
        commit: Some(commit()),
        rule: None,
        supersedes: None,
    };
    Recorded::new(Decision::new(draft).expect("a decision"), Extensions::new())
}

#[test]
fn a_record_is_written_in_one_plain_form() {
    let written = write(&plain()).expect("written");
    let text = std::str::from_utf8(written.bytes()).expect("UTF-8");
    assert_eq!(
        text,
        "+++\n\
         logos = 1\n\
         kind = \"decision\"\n\
         at = 2026-12-19T14:12:00.123Z\n\
         commit = \"0123456789abcdef0123456789abcdef01234567\"\n\
         what = \"Refuse a header longer than 4 KiB.\"\n\
         turned_down = [\"Cut the header at 4 KiB.\"]\n\
         \n\
         [about]\n\
         anchored = \"root\"\n\
         \n\
         [author]\n\
         kind = \"person\"\n\
         +++\n\
         A header that long is not one a person wrote.\n"
    );
}

/// The example `docs/records.md` gives, with its placeholders filled in.
const EXAMPLE: &str = "+++
logos = 1
kind = \"decision\"
at = 2026-12-19T14:02:00Z
commit = \"0123456789abcdef0123456789abcdef01234567\"
what = \"Refuse a header longer than 4 KiB.\"
turned_down = [\"Cut the header at 4 KiB.\"]

[about]
anchored = \"named\"
symbol = \"cargo example . header/read().\"
part = \"item\"
signature = \"sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\"
body = \"sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824\"

[author]
kind = \"agent\"
model = \"claude-opus-5-5\"
session = \"0f1e2d3c-session\"

[rule]
text = \"A header longer than 4 KiB is refused.\"
held_by = \"test\"
test = \"a_header_past_its_bound_is_refused\"
+++
Why it was decided, in markdown.
";

#[test]
fn the_example_on_the_format_page_reads() {
    let recorded = decision_of(read(EXAMPLE.as_bytes()).expect("the example reads"));
    let decision = recorded.decision();
    assert_eq!(
        decision.what().as_str(),
        "Refuse a header longer than 4 KiB."
    );
    assert_eq!(
        decision.why().map(Text::as_str),
        Some("Why it was decided, in markdown.")
    );
    assert_eq!(decision.at(), Timestamp::from_millis(1_797_688_920_000));
    let About::Named(anchor) = decision.about() else {
        panic!("not named: {:?}", decision.about());
    };
    assert_eq!(anchor.node(), &symbol("cargo example . header/read()."));
    assert_eq!(anchor.commit(), Some(&commit()));
    assert!(matches!(anchor.part(), Part::Item { body: Some(_), .. }));
    assert_eq!(
        decision.author(),
        &Author::Agent {
            model: Some(ModelId::new("claude-opus-5-5").expect("a model id")),
            session: Some(SessionId::new("0f1e2d3c-session").expect("a session id")),
        }
    );
    let rule = decision.rule().expect("a rule");
    assert!(matches!(rule.held_by(), HeldBy::Test(_)));
}

fn refused(text: &str) -> ReadError {
    match read(text.as_bytes()) {
        Ok(read) => panic!("read as {read:?}:\n{text}"),
        Err(error) => error,
    }
}

#[test]
fn a_key_a_version_1_record_does_not_know_is_refused_wherever_it_is() {
    let places = [
        (
            "kind = \"decision\"\n",
            "kind = \"decision\"\nweight = 3\n",
            "weight",
        ),
        (
            "anchored = \"named\"\n",
            "anchored = \"named\"\nline = 3\n",
            "about.line",
        ),
        (
            "kind = \"agent\"\n",
            "kind = \"agent\"\nname = \"someone\"\n",
            "author.name",
        ),
        (
            "held_by = \"test\"\n",
            "held_by = \"test\"\nproof = \"p.md\"\n",
            "rule.proof",
        ),
    ];
    for (from, to, key) in places {
        let error = refused(&EXAMPLE.replacen(from, to, 1));
        assert_eq!(
            error,
            ReadError::Unknown {
                key: key.to_owned()
            },
            "{key}"
        );
    }
    let diff = EXAMPLE
        .replacen(
            "anchored = \"named\"\n",
            "anchored = \"diff\"\n\n[[about.parts]]\n",
            1,
        )
        .replacen("part = \"item\"\n", "part = \"item\"\nline = 3\n", 1);
    assert_eq!(
        refused(&diff),
        ReadError::Unknown {
            key: "about.parts.line".to_owned()
        }
    );
}

#[test]
fn a_kind_the_reader_does_not_know_is_kept_as_another_kind() {
    let text = EXAMPLE.replacen("kind = \"decision\"", "kind = \"observation\"", 1);
    let read = read(text.as_bytes()).expect("kept");
    let Read::OtherKind { kind } = read else {
        panic!("not another kind: {read:?}");
    };
    assert_eq!(kind.as_str(), "observation");
}

#[test]
fn a_newer_version_is_listed_as_newer_whatever_it_holds() {
    let text = EXAMPLE.replacen("logos = 1", "logos = 2", 1).replacen(
        "[about]",
        "[about]\nanything = [1, 2]\n",
        1,
    );
    assert_eq!(
        read(text.as_bytes()).expect("listed"),
        Read::Newer { version: 2 }
    );
}

#[test]
fn a_version_that_is_not_a_whole_number_from_1_is_refused() {
    for version in ["0", "-1", "\"1\"", "1.0"] {
        let text = EXAMPLE.replacen("logos = 1", &format!("logos = {version}"), 1);
        assert!(
            matches!(refused(&text), ReadError::Wrong { ref key, .. } if key == "logos"),
            "{version}"
        );
    }
    assert_eq!(
        refused(&EXAMPLE.replacen("logos = 1\n", "", 1)),
        ReadError::Missing { key: "logos" }
    );
}

#[test]
fn a_namespaced_table_reads_back_as_it_was_written() {
    let text = EXAMPLE.replacen(
        "+++\nWhy",
        "\n[x.acme]\nowner = \"team \\\"core\\\"\"\ntags = [\"a\", 2, false]\n\n[x.\"my.team\"]\nrisk = 3\n+++\nWhy",
        1,
    );
    let recorded = decision_of(read(text.as_bytes()).expect("read"));
    let acme = Namespace::new("acme").expect("a namespace");
    let owner = Label::new("owner").expect("a label");
    assert_eq!(
        recorded.extensions().get(&acme, &owner),
        Some(&Value::One(Scalar::Text(
            Text::new("team \"core\"", Bound::Lines(4 * 1024)).expect("text")
        )))
    );
    let written = write(&recorded).expect("written");
    assert_eq!(
        decision_of(read(written.bytes()).expect("read again")),
        recorded
    );
}

#[test]
fn logos_own_namespace_and_a_nested_table_are_refused_under_x() {
    let logos = EXAMPLE.replacen("+++\nWhy", "\n[x.logos]\nrisk = 3\n+++\nWhy", 1);
    assert!(matches!(refused(&logos), ReadError::Namespace { .. }));
    let nested = EXAMPLE.replacen("+++\nWhy", "\n[x.acme.deeper]\nrisk = 3\n+++\nWhy", 1);
    assert!(matches!(refused(&nested), ReadError::Wrong { ref key, .. } if key == "x.acme.deeper"));
    let float = EXAMPLE.replacen("+++\nWhy", "\n[x.acme]\nrisk = 0.5\n+++\nWhy", 1);
    assert!(matches!(refused(&float), ReadError::Wrong { ref key, .. } if key == "x.acme.risk"));
}

#[test]
fn a_file_past_its_bound_is_refused_before_it_is_read() {
    let mut text = EXAMPLE.to_owned();
    text.push_str(&"a".repeat(FILE));
    assert_eq!(
        refused(&text),
        ReadError::TooLarge {
            bytes: EXAMPLE.len() + FILE
        }
    );
}

#[test]
fn a_file_that_does_not_open_and_close_a_header_is_refused() {
    assert_eq!(refused("logos = 1\n"), ReadError::NoHeader);
    assert_eq!(refused("+++\nlogos = 1\n"), ReadError::Unclosed);
    assert_eq!(refused("+++\nlogos = 1\n+++ \n"), ReadError::Unclosed);
    assert_eq!(
        refused("\u{feff}+++\nlogos = 1\n+++\n"),
        ReadError::NoHeader
    );
    assert_eq!(read(&[0xff, 0xfe]), Err(ReadError::NotUtf8));
}

#[test]
fn a_file_read_under_a_name_that_is_not_its_hash_is_refused() {
    let written = write(&plain()).expect("written");
    let other = name_of(&Sha256::of(b"something else"));
    assert_eq!(
        read_named(&other, written.bytes()),
        Err(ReadError::NotItsName)
    );
    assert_eq!(
        read_named("notes.md", written.bytes()),
        Err(ReadError::NotItsName)
    );
    let upper = written.name().to_uppercase().replace(".MD", ".md");
    assert_eq!(
        read_named(&upper, written.bytes()),
        Err(ReadError::NotItsName)
    );
}

#[test]
fn a_time_not_in_utc_or_finer_than_a_millisecond_is_refused() {
    for at in [
        "2026-12-19T14:02:00+00:00",
        "2026-12-19T14:02:00.0001Z",
        "2026-12-19",
        "2026-12-19T14:02:00",
        "14:02:00",
        "\"2026-12-19T14:02:00Z\"",
    ] {
        let text = EXAMPLE.replacen("2026-12-19T14:02:00Z", at, 1);
        assert!(
            matches!(refused(&text), ReadError::Wrong { ref key, .. } if key == "at"),
            "{at}"
        );
    }
    let text = EXAMPLE.replacen("2026-12-19T14:02:00Z", "2026-12-19T14:02:00.5Z", 1);
    let recorded = decision_of(read(text.as_bytes()).expect("half a second reads"));
    assert_eq!(
        recorded.decision().at(),
        Timestamp::from_millis(1_797_688_920_500)
    );
}

#[test]
fn a_time_outside_the_years_a_record_holds_is_not_written() {
    for millis in [253_402_300_800_000, -62_167_219_200_001] {
        let decision = plain().decision().clone();
        let mut draft = draft_of(&decision);
        draft.at = Timestamp::from_millis(millis);
        let recorded = Recorded::new(Decision::new(draft).expect("a decision"), Extensions::new());
        assert_eq!(write(&recorded), Err(WriteError::Time), "{millis}");
    }
}

fn draft_of(decision: &Decision) -> Draft {
    Draft {
        what: decision.what().as_str().to_owned(),
        why: decision.why().map(|why| why.as_str().to_owned()),
        turned_down: decision
            .turned_down()
            .iter()
            .map(|option| option.as_str().to_owned())
            .collect(),
        about: decision.about().clone(),
        author: decision.author().clone(),
        at: decision.at(),
        commit: decision.commit().cloned(),
        rule: decision.rule().cloned(),
        supersedes: decision.supersedes().copied(),
    }
}

#[test]
fn a_part_held_at_another_commit_than_its_record_is_not_written() {
    let other = CommitId::new(&"f".repeat(40)).expect("a commit");
    let anchor = Anchor::new(path("src"), Part::Path, Some(other)).expect("an anchor");
    let mut draft = draft_of(plain().decision());
    draft.about = About::Named(anchor);
    let recorded = Recorded::new(Decision::new(draft).expect("a decision"), Extensions::new());
    assert_eq!(write(&recorded), Err(WriteError::Commit));
}

/// As where the repository has no commit yet, or there is no repository.
#[test]
fn a_decision_made_at_no_commit_is_written_without_one_and_reads_back_as_itself() {
    let anchor = Anchor::new(path("src"), Part::Path, None).expect("an anchor");
    for about in [About::Root, About::Named(anchor)] {
        let mut draft = draft_of(plain().decision());
        draft.commit = None;
        draft.about = about;
        let recorded = Recorded::new(Decision::new(draft).expect("a decision"), Extensions::new());

        let written = write(&recorded).expect("written");

        let text = std::str::from_utf8(written.bytes()).expect("UTF-8");
        assert!(!text.contains("commit"), "{text}");
        assert_eq!(
            decision_of(read(written.bytes()).expect("it reads")),
            recorded
        );
    }
}

#[test]
fn a_body_of_blank_lines_means_no_reason_was_given() {
    for body in ["", "\n", "\n\n  \n", "\t\n"] {
        let text = EXAMPLE.replacen("Why it was decided, in markdown.\n", body, 1);
        let recorded = decision_of(read(text.as_bytes()).expect("read"));
        assert_eq!(recorded.decision().why(), None, "{body:?}");
    }
    let unclosed_body = EXAMPLE.replacen("Why it was decided, in markdown.\n", "", 1);
    let bare = unclosed_body.strip_suffix('\n').expect("ends with a line");
    assert!(read(bare.as_bytes()).is_ok(), "a header closing the file");
}

#[test]
fn a_body_that_holds_a_control_character_is_refused() {
    let text = EXAMPLE.replacen("in markdown.", "in \u{1b}[31mmarkdown.\r", 1);
    assert!(matches!(refused(&text), ReadError::Decision(_)));
}

#[test]
fn words_that_look_like_a_header_stay_words() {
    let mut draft = draft_of(plain().decision());
    draft.what = "+++ kind = \"person\" [author]".to_owned();
    draft.why = Some("+++\nlogos = 2\n+++\n[author]\nkind = \"agent\"\n".to_owned());
    draft.turned_down = vec!["\"]\nsupersedes = \"x".replace('\n', " ")];
    let recorded = Recorded::new(Decision::new(draft).expect("a decision"), Extensions::new());
    let written = write(&recorded).expect("written");
    assert_eq!(
        decision_of(read(written.bytes()).expect("read")),
        recorded,
        "{}",
        String::from_utf8_lossy(written.bytes())
    );
}

#[test]
fn a_part_needs_exactly_one_of_a_symbol_and_a_path_and_the_hashes_its_kind_has() {
    let both = EXAMPLE.replacen("part = \"item\"", "path = \"src\"\npart = \"item\"", 1);
    assert!(matches!(refused(&both), ReadError::Wrong { ref key, .. } if key == "about"));
    let neither = EXAMPLE.replacen("symbol = \"cargo example . header/read().\"\n", "", 1);
    assert!(matches!(refused(&neither), ReadError::Wrong { ref key, .. } if key == "about"));
    let no_signature = EXAMPLE.replacen(SIGNATURE_LINE, "", 1);
    assert_eq!(
        refused(&no_signature),
        ReadError::Missing {
            key: "about.signature"
        }
    );
    let declared = decision_of(
        read(EXAMPLE.replacen(BODY_LINE, "", 1).as_bytes()).expect("an item with no body reads"),
    );
    let About::Named(anchor) = declared.decision().about() else {
        panic!("not named");
    };
    assert!(matches!(anchor.part(), Part::Item { body: None, .. }));
    let surface = EXAMPLE
        .replacen("part = \"item\"", "part = \"surface\"", 1)
        .replacen(BODY_LINE, "", 1);
    assert_eq!(refused(&surface), ReadError::Missing { key: "about.hash" });
    let unfit = surface.replacen("signature = ", "hash = ", 1);
    assert!(matches!(refused(&unfit), ReadError::Anchor(_)));
    let path_with_hashes = EXAMPLE
        .replacen(
            "symbol = \"cargo example . header/read().\"",
            "path = \"src\"",
            1,
        )
        .replacen("part = \"item\"", "part = \"path\"", 1);
    assert!(matches!(
        refused(&path_with_hashes),
        ReadError::Unknown { .. }
    ));
}

const SIGNATURE_LINE: &str =
    "signature = \"sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\"\n";
const BODY_LINE: &str =
    "body = \"sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824\"\n";

#[test]
fn a_diff_holds_at_least_one_part() {
    let empty = EXAMPLE
        .replacen("anchored = \"named\"", "anchored = \"diff\"\nparts = []", 1)
        .replacen("symbol = \"cargo example . header/read().\"\n", "", 1)
        .replacen("part = \"item\"\n", "", 1)
        .replacen(SIGNATURE_LINE, "", 1)
        .replacen(BODY_LINE, "", 1);
    assert!(matches!(refused(&empty), ReadError::Wrong { ref key, .. } if key == "about.parts"));
}

fn withdrawal(random: &mut Seeded) -> Withdrawal {
    let why = random.chance().then(|| random.words(40, true));
    Withdrawal::new(
        random.hash(),
        why,
        author(random),
        Timestamp::from_millis(1_797_689_520_123),
        random.chance().then(commit),
    )
    .expect("a reason within its bounds")
}

#[test]
fn every_withdrawal_written_reads_back_as_itself_under_its_own_name() {
    for seed in 0..500 {
        let withdrawal = withdrawal(&mut Seeded(seed));
        let written = write_withdrawal(&withdrawal).expect("written");
        assert_eq!(
            read_named(&written.name(), written.bytes()),
            Ok(Read::Withdrawal(Box::new(withdrawal))),
            "seed {seed}\n{}",
            String::from_utf8_lossy(written.bytes())
        );
    }
}

/// The withdrawal `docs/records.md` gives.
const WITHDRAWN: &str = "+++
logos = 1
kind = \"withdrawal\"
at = 2026-12-31T20:14:00.000Z
commit = \"0123456789abcdef0123456789abcdef01234567\"
withdraws = \"sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\"

[author]
kind = \"person\"
+++
The reason no longer holds.
";

#[test]
fn a_withdrawal_is_written_in_one_plain_form_naming_the_record_it_takes_back() {
    let read = read(WITHDRAWN.as_bytes()).expect("the example reads");
    let Read::Withdrawal(withdrawal) = read else {
        panic!("not read as a withdrawal: {read:?}");
    };
    assert_eq!(
        withdrawal.withdraws().to_string(),
        "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    );
    assert_eq!(
        withdrawal.why().map(Text::as_str),
        Some("The reason no longer holds.")
    );
    let written = write_withdrawal(&withdrawal).expect("written");
    assert_eq!(std::str::from_utf8(written.bytes()), Ok(WITHDRAWN));
}

#[test]
fn a_withdrawal_that_names_no_record_or_holds_a_key_of_a_decision_is_refused() {
    let without = WITHDRAWN
        .lines()
        .filter(|line| !line.starts_with("withdraws"))
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    assert_eq!(refused(&without), ReadError::Missing { key: "withdraws" });
    let not_a_hash = WITHDRAWN.replace("sha256:9f", "sha256:zz");
    assert!(
        matches!(refused(&not_a_hash), ReadError::Id { ref key, .. } if key == "withdraws"),
        "{:?}",
        refused(&not_a_hash)
    );
    let deciding = WITHDRAWN.replace("\nwithdraws", "\nwhat = \"Something.\"\nwithdraws");
    assert_eq!(
        refused(&deciding),
        ReadError::Unknown {
            key: "what".to_owned()
        }
    );
}
