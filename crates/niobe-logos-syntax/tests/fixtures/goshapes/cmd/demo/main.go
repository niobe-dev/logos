// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Command demo grows a square.
package main

import "example.com/goshapes/shapes"

func main() {
	square := shapes.New(2)
	square.Grow(1)
	println(square.Area())
}
