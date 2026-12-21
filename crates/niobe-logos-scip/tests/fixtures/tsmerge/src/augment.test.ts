// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

export {};

declare module "merge/core" {
  interface Thing {
    extra: number;
  }
}

declare global {
  interface Window {
    mine: number;
  }
}
