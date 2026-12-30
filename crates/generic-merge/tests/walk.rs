//! C, C++, C# and Java merges by the recursive walk.

use generic_merge::{merge_generic_tslp, merge_generic_tslp_three_way};

fn two_way(language: &str, template: &str, destination: &str) -> String {
    let result = merge_generic_tslp(template, destination, language, None);
    assert!(result.ok, "{language}: {:?}", result.diagnostics);
    result.output.unwrap()
}

fn three_way(language: &str, base: &str, ours: &str, theirs: &str) -> String {
    let result = merge_generic_tslp_three_way(base, ours, theirs, language, None);
    assert!(result.conflicts.is_empty(), "{language}: {:?}", result.conflicts);
    result.output.unwrap()
}

#[test]
fn c_adds_a_function_inside_an_include_guard() {
    for language in ["c", "cpp"] {
        let merged = two_way(
            language,
            "#ifndef A_H\n#define A_H\n\n#include <stdio.h>\n\nint f(int a);\nint g(void);\n\n#endif\n",
            "#ifndef A_H\n#define A_H\n\nint f(int value);\nint mine(void);\n\n#endif\n",
        );
        assert_eq!(
            merged,
            "#ifndef A_H\n#define A_H\n\n#include <stdio.h>\n\nint f(int value);\nint g(void);\n\nint mine(void);\n\n#endif\n"
        );
    }
}

#[test]
fn c_adds_to_the_branch_the_template_wrote_it_in() {
    let merged = two_way(
        "c",
        "#ifdef A\nint f(void);\nint g(void);\n#else\nint h(void);\nint i(void);\n#endif\n",
        "#ifdef A\nint f(void);\n#else\nint h(void);\n#endif\n",
    );
    assert_eq!(
        merged,
        "#ifdef A\nint f(void);\nint g(void);\n#else\nint h(void);\nint i(void);\n#endif\n"
    );
    let merged = two_way(
        "c",
        "#if A\nint g(void);\n#else\nint h(void);\n#endif\n",
        "#if A\nint mine(void);\n#else\nint h(void);\n#endif\n",
    );
    assert_eq!(merged, "#if A\nint g(void);\nint mine(void);\n#else\nint h(void);\n#endif\n");
}

#[test]
fn c_keeps_a_prototype_and_a_definition_apart() {
    let source = "int f(int a);\nstruct S;\nextern int x;\n\nint x = 1;\n\nstruct S {\n  int a;\n};\n\nint f(int a) {\n  return a;\n}\n";
    assert_eq!(two_way("c", source, "int f(int a);\nstruct S;\nextern int x;\n"), source);
    // `int a, b;` already declares both.
    let merged = two_way("c", "int b = 2;\nint c;\n", "int a, b;\n");
    assert_eq!(merged, "int c;\nint a, b;\n");
}

#[test]
fn c_declarators_are_named_through_pointers() {
    let merged = two_way(
        "c",
        "typedef int (*callback)(int);\nstatic char *name(void) {\n  return 0;\n}\nint (*handler)(void);\nint table[4];\n",
        "typedef long (*callback)(long);\nstatic char *name(void) {\n  return \"x\";\n}\nint (*handler)(void) = 0;\nint table[8];\n",
    );
    assert_eq!(
        merged,
        "typedef long (*callback)(long);\nstatic char *name(void) {\n  return \"x\";\n}\nint (*handler)(void) = 0;\nint table[8];\n"
    );
}

#[test]
fn c_both_sides_edit_one_guarded_header() {
    let base = "#ifndef A_H\n#define A_H\n\nint f(void);\n\nstruct S {\n  int a;\n  int b;\n};\n\n#endif\n";
    let ours = base.replace("int f(void);\n", "int f(void);\nint ours(void);\n");
    let theirs = base
        .replace("  int b;\n", "  int b;\n  int c;\n")
        .replace("int f(void);\n", "int f(void);\nint theirs(void);\n");
    assert_eq!(
        three_way("c", base, &ours, &theirs),
        base.replace("int f(void);\n", "int f(void);\nint ours(void);\n\nint theirs(void);\n")
            .replace("  int b;\n", "  int b;\n  int c;\n")
    );
}

