//! The JSON profile over the tree-sitter tree.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::{MergeMode, MergeNode, MergeSources, merge_trees};
use json_merge::profile::JSON_PROFILE;
use tree_haver::ParserRequest;

fn tree_of(language: &str, source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: language.to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &JSON_PROFILE)
}

fn tree(source: &str) -> Result<MergeNode, String> {
    tree_of("json", source)
}

fn json5(source: &str) -> Result<MergeNode, String> {
    tree_of("json5", source)
}

#[test]
fn the_walk_merges_json_members_and_places_their_commas() {
    for (texts, expected) in [
        // Each side adds a member below the last one: both are kept, and the
        // comma goes between them.
        (
            [
                "{\n  \"a\": 1\n}\n",
                "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
                "{\n  \"a\": 1,\n  \"c\": 3\n}\n",
            ],
            "{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}\n",
        ),
        // One side removes the last member, the other changes the one above
        // it: the member that is now last has no comma.
        (
            [
                "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
                "{\n  \"a\": 1\n}\n",
                "{\n  \"a\": 9,\n  \"b\": 2\n}\n",
            ],
            "{\n  \"a\": 9\n}\n",
        ),
        // One side adds below the last member, the other changes it.
        (
            ["{\n  \"a\": 1\n}\n", "{\n  \"a\": 1,\n  \"b\": 2\n}\n", "{\n  \"a\": 7\n}\n"],
            "{\n  \"a\": 7,\n  \"b\": 2\n}\n",
        ),
        // Nested objects are descended into, to any depth.
        (
            [
                "{\n  \"a\": {\n    \"x\": 1\n  },\n  \"z\": 0\n}\n",
                "{\n  \"a\": {\n    \"x\": 1,\n    \"y\": 2\n  },\n  \"z\": 0\n}\n",
                "{\n  \"a\": {\n    \"x\": 5,\n    \"w\": 3\n  },\n  \"z\": 1\n}\n",
            ],
            "{\n  \"a\": {\n    \"x\": 5,\n    \"y\": 2,\n    \"w\": 3\n  },\n  \"z\": 1\n}\n",
        ),
        // An array's elements are ordered: one side appends, the other
        // changes an element.
        (
            [
                "{\n  \"l\": [\n    \"a\",\n    \"b\"\n  ]\n}\n",
                "{\n  \"l\": [\n    \"a\",\n    \"b\",\n    \"c\"\n  ]\n}\n",
                "{\n  \"l\": [\n    \"z\",\n    \"a\",\n    \"b\"\n  ]\n}\n",
            ],
            "{\n  \"l\": [\n    \"z\",\n    \"a\",\n    \"b\",\n    \"c\"\n  ]\n}\n",
        ),
        // One side appends to an array, the other removes its first element.
        (
            ["[\n  1,\n  2,\n  3\n]\n", "[\n  1,\n  2,\n  3,\n  4\n]\n", "[\n  2,\n  3\n]\n"],
            "[\n  2,\n  3,\n  4\n]\n",
        ),
        // A collection on one line is merged member by member too.
        (
            [
                "{\n  \"a\": [1, 2],\n  \"b\": 1\n}\n",
                "{\n  \"a\": [1, 2],\n  \"b\": 2\n}\n",
                "{\n  \"a\": [1, 3],\n  \"b\": 1\n}\n",
            ],
            "{\n  \"a\": [1, 3],\n  \"b\": 2\n}\n",
        ),
        // Both sides add the same member: it is added once.
        (
            [
                "{\n  \"a\": 1\n}\n",
                "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
                "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
            ],
            "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
        ),
        // The first members of an empty object, one from each side. The
        // comma between them is a copy of another.
        (
            [
                "{\n  \"o\": {\n  },\n  \"z\": 0\n}\n",
                "{\n  \"o\": {\n    \"a\": 1\n  },\n  \"z\": 0\n}\n",
                "{\n  \"o\": {\n    \"b\": 2\n  },\n  \"z\": 0\n}\n",
            ],
            "{\n  \"o\": {\n    \"a\": 1,\n    \"b\": 2\n  },\n  \"z\": 0\n}\n",
        ),
        // A comment on a member's line stays on it, after the comma the
        // member gains.
        (
            [
                "{\n  // head\n  \"a\": 1 // one\n}\n",
                "{\n  // head\n  \"a\": 1, // one\n  \"b\": 2\n}\n",
                "{\n  // head\n  \"a\": 3 // three\n}\n",
            ],
            "{\n  // head\n  \"a\": 3, // three\n  \"b\": 2\n}\n",
        ),
        // Blank lines between members are kept.
        (
            [
                "{\n  \"a\": 1,\n\n  \"b\": 2\n}\n",
                "{\n  \"a\": 1,\n\n  \"b\": 2,\n\n  \"c\": 3\n}\n",
                "{\n  \"a\": 1\n}\n",
            ],
            "{\n  \"a\": 1,\n\n  \"c\": 3\n}\n",
        ),
    ] {
        let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
        assert_eq!(merged.output.as_deref(), Some(expected));
    }
}

