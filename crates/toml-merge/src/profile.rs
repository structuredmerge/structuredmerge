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

use std::{collections::HashMap, fmt::Write};

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::{
    ChildOrder::{Ordered, Unordered},
    Claim, ClaimKind, MergeNode, MergeShape,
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
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    resolve: Some(resolve_definitions),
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

/// How a TOML document has defined a path so far.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Defined {
    /// Named only on the way to something below it.
    Through,
    Header,
    /// An array of tables, and how many elements it has.
    Array(usize),
    Dotted,
    Value,
}

/// The definitions of a document or of one inline table, by full path. Every
/// element of an array of tables is a scope of its own: `bin#2.name`.
#[derive(Default)]
struct Definitions(HashMap<String, Defined>);

impl Definitions {
    /// Step to `part` below `scope`, into the latest element of an array.
    fn step(&self, scope: &str, part: &str) -> (String, Option<Defined>) {
        let path = if scope.is_empty() { part.to_owned() } else { format!("{scope}.{part}") };
        let defined = self.0.get(&path).copied();
        (path, defined)
    }

    /// Define what a header names, giving the scope it opens.
    fn header(&mut self, key: &str, array: bool) -> Result<(String, Vec<Claim>), String> {
        let parts = components(key);
        let (last, above) = parts.split_last().ok_or("TOML header has no key.")?;
        let (mut scope, mut claims) = (String::new(), Vec::new());
        for part in above {
            let (path, defined) = self.step(&scope, part);
            claims.push(claim(&path, ClaimKind::Through));
            scope = match defined {
                None => {
                    self.0.insert(path.clone(), Defined::Through);
                    path
                }
                Some(Defined::Array(count)) => format!("{path}#{count}"),
                Some(Defined::Value) => {
                    return Err(format!("TOML header {key} extends the assigned key {path}."));
                }
                Some(_) => path,
            };
        }
        let (path, defined) = self.step(&scope, last);
        let (now, scope, kind) = match (defined, array) {
            (None, true) => (Defined::Array(1), format!("{path}#1"), "array"),
            (Some(Defined::Array(count)), true) => {
                (Defined::Array(count + 1), format!("{path}#{}", count + 1), "array")
            }
            (None | Some(Defined::Through), false) => (Defined::Header, path.clone(), "table"),
            _ => return Err(format!("Duplicate or conflicting TOML definition {path}.")),
        };
        claims.push(claim(&path, ClaimKind::Opens(kind)));
        self.0.insert(path, now);
        Ok((scope, claims))
    }

    /// Define what a pair assigns in the table `scope`.
    fn pair(&mut self, scope: &str, key: &str) -> Result<Vec<Claim>, String> {
        let parts = components(key);
        let (last, above) = parts.split_last().ok_or("TOML pair has no key.")?;
        let (mut scope, mut claims) = (scope.to_owned(), Vec::new());
        for part in above {
            let (path, defined) = self.step(&scope, part);
            if !matches!(defined, None | Some(Defined::Dotted | Defined::Through)) {
                return Err(format!("TOML dotted key {key} redefines {path}."));
            }
            claims.push(claim(&path, ClaimKind::Opens("dotted")));
            self.0.insert(path.clone(), Defined::Dotted);
            scope = path;
        }
        let (path, defined) = self.step(&scope, last);
        if defined.is_some() {
            return Err(format!("Duplicate or conflicting TOML definition {path}."));
        }
        claims.push(claim(&path, ClaimKind::Whole));
        self.0.insert(path, Defined::Value);
        Ok(claims)
    }
}

fn claim(path: &str, kind: ClaimKind) -> Claim {
    Claim { name: path.to_owned(), kind, content: None }
}

/// The parts of an encoded key. A dot inside quotes separates nothing.
fn components(key: &str) -> Vec<&str> {
    let (mut parts, mut start) = (Vec::new(), 0);
    let (mut quoted, mut escaped) = (false, false);
    for (at, character) in key.char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '.' if !quoted => {
                parts.push(&key[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&key[start..]);
    parts
}

/// Resolve every definition of a document in order, as a TOML reader does,
/// and record on each node the paths it defines. A pair in `[a]`, a dotted
/// key and a header `[a.b]` can all define `a.b`, in different groups.
fn resolve_definitions(_source: &str, root: &mut MergeNode) -> Result<(), String> {
    let mut definitions = Definitions::default();
    let MergeShape::Group { children, .. } = &mut root.shape else { return Ok(()) };
    for child in children {
        match child.key.as_deref().and_then(|key| key.split_once(':')) {
            Some(("key", key)) => {
                child.claims = definitions.pair("", key)?;
                resolve_values(child)?;
            }
            Some((kind @ ("table" | "tables"), key)) => {
                let (scope, claims) = definitions.header(key, kind == "tables")?;
                child.claims = claims;
                let MergeShape::Group { children, .. } = &mut child.shape else { continue };
                for pair in children {
                    if let Some(key) = pair.key.as_deref().and_then(|key| key.strip_prefix("key:"))
                    {
                        pair.claims = definitions.pair(&scope, key)?;
                    }
                    resolve_values(pair)?;
                }
            }
            _ => resolve_values(child)?,
        }
    }
    Ok(())
}

/// An inline table is complete where it is written: its keys are checked
/// against each other and claim nothing in the document.
fn resolve_values(node: &MergeNode) -> Result<(), String> {
    let MergeShape::Group { children, .. } = &node.shape else { return Ok(()) };
    let mut definitions = Definitions::default();
    for child in children {
        if let Some(key) = child.key.as_deref().and_then(|key| key.strip_prefix("key:")) {
            definitions.pair("", key)?;
        }
        resolve_values(child)?;
    }
    Ok(())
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
