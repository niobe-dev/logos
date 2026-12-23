// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! HTTP routes joined across languages: a request a TypeScript client, a
//! Vue component or a Feign client writes, joined best effort to the
//! Python, JavaScript, Go, Rust, Java or Kotlin handler that serves its
//! path, with no compiler's answer to replace it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use niobe_logos_cli::graph::{self, File, Graph};
use niobe_logos_core::{Known, Label, LinkKind, RepoPath, Sha256};
use niobe_logos_syntax::{FileItems, Languages, Reading, Surroundings};

/// The syntax crate's fixture of a Python, a Go, a Rust, a Java and a
/// Kotlin service, an Express server and the web client calling them.
const FIXTURE: &str = "../niobe-logos-syntax/tests/fixtures/routes";

const FILES: [&str; 8] = [
    "api/server.py",
    "server/app.js",
    "web/src/client.ts",
    "web/src/Gallery.vue",
    "gosvc/routes.go",
    "rsvc/src/routes.rs",
    "jvsvc/src/Stencils.java",
    "ktsvc/src/Swatches.kt",
];

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

fn read(written: &[(&str, String)]) -> Vec<Read> {
    let languages = Languages::built_in();
    let around = Surroundings::new("routes");
    written
        .iter()
        .map(|(path, source)| {
            let path = RepoPath::new(path).expect("the test names a path inside the repository");
            let language = languages.of(&path).expect("a file of a language read");
            let items = language
                .read(source, &language.place(&path, &around), Reading::Whole)
                .expect("the source reads");
            Read {
                path,
                content: Sha256::of(source.as_bytes()),
                items,
            }
        })
        .collect()
}

fn fixture() -> Vec<(&'static str, String)> {
    FILES
        .iter()
        .map(|file| {
            let source =
                fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the fixture is there");
            (*file, source)
        })
        .collect()
}

fn graph_of(read: &[Read]) -> Graph {
    let files: Vec<File<'_>> = read
        .iter()
        .map(|file| File {
            path: &file.path,
            content: file.content,
            items: &file.items,
        })
        .collect();
    graph::build(&files, &HashMap::new(), &Languages::built_in()).expect("a graph")
}

/// Each use joined by a route's path, its ends as written.
fn routed(graph: &Graph) -> BTreeSet<(String, String)> {
    let http = Known::BestEffort(Label::new("http-path").expect("a label"));
    graph
        .uses()
        .iter()
        .filter(|one| one.known == http)
        .map(|one| {
            assert_eq!(one.kind, LinkKind::Calls, "a request calls its handler");
            (one.from.to_string(), one.to.to_string())
        })
        .collect()
}

#[test]
fn each_request_is_joined_to_every_handler_serving_its_path_whatever_its_language() {
    let graph = graph_of(&read(&fixture()));
    let expected: BTreeSet<(String, String)> = [
        (
            "npm . . web/src/`client.ts`/loadShapes().",
            "python routes . `api.server`/list_shapes().",
        ),
        (
            "npm . . web/src/`client.ts`/loadShape().",
            "python routes . `api.server`/get_shape().",
        ),
        (
            "npm . . web/src/`client.ts`/saveDrawing.",
            "python routes . `api.server`/drawing().",
        ),
        (
            "web/src/Gallery.vue",
            "npm . . server/`app.js`/listDrawings().",
        ),
        (
            "npm . . web/src/`client.ts`/loadPalette().",
            "python routes . `api.server`/get_palette().",
        ),
        (
            "npm . . web/src/`client.ts`/loadLayer.",
            "gomod routes . gosvc/handlers#layer().",
        ),
        (
            "npm . . web/src/`client.ts`/loadInk.",
            "cargo rsvc . routes/list_canvases().",
        ),
        (
            "npm . . web/src/`client.ts`/loadStencil.",
            "maven . . jvsvc/Stencils#stencil().",
        ),
        (
            "npm . . web/src/`client.ts`/loadRuler.",
            "maven . . jvsvc/Rulers#ruler().",
        ),
        (
            "maven . . jvsvc/Inks#ink().",
            "cargo rsvc . routes/list_canvases().",
        ),
        (
            "npm . . web/src/`client.ts`/loadSwatch.",
            "maven . . ktsvc/Swatches#swatch().",
        ),
        (
            "npm . . web/src/`client.ts`/loadGallery.",
            "maven . . ktsvc/Application#gallery().",
        ),
    ]
    .into_iter()
    .map(|(from, to)| (from.to_owned(), to.to_owned()))
    .collect();
    assert_eq!(
        routed(&graph),
        expected,
        "`loadShape` GETs `/api/shapes/*`, which `remove` DELETEs and `app.js` PUTs; \
         `drawing` serves any method; `/api/drawings` and `/api/drawings/*` are two routes; \
         gin's `GET` and `Any` on one path are both `layer`'s; a Feign client's request is \
         joined as a script's is, and Ktor's handler is the function its route is written in"
    );
}

