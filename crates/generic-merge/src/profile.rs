//! Merge profiles of the languages that need no crate of their own: what a C,
//! C++, C# or Java tree means to the recursive walk.
//!
//! A file, a namespace and a preprocessor branch are unordered groups of
//! declarations, and a class body is an unordered group of members. A
//! function or method body is text, merged as lines. Where a language has
//! overloads, a function is identified by its name and parameter types, so a
//! renamed parameter does not make a new function.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::{
    ChildOrder::{self, Ordered, Unordered},
    MergeNode,
};

const fn group(
    level: &'static str,
    order: ChildOrder,
    opening: &'static [&'static str],
    via: &'static [&'static str],
) -> Option<ChildGroupRule> {
    Some(ChildGroupRule { level, order, separator: None, opening, via })
}

const ITEMS: Option<ChildGroupRule> = group("items", Unordered, &[], &[]);
const BODY_ITEMS: Option<ChildGroupRule> = group("items", Unordered, &[], &["body"]);
const MEMBERS: Option<ChildGroupRule> = group("members", Unordered, &[], &["body"]);
/// A struct's fields are laid out in the order they are written.
const FIELDS: Option<ChildGroupRule> = group("fields", Ordered, &[], &["body"]);
/// The lines a preprocessor condition holds. `#else` is the last of them.
const BRANCH: Option<ChildGroupRule> = group("items", Unordered, &["name", "condition"], &[]);

