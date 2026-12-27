<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `gogen` fixture

A Go module whose hand-written code uses code protoc's plugins write from a Protobuf schema,
written for joining a use of generated code to the schema it came from. It has:

- a schema, `proto/shapes/v1/shapes.proto`, of the package `shapes.v1`: messages `Shape` (with
  `Corner` inside it), `AreaRequest` and `AreaResponse`, the enum `Kind`, and the service
  `ShapeService` with the RPCs `Area` and `AreaStream`;
- what protoc-gen-go and protoc-gen-connect-go write from it, cut down to plain Go that needs no
  module beyond the standard library: `gen/shapes/v1/shapes.pb.go`, whose comments say
  `// source: shapes/v1/shapes.proto`, and `gen/shapes/v1/shapesv1connect/shapes.connect.go`, whose
  say `// Source: shapes/v1/shapes.proto` — the path below the root protoc was run from,
  `proto/`, not the repository's;
- `gen/plain/plain.pb.go`, whose comments name no schema, beside `proto/plain/plain.proto` of its
  name;
- `gen/extra/extra.pb.go`, naming `vendor/extra/v1/extra.proto`, which the module does not hold;
- a server, `server/server.go`, and a client, `client/client.go`, using them.

`index.scip` is what scip-go 0.2.10 wrote of it, run on a copy outside the repository as
`logos index --precise` runs it:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/gogen /tmp/gogen
cd /tmp/gogen && scip-go index --module-version=. --repository-remote=. \
  --output index.scip --quiet
```

The generated files are read as indexing reads them: left out of the tree, and each kept with its
bytes' SHA-256 and the schema its comments name. A schema part is written in Logos's form,
`protobuf . . shapes/v1/Shape#`, shortened below to what follows the package.

## Uses of generated code

Every naming in the hand-written files of a symbol a generated file defines, as scip-go wrote it,
lines counted from 1, the copyright header among them, the package before each name left out. The
part it reaches is the schema's part whose name the generated name opens with at a word's start —
after `_` or before a capital — the nested part after `_`, and a member of an RPC's name the RPC;
or after `New`, which a plugin writes before a constructor. A use is a call where the compiler's
symbol is a method or names an RPC whole, and a reference otherwise.

| File | Line | Generated symbol | Part reached | Kind |
| --- | --- | --- | --- | --- |
| `server/server.go` | 17 | `shapes/v1/AreaRequest#` | `AreaRequest#` | references |
| `server/server.go` | 17 | `shapes/v1/AreaResponse#` | `AreaResponse#` | references |
| `server/server.go` | 18 | `shapes/v1/AreaRequest#GetShape().` | `AreaRequest#` | calls |
| `server/server.go` | 18 | `shapes/v1/Shape#Kind.` | `Shape#` | references |
| `server/server.go` | 18 | `shapes/v1/Kind_KIND_ROUND.` | `Kind#` | references |
| `server/server.go` | 19 | `shapes/v1/AreaResponse#` | `AreaResponse#` | references |
| `server/server.go` | 19 | `shapes/v1/AreaResponse#Area.` | `AreaResponse#` | references |
| `server/server.go` | 21 | `shapes/v1/AreaResponse#`, `#Area.` | `AreaResponse#` | references |
| `server/server.go` | 21 | `shapes/v1/AreaRequest#GetShape().` | `AreaRequest#` | calls |
| `server/server.go` | 21 | `shapes/v1/Shape#GetName().` | `Shape#` | calls |
| `client/client.go` | 18 | `shapesv1connect/NewShapeServiceClient().` | `ShapeService#` | calls |
| `client/client.go` | 19 | `shapesv1connect/ShapeServiceClient#Area.` | `ShapeService#Area().` | calls |
| `client/client.go` | 19 | `shapes/v1/AreaRequest#`, `#Shape.` | `AreaRequest#` | references |
| `client/client.go` | 19 | `shapes/v1/Shape#`, `#Name.` | `Shape#` | references |
| `client/client.go` | 20 | `shapes/v1/AreaResponse#Area.` | `AreaResponse#` | references |
| `client/client.go` | 25 | `shapesv1connect/ShapeServiceAreaProcedure.` | `ShapeService#Area().` | references |
| `client/client.go` | 30 | `shapes/v1/File_shapes_v1_shapes_proto.` | `proto/shapes/v1/shapes.proto` | references |
| `client/client.go` | 34, 35 | `shapes/v1/Shape_Corner#`, `#X.` | `Shape#Corner#` | references |
| `client/client.go` | 34, 35 | `plain/Note#`, `#Text.` | `plain/Note#` | references |
| `client/client.go` | 34, 35 | `extra/Extra#` twice, `#Size.` | — | — |

`AreaResponse#Area.` is the message's field, not the RPC `Area`: a member is an RPC's only under a
service. `File_shapes_v1_shapes_proto` opens with no part's name, and reaches the schema itself. `extra/Extra#` reaches nothing, since the schema it was written from is not in the
module, and its three namings are counted as unjoined.

## Joins

Each use is from the narrowest part holding it, as `(from, to, kind)`, the sixteen the test
asserts:

| From | To | Kind |
| --- | --- | --- |
| `server/Server#Area().` | `AreaRequest#` | references, calls |
| `server/Server#Area().` | `AreaResponse#` | references |
| `server/Server#Area().` | `Shape#` | references, calls |
| `server/Server#Area().` | `Kind#` | references |
| `client/Measure().` | `ShapeService#` | calls |
| `client/Measure().` | `ShapeService#Area().` | calls |
| `client/Measure().` | `ShapeService#Area().(request)` | passes |
| `client/Measure().` | `AreaRequest#` | references |
| `client/Measure().` | `Shape#` | references |
| `client/Measure().` | `AreaResponse#` | references |
| `client/Route().` | `ShapeService#Area().` | references |
| `client/Schema().` | `proto/shapes/v1/shapes.proto` | references |
| `client/Parts().` | `Shape#Corner#` | references |
| `client/Parts().` | `plain/Note#` | references |

The call on line 19 that reaches `ShapeService#Area().` passes two arguments, and the RPC's one
parameter, the message it is sent, which Logos names `request`, takes the first, in its place. In
Go's generated clients that is the context, which they take before the message; a use records
which parameter an argument reached, not which argument it was, so the join says what is true of
every generated client — that `Measure` sends the RPC its request — and the second argument binds
nowhere.
