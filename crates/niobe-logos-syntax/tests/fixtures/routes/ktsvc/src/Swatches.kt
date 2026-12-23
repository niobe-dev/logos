// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package ktsvc

@RestController
@RequestMapping("/api/swatches")
class Swatches {
    @GetMapping("/{id}")
    fun swatch(@PathVariable id: Long): Swatch = Swatch(id)

    @RequestMapping(value = ["/{id}/name"], method = [RequestMethod.PUT, RequestMethod.PATCH])
    fun rename(@PathVariable id: Long) {}
}

fun Application.gallery() {
    routing {
        route("/api/gallery") {
            get { call.respond(listOf<String>()) }
            get("{id}") { call.respond("") }
        }
        post("/api/gallery/{id}/likes") { call.respond("") }
        get("/api/gallery/$name") { call.respond("") }
    }
    client.get("/api/swatches") { }
}