const fn rule(
    kind: &'static str,
    key: fn(&ProfileNode<'_>) -> Option<String>,
    children: Option<ChildGroupRule>,
    rank: u8,
) -> KindRule {
    KindRule { kind, key: KeyRule::With(key), children, rank: Some(rank) }
}

const fn profile(rules: &'static [KindRule]) -> MergeProfile {
    MergeProfile {
        rules,
        inner_comment: None,
        names: None,
        member_layout: None,
        group_filter: None,
        trailing_member: None,
        continuations: &[],
        resolve: None,
        pair_fields: None,
    }
}

const fn file(kind: &'static str) -> KindRule {
    KindRule { kind, key: KeyRule::Content, children: ITEMS, rank: None }
}

/// Text with the white space that separates nothing removed.
fn squeezed(text: &str) -> String {
    let mut out = String::new();
    let word = |character: char| character.is_alphanumeric() || character == '_';
    for part in text.split_whitespace() {
        if out.ends_with(word) && part.starts_with(word) {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

fn whole(node: &ProfileNode<'_>) -> Option<String> {
    Some(format!("{}:{}", node.node.kind, squeezed(node.text())))
}

/// The types of a parameter list whose parameters have a `type` field.
fn typed_parameters(node: &ProfileNode<'_>) -> String {
    let Some(parameters) = node.field("parameters") else { return String::new() };
    let types = parameters
        .children()
        .filter(|parameter| parameter.node.named && parameter.node.kind.ends_with("parameter"))
        .map(|parameter| match parameter.field("type") {
            Some(kind) if parameter.node.kind == "spread_parameter" => {
                format!("{}...", squeezed(kind.text()))
            }
            Some(kind) => squeezed(kind.text()),
            None => squeezed(parameter.text()),
        })
        .collect::<Vec<_>>();
    format!("({})", types.join(","))
}

/// `<2>` for a declaration with two type parameters.
fn arity(node: &ProfileNode<'_>) -> String {
    let parameters =
        node.field("type_parameters").or_else(|| node.child_of_kind("type_parameter_list"));
    let count = parameters.map_or(0, |list| {
        list.children().filter(|child| child.node.kind == "type_parameter").count()
    });
    if count == 0 { String::new() } else { format!("<{count}>") }
}

/// The names of the variables a declaration declares.
fn variables(node: &ProfileNode<'_>) -> Vec<String> {
    node.children()
        .flat_map(|child| match child.node.kind.as_str() {
            "variable_declarator" => {
                let name = child.field("name").or_else(|| child.child_of_kind("identifier"));
                name.map(|name| name.text().to_owned()).into_iter().collect()
            }
            "variable_declaration" => variables(&child),
            _ => Vec::new(),
        })
        .collect()
}

/// The preprocessor conditions of C, C++ and C#.
fn condition_key(node: &ProfileNode<'_>) -> Option<String> {
    let condition = node.field("name").or_else(|| node.field("condition"));
    let directive = node.children().next().map(|first| first.node.kind.clone())?;
    Some(match condition {
        Some(condition) => format!("{directive}:{}", squeezed(condition.text())),
        None => directive,
    })
}

const BRANCH_RANK: u8 = 9;

const fn branch(kind: &'static str) -> KindRule {
    rule(kind, condition_key, BRANCH, BRANCH_RANK)
}

/// A text no grammar describes.
pub const TEXT_PROFILE: MergeProfile = profile(&[]);

// C and C++.

const fn c(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    rule(kind, c_key, children, 2)
}

pub const C_PROFILE: MergeProfile = MergeProfile {
    names: Some(c_names),
    group_filter: Some(c_group),
    ..profile(&[
        file("translation_unit"),
        c("preproc_include", None),
        c("preproc_def", None),
        c("preproc_function_def", None),
        c("preproc_call", None),
        c("preproc_ifdef", BRANCH),
        c("preproc_if", BRANCH),
        branch("preproc_elif"),
        branch("preproc_elifdef"),
        branch("preproc_else"),
        c("function_definition", None),
        c("declaration", None),
        c("field_declaration", None),
        c("type_definition", None),
        c("struct_specifier", FIELDS),
        c("union_specifier", FIELDS),
        // An enumerator's value can depend on its position.
        c("enum_specifier", None),
        c("linkage_specification", BODY_ITEMS),
    ])
};

pub const CPP_PROFILE: MergeProfile = MergeProfile {
    names: Some(c_names),
    group_filter: Some(c_group),
    member_layout: Some(access_layout),
    ..profile(&[
        file("translation_unit"),
        c("preproc_include", None),
        c("preproc_def", None),
        c("preproc_function_def", None),
        c("preproc_call", None),
        c("preproc_ifdef", BRANCH),
        c("preproc_if", BRANCH),
        branch("preproc_elif"),
        branch("preproc_elifdef"),
        branch("preproc_else"),
        c("function_definition", None),
        c("declaration", None),
        c("field_declaration", None),
        c("type_definition", None),
        c("alias_declaration", None),
        c("using_declaration", None),
        c("friend_declaration", None),
        c("concept_definition", None),
        c("access_specifier", None),
        c("class_specifier", MEMBERS),
        c("struct_specifier", MEMBERS),
        c("union_specifier", MEMBERS),
        c("enum_specifier", None),
        c("linkage_specification", BODY_ITEMS),
        c("namespace_definition", BODY_ITEMS),
        // A template is the declaration it wraps.
        c(
            "template_declaration",
            group("members", Unordered, &[], &["?>class_specifier", "?>struct_specifier"]),
        ),
    ])
};

/// `extern "C"` can hold one declaration without braces, and a template can
/// wrap a function: neither is a group.
fn c_group(_level: &str, holder: &ProfileNode<'_>) -> bool {
    matches!(
        holder.node.kind.as_str(),
        "translation_unit"
            | "declaration_list"
            | "field_declaration_list"
            | "preproc_ifdef"
            | "preproc_if"
            | "preproc_elif"
            | "preproc_elifdef"
            | "preproc_else"
    )
}

/// What a declarator declares.
struct Declared<'a> {
    name: ProfileNode<'a>,
    /// The function declarator, when it declares a function and not a
    /// pointer to one.
    function: Option<ProfileNode<'a>>,
}

fn declared<'a>(declarator: ProfileNode<'a>) -> Option<Declared<'a>> {
    let mut at = declarator;
    let mut function = None;
    loop {
        let inner = at.field("declarator").or_else(|| {
            at.children().find(|child| {
                child.node.named
                    && (child.node.kind.ends_with("declarator")
                        || (at.node.kind.ends_with("declarator")
                            && child.node.kind.ends_with("identifier")))
            })
        });
        let Some(inner) = inner else { break };
        if at.node.kind == "function_declarator" && inner.node.kind != "parenthesized_declarator" {
            function = Some(at);
        }
        at = inner;
    }
    (!at.node.kind.ends_with("_declarator")).then_some(Declared { name: at, function })
}

fn declarators<'a>(node: &ProfileNode<'a>) -> Vec<Declared<'a>> {
    node.children()
        .filter(|child| child.node.field_name.as_deref() == Some("declarator"))
        .filter_map(declared)
        .collect()
}

