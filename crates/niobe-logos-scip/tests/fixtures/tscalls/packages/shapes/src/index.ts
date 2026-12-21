// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import type { Shape } from "./shape";
export { Square } from "./square";

export function total(shapes: Shape[]): number {
  return shapes.reduce((sum, one) => sum + one.area(), 0);
}
