// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

import axios from "axios";

const API = import.meta.env.VITE_API;
const api = axios.create({ baseURL: API });

export async function loadShapes() {
  const response = await fetch(`${API}/api/shapes`);
  return response.json();
}

export function loadShape(id: number) {
  return api.get<Shape>(`/api/shapes/${id}`);
}

export const saveDrawing = (id: number) =>
  axios.put(`http://localhost:8000/api/drawings/${id}?draft=1`, {});

export function notRoutes(cache: Map<string, string>, url: string) {
  fetch(url);
  fetch("api/relative");
  return cache.get("/api/shapes");
}

const PALETTES = "/api/palettes";

export function loadPalette(id: string) {
  return fetch(`${PALETTES}/${id}`);
}

export const loadLayer = (id: string) => api.get(`/api/v1/layers/${id}`);

export const loadInk = (id: string) => fetch(`/api/inks/${id}`);
