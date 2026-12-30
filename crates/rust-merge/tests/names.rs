//! What Rust items declare in the type and value namespaces.

use ast_merge::merge_profile::merge_language_pack_two_way;
use rust_merge::profile::RUST_PROFILE;

fn two_way(template: &str, destination: &str) -> String {
    let result = merge_language_pack_two_way("rust", &RUST_PROFILE, template, destination);
    assert!(result.ok && result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.output.unwrap()
}

#[test]
fn a_name_is_declared_once_in_each_namespace() {
    for (template, destination) in [
        ("fn Item() {}\n", "struct Item;\n"),
        ("fn Item() {}\n", "struct Item(u8);\n"),
        ("struct Item;\n", "enum Item { A }\n"),
        ("const A: u8 = 1;\n", "static A: u8 = 1;\n"),
    ] {
        assert_eq!(two_way(template, destination), destination);
    }
    // A type and a value may share a name.
    for (template, destination) in [
        ("fn item() {}\n", "struct item { a: u8 }\n"),
        ("const Item: u8 = 1;\n", "type Item = u8;\n"),
    ] {
        assert_eq!(two_way(template, destination), format!("{template}{destination}"));
    }
}
