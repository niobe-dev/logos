// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Package shapes measures shapes.
package shapes

// Shape is anything with an area.
type Shape interface {
	Area() float64
}

// Square is a shape of four equal sides.
type Square struct {
	Side float64
}

// Area of a square.
func (s Square) Area() float64 {
	return s.Side * s.Side
}

// New makes a square.
func New(side float64) *Square {
	return &Square{Side: side}
}
