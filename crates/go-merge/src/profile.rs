//! The Go merge profile: what Go's tree means to the recursive walk.
//!
//! This is the whole of Go's part in a recursive merge. Matching, ordering,
//! layout and conflicts belong to `ast_merge::recursive_merge`.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::{
    ChildOrder::{Ordered, Unordered},
    Claim, ClaimKind, MergeNode, MergeShape,
};

// A Go file is its package clause, then its imports, then everything else:
// the ranks below. A template-only child is placed within them.
pub const GO_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: Some(declared_names),
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    resolve: Some(resolve_declarations),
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
            key: KeyRule::With(|node| declaration_key(node, "import")),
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
            key: KeyRule::With(|node| declaration_key(node, "const")),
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
            key: KeyRule::With(|node| declaration_key(node, "var")),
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
            key: KeyRule::With(|node| declaration_key(node, "type")),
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
fn declaration_key(node: &ProfileNode<'_>, word: &str) -> Option<String> {
    if is_block(node) {
        return Some(format!("{word}_block"));
    }
    let member = node.children().find(|child| {
        matches!(
            child.node.kind.as_str(),
            "import_spec" | "const_spec" | "var_spec" | "type_spec" | "type_alias"
        )
    })?;
    let name = if word == "import" {
        import_spec_key(&member)?
    } else {
        member.field("name")?.text().to_string()
    };
    Some(format!("{word}:{name}"))
}

fn is_block(declaration: &ProfileNode<'_>) -> bool {
    let text = declaration.text();
    let keyword = text.find(|letter: char| !letter.is_ascii_alphabetic()).unwrap_or(text.len());
    text[keyword..].trim_start().starts_with('(')
}

/// What a declaration declares: every name of `var a, b int`, and of an
/// import its spelling and its alias, because the package's own name is not
/// in the file.
/// The blank identifier declares nothing, a file may hold many `init`
/// functions, and each `import "C"` has a preamble of its own.
fn declared_names(node: &ProfileNode<'_>) -> Vec<String> {
    match node.node.kind.as_str() {
        "import_spec" => {
            let alias = node
                .field("name")
                .map(|name| name.text().to_string())
                .filter(|name| name != "_" && name != ".");
            import_spec_key(node)
                .filter(|key| key != "\"C\"")
                .map(|key| format!("import {key}"))
                .into_iter()
                .chain(alias)
                .collect()
        }
        "function_declaration" | "const_spec" | "var_spec" | "type_spec" | "type_alias" => node
            .children()
            .filter(|child| child.node.field_name.as_deref() == Some("name") && child.node.named)
            .map(|name| name.text().to_string())
            .filter(|name| name != "_" && name != "init")
            .collect(),
        // A declaration of one member declares what the member does.
        "import_declaration" | "const_declaration" | "var_declaration" | "type_declaration"
            if !is_block(node) =>
        {
            node.children().flat_map(|member| declared_names(&member)).collect()
        }
        _ => Vec::new(),
    }
}

/// A file declares a name once, whether the declaration stands alone or in a
/// parenthesised block. What a function declares inside itself is its own.
fn resolve_declarations(source: &str, root: &mut MergeNode) -> Result<(), String> {
    fn claim(source: &str, node: &mut MergeNode) {
        // The same declaration reads the same with and without its keyword.
        let content = source[node.range.clone()]
            .lines()
            .map(str::trim)
            .map(|line| {
                ["const ", "var ", "type "]
                    .iter()
                    .find_map(|word| line.strip_prefix(word))
                    .unwrap_or(line)
            })
            .collect::<Vec<_>>()
            .join("\n");
        node.claims = node
            .names
            .iter()
            .map(|name| Claim {
                name: name.clone(),
                kind: ClaimKind::Whole,
                // An import is no more than its spelling.
                content: Some(if name.starts_with("import ") {
                    String::new()
                } else {
                    content.trim().to_string()
                }),
            })
            .collect();
    }
    let MergeShape::Group { children, .. } = &mut root.shape else { return Ok(()) };
    for declaration in children {
        claim(source, declaration);
        if declaration.claims.is_empty()
            && let MergeShape::Group { level, order, children, .. } = &mut declaration.shape
            && level != "statements"
        {
            children.iter_mut().for_each(|member| claim(source, member));
            // A `const` block whose specs all have explicit values and never
            // mention `iota` is order-independent and can be pruned member by member.
            if level == "const_specs" {
                let independent =
                    children.iter().filter(|child| child.key.is_some()).all(|child| {
                        let text = &source[child.range.clone()];
                        text.contains('=') && !has_word(text, "iota")
                    });
                if independent {
                    *order = Unordered;
                }
            }
        }
    }
    Ok(())
}

fn has_word(text: &str, word: &str) -> bool {
    text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_').any(|token| token == word)
}

fn import_spec_key(node: &ProfileNode<'_>) -> Option<String> {
    let path = node.field("path")?.text();
    Some(match node.field("name") {
        Some(name) => format!("{} {path}", name.text()),
        None => path.to_string(),
    })
}
