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
    AgentEdits, AttentionRead, ChangedSince, Code, CommitSeen, Compiler, Decided, Decision,
    Decisions, Edits, Generated, GraphRead, Held, Introduced, Kept, Landed, LeftOut, Link,
    NodeRead, Part, Place, Proof, ProofQuoted, ProofStands, Proofs, Quoted, QuotedText, RuleHeld,
    Tier, TokenRow, Unread, Work, WorkRow,
};
use niobe_logos_proto::ask::{By, Decide, Graph, Node, ServeDecide};
use niobe_logos_proto::budget::Spend;
use niobe_logos_proto::{ANSWERS_SCHEMA, DECIDE_SCHEMA, GRAPH_SCHEMA, NODE_SCHEMA, SERVE_SCHEMA};
use serde_json::{Map, Value, json};

/// The keywords the checker reads; any other in a schema fails the test.
const KNOWN: &[&str] = &[
    "$schema",
    "$id",
    "$defs",
    "$ref",
    "title",
    "description",
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "oneOf",
    "minimum",
    "minLength",
];

fn schema(text: &str) -> Value {
    serde_json::from_str(text).expect("a published schema is JSON")
}

/// Every way `value` breaks `schema`, each as the path to it and why;
/// none where it holds.
fn broken(root: &Value, schema: &Value, value: &Value, at: &str) -> Vec<String> {
    let Some(rules) = schema.as_object() else {
        return vec![format!("{at}: the schema is no object")];
    };
    let mut found = Vec::new();
    for key in rules.keys() {
        if !KNOWN.contains(&key.as_str()) {
            found.push(format!("{at}: the checker does not read `{key}`"));
        }
    }
    if let Some(reference) = rules.get("$ref").and_then(Value::as_str) {
        let name = reference
            .strip_prefix("#/$defs/")
            .expect("a reference names a definition");
        let target = root
            .get("$defs")
            .and_then(|defs| defs.get(name))
            .expect("a reference names a definition that is there");
        found.extend(broken(root, target, value, at));
    }
    if let Some(kind) = rules.get("type") {
        let kinds: Vec<&str> = match kind {
            Value::String(one) => vec![one.as_str()],
            Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
            _ => panic!("{at}: a type is a name or a list of names"),
        };
        if !kinds.iter().any(|kind| is(value, kind)) {
            found.push(format!("{at}: {value} is not {kinds:?}"));
        }
    }
    if let Some(allowed) = rules.get("enum").and_then(Value::as_array)
        && !allowed.contains(value)
    {
        found.push(format!("{at}: {value} is none of {allowed:?}"));
    }
    if let Some(only) = rules.get("const")
        && only != value
    {
        found.push(format!("{at}: {value} is not {only}"));
    }
    if let Some(least) = rules.get("minimum").and_then(Value::as_f64)
        && value.as_f64().is_some_and(|number| number < least)
    {
        found.push(format!("{at}: {value} is under {least}"));
    }
    if let Some(least) = rules.get("minLength").and_then(Value::as_u64) {
        let length = value.as_str().map(|text| text.chars().count() as u64);
        if length.is_some_and(|length| length < least) {
            found.push(format!("{at}: {value} is shorter than {least}"));
        }
    }
    if let Some(choices) = rules.get("oneOf").and_then(Value::as_array) {
        let held = choices
            .iter()
            .filter(|choice| broken(root, choice, value, at).is_empty())
            .count();
        if held != 1 {
            found.push(format!("{at}: {held} of oneOf's choices hold, not one"));
        }
    }
    if let Some(object) = value.as_object() {
        found.extend(object_broken(root, rules, object, at));
    }
    if let (Some(items), Some(array)) = (rules.get("items"), value.as_array()) {
        for (index, item) in array.iter().enumerate() {
            found.extend(broken(root, items, item, &format!("{at}[{index}]")));
        }
    }
    found
}

fn object_broken(
    root: &Value,
    rules: &Map<String, Value>,
    object: &Map<String, Value>,
    at: &str,
) -> Vec<String> {
    let mut found = Vec::new();
    let properties = rules.get("properties").and_then(Value::as_object);
    for required in rules
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !object.contains_key(required) {
            found.push(format!("{at}: `{required}` is missing"));
        }
    }
    for (key, field) in object {
        match properties.and_then(|properties| properties.get(key)) {
            Some(rule) => found.extend(broken(root, rule, field, &format!("{at}.{key}"))),
            None if rules.get("additionalProperties") == Some(&Value::Bool(false)) => {
                found.push(format!("{at}: `{key}` is not allowed"));
            }
            None => {}
        }
    }
    found
}

fn is(value: &Value, kind: &str) -> bool {
    match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_u64() || value.is_i64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => panic!("`{other}` is no JSON type"),
    }
}

fn holds(text: &str, value: &Value) {
    let root = schema(text);
    let found = broken(&root, &root, value, "$");
    assert!(
        found.is_empty(),
        "{value:#}\nbreaks its schema:\n{found:#?}"
    );
}

fn fails(text: &str, value: &Value) {
    let root = schema(text);
    assert!(
        !broken(&root, &root, value, "$").is_empty(),
        "{value:#} should break its schema"
    );
}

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

fn part() -> Part {
    Part {
        part: "src/a.rs".to_owned(),
        kind: "file".to_owned(),
        name: "a.rs".to_owned(),
        children: 4,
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
        },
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
        read: true,
        commits_read: 2,
        commits_in_all: 3,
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
            children: vec![part()],
            links: vec![link(full)],
            tier: tier(full),
            left_out: LeftOut { parts: 1, links: 0 },
        },
        decisions: Decisions {
            shown: vec![decision(full)],
            total: 2,
            on_changed_code: 1,
            superseded: 0,
            unreadable: 0,
            left_out: 1,
        },
        work: work(full),
        attention: attention(full),
        proofs: proofs(full),
        budget: Spend::new(None).budget(),
    }
}

#[test]
fn every_answer_holds_to_its_schema_with_every_field_and_with_none_it_may_leave_out() {
    for full in [true, false] {
        holds(ANSWERS_SCHEMA, &written(&node(full)));
        holds(
            ANSWERS_SCHEMA,
            &written(&GraphRead {
                at: ".".to_owned(),
                parts: vec![part()],
                links: vec![link(full)],
                tier: tier(full),
                left_out: LeftOut::default(),
                budget: Spend::new(Some(300)).budget(),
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
    work["work"]["read"] = json!(false);
    fails(ANSWERS_SCHEMA, &work);
    let mut row = written(&node(false));
    row["work"]["with_parts_under"][0]["work"] = json!("chores");
    fails(ANSWERS_SCHEMA, &row);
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
    ] {
        fails(text, &value);
    }
    assert!(serde_json::from_value::<Decide>(json!({ "what": "x", "becuase": "y" })).is_err());
    assert!(serde_json::from_value::<Node>(json!({ "node": "src" })).is_err());
    assert!(serde_json::from_value::<Graph>(json!({ "part": "src" })).is_err());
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
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "forget" }),
    );
    fails(
        SERVE_SCHEMA,
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "decide", "params": { "what": "x", "by": { "kind": "robot" } } }),
    );
}
