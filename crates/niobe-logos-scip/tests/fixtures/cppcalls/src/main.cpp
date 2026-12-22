// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#include "geo/square.hpp"
#include "util.h"

int main() {
    geo::Square square(3);
    const geo::Shape* all[] = {&square};
    return clamp(TWICE(geo::total(all, 1)));
}
