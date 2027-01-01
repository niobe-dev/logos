// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Every shape held to the JSON Schema published for it: each answer as
//! written, with every field it can hold and with none it may leave out,
//! and each question as a client writes it. The checker is the part of
//! JSON Schema those files use, written here so that a schema naming a
//! keyword it does not know fails rather than passes.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "tests: a failed expectation is the test failing"
)]

use niobe_logos_proto::answer::{
    AgentEdits, AttentionRead, Boxes, CardParameter, CardRead, ChangedSince, Code, CommitSeen,
    Compiler, Component, ComponentIs, Decided, Decision, DecisionFound, Decisions, DecisionsFound,
    Drawing, DrawnBox, DrawnGraph, DrawnLine, DrawnStructure, Edits, FindRead, Found, Generated,
    GraphRead, Held, How, Introduced, Kept, Known, Landed, LeftOut, Lines, Link, LinkEnds, Linked,
    Mark, Marked, Matrix, NodeRead, Part, Place, Proof, ProofQuoted, ProofStands, Proofs,
    Provenance, Quoted, QuotedFound, QuotedText, Ref, RefsRead, RuleHeld, Standing, StructureFrom,
    StructureRead, TakenBack, Tier, TokenRow, Totals, Undone, Unread, UsedBy, User, Whose,
    Withdrawn, Work, WorkRow,
};
use niobe_logos_proto::ask::{By, Committed, Decide, Find, Graph, Node, ServeDecide, Withdraw};
use niobe_logos_proto::budget::Spend;
use niobe_logos_proto::{
    ANSWERS_SCHEMA, DECIDE_SCHEMA, FIND_SCHEMA, GRAPH_SCHEMA, NODE_SCHEMA, SERVE_SCHEMA,
};
use serde_json::{Value, json};

mod checker;

use checker::{fails, holds};

fn written<T: serde::Serialize>(shape: &T) -> Value {
    serde_json::to_value(shape).expect("an answer is written as JSON")
}

fn held(stands: bool) -> Held {
    Held {
        part: "src/lib.rs::parse".to_owned(),
        held_by: "its signature and body".to_owned(),
        stands: stands.then(|| "as it was".to_owned()),
        unchanged: stands.then_some(true),
    }
}

fn link(through: bool) -> Link {
    Link {
        from: "src/a.rs".to_owned(),
        to: "src/b.rs".to_owned(),
        uses: 3,
        exact: 2,
        through: through.then(|| "src/b.rs::inner".to_owned()),
    }
}

fn part(full: bool) -> Part {
    Part {
        part: "src/a.rs".to_owned(),
        kind: "file".to_owned(),
        name: "a.rs".to_owned(),
        children: 4,
        totals: Totals {
            tokens: 1_200,
            cache_read: 48_000,
            lines: full.then_some(31),
            fixes: full.then_some(2),
            decisions: 1,
        },
    }
}

fn tier(compiled: bool) -> Tier {
    Tier {
        compilers: if compiled {
            vec![
                Compiler {
                    tool: "rust-analyzer 1.0".to_owned(),
                    commit: "0".repeat(40),
                    files: 12,
                    still: 11,
                },
                Compiler {
                    tool: "scip-python 0.6.8".to_owned(),
                    commit: "0".repeat(40),
                    files: 3,
                    still: 3,
                },
            ]
        } else {
            Vec::new()
        },
        best_effort_files: 1,
        unread: if compiled {
            vec![Unread {
                kind: "Kotlin".to_owned(),
                files: 2,
            }]
        } else {
            Vec::new()
        },
        generated: if compiled {
            vec![Generated {
                from: "Protobuf".to_owned(),
                files: 4,
            }]
        } else {
            Vec::new()
        },
    }
}

