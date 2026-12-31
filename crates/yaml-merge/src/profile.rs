//! The YAML merge profile: what a YAML tree means to the recursive walk.
//!
//! One profile serves both parsers. Psych lists a mapping's keys and values
//! as alternating children; tree-sitter wraps each in a pair. Either way a
//! block mapping is an unordered group of entries keyed by the text of their
//! keys, and an entry whose value is a block mapping is descended into.
//! A sequence is an ordered group of items. A scalar item is itself. An item
//! that is a mapping is known by its `id`, `name`, `uses` (without the
//! version) or `package-ecosystem`, and its entries are merged. A mapping
//! with none of those is text: it is matched by its place, and never added
//! beside the item that stands there. Other values are text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};
use ast_merge::recursive_merge::{MergeNode, MergeShape, VALUE};
use ast_merge::sibling_identity::{ALIAS, Setting, unconditioned, under_condition};

const fn entries(via: &'static [&'static str]) -> Option<ChildGroupRule> {
    Some(ChildGroupRule { level: "entries", order: Unordered, separator: None, opening: &[], via })
}

/// The items of a sequence. Those of a flow sequence cannot stand among those
/// of a block sequence.
const fn elements(separator: Option<&'static str>) -> Option<ChildGroupRule> {
    let level = if separator.is_some() { "elements:flow" } else { "elements" };
    Some(ChildGroupRule { level, order: Ordered, separator, opening: &[], via: &[] })
}

const fn container(kind: &'static str, via: &'static [&'static str]) -> KindRule {
    KindRule { kind, key: KeyRule::Content, children: entries(via), rank: None }
}

pub const YAML_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: Some(item_names),
    member_layout: None,
    group_filter: Some(is_yaml_group),
    trailing_member: None,
    continuations: &[],
    resolve: Some(resolve_items),
    pair_fields: Some(("key", "value")),
    rules: &[
        // Psych: a node's kind is its class.
        container(
            "Psych::Nodes::Stream",
            &["?Psych::Nodes::Document", "?>Psych::Nodes::Mapping", "?>Psych::Nodes::Sequence"],
        ),
        container("Psych::Nodes::Mapping", &[]),
        KindRule {
            kind: "Psych::Nodes::Sequence",
            key: KeyRule::Content,
            children: elements(None),
            rank: None,
        },
        // tree-sitter.
        container("stream", &["?document", "?block_node", "?>block_mapping", "?>block_sequence"]),
        container("block_mapping", &[]),
        KindRule {
            kind: "block_sequence",
            key: KeyRule::Content,
            children: elements(None),
            rank: None,
        },
        KindRule {
            kind: "block_sequence_item",
            key: KeyRule::With(sequence_item_key),
            children: entries(&["block_node", "block_mapping"]),
            rank: None,
        },
        KindRule {
            kind: "flow_sequence",
            key: KeyRule::Content,
            children: elements(Some(",")),
            rank: None,
        },
        KindRule {
            kind: "flow_node",
            key: KeyRule::With(sequence_item_key),
            children: None,
            rank: None,
        },
        KindRule {
            kind: "block_mapping_pair",
            key: KeyRule::With(pair_key),
            children: entries(&["value", "?>block_mapping", "?>block_sequence", "?>flow_sequence"]),
            rank: None,
        },
    ],
};

/// The mapping a sequence item is, in block or flow style.
fn item_mapping<'a>(item: &ProfileNode<'a>) -> Option<ProfileNode<'a>> {
    let held = item.child_of_kind("block_node").or_else(|| item.child_of_kind("flow_node"));
    held.as_ref()
        .unwrap_or(item)
        .children()
        .find(|child| matches!(child.node.kind.as_str(), "block_mapping" | "flow_mapping"))
}

/// The scalar a mapping holds under `name`, without its quotes.
fn scalar<'a>(mapping: &ProfileNode<'a>, name: &str) -> Option<&'a str> {
    let pair = mapping
        .children()
        .find(|pair| pair.field("key").is_some_and(|key| unquoted(key.text()) == name))?;
    let value = pair.field("value").filter(|value| value.node.kind == "flow_node")?;
    let value = unquoted(value.text());
    (!value.is_empty()).then_some(value)
}

/// The scalars a mapping holds under `name`, sorted, whatever style their
/// list is written in.
fn scalars<'a>(mapping: &ProfileNode<'a>, name: &str) -> Option<Vec<&'a str>> {
    fn collect<'a>(node: &ProfileNode<'a>, found: &mut Vec<&'a str>) {
        if node.node.kind == "flow_node" && node.child_of_kind("flow_sequence").is_none() {
            found.push(unquoted(node.text()));
        } else {
            node.children().for_each(|child| collect(&child, found));
        }
    }
    let pair = mapping
        .children()
        .find(|pair| pair.field("key").is_some_and(|key| unquoted(key.text()) == name))?;
    let mut found = Vec::new();
    collect(&pair.field("value")?, &mut found);
    found.sort_unstable();
    Some(found)
}

/// What a step runs, without the version: `actions/checkout@v5` is
/// `actions/checkout`.
fn action<'a>(mapping: &ProfileNode<'a>) -> Option<&'a str> {
    scalar(mapping, "uses").map(|uses| uses.split_once('@').map_or(uses, |(action, _)| action))
}

