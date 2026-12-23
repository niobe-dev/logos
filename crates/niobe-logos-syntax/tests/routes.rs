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
    FileItems, GO_PARSER, JAVA_PARSER, JAVASCRIPT_PARSER, KOTLIN_PARSER, Languages, PARSER,
    PYTHON_PARSER, Reading, Role, Surroundings, TYPESCRIPT_PARSER, VUE_PARSER,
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
fn a_go_get_on_a_client_requests_and_a_route_s_prefix_is_every_route_around_it() {
    let source = "\
package shapes

func wire(r chi.Router, client *http.Client, api *resty.Client) {
	http.Get(\"/api/shapes\")
	client.Get(\"/api/shapes\")
	api.R().Get(\"/api/shapes\")
	r.Route(\"/api\", func(r chi.Router) {
		r.Route(\"/v1\", func(r chi.Router) {
			r.Delete(`/shapes/{id}`, drop)
		})
	})
	r.Post(\"/api/sha\\x70es\", drop)
}

func drop() {}
";
    assert_eq!(
        routes(&read(source, "shapes/wire.go", Reading::Whole)),
        [["9", "serves", "DELETE", "/api/v1/shapes/*", "drop"]],
        "`http.Get` and each client's `Get` request rather than serve, and a path holding an \
         escape is not read as written"
    );
}

#[test]
fn a_go_group_s_prefix_is_read_however_it_is_written_and_only_from_a_group() {
    let source = "\
package shapes

func wire(r *gin.Engine, m *mux.Router, app *fiber.App) {
	v1 := r.Group(\"v1\")
	v1.GET(\"/shapes\", list)
	static := r.Static(\"/assets\", \"./public\")
	static.GET(\"/logo\", logo)
	api := m.PathPrefix(\"/api\").Subrouter()
	api.HandleFunc(`/files/{name:[a-z\\.]+}`, file)
	app.All(\"/api/any\", list)
	app.Route(\"/admin\", logged(app.Get(\"/health\", logo)))
	m.Handle(\"POST /api/shapes\", protect(http.MethodPost, limit(http.HandlerFunc(h.add))))
}

func (h *Shapes) add() {}
func list() {}
func logo() {}
func file() {}
";
    assert_eq!(
        routes(&read(source, "shapes/groups.go", Reading::Whole)),
        [
            ["5", "serves", "GET", "/v1/shapes", "list"],
            ["7", "serves", "GET", "/logo", "logo"],
            ["9", "serves", "any", "/api/files/*", "file"],
            ["10", "serves", "any", "/api/any", "list"],
            ["11", "serves", "GET", "/health", "logo"],
            ["12", "serves", "POST", "/api/shapes", "add"],
        ],
        "a group's prefix needs no leading `/`, `Static` makes no group, a raw string's \
         backslash is read as written, a `Route`'s prefix is only its function's, and a handler \
         is found inside the middleware wrapping it"
    );
}

#[test]
fn a_rust_route_is_after_every_scope_around_it_and_no_route_before_it() {
    let source = r#"
#[serde(rename = "/api/shapes")]
struct Shape {}

pub fn router() -> Router {
    Router::new()
        .route("/api/a", get(list))
        .route("/api/b", /* the list */ get(list))
}

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/api").service(
            web::scope("/v2")
                .wrap(Logger::default())
                .route("/shapes", web::get().to(list)),
        ),
    );
}
"#;
    assert_eq!(
        routes(&read(source, "rsvc/src/scopes.rs", Reading::Whole)),
        [
            ["8", "serves", "GET", "/api/b", "router"],
            ["7", "serves", "GET", "/api/a", "router"],
            ["16", "serves", "GET", "/api/v2/shapes", "config"],
        ],
        "an attribute that is no route's serves nothing, a route chained after another is not \
         under its path, and a scope is a prefix wherever along a receiver it is"
    );
}

#[test]
fn an_actix_resource_serves_each_method_routed_on_it_and_any_it_hands_on_whole() {
    let source = r#"
pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::resource("/api/inks")
            .route(web::get().to(list))
            .route(web::post().to(add)),
    )
    .service(web::resource("/api/live").to(live));
    cfg.service(web::scope("/api/v3").service(web::resource("").route(web::delete().to(drop))));
    cfg.service(web::resource(PATH).to(live));
}

fn list() {}
fn add() {}
fn live() {}
fn drop() {}
"#;
    assert_eq!(
        routes(&read(source, "rsvc/src/resources.rs", Reading::Whole)),
        [
            ["6", "serves", "POST", "/api/inks", "add"],
            ["5", "serves", "GET", "/api/inks", "list"],
            ["8", "serves", "any", "/api/live", "live"],
            ["9", "serves", "DELETE", "/api/v3", "drop"],
        ],
        "a resource named by a constant is no route"
    );
}

#[test]
fn a_java_mapping_is_read_by_any_name_it_is_written_with_and_only_from_a_literal() {
    let source = r#"
@org.springframework.web.bind.annotation.RestController
@RequestMapping(path = "/api")
class Maps {
    @org.springframework.web.bind.annotation.PutMapping(path = "/a")
    void a() {}

    @PatchMapping(value = "/b", produces = "text/plain")
    void b() {}

    @RequestMapping(value = "/c", method = {RequestMethod.GET})
    void c() {}

    @RequestMapping(value = "/d", method = {GET, POST})
    void d() {}

    @RequestMapping("/e")
    void e() {}

    @GetMapping("/f\u0041")
    void escaped() {}

    @GetMapping("""
        /g""")
    void block() {}

    @DELETE
    @Path("/h/{id}")
    void h() {}

    @DeleteMapping("/i")
    void i() {}

    @PostMapping({"/j", "/j" + SUFFIX})
    void built() {}

    @PostMapping({"/k", K})
    void named() {}

    @PostMapping("/l")
    void l() {}
}

@Path("/api/v2")
class Resources {
    @HEAD
    void head() {}
}

@FeignClient("shapes")
interface Shapes {
    @GetMapping({"/api/shapes", "api/figures"})
    List<Shape> shapes();
}
"#;
    assert_eq!(
        routes(&read(source, "jvsvc/src/Maps.java", Reading::Whole)),
        [
            ["5", "serves", "PUT", "/api/a", "a"],
            ["8", "serves", "PATCH", "/api/b", "b"],
            ["11", "serves", "GET", "/api/c", "c"],
            ["14", "serves", "any", "/api/d", "d"],
            ["17", "serves", "any", "/api/e", "e"],
            ["28", "serves", "DELETE", "/api/h/*", "h"],
            ["31", "serves", "DELETE", "/api/i", "i"],
            ["40", "serves", "POST", "/api/l", "l"],
            ["46", "serves", "HEAD", "/api/v2", "head"],
            ["52", "requests", "GET", "/api/shapes", "shapes"],
            ["52", "requests", "GET", "/api/figures", "shapes"],
        ],
        "a path holding an escape or written as a text block is not read as written, nor a \
         list holding one built or named, and a Feign client's own name is no prefix"
    );
}

#[test]
fn a_kotlin_route_is_after_every_route_around_it_and_only_where_ktor_would_route_it() {
    let source = r#"
@RestController
class Maps {
    @GetMapping(path = ["/api/a", "/api/b"])
    fun ab() {}

    @PostMapping("/api/c\n")
    fun escaped() {}

    @org.springframework.web.bind.annotation.PostMapping("""/api/raw""")
    fun raw() {}

    @GetMapping(PAD)
    fun padded() {}

    @RequestMapping(value = ["/api/d"], method = [RequestMethod.DELETE])
    fun d() {}
}

fun Route.nested() {
    route("/api") {
        route("v1") {
            delete("/shapes/{id}") { }
        }
    }
    put("/api/top") { }
    patch("relative") { }
    head("/api/bare")
}

fun Application.wire() {
    routing {
        options("api/options") { }
    }
}

@RequestMapping("/api/k")
class Prefixed {
    @GetMapping(PATH)
    fun named() {}
}
"#;
    assert_eq!(
        routes(&read(source, "ktsvc/src/Maps.kt", Reading::Whole)),
        [
            ["4", "serves", "GET", "/api/a", "ab"],
            ["4", "serves", "GET", "/api/b", "ab"],
            ["10", "serves", "POST", "/api/raw", "raw"],
            ["16", "serves", "DELETE", "/api/d", "d"],
            ["23", "serves", "DELETE", "/api/v1/shapes/*", "nested"],
            ["26", "serves", "PUT", "/api/top", "nested"],
            ["33", "serves", "OPTIONS", "/api/options", "wire"],
        ],
        "a path holding an escape is not read, a path from no `/` is read only inside a route, \
         and a verb with no lambda handed to it registers nothing"
    );
}

#[test]
fn a_rust_route_is_read_from_a_raw_string_and_not_from_an_escaped_one_or_a_test() {
    let source = r##"
#[test]
fn checks() {}

#[post(r#"/api/shapes"#)]
async fn add() {}

#[get("/api/sha\x70es")]
async fn escaped() {}

pub fn router() -> Router {
    Router::new().route(PATH, get(add))
}
"##;
    assert_eq!(
        routes(&read(source, "rsvc/src/raw.rs", Reading::Whole)),
        [["5", "serves", "POST", "/api/shapes", "add"]]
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
    "python/4 javascript/5 typescript/5 vue/3 go/2 rust/3 java/2 kotlin/2",
    "sha256:8d308bb90a5bc28049ab799d2cba2d2e1638a50759388903bcda1209a1380c3a",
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
        GO_PARSER,
        PARSER,
        JAVA_PARSER,
        KOTLIN_PARSER,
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
