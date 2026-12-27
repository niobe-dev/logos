// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A function's parameters, the calls a file makes and the arguments they
//! bind, as the Rust, Python, TypeScript, Go, Java, Kotlin, C and C++, C#,
//! Swift, Objective-C and PHP readers read them, and the parameters the
//! schema languages' readers — GraphQL, Protocol Buffers, SQL and Prisma —
//! read, which make no calls.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::{
    Argument, CSharp, Cpp, FileItems, Go, GraphQl, Java, JavaScript, Kotlin, Language, ObjectiveC,
    Parameter, Php, Prisma, Protobuf, Python, Reading, Sql, Surroundings, Swift, TypeScript, bound,
    read_rust,
};

const SOURCE: &str = "\
pub struct Shape;

impl Shape {
    pub fn scale(&self, by: f64, mut into: Vec<f64>) -> f64 {
        into.push(by);
        let by = by * 2.0;
        by
    }
}

pub fn area(shape: &Shape, (w, h): (f64, f64), _: u8) -> f64 {
    shape.scale(w * h, Vec::new())
}
";

fn read(source: &str) -> FileItems {
    read_rust(source, "probe", &[]).expect("a small source reads")
}

/// Each parameter as `function.name @place written [uses]`.
fn listed(items: &FileItems) -> Vec<String> {
    items
        .parameters()
        .expect("the reader reads parameters")
        .iter()
        .map(|one| {
            let function = one.function().to_string();
            let function = function.rsplit(' ').next().unwrap_or_default().to_owned();
            format!(
                "{function}{} @{}{}{} `{}` {:?}",
                one.symbol().name(),
                one.position(),
                if one.receiver() { " receiver" } else { "" },
                if one.rest() { " rest" } else { "" },
                one.written(),
                one.uses()
            )
        })
        .collect()
}

#[test]
fn each_parameter_a_name_binds_is_kept_under_its_function_with_its_type_as_written() {
    assert_eq!(
        listed(&read(SOURCE)),
        [
            "impl#[Shape]scale().self @0 receiver `&self` []",
            "impl#[Shape]scale().by @1 `by: f64` [5, 6, 7]",
            "impl#[Shape]scale().into @2 `mut into: Vec<f64>` [5]",
            "area().shape @0 `shape: &Shape` [12]",
        ],
        "a pattern that binds several names, or none, is no one parameter, and \
         a name bound again by `let` is still read as the parameter's, the \
         syntax keeping no scope of its own"
    );
}

#[test]
fn a_call_keeps_the_name_it_calls_whether_a_value_comes_before_it_and_its_arguments() {
    let items = read(SOURCE);

    let calls: Vec<(usize, &str, bool, usize)> = items
        .calls()
        .iter()
        .map(|call| {
            (
                call.line(),
                call.name(),
                call.receiver(),
                call.arguments().len(),
            )
        })
        .collect();

    assert_eq!(
        calls,
        [
            (5, "push", true, 1),
            (12, "scale", true, 2),
            (12, "new", false, 0)
        ]
    );
    assert!(
        items.calls()[1]
            .arguments()
            .iter()
            .all(|argument| *argument == Argument::Positional)
    );
}