/// A parameter without its name and default value.
fn c_parameter(parameter: &ProfileNode<'_>) -> String {
    let text = parameter.text();
    let base = parameter.node.span.range.start_byte;
    let until = parameter
        .field("default_value")
        .map_or(text.len(), |value| value.node.span.range.start_byte - base);
    let named = parameter
        .field("declarator")
        .and_then(declared)
        .map(|declared| declared.name.node.span.range.clone())
        .filter(|name| name.end_byte - base <= until);
    let kind = match named {
        Some(name) => {
            format!("{} {}", &text[..name.start_byte - base], &text[name.end_byte - base..until])
        }
        None => text[..until].to_owned(),
    };
    squeezed(kind.trim_end().trim_end_matches('='))
}

fn c_function(function: &ProfileNode<'_>, name: &ProfileNode<'_>) -> String {
    let name = squeezed(name.text());
    let Some(parameters) = function.field("parameters") else { return name };
    let types = parameters
        .children()
        .filter(|child| child.node.named && child.node.role != tree_haver::NodeRole::Comment)
        .map(|parameter| c_parameter(&parameter))
        .filter(|kind| kind != "void")
        .collect::<Vec<_>>();
    let constant = function
        .children()
        .filter(|child| child.node.kind == "type_qualifier")
        .map(|qualifier| qualifier.text().to_owned())
        .collect::<String>();
    format!("{name}({}){constant}", types.join(","))
}

fn is_extern(node: &ProfileNode<'_>) -> bool {
    node.children()
        .any(|child| child.node.kind == "storage_class_specifier" && child.text() == "extern")
}

fn c_key(node: &ProfileNode<'_>) -> Option<String> {
    let named =
        |label: &str| node.field("name").map(|name| format!("{label}:{}", squeezed(name.text())));
    match node.node.kind.as_str() {
        "preproc_include" => {
            Some(format!("include:{}", node.field("path")?.text().trim_matches('"')))
        }
        "preproc_def" | "preproc_function_def" => named("define"),
        "preproc_ifdef" | "preproc_if" => condition_key(node),
        "preproc_call" | "using_declaration" | "friend_declaration" => whole(node),
        "access_specifier" => Some(format!("access:{}", node.text().trim_end_matches(':').trim())),
        "alias_declaration" => named("type"),
        "concept_definition" => named("concept"),
        "type_definition" => {
            let names = declarators(node);
            Some(format!("type:{}", names.first()?.name.text()))
        }
        "struct_specifier" | "union_specifier" | "class_specifier" | "enum_specifier" => {
            let label = node.node.kind.trim_end_matches("_specifier");
            let forward = if node.field("body").is_some() { "" } else { "forward " };
            named(&format!("{forward}{label}"))
        }
        "namespace_definition" => {
            Some(named("namespace").unwrap_or_else(|| "namespace:".to_owned()))
        }
        "linkage_specification" => {
            let body = node.field("body")?;
            if body.node.kind == "declaration_list" {
                Some(format!("linkage:{}", node.field("value")?.text()))
            } else {
                c_key(&body)
            }
        }
        "template_declaration" => {
            let wrapped = node.children().filter(|child| child.node.named).last()?;
            c_key(&wrapped).map(|key| format!("template {key}"))
        }
        "function_definition" => {
            let declared = declared(node.field("declarator")?)?;
            Some(format!("function:{}", c_function(&declared.function?, &declared.name)))
        }
        "declaration" | "field_declaration" => {
            let first = declarators(node).into_iter().next();
            let Some(first) = first else {
                // `struct S { ... };` as a member: the type it defines.
                return node.field("type").and_then(|kind| c_key(&kind));
            };
            let label = match (&first.function, is_extern(node)) {
                (Some(function), _) => {
                    return Some(format!("prototype:{}", c_function(function, &first.name)));
                }
                (None, true) => "extern",
                (None, false) => "variable",
            };
            Some(format!("{label}:{}", squeezed(first.name.text())))
        }
        _ => None,
    }
}

