//! The YAML profile over the tree-sitter tree.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::MergeNode;
use tree_haver::ParserRequest;
use yaml_merge::profile::YAML_PROFILE;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "yaml".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &YAML_PROFILE)
}

#[test]
fn the_walk_merges_yaml_through_the_tree_sitter_tree() {
    for (texts, expected) in [
        (["a: one\n", "a: one\nb: two\n", "a: three\n"], "a: three\nb: two\n"),
        // Nested mappings are descended into, to any depth.
        (
            [
                "a:\n  b: 1\n  c: 2\nd: 4\n",
                "a:\n  b: 10\n  c: 2\nd: 4\n",
                "a:\n  b: 1\n  c: 20\n  e: 5\nd: 4\nf: 6\n",
            ],
            "a:\n  b: 10\n  c: 20\n  e: 5\nd: 4\nf: 6\n",
        ),
        // Comments travel with the entry below them or stay on its line.
        (
            [
                "# head\na: 1 # one\nb: 2\n",
                "# head\na: 1 # one\nb: 3\n",
                "# head\n\n# new\nz: 0\na: 1 # one\nb: 2\n",
            ],
            "# head\n\n# new\nz: 0\na: 1 # one\nb: 3\n",
        ),
        // A flow mapping on one line is text, merged by word.
        (["a: {x: 1, y: 2}\n", "a: {x: 3, y: 2}\n", "a: {x: 1, y: 4}\n"], "a: {x: 3, y: 4}\n"),
        // A sequence is text, merged by line.
        (
            ["l:\n  - a\n  - b\n", "l:\n  - a\n  - b\n  - c\n", "l:\n  - z\n  - a\n  - b\n"],
            "l:\n  - z\n  - a\n  - b\n  - c\n",
        ),
        (["---\na: 1\n", "---\na: 2\n", "---\na: 1\nb: 2\n"], "---\na: 2\nb: 2\n"),
        // A key written twice pairs by occurrence.
        (["a: one\n", "a: one\na: two\n", "a: three\n"], "a: three\na: two\n"),
    ] {
        let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
        assert_eq!(merged.output.as_deref(), Some(expected));
    }
    let conflict =
        merge_text(&tree, "a:\n  b: 1\nc: 1\n", "a:\n  b: 2\nc: 1\n", "a:\n  b: 3\nc: 2\n");
    assert_eq!(conflict.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(conflict.conflicts[0].path, "/key:a/key:b");
}

#[test]
fn the_walk_adds_what_a_yaml_template_brings() {
    // The destination's values and comments stand; the template's entries
    // it lacks are added, inside the mapping they belong to.
    assert_eq!(
        merge_text_two_way(&tree, "a: 1\nb: 2\n", "b: 3\nc: 4\n").as_deref(),
        Ok("a: 1\nb: 3\nc: 4\n")
    );
    assert_eq!(
        merge_text_two_way(&tree, "# t\na:\n  x: 1\n  y: 2\n", "# d\na:\n  y: 5\n  z: 6\nq: 1\n")
            .as_deref(),
        Ok("# d\na:\n  x: 1\n  y: 5\n  z: 6\nq: 1\n")
    );
}

#[test]
fn yaml_template_populates_empty_destination_and_aligns_mismatched_indentation() {
    assert_eq!(merge_text_two_way(&tree, "a: 1\n", "").as_deref(), Ok("a: 1\n"));
    assert_eq!(
        merge_text_two_way(&tree, "a:\n  l:\n    - x\n", "a:\n    k: 1\n").as_deref(),
        Ok("a:\n    l:\n      - x\n    k: 1\n")
    );
}

#[test]
fn yaml_three_way_merges_cleanly_when_ours_lacks_final_newline() {
    let merged =
        merge_text(&tree, "stable: true\n", "stable: true\nours: 1", "stable: true\ntheirs: 2\n");
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
    assert_eq!(merged.output.as_deref(), Some("stable: true\nours: 1\ntheirs: 2\n"));
}

#[test]
fn yaml_template_adds_missing_block_and_flow_sequence_items() {
    assert_eq!(
        merge_text_two_way(&tree, "l:\n  - x\n  - z\n", "l:\n  - x\n  - y\n").as_deref(),
        Ok("l:\n  - x\n  - z\n  - y\n")
    );
    assert_eq!(merge_text_two_way(&tree, "l: [x, z]\n", "l: [x]\n").as_deref(), Ok("l: [x, z]\n"));
}

#[test]
fn yaml_block_sequence_of_mappings_does_not_bleed_lines_across_items() {
    let template = "\
updates:
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
";
    let destination = "\
updates:
  - package-ecosystem: bundler
    directory: /
    schedule:
      interval: daily
";
    let merged = merge_text_two_way(&tree, template, destination).unwrap();
    assert!(merged.contains("package-ecosystem: github-actions"), "{merged}");
    assert!(merged.contains("package-ecosystem: bundler"), "{merged}");
    assert!(merged.contains("interval: weekly"), "{merged}");
    assert!(merged.contains("interval: daily"), "{merged}");
    assert_eq!(merged.matches("schedule:").count(), 2, "{merged}");
}
