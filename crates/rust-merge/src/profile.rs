//! The Rust merge profile: what Rust's tree means to the recursive walk.
//!
//! One profile serves both parsers. The tree-sitter tree describes an item's
//! members and a function's statements; the `syn` tree stops at the item, and
//! what the profile cannot reach there is merged as text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};
use ast_merge::recursive_merge::{MergeNode, MergeShape, Part};
use ast_merge::sibling_identity::{Setting, under_condition};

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
    names: Some(rust_names),
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    resolve: Some(resolve_items),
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

/// The names a Rust item binds in its module scope: imported symbols from
/// `use` declarations, types (`struct`, `enum`, `union`, `type`, `trait`,
/// `trait_alias`, `mod`) and values (`fn`, `const`, `static`). A type and a value may
/// share a name.
fn rust_names(node: &ProfileNode<'_>) -> Vec<String> {
    match node.node.kind.as_str() {
        "use_declaration" => {
            let Some(arg) = node.field("argument").or_else(|| node.field("name")) else {
                return Vec::new();
            };
            let text =
                arg.text().trim().trim_start_matches("use").trim().trim_end_matches(';').trim();
            let mut names = Vec::new();
            collect_use_bindings(text, None, &mut names);
            names.retain(|name| !name.starts_with(NAMELESS));
            names
        }
        "struct_item" => {
            let Some(name) = node.field("name").map(|name| name.text()) else { return Vec::new() };
            // A unit or tuple struct is also a value: its constructor.
            let braced =
                node.field("body").is_some_and(|body| body.node.kind == "field_declaration_list");
            let value = (!braced).then(|| format!("value:{name}"));
            std::iter::once(format!("type:{name}")).chain(value).collect()
        }
        "function_item" | "const_item" | "static_item" => node
            .field("name")
            .map(|name| name.text())
            .filter(|name| *name != "_")
            .map(|name| format!("value:{name}"))
            .into_iter()
            .collect(),
        "enum_item" | "union_item" | "type_item" | "trait_item" | "trait_alias_item"
        | "mod_item" => {
            node.field("name").map(|name| format!("type:{}", name.text())).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// Settle what an item declares once the lines it owns are known: a name is
/// declared under the item's `#[cfg]`, and a grouped `use` can go without any
/// one of its imports.
fn resolve_items(source: &str, node: &mut MergeNode) -> Result<(), String> {
    let MergeShape::Group { children, .. } = &mut node.shape else { return Ok(()) };
    for child in children {
        resolve_items(source, child)?;
        if child.names.is_empty() {
            continue;
        }
        let text = &source[child.range.clone()];
        let (attributes, item) = attributes(text);
        if child.key.as_deref().is_some_and(|key| key.starts_with("use:")) {
            child.parts = use_parts(text, item, child.range.start);
        }
        let conditions = attributes
            .iter()
            .filter_map(|attribute| Some(call(attribute)).filter(|call| call.0 == "cfg")?.1)
            .collect::<Vec<_>>();
        if !conditions.is_empty() {
            let alternatives = all_of(conditions.into_iter().map(|test| alternatives(test, true)));
            let parts = child.parts.iter_mut().flat_map(|part| &mut part.names);
            for name in child.names.iter_mut().chain(parts) {
                *name = under_condition(name, &alternatives);
            }
        }
    }
    Ok(())
}

/// The outer attributes `text` opens with, without `#[` and `]`, and where
/// the item below them starts.
fn attributes(text: &str) -> (Vec<&str>, usize) {
    let mut found = Vec::new();
    let mut at = 0;
    loop {
        let rest = text[at..].trim_start();
        at = text.len() - rest.len();
        let end = if rest.starts_with("//") {
            rest.find('\n')
        } else if rest.starts_with("/*") {
            rest.find("*/").map(|end| end + 2)
        } else if let Some(attribute) = rest.strip_prefix("#[") {
            top_level(attribute, ']').next().map(|end| {
                found.push(attribute[..end].trim());
                end + 3
            })
        } else {
            None
        };
        let Some(end) = end else { return (found, at) };
        at += end;
    }
}

/// Where `wanted` stands in `text` outside brackets and strings.
fn top_level(text: &str, wanted: char) -> impl Iterator<Item = usize> + '_ {
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    text.char_indices().filter_map(move |(at, ch)| {
        if quoted {
            quoted = escaped || ch != '"';
            escaped = !escaped && ch == '\\';
            return None;
        }
        if depth == 0 && ch == wanted {
            return Some(at);
        }
        match ch {
            '"' => quoted = true,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        None
    })
}

/// `name(arguments)` as its two halves.
fn call(text: &str) -> (&str, Option<&str>) {
    match text.trim().split_once('(') {
        Some((name, rest)) => (name.trim(), rest.trim_end().strip_suffix(')')),
        None => (text.trim(), None),
    }
}

/// The most alternatives a condition is written out as.
const MAX_ALTERNATIVES: usize = 64;

/// The alternatives under which a `cfg` predicate is `wanted`.
fn alternatives(test: &str, wanted: bool) -> Vec<Vec<Setting>> {
    let (name, arguments) = call(test);
    if let Some(arguments) = arguments {
        let mut start = 0;
        let mut tests = Vec::new();
        for end in top_level(arguments, ',').chain([arguments.len()]) {
            tests.push(arguments[start..end].trim());
            start = (end + 1).min(arguments.len());
        }
        tests.retain(|test| !test.is_empty());
        match name {
            "not" if tests.len() == 1 => return alternatives(tests[0], !wanted),
            "all" | "any" => {
                let tests = tests.into_iter().map(|test| alternatives(test, wanted));
                return if (name == "all") == wanted {
                    all_of(tests)
                } else {
                    bounded(tests.flatten().collect())
                };
            }
            _ => {}
        }
    }
    let setting = |name: &str, value: &str| {
        vec![vec![Setting { name: name.to_owned(), value: value.to_owned(), holds: wanted }]]
    };
    let plain = test.split_whitespace().collect::<String>();
    match plain.split_once('=') {
        // A target is both `unix` and `wasm` at times, never both of these.
        None if matches!(plain.as_str(), "unix" | "windows") => setting("target_family", &plain),
        Some(("target_family", family @ ("\"unix\"" | "\"windows\""))) => {
            setting("target_family", family.trim_matches('"'))
        }
        Some((
            name @ ("target_os"
            | "target_arch"
            | "target_env"
            | "target_vendor"
            | "target_endian"
            | "target_pointer_width"),
            value,
        )) => setting(name, value),
        _ => setting(&plain, ""),
    }
}

/// The alternatives under which every one of `tests` holds.
fn all_of(tests: impl Iterator<Item = Vec<Vec<Setting>>>) -> Vec<Vec<Setting>> {
    tests.fold(vec![Vec::new()], |held, test| {
        let both = |left: &Vec<Setting>, right: &Vec<Setting>| [&left[..], right].concat();
        bounded(held.iter().flat_map(|left| test.iter().map(|it| both(left, it))).collect())
    })
}

/// A condition too long to write out is one that may always hold.
fn bounded(alternatives: Vec<Vec<Setting>>) -> Vec<Vec<Setting>> {
    if alternatives.len() > MAX_ALTERNATIVES { vec![Vec::new()] } else { alternatives }
}

/// The imports of a grouped `use` that starts at `start` of `text`, which
/// begins at `offset`. None when a comment sits in the declaration: it may be
/// about any of them.
fn use_parts(text: &str, start: usize, offset: usize) -> Vec<Part> {
    let Some(end) = text[start..].find(';').map(|end| start + end) else { return Vec::new() };
    let declaration = &text[start..end];
    if declaration.contains("//") || declaration.contains("/*") {
        return Vec::new();
    }
    let Some(open) = declaration.find('{').map(|open| start + open) else { return Vec::new() };
    let Some(close) = declaration.rfind('}').map(|close| start + close) else { return Vec::new() };
    // The path follows the visibility and `use`.
    let word = |ch: char| ch.is_alphanumeric() || ch == '_';
    let path = text[start..open]
        .match_indices("use")
        .map(|(at, _)| start + at)
        .find(|at| !text[start..*at].ends_with(word) && !text[at + 3..open].starts_with(word));
    let Some(path) = path.map(|at| at + 3) else { return Vec::new() };
    let mut parts = Vec::new();
    collect_parts(text, path..open, open + 1..close, offset, &mut parts);
    parts
}

fn collect_parts(
    text: &str,
    head: std::ops::Range<usize>,
    list: std::ops::Range<usize>,
    offset: usize,
    parts: &mut Vec<Part>,
) {
    let head = text[head].trim().trim_end_matches("::");
    let parent = head.rsplit("::").next().map(str::trim).filter(|name| !name.is_empty());
    let mut members = Vec::new();
    let mut at = list.start;
    let list_end = offset + list.end;
    for member in split_top_level_commas(&text[list]) {
        let start = at + member.len() - member.trim_start().len();
        if !member.trim().is_empty() {
            members.push(start..at + member.trim_end().len());
        }
        at += member.len() + 1;
    }
    for (index, member) in members.iter().enumerate() {
        let mut names = Vec::new();
        collect_use_bindings(&text[member.clone()], parent, &mut names);
        let below = members.get(index + 1).map_or(member.end, |next| next.start);
        let above = index.checked_sub(1).map_or(member.start, |above| members[above].end);
        parts.push(Part {
            names,
            range: offset + member.start..offset + below,
            last: offset + above..offset + member.end,
            list_end,
        });
        let nested = &text[member.clone()];
        if let (Some(open), Some(close)) = (nested.find('{'), nested.rfind('}')) {
            let (open, close) = (member.start + open, member.start + close);
            collect_parts(text, member.start..open, open + 1..close, offset, parts);
        }
    }
}

/// What an import that binds no name (`*`, `as _`) is known by. No other
/// import declares it.
const NAMELESS: &str = "use:*";

/// Parse a Rust `use` tree string into `use:<local_name>` bindings.
fn collect_use_bindings(tree: &str, prefix: Option<&str>, out: &mut Vec<String>) {
    let tree = tree.trim();
    if tree.is_empty() {
        return;
    }
    if let Some(brace) = tree.find('{')
        && let Some(end) = tree.rfind('}')
        && end > brace
    {
        let head = tree[..brace].trim().trim_end_matches("::");
        let parent = head.rsplit("::").next().filter(|s| !s.is_empty()).or(prefix);
        for part in split_top_level_commas(&tree[brace + 1..end]) {
            collect_use_bindings(part, parent, out);
        }
        return;
    }
    let binding = if let Some((_, alias)) = tree.rsplit_once(" as ") {
        alias.trim()
    } else if tree == "self" {
        prefix.unwrap_or("")
    } else {
        tree.rsplit("::").next().unwrap_or("").trim()
    };
    if binding == "_" || binding == "*" {
        out.push(format!("{NAMELESS}{}::{tree}", prefix.unwrap_or("")));
    } else if !binding.is_empty() {
        out.push(format!("use:{binding}"));
    }
}

fn split_top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (idx, ch) in text.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}
