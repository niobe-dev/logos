// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

export interface Shape {
  area(): number;
}

export abstract class Base implements Shape {
  abstract area(): number;

  sides(): number {
    return 4;
  }
}