/// The variables a declaration declares: `int a, b;` declares both.
fn c_names(node: &ProfileNode<'_>) -> Vec<String> {
    if !matches!(node.node.kind.as_str(), "declaration" | "field_declaration") || is_extern(node) {
        return Vec::new();
    }
    declarators(node)
        .into_iter()
        .filter(|declared| declared.function.is_none())
        .map(|declared| format!("variable:{}", squeezed(declared.name.text())))
        .collect()
}

/// A C++ member belongs to the access section it is written in.
fn access_layout(container: &ProfileNode<'_>, level: &str, children: &mut [MergeNode]) {
    if level != "members" {
        return;
    }
    let class = container.node.kind == "class_specifier"
        || container.child_of_kind("class_specifier").is_some();
    let mut access = if class { "private" } else { "public" }.to_owned();
    for child in children {
        let switch = child.key.as_deref().and_then(|key| key.strip_prefix("access:"));
        child.heads_section = switch.is_some();
        if let Some(switch) = switch {
            access = switch.to_owned();
        } else if let Some(key) = child.key.take() {
            child.names.push(key.clone());
            child.key = Some(format!("{access} {key}"));
        }
        child.rank = Some(match access.as_str() {
            "public" => 0,
            "protected" => 1,
            "private" => 2,
            _ => 3,
        });
    }
}

// C#.

const fn cs(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    rule(kind, csharp_key, children, 3)
}

pub const CSHARP_PROFILE: MergeProfile = MergeProfile {
    names: Some(csharp_names),
    ..profile(&[
        file("compilation_unit"),
        rule("extern_alias_directive", whole, None, 0),
        rule("using_directive", csharp_key, None, 1),
        rule("global_attribute", whole, None, 2),
        cs("preproc_if", BRANCH),
        branch("preproc_elif"),
        branch("preproc_else"),
        cs("namespace_declaration", BODY_ITEMS),
        cs("file_scoped_namespace_declaration", None),
        cs("class_declaration", MEMBERS),
        cs("struct_declaration", MEMBERS),
        cs("interface_declaration", MEMBERS),
        cs("record_declaration", MEMBERS),
        cs("enum_declaration", None),
        cs("delegate_declaration", None),
        cs("field_declaration", None),
        cs("event_field_declaration", None),
        cs("event_declaration", None),
        cs("property_declaration", None),
        cs("indexer_declaration", None),
        cs("constructor_declaration", None),
        cs("destructor_declaration", None),
        cs("method_declaration", None),
        cs("operator_declaration", None),
        cs("conversion_operator_declaration", None),
    ])
};