#[test]
fn the_walk_keeps_the_trailing_comma_a_json5_object_ends_with() {
    let merged = merge_text(
        &json5,
        "{\n  a: 1,\n}\n",
        "{\n  a: 1,\n  'b': 2,\n}\n",
        "{\n  a: 1,\n  c: [\n    1,\n  ],\n}\n",
    );
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
    assert_eq!(merged.output.as_deref(), Some("{\n  a: 1,\n  'b': 2,\n  c: [\n    1,\n  ],\n}\n"));
    // Ours ends without a comma, so the merged object does too.
    let merged =
        merge_text(&json5, "{\n  a: 1,\n}\n", "{\n  a: 1\n}\n", "{\n  a: 1,\n  b: 2,\n}\n");
    assert_eq!(merged.output.as_deref(), Some("{\n  a: 1,\n  b: 2\n}\n"));
}

#[test]
fn a_json_conflict_is_one_member_with_its_line() {
    let merged = merge_text(
        &tree,
        "{\n  \"a\": 1,\n  \"b\": 1\n}\n",
        "{\n  \"a\": 2,\n  \"b\": 1,\n  \"c\": 1\n}\n",
        "{\n  \"a\": 3,\n  \"b\": 1\n}\n",
    );
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(merged.conflicts.len(), 1);
    assert_eq!(merged.conflicts[0].path, "/key:a");
    let ours = &merged.conflicts[0].alternatives[1].regions[0];
    assert_eq!((ours.start_byte, ours.end_byte), (2, 12));
}

#[test]
fn the_walk_adds_what_a_json_template_brings() {
    // The destination's values stand; the template's members it lacks are
    // added, inside the object they belong to, with the comma they need.
    assert_eq!(
        merge_text_two_way(
            &tree,
            "{\n  \"a\": 1,\n  \"o\": {\n    \"x\": 1,\n    \"y\": 2\n  }\n}\n",
            "{\n  \"o\": {\n    \"y\": 5\n  },\n  \"q\": 1\n}\n",
        )
        .as_deref(),
        Ok("{\n  \"a\": 1,\n  \"o\": {\n    \"x\": 1,\n    \"y\": 5\n  },\n  \"q\": 1\n}\n")
    );
}

#[test]
fn a_json_conflict_review_shows_whole_lines_and_merges_the_rest() {
    let sources = MergeSources {
        base: "{\n  \"a\": 1,\n  \"b\": 1\n}\n",
        ours: "{\n  \"a\": 2,\n  \"b\": 1,\n  \"c\": 1\n}\n",
        theirs: "{\n  \"a\": 3,\n  \"b\": 5\n}\n",
    };
    let (base, ours, theirs) =
        (tree(sources.base).unwrap(), tree(sources.ours).unwrap(), tree(sources.theirs).unwrap());
    let outcome = merge_trees(sources, Some(&base), &ours, &theirs, MergeMode::three_way());
    let (review, _) = outcome.render_review(&sources);
    assert_eq!(
        review,
        concat!(
            "{\n",
            "<<<<<<< ours\n  \"a\": 2,\n||||||| base\n  \"a\": 1,\n=======\n  \"a\": 3,\n>>>>>>> theirs\n",
            "  \"b\": 5,\n  \"c\": 1\n}\n",
        )
    );
}

