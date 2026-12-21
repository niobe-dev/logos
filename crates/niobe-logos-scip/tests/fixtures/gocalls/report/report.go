// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Package report describes shapes.
package report

import (
	"fmt"

	"example.com/gocalls/shapes"
)

// Describe says how large a square is.
func Describe(square shapes.Square) string {
	return fmt.Sprint(square.Area())
}

// Named describes a square and sums it with another.
func Named() string {
	one := shapes.New(2)
	all := []shapes.Shape{one, shapes.Square{Side: 1}}
	return Describe(*one) + fmt.Sprint(shapes.Total(all))
}
