// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Something with a size.
export interface Sized {
  size: number;
  measure(): number;
}

export type Id = string | number;

export enum Kind {
  A,
  B = 2,
}

/** A square. */
@sealed
export class Square implements Sized {
  size = 1;
  static made = 0;
  #secret = 2;
  constructor(public side: number) {}
  get area(): number {
    return this.side ** 2;
  }
  set area(value: number) {
    this.side = Math.sqrt(value);
  }
  measure(): number {
    return this.area;
  }
  #hidden(): void {}
  handler = () => this.side;
  inner() {
    function nested() {
      return 1;
    }
    return nested();
  }
  42() {}
}

export abstract class Base {
  abstract draw(): void;
}

// Overloads.
export function scale(by: string): string;
export function scale(by: number): number;
export function scale(by: any) {
  return by;
}

export default function () {
  return 0;
}

export const double = (a: number) => a * 2;
export const unit = 1, triple = function (a: number) {
  return a * 3;
};

export namespace Space {
  export function inside() {}
  export namespace Deeper.Deepest {
    export class Inner {}
  }
}

declare module "external" {
  export function ext(): void;
}

declare global {
  interface Window {
    extra: string;
  }
}

if (Math.random() > 2) {
  function inBlock() {}
}

// A blank line away.

function sealed(_: unknown) {}

export interface Twice {
  a(): void;
}
export interface Twice {
  b(): void;
}