#[test]
fn a_part_requesting_a_route_twice_or_serving_it_itself_is_one_use_or_none() {
    let written = [
        (
            "web/twice.ts",
            "export async function both() {\n  await fetch('/api/shapes');\n  \
             await fetch('/api/shapes?page=2');\n}\n"
                .to_owned(),
        ),
        (
            "server/self.js",
            "function loop(req, res) {\n  return fetch('/api/loop');\n}\napp.get('/api/loop', loop);\n\
             app.get('/api/shapes', both);\n"
                .to_owned(),
        ),
    ];
    let graph = graph_of(&read(&written));
    assert_eq!(
        routed(&graph),
        BTreeSet::from([(
            "npm . . web/`twice.ts`/both().".to_owned(),
            "server/self.js".to_owned(),
        )]),
        "`loop` serves what it requests, and `both`, named by a registration in a file that \
         defines no `both`, is served from that file"
    );
}

#[test]
fn a_request_meets_a_route_only_where_each_segment_agrees_or_either_is_a_parameter() {
    let written = [
        (
            "web/client.ts",
            "export const seven = () => fetch(`/api/shapes/7`);\n\
             export const teams = () => fetch(`/api/teams/${id}`);\n"
                .to_owned(),
        ),
        (
            "service/views.py",
            "@app.get('/api/shapes/{id}')\ndef shape(id):\n    pass\n".to_owned(),
        ),
    ];
    assert_eq!(
        routed(&graph_of(&read(&written))),
        BTreeSet::from([(
            "npm . . web/`client.ts`/seven.".to_owned(),
            "python routes . `service.views`/shape().".to_owned(),
        )]),
        "`/api/shapes/7` is a `/api/shapes/*`, and `/api/teams/*` is none"
    );
}

#[test]
fn a_request_is_joined_to_the_handlers_whose_parameters_line_up_with_its_own() {
    let written = [
        (
            "web/client.ts",
            "export const latest = () => fetch('/api/shapes/latest');\n\
             export const one = (id) => fetch(`/api/shapes/${id}`);\n\
             export const act = (action) => fetch(`/api/palettes/${action}`);\n"
                .to_owned(),
        ),
        (
            "service/views.py",
            "@app.get('/api/shapes/{shape_id}')\ndef shape(shape_id):\n    pass\n\n\
             @app.get('/api/shapes/latest')\ndef newest():\n    pass\n\n\
             @app.get('/api/palettes/warm')\ndef warm():\n    pass\n\n\
             @app.get('/api/palettes/cool')\ndef cool():\n    pass\n"
                .to_owned(),
        ),
    ];
    let joined = |from: &str, to: &str| {
        (
            format!("npm . . web/`client.ts`/{from}."),
            format!("python routes . `service.views`/{to}()."),
        )
    };
    assert_eq!(
        routed(&graph_of(&read(&written))),
        BTreeSet::from([
            joined("latest", "newest"),
            joined("one", "shape"),
            joined("act", "warm"),
            joined("act", "cool"),
        ]),
        "`latest` is the handler written for it, `${{id}}` the one with a parameter there, and \
         `${{action}}` may be either palette when no handler has a parameter there"
    );
}

#[test]
fn a_request_too_vague_to_name_a_handler_or_crossing_one_is_joined_to_none() {
    let handlers: String = ["start", "stop", "pause", "resume"]
        .iter()
        .map(|verb| {
            format!("@app.post('/api/agents/{{name}}/{verb}')\ndef {verb}(name):\n    pass\n\n")
        })
        .collect();
    let written = [
        (
            "web/client.ts",
            "export const toggle = (name, on) => \
             fetch(`/api/agents/${name}/${on ? 'stop' : 'start'}`, { method: 'POST' });\n\
             export const halt = (name, id) => \
             fetch(`/api/agents/${name}/runs/${id}`, { method: 'POST' });\n"
                .to_owned(),
        ),
        (
            "service/views.py",
            format!(
                "{handlers}@app.post('/api/agents/{{name}}/{{run}}/stop')\ndef halted(name, run):\n    pass\n"
            ),
        ),
    ];
    assert_eq!(
        routed(&graph_of(&read(&written))),
        BTreeSet::new(),
        "`toggle` meets four handlers by its parameter alone, and `halt` meets `halted` only \
         with a parameter on each side at two places"
    );
}

#[test]
fn a_route_a_go_test_file_serves_is_joined_to_no_request() {
    let written = [
        (
            "web/client.ts",
            "export const shapes = () => fetch('/api/shapes');\n".to_owned(),
        ),
        (
            "gosvc/serve.go",
            "package gosvc\n\nfunc wire(mux *http.ServeMux) {\n\tmux.HandleFunc(\"GET /api/shapes\", list)\n}\n\nfunc list() {}\n"
                .to_owned(),
        ),
        (
            "gosvc/serve_test.go",
            "package gosvc\n\nfunc stub(mux *http.ServeMux) {\n\tmux.HandleFunc(\"GET /api/shapes\", fake)\n}\n\nfunc fake() {}\n"
                .to_owned(),
        ),
    ];
    assert_eq!(
        routed(&graph_of(&read(&written))),
        BTreeSet::from([(
            "npm . . web/`client.ts`/shapes.".to_owned(),
            "gomod routes . gosvc/list().".to_owned(),
        )]),
        "the test file's `fake` stands in for `list` and serves nothing the client requests"
    );
}
