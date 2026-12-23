# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

"""The drawing service."""

import pytest
from fastapi import APIRouter, FastAPI

app = FastAPI()
router = APIRouter()
HOME = "/home"


@app.get("/api/shapes")
def list_shapes():
    return []


@app.get("/api/shapes/{shape_id}")
async def get_shape(shape_id: int):
    return {"id": shape_id}


@app.route("/api/drawings/<int:drawing_id>", methods=["GET", "PUT"])
def drawing(drawing_id):
    return {"id": drawing_id}


class Views:
    @router.delete("/api/shapes/{shape_id}")
    def remove(self, shape_id):
        return None


@app.get("/")
def home():
    return "ok"


@app.get(HOME)
def named():
    return "ok"


@pytest.mark.parametrize("/api/shapes")
def test_shapes(path):
    assert path


palettes = APIRouter(prefix="/api/palettes")


@palettes.get("")
def list_palettes():
    return []


@palettes.get("/{palette_id}")
def get_palette(palette_id):
    return {"id": palette_id}