#[test]
fn cpp_adds_inside_a_namespace_and_a_linkage_block() {
    let merged = two_way(
        "cpp",
        "namespace a::b {\nint f();\nint g();\n}\n\nextern \"C\" {\nint q(void);\nint r(void);\n}\n",
        "namespace a::b {\nint f();\n}\n\nextern \"C\" {\nint q(void);\n}\n",
    );
    assert_eq!(
        merged,
        "namespace a::b {\nint f();\nint g();\n}\n\nextern \"C\" {\nint q(void);\nint r(void);\n}\n"
    );
}

#[test]
fn cpp_overloads_are_different_functions() {
    let template =
        "int f(int a);\nint f(const std::string& name, int n = 2);\nint f(int a, int b);\n";
    let destination = "int f(int value);\nint f(const std::string &text, int count);\n";
    assert_eq!(
        two_way("cpp", template, destination),
        format!("{destination}int f(int a, int b);\n")
    );
}

#[test]
fn cpp_members_keep_their_access() {
    // The template's private section goes below every public member.
    let merged = two_way(
        "cpp",
        "class K {\npublic:\n  K();\n\nprivate:\n  int x_;\n};\n",
        "class K {\npublic:\n  K();\n  int size() const;\n};\n",
    );
    assert_eq!(
        merged,
        "class K {\npublic:\n  K();\n  int size() const;\n\nprivate:\n  int x_;\n};\n"
    );
    // A class that writes its private members first.
    let merged = two_way(
        "cpp",
        "class K {\n  int x_;\n  int y_;\n\npublic:\n  int a();\n  int b();\n};\n",
        "class K {\n  int x_;\n\npublic:\n  int a();\n};\n",
    );
    assert_eq!(merged, "class K {\n  int x_;\n  int y_;\n\npublic:\n  int a();\n  int b();\n};\n");
    // A member the destination made public is not added again as private.
    let destination = "class K {\npublic:\n  int a();\n  int b();\n};\n";
    let template = "class K {\npublic:\n  int a();\n\nprivate:\n  int b();\n};\n";
    assert_eq!(two_way("cpp", template, destination), destination);
}

#[test]
fn cpp_a_class_template_merges_by_member() {
    let merged = two_way(
        "cpp",
        "template <typename T>\nclass Box {\npublic:\n  T get();\n  void set(T value);\n};\n\ntemplate <typename T>\nT most(T a, T b) {\n  return a;\n}\n",
        "template <typename T>\nclass Box {\npublic:\n  T get();\n};\n",
    );
    assert_eq!(
        merged,
        "template <typename T>\nclass Box {\npublic:\n  T get();\n  void set(T value);\n};\n\ntemplate <typename T>\nT most(T a, T b) {\n  return a;\n}\n"
    );
}

#[test]
fn csharp_adds_usings_and_members_inside_a_namespace() {
    let merged = two_way(
        "csharp",
        "namespace A.B\n{\n    using System;\n    using System.Text;\n\n    public class C\n    {\n        public int M(int a) => a;\n        public int M(string a) => 0;\n        public int P { get; set; }\n    }\n}\n",
        "namespace A.B\n{\n    using System;\n\n    public class C\n    {\n        public int M(int value) => value + 1;\n    }\n}\n",
    );
    assert_eq!(
        merged,
        "namespace A.B\n{\n    using System;\n    using System.Text;\n\n    public class C\n    {\n        public int M(int value) => value + 1;\n        public int M(string a) => 0;\n        public int P { get; set; }\n    }\n}\n"
    );
}

#[test]
fn csharp_a_using_goes_above_the_types() {
    let merged = two_way(
        "csharp",
        "using System;\n\npublic class A {}\n",
        "public class A {}\npublic class B {}\n",
    );
    assert_eq!(merged, "using System;\n\npublic class A {}\npublic class B {}\n");
}

#[test]
fn java_merges_members_by_signature() {
    let merged = two_way(
        "java",
        "package a;\n\nimport java.util.List;\nimport java.util.Map;\n\npublic class G {\n  private int a, b;\n\n  public G(String name) {}\n\n  public G() {}\n\n  int m(int x) { return x; }\n\n  int m(int... x) { return 0; }\n}\n",
        "package a;\n\nimport java.util.List;\n\npublic class G {\n  private int a;\n\n  public G(String title) {}\n\n  int m(int y) { return y + 1; }\n}\n",
    );
    assert_eq!(
        merged,
        "package a;\n\nimport java.util.List;\nimport java.util.Map;\n\npublic class G {\n  private int a;\n\n  public G(String title) {}\n\n  public G() {}\n\n  int m(int y) { return y + 1; }\n\n  int m(int... x) { return 0; }\n}\n"
    );
}

