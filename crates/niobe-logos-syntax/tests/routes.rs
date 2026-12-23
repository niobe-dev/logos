// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The HTTP routes Python and JavaScript files serve and request, on the
//! syntax tier: which calls are read as routes, the path each is read as,
//! the part each is placed in, and how the routes are stored.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

#[allow(
    dead_code,
    reason = "the routes are read from tables of no lines or kinds"
)]
mod readme;

use std::fs;
use std::path::Path;

use niobe_logos_core::RepoPath;
use niobe_logos_core::sha256::Hasher;
use niobe_logos_syntax::{
    FileItems, JAVASCRIPT_PARSER, Languages, PYTHON_PARSER, Reading, Role, Surroundings,
    TYPESCRIPT_PARSER, VUE_PARSER,
};

const FIXTURE: &str = "tests/fixtures/routes";

fn read(source: &str, file: &str, reading: Reading) -> FileItems {
    let file = RepoPath::new(file).expect("the test names a path inside the repository");
    let languages = Languages::built_in();
    let language = languages.of(&file).expect("a file of a language read");
    language
        .read(
            source,
            &language.place(&file, &Surroundings::new("routes")),
            reading,
        )
        .expect("a small source within the limit reads")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    read(&source, file, Reading::Whole)
}

/// Each route as the README's tables write it: its line, its role, its
/// method, its path from `/` and the name of the part it is from, or `file`.
fn routes(items: &FileItems) -> Vec<Vec<String>> {
    items
        .endpoints()
        .iter()
        .map(|endpoint| {
            vec![
                endpoint.line().to_string(),
                match endpoint.role() {
                    Role::Serves => "serves".to_owned(),
                    Role::Requests => "requests".to_owned(),
                },
                endpoint.method().unwrap_or("any").to_owned(),
                format!("/{}", endpoint.path().join("/")),
                endpoint.from().map_or_else(
                    || "file".to_owned(),
                    |symbol| symbol.name().as_str().to_owned(),
                ),
            ]
        })
        .collect()
}

#[test]
fn each_file_serves_and_requests_the_routes_its_readme_lists() {
    for row in readme::table(FIXTURE, "Files") {
        let file = &row[0];
        assert_eq!(
            routes(&read_fixture(file)),
            readme::table(FIXTURE, &format!("Routes of `{file}`")),
            "{file}"
        );
    }
}

#[test]
fn a_file_read_for_its_parts_alone_has_no_routes() {
    for row in readme::table(FIXTURE, "Files") {
        let file = &row[0];
        let source =
            fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
        assert!(read(&source, file, Reading::Parts).endpoints().is_empty());
    }
}

#[test]
fn a_registration_with_no_handler_named_is_placed_in_the_part_it_is_written_in() {
    let source = "\
export function mount(app) {
  app.get('/api/health', (req, res) => res.send('ok'));
  app.post('/api/shapes', auth, express.json());
}
";
    assert_eq!(
        routes(&read(source, "server/mount.js", Reading::Whole)),
        [
            ["2", "serves", "GET", "/api/health", "mount"],
            ["3", "serves", "POST", "/api/shapes", "mount"],
        ]
    );
}

#[test]
fn a_client_is_read_whatever_its_object_is_reached_through() {
    let source = "\
class Shapes {
  load() {
    return this.http.get('/api/shapes');
  }
}
const one = await ky.delete(\"/api/shapes/7\");
const two = useFetch('/api/drawings', { lazy: true });
";
    assert_eq!(
        routes(&read(source, "web/shapes.ts", Reading::Whole)),
        [
            ["3", "requests", "GET", "/api/shapes", "load"],
            ["6", "requests", "DELETE", "/api/shapes/7", "file"],
            ["7", "requests", "GET", "/api/drawings", "file"],
        ]
    );
}

#[test]
fn a_python_route_is_read_from_any_string_a_decorator_writes_it_in() {
    let source = "\
@bp.route(r'/api/shapes/<name>')
def shape(name):
    pass

@app.websocket('''/api/live''')
async def live(socket):
    pass

@app.get(f'/api/{VERSION}/drawings')
def drawings():
    pass
";
    assert_eq!(
        routes(&read(source, "service/views.py", Reading::Whole)),
        [
            ["1", "serves", "any", "/api/shapes/*", "shape"],
            ["5", "serves", "any", "/api/live", "live"],
            ["9", "serves", "GET", "/api/*/drawings", "drawings"],
        ]
    );
}

