-- SPDX-License-Identifier: Apache-2.0
-- Copyright (c) Viacheslav Shynkarenko

-- Shapes and what they measure.
local M = {}

--- The area of a square.
-- Its side is `side`.
function M.area(side)
  return side * side
end

function M:scale(by)
  local function clamp(x)
    return math.max(0, x)
  end
  self.side = clamp(self.side * by)
end

local function helper()
  return 1
end

function M.area(side)
  return 0
end

return M
