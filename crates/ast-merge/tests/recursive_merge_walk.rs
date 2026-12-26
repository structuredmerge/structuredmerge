//! Walk rules the shared fixtures do not reach yet.

use ast_merge::recursive_merge::{
    ChildOrder, MergeMode, MergeNode, MergeShape, MergeSources, RecursiveMergeOutcome,
    identities_kept, merge_trees,
};

fn text(source: &str) -> MergeNode {
    MergeNode::text(0..source.len())
}

/// A group whose children are the lines of `source`. `key` names a line.
fn lines(source: &str, level: &str, key: fn(&str) -> Option<String>) -> MergeNode {
    let mut children = Vec::new();
    let mut start = 0;
    for line in source.split_inclusive('\n') {
        let range = start..start + line.len();
        start = range.end;
        children.push(MergeNode { range, key: key(line), shape: MergeShape::Atom });
    }
    MergeNode {
        range: 0..source.len(),
        key: None,
        shape: MergeShape::Group {
            level: level.to_string(),
            order: ChildOrder::Unordered,
            children,
        },
    }
}

fn first_word(line: &str) -> Option<String> {
    line.split_whitespace().next().map(str::to_string)
}

fn merge(
    base: &str,
    ours: &str,
    theirs: &str,
    tree: &dyn Fn(&str) -> MergeNode,
) -> (RecursiveMergeOutcome, String) {
    let sources = MergeSources { base, ours, theirs };
    let outcome =
        merge_trees(sources, Some(&tree(base)), &tree(ours), &tree(theirs), MergeMode::ThreeWay);
    let output = outcome.render(&sources);
    (outcome, output)
}

#[test]
fn a_block_both_sides_added_is_kept_once_however_each_side_aligns_it() {
    // Ours changed the first line, so its insertion is found from the end;
    // theirs' is found from the start. Both are the same insertion.
    let (outcome, output) =
        merge("p\na\ne\nz\n", "p1\na\ne\nb\ne\nz\n", "p\na\ne\nb\ne\nz\n", &text);
    assert!(outcome.is_clean(), "{:?}", outcome.conflicts);
    assert_eq!(output, "p1\na\ne\nb\ne\nz\n");
}

#[test]
fn a_group_too_large_for_one_table_is_split_at_its_unique_children() {
    let source = |changed: &[usize]| {
        (0..3000)
            .map(|line| {
                if changed.contains(&line) {
                    format!("changed {line}\n")
                } else {
                    format!("line {line}\n")
                }
            })
            .collect::<String>()
    };
    let (outcome, output) = merge(&source(&[]), &source(&[5, 2995]), &source(&[1500]), &text);
    assert!(outcome.is_clean(), "{:?}", outcome.conflicts);
    assert_eq!(output, source(&[5, 1500, 2995]));
}

#[test]
fn a_run_that_cannot_be_paired_child_by_child_is_merged_as_lines() {
    // One statement per child: a statement ends at a line that starts in
    // the first column.
    fn statements(source: &str) -> MergeNode {
        let mut children = Vec::<MergeNode>::new();
        let mut start = 0;
        let mut open = false;
        for line in source.split_inclusive('\n') {
            let range = start..start + line.len();
            start = range.end;
            match children.last_mut() {
                Some(last) if open => last.range.end = range.end,
                _ => children.push(MergeNode { range, key: None, shape: MergeShape::Atom }),
            }
            open = line.ends_with("{\n") || (open && !line.starts_with('}'));
        }
        MergeNode {
            range: 0..source.len(),
            key: None,
            shape: MergeShape::Group {
                level: "statements".to_string(),
                order: ChildOrder::Ordered,
                children,
            },
        }
    }
    let (outcome, output) = merge(
        "if a {\n  b\n  m\n  n\n  e\n}\n",
        "if a {\n  b\n  m\n  n\n  e\n  f\n}\ny()\n",
        "if a {\n  b0\n  m\n  n\n  e\n}\n",
        &statements,
    );
    assert!(outcome.is_clean(), "{:?}", outcome.conflicts);
    assert_eq!(output, "if a {\n  b0\n  m\n  n\n  e\n  f\n}\ny()\n");
}

#[test]
fn a_keyed_child_both_sides_added_alike_in_different_places_is_kept_once() {
    let members = |source: &str| lines(source, "members", first_word);
    let (outcome, output) =
        merge("a 1\nb 1\nc 1\n", "a 1\nx 1\nb 1\nc 1\n", "a 1\nb 1\nc 1\nx 1\n", &members);
    assert!(outcome.is_clean(), "{:?}", outcome.conflicts);
    assert_eq!(output, "a 1\nx 1\nb 1\nc 1\n");
}

#[test]
fn a_keyed_child_both_sides_added_differently_in_different_places_is_one_conflict() {
    let members = |source: &str| lines(source, "members", first_word);
    let (outcome, output) =
        merge("a 1\nb 1\nc 1\n", "a 1\nx 1\nb 1\nc 1\n", "a 1\nb 1\nc 1\nx 2\n", &members);
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].path, "/x");
    assert_eq!(output, "a 1\nx 1\nb 1\nc 1\n");
}

#[test]
fn a_merged_tree_that_repeats_a_keyed_child_does_not_keep_identities() {
    let members = |source: &str| lines(source, "members", first_word);
    let (ours, theirs) = (members("a 1\nx 1\n"), members("a 1\nx 2\n"));
    assert!(identities_kept(&members("a 1\nx 2\n"), &ours, &theirs));
    assert!(!identities_kept(&members("a 1\nx 1\nx 2\n"), &ours, &theirs));
    assert!(!identities_kept(&members("a 1\ny 1\n"), &ours, &theirs));
}
