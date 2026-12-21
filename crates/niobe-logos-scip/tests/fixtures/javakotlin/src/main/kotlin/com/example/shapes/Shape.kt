// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package com.example.shapes

import com.example.app.Units

interface Shape {
    fun area(): Double
}

class Square(val side: Double) : Shape {
    override fun area(): Double = side * side

    fun inUnits(): String = Units.label(area())
}

fun largest(shapes: List<Shape>): Shape? = shapes.maxByOrNull { it.area() }
