//! The Python profile over the tree-sitter tree, which describes the
//! statements of a function and a class as well as the module's.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::MergeNode;
use python_merge::profile::PYTHON_PROFILE;
use tree_haver::ParserRequest;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "python".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &PYTHON_PROFILE)
}

#[test]
fn the_walk_merges_python_through_the_tree_sitter_tree() {
    for (texts, expected) in [
        (
            ["alpha = 1\nbeta = 2\n", "alpha = 10\nbeta = 2\n", "alpha = 1\nbeta = 20\n"],
            "alpha = 10\nbeta = 20\n",
        ),
        // A statement added to a method beside an edit of another statement
        // in it, and a method added to the class.
        (
            [
                "class C:\n    def f(self):\n        a = 1\n        return a\n",
                "class C:\n    def f(self):\n        a = 2\n        return a\n",
                "class C:\n    def f(self):\n        a = 1\n        log(a)\n        return a\n\n    def g(self):\n        pass\n",
            ],
            "class C:\n    def f(self):\n        a = 2\n        log(a)\n        return a\n\n    def g(self):\n        pass\n",
        ),
        // A decorated function is the function it wraps.
        (
            [
                "@cache\ndef f():\n    return 1\n\nx = 1\n",
                "@cache\ndef f():\n    return 2\n\nx = 1\n",
                "@cache\ndef f():\n    return 1\n\nx = 2\n",
            ],
            "@cache\ndef f():\n    return 2\n\nx = 2\n",
        ),
    ] {
        let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
        assert_eq!(merged.output.as_deref(), Some(expected));
    }
    let conflict = merge_text(&tree, "a = 1\n", "a = 2\n", "a = 3\n");
    assert_eq!(conflict.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(conflict.conflicts[0].path, "/name:a");
}

#[test]
fn the_walk_adds_what_a_python_template_brings() {
    assert_eq!(
        merge_text_two_way(
            &tree,
            "import os\n\n# new\ndef g():\n    pass\n\ndef f():\n    return 1\n",
            "import os\n\ndef f():\n    return 2\n",
        )
        .as_deref(),
        Ok("import os\n\n# new\ndef g():\n    pass\n\ndef f():\n    return 2\n")
    );
}
