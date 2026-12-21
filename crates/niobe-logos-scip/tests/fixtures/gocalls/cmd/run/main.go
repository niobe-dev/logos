// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

// Command run prints a report.
package main

import (
	"fmt"

	"example.com/gocalls/report"
)

func main() {
	fmt.Println(report.Named())
}
