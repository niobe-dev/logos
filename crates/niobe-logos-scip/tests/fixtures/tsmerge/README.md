<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `tsmerge` fixture

A TypeScript package of three files, written for the compiler tier, where one name is declared more
than once and TypeScript merges the declarations:

- `Both` in `core.ts` is a `const` and an `interface`;
- `over` in `core.ts` is a function with two overloads;
- `augment.test.ts` adds a field to `core.ts`'s `Thing` with `declare module "merge/core"`, and one
  to the DOM's `Window` with `declare global`.

scip-typescript writes a reference to a merged name once for each declaration, every one on the
same range: `Thing` in `user.ts` names `core.ts`'s `Thing#` and the augmentation's
`` `"merge/core"`/Thing# ``, `Both` names `Both.` and `Both#`, and `Window` names `lib.dom.d.ts`'s
`Window#` and `Window.` and the augmentation's `global/Window#`. An overloaded function's
declarations share one symbol, so `over` is named once.

`index.scip` is what scip-typescript 0.6.2 wrote of it, run on a copy outside the repository:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/tsmerge /tmp/tsmerge
cd /tmp/tsmerge && scip-typescript index --output index.scip --no-progress-bar .
```

## References

A name written once is one use, of the declaration it names that does not add to another: the
augmentation is used only where nothing else declares what is named, as `thing.extra`; and of
the declarations left, the one that is a part itself, as `Both#` is and the `const` `Both.` is
not. Lines are counted from 1.

| File | Line | Written | Reaches |
| ---- | ---- | ------- | ------- |
| `src/user.ts` | 4 | `Thing` | `core.ts`'s `Thing#` |
| `src/user.ts` | 4 | `Both` | `core.ts`'s `Both#` |
| `src/user.ts` | 4 | `over` | `core.ts`'s `over()` |
| `src/user.ts` | 6 | `Thing` | `core.ts`'s `Thing#` |
| `src/user.ts` | 6 | `Both` | `core.ts`'s `Both#` |
| `src/user.ts` | 7 | `over` | `core.ts`'s `over()` |
| `src/user.ts` | 8 | `thing` | `use()`'s parameter `thing` |
| `src/user.ts` | 8 | `name` | `core.ts`'s `Thing#` |
| `src/user.ts` | 8 | `both` | `use()`'s parameter `both` |
| `src/user.ts` | 8 | `size` | `core.ts`'s `Both#` |
| `src/user.ts` | 8 | `Both` | `core.ts`'s `Both#` |
| `src/user.ts` | 8 | `thing` | `use()`'s parameter `thing` |
| `src/user.ts` | 8 | `extra` | `augment.test.ts`'s `Thing#` |
| `src/core.ts` | 14 | `a` | `over()`'s parameter `a` |

`over("x")` on line 7 also passes a value to `over()`'s parameter `a`, read from the declaration
with the body, which the table of references leaves out: a value passed is a use of its own kind
(`passes`), and the call is the one use the links count.

`length` on line 8 and `Window` on line 11 name the TypeScript library's declarations, which are
outside the repository, so neither is a use; `Window` is not one of `augment.test.ts`'s, though it
adds to it.

## Links under `src`

| From | To | Uses |
| ---- | -- | ---- |
| `src/user.ts` | `src/core.ts` | 9 |
| `src/user.ts` | `src/augment.test.ts` | 1 |
