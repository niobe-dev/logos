// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package shapes

// Perimeter is written apart from the type it is a method of.
func (s Square) Perimeter() float64 { return 4 * s.Side }

func init() {}
