// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import { build } from "./report";

export function old() {
  return build().sides();
}
