//! The Go merge profile: what Go's tree means to the recursive walk.
//!
//! This is the whole of Go's part in a recursive merge. Matching, ordering,
//! layout and conflicts belong to `ast_merge::recursive_merge`.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};

// A Go file is its package clause, then its imports, then everything else:
// the ranks below. A template-only child is placed within them.
pub const GO_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    validate: None,
    pair_fields: None,
    rules: &[
        KindRule {
            kind: "source_file",
            key: KeyRule::Content,
            children: Some(ChildGroupRule {
                level: "declarations",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &[],
            }),
            rank: None,
        },
        KindRule {
            kind: "package_clause",
            key: KeyRule::Fixed("package"),
            children: None,
            rank: Some(0),
        },
        KindRule {
            kind: "function_declaration",
            key: KeyRule::Field { label: "function", field: "name" },
            children: Some(ChildGroupRule {
                level: "statements",
                order: Ordered,
                separator: None,
                opening: &[],
                via: &["body", "?statement_list"],
            }),
            rank: Some(2),
        },
        KindRule {
            kind: "method_declaration",
            key: KeyRule::With(method_key),
            children: Some(ChildGroupRule {
                level: "statements",
                order: Ordered,
                separator: None,
                opening: &[],
                via: &["body", "?statement_list"],
            }),
            rank: Some(2),
        },
        KindRule {
            kind: "import_declaration",
            key: KeyRule::With(|node| declaration_key(node, "import", "import_spec")),
            children: Some(ChildGroupRule {
                level: "import_specs",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &["?import_spec_list"],
            }),
            rank: Some(1),
        },
        KindRule {
            kind: "import_spec",
            key: KeyRule::With(import_spec_key),
            children: None,
            rank: None,
        },
        // Position sets the value of a constant that uses `iota` or repeats
        // the expression above it, so the members of a const block are ordered.
        KindRule {
            kind: "const_declaration",
            key: KeyRule::With(|node| declaration_key(node, "const", "const_spec")),
            children: Some(ChildGroupRule {
                level: "const_specs",
                order: Ordered,
                separator: None,
                opening: &[],
                via: &[],
            }),
            rank: Some(2),
        },
        KindRule {
            kind: "const_spec",
            key: KeyRule::Field { label: "const", field: "name" },
            children: None,
            rank: None,
        },
        KindRule {
            kind: "var_declaration",
            key: KeyRule::With(|node| declaration_key(node, "var", "var_spec")),
            children: Some(ChildGroupRule {
                level: "var_specs",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &["?var_spec_list"],
            }),
            rank: Some(2),
        },
        KindRule {
            kind: "var_spec",
            key: KeyRule::Field { label: "var", field: "name" },
            children: None,
            rank: None,
        },
        KindRule {
            kind: "type_declaration",
            key: KeyRule::With(|node| declaration_key(node, "type", "type_spec")),
            children: Some(ChildGroupRule {
                level: "type_specs",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &[],
            }),
            rank: Some(2),
        },
        KindRule {
            kind: "type_spec",
            key: KeyRule::Field { label: "type", field: "name" },
            children: None,
            rank: None,
        },
        KindRule {
            kind: "type_alias",
            key: KeyRule::Field { label: "type", field: "name" },
            children: None,
            rank: None,
        },
    ],
};

/// `method:Receiver.name`, with the receiver's pointer and name dropped.
fn method_key(node: &ProfileNode<'_>) -> Option<String> {
    let name = node.field("name")?.text();
    let receiver = node.field("receiver")?;
    let declared = receiver.children().find(|child| child.node.kind == "parameter_declaration")?;
    let receiver_type = declared.field("type")?.text().trim_start_matches('*');
    Some(format!("method:{receiver_type}.{name}"))
}

/// A parenthesised declaration is `<word>_block`; siblings pair by
/// occurrence. A declaration of one member is identified by that member.
fn declaration_key(node: &ProfileNode<'_>, word: &str, member_kind: &str) -> Option<String> {
    if node.text()[word.len()..].trim_start().starts_with('(') {
        return Some(format!("{word}_block"));
    }
    let member = node.children().find(|child| child.node.kind == member_kind)?;
    let name = if member_kind == "import_spec" {
        import_spec_key(&member)?
    } else {
        member.field("name")?.text().to_string()
    };
    Some(format!("{word}:{name}"))
}

fn import_spec_key(node: &ProfileNode<'_>) -> Option<String> {
    let path = node.field("path")?.text();
    Some(match node.field("name") {
        Some(name) => format!("{} {path}", name.text()),
        None => path.to_string(),
    })
}