#[test]
fn java_never_imports_one_simple_name_twice() {
    let destination = "import java.util.List;\n\nclass A {}\n";
    let template = "import java.awt.List;\nimport java.util.Set;\n\nclass A {}\n";
    assert_eq!(
        two_way("java", template, destination),
        "import java.util.Set;\n\nimport java.util.List;\n\nclass A {}\n"
    );
}

#[test]
fn both_sides_add_a_member_to_one_class() {
    for (language, base) in [
        ("java", "class A {\n  int f() { return 1; }\n}\n"),
        ("csharp", "class A {\n  int f() { return 1; }\n}\n"),
        ("cpp", "class A {\n  int f() { return 1; }\n};\n"),
    ] {
        let add = |name: &str| {
            base.replace(
                "return 1; }\n",
                &format!("return 1; }}\n  int {name}() {{ return 2; }}\n"),
            )
        };
        let merged = three_way(language, base, &add("g"), &add("h"));
        assert_eq!(
            merged,
            base.replace(
                "return 1; }\n",
                "return 1; }\n  int g() { return 2; }\n  int h() { return 2; }\n"
            ),
            "{language}"
        );
    }
}

#[test]
fn a_header_the_grammar_rejects_is_refused_or_merged_as_text() {
    let header = "#ifdef __cplusplus\nextern \"C\" {\n#endif\n\nint f(void);\n\n#ifdef __cplusplus\n}\n#endif\n";
    assert!(!merge_generic_tslp(header, header, "c", None).ok);
    let ours = header.replace("int f(void);\n", "int f(void);\nint g(void);\n");
    let result = merge_generic_tslp_three_way(header, &ours, header, "c", None);
    assert_eq!(result.output.as_deref(), Some(ours.as_str()));
    assert!(!result.diagnostics.is_empty());
}

#[test]
fn an_addition_below_a_file_header_keeps_the_blank_line_under_the_header() {
    let added = "int added(void) { return 1; }\n";
    let more = "int more(void) { return 1; }\n";
    let kept = "static int z(void) { return 1; }\n";
    for header in ["/* lic */\n\n", "/* a */\n\n/* b */\n\n", "/* lic */\n\n\n"] {
        for below in ["", "// z\n"] {
            let destination = format!("{header}{below}{kept}");
            for language in ["c", "cpp"] {
                let expected = format!("{header}{added}\n{below}{kept}");
                assert_eq!(two_way(language, added, &destination), expected);
                assert_eq!(two_way(language, added, &expected), expected);
                let two = format!("{added}\n{more}");
                let expected = format!("{header}{added}\n{more}\n{below}{kept}");
                assert_eq!(two_way(language, &two, &destination), expected);
            }
        }
    }
    // An addition below a header of its own brings the gap it has.
    let merged = two_way("c", &format!("/* t */\n\n{added}"), &format!("/* lic */\n\n{kept}"));
    assert_eq!(merged, format!("/* lic */\n\n{added}\n{kept}"));
    // CRLF files keep their line ends.
    let crlf = |text: String| text.replace('\n', "\r\n");
    let merged = two_way("c", &crlf(added.into()), &crlf(format!("/* lic */\n\n{kept}")));
    assert_eq!(merged, crlf(format!("/* lic */\n\n{added}\n{kept}")));
    // A comment that belongs to the child stays with it, and moves no gap.
    let documented = format!("// z\n{kept}");
    let merged = two_way("c", added, &documented);
    assert_eq!(merged, format!("{added}{documented}"));
}

#[test]
fn c_functions_are_keyed_by_name_without_overloads() {
    let base = "int f(int a) {\n  return a;\n}\n";
    let ours = "int f(long a) {\n  return a;\n}\n";
    let theirs = "int f(char a) {\n  return a;\n}\n";
    let result = merge_generic_tslp_three_way(base, ours, theirs, "c", None);
    assert!(
        !result.conflicts.is_empty(),
        "C has no overloads; conflicting param types must conflict"
    );

    let merged =
        two_way("c", "int f(int a) {\n  return a;\n}\n", "int f(long a) {\n  return a;\n}\n");
    assert_eq!(merged, "int f(long a) {\n  return a;\n}\n");
}

