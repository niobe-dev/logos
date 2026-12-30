// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Reading a file four times as long, and resolving its uses, takes about
//! four times as long, in Rust, Python, TypeScript, JavaScript, Go, Java,
//! Kotlin, Swift, Objective-C, C, C++, C#, PHP, Protobuf, GraphQL, SQL,
//! Prisma and MDX, for
//! each shape of file that a reader going back over what it read would
//! take sixteen times as long on.
//!
//! Timed only in an optimised build, where the ratio measures the reader
//! rather than the debug build's overhead and the binaries built beside it:
//! `cargo test --release -p niobe-logos-syntax --test linear`.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::sync::Mutex;
use std::time::{Duration, Instant};

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::{
    CSharp, Cpp, Go, GraphQl, Java, JavaScript, Kotlin, Language, Mdx, ObjectiveC, Php, Prisma,
    Protobuf, Python, ReadFile, Reading, Sql, Surroundings, Swift, TypeScript, read_rust, resolve,
};

/// How many items the shorter file of each pair holds.
const BASE: usize = 3_000;

/// The ratio a linear reader stays well under; a quadratic one takes 16.
const MOST: f64 = 8.0;

/// Held while a test times, so the tests of this binary take turns rather
/// than share the cores they are timed on.
static TURN: Mutex<()> = Mutex::new(());

fn fastest(read: impl Fn()) -> Duration {
    (0..11)
        .map(|_| {
            let started = Instant::now();
            read();
            started.elapsed()
        })
        .min()
        .expect("eleven readings")
}

fn read_rust_file(source: &str) {
    let items = read_rust(source, "timed", &["m"]).expect("a timed source reads");
    let path = RepoPath::new("src/m.rs").expect("a test path");
    let resolution = resolve(&[ReadFile {
        path: &path,
        items: &items,
    }]);
    std::hint::black_box((items, resolution));
}

fn read_python_file(source: &str) {
    let path = RepoPath::new("m.py").expect("a test path");
    let place = Python.place(&path, &Surroundings::new("timed"));
    let items = Python
        .read(source, &place, Reading::Whole)
        .expect("a timed source reads");
    let resolution = Python.resolve(&[ReadFile {
        path: &path,
        items: &items,
    }]);
    std::hint::black_box((items, resolution));
}

fn read_script_file(language: &dyn Language, file: &str, source: &str) {
    let path = RepoPath::new(file).expect("a test path");
    let place = language.place(&path, &Surroundings::new("timed"));
    let items = language
        .read(source, &place, Reading::Whole)
        .expect("a timed source reads");
    let resolution = language.resolve(&[ReadFile {
        path: &path,
        items: &items,
    }]);
    std::hint::black_box((items, resolution));
}

fn read_typescript_file(source: &str) {
    read_script_file(&TypeScript, "m.tsx", source);
}

fn read_javascript_file(source: &str) {
    read_script_file(&JavaScript, "m.js", source);
}

fn assert_linear(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_rust_file, write);
}

fn assert_linear_python(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_python_file, write);
}

