// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The parts of a source file read from its syntax alone: a file's
//! namespaces, types and functions, each with its span and the hash of its
//! signature and body, read before any compiler has answered and for a file
//! changed since the last index.
