// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#include <vector>

#include "geo/shape.hpp"

static int floor_of(int value) {
    return value < 0 ? 0 : value;
}

namespace geo {

int total(const Shape* const* all, int count) {
    std::vector<int> areas;
    for (int at = 0; at < count; ++at) {
        areas.push_back(all[at]->area());
    }
    int sum = 0;
    for (int area : areas) {
        sum += area;
    }
    return floor_of(sum);
}

}  // namespace geo
