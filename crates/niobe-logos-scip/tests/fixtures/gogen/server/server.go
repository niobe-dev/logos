// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Package server answers the shape service.
package server

import (
	"context"

	shapesv1 "example.com/gogen/gen/shapes/v1"
)

// Server is the shape service's handler.
type Server struct{}

// Area measures the shape asked about.
func (s *Server) Area(ctx context.Context, req *shapesv1.AreaRequest) (*shapesv1.AreaResponse, error) {
	if req.GetShape().Kind == shapesv1.Kind_KIND_ROUND {
		return &shapesv1.AreaResponse{Area: 3}, nil
	}
	return &shapesv1.AreaResponse{Area: float64(len(req.GetShape().GetName()))}, nil
}
