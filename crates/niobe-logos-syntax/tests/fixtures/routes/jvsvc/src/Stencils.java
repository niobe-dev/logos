// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package jvsvc;

import org.springframework.web.bind.annotation.*;

@RestController
@RequestMapping("/api/stencils")
public class Stencils {
    @GetMapping
    public List<Stencil> list() { return List.of(); }

    @GetMapping("{id}")
    public Stencil stencil(@PathVariable long id) { return null; }

    @RequestMapping(value = {"/{id}/marks", "/{id}/notes"}, method = RequestMethod.POST)
    public void annotate(@PathVariable long id) {}

    @DeleteMapping(path = STENCIL)
    public void drop() {}
}

@Path("api/rulers")
class Rulers {
    @GET
    @Path("{id: [0-9]+}")
    public Ruler ruler(@PathParam("id") long id) { return null; }

    @POST
    public void add() {}

    @Path("{id}/ticks")
    public Ticks ticks() { return null; }
}

@FeignClient(name = "inks", path = "/api/inks")
interface Inks {
    @GetMapping("/{id}")
    Ink ink(@PathVariable long id);
}

@RequestMapping(PREFIX)
class Hidden {
    @GetMapping("/api/hidden")
    public void hidden() {}
}
