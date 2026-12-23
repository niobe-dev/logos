// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

const express = require("express");

const app = express();
const shapeRouter = express.Router();

function listDrawings(req, res) {
  res.json([]);
}

app.get("/api/drawings", listDrawings);
shapeRouter.put("/api/shapes/:id", (req, res) => res.json({}));
app.use("/static", express.static("public"));
// app.get("/api/commented", listDrawings);
app.listen(8000, () => console.log("/api/drawings"));
