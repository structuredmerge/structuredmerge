//! The Rust merge profile: what Rust's tree means to the recursive walk.
//!
//! One profile serves both parsers. The tree-sitter tree describes an item's
//! members and a function's statements; the `syn` tree stops at the item, and
//! what the profile cannot reach there is merged as text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};

const ITEMS: ChildGroupRule =
    ChildGroupRule { level: "items", order: Unordered, separator: None, opening: &[], via: &[] };
const MEMBERS: ChildGroupRule = ChildGroupRule {
    level: "items",
    order: Unordered,
    separator: None,
    opening: &[],
    via: &["body"],
};
const STATEMENTS: ChildGroupRule = ChildGroupRule {
    level: "statements",
    order: Ordered,
    separator: None,
    opening: &[],
    via: &["body"],
};

const fn named(kind: &'static str, label: &'static str) -> KindRule {
    KindRule { kind, key: KeyRule::Field { label, field: "name" }, children: None, rank: Some(1) }
}

const fn holding(kind: &'static str, label: &'static str, children: ChildGroupRule) -> KindRule {
    KindRule {
        kind,
        key: KeyRule::Field { label, field: "name" },
        children: Some(children),
        rank: Some(1),
    }
}

// Inner attributes (`#![...]`) open a file or module; every item follows.
pub const RUST_PROFILE: MergeProfile = MergeProfile {
    inner_comment: Some(|line| line.starts_with("//!") || line.starts_with("/*!")),
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    validate: None,
    pair_fields: None,
    rules: &[
        KindRule { kind: "source_file", key: KeyRule::Content, children: Some(ITEMS), rank: None },
        KindRule { kind: "syn::File", key: KeyRule::Content, children: Some(ITEMS), rank: None },
        KindRule {
            kind: "inner_attribute_item",
            key: KeyRule::Content,
            children: None,
            rank: Some(0),
        },
        KindRule {
            kind: "use_declaration",
            key: KeyRule::With(use_key),
            children: None,
            rank: Some(1),
        },
        holding("function_item", "function", STATEMENTS),
        // Field and variant order can carry meaning: layout, discriminants,
        // derived ordering.
        holding(
            "struct_item",
            "struct",
            ChildGroupRule {
                level: "fields",
                order: Ordered,
                separator: None,
                opening: &[],
                via: &["body"],
            },
        ),
        named("field_declaration", "field"),
        holding(
            "enum_item",
            "enum",
            ChildGroupRule {
                level: "variants",
                order: Ordered,
                separator: None,
                opening: &[],
                via: &["body"],
            },
        ),
        named("enum_variant", "variant"),
        named("union_item", "union"),
        holding("trait_item", "trait", MEMBERS),
        holding(
            "mod_item",
            "mod",
            ChildGroupRule {
                level: "items",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &["?body"],
            },
        ),
        KindRule {
            kind: "impl_item",
            key: KeyRule::With(impl_key),
            children: Some(MEMBERS),
            rank: Some(1),
        },
        named("const_item", "const"),
        named("static_item", "static"),
        named("type_item", "type"),
        named("trait_alias_item", "trait_alias"),
        named("macro_definition", "macro"),
        named("function_signature_item", "function"),
        named("associated_type", "type"),
        KindRule {
            kind: "macro_invocation",
            key: KeyRule::With(macro_key),
            children: None,
            rank: Some(1),
        },
        // A macro invoked as an item is an expression statement to
        // tree-sitter.
        KindRule {
            kind: "expression_statement",
            key: KeyRule::With(|node| {
                node.child_of_kind("macro_invocation").and_then(|node| macro_key(&node))
            }),
            children: None,
            rank: None,
        },
    ],
};

/// `use:` and the imported path, as written.
fn use_key(node: &ProfileNode<'_>) -> Option<String> {
    let path = node.field("argument").or_else(|| node.field("name"))?.text();
    let path = path.trim().trim_start_matches("use").trim().trim_end_matches(';').trim();
    Some(format!("use:{}", path.split_whitespace().collect::<String>()))
}

/// `impl:Type` or `impl:Trait for Type`, with whitespace dropped.
fn impl_key(node: &ProfileNode<'_>) -> Option<String> {
    let squeezed = |node: ProfileNode<'_>| node.text().split_whitespace().collect::<String>();
    let of = squeezed(node.field("type")?);
    Some(match node.field("trait") {
        Some(implemented) => format!("impl:{} for {of}", squeezed(implemented)),
        None => format!("impl:{of}"),
    })
}

fn macro_key(node: &ProfileNode<'_>) -> Option<String> {
    let name = node.field("macro").or_else(|| node.field("name"))?.text();
    Some(format!("macro_invocation:{name}"))
}
