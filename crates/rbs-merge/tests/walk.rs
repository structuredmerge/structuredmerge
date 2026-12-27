//! The RBS profile over the tree-sitter tree.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::MergeNode;
use rbs_merge::profile::RBS_PROFILE;
use tree_haver::ParserRequest;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "rbs".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &RBS_PROFILE)
}

#[test]
fn the_walk_merges_rbs_declarations_and_members() {
    for (texts, expected) in [
        // Each side adds a method below the last one of a class.
        (
            [
                "class A\n  def a: () -> void\nend\n",
                "class A\n  def a: () -> void\n  def b: () -> void\nend\n",
                "class A\n  def a: () -> void\n  def c: () -> void\nend\n",
            ],
            "class A\n  def a: () -> void\n  def b: () -> void\n  def c: () -> void\nend\n",
        ),
        // Each side adds a declaration at the end of the file.
        (
            ["class A\nend\n", "class A\nend\n\nclass B\nend\n", "class A\nend\n\nmodule C\nend\n"],
            "class A\nend\n\nclass B\nend\n\nmodule C\nend\n",
        ),
        // A class in a module is descended into: one side changes a method,
        // the other adds one with its comment.
        (
            [
                "module M\n  class A\n    def a: () -> void\n  end\nend\n",
                "module M\n  class A\n    def a: (String) -> void\n  end\nend\n",
                "module M\n  class A\n    def a: () -> void\n\n    # b\n    def b: () -> Integer\n  end\nend\n",
            ],
            "module M\n  class A\n    def a: (String) -> void\n\n    # b\n    def b: () -> Integer\n  end\nend\n",
        ),
        // A singleton method and an instance method of one name are two.
        (
            [
                "class A\n  def a: () -> void\n  def self.a: () -> void\nend\n",
                "class A\n  def a: () -> Integer\n  def self.a: () -> void\nend\n",
                "class A\n  def a: () -> void\n  def self.a: () -> String\nend\n",
            ],
            "class A\n  def a: () -> Integer\n  def self.a: () -> String\nend\n",
        ),
        // One side removes a method with its comment, the other changes
        // an attribute and adds an include.
        (
            [
                "class A\n  attr_reader n: String\n\n  # old\n  def old: () -> void\n\n  def keep: () -> void\nend\n",
                "class A\n  attr_reader n: String\n\n  def keep: () -> void\nend\n",
                "class A\n  include Comparable\n  attr_reader n: Symbol\n\n  # old\n  def old: () -> void\n\n  def keep: () -> void\nend\n",
            ],
            "class A\n  include Comparable\n  attr_reader n: Symbol\n\n  def keep: () -> void\nend\n",
        ),
        // Constants, type aliases, globals and interfaces are keyed too.
        (
            [
                "V: String\ntype id = Integer\n$glob: Integer\ninterface _E\n  def each: () -> void\nend\n",
                "V: Symbol\ntype id = Integer\n$glob: Integer\ninterface _E\n  def each: () -> void\n  def size: () -> Integer\nend\n",
                "V: String\ntype id = Integer | String\n$glob: Float\ninterface _E\n  def each: () -> void\nend\n",
            ],
            "V: Symbol\ntype id = Integer | String\n$glob: Float\ninterface _E\n  def each: () -> void\n  def size: () -> Integer\nend\n",
        ),
        // An overloaded method on several lines is one member.
        (
            [
                "class A\n  def a: () -> void\n       | (String) -> void\n  def z: () -> void\nend\n",
                "class A\n  def a: () -> void\n       | (String) -> void\n       | (Integer) -> void\n  def z: () -> void\nend\n",
                "class A\n  def a: () -> void\n       | (String) -> void\n  def z: () -> Integer\nend\n",
            ],
            "class A\n  def a: () -> void\n       | (String) -> void\n       | (Integer) -> void\n  def z: () -> Integer\nend\n",
        ),
    ] {
        let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
        assert_eq!(
            merged.outcome,
            ThreeWayMergeOutcome::Clean,
            "{texts:?} {:?} {:?}",
            merged.conflicts,
            merged.diagnostics
        );
        assert_eq!(merged.output.as_deref(), Some(expected), "{:?}", merged.diagnostics);
    }
}

#[test]
fn an_rbs_conflict_is_the_method_both_sides_changed() {
    let merged = merge_text(
        &tree,
        "class A\n  def a: () -> void\n  def b: () -> void\nend\n",
        "class A\n  def a: () -> Integer\n  def b: () -> void\n  def c: () -> void\nend\n",
        "class A\n  def a: () -> String\n  def b: () -> Symbol\nend\n",
    );
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(merged.conflicts.len(), 1, "{:?}", merged.conflicts);
    assert_eq!(merged.conflicts[0].path, "/class:A/def:a");
}

#[test]
fn an_rbs_template_adds_what_the_destination_lacks() {
    assert_eq!(
        merge_text_two_way(
            &tree,
            "class A\n  def a: () -> void\n  def b: () -> void\nend\n\nclass B\nend\n",
            "class A\n  def a: () -> Integer\nend\n",
        )
        .as_deref(),
        Ok("class A\n  def a: () -> Integer\n  def b: () -> void\nend\n\nclass B\nend\n")
    );
}

#[test]
fn both_sides_can_add_the_first_member_of_a_declaration() {
    for header in ["class A", "class A[T] < B[T]", "module M[T] : _I[T]", "interface _I[T]"] {
        let base = format!("{header}\nend\n");
        let ours = format!("{header}\n  def a: () -> void\nend\n");
        let theirs = format!("{header}\n  def b: () -> void\nend\n");
        let expected = format!("{header}\n  def a: () -> void\n  def b: () -> void\nend\n");
        let merged = merge_text(&tree, &base, &ours, &theirs);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{header}: {:?}", merged.conflicts);
        assert_eq!(merged.output.as_deref(), Some(expected.as_str()), "{header}");
    }
}
