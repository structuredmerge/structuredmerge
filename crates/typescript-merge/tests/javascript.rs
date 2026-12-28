//! JavaScript through the TypeScript profile.

use ast_merge::merge_profile::{language_pack_tree, merge_profile_two_way};
use typescript_merge::profile::TYPESCRIPT_PROFILE;

fn merge(template: &str, destination: &str) -> ast_merge::MergeResult<String> {
    let tree = |source: &str| language_pack_tree("javascript", &TYPESCRIPT_PROFILE, source);
    merge_profile_two_way(&tree, template, destination)
}

#[test]
fn conforms_to_the_shared_merge_fixtures() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/javascript/slice-104-merge");
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        let fixture: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let text = |name: &str| fixture[name].as_str().unwrap();
        let result = merge(text("template"), text("destination"));
        assert_eq!(result.ok, fixture["expected"]["ok"], "{}", path.display());
        assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    }
}

#[test]
fn a_getter_a_setter_and_a_static_method_are_different_members() {
    let template = "class A {\n  get v() {}\n  set v(a) {}\n  static m() {}\n  #p = 1;\n}\n";
    let result = merge(template, "class A {\n  get v() {}\n  m() {}\n  #p = 2;\n}\n");
    assert_eq!(
        result.output.as_deref(),
        Some("class A {\n  get v() {}\n  set v(a) {}\n  static m() {}\n  m() {}\n  #p = 2;\n}\n")
    );
}

#[test]
fn an_addition_below_a_file_header_keeps_the_blank_line_under_the_header() {
    let result = merge("function added() {}\n", "/* lic */\n\nfunction z() {}\n");
    assert_eq!(
        result.output.as_deref(),
        Some("/* lic */\n\nfunction added() {}\n\nfunction z() {}\n")
    );
}

#[test]
fn duplicate_js_bindings_and_default_exports_do_not_double_declare() {
    assert_eq!(
        merge("const f = 1;\n", "function f() {}\n").output.as_deref(),
        Some("function f() {}\n")
    );
    assert_eq!(
        merge("export default function a() {}\n", "export default function b() {}\n")
            .output
            .as_deref(),
        Some("export default function b() {}\n")
    );
}

#[test]
fn a_static_field_is_not_the_field_of_the_same_name() {
    let result = merge("class A {\n  static x = 1;\n}\n", "class A {\n  x = 2;\n}\n");
    assert_eq!(result.output.as_deref(), Some("class A {\n  static x = 1;\n  x = 2;\n}\n"));
}