fn csharp_key(node: &ProfileNode<'_>) -> Option<String> {
    let kind = node.node.kind.as_str();
    let label = kind.trim_end_matches("_declaration");
    let explicit = node
        .child_of_kind("explicit_interface_specifier")
        .map(|interface| squeezed(interface.text()))
        .unwrap_or_default();
    let name = || node.field("name").map(|name| squeezed(name.text()));
    Some(match kind {
        "using_directive" => format!("using:{}", squeezed(node.text())),
        "preproc_if" => return condition_key(node),
        "file_scoped_namespace_declaration" => "file namespace".to_owned(),
        "field_declaration" | "event_field_declaration" => {
            format!("member:{}", variables(node).first()?)
        }
        "property_declaration" | "event_declaration" => format!("member:{explicit}{}", name()?),
        "indexer_declaration" => format!("indexer:{explicit}{}", typed_parameters(node)),
        "constructor_declaration" => {
            let shared = node
                .children()
                .any(|child| child.node.kind == "modifier" && child.text() == "static");
            let label = if shared { "static constructor" } else { label };
            format!("{label}:{}", typed_parameters(node))
        }
        "destructor_declaration" => label.to_owned(),
        "method_declaration" => {
            format!("method:{explicit}{}{}{}", name()?, arity(node), typed_parameters(node))
        }
        "operator_declaration" => {
            format!("operator:{}{}", node.field("operator")?.text(), typed_parameters(node))
        }
        "conversion_operator_declaration" => {
            format!("conversion:{}{}", node.field("type")?.text(), typed_parameters(node))
        }
        _ => format!("{label}:{}{}", name()?, arity(node)),
    })
}

/// The name a `using` alias binds, and the fields a declaration declares.
fn csharp_names(node: &ProfileNode<'_>) -> Vec<String> {
    match node.node.kind.as_str() {
        "using_directive" => {
            node.field("name").map(|name| format!("alias:{}", name.text())).into_iter().collect()
        }
        "field_declaration" | "event_field_declaration" => {
            variables(node).into_iter().map(|name| format!("member:{name}")).collect()
        }
        _ => Vec::new(),
    }
}

// Java.

const fn java(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    rule(kind, java_key, children, 2)
}

pub const JAVA_PROFILE: MergeProfile = MergeProfile {
    names: Some(java_names),
    ..profile(&[
        file("program"),
        rule("package_declaration", java_key, None, 0),
        rule("import_declaration", java_key, None, 1),
        java("class_declaration", MEMBERS),
        java("interface_declaration", MEMBERS),
        java("record_declaration", MEMBERS),
        java("annotation_type_declaration", MEMBERS),
        // An enum constant's ordinal is its position.
        java("enum_declaration", None),
        java("field_declaration", None),
        java("constant_declaration", None),
        java("constructor_declaration", None),
        java("compact_constructor_declaration", None),
        java("method_declaration", None),
        java("annotation_type_element_declaration", None),
        java("static_initializer", None),
        java("block", None),
    ])
};

fn java_key(node: &ProfileNode<'_>) -> Option<String> {
    let kind = node.node.kind.as_str();
    let label = kind.trim_end_matches("_declaration");
    let name = || node.field("name").map(|name| name.text());
    Some(match kind {
        "package_declaration" | "static_initializer" | "block" => label.to_owned(),
        "import_declaration" => squeezed(node.text().trim_end_matches(';')),
        "field_declaration" | "constant_declaration" => {
            format!("field:{}", variables(node).first()?)
        }
        "constructor_declaration" => format!("{label}:{}", typed_parameters(node)),
        "compact_constructor_declaration" => label.to_owned(),
        "method_declaration" => format!("method:{}{}", name()?, typed_parameters(node)),
        _ => format!("{label}:{}", name()?),
    })
}

/// The simple name an import binds, and the fields a declaration declares.
fn java_names(node: &ProfileNode<'_>) -> Vec<String> {
    match node.node.kind.as_str() {
        "import_declaration" => {
            let text = squeezed(node.text().trim_end_matches(';'));
            // Static imports of one name can be overloads.
            let imported = text
                .strip_prefix("import ")
                .filter(|path| !path.starts_with("static ") && !path.ends_with('*'));
            imported
                .and_then(|path| path.rsplit('.').next())
                .map(|name| format!("import:{name}"))
                .into_iter()
                .collect()
        }
        "field_declaration" | "constant_declaration" => {
            variables(node).into_iter().map(|name| format!("field:{name}")).collect()
        }
        _ => Vec::new(),
    }
}
