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

#[test]
fn a_grouped_import_is_added_without_the_names_already_imported() {
    for (template, destination, added) in [
        ("use a::{A, B};\n", "use a::A;\n", "use a::{B};\n"),
        ("use a::{\n    A,\n    B,\n};\n", "use a::B;\n", "use a::{\n    A,\n};\n"),
        ("use a::{fmt, io::{Read}};\n", "use a::io::Read;\n", "use a::{fmt};\n"),
        (
            "use a::{fmt, io::{self, Read, Write}};\n",
            "use a::io::Read;\n",
            "use a::{fmt, io::{self, Write}};\n",
        ),
        ("use a::{A, B};\n", "use b::{A, B};\n", ""),
        ("use a::{A, B};\n", "enum T { A }\n", "use a::{A, B};\n"),
    ] {
        assert_eq!(two_way(template, destination), format!("{added}{destination}"));
    }
}

#[test]
fn a_name_may_be_declared_under_two_conditions() {
    let unix = "#[cfg(unix)]\nuse a::X;\n";
    let windows = "#[cfg(windows)]\nuse b::X;\n";
    assert_eq!(two_way(&format!("{unix}{windows}"), unix), format!("{unix}{windows}"));
    assert_eq!(two_way(windows, "use a::X;\n"), "use a::X;\n");
    assert_eq!(two_way("#[cfg(unix)]\nuse b::X;\n", unix), unix);
}

#[test]
fn only_conditions_that_exclude_each_other_let_a_name_be_declared_twice() {
    let item = |condition: &str, path: &str| format!("#[cfg({condition})]\nuse {path};\n");
    for (one, other) in [
        ("unix", "windows"),
        ("unix", "not(unix)"),
        ("target_os = \"linux\"", "target_os = \"macos\""),
        ("any(unix, feature = \"a\")", "not(any(unix, feature = \"a\"))"),
        ("all(unix, feature = \"a\")", "windows"),
        ("\n    all(\n        unix,\n        x\n    )\n", "\n    windows\n"),
    ] {
        // Whether or not the two import one path.
        for path in ["a::X", "b::X"] {
            let (template, destination) = (item(one, path), item(other, "a::X"));
            let merged = two_way(&template, &destination);
            assert!(merged.contains(&template) && merged.contains(&destination), "{merged}");
        }
    }
    for (one, other) in [
        ("feature = \"a\"", "feature = \"b\""),
        ("feature = \"a\"", "unix"),
        ("any(unix, windows)", "windows"),
        ("unix", "target_os = \"linux\""),
    ] {
        let destination = item(other, "a::X");
        assert_eq!(two_way(&item(one, "b::X"), &destination), destination);
    }
    // The one the destination lacks is added, not a second of the one it has.
    let unix = "#[cfg(unix)]\nmod os {\n    fn a() {}\n}\n";
    let windows = "#[cfg(windows)]\nmod os {\n    fn b() {}\n}\n";
    let both = format!("{unix}{windows}");
    assert_eq!(two_way(&both, windows), both);
    assert_eq!(two_way(unix, &both), both);
}

#[test]
fn a_grouped_import_keeps_what_the_destination_does_not_import() {
    for (template, destination, added) in [
        ("use a::{self, B};\n", "use a;\n", "use a::{B};\n"),
        ("pub(crate) use a::{self, B};\n", "use a;\n", "pub(crate) use a::{B};\n"),
        ("use a::{io::{Read, *}, fmt};\n", "use a::io::Read;\n", "use a::{io::{*}, fmt};\n"),
        ("use a::{A, B, C,};\n", "use b::{B, C};\n", "use a::{A,};\n"),
        ("use a::{A, B, C};\n", "use b::{B, C};\n", "use a::{A};\n"),
        ("use a::{A, B, C,};\n", "use b::{A, B};\n", "use a::{C,};\n"),
        ("use a::{A, B, C,};\n", "use b::{A, C};\n", "use a::{B,};\n"),
        ("use a::{\n    A,\n    B,\n    C,\n};\n", "use b::{B, C};\n", "use a::{\n    A,\n};\n"),
        ("#[doc = \"{\"]\nuse a::{A, B};\n", "use b::B;\n", "#[doc = \"{\"]\nuse a::{A};\n"),
    ] {
        assert_eq!(two_way(template, destination), format!("{added}{destination}"));
    }
}