#[test]
fn the_walk_merges_json_written_on_one_line() {
    for (texts, expected) in [
        (["{\"x\":0,\"y\":0}", "{\"x\":1,\"y\":0}", "{\"x\":0,\"y\":2}"], "{\"x\":1,\"y\":2}"),
        // Each side adds a member; the copied comma brings its space.
        (
            [
                "{\"a\": 1, \"z\": 0}\n",
                "{\"a\": 1, \"z\": 0, \"b\": 2}\n",
                "{\"a\": 1, \"z\": 0, \"c\": 3}\n",
            ],
            "{\"a\": 1, \"z\": 0, \"b\": 2, \"c\": 3}\n",
        ),
        // One side removes the last member, the other changes the first.
        (["{\"a\": 1, \"b\": 2}\n", "{\"a\": 1}\n", "{\"a\": 9, \"b\": 2}\n"], "{\"a\": 9}\n"),
        // Nested, and inside a member that has its own line.
        (
            [
                "{\n  \"o\": {\"x\": [1, 2], \"y\": 1},\n  \"k\": 1\n}\n",
                "{\n  \"o\": {\"x\": [1, 2, 3], \"y\": 1},\n  \"k\": 1\n}\n",
                "{\n  \"o\": {\"x\": [0, 1, 2], \"y\": 5},\n  \"k\": 2\n}\n",
            ],
            "{\n  \"o\": {\"x\": [0, 1, 2, 3], \"y\": 5},\n  \"k\": 2\n}\n",
        ),
        // The first members of an empty one-line object. Their group has
        // no comma, so the copy is the file's first, without a space.
        (
            [
                "{\n  \"o\": {},\n  \"k\": [1, 2]\n}\n",
                "{\n  \"o\": {\"a\": 1},\n  \"k\": [1, 2]\n}\n",
                "{\n  \"o\": {\"b\": 2},\n  \"k\": [1, 2]\n}\n",
            ],
            "{\n  \"o\": {\"a\": 1,\"b\": 2},\n  \"k\": [1, 2]\n}\n",
        ),
        // No revision has a comma to copy: the one the group declares is
        // written.
        (
            ["{\"o\": {}}\n", "{\"o\": {\"a\": 1}}\n", "{\"o\": {\"b\": 2}}\n"],
            "{\"o\": {\"a\": 1,\"b\": 2}}\n",
        ),
        (["[\n  1\n]\n", "[\n  1\n]\n", "[\n  1,\n  2\n]\n"], "[\n  1,\n  2\n]\n"),
        (["{\n  \"a\": 1\n}\n", "{\n  \"a\": 1\n}\n", "{\n  \"a\": 1\n}\n"], "{\n  \"a\": 1\n}\n"),
    ] {
        let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
        assert_eq!(merged.output.as_deref(), Some(expected));
    }
}

#[test]
fn a_conflict_in_json_on_one_line_is_the_line() {
    let sources = MergeSources {
        base: "{\n  \"o\": {\"x\": 0, \"y\": 0},\n  \"k\": 1\n}\n",
        ours: "{\n  \"o\": {\"x\": 1, \"y\": 0},\n  \"k\": 1\n}\n",
        theirs: "{\n  \"o\": {\"x\": 2, \"y\": 0},\n  \"k\": 2\n}\n",
    };
    let (base, ours, theirs) =
        (tree(sources.base).unwrap(), tree(sources.ours).unwrap(), tree(sources.theirs).unwrap());
    let outcome = merge_trees(sources, Some(&base), &ours, &theirs, MergeMode::three_way());
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].path, "/key:o");
    let (review, _) = outcome.render_review(&sources);
    assert_eq!(
        review,
        concat!(
            "{\n<<<<<<< ours\n  \"o\": {\"x\": 1, \"y\": 0},\n||||||| base\n",
            "  \"o\": {\"x\": 0, \"y\": 0},\n=======\n  \"o\": {\"x\": 2, \"y\": 0},\n",
            ">>>>>>> theirs\n  \"k\": 2\n}\n",
        )
    );
    // A whole file on one line: the conflict is the file.
    let merged = merge_text(&tree, "{\"x\":0}", "{}", "{\"x\":2}");
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(merged.conflicts.len(), 1);
    let ours = &merged.conflicts[0].alternatives[1].regions[0];
    assert_eq!((ours.start_byte, ours.end_byte), (0, 2));
}

#[test]
fn a_json_template_adds_members_to_an_object_on_one_line() {
    assert_eq!(
        merge_text_two_way(&tree, "{\"a\": 1, \"b\": 2, \"c\": 3}\n", "{\"b\": 5, \"a\": 7}\n")
            .as_deref(),
        Ok("{\"b\": 5, \"a\": 7, \"c\": 3}\n")
    );
}

#[test]
fn a_json5_item_is_the_same_item_below_a_block_comment() {
    let destination = "{\n  k: [\n    /* why */\n    2,\n    1\n  ]\n}\n";
    assert_eq!(
        merge_text_two_way(&json5, "{\n  k: [1, 2]\n}\n", destination).as_deref(),
        Ok(destination)
    );
}
