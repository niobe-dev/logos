// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#import <Foundation/Foundation.h>
#import "Square.h"

static int counter = 0;

/// The area of a square of `side`.
int area_of(int side) {
    return side * side;
}

static int bumped(void) {
    return ++counter;
}

@interface Square ()
@property (nonatomic) int hidden;
- (void)secret;
@end

/// A square, by its side.
@implementation Square {
    double _cached;
}

- (instancetype)initWithSide:(double)side {
    self = [super init];
    return self;
}

// The area.
- (double)area {
    return self.side * self.side;
}

- (void)moveTo:(double)x by:(double)y {
    [self secret];
}

+ (Square *)unit {
    return [[Square alloc] initWithSide:1];
}

- (void)secret {
}

@end

@implementation Square (Drawing)
- (void)draw {
}
@end
