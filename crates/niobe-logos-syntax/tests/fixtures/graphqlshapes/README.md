<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `graphqlshapes` fixture

A GraphQL schema, a file extending it, and a client's operations against it, small enough to read
whole, for `tests/graphql.rs`. Everything below was written by hand from the source, never from the
parser's output, and `tests/graphql.rs` reads these tables and compares the syntax tier against
them. After changing a source file, work the tables out again by reading it.

Every symbol is under the manager `graphql` in the package `.`, with no namespace. An object type,
an interface, an enum, a union, an input type and a scalar are each a type; a field of an object
type or an interface is a method under it, with `()`. A field an `extend type` or `extend
interface` adds is named under the type it extends, and its parent is the file. A node's span runs
from the comments directly above it, with no blank line between, to its last line; a description is
written in the node, so its lines are the node's. Lines are counted from 1, the copyright header's
two lines among them.

Not nodes, so each line of theirs belongs to the node around it: the `schema` definition, an input
type's fields, enum values, a union's members, a directive's definition, the `extend` blocks
themselves, and a client's operations and fragments, which leave `client/operations.gql` with no
node.

## Files

| File |
| --- |
| `schema.graphql` |
| `extend.graphql` |
| `client/operations.gql` |

## Nodes of `schema.graphql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `graphql . . Query#` | type | file | 9-14 |
| `graphql . . Query#shape().` | function | `graphql . . Query#` | 11-12 |
| `graphql . . Query#shapes().` | function | `graphql . . Query#` | 13-13 |
| `graphql . . Mutation#` | type | file | 16-19 |
| `graphql . . Mutation#saveShape().` | function | `graphql . . Mutation#` | 17-18 |
| `graphql . . Node#` | type | file | 21-26 |
| `graphql . . Node#id().` | function | `graphql . . Node#` | 25-25 |
| `graphql . . Shape#` | type | file | 28-32 |
| `graphql . . Shape#id().` | function | `graphql . . Shape#` | 29-29 |
| `graphql . . Shape#area().` | function | `graphql . . Shape#` | 30-30 |
| `graphql . . Shape#kind().` | function | `graphql . . Shape#` | 31-31 |
| `graphql . . Unit#` | type | file | 34-37 |
| `graphql . . Kind#` | type | file | 39-39 |
| `graphql . . ShapeInput#` | type | file | 41-44 |
| `graphql . . Date#` | type | file | 46-46 |
| `graphql . . Square#` | type | file | 50-50 |
| `graphql . . Square#side().` | function | `graphql . . Square#` | 50-50 |
| `graphql . . Circle#` | type | file | 51-51 |
| `graphql . . Circle#radius().` | function | `graphql . . Circle#` | 51-51 |

## Nodes of `extend.graphql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `graphql . . Shape#drawnAt().` | function | file | 5-6 |
| `graphql . . Node#createdAt().` | function | file | 10-10 |

## Lines of `schema.graphql`

| Lines | Node | Why |
| --- | --- | --- |
| 5-5 | file | the `schema` definition |
| 35-35 | `graphql . . Unit#` | an enum value |
| 42-42 | `graphql . . ShapeInput#` | an input type's field |
| 48-48 | file | a directive's definition |
