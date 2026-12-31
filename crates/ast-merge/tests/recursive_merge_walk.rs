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
        children.push(MergeNode {
            names: Vec::new(),
            parts: Vec::new(),
            claims: Vec::new(),
            heads_section: false,
            range,
            key: key(line),
            rank: None,
            lead: None,
            tail: None,
            shape: MergeShape::Atom,
        });
    }
    MergeNode {
        names: Vec::new(),
        parts: Vec::new(),
        claims: Vec::new(),
        heads_section: false,
        range: 0..source.len(),
        key: None,
        rank: None,
        lead: None,
        tail: None,
        shape: MergeShape::Group {
            inline: false,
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
        merge_trees(sources, Some(&tree(base)), &tree(ours), &tree(theirs), MergeMode::three_way());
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
                _ => children.push(MergeNode {
                    names: Vec::new(),
                    parts: Vec::new(),
                    claims: Vec::new(),
                    heads_section: false,
                    range,
                    key: None,
                    rank: None,
                    lead: None,
                    tail: None,
                    shape: MergeShape::Atom,
                }),
            }
            open = line.ends_with("{\n") || (open && !line.starts_with('}'));
        }
        MergeNode {
            names: Vec::new(),
            parts: Vec::new(),
            claims: Vec::new(),
            heads_section: false,
            range: 0..source.len(),
            key: None,
            rank: None,
            lead: None,
            tail: None,
            shape: MergeShape::Group {
                inline: false,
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

/// Two-way: `template` into `destination`, each line keyed by its first word
/// unless it starts with `#`.
fn two_way(template: &str, destination: &str, prefer_template: bool, add: bool) -> String {
    let keyed = |source: &str| {
        lines(source, "members", |line| {
            (!line.starts_with('#')).then(|| first_word(line)).flatten()
        })
    };
    let sources = MergeSources { base: "", ours: destination, theirs: template };
    let mode = MergeMode::TwoWay { prefer_template, add_template_only: add, add_items: true };
    let outcome = merge_trees(sources, None, &keyed(destination), &keyed(template), mode);
    assert!(outcome.is_clean(), "{:?}", outcome.conflicts);
    outcome.render(&sources)
}

#[test]
fn a_template_only_child_follows_the_paired_sibling_before_it() {
    // After its sibling, before the destination's own later children.
    assert_eq!(
        two_way("a 1\nnew 1\nb 1\n", "a 1\nmine 1\nb 1\n", false, true),
        "a 1\nnew 1\nmine 1\nb 1\n"
    );
    // Before the first paired sibling: first.
    assert_eq!(two_way("new 1\na 1\n", "mine 1\na 1\n", false, true), "new 1\nmine 1\na 1\n");
    // After the last paired sibling, and before a closing comment.
    assert_eq!(two_way("a 1\nnew 1\n", "a 1\n# footer\n", false, true), "a 1\nnew 1\n# footer\n");
    // Not added when the policy says so.
    assert_eq!(two_way("a 1\nnew 1\n", "a 1\n", false, false), "a 1\n");
}

#[test]
fn a_keyed_child_the_destination_moved_is_the_same_child() {
    // The destination's order is kept, and nothing is added twice.
    assert_eq!(two_way("a 1\nb 1\nc 1\n", "c 2\na 2\nb 2\n", false, true), "c 2\na 2\nb 2\n");
    assert_eq!(two_way("a 1\nb 1\nc 1\n", "c 2\na 2\nb 2\n", true, true), "c 1\na 1\nb 1\n");
    // A template-only child waits for the sibling before it and every paired
    // sibling before that one.
    assert_eq!(two_way("b 1\nnew 1\na 1\n", "a 1\nb 1\n", false, true), "a 1\nb 1\nnew 1\n");
}

#[test]
fn unkeyed_children_that_differ_follow_the_preference() {
    // As many on each side: the same children, changed.
    assert_eq!(two_way("a 1\n# t\nb 1\n", "a 1\n# d\nb 1\n", false, true), "a 1\n# d\nb 1\n");
    assert_eq!(two_way("a 1\n# t\nb 1\n", "a 1\n# d\nb 1\n", true, true), "a 1\n# t\nb 1\n");
    // A different number: the preferred side's run, whole.
    assert_eq!(two_way("a 1\n# t\n# u\nb 1\n", "a 1\n# d\nb 1\n", false, true), "a 1\n# d\nb 1\n");
    assert_eq!(
        two_way("a 1\n# t\n# u\nb 1\n", "a 1\n# d\nb 1\n", true, false),
        "a 1\n# t\n# u\nb 1\n"
    );
}

#[test]
fn a_line_is_never_mixed_from_two_sides_without_a_base() {
    let merge = |template: &str, destination: &str, prefer_template| {
        let sources = MergeSources { base: "", ours: destination, theirs: template };
        let mode = MergeMode::TwoWay { prefer_template, add_template_only: true, add_items: true };
        merge_trees(sources, None, &text(destination), &text(template), mode).render(&sources)
    };
    // Token for token the preference decides; the template's extra words are
    // not added to the destination's line.
    assert_eq!(merge("return 1 + x\n", "return 1\n", false), "return 1\n");
    assert_eq!(merge("return 1 + x\n", "return 1\n", true), "return 1 + x\n");
    assert_eq!(merge("a b c\n", "b c d\n", false), "b c d\n");
}

#[test]
fn an_added_child_begins_its_own_line() {
    assert_eq!(two_way("a 1\nnew 1\n", "a 1", false, true), "a 1\nnew 1\n");
    assert_eq!(two_way("a 1\nnew 1", "a 1\nmine 1\n", false, true), "a 1\nnew 1\nmine 1\n");
}

#[test]
fn a_profiles_order_of_kinds_bounds_where_a_template_only_child_goes() {
    // Lines starting `i` rank before lines starting `f`, as imports before
    // functions.
    let ranked = |source: &str| {
        let mut node = lines(source, "members", first_word);
        if let MergeShape::Group { children, .. } = &mut node.shape {
            for child in children {
                child.rank = Some(u8::from(source[child.range.clone()].starts_with('f')));
            }
        }
        node
    };
    let merge = |template: &str, destination: &str| {
        let sources = MergeSources { base: "", ours: destination, theirs: template };
        let mode =
            MergeMode::TwoWay { prefer_template: false, add_template_only: true, add_items: true };
        merge_trees(sources, None, &ranked(destination), &ranked(template), mode).render(&sources)
    };
    // `f1` follows `i1` in the template, but the destination has another
    // import after `i1`: the function goes after the last import.
    assert_eq!(merge("i1\nf1\nf2\n", "i1\ni2\nf2\n"), "i1\ni2\nf1\nf2\n");
    // An import the template adds after its last shared sibling, a function,
    // goes before the destination's first function.
    assert_eq!(merge("f1\ni9\n", "i1\nf1\n"), "i1\ni9\nf1\n");
    // Within its rank a child keeps the place the sibling rule gave it.
    assert_eq!(merge("i1\nf1\nf9\nf2\n", "i1\nf1\nf2\n"), "i1\nf1\nf9\nf2\n");
    // The destination's own order is never changed, even when it breaks the
    // ranks: the added function still goes after its last import.
    assert_eq!(merge("f1\nf9\n", "f1\ni1\nf2\n"), "f1\ni1\nf9\nf2\n");
}
