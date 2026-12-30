//! The Markdown profile over the tree-sitter tree.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::{MergeNode, MergeShape};
use markdown_merge::profile::MARKDOWN_PROFILE;
use tree_haver::ParserRequest;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "markdown".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &MARKDOWN_PROFILE)
}

fn keys(node: &MergeNode, path: &str, out: &mut Vec<String>) {
    if let MergeShape::Group { children, .. } = &node.shape {
        for child in children {
            let Some(key) = &child.key else { continue };
            let path = format!("{path}/{key}");
            out.push(path.clone());
            keys(child, &path, out);
        }
    }
}

#[test]
fn the_tree_is_sections_by_heading() {
    let tree =
        tree("# T\n\nintro\n\n## A ##\n\n### Deep\n\na\n\n## B\n\nb\n\n[Ref]: http://x\n").unwrap();
    let mut found = Vec::new();
    keys(&tree, "", &mut found);
    assert_eq!(
        found,
        [
            "/section:T",
            "/section:T/section:A",
            "/section:T/section:A/section:Deep",
            "/section:T/section:B",
            "/section:T/section:B/ref:[ref]",
        ]
    );
}

#[test]
fn the_walk_merges_markdown_sections_and_blocks() {
    for (texts, expected) in [
        // One side changes a paragraph, the other the heading-adjacent
        // paragraph of the next section.
        (
            [
                "# T\n\nintro\n\n## A\n\na\n\n## B\n\nb\n",
                "# T\n\nintro!\n\n## A\n\na\n\n## B\n\nb\n",
                "# T\n\nintro\n\n## A\n\na2\n\n## B\n\nb\n",
            ],
            "# T\n\nintro!\n\n## A\n\na2\n\n## B\n\nb\n",
        ),
        // One side removes a section, the other edits the one after it and
        // adds a section at the end.
        (
            [
                "# T\n\n## A\n\na\n\n## B\n\nb\n",
                "# T\n\n## B\n\nb\n",
                "# T\n\n## A\n\na\n\n## B\n\nb2\n\n## C\n\nc\n",
            ],
            "# T\n\n## B\n\nb2\n\n## C\n\nc\n",
        ),
        // One side adds a section between two, the other appends a
        // paragraph to the section above the new one.
        (
            [
                "# T\n\n## A\n\na\n\n## C\n\nc\n",
                "# T\n\n## A\n\na\n\n## B\n\nb\n\n## C\n\nc\n",
                "# T\n\n## A\n\na\n\nmore\n\n## C\n\nc\n",
            ],
            "# T\n\n## A\n\na\n\nmore\n\n## B\n\nb\n\n## C\n\nc\n",
        ),
        // A subsection is descended into.
        (
            [
                "# T\n\n## A\n\n### X\n\nx\n\n### Y\n\ny\n",
                "# T\n\n## A\n\n### X\n\nx1\n\n### Y\n\ny\n",
                "# T\n\n## A\n\n### X\n\nx\n\n### Y\n\ny1\n",
            ],
            "# T\n\n## A\n\n### X\n\nx1\n\n### Y\n\ny1\n",
        ),
        // Front matter and a code block are blocks of their own.
        (
            [
                "---\nt: 1\n---\n\n# T\n\n```sh\nrun\n```\n\nend\n",
                "---\nt: 2\n---\n\n# T\n\n```sh\nrun\n```\n\nend\n",
                "---\nt: 1\n---\n\n# T\n\n```sh\nrun --now\n```\n\nend\n",
            ],
            "---\nt: 2\n---\n\n# T\n\n```sh\nrun --now\n```\n\nend\n",
        ),
        // Each side adds an item to a different end of a list.
        (
            [
                "# T\n\n- a\n- b\n- c\n",
                "# T\n\n- 0\n- a\n- b\n- c\n",
                "# T\n\n- a\n- b\n- c\n- d\n",
            ],
            "# T\n\n- 0\n- a\n- b\n- c\n- d\n",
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
fn a_markdown_conflict_is_inside_the_section_both_sides_changed() {
    let merged = merge_text(
        &tree,
        "# T\n\n## A\n\na\n\n## B\n\nb\n",
        "# T\n\n## A\n\nours\n\n## B\n\nb2\n",
        "# T\n\n## A\n\ntheirs\n\n## B\n\nb\n",
    );
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(merged.conflicts.len(), 1, "{:?}", merged.conflicts);
    assert_eq!(merged.conflicts[0].path, "/section:T/section:A");
}

#[test]
fn a_markdown_template_adds_the_sections_the_destination_lacks() {
    assert_eq!(
        merge_text_two_way(
            &tree,
            "# T\n\n## A\n\ntemplate a\n\n## B\n\nb\n",
            "# T\n\n## A\n\nmine\n",
        )
        .as_deref(),
        Ok("# T\n\n## A\n\nmine\n\n## B\n\nb\n")
    );
}

#[test]
fn link_reference_definitions_are_unique_across_sections() {
    let template = "# Project\n\n## Introduction\n\nTemplate introduction.\n\n## Template-only section\n\nTemplate content.\n\n[shared]: https://template.example/shared\n[template-only]: https://template.example/only\n";
    let destination = "# Project\n\n[shared]: https://destination.example/shared\n\n## Introduction\n\nDestination introduction.\n";
    let merged = merge_text_two_way(&tree, template, destination).unwrap();
    assert_eq!(merged.matches("[shared]:").count(), 1, "{merged}");
    assert!(merged.contains("[shared]: https://destination.example/shared"), "{merged}");
    assert!(merged.contains("[template-only]: https://template.example/only"), "{merged}");
    assert!(merged.contains("Template content.\n\n[template-only]:"), "{merged}");
    assert!(merged.contains("## Template-only section"), "{merged}");
}

#[test]
fn different_top_level_titles_keep_a_blank_line_between_sections() {
    let template = "# Template Name\n\nx\n\n## Install\n\ni\n";
    let destination = "# My Name\n\ny\n\n## Usage\n\nu\n";
    let merged = merge_text_two_way(&tree, template, destination).unwrap();
    assert_eq!(
        merged,
        "# Template Name\n\nx\n\n## Install\n\ni\n\n# My Name\n\ny\n\n## Usage\n\nu\n"
    );
}

#[test]
fn double_blank_line_above_next_section_stays_above_inserted_section() {
    let template = "# Title\n\ntemplate body\n\n# Added\n\n<!-- retained incoming comment -->\nnew section\n\n# Last\n\ntemplate ending\n";
    let destination = "# Title\n\ncurrent body\n\n\n# Last\n\ncurrent ending";
    let merged = merge_text_two_way(&tree, template, destination).unwrap();
    assert_eq!(
        merged,
        "# Title\n\ncurrent body\n\n\n# Added\n\n<!-- retained incoming comment -->\nnew section\n\n# Last\n\ncurrent ending"
    );
}

#[test]
fn a_new_section_is_added_without_the_link_definition_the_destination_has() {
    let destination = "# A\n\n## K\n\nk [foo]\n\n[foo]: http://b\n";
    assert_eq!(
        merge_text_two_way(
            &tree,
            "# A\n\n## L\n\nintro\n\n[foo]: http://a\n\n## K\n\nk\n",
            destination
        )
        .as_deref(),
        Ok("# A\n\n## L\n\nintro\n\n## K\n\nk [foo]\n\n[foo]: http://b\n")
    );
    // A heading alone brings nothing.
    assert_eq!(
        merge_text_two_way(&tree, "# A\n\n## L\n\n[foo]: http://a\n\n## K\n\nk\n", destination)
            .as_deref(),
        Ok(destination)
    );
}
