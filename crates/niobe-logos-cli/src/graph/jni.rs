// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Java's and Kotlin's `native` methods joined to the function another
//! language implements each with, by the name the JVM looks that function
//! up by: `Java_`, the class's binary name and the method's, each escaped
//! as the JNI specification writes it — `_1` for `_`, `_2` for `;`, `_3`
//! for `[`, `_0xxxx` for any other character, `$` of a nested class
//! among them — the class's parts and the method parted by `_`, and `__`
//! and the arguments after it where the method is overloaded. No compiler
//! follows the call across, so the join is best effort; a function the JVM
//! is handed by `RegisterNatives` rather than found by its name is not
//! joined.

use std::collections::{HashMap, HashSet};

use niobe_logos_core::RepoPath;
use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::node::{NodeId, NodeKind};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_syntax::Rule;

use super::{File, Parts};

/// The prefix of every function the JVM finds by its name.
const PREFIX: &str = "Java_";

/// Each `native` method joined, as a call, to the function implementing
/// it, written in any language but Java and Kotlin: C and C++, or a Rust
/// `extern "system" fn`.
pub(super) fn uses(files: &[File<'_>], parts: &Parts) -> Vec<Use> {
    let Some(label) = Rule::JniName.label() else {
        return Vec::new();
    };
    let mut methods: HashMap<(String, String), Vec<NodeId>> = HashMap::new();
    for file in files.iter().filter(|file| jvm(file.path)) {
        for item in file.items.items() {
            if item.kind() != NodeKind::Function {
                continue;
            }
            if let Some(key) = method_key(item.symbol().descriptors().iter(), file.path) {
                methods
                    .entry(key)
                    .or_default()
                    .push(NodeId::Symbol(Box::new(item.symbol().clone())));
            }
        }
    }
    let mut seen: HashSet<(NodeId, NodeId)> = HashSet::new();
    let mut joined = Vec::new();
    for file in files.iter().filter(|file| !jvm(file.path)) {
        for item in file.items.items() {
            if item.kind() != NodeKind::Function {
                continue;
            }
            let Some(key) = implemented(item.symbol().name().as_str()) else {
                continue;
            };
            let to = NodeId::Symbol(Box::new(item.symbol().clone()));
            for from in methods.get(&key).into_iter().flatten() {
                if parts.holds(from, &to) && seen.insert((from.clone(), to.clone())) {
                    joined.push(Use {
                        from: from.clone(),
                        to: to.clone(),
                        kind: LinkKind::Calls,
                        known: Known::BestEffort(label.clone()),
                        route: Route::Direct,
                        // A native method is joined to its implementation by
                        // its name alone: no line of either writes the use.
                        line: None,
                    });
                }
            }
        }
    }
    joined
}

fn jvm(path: &RepoPath) -> bool {
    path.name()
        .is_some_and(|name| name.ends_with(".java") || name.ends_with(".kt"))
}

/// A method's class by its binary name, `shapes/Outer$Inner`, and its own
/// name: its namespaces parted by `/`, its types by `$`, and a Kotlin
/// function written at a file's top in the class Kotlin compiles the file
/// to, `ShapesKt` of `shapes.kt`.
fn method_key<'a>(
    descriptors: impl Iterator<Item = &'a Descriptor>,
    path: &RepoPath,
) -> Option<(String, String)> {
    let mut namespaces = Vec::new();
    let mut types = Vec::new();
    let mut method = None;
    for descriptor in descriptors {
        match descriptor {
            Descriptor::Namespace(name) if types.is_empty() => namespaces.push(name.as_str()),
            Descriptor::Type(name) if method.is_none() => types.push(name.as_str().to_owned()),
            Descriptor::Method { name, .. } if method.is_none() => method = Some(name.as_str()),
            Descriptor::Namespace(_)
            | Descriptor::Type(_)
            | Descriptor::Method { .. }
            | Descriptor::Term(_)
            | Descriptor::TypeParameter(_)
            | Descriptor::Parameter(_)
            | Descriptor::Meta(_)
            | Descriptor::Macro(_) => return None,
        }
    }
    if types.is_empty() {
        types.push(file_class(path)?);
    }
    let mut class = namespaces.join("/");
    if !class.is_empty() {
        class.push('/');
    }
    class.push_str(&types.join("$"));
    Some((class, method?.to_owned()))
}

