// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#include "util.h"

enum mode { MODE_LOW, MODE_HIGH };

int clamped = 0;

static int floor_of(int value) {
    return value < 0 ? MODE_LOW : value;
}

int clamp(int value) {
    clamped += 1;
    return TWICE(floor_of(value)) / 2;
}
