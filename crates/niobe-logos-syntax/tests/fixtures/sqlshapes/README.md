<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `sqlshapes` fixture

Five SQL files small enough to read whole, for `tests/sql.rs`: a PostgreSQL schema, MySQL
procedures written between `DELIMITER` lines, T-SQL objects in batches ended by `GO`, and two
migrations. Everything below was written by hand from the source, never from the reader's output,
and `tests/sql.rs` reads these tables and compares the syntax tier against them. After changing a
source file, work the tables out again by reading it.

Every symbol is under the manager `sql` in the package `.`. A table, a view, a materialized view
and a type are each a type; a function and a procedure each a method, with `()`; a column a term
under its table; an index and a trigger each a term named under the table it is `ON` and held by
the file, since its statement is not inside the table's. A schema a name is qualified by
is a namespace, `drawing.shapes` being `drawing/shapes#`. A name not quoted is read in lower case,
so T-SQL's `dbo.CustomerNames` is `dbo/customernames#`; a quoted one is kept as written, in double
quotes, backticks or square brackets. A part's span runs from the comments directly above it, with
no blank line between, to its last line: a statement's `;` where one ends it, its last token where
a `GO` line or a `DELIMITER`'s delimiter does. Lines are counted from 1, the copyright header's two
lines among them.

Not parts, so each line of theirs belongs to the part around it or to the file: `CREATE SCHEMA`, a
table's constraints (`CONSTRAINT`, `PRIMARY KEY`, MySQL's `KEY`), `INSERT`, `ALTER TABLE`, and the
`DELIMITER` and `GO` lines.

## Files

| File |
| --- |
| `schema.sql` |
| `mysql/procedures.sql` |
| `tsql/objects.sql` |
| `migrations/001_init.sql` |
| `migrations/002_add_email.sql` |

## Nodes of `schema.sql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `sql . . drawing/fill#` | type | file | 8-8 |
| `sql . . drawing/shapes#` | type | file | 10-18 |
| `sql . . drawing/shapes#id.` | function | `sql . . drawing/shapes#` | 12-12 |
| `sql . . drawing/shapes#Label.` | function | `sql . . drawing/shapes#` | 13-13 |
| `sql . . drawing/shapes#fill.` | function | `sql . . drawing/shapes#` | 14-14 |
| `sql . . drawing/shapes#sides.` | function | `sql . . drawing/shapes#` | 15-15 |
| `sql . . drawing/shapes#created_at.` | function | `sql . . drawing/shapes#` | 16-16 |
| `sql . . drawing/shapes#shapes_by_fill.` | function | file | 20-20 |
| `sql . . drawing/polygons#` | type | file | 22-25 |
| `sql . . drawing/counts#` | type | file | 27-28 |
| `sql . . drawing/area().` | function | file | 30-37 |
| `sql . . drawing/touch().` | function | file | 39-45 |
| `sql . . drawing/shapes#shapes_touch.` | function | file | 47-48 |

## Nodes of `mysql/procedures.sql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `sql . . orders#` | type | file | 4-10 |
| `sql . . orders#id.` | function | `sql . . orders#` | 5-5 |
| `sql . . orders#total.` | function | `sql . . orders#` | 6-6 |
| `sql . . orders#note.` | function | `sql . . orders#` | 7-7 |
| `sql . . add_line().` | function | file | 14-21 |
| `sql . . orders#orders_checked.` | function | file | 23-29 |
| `sql . . orders#orders_by_note.` | function | file | 33-33 |

## Nodes of `tsql/objects.sql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `sql . . dbo/Customers#` | type | file | 4-8 |
| `sql . . dbo/Customers#Id.` | function | `sql . . dbo/Customers#` | 5-5 |
| ``sql . . dbo/Customers#`Full Name`.`` | function | `sql . . dbo/Customers#` | 6-6 |
| `sql . . dbo/Customers#IX_Customers_Name.` | function | file | 11-11 |
| `sql . . dbo/RenameCustomer().` | function | file | 14-21 |
| `sql . . dbo/customernames#` | type | file | 24-24 |

## Nodes of `migrations/001_init.sql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `sql . . users#` | type | file | 4-7 |
| `sql . . users#id.` | function | `sql . . users#` | 5-5 |
| `sql . . users#name.` | function | `sql . . users#` | 6-6 |

## Nodes of `migrations/002_add_email.sql`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `sql . . users#users_by_email.` | function | file | 5-5 |
