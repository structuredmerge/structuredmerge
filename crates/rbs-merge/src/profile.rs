//! The RBS merge profile: what an RBS tree means to the recursive walk.
//!
//! A file is an unordered group of declarations. A class, module or
//! interface is an unordered group of its members, at every depth. The
//! grammar wraps a top-level declaration in `decl` and a member in `member`;
//! the wrapper is identified by, and shaped as, what it wraps. A method is
//! identified by its name and whether it is a singleton method, an attribute
//! by its kind and name. A member with no name of its own (`include`,
//! `private`) is identified by its text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::ChildOrder::Unordered;

const fn group(level: &'static str, via: &'static [&'static str]) -> Option<ChildGroupRule> {
    Some(ChildGroupRule { level, order: Unordered, separator: None, opening: &[], via })
}

const fn keyed(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    KindRule { kind, key: KeyRule::With(key), children, rank: None }
}

// When the grammar omits the body of an empty declaration, the only
// named children are in the header. They must not be treated as members.
const DECLARATION_MEMBERS: ChildGroupRule = ChildGroupRule {
    level: "members",
    order: Unordered,
    separator: None,
    opening: &[
        "class_name",
        "module_name",
        "interface_name",
        "class_type_parameters",
        "module_type_parameters",
        "superclass",
        "module_self_type_binds",
    ],
    via: &["?body"],
};

pub const RBS_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: None,
    member_layout: None,
    pair_fields: None,
    rules: &[
        KindRule {
            kind: "program",
            key: KeyRule::Content,
            children: group("declarations", &[]),
            rank: None,
        },
        keyed("decl", group("members", &[">body"])),
        keyed("member", group("members", &[">body"])),
        keyed("interface_member", group("members", &[">body"])),
        keyed("class_decl", Some(DECLARATION_MEMBERS)),
        keyed("module_decl", Some(DECLARATION_MEMBERS)),
        keyed("interface_decl", Some(DECLARATION_MEMBERS)),
        keyed("const_decl", None),
        keyed("type_alias_decl", None),
    ],
};

/// The identity of a declaration or member, read through its wrapper.
fn key(node: &ProfileNode<'_>) -> Option<String> {
    let wrapped;
    let inner = match node.node.kind.as_str() {
        "decl" | "member" | "interface_member" => {
            wrapped = node.field("body")?;
            &wrapped
        }
        _ => node,
    };
    let named = |label: &str, kind: &str| {
        inner.child_of_kind(kind).map(|name| format!("{label}:{}", name.text()))
    };
    let field = || inner.field("name").map(|name| name.text());
    match inner.node.kind.as_str() {
        "class_decl" => Some(format!("class:{}", field()?)),
        "module_decl" => Some(format!("module:{}", field()?)),
        "interface_decl" => Some(format!("interface:{}", field()?)),
        "type_alias_decl" => named("type", "alias_name"),
        "const_decl" => named("const", "const_name"),
        "global_decl" => named("global", "global_name"),
        // `def self.name` and `def name` are two methods: every part the
        // grammar calls the name is part of the key.
        "method_member" => {
            let name: String = inner
                .children()
                .filter(|child| child.node.field_name.as_deref() == Some("name"))
                .map(|part| part.text())
                .collect();
            (!name.is_empty()).then(|| format!("def:{name}"))
        }
        "attribute_member" => {
            let kind = inner.children().find(|child| child.node.named)?;
            Some(format!("{}:{}", kind.text().trim(), field()?))
        }
        "ivar_member" => Some(format!("ivar:{}", field()?)),
        "alias_member" => Some(format!("alias:{}", field()?)),
        _ => None,
    }
}
