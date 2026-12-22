// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

#import <Foundation/Foundation.h>

@protocol Shape <NSObject>
- (double)area;
@optional
// Scales the shape.
- (void)scaleBy:(double)factor;
@end

@protocol Named
@property (readonly) NSString *name;
@end

void log_shape(id<Shape> shape) {
    NSLog(@"%f", [shape area]);
}
