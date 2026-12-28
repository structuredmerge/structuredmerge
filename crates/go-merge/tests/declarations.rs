//! A Go file declares a name once, alone or in a parenthesised block.

use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::MergeNode;
use go_merge::profile::GO_PROFILE;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&tree_haver::ParserRequest {
        source: source.to_owned(),
        language: "go".to_owned(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &GO_PROFILE)
}

fn two_way(template: &str, destination: &str) -> String {
    merge_text_two_way(&tree, template, destination).unwrap()
}

#[test]
fn a_declaration_pairs_with_its_copy_in_a_block() {
    for (template, destination, expected) in [
        (
            "package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n",
            "package p\n\nimport \"os\"\n",
            "package p\n\nimport (\n\t\"fmt\"\n)\n\nimport \"os\"\n",
        ),
        (
            "package p\n\nimport \"os\"\n",
            "package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n",
            "package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n",
        ),
        (
            "package p\n\nvar (\n\ta = 1\n\tb = 2\n)\n",
            "package p\n\nvar a = 9\n",
            "package p\n\nvar (\n\tb = 2\n)\n\nvar a = 9\n",
        ),
        (
            "package p\n\ntype T int\n",
            "package p\n\ntype (\n\tT = string\n)\n",
            "package p\n\ntype (\n\tT = string\n)\n",
        ),
        (
            "package p\n\nconst A = 1\n",
            "package p\n\nconst (\n\tA = 2\n)\n",
            "package p\n\nconst (\n\tA = 2\n)\n",
        ),
        (
            "package p\n\nvar b = 1\n",
            "package p\n\nvar a, b = 1, 2\n",
            "package p\n\nvar a, b = 1, 2\n",
        ),
        ("package p\n\nvar f = 1\n", "package p\n\nfunc f() {}\n", "package p\n\nfunc f() {}\n"),
    ] {
        assert_eq!(two_way(template, destination), expected);
    }
}

#[test]
fn names_that_may_repeat_are_all_kept() {
    for (template, destination) in [
        ("package p\n\nvar _ I = A{}\n", "package p\n\nvar (\n\t_ I = B{}\n)\n"),
        ("package p\n\nvar x = 1\n", "package p\n\nfunc f() {\n\tvar x = 2\n\t_ = x\n}\n"),
    ] {
        let merged = two_way(template, destination);
        assert!(merged.contains(template.rsplit("\n\n").next().unwrap().trim()), "{merged}");
    }
}

#[test]
fn both_sides_adding_one_declaration_add_it_once() {
    let base = "package p\n\nfunc f() {}\n";
    let ours = "package p\n\nimport \"os\"\n\nfunc f() {}\n";
    let theirs = "package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n\nfunc f() {}\n";
    let merged = merge_text(&tree, base, ours, theirs);
    let output = merged.output.unwrap();
    assert!(merged.conflicts.is_empty(), "{output}");
    assert_eq!(output.matches("\"os\"").count(), 1, "{output}");
    assert_eq!(output.matches("\"fmt\"").count(), 1, "{output}");

    let ours = "package p\n\nconst A = 1\n\nfunc f() {}\n";
    let same = "package p\n\nconst (\n\tA = 1\n)\n\nfunc f() {}\n";
    let merged = merge_text(&tree, base, ours, same);
    assert!(merged.conflicts.is_empty());
    assert_eq!(merged.output.unwrap().matches("A = 1").count(), 1);

    let other = "package p\n\nconst (\n\tA = 2\n)\n\nfunc f() {}\n";
    assert!(!merge_text(&tree, base, ours, other).conflicts.is_empty());
}

#[test]
fn three_way_go_import_lands_above_added_function() {
    let base = "package p\n\nfunc A() {}\n";
    let ours = "package p\n\nfunc B() {}\n\nfunc A() {}\n";
    let theirs = "package p\n\nimport \"fmt\"\n\nfunc A() {}\n";
    let merged = merge_text(&tree, base, ours, theirs);
    assert!(merged.conflicts.is_empty(), "{:?}", merged.conflicts);
    let output = merged.output.unwrap();
    assert!(output.find("import \"fmt\"").unwrap() < output.find("func B()").unwrap(), "{output}");
}

#[test]
fn const_block_without_iota_prunes_known_constants_and_keeps_new_ones() {
    let merged =
        two_way("package p\n\nconst (\n\ta = 1\n\td = 1\n)\n", "package p\n\nconst a = 2\n");
    assert!(merged.contains("d = 1"), "{merged}");
    assert!(merged.contains("const a = 2"), "{merged}");
    assert_eq!(merged.matches("a =").count(), 1, "{merged}");
}

#[test]
fn a_block_the_destination_already_holds_leaves_the_rest_of_the_template() {
    let merged = two_way(
        "package p\n\nvar (\n\ta = 1\n)\n\nvar (\n\tb = 1\n)\n\nfunc New() {}\n",
        "package p\n\nvar a = 2\n",
    );
    assert_eq!(merged, "package p\n\nvar (\n\tb = 1\n)\n\nfunc New() {}\n\nvar a = 2\n");
}

#[test]
fn an_import_declares_its_alias() {
    let destination = "package p\n\nfunc f() {}\n";
    assert_eq!(two_way("package p\n\nimport f \"fmt\"\n", destination), destination);
}
