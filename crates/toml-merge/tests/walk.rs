//! The TOML profile over the tree-sitter tree.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::{MergeNode, MergeShape};
use toml_merge::profile::TOML_PROFILE;
use tree_haver::ParserRequest;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "toml".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &TOML_PROFILE)
}

#[test]
fn the_walk_merges_toml_tables_pairs_and_collections() {
    for (texts, expected) in [
        // Each side adds a pair below the last one of a table.
        (
            ["[a]\nx = 1\n", "[a]\nx = 1\ny = 2\n", "[a]\nx = 1\nz = 3\n"],
            "[a]\nx = 1\ny = 2\nz = 3\n",
        ),
        // Each side adds a table at the end.
        (
            ["[a]\nx = 1\n", "[a]\nx = 1\n\n[b]\ny = 2\n", "[a]\nx = 1\n\n[c]\nz = 3\n"],
            "[a]\nx = 1\n\n[b]\ny = 2\n\n[c]\nz = 3\n",
        ),
        // A pair of the document goes above its tables.
        (
            ["[a]\nx = 1\n", "[a]\nx = 2\n", "name = \"n\"\n\n[a]\nx = 1\n"],
            "name = \"n\"\n\n[a]\nx = 2\n",
        ),
        // One side adds a pair to a table that the other adds a table below.
        (
            ["[a]\nx = 1\n", "[a]\nx = 1\ny = 2\n", "[a]\nx = 1\n\n[b]\nz = 3\n"],
            "[a]\nx = 1\ny = 2\n\n[b]\nz = 3\n",
        ),
        // An array on one line: one side appends, the other changes the
        // first element.
        (
            [
                "deps = [\"a\", \"b\", \"c\"]\n",
                "deps = [\"a\", \"b\", \"c\", \"d\"]\n",
                "deps = [\"z\", \"b\", \"c\"]\n",
            ],
            "deps = [\"z\", \"b\", \"c\", \"d\"]\n",
        ),
        // An array on several lines, ending with a comma.
        (
            [
                "deps = [\n  \"a\",\n  \"b\",\n]\n",
                "deps = [\n  \"a\",\n  \"b\",\n  \"c\",\n]\n",
                "deps = [\n  \"0\",\n  \"a\",\n  \"b\",\n]\n",
            ],
            "deps = [\n  \"0\",\n  \"a\",\n  \"b\",\n  \"c\",\n]\n",
        ),
        // An empty inline table gains a distinct pair from each side.
        (["t = {}\n", "t = {x = 1}\n", "t = {y = 2}\n"], "t = {x = 1,y = 2}\n"),
        (["t = {}\n", "t = { a = 1 }\n", "t = { b = 2 }\n"], "t = { a = 1,b = 2 }\n"),
        // An inline table: one side adds a pair, the other changes one.
        (
            ["p = { x = 1, y = 2 }\n", "p = { x = 1, y = 2, z = 3 }\n", "p = { x = 9, y = 2 }\n"],
            "p = { x = 9, y = 2, z = 3 }\n",
        ),
        // The elements of an array of tables pair by where they are.
        (
            [
                "[[bin]]\nname = \"a\"\n\n[[bin]]\nname = \"b\"\n",
                "[[bin]]\nname = \"a\"\npath = \"a.rs\"\n\n[[bin]]\nname = \"b\"\n",
                "[[bin]]\nname = \"a\"\n\n[[bin]]\nname = \"b\"\n\n[[bin]]\nname = \"c\"\n",
            ],
            "[[bin]]\nname = \"a\"\npath = \"a.rs\"\n\n[[bin]]\nname = \"b\"\n\n[[bin]]\nname = \"c\"\n",
        ),
        // A table leaves with the comment above it.
        (
            [
                "[a]\nx = 1\n\n# about b\n[b]\ny = 2\n\n[c]\nz = 3\n",
                "[a]\nx = 1\n\n[c]\nz = 3\n",
                "[a]\nx = 1\n\n# about b\n[b]\ny = 2\n\n[c]\nz = 4 # four\n",
            ],
            "[a]\nx = 1\n\n[c]\nz = 4 # four\n",
        ),
        // Dotted headers are tables of their own.
        (
            [
                "[a]\nx = 1\n\n[a.b]\ny = 2\n",
                "[a]\nx = 1\nw = 0\n\n[a.b]\ny = 2\n",
                "[a]\nx = 1\n\n[a.b]\ny = 2\nv = 5\n",
            ],
            "[a]\nx = 1\nw = 0\n\n[a.b]\ny = 2\nv = 5\n",
        ),
        // The first pairs of a table that has none, one from each side.
        (
            ["[a]\n\n[b]\nx = 1\n", "[a]\ny = 2\n\n[b]\nx = 1\n", "[a]\nz = 3\n\n[b]\nx = 1\n"],
            "[a]\ny = 2\nz = 3\n\n[b]\nx = 1\n",
        ),
        // Line ends are the file's own.
        (
            ["[a]\r\nx = 1\r\n", "[a]\r\nx = 1\r\ny = 2\r\n", "[a]\r\nx = 5\r\n"],
            "[a]\r\nx = 5\r\ny = 2\r\n",
        ),
        // A comment on an element's line stays with it.
        (
            [
                "deps = [\n  \"a\", # first\n  \"b\"\n]\n",
                "deps = [\n  \"a\", # first\n  \"b\",\n  \"c\"\n]\n",
                "deps = [\n  \"b\"\n]\n",
            ],
            "deps = [\n  \"b\",\n  \"c\"\n]\n",
        ),
        // A pair with a dotted key is one pair.
        (
            ["a.b = 1\na.c = 2\n", "a.b = 1\na.c = 2\na.d = 3\n", "a.b = 7\na.c = 2\n"],
            "a.b = 7\na.c = 2\na.d = 3\n",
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
fn a_toml_conflict_is_the_pair_both_sides_changed() {
    let merged = merge_text(
        &tree,
        "[a]\nx = 1\ny = 1\n",
        "[a]\nx = 2\ny = 1\nw = 0\n",
        "[a]\nx = 3\ny = 5\n",
    );
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(merged.conflicts.len(), 1, "{:?}", merged.conflicts);
    assert_eq!(merged.conflicts[0].path, "/table:a/key:x");
    let ours = &merged.conflicts[0].alternatives[1].regions[0];
    assert_eq!((ours.start_byte, ours.end_byte), (4, 10));
}

#[test]
fn a_toml_template_adds_what_the_destination_lacks() {
    assert_eq!(
        merge_text_two_way(
            &tree,
            "name = \"template\"\nedition = \"2024\"\n\n[a]\nx = 9\ny = 2\n\n[b]\nz = 3\n",
            "name = \"mine\"\n\n[a]\nx = 1\n",
        )
        .as_deref(),
        Ok("name = \"mine\"\nedition = \"2024\"\n\n[a]\nx = 1\ny = 2\n\n[b]\nz = 3\n")
    );
}

#[test]
fn a_toml_template_pair_goes_above_the_tables_of_the_destination() {
    assert_eq!(
        merge_text_two_way(&tree, "name = \"t\"\n[a]\nx = 9\n", "# mine\n[a]\nx = 1\n").as_deref(),
        Ok("name = \"t\"\n# mine\n[a]\nx = 1\n")
    );
}

#[test]
fn a_toml_template_member_brings_the_comma_no_source_has() {
    // Neither source has a comma to copy: the one the group declares is
    // written after the member that gains a sibling.
    assert_eq!(
        merge_text_two_way(&tree, "t = {add = 2}\n", "t = {keep = 1}\n").as_deref(),
        Ok("t = {add = 2,keep = 1}\n")
    );
    assert_eq!(merge_text_two_way(&tree, "l = [2]\n", "l = [1]\n").as_deref(), Ok("l = [1]\n"));
}

#[test]
fn a_toml_template_addition_brings_the_blank_line_below_it() {
    for (template, destination, expected) in [
        ("a = 1\n\nb = 2\n", "b = 2\n", "a = 1\n\nb = 2\n"),
        // The destination's first pair has a comment and no gap above it.
        ("a = 1\n\nb = 2\n", "# mine\nb = 2\n", "a = 1\n\n# mine\nb = 2\n"),
        // No blank line in the template: none is added.
        ("a = 1\nb = 2\n", "# mine\nb = 2\n", "a = 1\n# mine\nb = 2\n"),
        // The destination pair has its own gap: it is not doubled.
        (
            "z = 0\n\na = 1\n\nb = 2\n",
            "z = 0\n\n# mine\nb = 2\n",
            "z = 0\n\na = 1\n\n# mine\nb = 2\n",
        ),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}

#[test]
fn the_walk_pairs_equivalent_key_spellings_by_component() {
    for (template, destination, expected) in [
        ("'port' = 80\n", "port = 81\n", "port = 81\n"),
        ("\"\\u0070ort\" = 80\n", "port = 81\n", "port = 81\n"),
        ("server . 'port' = 80\n", "server.port = 81\n", "server.port = 81\n"),
        ("['server'.'web']\nport = 80\n", "[server.web]\nport = 81\n", "[server.web]\nport = 81\n"),
        ("'server.port' = 80\n", "server.port = 81\n", "'server.port' = 80\nserver.port = 81\n"),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}

#[test]
fn a_toml_array_can_add_members_around_leading_commas() {
    let current = "values = [\n  10\n  , 2\n]\n";
    let incoming = "values = [\n  1\n  , 2\n  , 3\n]\n";

    let parsed = tree(current).unwrap();
    let MergeShape::Group { children, .. } = parsed.shape else {
        panic!("expected a document group");
    };
    assert!(matches!(&children[0].shape, MergeShape::Group { level, .. } if level == "elements"));
    assert_eq!(
        merge_text_two_way(&tree, incoming, current).as_deref(),
        Ok("values = [\n  10\n  , 2\n  , 3\n]\n")
    );
}

#[test]
fn a_path_is_defined_once_wherever_it_is_written() {
    // `[a] b = {...}`, `[a] b.c = ...` and `[a.b]` all define `a.b`.
    for (template, destination, expected) in [
        (
            "[dependencies]\nrand = \"0.9\"\nserde = { version = \"1\" }\n",
            "[dependencies.serde]\nversion = \"1.0.2\"\n",
            "[dependencies]\nrand = \"0.9\"\n[dependencies.serde]\nversion = \"1.0.2\"\n",
        ),
        (
            "[dependencies]\nserde = { version = \"1\" }\n",
            "[dependencies.serde]\nversion = \"1.0.2\"\n",
            "[dependencies.serde]\nversion = \"1.0.2\"\n",
        ),
        (
            "[dependencies]\nrand = \"0.9\"\n\n[dependencies.serde]\nversion = \"1\"\n",
            "[dependencies]\nserde = \"1\"\n",
            "[dependencies]\nrand = \"0.9\"\nserde = \"1\"\n",
        ),
        (
            "[fruit]\napple.color = \"red\"\n",
            "[fruit.apple]\nsize = 1\n",
            "[fruit.apple]\nsize = 1\n",
        ),
        ("[a]\nb = 1\n", "a.c = 2\n", "a.c = 2\n"),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}

#[test]
fn two_sides_that_define_one_path_differently_conflict() {
    let base = "[dependencies]\nrand = \"0.8\"\n";
    let ours = "[dependencies]\nrand = \"0.8\"\nserde = \"1\"\n";
    let theirs = "[dependencies]\nrand = \"0.8\"\n\n[dependencies.serde]\nversion = \"1\"\n";
    let merged = merge_text(&tree, base, ours, theirs);
    assert_ne!(merged.outcome, ThreeWayMergeOutcome::Clean);
}

#[test]
fn a_path_defined_twice_across_tables_is_rejected() {
    for source in [
        "[t]\na = 1\n\n[t.a]\nb = 1\n",
        "[t]\na = {}\n\n[t.a]\nb = 1\n",
        "[t]\na.b = 1\n\n[t.a]\nc = 1\n",
        "[[t]]\na = 1\n[t.a]\nb = 1\n",
        "a = [{ b = 1, b = 2 }]\n",
    ] {
        assert!(tree(source).is_err(), "{source}");
    }
    for source in [
        "a.b = 1\n[a.c]\nx = 1\n",
        "[[t]]\n[t.a]\nb = 1\n[[t]]\n[t.a]\nb = 1\n",
        "[t.a]\nb = 1\n[t]\nc = 1\n",
        "\"a.b\" = 1\n[a]\nb = 1\n",
    ] {
        assert!(tree(source).is_ok(), "{source}: {:?}", tree(source));
    }
}

#[test]
fn subtables_stay_with_their_array_of_tables_element() {
    let template = "[[a]]\nn = 1\n\n[[a]]\nn = 2\n";
    let destination = "[[a]]\nn = 1\n\n[a.c]\nx = 1\n";
    let merged = merge_text_two_way(&tree, template, destination).unwrap();
    assert_eq!(merged, "[[a]]\nn = 1\n\n[a.c]\nx = 1\n\n[[a]]\nn = 2\n");
}

#[test]
fn three_way_merges_cleanly_when_only_ours_lacks_final_newline() {
    let base = "stable = true\n";
    let ours = "stable = true\nours = 1";
    let theirs = "stable = true\ntheirs = 2\n";
    let merged = merge_text(&tree, base, ours, theirs);
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
    assert_eq!(merged.output.as_deref(), Some("stable = true\nours = 1\ntheirs = 2\n"));
}

#[test]
fn a_toml_list_item_moves_with_its_comment_and_is_not_repeated() {
    for (template, destination, expected) in [
        (
            "x = [\n  1,\n  2,\n]\n",
            "x = [\n  # why\n  2,\n  1, # one\n]\n",
            "x = [\n  # why\n  2,\n  1, # one\n]\n",
        ),
        (
            "x = [\n  1,\n  2,\n]\n",
            "x = [\n  1,\n  # mine\n]\n",
            "x = [\n  1,\n  2,\n  # mine\n]\n",
        ),
        // An item with a comment above it still divides the list.
        (
            "x = [\n  1,\n  2,\n  3,\n  4,\n]\n",
            "x = [\n  1,\n  9,\n  # three\n  3,\n]\n",
            "x = [\n  1,\n  9,\n  # three\n  3,\n  4,\n]\n",
        ),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}
