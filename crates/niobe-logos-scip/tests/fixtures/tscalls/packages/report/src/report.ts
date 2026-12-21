// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import { Square, total } from "@calls/shapes";

export function describe(square: Square): string {
  return "area " + square.area();
}

export const build = (): Square => new Square(2);

export function named(): string {
  return describe(build()) + total([build()]);
}
