//! The YAML merge profile: what a YAML tree means to the recursive walk.
//!
//! One profile serves both parsers. Psych lists a mapping's keys and values
//! as alternating children; tree-sitter wraps each in a pair. Either way a
//! block mapping is an unordered group of entries keyed by the text of their
//! keys, and an entry whose value is a block mapping is descended into.
//! Sequences, scalars and flow collections are text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::Unordered;

const fn entries(via: &'static [&'static str]) -> Option<ChildGroupRule> {
    Some(ChildGroupRule { level: "entries", order: Unordered, separator: None, opening: &[], via })
}

const fn container(kind: &'static str, via: &'static [&'static str]) -> KindRule {
    KindRule { kind, key: KeyRule::Content, children: entries(via), rank: None }
}

pub const YAML_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: None,
    member_layout: None,
    group_filter: Some(is_mapping_group),
    trailing_member: None,
    continuations: &[],
    resolve: None,
    pair_fields: Some(("key", "value")),
    rules: &[
        // Psych: a node's kind is its class.
        container("Psych::Nodes::Stream", &["?Psych::Nodes::Document", "?Psych::Nodes::Mapping"]),
        container("Psych::Nodes::Mapping", &[]),
        // tree-sitter.
        container("stream", &["?document", "?block_node", "?block_mapping"]),
        KindRule {
            kind: "block_mapping_pair",
            key: KeyRule::With(pair_key),
            children: entries(&["value", "block_mapping"]),
            rank: None,
        },
    ],
};

fn is_mapping_group(_level: &str, holder: &ProfileNode<'_>) -> bool {
    match holder.node.kind.as_str() {
        "block_mapping" | "Psych::Nodes::Mapping" => true,
        "stream" => holder.child_of_kind("document").is_none(),
        "document" => holder.child_of_kind("block_node").is_none(),
        "Psych::Nodes::Stream" => holder.child_of_kind("Psych::Nodes::Document").is_none(),
        "Psych::Nodes::Document" => {
            holder.child_of_kind("Psych::Nodes::Mapping").is_none()
                && holder.node.child_ids.is_empty()
        }
        _ => false,
    }
}

fn pair_key(node: &ProfileNode<'_>) -> Option<String> {
    let raw = node.field("key")?.text().trim();
    let normalized = if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        && !inner.contains(['\\', '"'])
    {
        inner
    } else if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))
        && !inner.contains('\'')
    {
        inner
    } else {
        raw
    };
    Some(format!("key:{normalized}"))
}
