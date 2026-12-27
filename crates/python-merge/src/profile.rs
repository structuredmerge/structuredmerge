//! The Python merge profile: what a Python tree means to the recursive walk.
//!
//! One profile serves both parsers. The LibCST projection describes a
//! module's statements; the tree-sitter tree also describes the statements
//! of a function and a class. A module runs top to bottom, so every group is
//! ordered. A function, a class and an assignment to one name share one
//! namespace and are recognised by that name; every other statement by its
//! text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::Ordered;
use unicode_normalization::UnicodeNormalization;

const STATEMENTS: ChildGroupRule =
    ChildGroupRule { level: "statements", order: Ordered, separator: None, opening: &[], via: &[] };
const BODY: ChildGroupRule = ChildGroupRule {
    level: "statements",
    order: Ordered,
    separator: None,
    opening: &[],
    via: &["body"],
};

const fn named(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    KindRule { kind, key: KeyRule::With(name_key), children, rank: None }
}

pub const PYTHON_PROFILE: MergeProfile = MergeProfile {
    // The interpreter and encoding lines speak for the whole file.
    inner_comment: Some(|line| line.starts_with("#!") || line.starts_with("# -*-")),
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    validate: None,
    pair_fields: None,
    rules: &[
        // LibCST.
        KindRule {
            kind: "libcst.Module",
            key: KeyRule::Content,
            children: Some(STATEMENTS),
            rank: None,
        },
        named("libcst.FunctionDef", None),
        named("libcst.ClassDef", None),
        named("libcst.SimpleStatementLine", None),
        // tree-sitter.
        KindRule { kind: "module", key: KeyRule::Content, children: Some(STATEMENTS), rank: None },
        named("function_definition", Some(BODY)),
        named("class_definition", Some(BODY)),
        named("decorated_definition", None),
        named("assignment", None),
    ],
};

/// The name a statement binds: a function's, a class's, or the one name an
/// assignment assigns. Python compares identifiers after NFKC normalization,
/// so the key does too. `None` for every other statement.
fn name_key(node: &ProfileNode<'_>) -> Option<String> {
    let name = match node.node.kind.as_str() {
        "libcst.FunctionDef" | "libcst.ClassDef" | "function_definition" | "class_definition" => {
            node.field("name")?
        }
        "decorated_definition" => return name_key(&node.field("definition")?),
        "libcst.SimpleStatementLine" => {
            let assign = only(node).filter(|child| child.node.kind == "libcst.Assign")?;
            let target = only(&assign).filter(|child| child.node.kind == "libcst.AssignTarget")?;
            only(&target).filter(|child| child.node.kind == "libcst.Name")?
        }
        "assignment" => node.field("left").filter(|child| child.node.kind == "identifier")?,
        _ => return None,
    };
    Some(format!("name:{}", name.text().nfkc().collect::<String>()))
}

/// The node's one named child, if it has exactly one.
fn only<'a>(node: &ProfileNode<'a>) -> Option<ProfileNode<'a>> {
    let mut children = node.children().filter(|child| child.node.named);
    let first = children.next()?;
    children.next().is_none().then_some(first)
}
