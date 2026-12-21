// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

package shapes

import "testing"

func TestArea(t *testing.T) {
	if New(2).Area() != 4 {
		t.Fatal("area")
	}
}
