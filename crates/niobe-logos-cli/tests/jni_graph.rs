// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A Java or Kotlin `native` method joined, best effort, to the C, C++ or
//! Rust function the JVM finds its implementation by, through the name
//! JNI gives that function.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeSet, HashMap};

use niobe_logos_cli::graph::{self, File, Graph};
use niobe_logos_core::{Known, Label, LinkKind, RepoPath, Sha256};
use niobe_logos_syntax::{FileItems, Languages, Reading, Surroundings};

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

fn read(written: &[(&str, &str)]) -> Vec<Read> {
    let languages = Languages::built_in();
    let around = Surroundings::new("shapes");
    written
        .iter()
        .map(|(path, source)| {
            let path = RepoPath::new(path).expect("the test names a path inside the repository");
            let language = languages.of(&path).expect("a file of a language read");
            let items = language
                .read(source, &language.place(&path, &around), Reading::Whole)
                .expect("the source reads");
            Read {
                path,
                content: Sha256::of(source.as_bytes()),
                items,
            }
        })
        .collect()
}

fn graph_of(read: &[Read]) -> Graph {
    let files: Vec<File<'_>> = read
        .iter()
        .map(|file| File {
            path: &file.path,
            content: file.content,
            items: &file.items,
        })
        .collect();
    graph::build(&files, &HashMap::new(), &Languages::built_in()).expect("a graph")
}

/// Each use joined by a JNI name, its ends as written.
fn native(graph: &Graph) -> BTreeSet<(String, String)> {
    let jni = Known::BestEffort(Label::new("jni-name").expect("a label"));
    graph
        .uses()
        .iter()
        .filter(|one| one.known == jni)
        .map(|one| {
            assert_eq!(one.kind, LinkKind::Calls, "a native method calls its body");
            (one.from.to_string(), one.to.to_string())
        })
        .collect()
}

const JAVA: &str = "\
package shapes.geometry;

public class Native {
    public static native double area(double width, double height);
    public static native double area(double radius);
    public native void fill_all(byte[] pixels);

    static class Cache {
        native void clear();
    }

    public double perimeter() { return 0; }

    static void Java_shapes_geometry_Native_perimeter() {}
}
";

const KOTLIN: &str = "\
package shapes.geometry

external fun hull(points: IntArray): Int

class Sketch {
    external fun trace(): Int
}
";

const C: &str = "\
#include <jni.h>

JNIEXPORT jdouble JNICALL Java_shapes_geometry_Native_area__DD(JNIEnv *env, jclass cls, jdouble w, jdouble h) {
    return w * h;
}

JNIEXPORT void JNICALL Java_shapes_geometry_Native_fill_1all(JNIEnv *env, jobject self, jbyteArray pixels) {}

JNIEXPORT void JNICALL Java_shapes_geometry_Native_00024Cache_clear(JNIEnv *env, jobject self) {}

JNIEXPORT jint JNICALL Java_shapes_geometry_ShapesKt_hull(JNIEnv *env, jclass cls, jintArray points) {
    return 0;
}

JNIEXPORT jdouble JNICALL Java_shapes_geometry_Native_perimeter(JNIEnv *env, jobject self) {
    return 0;
}

JNIEXPORT jint JNICALL Java_shapes_other_Native_area(JNIEnv *env, jclass cls) {
    return 0;
}

jint JNI_OnLoad(JavaVM *vm, void *reserved) { return 0; }
";

const RUST: &str = "\
#[unsafe(no_mangle)]
pub extern \"system\" fn Java_shapes_geometry_Sketch_trace(env: JNIEnv, this: JObject) -> jint {
    0
}
";

#[test]
fn a_native_method_is_joined_to_each_function_its_jni_name_names_in_any_language() {
    let written = [
        ("app/src/main/java/shapes/geometry/Native.java", JAVA),
        ("app/src/main/kotlin/shapes/geometry/shapes.kt", KOTLIN),
        ("native/shapes.c", C),
        ("bindings/src/lib.rs", RUST),
    ];
    let expected: BTreeSet<(String, String)> = [
        (
            "maven . . shapes/geometry/Native#area().",
            ". . . Java_shapes_geometry_Native_area__DD().",
        ),
        (
            "maven . . shapes/geometry/Native#area(+1).",
            ". . . Java_shapes_geometry_Native_area__DD().",
        ),
        (
            "maven . . shapes/geometry/Native#fill_all().",
            ". . . Java_shapes_geometry_Native_fill_1all().",
        ),
        (
            "maven . . shapes/geometry/Native#Cache#clear().",
            ". . . Java_shapes_geometry_Native_00024Cache_clear().",
        ),
        (
            "maven . . shapes/geometry/Native#perimeter().",
            ". . . Java_shapes_geometry_Native_perimeter().",
        ),
        (
            "maven . . shapes/geometry/hull().",
            ". . . Java_shapes_geometry_ShapesKt_hull().",
        ),
        (
            "maven . . shapes/geometry/Sketch#trace().",
            "cargo bindings . Java_shapes_geometry_Sketch_trace().",
        ),
    ]
    .into_iter()
    .map(|(from, to)| (from.to_owned(), to.to_owned()))
    .collect();
    assert_eq!(
        native(&graph_of(&read(&written))),
        expected,
        "an overloaded name is joined to every overload, the arguments after `__` not read, and \
         a method is joined whether or not it is declared `native`, which is not read; a function \
         of another package, `JNI_OnLoad` and a Java method of a JNI name implement none"
    );
}
