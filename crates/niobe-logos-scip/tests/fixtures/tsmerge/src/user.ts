// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import { type Thing, Both, over } from "merge/core";

export function use(thing: Thing, both: Both): number {
  over("x");
  return thing.name.length + both.size + Both + thing.extra;
}

export function win(): Window | undefined {
  return undefined;
}
