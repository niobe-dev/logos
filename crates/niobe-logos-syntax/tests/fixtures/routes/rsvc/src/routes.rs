// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

use actix_web::{get, web};
use axum::Router;
use axum::routing::post;

#[get("/api/brushes/{id}")]
async fn brush() -> &'static str {
    "brush"
}

#[actix_web::route("/api/brushes", method = "GET", method = "HEAD")]
async fn brushes() -> &'static str {
    "brushes"
}

async fn list_canvases() {}

async fn add_canvas() {}

pub fn router() -> Router {
    Router::new()
        .route(
            "/api/canvases",
            axum::routing::get(list_canvases).post(add_canvas),
        )
        .nest("/api/v2", Router::new().route(r"/canvases/:id", post(add_canvas)))
}

pub fn scoped(config: &mut web::ServiceConfig) {
    config.service(web::scope("/api/inks").route("/{id}", web::get().to(list_canvases)));
}
