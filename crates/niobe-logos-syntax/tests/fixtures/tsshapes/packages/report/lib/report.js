// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Totals.
export function total(xs) {
  return xs.length;
}

export class Report {
  static count = 0;
  constructor(title) {
    this.title = title;
  }
  render() {
    return this.title;
  }
  onClick = () => this.render();
  #secret() {}
}

export const format = (x) => String(x);
