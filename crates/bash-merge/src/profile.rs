//! The Bash merge profile: what a Bash tree means to the recursive walk.
//!
//! A script runs top to bottom, so every group is ordered. A function and an
//! assignment are recognised by name, a `test_expect_success` call with a
//! literal title by that title, and every other statement by its text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::Ordered;

const STATEMENTS: ChildGroupRule =
    ChildGroupRule { level: "statements", order: Ordered, separator: None, opening: &[], via: &[] };
const BODY: ChildGroupRule = ChildGroupRule {
    level: "statements",
    order: Ordered,
    separator: None,
    opening: &[],
    via: &["body"],
};

pub const BASH_PROFILE: MergeProfile = MergeProfile {
    // The interpreter line speaks for the whole script and stays at its top.
    inner_comment: Some(|line| line.starts_with("#!")),
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    validate: None,
    pair_fields: None,
    rules: &[
        KindRule { kind: "program", key: KeyRule::Content, children: Some(STATEMENTS), rank: None },
        KindRule {
            kind: "function_definition",
            key: KeyRule::Field { label: "function", field: "name" },
            children: Some(BODY),
            rank: None,
        },
        KindRule {
            kind: "variable_assignment",
            key: KeyRule::Field { label: "variable", field: "name" },
            children: None,
            rank: None,
        },
        KindRule {
            kind: "command",
            key: KeyRule::With(test_harness_key),
            children: None,
            rank: None,
        },
    ],
};

/// The identity of a `test_expect_success [PREREQ] 'title' …` call whose title
/// is literal: the command, the prerequisite and the title. `None` for every
/// other command, which is then identified by its text.
fn test_harness_key(node: &ProfileNode<'_>) -> Option<String> {
    let literal = |title: &ProfileNode<'_>| {
        title.node.kind == "raw_string"
            || title.node.kind == "string"
                && title
                    .children()
                    .filter(|child| child.node.named)
                    .all(|child| child.node.kind == "string_content")
    };
    let children = node.children().collect::<Vec<_>>();
    let command = children.first()?;
    if !matches!(command.node.kind.as_str(), "command_name" | "word")
        || command.text() != "test_expect_success"
        || children.iter().any(|child| child.node.kind.contains("redirect"))
    {
        return None;
    }
    let identity = match &children[1..] {
        [title, _] if literal(title) => vec!["test_expect_success", title.text()],
        [prerequisite, title, _]
            if prerequisite.node.kind == "word"
                && prerequisite.children().all(|child| !child.node.named)
                && literal(title) =>
        {
            vec!["test_expect_success", prerequisite.text(), title.text()]
        }
        _ => return None,
    };
    Some(format!("test_harness_call:{}", serde_json::to_string(&identity).ok()?))
}