/// `item:` and what identifies a sequence item among its siblings.
fn sequence_item_key(item: &ProfileNode<'_>) -> Option<String> {
    let Some(mapping) = item_mapping(item) else {
        let text = item.text().trim();
        // In a flow sequence a leading `-` is part of the scalar.
        let block = item.node.kind == "block_sequence_item";
        let text = text.strip_prefix('-').filter(|_| block).map_or(text, str::trim_start);
        return (!text.is_empty()).then(|| format!("{VALUE}{}", value(text)));
    };
    for name in ["id", "name"] {
        if let Some(value) = scalar(&mapping, name) {
            return Some(format!("item:{name}:{value}"));
        }
    }
    if let Some(action) = action(&mapping) {
        return Some(format!("item:uses:{action}"));
    }
    // Dependabot has one entry for each ecosystem and directory, or list of
    // directories.
    let ecosystem = scalar(&mapping, "package-ecosystem")?;
    if let Some(directories) = scalars(&mapping, "directories") {
        return Some(format!("item:package-ecosystem:{ecosystem}:{directories:?}"));
    }
    let directory = scalar(&mapping, "directory").unwrap_or_default();
    Some(format!("item:package-ecosystem:{ecosystem}:{directory}"))
}

/// The action an item uses, whatever the item is called. Other steps refer to
/// an `id`: two items with different ones are different whatever they use.
fn item_names(node: &ProfileNode<'_>) -> Vec<String> {
    if node.node.kind != "block_sequence_item" {
        return Vec::new();
    }
    let Some(mapping) = item_mapping(node) else { return Vec::new() };
    let Some(action) = action(&mapping) else { return Vec::new() };
    let name = format!("{ALIAS}uses:{action}");
    vec![match scalar(&mapping, "id") {
        Some(id) => {
            let id = Setting { name: "id".to_owned(), value: id.to_owned(), holds: true };
            under_condition(&name, &[vec![id]])
        }
        None => name,
    }]
}

fn resolve_items(_source: &str, root: &mut MergeNode) -> Result<(), String> {
    settle_items(root);
    Ok(())
}

/// Settle what an item is once its siblings are known.
fn settle_items(node: &mut MergeNode) {
    let MergeShape::Group { level, children, .. } = &mut node.shape else { return };
    if level == "elements" {
        // Two steps of one job may run one action. Only an action that a
        // sequence uses once tells which step it is.
        let used = children.iter().flat_map(|item| item.names.clone()).collect::<Vec<_>>();
        for item in children.iter_mut() {
            item.names.retain(|name| {
                let same = |other: &&String| unconditioned(other) == unconditioned(name);
                used.iter().filter(same).count() == 1
            });
            let MergeShape::Group { level, children, .. } = &mut item.shape else { continue };
            if item.key.is_none() {
                item.shape = MergeShape::Text;
                continue;
            }
            // The dash belongs to the first entry: two items that open with
            // different entries are not written alike.
            let first = children.first().and_then(|first| first.key.as_deref()).unwrap_or("-");
            *level = format!("{level}:{first}");
        }
    }
    children.iter_mut().for_each(settle_items);
}

fn is_yaml_group(_level: &str, holder: &ProfileNode<'_>) -> bool {
    match holder.node.kind.as_str() {
        "block_mapping"
        | "block_sequence"
        | "flow_sequence"
        | "Psych::Nodes::Mapping"
        | "Psych::Nodes::Sequence" => true,
        "stream" => holder.child_of_kind("document").is_none(),
        "document" => holder.child_of_kind("block_node").is_none(),
        "Psych::Nodes::Stream" => holder.child_of_kind("Psych::Nodes::Document").is_none(),
        "Psych::Nodes::Document" => {
            holder.child_of_kind("Psych::Nodes::Mapping").is_none()
                && holder.child_of_kind("Psych::Nodes::Sequence").is_none()
                && holder.node.child_ids.is_empty()
        }
        _ => false,
    }
}

fn pair_key(node: &ProfileNode<'_>) -> Option<String> {
    Some(format!("key:{}", unquoted(node.field("key")?.text())))
}

/// A scalar's text without the quotes that change nothing about it. Quotes
/// that make a string of a number, a boolean or a null are kept, in one style.
fn value(raw: &str) -> String {
    let text = unquoted(raw);
    let word = matches!(
        text.to_ascii_lowercase().as_str(),
        "" | "~" | "null" | "true" | "false" | "yes" | "no" | "on" | "off"
    );
    if text.len() < raw.trim().len() && (is_number(text) || word) {
        format!("\"{text}\"")
    } else {
        text.to_owned()
    }
}

/// Whether a plain scalar is an integer or a float in the YAML core schema.
fn is_number(text: &str) -> bool {
    let all =
        |digits: &str, radix| !digits.is_empty() && digits.chars().all(|ch| ch.is_digit(radix));
    if let Some(digits) = text.strip_prefix("0x") {
        return all(digits, 16);
    }
    if let Some(digits) = text.strip_prefix("0o") {
        return all(digits, 8);
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    matches!(unsigned, ".inf" | ".Inf" | ".INF")
        || matches!(text, ".nan" | ".NaN" | ".NAN")
        // Rust also reads `inf` and `nan`, which are strings in YAML.
        || (text.contains(|ch: char| ch.is_ascii_digit()) && text.parse::<f64>().is_ok())
}

/// A scalar's text without its quotes.
fn unquoted(raw: &str) -> &str {
    let raw = raw.trim();
    if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        && !inner.contains(['\\', '"'])
    {
        inner
    } else if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))
        && !inner.contains('\'')
    {
        inner
    } else {
        raw
    }
}
