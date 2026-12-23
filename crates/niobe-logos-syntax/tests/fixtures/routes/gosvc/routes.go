// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package gosvc

import (
	"net/http"

	"github.com/gin-gonic/gin"
	"github.com/go-chi/chi/v5"
)

func listLayers(w http.ResponseWriter, r *http.Request) {}

type handlers struct{}

func (h handlers) layer(c *gin.Context) {}

func register(mux *http.ServeMux, engine *gin.Engine, r chi.Router) {
	mux.HandleFunc("GET /api/layers", listLayers)
	mux.Handle("/api/layers/{id}/{$}", http.NotFoundHandler())
	v1 := engine.Group("/api/v1")
	layers := v1.Group("/layers")
	layers.GET("/:id", handlers{}.layer)
	layers.Any("/*rest", handlers{}.layer)
	r.Route("/api/stacks", func(r chi.Router) {
		r.Get("/{id}", listLayers)
	})
	resp, _ := http.Get("/api/layers")
	_ = resp
	mux.HandleFunc("GET example.com/api/hosts", listLayers)
}