fn decision(full: bool) -> Decision {
    Decision {
        record: format!("{}.md", "a".repeat(64)),
        quoted: Quoted {
            what: "Parse it once.".to_owned(),
            why: full.then(|| "Twice was slow.".to_owned()),
            turned_down: if full {
                vec!["Cache it.".to_owned()]
            } else {
                Vec::new()
            },
            rule: full.then(|| "One pass.".to_owned()),
            held_by: full.then(|| "parses_once".to_owned()),
        },
        by: if full {
            By::Agent {
                model: Some("m".to_owned()),
                session: Some("s".to_owned()),
            }
        } else {
            By::Person
        },
        at: "2026-12-19T22:00:00.000Z".to_owned(),
        introduced: Introduced {
            commit: full.then(|| "0".repeat(40)),
            said: "not committed yet".to_owned(),
            whose: if full {
                Whose::SomeoneElse
            } else {
                Whose::ThisMachine
            },
        },
        superseded_by_someone_else: if full {
            vec![format!("{}.md", "c".repeat(64))]
        } else {
            Vec::new()
        },
        superseded_by_more: full.then_some(3),
        withdrawn_by_someone_else: if full {
            vec![format!("{}.md", "d".repeat(64))]
        } else {
            Vec::new()
        },
        withdrawn_by_more: full.then_some(1),
        parts: vec![held(full)],
        place: if full { Place::Shared } else { Place::Private },
        rule_held: full.then(|| RuleHeld {
            by: "proof".to_owned(),
            test: None,
            report: Some(".code-proof/breeze/clamp/REPORT.md".to_owned()),
            found: Some(true),
            outcome: Some("bug confirmed".to_owned()),
            parts: vec![ProofStands {
                part: "src/lib.rs::clamp".to_owned(),
                stands: "its body changed since".to_owned(),
                unchanged: Some(false),
            }],
        }),
        changed_since: full.then(|| ChangedSince {
            commits: vec![CommitSeen {
                commit: "0".repeat(40),
                at: "2026-12-20T09:00:00.000Z".to_owned(),
                work: "bug fix".to_owned(),
                author: "Ada".to_owned(),
                subject: "fix: parse once".to_owned(),
            }],
            left_out: 2,
        }),
    }
}

fn work(full: bool) -> Work {
    let row = WorkRow {
        work: "feature".to_owned(),
        commits: 2,
        added: 30,
        removed: 4,
    };
    Work {
        read: full,
        commits_read: full.then_some(2),
        commits_in_all: full.then_some(3),
        oldest_read: full.then(|| "2026-12-01T09:00:00.000Z".to_owned()),
        said: "lines add up the tree".to_owned(),
        own: if full { vec![row.clone()] } else { Vec::new() },
        with_parts_under: vec![row],
        agents: AgentEdits {
            said: "an edit is its file's".to_owned(),
            own: Edits {
                edits: u64::from(full),
                counted: u64::from(full),
                added: if full { 3 } else { 0 },
                removed: 0,
            },
            with_parts_under: Edits {
                edits: 4,
                counted: 3,
                added: 12,
                removed: 5,
            },
            untied: Edits {
                edits: 2,
                counted: 2,
                added: 9,
                removed: 9,
            },
        },
    }
}

fn attention(full: bool) -> AttentionRead {
    let row = |model: &str, input| TokenRow {
        model: model.to_owned(),
        input,
        output: 3,
        cache_write: 5,
        cache_read: 7,
    };
    AttentionRead {
        read: true,
        turns_read: 3,
        turns_tied: 2,
        rule: "turn-places".to_owned(),
        said: "each turn's tokens shared among its places".to_owned(),
        unread: full.then(|| "the store is locked".to_owned()),
        own: if full {
            vec![row("claude-opus-5-5", 1)]
        } else {
            Vec::new()
        },
        with_parts_under: vec![row("claude-opus-5-5", 2)],
        measured: vec![row("claude-opus-5-5", 4), row("claude-haiku-5-5", 1)],
        untied: vec![row("claude-opus-5-5", 2), row("claude-haiku-5-5", 1)],
    }
}

fn proofs(full: bool) -> Proofs {
    let text = |text: &str| QuotedText {
        text: text.to_owned(),
        cut: false,
    };
    let proof = Proof {
        report: ".code-proof/breeze/clamp/REPORT.md".to_owned(),
        part: "src/lib.rs::clamp".to_owned(),
        outcome: full.then(|| "no bug found in the encoding".to_owned()),
        stands: "as it was".to_owned(),
        unchanged: full.then_some(true),
        checked_at: full.then(|| "0".repeat(40)),
        introduced: Introduced {
            commit: None,
            said: "not committed".to_owned(),
            whose: Whose::NotCommitted,
        },
        quoted: ProofQuoted {
            entry: text("clamp"),
            said: text("no bug found in the encoding"),
            rule: full.then(|| text("A percent stays within 0 and 100.")),
            checked: full.then(|| text("- **Inputs:** any u64.")),
            not_checked: full.then(|| QuotedText {
                text: "termination".to_owned(),
                cut: true,
            }),
        },
    };
    Proofs {
        said: "read from .code-proof/breeze/".to_owned(),
        shown: vec![proof],
        total: 2,
        unreadable: usize::from(full),
        left_out: 1,
    }
}

