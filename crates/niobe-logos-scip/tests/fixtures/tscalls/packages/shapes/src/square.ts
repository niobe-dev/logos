// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import { Base } from "./shape";

export class Square extends Base {
  constructor(public side: number) {
    super();
  }

  area(): number {
    return this.side * this.side;
  }
}