#[test]
fn a_calls_value_binds_the_receiver_and_its_arguments_the_parameters_in_their_places() {
    let items = read(SOURCE);
    let parameters = items.parameters().expect("the reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("scale()."))
        .collect();
    let call = &items.calls()[1];

    let names: Vec<String> = bound(call, &scale)
        .iter()
        .map(|one| one.symbol().name().as_str().to_owned())
        .collect();

    assert_eq!(names, ["self", "by", "into"]);
}

#[test]
fn a_parameter_is_placed_by_its_names_line_and_column_in_each_unit_an_indexer_counts() {
    let items = read("fn f(/*😀*/ x: u8) -> u8 { x }\n");
    let parameters = items.parameters().expect("the reader reads parameters");
    let [x] = parameters else {
        panic!("one parameter");
    };

    assert_eq!(x.name().line(), 1);
    assert!(x.name().starts_at(14) || x.name().starts_at(12) || x.name().starts_at(11));
    assert!(!x.name().starts_at(13));
    assert_eq!(x.uses(), [1]);
}

const PYTHON: &str = "\
class Shape:
    def scale(self, by, *rest, into=None, **more):
        into.append(by)
        return self.size

    @staticmethod
    def make(side: int = 1):
        return Shape(side)


def area(shape, width):
    def inner(width):
        return width
    return shape.scale(width, 2, into=[])
";

fn python(source: &str) -> FileItems {
    let path = RepoPath::new("probe.py").expect("a path inside the repository");
    let place = Python.place(&path, &Surroundings::new("probe"));
    Python
        .read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_python_functions_parameters_are_its_names_the_first_a_methods_receiver() {
    assert_eq!(
        listed(&python(PYTHON)),
        [
            "probe/Shape#scale().self @0 receiver `self` [4]",
            "probe/Shape#scale().by @1 `by` [3]",
            "probe/Shape#scale().rest @2 rest `*rest` []",
            "probe/Shape#scale().into @3 `into=None` [3]",
            "probe/Shape#scale().more @4 `**more` []",
            "probe/Shape#make().side @0 `side: int = 1` [8]",
            "probe/area().shape @0 `shape` [14]",
            "probe/area().width @1 `width` [14]",
            "probe/area().inner().width @0 `width` [13]",
        ],
        "a static method takes no instance, and a name an inner function binds \
         again is that function's parameter"
    );
}

#[test]
fn a_python_calls_keyword_binds_the_parameter_of_its_name() {
    let items = python(PYTHON);
    let parameters = items
        .parameters()
        .expect("the Python reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("scale()."))
        .collect();
    let call = items
        .calls()
        .iter()
        .find(|call| call.name() == "scale")
        .expect("the call to scale is read");

    let names: Vec<String> = bound(call, &scale)
        .iter()
        .map(|one| one.symbol().name().as_str().to_owned())
        .collect();

    assert_eq!(
        call.arguments(),
        [
            Argument::Positional,
            Argument::Positional,
            Argument::Keyword("into".to_owned())
        ]
    );
    assert_eq!(names, ["self", "by", "rest", "into"]);
}

const TYPESCRIPT: &str = "\
export class Square {
  constructor(public side: number, private readonly name?: string) {}

  scale(this: Square, by = 2, ...more: number[]): number {
    const by2 = by * 2;
    return this.side * by2 + more.length;
  }
}

export function area({ w, h }: Box, shape: Square): number {
  return shape.scale(w * h, ...rest);
}

export const make = (side: number) => new Square(side, \"s\");
export const twice = x => x + x;
";

fn script(source: &str, file: &str) -> FileItems {
    let path = RepoPath::new(file).expect("a path inside the repository");
    let place = TypeScript.place(&path, &Surroundings::new("probe"));
    TypeScript
        .read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_typescript_functions_parameters_are_its_names_with_their_types_as_written() {
    assert_eq!(
        listed(&script(TYPESCRIPT, "probe.ts")),
        [
            "`probe.ts`/Square#`<constructor>`().side @0 `public side: number` []",
            "`probe.ts`/Square#`<constructor>`().name @1 `private readonly name?: string` []",
            "`probe.ts`/Square#scale().by @0 `by = 2` [5]",
            "`probe.ts`/Square#scale().more @1 rest `...more: number[]` [6]",
            "`probe.ts`/area().shape @1 `shape: Square` [11]",
            "`probe.ts`/make.side @0 `side: number` [14]",
            "`probe.ts`/twice.x @0 `x` [15, 15]",
        ],
        "a `this` parameter is no argument and takes no place, and a pattern \
         that binds several names keeps its place and is no part"
    );
}

#[test]
fn a_typescript_call_and_a_new_keep_the_name_they_call_and_their_arguments() {
    let items = script(TYPESCRIPT, "probe.ts");

    let calls: Vec<(usize, &str, bool, &[Argument])> = items
        .calls()
        .iter()
        .map(|call| (call.line(), call.name(), call.receiver(), call.arguments()))
        .collect();

    assert_eq!(
        calls,
        [
            (
                11,
                "scale",
                true,
                &[Argument::Positional, Argument::Spread][..]
            ),
            (
                14,
                "<constructor>",
                false,
                &[Argument::Positional, Argument::Positional][..]
            ),
        ],
        "a `new` calls the class's constructor, as scip-typescript names it"
    );
}

#[test]
fn a_javascript_functions_parameters_are_read_from_its_own_grammar() {
    let source = "\
export function f(a, b = 1, [c, d], ...e) {
  return g(a, ...e, b);
}
";
    let path = RepoPath::new("probe.js").expect("a path inside the repository");
    let place = JavaScript.place(&path, &Surroundings::new("probe"));
    let items = JavaScript
        .read(source, &place, Reading::Whole)
        .expect("a small source reads");

    assert_eq!(
        listed(&items),
        [
            "`probe.js`/f().a @0 `a` [2]",
            "`probe.js`/f().b @1 `b = 1` [2]",
            "`probe.js`/f().e @3 rest `...e` [2]",
        ]
    );
    let call = items.calls().first().expect("the call to g is read");
    assert_eq!(
        (call.name(), call.receiver(), call.arguments()),
        (
            "g",
            false,
            &[Argument::Positional, Argument::Spread, Argument::Positional][..]
        )
    );
}

const GO: &str = "\
package probe

type Square struct{ Side float64 }

func (s *Square) Scale(by, more float64, _ int, rest ...float64) float64 {
	total := by
	for _, one := range rest {
		total += one * more
	}
	return s.Side * total
}

func Area(int, string) float64 {
	return New(2).Scale(1, 2, 3, rest...)
}

type Shape interface {
	Grow(by float64) Shape
}
";

fn go(source: &str) -> FileItems {
    let path = RepoPath::new("probe/probe.go").expect("a path inside the repository");
    let place = Go.place(&path, &Surroundings::new("probe"));
    Go.read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_go_functions_parameters_are_its_names_the_receiver_first() {
    assert_eq!(
        listed(&go(GO)),
        [
            "probe/Square#Scale().s @0 receiver `s *Square` [10]",
            "probe/Square#Scale().by @1 `by float64` [6]",
            "probe/Square#Scale().more @2 `more float64` [8]",
            "probe/Square#Scale().rest @4 rest `rest ...float64` [7]",
            "probe/Shape#Grow.by @0 `by float64` []",
        ],
        "names sharing a type are each a parameter written with it, `_` and an \
         unnamed parameter keep their places, and a name a short variable \
         declaration or a range binds is no use"
    );
}

#[test]
fn a_go_calls_value_binds_the_receiver_and_a_spread_slice_the_rest() {
    let items = go(GO);
    let parameters = items.parameters().expect("the Go reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("Scale()."))
        .collect();
    let calls: Vec<(usize, &str, bool)> = items
        .calls()
        .iter()
        .map(|call| (call.line(), call.name(), call.receiver()))
        .collect();
    assert_eq!(calls, [(14, "New", false), (14, "Scale", true)]);
    let call = items
        .calls()
        .iter()
        .find(|call| call.name() == "Scale")
        .expect("the call to Scale is read");

    let names: Vec<String> = bound(call, &scale)
        .iter()
        .map(|one| one.symbol().name().as_str().to_owned())
        .collect();

    assert_eq!(
        names,
        ["s", "by", "more", "rest"],
        "the argument in `_`'s place binds to no part"
    );
}

const JAVA: &str = "\
package probe;

public class Square {
    public final double side;

    public Square(double side) {
        this.side = side;
    }

    public double scale(Square this, double by, final int[] into, String... rest) {
        double total = by;
        for (String one : rest) {
            total += into.length;
        }
        Runnable later = new Runnable() {
            public void run() { System.out.println(by); }
        };
        return total;
    }

    static Square of(double side) {
        return new Square(side).scale(1, null, \"a\", \"b\");
    }
}
";

fn java(source: &str) -> FileItems {
    let path = RepoPath::new("probe/Square.java").expect("a path inside the repository");
    let place = Java.place(&path, &Surroundings::new("probe"));
    Java.read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_java_methods_parameters_are_its_names_with_their_types_as_written() {
    assert_eq!(
        listed(&java(JAVA)),
        [
            "probe/Square#`<init>`().side @0 `double side` [7]",
            "probe/Square#scale().by @0 `double by` [11, 16]",
            "probe/Square#scale().into @1 `final int[] into` [13]",
            "probe/Square#scale().rest @2 rest `String... rest` [12]",
            "probe/Square#of().side @0 `double side` [22]",
        ],
        "the receiver parameter `this` takes no place, a field named as the \
         parameter is no use of it, and an anonymous class's body is read as \
         its method's"
    );
}

#[test]
fn a_java_call_and_a_new_keep_the_name_they_call_and_their_arguments() {
    let items = java(JAVA);
    let calls: Vec<(usize, &str, bool, usize)> = items
        .calls()
        .iter()
        .map(|call| {
            (
                call.line(),
                call.name(),
                call.receiver(),
                call.arguments().len(),
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            (15, "<init>", false, 0),
            (16, "println", true, 1),
            (22, "<init>", false, 1),
            (22, "scale", true, 4),
        ],
        "a `new` calls the class's constructor, an anonymous class's among them, as scip-java \
         names it"
    );
}

const KOTLIN: &str = "\
package probe

class Square(val side: Double) {
    constructor(name: String, vararg more: Int) : this(1.0) {
        println(name)
    }

    fun scale(by: Double, into: MutableList<Double> = mutableListOf()): Double {
        val total = by * side
        into.forEach { by -> println(by) }
        return total
    }
}

fun String.shout(times: Int) = repeat(times) { print(this) }

fun area(square: Square) = square.scale(into = mutableListOf(), by = 2.0)
";

fn kotlin(source: &str) -> FileItems {
    let path = RepoPath::new("probe/Square.kt").expect("a path inside the repository");
    let place = Kotlin.place(&path, &Surroundings::new("probe"));
    Kotlin
        .read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_kotlin_functions_parameters_are_its_names_and_a_primary_constructors_none() {
    assert_eq!(
        listed(&kotlin(KOTLIN)),
        [
            "probe/Square#`<init>`(+1).name @0 `name: String` [5]",
            "probe/Square#`<init>`(+1).more @1 rest `vararg more: Int` []",
            "probe/Square#scale().by @0 `by: Double` [9, 10]",
            "probe/Square#scale().into @1 `into: MutableList<Double> = mutableListOf()` [10]",
            "probe/String#shout().times @0 `times: Int` [15]",
            "probe/area().square @0 `square: Square` [17]",
        ],
        "the primary constructor is no part, so its parameters are none, and a \
         lambda's parameter of the same name is still read as the function's"
    );
}

#[test]
fn a_kotlin_calls_named_arguments_bind_the_parameters_of_their_names() {
    let items = kotlin(KOTLIN);
    let parameters = items
        .parameters()
        .expect("the Kotlin reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("scale()."))
        .collect();
    let call = items
        .calls()
        .iter()
        .find(|call| call.name() == "scale")
        .expect("the call to scale is read");
    assert_eq!(
        call.arguments(),
        [
            Argument::Keyword("into".to_owned()),
            Argument::Keyword("by".to_owned())
        ]
    );
    let names: Vec<String> = bound(call, &scale)
        .iter()
        .map(|one| one.symbol().name().as_str().to_owned())
        .collect();
    assert_eq!(names, ["into", "by"]);
    let repeat = items
        .calls()
        .iter()
        .find(|call| call.name() == "repeat")
        .expect("the call to repeat is read");
    assert_eq!(
        repeat.arguments(),
        [Argument::Positional, Argument::Positional],
        "a lambda written after the parentheses is the last argument"
    );
}

const CPP: &str = "\
namespace probe {

class Shape {
public:
    Shape(int side, int scale = 2) : side_(side * scale) {}
    int moved(int by, const int* into[], int (*then)(int)) const {
        int total = by;
        for (int one : {by, *into[0]}) {
            total += then(one);
        }
        auto later = [by](int extra) { return by + extra; };
        return std::max(total, later(1));
    }
    template <typename... More>
    static Shape of(int side, More&&... more) {
        return Shape(side);
    }

private:
    int side_;
};

int area(const Shape& shape, int, void (*)(int)) {
    Shape made(3);
    Shape* other = new probe::Shape(4, 5);
    return shape.moved(made.side_, nullptr, nullptr);
}

}
";

fn cpp(path: &str, source: &str) -> FileItems {
    let path = RepoPath::new(path).expect("a path inside the repository");
    let place = Cpp.place(&path, &Surroundings::new("probe"));
    Cpp.read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_cpp_functions_parameters_are_its_named_ones_with_their_types_as_written() {
    assert_eq!(
        listed(&cpp("probe/shape.cpp", CPP)),
        [
            "probe/Shape#Shape().side @0 `int side` [5]",
            "probe/Shape#Shape().scale @1 `int scale = 2` [5]",
            "probe/Shape#moved().by @0 `int by` [7, 8, 11, 11]",
            "probe/Shape#moved().into @1 `const int* into[]` [8]",
            "probe/Shape#moved().then @2 `int (*then)(int)` [9]",
            "probe/Shape#of().side @0 `int side` [16]",
            "probe/Shape#of().more @1 rest `More&&... more` []",
            "probe/area().shape @0 `const Shape& shape` [26]",
        ],
        "a member initializer's value uses a constructor's parameter and the field it \
         names does not, a lambda's capture uses one, and an unnamed parameter keeps \
         its place"
    );
}

#[test]
fn a_cpp_call_a_new_and_a_variable_built_with_arguments_keep_their_arguments() {
    let items = cpp("probe/shape.cpp", CPP);
    let calls: Vec<(usize, &str, bool, usize)> = items
        .calls()
        .iter()
        .map(|call| {
            (
                call.line(),
                call.name(),
                call.receiver(),
                call.arguments().len(),
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            (9, "then", false, 1),
            (12, "max", false, 2),
            (12, "later", false, 1),
            (16, "Shape", false, 1),
            (24, "Shape", false, 1),
            (25, "Shape", false, 2),
            (26, "moved", true, 3),
        ],
        "a constructor is called by its class's name, as scip-clang names it"
    );
    let parameters = items.parameters().expect("the C++ reader reads parameters");
    let built: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("Shape#Shape()."))
        .collect();
    let new = items.calls().get(5).expect("the `new` is read");
    let names: Vec<&str> = bound(new, &built)
        .iter()
        .map(|one| one.symbol().name().as_str())
        .collect();
    assert_eq!(names, ["side", "scale"]);
}

const C: &str = "\
static int floor_of(int value, ...) {
    return value < 0 ? 0 : value;
}

int clamp(void) {
    return floor_of(-1, 2, 3);
}
";

#[test]
fn a_c_functions_variadic_tail_takes_a_place_and_binds_nothing() {
    let items = cpp("probe/util.c", C);
    assert_eq!(
        listed(&items),
        ["`$anonymous_namespace_probe/util.c`/floor_of().value @0 `int value` [2, 2]"],
        "`(void)` declares no parameter"
    );
    let parameters = items.parameters().expect("the C reader reads parameters");
    let floor: Vec<&Parameter> = parameters.iter().collect();
    let call = items.calls().first().expect("the call to floor_of is read");
    let names: Vec<&str> = bound(call, &floor)
        .iter()
        .map(|one| one.symbol().name().as_str())
        .collect();
    assert_eq!(names, ["value"]);
}

const CSHARP: &str = "\
namespace Probe;

public static class Shapes
{
    public static double Scale(this IShape shape, double by = 2, params int[] more)
    {
        double total = by;
        foreach (var one in more)
        {
            total += shape.Area() * one;
        }
        var made = new Square { Side = by };
        return total;
    }

    public static double Twice(IShape shape) => shape.Scale(more: 1, by: 2.0) + Scale(shape);

    public static int Sum(int[] all) => all.Length;
}

public class Row(string name)
{
    public Row(int count) : this(count.ToString()) { }

    public string this[int at] => name[at];
}
";

fn csharp(source: &str) -> FileItems {
    let path = RepoPath::new("Probe/Shapes.cs").expect("a path inside the repository");
    let place = CSharp.place(&path, &Surroundings::new("probe"));
    CSharp
        .read(source, &place, Reading::Whole)
        .expect("a small source reads")
}

#[test]
fn a_csharp_methods_parameters_are_its_names_an_extensions_receiver_first() {
    assert_eq!(
        listed(&csharp(CSHARP)),
        [
            "Probe/Shapes#Scale().shape @0 receiver `this IShape shape` [10]",
            "Probe/Shapes#Scale().by @1 `double by = 2` [7, 12]",
            "Probe/Shapes#Scale().more @2 rest `params int[] more` [8]",
            "Probe/Shapes#Twice().shape @0 `IShape shape` [16, 16]",
            "Probe/Shapes#Sum().all @0 `int[] all` [18]",
            "Probe/Row#`.ctor`().count @0 `int count` [23]",
            "Probe/Row#`this[]`().at @0 `int at` [25]",
        ],
        "a member an initializer sets is no use, a constructor's initializer uses its \
         parameter, and a primary constructor is no part, so its parameters are none"
    );
}

#[test]
fn a_csharp_calls_named_arguments_bind_by_name_and_its_value_the_receiver() {
    let items = csharp(CSHARP);
    let calls: Vec<(usize, &str, bool, usize)> = items
        .calls()
        .iter()
        .map(|call| {
            (
                call.line(),
                call.name(),
                call.receiver(),
                call.arguments().len(),
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            (10, "Area", true, 0),
            (16, "Scale", true, 2),
            (16, "Scale", false, 1),
            (23, "ToString", true, 0),
        ],
        "a constructor is called by `new` and `this(…)`, which scip-dotnet names by the \
         type alone, so neither is kept"
    );
    let parameters = items.parameters().expect("the C# reader reads parameters");
    let scale: Vec<&Parameter> = parameters
        .iter()
        .filter(|one| one.function().to_string().ends_with("Scale()."))
        .collect();
    let bind = |at: usize| -> Vec<String> {
        let call = items.calls().get(at).expect("the call is read");
        bound(call, &scale)
            .iter()
            .map(|one| one.symbol().name().as_str().to_owned())
            .collect()
    };
    assert_eq!(bind(1), ["shape", "more", "by"]);
    assert_eq!(
        bind(2),
        ["shape"],
        "called by its class, its receiver is its first argument"
    );
}

/// The parameters `language` reads in `source` at `path`, as [`listed`]
/// lists them.
fn read_as(language: &dyn Language, path: &str, source: &str) -> Vec<String> {
    let path = RepoPath::new(path).expect("a path inside the repository");
    let place = language.place(&path, &Surroundings::new("probe"));
    let items = language
        .read(source, &place, Reading::Whole)
        .expect("a small source reads");
    assert_eq!(
        items.calls().len(),
        items.references().len(),
        "each call read on the syntax tier alone is a use to join by name"
    );
    listed(&items)
}

const SWIFT: &str = "\
struct Shape {
    var by = 0

    func move(to point: Int, by: Int = 2, _ rest: Int...) -> Int {
        let total = point + by
        for one in rest { print(one, separator: \"\") }
        self.by = by
        return total
    }

    init(side: Int) { self.side = side }

    subscript(at: Int) -> Int { at }
}
";

#[test]
fn a_swift_functions_parameters_are_the_names_its_body_knows_them_by() {
    assert_eq!(
        read_as(&Swift, "Shape.swift", SWIFT),
        [
            "Shape#move(to-by-_).point @0 `to point: Int` [5]",
            "Shape#move(to-by-_).by @1 `by: Int = 2` [5, 7]",
            "Shape#move(to-by-_).rest @2 rest `_ rest: Int...` [6]",
            "Shape#init(side).side @0 `side: Int` [11]",
            "Shape#subscript(_).at @0 `at: Int` [13]",
        ],
        "a parameter is named by its name and not its label, its default value is written \
         with it, and a member reached on `self` and an argument's label are no uses"
    );
}

const OBJC: &str = "\
@implementation Shape
- (int)moveBy:(int)by into:(NSArray *)into {
    int total = by;
    [self scale:by];
    return self.by + total + into.count;
}
@end

static int area(int side, ...) {
    return side;
}
";

#[test]
fn an_objective_c_methods_parameters_are_written_from_their_keywords() {
    assert_eq!(
        read_as(&ObjectiveC, "Probe/Shape.m", OBJC),
        [
            "Shape#`moveBy:into:`().by @0 `moveBy:(int)by` [3, 4]",
            "Shape#`moveBy:into:`().into @1 `into:(NSArray *)into` [5]",
            "`$anonymous_namespace_Probe/Shape.m`/area().side @0 `int side` [10]",
        ],
        "a message's keyword and a property reached on `self` are no uses, and a C \
         function's are read as C's"
    );
}

const PHP: &str = "\
<?php
namespace Probe;

class Shape {
    public function __construct(private int $side, $scale = 2) {
        $this->side = $side * $scale;
    }

    public function move(int $by, ?array &$into = null, string ...$rest): int {
        $total = $by;
        foreach ($rest as $one) { $total += $this->by; }
        $later = function ($by) use ($into) { return $by; };
        $o = new class($by) {
            public function g() { return $by; }
        };
        return $total;
    }
}

function area(Shape $shape) { return $shape->move(by: 1); }
";

#[test]
fn a_php_functions_parameters_are_its_variables_and_a_closure_sees_only_what_it_uses() {
    assert_eq!(
        read_as(&Php, "Probe/Shape.php", PHP),
        [
            "Probe/Shape#__construct().$side @0 `private int $side` [6]",
            "Probe/Shape#__construct().$scale @1 `$scale = 2` [6]",
            "Probe/Shape#move().$by @0 `int $by` [10, 13]",
            "Probe/Shape#move().$into @1 `?array &$into = null` [12]",
            "Probe/Shape#move().$rest @2 rest `string ...$rest` [11]",
            "Probe/area().$shape @0 `Shape $shape` [20]",
        ],
        "a closure's body and a class's members declared in the body see none of its \
         variables, but a closure's `use` clause and an anonymous class's arguments do"
    );
}

const GRAPHQL: &str = "\
type Query {
  \"A shape by its id.\"
  shape(
    \"The shape's id.\"
    id: ID!,
    first: Int = 10 @deprecated
  ): Shape
  count: Int
}

interface Named { name(locale: String): String }

extend type Query { shapes(ids: [ID!]!): [Shape] }
";

#[test]
fn a_graphql_fields_arguments_are_its_parameters_written_without_their_descriptions() {
    assert_eq!(
        read_as(&GraphQl, "schema.graphql", GRAPHQL),
        [
            "Query#shape().id @0 `id: ID!` []",
            "Query#shape().first @1 `first: Int = 10 @deprecated` []",
            "Named#name().locale @0 `locale: String` []",
            "Query#shapes().ids @0 `ids: [ID!]!` []",
        ],
        "a field with no arguments takes none, an extension's field takes its own, and a \
         schema has no body for a parameter to be used in"
    );
}

const PROTO: &str = "\
syntax = \"proto3\";
package acme.shapes;

service Shapes {
  rpc Area (AreaRequest) returns (AreaReply);
  rpc Watch (stream .acme.shapes.Tick) returns (stream Tick) {}
}
";

#[test]
fn a_protobuf_rpcs_one_parameter_is_the_message_it_is_sent_named_request() {
    assert_eq!(
        read_as(&Protobuf, "shapes.proto", PROTO),
        [
            "acme/shapes/Shapes#Area().request @0 `AreaRequest` []",
            "acme/shapes/Shapes#Watch().request @0 `stream .acme.shapes.Tick` []",
        ],
        "the schema names no parameter, so the one an RPC is sent is named as gRPC's \
         generated code names it, and a stream of messages is written as one"
    );
}

const SQL: &str = "\
CREATE FUNCTION shapes.area(side numeric(10, 2), \"Scale\" integer DEFAULT 2, integer)
RETURNS numeric AS $$ SELECT side * side $$ LANGUAGE sql;

CREATE OR REPLACE FUNCTION total(VARIADIC sides double precision[], double precision)
RETURNS double precision AS $$ SELECT 0 $$ LANGUAGE sql;

CREATE PROCEDURE grow(IN by_much INT, OUT grown public.shape) BEGIN SELECT 1; END;

CREATE FUNCTION wrap(public.shape, side int) RETURNS int AS $$ SELECT 1 $$ LANGUAGE sql;

CREATE PROCEDURE dbo.Resize @Side INT, @Into NVARCHAR(20) = NULL OUTPUT AS SELECT 1;

CREATE TABLE shape (side integer, name text);
";

#[test]
fn a_sql_routines_parameters_are_its_named_entries_in_each_dialect() {
    assert_eq!(
        read_as(&Sql, "schema.sql", SQL),
        [
            "shapes/area().side @0 `side numeric(10, 2)` []",
            "shapes/area().Scale @1 `\"Scale\" integer DEFAULT 2` []",
            "total().sides @0 rest `VARIADIC sides double precision[]` []",
            "grow().by_much @0 `IN by_much INT` []",
            "grow().grown @1 `OUT grown public.shape` []",
            "wrap().side @1 `side int` []",
            "dbo/resize().`@side` @0 `@Side INT` []",
            "dbo/resize().`@into` @1 `@Into NVARCHAR(20) = NULL OUTPUT` []",
        ],
        "a type written alone, of one word or several or qualified by its schema, is no part but keeps its place, a \
         quoted name keeps its case where an unquoted one is folded, T-SQL's keeps its `@`, and \
         a table's columns are no parameters"
    );
}

#[test]
fn a_prisma_schema_is_read_as_declaring_no_parameters_rather_than_left_unread() {
    let source = "model Shape {\n  id   Int    @id\n  name String @default(\"square\")\n}\n";
    let path = RepoPath::new("schema.prisma").expect("a path inside the repository");
    let place = Prisma.place(&path, &Surroundings::new("probe"));
    let items = Prisma
        .read(source, &place, Reading::Whole)
        .expect("a small schema reads");

    assert_eq!(
        items.parameters(),
        Some(&[][..]),
        "a field is data a model holds and takes no arguments"
    );
}