/// The class Kotlin compiles a file's top-level functions into: its name,
/// its first letter capitalised, and `Kt`.
fn file_class(path: &RepoPath) -> Option<String> {
    let stem = path.name()?.strip_suffix(".kt")?;
    let mut letters = stem.chars();
    let first = letters.next()?;
    Some(format!("{}{}Kt", first.to_uppercase(), letters.as_str()))
}

/// The class and method a function's name says it implements, where it is
/// a name the JVM finds a `native` method's implementation by.
fn implemented(name: &str) -> Option<(String, String)> {
    let mut parts = vec![String::new()];
    let mut letters = name.strip_prefix(PREFIX)?.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '_' {
            parts.last_mut()?.push(letter);
            continue;
        }
        match letters.peek().copied() {
            Some('1') => {
                letters.next();
                parts.last_mut()?.push('_');
            }
            Some('2') => {
                letters.next();
                parts.last_mut()?.push(';');
            }
            Some('3') => {
                letters.next();
                parts.last_mut()?.push('[');
            }
            Some('0') => {
                letters.next();
                let code: String = letters.by_ref().take(4).collect();
                let escaped = u32::from_str_radix(&code, 16)
                    .ok()
                    .and_then(char::from_u32)?;
                parts.last_mut()?.push(escaped);
            }
            Some('_') | None => break,
            Some(_) => parts.push(String::new()),
        }
    }
    let method = parts.pop()?;
    if parts.is_empty() || method.is_empty() || parts.iter().any(String::is_empty) {
        return None;
    }
    Some((parts.join("/"), method))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(class: &str, method: &str) -> Option<(String, String)> {
        Some((class.to_owned(), method.to_owned()))
    }

    #[test]
    fn a_name_is_read_back_to_its_class_and_method_through_every_escape() {
        assert_eq!(
            implemented("Java_shapes_Native_area"),
            pair("shapes/Native", "area")
        );
        assert_eq!(
            implemented("Java_shapes_Outer_00024Inner_fill_1all__I_3B"),
            pair("shapes/Outer$Inner", "fill_all")
        );
        assert_eq!(implemented("Java_Native_area"), pair("Native", "area"));
        assert_eq!(implemented("Java_a_2b_3c_d"), pair("a;b[c", "d"));
    }

    #[test]
    fn a_name_that_is_no_implementation_reads_as_none() {
        for name in [
            "Java_",
            "Java_area",
            "Java__area",
            "Java_shapes__area",
            "Java_shapes_",
            "Java_x_0zzzz_y",
            "JNI_OnLoad",
            "java_shapes_Native_area",
        ] {
            assert_eq!(implemented(name), None, "{name}");
        }
    }

    #[test]
    fn a_method_under_a_namespace_inside_a_type_has_no_jni_name() {
        let name = |text: &str| niobe_logos_core::symbol::Name::new(text).expect("a name");
        let descriptors = [
            Descriptor::Namespace(name("shapes")),
            Descriptor::Type(name("Native")),
            Descriptor::Namespace(name("inner")),
            Descriptor::Method {
                name: name("area"),
                disambiguator: None,
            },
        ];
        let path = RepoPath::new("Native.java").expect("a path inside the repository");
        assert_eq!(method_key(descriptors.iter(), &path), None);
    }

    #[test]
    fn a_kotlin_file_s_own_class_is_its_name_capitalised_with_kt() {
        let path = RepoPath::new("app/src/shapes.kt").expect("a path inside the repository");
        assert_eq!(file_class(&path).as_deref(), Some("ShapesKt"));
        let java = RepoPath::new("app/Shapes.java").expect("a path inside the repository");
        assert_eq!(file_class(&java), None);
    }
}
