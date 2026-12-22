// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#include "counter.h"

#include <stdio.h>

static int clamp(int value) {
    return value > COUNTER_LIMIT ? COUNTER_LIMIT : value;
}

int counter_bump(struct counter *counter) {
    counter->count = clamp(counter->count + 1);
    return counter->count;
}

/* Who to call back once the counter stops. */
void (*on_stop(int signal))(int) {
    (void)signal;
    return 0;
}

int class(int new) {
    printf("%d\n", new);
    return new;
}