#[test]
fn a_method_is_read_where_the_call_names_it_as_a_literal_and_any_otherwise() {
    let script = "\
fetch('/api/a', { method: 'post' });
fetch('/api/b', { \"method\": `DELETE`, body });
fetch('/api/c', options);
fetch('/api/d', { method: verb });
fetch('/api/e', { body });
app.all('/api/f', handle);
";
    assert_eq!(
        routes(&read(script, "web/verbs.js", Reading::Whole)),
        [
            ["1", "requests", "POST", "/api/a", "file"],
            ["2", "requests", "DELETE", "/api/b", "file"],
            ["3", "requests", "any", "/api/c", "file"],
            ["4", "requests", "any", "/api/d", "file"],
            ["5", "requests", "GET", "/api/e", "file"],
            ["6", "serves", "any", "/api/f", "file"],
        ]
    );
    let python = "\
@app.route('/api/a', methods=['post'])
def a():
    pass

@app.route('/api/b', methods=('GET', 'PUT'))
def b():
    pass

@app.route('/api/c', methods=METHODS)
def c():
    pass
";
    assert_eq!(
        routes(&read(python, "service/verbs.py", Reading::Whole)),
        [
            ["1", "serves", "POST", "/api/a", "a"],
            ["5", "serves", "any", "/api/b", "b"],
            ["9", "serves", "any", "/api/c", "c"],
        ]
    );
}

#[test]
fn a_router_s_prefix_is_read_only_where_it_is_written_from_the_root() {
    let source = "\
from fastapi import APIRouter

shapes = APIRouter(prefix='/api/shapes')
loose = APIRouter(prefix='api/loose')
named = APIRouter(prefix=PREFIX)

@shapes.get('/{id}')
def shape(id):
    pass

@loose.get('/{id}')
def loose_one(id):
    pass

@named.get('/latest')
def latest():
    pass
";
    assert_eq!(
        routes(&read(source, "service/routers.py", Reading::Whole)),
        [
            ["7", "serves", "GET", "/api/shapes/*", "shape"],
            ["15", "serves", "GET", "/latest", "latest"],
        ],
        "`loose`'s prefix is written from no `/`, so its route is no route of its own, and \
         `named`'s is a name"
    );
}

#[test]
fn each_file_of_the_fixture_reads_back_as_it_was_stored() {
    for row in readme::table(FIXTURE, "Files") {
        let items = read_fixture(&row[0]);
        assert_eq!(FileItems::decode(&items.encode()), Ok(items));
    }
}

#[test]
fn a_file_with_no_routes_is_stored_as_it_was_before_routes_were_read() {
    let items = read(
        "def shape():\n    pass\n",
        "service/plain.py",
        Reading::Whole,
    );
    let mut stored = items.encode();
    assert_eq!(FileItems::decode(&stored), Ok(items));
    stored.push(0);
    assert!(
        FileItems::decode(&stored).is_err(),
        "a count of no routes is written by no store, so it is refused"
    );
}

#[test]
fn a_store_cut_inside_its_routes_is_refused() {
    let stored = read_fixture("api/server.py").encode();
    for cut in 1..40 {
        let end = stored.len().saturating_sub(cut);
        assert!(FileItems::decode(&stored[..end]).is_err(), "cut {cut}");
    }
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser versions that store them so.
const STORED: (&str, &str) = (
    "python/4 javascript/4 typescript/4 vue/2",
    "sha256:4f7672bf00855733002c4d3576681f5d5a1becc0257773fd830d7692a6053f41",
);

#[test]
fn the_fixture_is_stored_as_the_parser_versions_say() {
    let mut hasher = Hasher::new();
    for row in readme::table(FIXTURE, "Files") {
        hasher.update(&read_fixture(&row[0]).encode());
    }
    let hash = hasher.finish().to_string();
    let versions = [
        PYTHON_PARSER,
        JAVASCRIPT_PARSER,
        TYPESCRIPT_PARSER,
        VUE_PARSER,
    ]
    .join(" ");

    assert_eq!(
        (versions.as_str(), hash.as_str()),
        STORED,
        "what a file's routes are read into, or how they are stored, changed: raise the parser \
         of each language that reads them, so that an index stored by the old reader is read \
         again, and write the new pair here"
    );
}
