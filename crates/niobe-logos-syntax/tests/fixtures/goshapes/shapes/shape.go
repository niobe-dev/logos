// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Package shapes measures shapes.
package shapes

import "fmt"

// Shape is anything with an area.
type Shape interface {
	// Area is how much it covers.
	Area() float64
	Perimeter() float64
	fmt.Stringer
}

// Square is a shape of four equal sides.
type Square struct {
	Side float64
	label
}

type label struct{ name string }

func (l label) String() string { return l.name }

// Area of a square.
func (s Square) Area() float64 {
	return s.Side * s.Side
}

func (s *Square) Grow(by float64) { s.Side += by; s.name = "grown" }

// New makes a square.
func New(side float64) *Square {
	return &Square{Side: side, label: label{name: "square"}}
}

const Unit = 1.0

var Default = New(Unit)

type (
	// Kind says which shape.
	Kind int
	Alias = Square
)

type Pair[T any] struct{ A, B T }

func (p Pair[T]) Swap() Pair[T] { return Pair[T]{A: p.B, B: p.A} }

func Map[T, U any](xs []T, f func(T) U) []U {
	out := make([]U, 0, len(xs))
	for _, x := range xs {
		out = append(out, f(x))
	}
	return out
}

func init() {}

func _() {}