fn assert_linear_in(shape: &str, read: fn(&str), write: impl Fn(usize) -> String) {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (short, long) = (write(BASE), write(BASE * 4));
    let short = fastest(|| read(&short));
    let long = fastest(|| read(&long));
    let ratio = long.as_secs_f64() / short.as_secs_f64().max(1e-9);
    assert!(
        ratio < MOST,
        "{shape}: {short:?} for {BASE} and {long:?} for four times as many, a ratio of {ratio:.1}"
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_functions_read_in_linear_time() {
    assert_linear("functions", |count| {
        (0..count)
            .map(|at| {
                format!("/// Doc {at}.\n#[inline]\npub fn f{at}(x: u8) -> u8 {{ x + {at} }}\n")
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_re_exports_and_names_looked_for_through_them_read_in_linear_time() {
    assert_linear("re-exports", |count| {
        let names: String = (0..count)
            .map(|at| {
                format!(
                    "pub use inner::T{at} as R{at};\npub use inner{at}::*;\npub use inner::Same;\n"
                )
            })
            .collect();
        let calls: String = (0..count)
            .map(|at| format!("crate::R{at}(); crate::Missing{at}(); crate::Same();\n"))
            .collect();
        format!("{names}fn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_path_through_a_re_export_reads_in_linear_time() {
    assert_linear("a path through a re-export", |count| {
        format!(
            "pub use inner::*;\npub use inner::a;\nfn caller() {{ crate::a{}(); }}\n",
            "::a".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_public_trait_of_many_default_methods_reads_in_linear_time() {
    assert_linear("trait methods", |count| {
        let methods: String = (0..count)
            .map(|at| format!("    fn m{at}(&self) -> u8 {{ {at} }}\n"))
            .collect();
        format!("pub trait Many {{\n{methods}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_impl_blocks_read_in_linear_time() {
    assert_linear("impl blocks", |count| {
        (0..count)
            .map(|at| format!("impl From<[u8; {at}]> for super::W{at}<u8> {{\n    pub fn from(_: u8) -> Self {{ todo() }}\n}}\n"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn modules_nested_deep_and_many_read_in_linear_time() {
    assert_linear("nested modules", |count| {
        let depth = 40;
        let nest = format!(
            "{}pub fn leaf() {{}}\n{}",
            "pub mod n {\n".repeat(depth),
            "}\n".repeat(depth)
        );
        (0..count / depth)
            .map(|at| format!("pub mod top{at} {{\n{nest}}}\n"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn modules_nested_past_the_deepest_symbol_read_in_linear_time() {
    assert_linear("modules past the deepest", |count| {
        format!(
            "{}fn bottom() {{}}{}",
            "pub mod m { ".repeat(count),
            " }".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_self_type_reads_in_linear_time() {
    assert_linear("a long self type", |count| {
        let arguments = vec!["u8"; count].join(", ");
        format!("impl Wide<{arguments}> {{\n    fn get(&self) {{}}\n}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_attributes_above_one_item_read_in_linear_time() {
    assert_linear("attributes", |count| {
        format!(
            "{}fn marked() {{}}\n",
            "#[allow(dead_code)]\n// Said.\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_comments_alone_above_one_item_read_in_linear_time() {
    assert_linear("comments", |count| {
        format!("{}fn said() {{}}\n", "// Said.\n".repeat(count))
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_name_written_many_times_reads_in_linear_time() {
    assert_linear("duplicates", |count| "fn twice() {}\n".repeat(count));
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_body_of_deep_brackets_reads_in_linear_time() {
    assert_linear("deep brackets", |count| {
        format!(
            "pub fn deep() -> u8 {{ {}0{} }}\n",
            "(".repeat(count),
            ")".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_glob_imports_and_calls_read_in_linear_time() {
    assert_linear("glob imports", |count| {
        let globs: String = (0..count)
            .map(|at| format!("use crate::g{at}::*;\n"))
            .collect();
        let calls: String = (0..count).map(|at| format!("    f{at}();\n")).collect();
        format!("{globs}fn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_imports_and_calls_through_them_read_in_linear_time() {
    assert_linear("imports", |count| {
        let imports: String = (0..count)
            .map(|at| format!("use crate::deep::f{at} as g{at};\n"))
            .collect();
        let calls: String = (0..count).map(|at| format!("    g{at}();\n")).collect();
        let defined: String = (0..count)
            .map(|at| format!("    pub fn f{at}() {{}}\n"))
            .collect();
        format!("{imports}pub mod deep {{\n{defined}}}\nfn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn imports_naming_each_other_in_a_chain_read_in_linear_time() {
    assert_linear("an import chain", |count| {
        let chain: String = (0..count)
            .map(|at| format!("use a{at} as a{};\n", at + 1))
            .collect();
        let calls: String = (0..count).map(|at| format!("    a{at}();\n")).collect();
        format!("{chain}fn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn functions_nested_deep_each_calling_read_in_linear_time() {
    assert_linear("nested function bodies", |count| {
        let open: String = (0..count)
            .map(|at| format!("fn n{at}() {{ use crate::x{at}; called(); "))
            .collect();
        format!("fn called() {{}}\n{open}{}\n", "}".repeat(count))
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_path_reads_in_linear_time() {
    assert_linear("a long path", |count| {
        let path = vec!["seg"; count].join("::");
        format!("fn caller() {{ crate::{path}(); use crate::{path}::*; }}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_methods_of_types_of_one_name_read_in_linear_time() {
    assert_linear("methods of one type name", |count| {
        let modules: String = (0..count)
            .map(|at| {
                format!("mod m{at} {{ pub struct Same; impl Same {{ pub fn new() {{}} }} }}\n")
            })
            .collect();
        let calls: String = (0..count)
            .map(|at| format!("    m{at}::Same::new();\n"))
            .collect();
        format!("{modules}fn caller() {{\n{calls}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_python_functions_read_in_linear_time() {
    assert_linear_python("python functions", |count| {
        (0..count)
            .map(|at| {
                format!("# Doc {at}.\n@cache\ndef f{at}(x: int) -> int:\n    return x + {at}\n\n")
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_python_class_of_many_methods_reads_in_linear_time() {
    assert_linear_python("python methods", |count| {
        let methods: String = (0..count)
            .map(|at| format!("    def m{at}(self):\n        return {at}\n"))
            .collect();
        format!("class Many:\n{methods}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn python_definitions_nested_past_the_deepest_symbol_read_in_linear_time() {
    assert_linear_python("python nesting past the deepest", |count| {
        let depth = count.min(400);
        let nest: String = (0..depth)
            .map(|at| format!("{}def n{at}():\n", " ".repeat(at)))
            .collect();
        let leaf = format!("{}pass\n", " ".repeat(depth));
        (0..count / depth)
            .map(|at| format!("def top{at}():\n{}", indented(&format!("{nest}{leaf}"))))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn python_blocks_nested_deep_read_in_linear_time() {
    assert_linear_python("python blocks", |count| {
        let depth = count.min(400);
        let nest: String = (0..depth)
            .map(|at| format!("{}if x{at}:\n", " ".repeat(at)))
            .collect();
        let leaf = format!(
            "{}def leaf():\n{} pass\n",
            " ".repeat(depth),
            " ".repeat(depth)
        );
        (0..count / depth)
            .map(|_| format!("{nest}{leaf}"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_decorators_and_comments_above_one_python_function_read_in_linear_time() {
    assert_linear_python("python decorators", |count| {
        format!(
            "{}def marked():\n    pass\n",
            "# Said.\n@a.b(c=1)\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_comments_alone_above_one_python_function_read_in_linear_time() {
    assert_linear_python("python comments", |count| {
        format!("{}def said():\n    pass\n", "# Said.\n".repeat(count))
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_python_name_written_many_times_reads_in_linear_time() {
    assert_linear_python("python duplicates", |count| {
        "def twice():\n    pass\n".repeat(count)
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_public_python_assignments_read_in_linear_time() {
    assert_linear_python("python assignments", |count| {
        (0..count)
            .map(|at| format!("NAME{at}: int = {at}\n"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_python_imports_and_calls_through_them_read_in_linear_time() {
    assert_linear_python("python imports and calls", |count| {
        let imports: String = (0..count)
            .map(|at| format!("from pkg{at}.inner import f{at}\nimport mod{at}.deep\n"))
            .collect();
        let calls: String = (0..count)
            .map(|at| format!("    f{at}()\n    mod{at}.deep.g{at}()\n"))
            .collect();
        format!("{imports}def caller():\n{calls}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_python_name_imported_from_its_own_module_many_times_reads_in_linear_time() {
    assert_linear_python("python re-exports", |count| {
        let imports = "from m import x\nfrom m import x as y\n".repeat(count);
        let calls = "    x()\n    y.z()\n".repeat(count);
        format!("{imports}def caller():\n{calls}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn python_functions_nested_deep_each_calling_read_in_linear_time() {
    assert_linear_python("python nested calls", |count| {
        let depth = count.min(400);
        let nest: String = (0..depth)
            .map(|at| {
                let pad = " ".repeat(at);
                format!("{pad}def n{at}(p{at}):\n{pad} called(p{at})\n")
            })
            .collect();
        let leaf = format!("{}pass\n", " ".repeat(depth));
        let tops: String = (0..count / depth)
            .map(|at| format!("def top{at}():\n{}", indented(&format!("{nest}{leaf}"))))
            .collect();
        format!("def called(x):\n    pass\n{tops}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_python_attribute_chain_reads_in_linear_time() {
    assert_linear_python("python attribute chain", |count| {
        let names = ".a".repeat(count);
        format!("import m\ndef caller():\n    m{names}()\n    m(){names}()\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_python_methods_calling_each_other_through_self_read_in_linear_time() {
    assert_linear_python("python self calls", |count| {
        let methods: String = (0..count)
            .map(|at| {
                format!(
                    "    def m{at}(self):\n        self.m{}()\n        self.missing()\n",
                    at.saturating_sub(1)
                )
            })
            .collect();
        format!("class Many:\n{methods}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn python_comprehensions_nested_deep_read_in_linear_time() {
    assert_linear_python("python comprehensions", |count| {
        let depth = count.min(90);
        let open: String = (0..depth)
            .map(|at| format!("[v{at} for v{at} in "))
            .collect();
        let close = "]".repeat(depth);
        (0..count / depth)
            .map(|at| format!("def f{at}():\n    return {open}source(){close}\n"))
            .collect()
    });
}

fn assert_linear_typescript(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_typescript_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_typescript_functions_with_overloads_read_in_linear_time() {
    assert_linear_typescript("typescript functions", |count| {
        (0..count)
            .map(|at| {
                format!(
                    "// Doc {at}.\nexport function f{at}(x: string): string;\nexport function f{at}(x: any) {{\n  return x + {at};\n}}\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_typescript_class_of_many_decorated_members_reads_in_linear_time() {
    assert_linear_typescript("typescript members", |count| {
        let members: String = (0..count)
            .map(|at| format!("  // Said.\n  @mark\n  m{at}(): number {{\n    return {at};\n  }}\n  f{at} = () => {at};\n  private p{at} = {at};\n"))
            .collect();
        format!("export class Many {{\n{members}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_decorators_and_comments_above_one_typescript_member_read_in_linear_time() {
    assert_linear_typescript("typescript decorators", |count| {
        format!(
            "class Marked {{\n{}  m() {{}}\n}}\n",
            "  // Said.\n  @a.b({ c: 1 })\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn typescript_namespaces_nested_deep_and_past_the_deepest_symbol_read_in_linear_time() {
    assert_linear_typescript("typescript namespaces", |count| {
        let depth = 100;
        let nest = format!(
            "{}export function leaf() {{}}\n{}",
            "export namespace N {\n".repeat(depth),
            "}\n".repeat(depth)
        );
        (0..count / depth)
            .map(|at| format!("export namespace Top{at} {{\n{nest}}}\n"))
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_long_dotted_typescript_namespace_reads_in_linear_time() {
    assert_linear_typescript("a dotted namespace", |count| {
        let name = vec!["N"; count].join(".");
        format!("namespace {name} {{\n  export function leaf() {{}}\n}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_typescript_name_declared_many_times_reads_in_linear_time() {
    assert_linear_typescript("typescript duplicates", |count| {
        "declare function twice(a: string): void;\ninterface Twice { a(): void; }\nfunction twice() {}\n"
            .repeat(count)
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_exported_const_of_many_functions_reads_in_linear_time() {
    assert_linear_typescript("typescript bindings", |count| {
        let bindings: Vec<String> = (0..count)
            .map(|at| format!("f{at} = (a: number) => a + {at}"))
            .collect();
        format!("export const {};\n", bindings.join(",\n  "))
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_typescript_body_of_deep_brackets_and_jsx_reads_in_linear_time() {
    assert_linear_typescript("typescript deep brackets", |count| {
        format!(
            "export function deep() {{\n  return {}0{} + ({}x{});\n}}\n",
            "(".repeat(count),
            ")".repeat(count),
            "<p>".repeat(count / 4),
            "</p>".repeat(count / 4)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_javascript_functions_and_class_members_read_in_linear_time() {
    assert_linear_in("javascript", read_javascript_file, |count| {
        let functions: String = (0..count)
            .map(|at| {
                format!("/** Doc {at}. */\nexport function f{at}(x) {{\n  return x + {at};\n}}\n")
            })
            .collect();
        let members: String = (0..count)
            .map(|at| {
                format!("  m{at}() {{ return {at}; }}\n  #p{at} = {at};\n  g{at} = () => {at};\n")
            })
            .collect();
        format!("{functions}export class Many {{\n{members}}}\n")
    });
}

fn read_go_file(source: &str) {
    read_script_file(&Go, "m.go", source);
}

fn assert_linear_go(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_go_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_go_functions_types_and_methods_read_in_linear_time() {
    assert_linear_go("go declarations", |count| {
        let declarations: String = (0..count)
            .map(|at| {
                format!(
                    "// Doc {at}.\nfunc F{at}(x int) int {{\n\treturn x + {at}\n}}\n\
                     type T{at}[V any] struct{{ A, b V }}\n\
                     func (t *T{at}[V]) M() V {{ return t.A }}\n\
                     type (\n\tK{at} int\n\tL{at} = K{at}\n)\n\
                     const C{at}, d{at} = {at}, {at}\n"
                )
            })
            .collect();
        format!("package m\n\n{declarations}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_go_struct_of_many_fields_and_an_interface_of_many_methods_read_in_linear_time() {
    assert_linear_go("go members", |count| {
        let fields: String = (0..count)
            .map(|at| format!("\tF{at}, g{at} int\n\t*E{at}\n"))
            .collect();
        let methods: String = (0..count)
            .map(|at| format!("\t// Said.\n\tM{at}(x int) error\n\tfmt.Stringer\n"))
            .collect();
        format!("package m\n\ntype S struct {{\n{fields}}}\n\ntype I interface {{\n{methods}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_comments_above_one_go_function_and_one_name_declared_many_times_read_in_linear_time() {
    assert_linear_go("go comments and duplicates", |count| {
        format!(
            "package m\n\n{}func f() {{}}\n{}",
            "// Said.\n".repeat(count),
            "func init() {}\nfunc (T) init() {}\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_go_body_of_deep_brackets_and_a_receiver_of_many_pointers_read_in_linear_time() {
    assert_linear_go("go deep brackets", |count| {
        format!(
            "package m\n\nfunc deep() int {{\n\treturn {}0{}\n}}\n\nfunc (p {}T) M() {{}}\n",
            "(".repeat(count),
            ")".repeat(count),
            "*".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_java_mappings_and_controllers_nested_deep_read_in_linear_time() {
    assert_linear_java("java routes", |count| {
        let methods: String = (0..count)
            .map(|at| {
                format!(
                    "    @GetMapping(value = {{\"/a{at}\", \"b{at}\"}}, produces = \"x\")\n    \
                     void m{at}() {{}}\n    @GET @Path(\"{{id}}/r{at}\")\n    void r{at}() {{}}\n"
                )
            })
            .collect();
        let open =
            "@RequestMapping(\"/n\")\nclass N {\n    @PostMapping(\"/x\")\n    void x() {}\n"
                .repeat(count);
        let close = "}\n".repeat(count);
        format!(
            "@RestController\n@RequestMapping(\"/api\")\nclass Many {{\n{methods}}}\n{open}{close}"
        )
    });
}

fn read_java_file(source: &str) {
    read_script_file(&Java, "M.java", source);
}

fn assert_linear_java(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_java_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_java_classes_methods_and_overloads_read_in_linear_time() {
    assert_linear_java("java declarations", |count| {
        let classes: String = (0..count)
            .map(|at| {
                format!(
                    "/** Doc {at}. */\npublic class C{at}<T> extends B implements I {{\n\
                     \tpublic static final int F{at} = {at};\n\
                     \tC{at}() {{}}\n\tC{at}(int x) {{ this(); }}\n\
                     \t@Override\n\tpublic int m(int x) {{ return x + {at}; }}\n\
                     \tenum E {{ A, B {{ void f() {{}} }}; void f() {{}} }}\n\
                     \trecord R(int a) {{ R {{ }} }}\n}}\n"
                )
            })
            .collect();
        format!("package m;\n\n{classes}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_java_class_of_many_overloads_fields_and_constants_reads_in_linear_time() {
    assert_linear_java("java members", |count| {
        let members: String = (0..count)
            .map(|at| {
                format!(
                    "\t// Said.\n\tpublic void f(int a{at}) {{}}\n\
                     \tpublic int x{at}, y{at} = {at};\n\tprotected A() {{}}\n"
                )
            })
            .collect();
        let constants: String = (0..count).map(|at| format!("K{at}, ")).collect();
        format!("package m;\n\npublic class A {{\n{members}}}\npublic enum E {{ {constants} }}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_java_local_classes_and_comments_above_one_method_read_in_linear_time() {
    assert_linear_java("java locals and comments", |count| {
        format!(
            "package m;\n\nclass A {{\n{}\tvoid m() {{\n{}\t}}\n}}\n",
            "\t// Said.\n".repeat(count),
            "\t\t{ class D { void f() { Runnable r = () -> { class L {} }; } } }\n\
             \t\tObject o = new Object() { class H {} };\n"
                .repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_java_body_of_deep_brackets_and_local_classes_nested_deep_read_in_linear_time() {
    assert_linear_java("java deep nesting", |count| {
        format!(
            "package m;\n\nclass A {{\n\tint deep() {{ return {}0{}; }}\n\
             \tvoid m() {{ {}{} }}\n}}\n",
            "(".repeat(count),
            ")".repeat(count),
            "class L { void m() { ".repeat(count / 10),
            "} } ".repeat(count / 10)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_java_package_of_many_names_over_many_classes_reads_in_linear_time() {
    assert_linear_java("java long package", |count| {
        let names: Vec<String> = (0..count).map(|at| format!("p{at}")).collect();
        format!(
            "package {};\n\n{}",
            names.join("."),
            "class A { void f() {} }\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_kotlin_routes_and_ktor_routes_nested_deep_read_in_linear_time() {
    assert_linear_kotlin("kotlin routes", |count| {
        let functions: String = (0..count)
            .map(|at| {
                format!(
                    "    @RequestMapping(value = [\"/a{at}\"], method = [RequestMethod.GET])\n    \
                     fun m{at}() {{}}\n"
                )
            })
            .collect();
        let flat: String = (0..count)
            .map(|at| format!("        get(\"/k{at}/{{id}}\") {{ call.respond(\"\") }}\n"))
            .collect();
        let open = "    route(\"n\") {\n        post(\"x\") { }\n".repeat(count);
        let close = "    }\n".repeat(count);
        format!(
            "@RestController\nclass Many {{\n{functions}}}\n\
             fun Application.wire() {{\n    routing {{\n{flat}{open}{close}    }}\n}}\n"
        )
    });
}

fn read_kotlin_file(source: &str) {
    read_script_file(&Kotlin, "M.kt", source);
}

fn assert_linear_kotlin(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_kotlin_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_kotlin_classes_functions_and_extensions_read_in_linear_time() {
    assert_linear_kotlin("kotlin declarations", |count| {
        let declarations: String = (0..count)
            .map(|at| {
                format!(
                    "/** Doc {at}. */\ndata class C{at}<T>(val t: T) : B(), I {{\n\
                     \tconstructor() : this(null)\n\
                     \tval p{at}: Int get() = {at}\n\
                     \toverride fun m(x: Int): Int = x + {at}\n\
                     \tcompanion object {{ fun make() = C{at}(1) }}\n\
                     \tenum class E {{ A, B {{ override fun f() = 1 }}; open fun f() = 0 }}\n}}\n\
                     fun String.ext{at}() = length\ntypealias A{at} = C{at}<Int>\n\
                     interface J{at} {{ fun k() }}\n"
                )
            })
            .collect();
        format!("package m\n\n{declarations}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_kotlin_class_of_many_overloads_properties_and_entries_reads_in_linear_time() {
    assert_linear_kotlin("kotlin members", |count| {
        let members: String = (0..count)
            .map(|at| {
                format!(
                    "\t// Said.\n\tfun f(a{at}: Int) {{}}\n\tfun Int.f() = {at}\n\
                     \tval x{at} = {at}\n\tconstructor(s: String, n{at}: Int) : this()\n"
                )
            })
            .collect();
        let entries: String = (0..count).map(|at| format!("K{at}, ")).collect();
        format!("package m\n\nclass A() {{\n{members}}}\nenum class E {{ {entries} }}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_kotlin_comments_locals_and_one_name_written_many_times_read_in_linear_time() {
    // The comments are above a function of a class of their own: where they
    // sit in the class whose function holds the one-line class bodies, the
    // parser's recovery from each body's missing automatic semicolon looks
    // back over every one of them, the grammar's cost rather than the
    // reader's.
    assert_linear_kotlin("kotlin locals, comments and duplicates", |count| {
        format!(
            "package m\n\nclass A {{\n{}\tfun m() {{}}\n}}\n\nclass B {{\n\tfun m() {{\n{}\t}}\n}}\n{}",
            "\t// Said.\n".repeat(count),
            "\t\tfun local() = 1\n\t\tclass L { fun f() { val r = { class M } } }\n\
             \t\tval o = object : Runnable { override fun run() {} }\n"
                .repeat(count),
            "fun String.x() = 1\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_kotlin_body_of_deep_brackets_and_classes_nested_deep_read_in_linear_time() {
    assert_linear_kotlin("kotlin deep nesting", |count| {
        format!(
            "package m\n\nclass A {{\n\tfun deep() = {}0{}\n}}\n{}{}\n",
            "(".repeat(count),
            ")".repeat(count),
            "class L { ".repeat(count / 10),
            "} ".repeat(count / 10)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_kotlin_package_of_many_names_over_many_functions_reads_in_linear_time() {
    assert_linear_kotlin("kotlin long package", |count| {
        let names: Vec<String> = (0..count).map(|at| format!("p{at}")).collect();
        format!(
            "package {}\n\n{}",
            names.join("."),
            "class A { fun f() {} }\nfun g() {}\n".repeat(count)
        )
    });
}

fn read_swift_file(source: &str) {
    read_script_file(&Swift, "Sources/M/M.swift", source);
}

fn assert_linear_swift(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_swift_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_swift_types_functions_and_extensions_read_in_linear_time() {
    assert_linear_swift("swift declarations", |count| {
        let declarations: String = (0..count)
            .map(|at| {
                format!(
                    "/// Doc {at}.\npublic final class C{at}<T>: B, I {{\n\
                     \tpublic init(t: T) {{}}\n\tdeinit {{}}\n\
                     \tvar p{at}: Int {{ get {{ {at} }} set {{}} }}\n\
                     \toverride func m(_ x: Int, by y: Int) -> Int {{ x + {at} }}\n\
                     \tsubscript(i: Int) -> Int {{ i }}\n\
                     \tenum E: Int {{ case a = 1, b; func f() -> Int {{ 0 }} }}\n}}\n\
                     extension String {{ func ext{at}() -> Int {{ count }} }}\n\
                     typealias A{at} = C{at}<Int>\n\
                     protocol J{at} {{ func k(); var v: Int {{ get }} }}\n\
                     actor R{at} {{ func run() async {{}} }}\n"
                )
            })
            .collect();
        format!("import Foundation\n\n{declarations}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_swift_class_of_many_overloads_properties_and_cases_reads_in_linear_time() {
    assert_linear_swift("swift members", |count| {
        let members: String = (0..count)
            .map(|at| {
                format!(
                    "\t// Said.\n\tfunc f(a{at}: Int) {{}}\n\tfunc f(_ x: Int) {{}}; \
                     let x{at} = {at}\n\tinit(s: String, n{at}: Int) {{}}\n"
                )
            })
            .collect();
        let cases: String = (0..count).map(|at| format!("case k{at}\n")).collect();
        format!("class A {{\n{members}}}\nenum E {{\n{cases}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_swift_comments_locals_and_one_name_written_many_times_read_in_linear_time() {
    assert_linear_swift("swift locals, comments and duplicates", |count| {
        format!(
            "class A {{\n{}\tfunc m() {{}}\n}}\n\nclass B {{\n\tfunc m() {{\n{}\t}}\n}}\n{}",
            "\t// Said.\n".repeat(count),
            "\t\tfunc local() -> Int { 1 }\n\t\tclass L { func f() { let r = { struct M {} } } }\n"
                .repeat(count),
            "func x() {}\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_swift_body_of_deep_brackets_and_types_nested_deep_read_in_linear_time() {
    assert_linear_swift("swift deep nesting", |count| {
        format!(
            "class A {{\n\tfunc deep() -> Int {{ {}0{} }}\n}}\n{}{}\n",
            "(".repeat(count),
            ")".repeat(count),
            "struct L { ".repeat(count / 10),
            "} ".repeat(count / 10)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_swift_extensions_of_long_dotted_names_read_in_linear_time() {
    assert_linear_swift("swift long extensions", |count| {
        let names: Vec<String> = (0..count / 100).map(|at| format!("T{at}")).collect();
        format!("extension {} {{ func f() {{}} }}\n", names.join(".")).repeat(100)
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_swift_overloads_of_one_name_and_calls_of_them_read_and_join_in_linear_time() {
    assert_linear_swift("swift calls", |count| {
        let members: String = (0..count)
            .map(|at| format!("    func f(a{at}: Int) {{}}\n"))
            .collect();
        let calls: String = (0..count)
            .map(|at| {
                format!("        f(a{at}: {at})\n        self.f({at})\n        v.f(b: 1) {{ }}\n")
            })
            .collect();
        format!("struct S {{\n{members}    func g() {{\n{calls}    }}\n}}\n")
    });
}

fn read_objc_file(source: &str) {
    read_script_file(&ObjectiveC, "M.m", source);
}

fn assert_linear_objc(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_objc_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_objc_implementations_methods_and_protocols_read_in_linear_time() {
    assert_linear_objc("objc declarations", |count| {
        let declarations: String = (0..count)
            .map(|at| {
                format!(
                    "/// Doc {at}.\n@interface C{at} ()\n@property int p;\n- (void)hidden;\n@end\n\
                     @implementation C{at} {{\n    int _x;\n}}\n\
                     - (id)initWithX:(int)x y:(int)y {{ return self; }}\n\
                     + (C{at} *)make {{ return nil; }}\n- (int)m:(int)a :(int)b {{ return a + {at}; }}\n@end\n\
                     @implementation C{at} (Cat)\n- (void)extra {{}}\n@end\n\
                     @protocol P{at} <NSObject>\n- (int)k;\n@optional\n- (void)l:(int)v;\n@end\n\
                     static int f{at}(int a) {{ return a; }}\nint g{at}(void) {{ return {at}; }}\n"
                )
            })
            .collect();
        format!("#import <Foundation/Foundation.h>\n\n{declarations}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn an_objc_class_of_many_methods_and_one_selector_written_many_times_reads_in_linear_time() {
    assert_linear_objc("objc members", |count| {
        let members: String = (0..count)
            .map(|at| {
                format!(
                    "// Said.\n- (void)f:(int)a{at} {{}}\n- (void)g{at}:(int)x by:(int)y {{}}\n\
                     + (void)f:(int)b {{}}\n"
                )
            })
            .collect();
        format!(
            "#import \"A.h\"\n@implementation A {{\n{}}}\n{members}@end\n",
            "    int _v;\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_objc_comments_above_one_method_and_deep_brackets_read_in_linear_time() {
    assert_linear_objc("objc comments and deep nesting", |count| {
        format!(
            "#import \"A.h\"\n@implementation A\n{}- (int)deep {{ return {}0{}; }}\n\
             - (void)blocks {{ {}{} }}\n@end\n",
            "// Said.\n".repeat(count),
            "(".repeat(count),
            ")".repeat(count),
            "^{ ".repeat(count / 10),
            "}; ".repeat(count / 10)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_objc_classes_of_one_selector_and_messages_of_it_read_and_join_in_linear_time() {
    assert_linear_objc("objc messages", |count| {
        let classes: String = (0..count)
            .map(|at| {
                format!(
                    "@implementation C{at}\n- (int)m:(int)a by:(int)b {{\n    [self m:{at} by:1];\n    \
                     [C{at} m:1 by:2];\n    [v m:1 by:2];\n    return f(a, b);\n}}\n@end\n"
                )
            })
            .collect();
        format!("#import \"A.h\"\nint f(int a, int b) {{ return a; }}\n{classes}")
    });
}

fn read_php_file(source: &str) {
    read_script_file(&Php, "m.php", source);
}

fn assert_linear_php(shape: &str, write: impl Fn(usize) -> String) {
    assert_linear_in(shape, read_php_file, write);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_php_classes_of_one_method_and_calls_of_it_read_and_join_in_linear_time() {
    assert_linear_php("php calls", |count| {
        let classes: String = (0..count)
            .map(|at| {
                format!(
                    "class C{at} {{\n    public function m(int $a, int ...$b) {{\n        \
                     $this->m(a: {at});\n        C{at}::m(1, ...$b);\n        $v->M(1, 2);\n        \
                     new C{at}(1);\n        f(...$b);\n    }}\n}}\n"
                )
            })
            .collect();
        format!("<?php\nfunction f(int ...$a) {{}}\n{classes}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_php_namespaces_types_and_functions_read_in_linear_time() {
    assert_linear_php("php declarations", |count| {
        let declarations: String = (0..count)
            .map(|at| {
                format!(
                    "namespace N{at};\n/** Doc {at}. */\n#[A]\nfinal class C{at} extends B implements I {{\n\
                     use T;\n    public const K = {at};\n    private int $p = {at};\n\
                     public function __construct(private int $q = 1) {{}}\n\
                     public static function m(int $a, $b = []): ?self {{ return null; }}\n\
                     private function h(): void {{ $f = fn () => {at}; }}\n}}\n\
                     interface I{at} {{ public function k(): int; }}\n\
                     trait T{at} {{ abstract protected function t(): void; }}\n\
                     enum E{at}: int {{ case X = {at}; public function e(): int {{ return 1; }} }}\n\
                     if (!function_exists('f{at}')) {{ function f{at}() {{}} }}\n\
                     function g{at}(int ...$a): int {{ return {at}; }}\n"
                )
            })
            .collect();
        format!("<?php\n{declarations}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_php_class_of_many_members_and_one_name_written_many_times_reads_in_linear_time() {
    assert_linear_php("php members", |count| {
        let members: String = (0..count)
            .map(|at| {
                format!(
                    "    // Said.\n    public function f{at}(int $a) {{}}\n    public function g() {{}}\n\
                     public $v{at} = [1, 2,];\n    const C{at} = {at};\n"
                )
            })
            .collect();
        format!(
            "<?php\nnamespace {{\nclass A {{\n{members}}}\n}}\n{}",
            "if (1) { function g() {} }\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_php_comments_html_and_deep_blocks_read_in_linear_time() {
    assert_linear_php("php comments, html and deep nesting", |count| {
        format!(
            "<?php\n{}function deep() {{ return {}0{}; }}\n{}function inner() {{}}{}\n{}",
            "// Said.\n".repeat(count),
            "(".repeat(count),
            ")".repeat(count),
            "if (1) { ".repeat(count / 10),
            " }".repeat(count / 10),
            "?>\n<p><?= $x ?></p>\n<?php function t() {} ?>\n<?php\n".repeat(count)
        )
    });
}

fn read_proto_file(source: &str) {
    read_script_file(&Protobuf, "m.proto", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_proto_messages_services_and_rpcs_read_in_linear_time() {
    assert_linear_in("proto declarations", read_proto_file, |count| {
        let declarations: String = (0..count)
            .map(|at| {
                format!(
                    "// Doc {at}.\nmessage M{at} {{\n  string a = 1;\n  oneof k {{ int32 b = 2; }}\n\
                     message N {{ int32 c = 1; }}\n  enum E {{ E0 = 0; }}\n  map<string, int32> m = 3;\n}}\n\
                     service S{at} {{\n  rpc R(M{at}) returns (M{at});\n\
                     rpc W(stream M{at}) returns (stream M{at}) {{ option deprecated = true; }}\n}}\n"
                )
            })
            .collect();
        format!("syntax = \"proto3\";\npackage a.b.c;\n{declarations}")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_proto_comments_one_name_written_many_times_and_deep_nesting_read_in_linear_time() {
    assert_linear_in(
        "proto comments, duplicates and deep nesting",
        read_proto_file,
        |count| {
            format!(
                "syntax = \"proto3\";\n{}message A {{}}\n{}{}{}\n",
                "// Said.\n".repeat(count),
                "message A { int32 x = 1; }\n".repeat(count),
                (0..count / 10)
                    .map(|at| format!("message M{at} {{ "))
                    .collect::<String>(),
                " }".repeat(count / 10)
            )
        },
    );
}

fn read_graphql_file(source: &str) {
    read_script_file(&GraphQl, "m.graphql", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_graphql_types_fields_and_extensions_read_in_linear_time() {
    assert_linear_in("graphql definitions", read_graphql_file, |count| {
        (0..count)
            .map(|at| {
                format!(
                    "# Doc {at}.\n\"\"\"Type {at}.\"\"\"\ntype T{at} implements N @k(f: \"x\") {{\n\
                     a(x: Int = 1, y: [ID!]!): T{at}\n  \"Doc.\" b: String,\n}}\n\
                     interface N{at} {{ n: ID! }}\nenum E{at} {{ X Y }}\ninput I{at} {{ i: Int }}\n\
                     union U{at} = T{at} | N{at}\nscalar S{at}\nextend type T{at} {{ e: Int }}\n\
                     query Q{at}($v: ID!) {{ a(x: $v) {{ ...F }} }}\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_graphql_type_of_many_fields_comments_and_duplicates_reads_in_linear_time() {
    assert_linear_in(
        "graphql fields and duplicates",
        read_graphql_file,
        |count| {
            let fields: String = (0..count)
                .map(|at| format!("  # Said.\n  f{at}(a: Int): Int\n  g: Int\n"))
                .collect();
            format!(
                "{}type A {{\n{fields}}}\n{}{{ {}a{} }}\n",
                "# Said.\n".repeat(count),
                "type A { a: Int }\n".repeat(count),
                "b { ".repeat(count / 10),
                " }".repeat(count / 10)
            )
        },
    );
}

fn read_sql_file(source: &str) {
    read_script_file(&Sql, "m.sql", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_sql_tables_views_routines_indexes_and_triggers_read_in_linear_time() {
    assert_linear_in("sql statements", read_sql_file, |count| {
        (0..count)
            .map(|at| {
                format!(
                    "-- Doc {at}.
CREATE TABLE s.t{at} (\n  id int PRIMARY KEY,\n  \"Name\" text DEFAULT 'a;b',\n  \
                     n numeric(10,2),\n  CONSTRAINT c{at} UNIQUE (id)\n);\n\
                     CREATE INDEX i{at} ON s.t{at} (n);\nCREATE VIEW v{at} AS SELECT id FROM s.t{at};\n\
                     CREATE FUNCTION f{at}(x int) RETURNS int AS $f$ SELECT x; $f$ LANGUAGE sql;\n\
                     CREATE TRIGGER g{at} AFTER INSERT ON s.t{at} BEGIN\n  UPDATE u SET n = CASE WHEN 1 THEN 2 END;\nEND;\n\
                     INSERT INTO s.t{at} VALUES (1, 'it''s', 2);\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn sql_comments_brackets_dollars_delimiters_and_one_name_written_many_times_read_in_linear_time() {
    assert_linear_in(
        "sql comments, brackets, dollars, delimiters and duplicates",
        read_sql_file,
        |count| {
            format!(
                "{}CREATE TABLE a (x int);\n{}{}\n{}\n{}{}",
                "-- Said.\n".repeat(count),
                "CREATE TABLE a (x int);\n".repeat(count),
                "[".repeat(count),
                "$a $b$ ".repeat(count),
                "DELIMITER //\nCREATE PROCEDURE p() BEGIN SELECT 1; END //\nDELIMITER ;\nGO\n"
                    .repeat(count / 10),
                "(".repeat(count)
            )
        },
    );
}

fn read_prisma_file(source: &str) {
    read_script_file(&Prisma, "m.prisma", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_prisma_models_views_types_and_enums_read_in_linear_time() {
    assert_linear_in("prisma blocks", read_prisma_file, |count| {
        (0..count)
            .map(|at| {
                format!(
                    "/// Doc {at}.\nmodel M{at} {{\n  id Int @id @default(autoincrement())\n  \
                     // Why.\n  name String @default(\"}}{{\") // said\n  \
                     rel M{at}[] @relation(fields: [id],\n    references: [id])\n  \
                     @@index([name])\n}}\nview V{at} {{\n  n Int @unique\n}}\n\
                     type T{at} {{\n  x Float\n}}\nenum E{at} {{\n  A\n  B\n}}\n\
                     generator g{at} {{\n  provider = \"x\"\n}}\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn prisma_comments_open_brackets_and_one_name_written_many_times_read_in_linear_time() {
    assert_linear_in(
        "prisma comments, open brackets and duplicates",
        read_prisma_file,
        |count| {
            format!(
                "model\n{}{}{}model A {{\n{}{}\n{}",
                "// Said.\n".repeat(count),
                "model A {\n  a Int\n}\n".repeat(count),
                "datasource d {\n".repeat(count / 10),
                "  a Int\n".repeat(count),
                "  b Int @default(\"".repeat(count),
                "(".repeat(count)
            )
        },
    );
}

fn read_mdx_file(source: &str) {
    read_script_file(&Mdx, "docs/m.mdx", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_mdx_sections_exports_and_components_read_in_linear_time() {
    assert_linear_in("mdx sections", read_mdx_file, |count| {
        (0..count)
            .map(|at| {
                format!(
                    "import {{ Chart{at}, Note as N{at} }} from './c{at}'\n\n\
                     export function Card{at}() {{\n  return <div />\n}}\n\n\
                     # Part {at}\n\nSome text with `<Chart{at} />` in code.\n\n\
                     ## Section `{at}` {{#s{at}}}\n\n<Chart{at} /> <N{at}>note</N{at}>\n\n\
                     ```js\n# no\n```\n\nSetext {at}\n---\n\n{{\n  # no\n}}\n\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn mdx_backticks_open_fences_and_one_heading_written_many_times_read_in_linear_time() {
    assert_linear_in(
        "mdx backticks, open fences and duplicates",
        read_mdx_file,
        |count| {
            format!(
                "import {{ A }} from './a'\n\n{}\n\n{}{}\n{}{}\n\n```\n{}",
                "``a`".repeat(count),
                "# Same\n\n## Same\n\n<A />\n\n".repeat(count),
                "<A /> ".repeat(count),
                "line of a paragraph\n".repeat(count),
                "===\n",
                "# in an open fence\n".repeat(count)
            )
        },
    );
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_python_routes_each_on_its_own_handler_read_in_linear_time() {
    assert_linear_python("python routes", |count| {
        (0..count)
            .map(|at| {
                format!(
                    "@app.get(\"/api/shapes{at}/{{shape_id}}\")\n@router.post(f\"/api/{{v}}/drawings{at}\")\n\
                     def handler{at}(shape_id):\n    return {at}\n\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_script_routes_served_and_requested_read_in_linear_time() {
    assert_linear_in("script routes", read_typescript_file, |count| {
        (0..count)
            .map(|at| {
                format!(
                    "function handler{at}(req, res) {{\n  return fetch(`${{API}}/api/shapes{at}/${{id}}?q=1`);\n}}\n\
                     app.get('/api/shapes{at}/:id', auth, handler{at});\n\
                     export const load{at} = () => api.get(\"https://h/api/drawings{at}\");\n"
                )
            })
            .collect()
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_go_routes_in_groups_and_routes_nested_deep_read_in_linear_time() {
    assert_linear_go("go routes", |count| {
        let flat: String = (0..count)
            .map(|at| {
                format!(
                    "\tg{at} := api.Group(\"/g{at}\")\n\tg{at}.GET(\"/:id\", h.show{at})\n\
                     \tmux.HandleFunc(\"POST /api/s{at}/{{id}}\", save{at})\n"
                )
            })
            .collect();
        let open =
            "\tr.Route(\"/n\", func(r chi.Router) {\n\t\tr.Get(\"/x\", show)\n".repeat(count);
        let close = "\t})\n".repeat(count);
        format!("package m\n\nfunc wire() {{\n{flat}{open}{close}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_parameter_named_at_every_depth_of_calls_nested_deep_reads_in_linear_time() {
    assert_linear("rust parameters nested", |count| {
        format!(
            "pub fn f(x: u8, y: u8) -> u8 {{\n    {}x{}\n}}\n",
            "g(x, y, ".repeat(count),
            ")".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_rust_routes_chained_nested_attributed_and_on_resources_read_in_linear_time() {
    assert_linear("rust routes", |count| {
        let attributed: String = (0..count)
            .map(|at| format!("#[get(\"/api/a{at}/{{id}}\")]\nasync fn a{at}() {{}}\n"))
            .collect();
        let chained: String = (0..count)
            .map(|at| format!("\n        .route(\"/r{at}\", get(a{at}).post(a{at}))"))
            .collect();
        let nested = format!(
            "{}Router::new().route(\"/x\", get(a0)){}",
            "Router::new().nest(\"/n\", ".repeat(count),
            ")".repeat(count)
        );
        let resource: String = (0..count)
            .map(|at| format!("\n        .route(web::get().to(a{at}))"))
            .collect();
        let scoped = format!(
            "{}web::resource(\"/x\").to(a0){}",
            "web::scope(\"/s\").service(".repeat(count),
            ")".repeat(count)
        );
        format!(
            "{attributed}\npub fn chained() -> Router {{\n    web::scope(\"/api\"){chained}\n}}\n\
             pub fn nested() -> Router {{\n    {nested}\n}}\n\
             pub fn resource(cfg: &mut web::ServiceConfig) {{\n    \
             cfg.service(web::resource(\"/res\"){resource});\n    cfg.service({scoped});\n}}\n"
        )
    });
}

fn read_c_file(source: &str) {
    read_script_file(&Cpp, "m.c", source);
}

fn read_cpp_file(source: &str) {
    read_script_file(&Cpp, "m.cpp", source);
}

fn read_header_file(source: &str) {
    read_script_file(&Cpp, "m.h", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_cpp_classes_overloads_and_definitions_outside_them_read_in_linear_time() {
    assert_linear_in("c++ declarations", read_cpp_file, |count| {
        let classes: String = (0..count)
            .map(|at| {
                format!(
                    "/// Doc {at}.\ntemplate <typename T>\nclass C{at} : public B {{\npublic:\n\
                     \tC{at}() = default;\n\tvirtual int m(int x) const = 0;\n\
                     \tint f(int x) {{ return x + {at}; }}\n\tint f(long x);\n}};\n\
                     template <typename T> int C{at}<T>::f(long x) {{ return 1; }}\n\
                     static int helper{at}() {{ return {at}; }}\n\
                     typedef struct {{ int a; }} t{at};\nusing u{at} = int;\n"
                )
            })
            .collect();
        format!("namespace m {{\n{classes}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_c_file_of_many_functions_and_comments_above_one_reads_in_linear_time() {
    assert_linear_in("c functions and comments", read_c_file, |count| {
        format!(
            "{}int last(void) {{ return 0; }}\n{}",
            "/* Said. */\n".repeat(count),
            "static int f(int a) { return a; }\nint g(struct s *p) { return p->x; }\n"
                .repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_header_of_deeply_nested_conditions_and_namespaces_reads_in_linear_time() {
    assert_linear_in("c++ deep nesting", read_header_file, |count| {
        format!(
            "{}int f() {{ return {}0{}; }}\n{}{}namespace a {{ int g() {{ return 1; }} }}\n{}",
            "#ifdef A\n".repeat(count),
            "(".repeat(count),
            ")".repeat(count),
            "#endif\n".repeat(count),
            "namespace n { ".repeat(count / 10),
            "} ".repeat(count / 10)
        )
    });
}

fn read_csharp_file(source: &str) {
    read_script_file(&CSharp, "M.cs", source);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn many_csharp_types_members_and_overloads_read_in_linear_time() {
    assert_linear_in("c# declarations", read_csharp_file, |count| {
        let types: String = (0..count)
            .map(|at| {
                format!(
                    "/// <summary>Doc {at}.</summary>\n[Serializable]\npublic partial class C{at} : B, I{at} {{\n\
                     \tpublic C{at}(int x) {{ }}\n\tint F(int x) => x + {at};\n\tint F(long x) {{ return 1; }}\n\
                     \tpublic int P {{ get; set; }} = {at};\n\tint this[int i] => i;\n\
                     \tvoid I{at}.Go() {{ }}\n\tpublic static C{at} operator +(C{at} a, C{at} b) => a;\n\
                     \tprivate int field{at} = {at};\n}}\n\
                     enum E{at} {{ A, B, }}\nrecord R{at}(int X);\n"
                )
            })
            .collect();
        format!("namespace M.N {{\n{types}}}\n")
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn one_csharp_class_of_many_overloads_and_comments_above_one_reads_in_linear_time() {
    assert_linear_in("c# overloads and comments", read_csharp_file, |count| {
        format!(
            "class C {{\n{}    void Last() {{ }}\n{}}}\n",
            "    // Said.\n".repeat(count),
            "    void Same(int x) { }\n    int Q => 1;\n".repeat(count)
        )
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn csharp_namespaces_and_types_nested_deep_read_in_linear_time() {
    assert_linear_in("c# deep nesting", read_csharp_file, |count| {
        format!(
            "{}{}class Inner {{ int F() => {}0{}; }}\n{}{}",
            "namespace n { ".repeat(count / 10),
            "class T { ".repeat(count / 10),
            "(".repeat(count),
            ")".repeat(count),
            "} ".repeat(count / 10),
            "} ".repeat(count / 10)
        )
    });
}

/// `text` with one space before each of its lines.
fn indented(text: &str) -> String {
    text.lines().map(|line| format!(" {line}\n")).collect()
}
