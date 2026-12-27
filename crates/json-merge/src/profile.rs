//! The JSON merge profile: what a JSON tree means to the recursive walk.
//!
//! One profile serves the JSON and JSON5 grammars. An object is an unordered
//! group of members keyed by their names; an array is an ordered group of
//! elements, each identified by its text. A comma separates the members of
//! both, and belongs to the group. A member is shaped by its value: an object
//! or an array is descended into, anything else is text. A collection may be
//! written on one line or on many.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};

const SEPARATOR: Option<&str> = Some(",");

/// A node shaped by the collection it holds.
const fn holder(kind: &'static str, key: KeyRule, via: &'static [&'static str]) -> KindRule {
    let children =
        Some(ChildGroupRule { level: "value", order: Ordered, separator: None, opening: &[], via });
    KindRule { kind, key, children, rank: None }
}

pub const JSON_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    validate: None,
    pair_fields: None,
    rules: &[
        // The JSON grammar's root, then the JSON5 grammar's.
        holder("document", KeyRule::Content, &["?>object", "?>array"]),
        holder("file", KeyRule::Content, &["?>object", "?>array"]),
        KindRule {
            kind: "object",
            key: KeyRule::Content,
            children: Some(ChildGroupRule {
                level: "members",
                order: Unordered,
                separator: SEPARATOR,
                opening: &[],
                via: &[],
            }),
            rank: None,
        },
        KindRule {
            kind: "array",
            key: KeyRule::Content,
            children: Some(ChildGroupRule {
                level: "elements",
                order: Ordered,
                separator: SEPARATOR,
                opening: &[],
                via: &[],
            }),
            rank: None,
        },
        holder("pair", KeyRule::With(|node| member_key(node, "key")), &[">value"]),
        holder("member", KeyRule::With(|node| member_key(node, "name")), &[">value"]),
    ],
};

/// A member's name without its quotes: JSON5 writes one name three ways.
fn member_key(node: &ProfileNode<'_>, field: &str) -> Option<String> {
    let name = node.field(field)?.text();
    let bare = ['"', '\'']
        .into_iter()
        .find_map(|quote| name.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(name);
    Some(format!("key:{bare}"))
}
