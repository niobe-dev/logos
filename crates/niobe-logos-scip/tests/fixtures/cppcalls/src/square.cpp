// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#include "geo/square.hpp"

namespace geo {

Square::Square(int side) : side_(side) {}

int Square::area() const {
    return side() * side_;
}

}  // namespace geo
