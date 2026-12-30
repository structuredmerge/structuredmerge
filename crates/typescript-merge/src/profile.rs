//! The TypeScript merge profile: what a TypeScript, TSX or JavaScript tree
//! means to the recursive walk.
//!
//! One profile serves every parser. The tree-sitter tree describes a class's
//! members and a function's statements; the oxc tree stops at the top-level
//! declaration, and what the profile cannot reach there is merged as text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::{Ordered, Unordered};

const ITEMS: ChildGroupRule =
    ChildGroupRule { level: "items", order: Unordered, separator: None, opening: &[], via: &[] };
const MEMBERS: ChildGroupRule = ChildGroupRule {
    level: "members",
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

const fn item(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    KindRule { kind, key: KeyRule::With(item_key), children, rank: Some(2) }
}

const fn member(kind: &'static str, label: &'static str) -> KindRule {
    KindRule { kind, key: KeyRule::Field { label, field: "name" }, children: None, rank: None }
}

pub const TYPESCRIPT_PROFILE: MergeProfile = MergeProfile {
    // A directive that speaks for the whole file stays at its top.
    inner_comment: Some(|line| {
        line.starts_with("#!")
            || line.starts_with("/// <reference")
            || line.starts_with("// @ts-nocheck")
            || line.starts_with("// @ts-check")
            || line.starts_with("/* eslint-")
            || line.starts_with("// eslint-disable ")
    }),
    names: Some(bound_names),
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    resolve: None,
    pair_fields: None,
    rules: &[
        KindRule { kind: "program", key: KeyRule::Content, children: Some(ITEMS), rank: None },
        // Imports come before what uses them.
        KindRule {
            kind: "import_statement",
            key: KeyRule::With(item_key),
            children: None,
            rank: Some(1),
        },
        // An export or an ambient declaration is the declaration it wraps.
        item("export_statement", None),
        item("ambient_declaration", None),
        item("function_declaration", Some(STATEMENTS)),
        item("generator_function_declaration", Some(STATEMENTS)),
        item("function_signature", None),
        item("class_declaration", Some(MEMBERS)),
        item("abstract_class_declaration", Some(MEMBERS)),
        item("interface_declaration", Some(MEMBERS)),
        item("type_alias_declaration", None),
        // An enum member's value can depend on its position.
        item("enum_declaration", None),
        item(
            "internal_module",
            Some(ChildGroupRule {
                level: "items",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &["?body"],
            }),
        ),
        item(
            "module",
            Some(ChildGroupRule {
                level: "items",
                order: Unordered,
                separator: None,
                opening: &[],
                via: &["?body"],
            }),
        ),
        item("lexical_declaration", None),
        item("variable_declaration", None),
        KindRule {
            kind: "method_definition",
            key: KeyRule::With(method_key),
            children: None,
            rank: None,
        },
        member("abstract_method_signature", "method"),
        KindRule {
            kind: "public_field_definition",
            key: KeyRule::With(|node| {
                let label =
                    if node.child_of_kind("static").is_some() { "static field" } else { "field" };
                Some(format!("{label}:{}", node.field("name")?.text()))
            }),
            children: None,
            rank: None,
        },
        // The JavaScript grammar's name for a class field.
        KindRule {
            kind: "field_definition",
            key: KeyRule::With(|node| {
                let label =
                    if node.child_of_kind("static").is_some() { "static field" } else { "field" };
                Some(format!("{label}:{}", node.field("property")?.text()))
            }),
            children: None,
            rank: None,
        },
        member("property_signature", "property"),
        member("method_signature", "method"),
    ],
};

/// The identity of a top-level declaration: its kind and name. A wrapper is
/// identified by what it wraps, so adding `export` does not make a new item.
fn item_key(node: &ProfileNode<'_>) -> Option<String> {
    let name = |label: &str| Some(format!("{label}:{}", node.field("name")?.text()));
    match node.node.kind.as_str() {
        "import_statement" => {
            let text = node.text();
            let end = text.rfind(['\'', '"'])?;
            let start = text[..end].rfind(['\'', '"'])?;
            Some(format!("import:{}", &text[start + 1..end]))
        }
        "export_statement" | "ambient_declaration" => {
            let inner = node.field("declaration").or_else(|| {
                node.children().find(|child| {
                    child.node.named && child.node.kind.ends_with("_declaration")
                        || matches!(
                            child.node.kind.as_str(),
                            "function_signature" | "module" | "internal_module"
                        )
                })
            });
            match inner {
                Some(inner) => item_key(&inner),
                None if node.text().trim_start().starts_with("export default") => {
                    Some("export default".to_string())
                }
                None => None,
            }
        }
        "function_declaration" | "generator_function_declaration" | "function_signature" => {
            name("function")
        }
        "class_declaration" | "abstract_class_declaration" => name("class"),
        "interface_declaration" => name("interface"),
        "type_alias_declaration" => name("type"),
        "enum_declaration" => name("enum"),
        "internal_module" | "module" => name("namespace"),
        "lexical_declaration" | "variable_declaration" => {
            let declarator = node.child_of_kind("variable_declarator")?;
            Some(format!("variable:{}", declarator.field("name")?.text()))
        }
        _ => None,
    }
}

/// A method by its name. A getter, a setter and a static method are not the
/// method of the same name.
fn method_key(node: &ProfileNode<'_>) -> Option<String> {
    let markers: String = node
        .children()
        .take_while(|child| child.node.field_name.as_deref() != Some("name"))
        .filter(|child| matches!(child.node.kind.as_str(), "static" | "get" | "set"))
        .map(|marker| format!("{} ", marker.node.kind))
        .collect();
    Some(format!("{markers}method:{}", node.field("name")?.text()))
}

/// The local names an import or declaration binds in module scope, plus
/// `export:default` for default exports.
fn bound_names(node: &ProfileNode<'_>) -> Vec<String> {
    fn collect_imports(node: &ProfileNode<'_>, names: &mut Vec<String>) {
        for child in node.children() {
            match child.node.kind.as_str() {
                "identifier" => names.push(child.text().to_string()),
                "import_specifier" => {
                    if let Some(local) = child.field("alias").or_else(|| child.field("name")) {
                        names.push(local.text().to_string());
                    }
                }
                "import_clause"
                | "named_imports"
                | "namespace_import"
                | "import_require_clause" => collect_imports(&child, names),
                _ => {}
            }
        }
    }
    fn collect_decl(node: &ProfileNode<'_>, names: &mut Vec<String>) {
        match node.node.kind.as_str() {
            "import_statement" => collect_imports(node, names),
            "export_statement" | "ambient_declaration" => {
                if node.node.kind == "export_statement"
                    && node.text().trim_start().starts_with("export default")
                {
                    names.push("export:default".to_string());
                }
                if let Some(inner) = node.field("declaration").or_else(|| {
                    node.children()
                        .find(|child| child.node.named && child.node.kind.ends_with("_declaration"))
                }) {
                    collect_decl(&inner, names);
                }
            }
            "function_declaration"
            | "generator_function_declaration"
            | "class_declaration"
            | "abstract_class_declaration" => {
                if let Some(name) = node.field("name") {
                    names.push(name.text().to_string());
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for child in node.children() {
                    if child.node.kind == "variable_declarator"
                        && let Some(name) = child.field("name")
                        && name.node.kind == "identifier"
                    {
                        names.push(name.text().to_string());
                    }
                }
            }
            _ => {}
        }
    }
    let mut names = Vec::new();
    collect_decl(node, &mut names);
    names
}
