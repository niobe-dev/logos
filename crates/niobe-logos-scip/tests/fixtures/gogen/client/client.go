// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Package client asks the shape service.
package client

import (
	"context"

	"example.com/gogen/gen/extra"
	"example.com/gogen/gen/plain"
	shapesv1 "example.com/gogen/gen/shapes/v1"
	"example.com/gogen/gen/shapes/v1/shapesv1connect"
)

// Measure asks for a square's area.
func Measure(url string) float64 {
	client := shapesv1connect.NewShapeServiceClient(url)
	answer, _ := client.Area(context.Background(), &shapesv1.AreaRequest{Shape: &shapesv1.Shape{Name: "square"}})
	return answer.Area
}

// Route is where the area is asked.
func Route() string {
	return shapesv1connect.ShapeServiceAreaProcedure
}

// Schema names the file the shapes were written from.
func Schema() string {
	return shapesv1.File_shapes_v1_shapes_proto
}

// Parts names what a shape is built of.
func Parts() (shapesv1.Shape_Corner, plain.Note, extra.Extra) {
	return shapesv1.Shape_Corner{X: 1}, plain.Note{Text: "n"}, extra.Extra{Size: 2}
}