fn node(full: bool) -> NodeRead {
    NodeRead {
        part: "src/a.rs".to_owned(),
        kind: "file".to_owned(),
        name: "a.rs".to_owned(),
        parent: full.then(|| "src".to_owned()),
        code: Code {
            children: vec![part(full)],
            links: vec![link(full)],
            tier: tier(full),
            left_out: LeftOut { parts: 1, links: 0 },
        },
        decisions: Decisions {
            shown: vec![decision(full)],
            total: 2,
            on_changed_code: 1,
            superseded: 0,
            withdrawn: 0,
            unreadable: 0,
            left_out: 1,
        },
        work: work(full),
        attention: attention(full),
        proofs: proofs(full),
        budget: Spend::new(None).budget(),
    }
}

fn graph(full: bool) -> GraphRead {
    GraphRead {
        at: ".".to_owned(),
        parts: vec![part(full)],
        links: vec![link(full)],
        tier: tier(full),
        left_out: LeftOut::default(),
        budget: Spend::new(Some(300)).budget(),
    }
}

/// A level of the structure, with everything a component may leave out in it
/// or, where not `full`, left out.
fn drawn_structure(full: bool) -> DrawnStructure {
    DrawnStructure {
        structure: StructureRead {
            at: if full {
                vec!["shell".to_owned()]
            } else {
                Vec::new()
            },
            read_from: if full {
                StructureFrom::Written
            } else {
                StructureFrom::Uses
            },
            said: "named in the file".to_owned(),
            components: vec![Component {
                name: "editor".to_owned(),
                is: if full {
                    ComponentIs::Component
                } else {
                    ComponentIs::Group
                },
                purpose: full.then(|| "Files edited.".to_owned()),
                holds: vec!["src/editor.rs".to_owned()],
                more_held: 0,
                part: full.then(|| "src/editor.rs".to_owned()),
                files: 1,
                opens: false,
                label: vec!["editor".to_owned(), "Files edited".to_owned()],
                tokens: 10,
                cache_read: 20,
                lines: full.then_some(30),
            }],
            links: vec![Link {
                from: "editor".to_owned(),
                to: "text".to_owned(),
                uses: 3,
                exact: 2,
                through: None,
            }],
            tests: 4,
            unfit: if full {
                vec!["`editor` holds `gone.rs`, and no code is there now".to_owned()]
            } else {
                Vec::new()
            },
            tier: tier(full),
            left_out: LeftOut { parts: 0, links: 1 },
            budget: Spend::new(None).budget(),
        },
        drawing: Drawing::Boxes(Boxes {
            columns: 16,
            rows: 4,
            boxes: vec![DrawnBox {
                part: "editor".to_owned(),
                column: 0,
                row: 0,
                width: 16,
                height: 4,
            }],
            lines: Vec::new(),
            implied: Vec::new(),
        }),
    }
}

/// A level drawn as boxes, with a line and a link left out, and as a
/// matrix.
fn drawings() -> [Drawing; 2] {
    [
        Drawing::Boxes(Boxes {
            columns: 20,
            rows: 9,
            boxes: vec![DrawnBox {
                part: "src".to_owned(),
                column: 0,
                row: 1,
                width: 7,
                height: 3,
            }],
            lines: vec![DrawnLine {
                from: "src".to_owned(),
                to: "docs".to_owned(),
                rises: false,
                route: vec![[2, 4], [2, 5], [12, 5], [12, 6]],
            }],
            implied: vec![LinkEnds {
                from: "src".to_owned(),
                to: "lib".to_owned(),
            }],
        }),
        Drawing::Matrix(Matrix {
            why: "more parts than are drawn".to_owned(),
            parts: vec!["src".to_owned(), "docs".to_owned()],
            uses: vec![vec![0, 3], vec![1, 0]],
        }),
    ]
}

fn lines() -> Lines {
    Lines {
        path: "src/shapes.rs".to_owned(),
        first: 3,
        last: 9,
    }
}

