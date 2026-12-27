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

use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::{
    ChildOrder::{Ordered, Unordered},
    MergeNode, MergeShape,
};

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
    names: Some(declaration_names),
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    validate: Some(validate_definitions),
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

/// A new array element starts a separate scope for its descendant tables.
fn validate_definitions(node: &MergeNode) -> Result<(), String> {
    let MergeShape::Group { children, .. } = &node.shape else { return Ok(()) };
    let mut seen = HashMap::new();
    let mut arrays = HashMap::<&str, usize>::new();
    let mut earlier_ancestors = HashSet::new();
    for (index, child) in children.iter().enumerate() {
        if let Some((kind @ ("key" | "table" | "tables"), path)) =
            child.key.as_deref().and_then(|key| key.split_once(':'))
        {
            let parent = arrays
                .iter()
                .filter(|(array, _)| is_descendant(path, array))
                .max_by_key(|(array, _)| array.len())
                .map(|(_, instance)| *instance);
            if let Some(previous) = seen.insert((parent, path), kind)
                && (previous != "tables" || kind != "tables")
            {
                return Err(format!("Duplicate or conflicting TOML definition {path}."));
            }
            if kind == "tables" {
                if earlier_ancestors.contains(&(parent, path)) {
                    return Err(format!(
                        "TOML array of tables {path} must precede definitions in its elements."
                    ));
                }
                arrays.retain(|array, _| !is_descendant(array, path));
                arrays.insert(path, index);
            }
            earlier_ancestors
                .extend(path.match_indices('.').map(|(dot, _)| (parent, &path[..dot])));
        }
        validate_definitions(child)?;
    }
    for (&(parent, path), &kind) in &seen {
        for (dot, _) in path.match_indices('.') {
            let prefix = &path[..dot];
            // Canonical keys include their quotes, so a partial quoted
            // component cannot match a complete definition in the map.
            match seen.get(&(parent, prefix)).copied() {
                Some("key") => {
                    return Err(format!(
                        "TOML definition {path} extends the already assigned key {prefix}."
                    ));
                }
                Some("table" | "tables") if kind == "key" => {
                    return Err(format!("TOML header redefines {prefix} from dotted key {path}."));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn is_descendant(path: &str, ancestor: &str) -> bool {
    path.strip_prefix(ancestor).is_some_and(|suffix| suffix.starts_with('.'))
}

/// A scalar key, table, and array of tables can declare the same name.
/// A dotted table's scope also depends on its enclosing array instance.
fn declaration_names(node: &ProfileNode<'_>) -> Vec<String> {
    let mut name = String::new();
    node.children()
        .find(|child| matches!(child.node.kind.as_str(), "bare_key" | "quoted_key"))
        .and_then(|key| append_key(&key, &mut name))
        .map(|()| name)
        .into_iter()
        .collect()
}

/// Encode a key by its components so a quoted dot never becomes a path separator.
fn header_key(node: &ProfileNode<'_>, label: &str) -> Option<String> {
    let key = node.children().find(|child| KEYS.contains(&child.node.kind.as_str()))?;
    let mut output = format!("{label}:");
    append_key(&key, &mut output)?;
    Some(output)
}

fn append_key(key: &ProfileNode<'_>, output: &mut String) -> Option<()> {
    match key.node.kind.as_str() {
        "bare_key" => output.push_str(key.text()),
        "dotted_key" => {
            for (index, child) in key.children().filter(|child| child.node.named).enumerate() {
                if index > 0 {
                    output.push('.');
                }
                append_key(&child, output)?;
            }
        }
        "quoted_key" => {
            let text = key.text();
            let value = if let Some(literal) = text.strip_prefix('\'') {
                literal.strip_suffix('\'')?.to_owned()
            } else {
                decode_basic_key(text.strip_prefix('"')?.strip_suffix('"')?)?
            };
            if !value.is_empty()
                && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
            {
                output.push_str(&value);
            } else {
                write!(output, "{value:?}").ok()?;
            }
        }
        _ => return None,
    }
    Some(())
}

fn decode_basic_key(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let mut decoded = String::new();
    while let Some(character) = chars.next() {
        decoded.push(if character != '\\' {
            character
        } else {
            match chars.next()? {
                '"' => '"',
                '\\' => '\\',
                'b' => '\u{08}',
                'e' => '\u{1b}',
                'f' => '\u{0c}',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                escape @ ('x' | 'u' | 'U') => {
                    let width = match escape {
                        'x' => 2,
                        'u' => 4,
                        _ => 8,
                    };
                    let mut value = 0;
                    for _ in 0..width {
                        value = value * 16 + chars.next()?.to_digit(16)?;
                    }
                    char::from_u32(value)?
                }
                _ => return None,
            }
        });
    }
    Some(decoded)
}
