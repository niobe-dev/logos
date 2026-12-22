// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#ifndef COUNTER_H
#define COUNTER_H

#ifdef __cplusplus
extern "C" {
#endif

#define COUNTER_LIMIT 10

/* A counter that stops at its limit. */
struct counter {
    int count;
};

typedef struct counter counter_t;

typedef struct {
    int low;
    int high;
} range_t;

enum direction { UP, DOWN };

int counter_bump(struct counter *counter);

#ifdef __cplusplus
}
#endif

#endif