fn card(full: bool) -> CardRead {
    CardRead {
        part: "rust . shapes 0.1.0 shapes/area().".to_owned(),
        kind: "function".to_owned(),
        name: "area()".to_owned(),
        parent: full.then(|| "src/shapes.rs".to_owned()),
        at: full.then(lines),
        signature: full.then(|| "pub fn area(width: u32, height: u32) -> u32".to_owned()),
        provenance: Provenance::Derived,
        known: if full {
            Known::BestEffort
        } else {
            Known::Exact
        },
        best_effort_because: if full {
            vec!["1 of its 3 uses is read from the text alone".to_owned()]
        } else {
            Vec::new()
        },
        used_by: UsedBy {
            parts: 2,
            uses: 3,
            exact: 2,
            calls: 3,
            references: 0,
            imports: 0,
            implements: 0,
            passes: 0,
            provenance: Provenance::Derived,
            users: vec![User {
                part: "src/report.rs".to_owned(),
                kind: "file".to_owned(),
                uses: 2,
                exact: 2,
                known: Known::Exact,
                provenance: Provenance::Derived,
            }],
            left_out: 1,
        },
        parameters: if full {
            vec![CardParameter {
                part: "rust . shapes 0.1.0 shapes/area().(width)".to_owned(),
                name: "width".to_owned(),
                written: "width: u32".to_owned(),
                at: lines(),
            }]
        } else {
            Vec::new()
        },
        parameters_left_out: usize::from(full),
        unread: if full {
            vec!["parameters: not read".to_owned()]
        } else {
            Vec::new()
        },
    }
}

fn find(full: bool) -> FindRead {
    FindRead {
        text: "area".to_owned(),
        found: vec![Found {
            part: "src/area.rs".to_owned(),
            kind: "file".to_owned(),
            name: "area.rs".to_owned(),
            at: full.then(lines),
            provenance: Provenance::Derived,
        }],
        total: 4,
        left_out: 3,
        decisions: DecisionsFound {
            found: vec![decision_found(full)],
            total: 3,
            superseded: 1,
            withdrawn: 1,
            unreadable: 1,
            left_out: 2,
        },
        budget: Spend::<niobe_logos_proto::budget::Json>::measured(None).budget(),
    }
}

fn decision_found(full: bool) -> DecisionFound {
    let whole = decision(full);
    DecisionFound {
        record: whole.record,
        quoted: QuotedFound {
            what: whole.quoted.what,
            why: full.then(|| QuotedText {
                text: "Twice was slow.".to_owned(),
                cut: true,
            }),
            turned_down: whole.quoted.turned_down,
            rule: whole.quoted.rule,
        },
        by: whole.by,
        at: whole.at,
        introduced: whole.introduced,
        superseded_by_someone_else: whole.superseded_by_someone_else,
        superseded_by_more: whole.superseded_by_more,
        withdrawn_by_someone_else: whole.withdrawn_by_someone_else,
        withdrawn_by_more: whole.withdrawn_by_more,
        parts: whole.parts,
        place: whole.place,
        provenance: Provenance::Asserted,
    }
}

fn refs(full: bool) -> RefsRead {
    RefsRead {
        part: "src/shapes.rs".to_owned(),
        kind: "file".to_owned(),
        known: Known::BestEffort,
        best_effort_because: if full {
            vec!["read from the text alone".to_owned()]
        } else {
            Vec::new()
        },
        refs: vec![Ref {
            from: "src/report.rs".to_owned(),
            how: How::Imports,
            path: full.then(|| "src/report.rs".to_owned()),
            line: full.then_some(1),
            known: Known::BestEffort,
            rule: full.then(|| "same-name".to_owned()),
            through: full.then(|| "src/lib.rs".to_owned()),
            provenance: Provenance::Derived,
        }],
        total: 1,
        exact: 0,
        left_out: 0,
    }
}

fn mark() -> Mark {
    Mark {
        part: "cargo repo . area/area().".to_owned(),
        first: 3,
        last: 9,
        decisions: 2,
        rules: 1,
        theirs: 0,
    }
}

