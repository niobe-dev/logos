// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

export interface Thing {
  name: string;
}
export const Both = 42;
export interface Both {
  size: number;
}
export function over(a: string): string;
export function over(a: number): number;
export function over(a: unknown): unknown {
  return a;
}
