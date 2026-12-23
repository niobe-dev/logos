-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

local shapes = require("geo.shapes")

function summary(side)
  return shapes.area(side) + shapes.perimeter(side)
end

function twice(side)
  return summary(side) * 2
end