#[test]
fn every_answer_holds_to_its_schema_with_every_field_and_with_none_it_may_leave_out() {
    for full in [true, false] {
        holds(ANSWERS_SCHEMA, &written(&node(full)));
        holds(ANSWERS_SCHEMA, &written(&graph(full)));
        holds(ANSWERS_SCHEMA, &written(&card(full)));
        holds(ANSWERS_SCHEMA, &written(&find(full)));
        holds(ANSWERS_SCHEMA, &written(&refs(full)));
    }
    for marks in [Vec::new(), vec![mark()]] {
        holds(
            ANSWERS_SCHEMA,
            &written(&Marked {
                path: "src/area.rs".to_owned(),
                file: Standing {
                    decisions: 1,
                    rules: 0,
                    theirs: 1,
                },
                marks,
                left_out: 2,
            }),
        );
    }
    for full in [true, false] {
        holds(ANSWERS_SCHEMA, &written(&drawn_structure(full)));
    }
    for drawing in drawings() {
        holds(
            ANSWERS_SCHEMA,
            &written(&DrawnGraph {
                graph: graph(true),
                drawing,
            }),
        );
    }
    for landed in [Landed::Named, Landed::Changed, Landed::Repository] {
        holds(
            ANSWERS_SCHEMA,
            &written(&Decided {
                record: format!("{}.md", "b".repeat(64)),
                landed,
                said: "on the part named".to_owned(),
                parts: vec![held(false)],
                by: By::Agent {
                    model: None,
                    session: None,
                },
                kept: Kept {
                    place: Place::Shared,
                    path: ".logos/records/b.md".to_owned(),
                    already_there: false,
                },
            }),
        );
    }
}

#[test]
fn every_word_for_whose_a_record_is_holds_to_the_schema() {
    for whose in [
        Whose::ThisMachine,
        Whose::NotCommitted,
        Whose::Yours,
        Whose::SomeoneElse,
        Whose::NotKnown,
    ] {
        let mut answer = node(true);
        for one in &mut answer.decisions.shown {
            one.introduced.whose = whose;
        }
        holds(ANSWERS_SCHEMA, &written(&answer));
    }
}

#[test]
fn an_answer_with_a_field_its_schema_does_not_name_breaks_it() {
    let mut value = written(&node(true));
    value
        .as_object_mut()
        .expect("an object")
        .insert("extra".to_owned(), json!(1));
    fails(ANSWERS_SCHEMA, &value);
    let mut unread = written(&node(false));
    unread["attention"]["read"] = json!(false);
    fails(ANSWERS_SCHEMA, &unread);
    let mut outcome = written(&node(false));
    outcome["proofs"]["shown"][0]["outcome"] = json!("proved");
    fails(ANSWERS_SCHEMA, &outcome);
    let mut tokens = written(&node(false));
    tokens["attention"]["measured"][0]["cache_read"] = json!(-1);
    fails(ANSWERS_SCHEMA, &tokens);
    let mut work = written(&node(false));
    work["work"]["read"] = json!("no");
    fails(ANSWERS_SCHEMA, &work);
    let mut row = written(&node(false));
    row["work"]["with_parts_under"][0]["work"] = json!("chores");
    fails(ANSWERS_SCHEMA, &row);
    let mut said = written(&card(false));
    said["provenance"] = json!("guessed");
    fails(ANSWERS_SCHEMA, &said);
    let mut unsaid = written(&card(false));
    unsaid["used_by"]["users"][0]
        .as_object_mut()
        .expect("an object")
        .remove("provenance");
    fails(ANSWERS_SCHEMA, &unsaid);
    let mut none_left = written(&card(true));
    none_left["parameters_left_out"] = json!(0);
    fails(ANSWERS_SCHEMA, &none_left);
    let mut how = written(&refs(false));
    how["refs"][0]["how"] = json!("borrows");
    fails(ANSWERS_SCHEMA, &how);
}

#[test]
fn every_question_a_client_writes_holds_to_its_schema_and_reads_back() {
    let decide = json!({
        "what": "Parse it once.",
        "why": "Twice was slow.",
        "turned_down": ["Cache it."],
        "about": "src/lib.rs:3",
        "rule": "One pass.",
        "test": "parses_once",
        "supersedes": "abc",
        "private": true
    });
    holds(DECIDE_SCHEMA, &decide);
    let read: Decide = serde_json::from_value(decide.clone()).expect("read");
    assert_eq!(written(&read), decide);
    holds(DECIDE_SCHEMA, &json!({ "what": "x" }));
    fails(DECIDE_SCHEMA, &json!({ "what": "" }));
    fails(
        DECIDE_SCHEMA,
        &json!({ "what": "x", "by": { "kind": "person" } }),
    );

    let node = json!({ "part": "src/lib.rs::parse", "budget": 500 });
    holds(NODE_SCHEMA, &node);
    holds(NODE_SCHEMA, &json!({}));
    let read: Node = serde_json::from_value(node.clone()).expect("read");
    assert_eq!(written(&read), node);

    let find = json!({ "text": "parse", "budget": 500 });
    holds(FIND_SCHEMA, &find);
    fails(FIND_SCHEMA, &json!({}));
    fails(FIND_SCHEMA, &json!({ "text": "" }));
    let read: Find = serde_json::from_value(find.clone()).expect("read");
    assert_eq!(written(&read), find);

    let graph = json!({ "at": "src", "budget": 500 });
    holds(GRAPH_SCHEMA, &graph);
    let read: Graph = serde_json::from_value(graph.clone()).expect("read");
    assert_eq!(written(&read), graph);
}

