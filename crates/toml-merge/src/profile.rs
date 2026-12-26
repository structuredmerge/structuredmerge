//! The TOML merge profile: what a TOML tree means to the recursive walk.
//!
//! A document is an unordered group of its own pairs and its tables. A table
//! is an unordered group of pairs below its header. A pair is identified by
//! its key and shaped by its value: an inline table is an unordered group
//! and an array an ordered one, both separated by commas. The elements of an
//! array of tables share a key and pair by occurrence.
//!
//! A pair written below a table header belongs to that table, so the pairs
//! of a document come before its tables, and a header before its pairs.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};

const SEPARATOR: Option<&str> = Some(",");
const PAIR: Option<u8> = Some(0);
const TABLE: Option<u8> = Some(1);
/// The key of a table header: part of the table's first line, not a member.
const KEYS: &[&str] = &["bare_key", "quoted_key", "dotted_key"];

const fn entries(separator: Option<&'static str>, via: &'static [&'static str]) -> ChildGroupRule {
    ChildGroupRule { level: "entries", order: Unordered, separator, opening: KEYS, via }
}

pub const TOML_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: None,
    pair_fields: None,
    rules: &[
        KindRule {
            kind: "document",
            key: KeyRule::Content,
            children: Some(entries(None, &[])),
            rank: None,
        },
        KindRule {
            kind: "table",
            key: KeyRule::With(|node| header_key(node, "table")),
            children: Some(entries(None, &[])),
            rank: TABLE,
        },
        KindRule {
            kind: "table_array_element",
            key: KeyRule::With(|node| header_key(node, "tables")),
            children: Some(entries(None, &[])),
            rank: TABLE,
        },
        KindRule {
            kind: "pair",
            key: KeyRule::With(|node| header_key(node, "key")),
            children: Some(entries(None, &["?>inline_table", "?>array"])),
            rank: PAIR,
        },
        KindRule {
            kind: "inline_table",
            key: KeyRule::Content,
            children: Some(entries(SEPARATOR, &[])),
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
    ],
};

/// `label:` and the key a pair or a table header is written with, without
/// the space TOML allows around the dots of a dotted key.
fn header_key(node: &ProfileNode<'_>, label: &str) -> Option<String> {
    let key =
        node.children().find(|child| child.node.named && child.node.kind.ends_with("_key"))?;
    let text: String = key.children().map(|part| part.text()).collect();
    Some(format!("{label}:{}", if text.is_empty() { key.text() } else { text.as_str() }))
}
