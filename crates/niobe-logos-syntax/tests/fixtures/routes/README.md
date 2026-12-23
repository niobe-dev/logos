<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `routes` fixture

A drawing service in two languages and the web client that calls it, small enough to read whole, for
`tests/routes.rs`: a Python service registering handlers with FastAPI's and Flask's decorators, an
Express server in JavaScript, and a TypeScript client and a Vue component requesting what they serve.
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

Not routes, so not in the tables: `@app.get(HOME)`, whose path is a name; `@pytest.mark.parametrize`,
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

## Routes of `web/src/Gallery.vue`

| Line | Role | Method | Path | From |
| --- | --- | --- | --- | --- |
| 11 | requests | GET | `/api/drawings` | file |
