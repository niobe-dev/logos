// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package shapes

// Total sums the areas of shapes.
func Total(all []Shape) float64 {
	sum := 0.0
	for _, one := range all {
		sum += one.Area()
	}
	return sum
}
