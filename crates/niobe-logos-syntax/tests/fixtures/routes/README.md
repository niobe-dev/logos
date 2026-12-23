<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `routes` fixture

A drawing service in four languages and the web client that calls it, small enough to read whole,
for `tests/routes.rs`: a Python service registering handlers with FastAPI's and Flask's decorators,
an Express server in JavaScript, a Go service registering them with the standard library, gin and
chi, a Rust service registering them with actix's and axum's attributes and routers, and a
TypeScript client and a Vue component requesting what they serve.
Everything below was written by hand from the source, never from the reader's output, and
`tests/routes.rs` reads these tables and compares the syntax tier against them. After changing a
source file, work the tables out again by reading it.

A route is read only where its path is written as a literal from `/`: a server's first argument,
after the prefix its router is made with at the module's top (`APIRouter(prefix="/api/palettes")`,
under which `""` is the prefix alone), or a client's, after a base written as a substitution — the
text of a constant at the script's top where one holds it (`${PALETTES}/${id}`), and otherwise
taken for a host (`${API}/api/shapes`) — or after a URL's host. Each parameter (`{shape_id}`, `<int:drawing_id>`, `:id`, `${id}`) is one `*` segment, a
query is left out, and a path of no segment but parameters, such as `/`, is no route. A route's
method is the one its call names — the decorator or the client's method, the `methods` of a `route`
decorator naming one, `fetch`'s `method` option or `GET` where it has none — and `any` where it names
several, or none as a literal.

In Go, a pattern's method is read off its front (`"GET /api/layers"`), `{$}` is no segment, `*rest`
is a parameter, a gin group's prefix is read from the group it is called on
(`layers := v1.Group("/layers")`, under `v1 := engine.Group("/api/v1")`), as gorilla's is from
`r.PathPrefix("/api").Subrouter()` and with or without its leading `/`, a chi route's from the
`Route` whose function holds it, and `Any` and `All` serve any method. A handler is named by the
registration's last argument, a method by its own name (`handlers{}.layer`), and a registration
whose last argument is a call is placed in the function it is written in, unless an
`http.HandlerFunc` among the calls wrapping it converts the handler.

In Rust, an attribute registers the function under it (`#[get("/api/brushes/{id}")]`,
`#[actix_web::route(…)]`, which serves any method), and a `route` call registers one route for each
method its handler argument calls, each served by the function that method is handed
(`axum::routing::get(list_canvases).post(add_canvas)`, `web::get().to(list_canvases)`), as a
`route` or a `to` called on actix's `web::resource("/…")` does for the resource's path, after the
prefix of each `nest` whose router argument holds it and each `scope` it, or a router holding it,
is built from. A route is on the line its path is written on.

Not routes, so not in the tables: `http.Get("/api/layers")`, which requests rather than serves;
`"GET example.com/api/hosts"`, a pattern for one host whose path is not written from `/`;
`@app.get(HOME)`, whose path is a name; `@pytest.mark.parametrize`,
which no framework registers a handler with; `app.use`, which mounts rather than serves; a call in
a comment or a string; `fetch(url)`; `fetch("api/relative")`, written from no `/`; and
`cache.get("/api/shapes")`, on an object named as no client is.

The part a route is from is named by its own name, or `file` where it is in no part: a decorated
handler, a handler an Express registration names as its last argument, or the part the call is
written in.

## Files

| File |
| --- |
| `api/server.py` |
| `server/app.js` |
| `web/src/client.ts` |
| `web/src/Gallery.vue` |
| `gosvc/routes.go` |
| `rsvc/src/routes.rs` |

## Routes of `api/server.py`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 14 | serves | GET | `/api/shapes` | `list_shapes` |
| 19 | serves | GET | `/api/shapes/*` | `get_shape` |
| 24 | serves | any | `/api/drawings/*` | `drawing` |
| 30 | serves | DELETE | `/api/shapes/*` | `remove` |
| 53 | serves | GET | `/api/palettes` | `list_palettes` |
| 58 | serves | GET | `/api/palettes/*` | `get_palette` |

## Routes of `server/app.js`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 13 | serves | GET | `/api/drawings` | `listDrawings` |
| 14 | serves | PUT | `/api/shapes/*` | file |

## Routes of `web/src/client.ts`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 10 | requests | GET | `/api/shapes` | `loadShapes` |
| 15 | requests | GET | `/api/shapes/*` | `loadShape` |
| 19 | requests | PUT | `/api/drawings/*` | `saveDrawing` |
| 30 | requests | GET | `/api/palettes/*` | `loadPalette` |
| 33 | requests | GET | `/api/v1/layers/*` | `loadLayer` |
| 35 | requests | GET | `/api/inks/*` | `loadInk` |

## Routes of `web/src/Gallery.vue`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 11 | requests | GET | `/api/drawings` | file |

## Routes of `gosvc/routes.go`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 20 | serves | GET | `/api/layers` | `listLayers` |
| 21 | serves | any | `/api/layers/*` | `register` |
| 24 | serves | GET | `/api/v1/layers/*` | `layer` |
| 25 | serves | any | `/api/v1/layers/*` | `layer` |
| 27 | serves | GET | `/api/stacks/*` | `listLayers` |

## Routes of `rsvc/src/routes.rs`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 8 | serves | GET | `/api/brushes/*` | `brush` |
| 13 | serves | any | `/api/brushes` | `brushes` |
| 25 | serves | POST | `/api/canvases` | `add_canvas` |
| 25 | serves | GET | `/api/canvases` | `list_canvases` |
| 28 | serves | POST | `/api/v2/canvases/*` | `add_canvas` |
| 32 | serves | GET | `/api/inks/*` | `list_canvases` |