#[test]
fn a_key_no_question_holds_is_refused_by_the_schema_and_by_the_reader() {
    for (text, value) in [
        (DECIDE_SCHEMA, json!({ "what": "x", "becuase": "y" })),
        (NODE_SCHEMA, json!({ "node": "src" })),
        (GRAPH_SCHEMA, json!({ "part": "src" })),
        (FIND_SCHEMA, json!({ "text": "x", "regex": true })),
    ] {
        fails(text, &value);
    }
    assert!(serde_json::from_value::<Decide>(json!({ "what": "x", "becuase": "y" })).is_err());
    assert!(serde_json::from_value::<Node>(json!({ "node": "src" })).is_err());
    assert!(serde_json::from_value::<Graph>(json!({ "part": "src" })).is_err());
    assert!(serde_json::from_value::<Find>(json!({ "text": "x", "regex": true })).is_err());
}

#[test]
fn a_serve_line_holds_to_its_schema_and_its_decision_says_who_decided() {
    let line = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "decide",
        "params": {
            "what": "Parse it once.",
            "by": { "kind": "agent", "model": "m", "session": "s" }
        }
    });
    holds(SERVE_SCHEMA, &line);
    let (decide, by) = serde_json::from_value::<ServeDecide>(line["params"].clone())
        .expect("read")
        .split();
    assert_eq!(decide.what, "Parse it once.");
    assert_eq!(
        by,
        Some(By::Agent {
            model: Some("m".to_owned()),
            session: Some("s".to_owned())
        })
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": "a", "method": "node", "params": { "part": "src" } }),
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "graph" }),
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "find", "params": { "text": "parse" } }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "find" }),
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "structure" }),
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "structure", "params": { "at": ["a", "b"] } }),
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "drawn", "params": { "at": "src" } }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "structure", "params": { "at": "a" } }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "drawn", "params": { "part": "src" } }),
    );
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "marks", "params": { "path": "src/area.rs" } }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "marks", "params": {} }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "forget" }),
    );
    let withdraw =
        json!({ "record": "3fa1b2c4d5e6", "why": "Not so.", "by": { "kind": "person" } });
    holds(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 4, "method": "withdraw", "params": withdraw }),
    );
    let read: Withdraw = serde_json::from_value(withdraw.clone()).expect("read");
    assert_eq!(written(&read), withdraw);
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 4, "method": "withdraw", "params": { "why": "x" } }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "decide", "params": { "what": "x", "by": { "kind": "robot" } } }),
    );
}

#[test]
fn a_commit_told_with_its_session_holds_to_the_schemas_both_ways() {
    let line = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "committed",
        "params": { "commit": "a".repeat(40), "session": "niobe:7" }
    });
    holds(SERVE_SCHEMA, &line);
    let read: Committed = serde_json::from_value(line["params"].clone()).expect("read");
    assert_eq!(written(&read), line["params"]);
    for params in [
        json!({ "commit": "a".repeat(40) }),
        json!({ "commit": "a".repeat(40), "session": "s", "model": "m" }),
    ] {
        fails(
            SERVE_SCHEMA,
            &json!({ "jsonrpc": "2.0", "id": 3, "method": "committed", "params": params }),
        );
        assert!(serde_json::from_value::<Committed>(params).is_err());
    }
    for already_there in [false, true] {
        holds(
            ANSWERS_SCHEMA,
            &written(&Linked {
                commit: "a".repeat(40),
                session: "niobe:7".to_owned(),
                already_there,
            }),
        );
    }
}

#[test]
fn a_decision_taken_back_holds_to_its_schema_however_it_was_done() {
    for (how, stands_again) in [
        (Undone::Deleted, None),
        (Undone::Recorded, Some(format!("{}.md", "b".repeat(64)))),
    ] {
        let withdrawn = Withdrawn {
            record: format!("{}.md", "a".repeat(64)),
            done: vec![TakenBack {
                how,
                place: Place::Shared,
                path: ".logos/records/a.md".to_owned(),
                said: "in no commit, so its file is deleted".to_owned(),
            }],
            stands_again,
        };
        holds(ANSWERS_SCHEMA, &written(&withdrawn));
    }
}