#[test]
fn cpp_implicit_private_section_keeps_members_private() {
    let merged =
        two_way("cpp", "class A {\npublic:\n  int f();\n};\n", "class A {\n  int x;\n};\n");
    assert_eq!(merged, "class A {\n  int x;\npublic:\n  int f();\n};\n");

    let merged = two_way(
        "cpp",
        "class A {\npublic:\n  int d();\n  int b();\n};\n",
        "class A {\n  int d();\n};\n",
    );
    assert_eq!(merged, "class A {\n  int d();\npublic:\n  int b();\n};\n");
}

#[test]
fn duplicate_type_and_signature_names_do_not_double_declare() {
    // Java: class A + interface A, varargs vs array.
    assert_eq!(two_way("java", "interface A {}\n", "class A {}\n"), "class A {}\n");
    assert_eq!(
        two_way(
            "java",
            "class A {\n  void g(int... x) {}\n}\n",
            "class A {\n  void g(int[] x) {}\n}\n"
        ),
        "class A {\n  void g(int[] x) {}\n}\n"
    );

    // C#: class A + interface A.
    assert_eq!(two_way("csharp", "interface A {}\n", "class A {}\n"), "class A {}\n");

    // C++: struct A + class A, east-const vs west-const constructors.
    assert_eq!(
        two_way("cpp", "struct A {\n  int x;\n};\n", "class A {\n  int y;\n};\n"),
        "class A {\n  int y;\n};\n"
    );
    assert_eq!(
        two_way(
            "cpp",
            "class A {\npublic:\n  A(const A& other);\n};\n",
            "class A {\npublic:\n  A(A const& other);\n};\n"
        ),
        "class A {\npublic:\n  A(A const& other);\n};\n"
    );

    // C: typedef struct P {...} P; + struct P {...};
    assert_eq!(
        two_way("c", "typedef struct P {\n  int x;\n} P;\n", "struct P {\n  int y;\n};\n"),
        "struct P {\n  int y;\n};\n"
    );
}

#[test]
fn java_static_initializers_match_by_content() {
    let merged = two_way(
        "java",
        "class A {\n  static { a(); }\n  static { b(); }\n}\n",
        "class A {\n  static { b(); }\n}\n",
    );
    assert_eq!(merged, "class A {\n  static { a(); }\n  static { b(); }\n}\n");
}

#[test]
fn three_way_imports_land_above_declarations_in_java_and_csharp() {
    let java =
        three_way("java", "class A {}\n", "class B {}\nclass A {}\n", "import x.Y;\nclass A {}\n");
    assert_eq!(java, "import x.Y;\nclass B {}\nclass A {}\n");

    let csharp = three_way(
        "csharp",
        "class A {}\n",
        "class B {}\nclass A {}\n",
        "using System;\nclass A {}\n",
    );
    assert_eq!(csharp, "using System;\nclass B {}\nclass A {}\n");
}

#[test]
fn conforms_to_the_shared_merge_fixtures() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures");
    let mut cases = 0;
    for language in ["c", "cpp", "csharp", "java"] {
        for entry in std::fs::read_dir(root.join(language).join("slice-104-merge")).unwrap() {
            let path = entry.unwrap().path();
            let fixture: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let text = |name: &str| fixture[name].as_str().unwrap();
            let result = merge_generic_tslp(text("template"), text("destination"), language, None);
            let expected = &fixture["expected"];
            assert_eq!(result.ok, expected["ok"], "{}", path.display());
            assert_eq!(result.output.as_deref(), expected["output"].as_str(), "{}", path.display());
            if let Some(diagnostics) = expected["diagnostics"].as_array() {
                for (actual, expected) in result.diagnostics.iter().zip(diagnostics) {
                    let actual = serde_json::to_value(actual).unwrap();
                    assert_eq!(actual["category"], expected["category"], "{}", path.display());
                }
            }
            cases += 1;
        }
    }
    assert!(cases >= 16);
}

#[test]
fn java_initializers_changed_on_both_sides_conflict() {
    let class = |body: &str| format!("class A {{\n{body}  int k;\n}}\n");
    let base = class("  static { a(); }\n");
    let ours = class("  static { b(); }\n");
    for theirs in [class("  static { c(); }\n"), class("")] {
        let result = merge_generic_tslp_three_way(&base, &ours, &theirs, "java", None);
        assert!(!result.conflicts.is_empty(), "{:?}", result.output);
    }
    let theirs = base.replace("int k;", "int k;\n  int z;");
    assert_eq!(
        three_way("java", &base, &ours, &theirs),
        ours.replace("int k;", "int k;\n  int z;")
    );
}
