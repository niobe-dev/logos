-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

-- Shapes and what they measure.
local M = {}

function M.area(side)
  return side * side
end

function M.perimeter(side)
  return 4 * side
end

return M
