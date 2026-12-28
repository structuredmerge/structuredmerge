//! The Ruby merge profile: what a Ruby tree means to the recursive walk.
//!
//! One profile serves both parsers: Prism and tree-sitter. A file runs top
//! to bottom, so its statements are an ordered group, and so are the
//! statements of a block. The body of a class or module declares: its
//! members are an unordered group. A method is one text.
//!
//! Identities follow the `prism-merge` gem's signatures. A class, a module
//! and a singleton class are known by what they name; a method by its name
//! and whether it is a singleton method; an assignment by what it assigns;
//! a call by its method and its first argument (`gem "rake"`), or by its
//! receiver when it assigns (`spec.name = ...`), with or without a block.
//! Every other statement is known by its text.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::{
    ChildOrder::{Ordered, Unordered},
    MergeNode,
};

const fn statements(via: &'static [&'static str]) -> Option<ChildGroupRule> {
    Some(ChildGroupRule { level: "statements", order: Ordered, separator: None, opening: &[], via })
}

const BLOCK: Option<ChildGroupRule> = Some(ChildGroupRule {
    level: "statements",
    order: Ordered,
    separator: None,
    opening: &["BlockParametersNode", "block_parameters"],
    via: &["block", "?body"],
});

const MEMBERS: Option<ChildGroupRule> = Some(ChildGroupRule {
    level: "members",
    order: Unordered,
    separator: None,
    opening: &["constant_path", "expression", "name", "superclass", "value"],
    via: &["?body"],
});

const fn elements(via: &'static [&'static str]) -> Option<ChildGroupRule> {
    Some(ChildGroupRule {
        level: "elements",
        order: Ordered,
        separator: Some(","),
        opening: &[],
        via,
    })
}

const fn keyed(kind: &'static str, children: Option<ChildGroupRule>) -> KindRule {
    KindRule { kind, key: KeyRule::With(key), children, rank: None }
}

pub const RUBY_PROFILE: MergeProfile = MergeProfile {
    // The interpreter line and the magic comments speak for the whole file.
    inner_comment: Some(|line| {
        let Some(comment) = line.strip_prefix('#') else { return false };
        let comment = comment.trim_start_matches(['!', ' ']).trim_start_matches("-*-").trim_start();
        line.starts_with("#!")
            || ["frozen_string_literal:", "encoding:", "coding:", "warn_indent:", "typed:"]
                .iter()
                .any(|magic| comment.starts_with(magic))
    }),
    names: None,
    member_layout: Some(visibility_layout),
    // Prism calls percent literals and implicit RHS lists ArrayNode too.
    group_filter: Some(|level, node| level != "elements" || node.text().starts_with('[')),
    trailing_member: Some(data_section),
    continuations: &["heredoc_body"],
    resolve: None,
    pair_fields: None,
    rules: &rules(KeyRule::With(key), KeyRule::With(key), KeyRule::Content),
};

/// Bundler's Gemfile DSL identifies singleton and guarded declarations.
pub const GEMFILE_PROFILE: MergeProfile = MergeProfile {
    rules: &rules(
        KeyRule::With(gemfile_key),
        KeyRule::With(gemfile_key),
        KeyRule::With(guarded_gem_key),
    ),
    ..RUBY_PROFILE
};

const fn rules(call: KeyRule, identifier: KeyRule, guarded: KeyRule) -> [KindRule; 30] {
    [
        // Prism.
        KindRule {
            kind: "ProgramNode",
            key: KeyRule::Content,
            children: statements(&["statements"]),
            rank: None,
        },
        keyed("ClassNode", MEMBERS),
        keyed("ModuleNode", MEMBERS),
        keyed("SingletonClassNode", MEMBERS),
        keyed("DefNode", None),
        KindRule { kind: "IfNode", key: guarded, children: None, rank: None },
        KindRule { kind: "UnlessNode", key: guarded, children: None, rank: None },
        KindRule { kind: "ArrayNode", key: KeyRule::Content, children: elements(&[]), rank: None },
        KindRule { kind: "CallNode", key: call, children: BLOCK, rank: None },
        keyed("ConstantWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("ConstantOrWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("ConstantPathWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("LocalVariableWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("InstanceVariableWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("InstanceVariableOrWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("ClassVariableWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        keyed("GlobalVariableWriteNode", elements(&["?>ArrayNode", ">CallNode"])),
        // tree-sitter.
        KindRule { kind: "program", key: KeyRule::Content, children: statements(&[]), rank: None },
        keyed("class", MEMBERS),
        keyed("module", MEMBERS),
        keyed("singleton_class", MEMBERS),
        keyed("method", None),
        KindRule { kind: "if_modifier", key: guarded, children: None, rank: None },
        KindRule { kind: "unless_modifier", key: guarded, children: None, rank: None },
        KindRule { kind: "array", key: KeyRule::Content, children: elements(&[]), rank: None },
        keyed("singleton_method", None),
        KindRule { kind: "call", key: call, children: BLOCK, rank: None },
        keyed("assignment", elements(&["?>array", ">call"])),
        keyed("operator_assignment", elements(&["?>array", ">call"])),
        KindRule { kind: "identifier", key: identifier, children: None, rank: None },
    ]
}

fn gemfile_key(node: &ProfileNode<'_>) -> Option<String> {
    let name = match node.node.kind.as_str() {
        "CallNode" => node.fact("name")?,
        "call" => node.field("method")?.text(),
        "identifier" if node.text() == "gemspec" => "gemspec",
        _ => return key(node),
    };
    if matches!(name, "source" | "gemspec")
        && node.field("receiver").is_none()
        && node.field("block").is_none()
    {
        return Some(format!("gemfile:{name}"));
    }
    key(node)
}

/// A postfix guard changes when Bundler evaluates a gem declaration, but
/// the statement still declares that gem. Multi-statement conditionals keep
/// their own identity.
fn guarded_gem_key(node: &ProfileNode<'_>) -> Option<String> {
    let call = match node.node.kind.as_str() {
        "IfNode" | "UnlessNode" => {
            let body = node.field("statements")?;
            let mut statements = body.children();
            let statement = statements.next()?;
            if statements.next().is_some()
                || statement.node.span.range.start_byte != node.node.span.range.start_byte
            {
                return None;
            }
            statement
        }
        "if_modifier" | "unless_modifier" => node.field("body")?,
        _ => return None,
    };
    let name = match call.node.kind.as_str() {
        "CallNode" => call.fact("name")?,
        "call" => call.field("method")?.text(),
        _ => return None,
    };
    if name == "gem" && call.field("receiver").is_none() && call.field("block").is_none() {
        return key(&call);
    }
    None
}

/// The identity of a statement, the same for either parser's tree.
fn key(node: &ProfileNode<'_>) -> Option<String> {
    let text = |field: &str| node.field(field).map(|child| child.text());
    let visibility = match node.node.kind.as_str() {
        "identifier" => Some(node.text()),
        "CallNode" => node.fact("name"),
        "call" => text("method"),
        _ => None,
    };
    if let Some(name @ ("public" | "protected" | "private" | "module_function")) = visibility
        && node.field("receiver").is_none()
        && node.field("block").is_none()
    {
        let arguments = node.field("arguments");
        let mut arguments =
            arguments.iter().flat_map(|list| list.children()).filter(|arg| arg.node.named);
        match arguments.next() {
            None => return Some(format!("visibility:{name}")),
            Some(method)
                if arguments.next().is_none()
                    && ((matches!(method.node.kind.as_str(), "DefNode" | "method")
                        && method.field("receiver").is_none())
                        || matches!(method.node.kind.as_str(), "CallNode" | "call")) =>
            {
                let inner = key(&method)?;
                if is_visibility_member_key(&inner) {
                    return Some(format!("visibility-method:{name}:{inner}"));
                }
            }
            _ => {}
        }
    }
    match node.node.kind.as_str() {
        "ClassNode" => Some(format!("class:{}", text("constant_path")?)),
        "ModuleNode" => Some(format!("module:{}", text("constant_path")?)),
        "SingletonClassNode" => Some(format!("singleton_class:{}", text("expression")?)),
        "class" => Some(format!("class:{}", text("name")?)),
        "module" => Some(format!("module:{}", text("name")?)),
        "singleton_class" => Some(format!("singleton_class:{}", text("value")?)),
        "DefNode" => Some(match text("receiver") {
            Some(receiver) => format!("def:{receiver}.{}", node.fact("name")?),
            None => format!("def:{}", node.fact("name")?),
        }),
        "method" => Some(format!("def:{}", text("name")?)),
        "singleton_method" => Some(format!("def:{}.{}", text("object")?, text("name")?)),
        "ConstantWriteNode" | "ConstantOrWriteNode" => {
            Some(format!("const:{}", node.fact("name")?))
        }
        "ConstantPathWriteNode" => Some(format!("const:{}", text("target")?)),
        "LocalVariableWriteNode"
        | "InstanceVariableWriteNode"
        | "InstanceVariableOrWriteNode"
        | "ClassVariableWriteNode"
        | "GlobalVariableWriteNode" => Some(format!("var:{}", node.fact("name")?)),
        "assignment" | "operator_assignment" => {
            let left = node.field("left")?;
            match left.node.kind.as_str() {
                "constant" | "scope_resolution" => Some(format!("const:{}", left.text())),
                "identifier" | "instance_variable" | "class_variable" | "global_variable" => {
                    Some(format!("var:{}", left.text()))
                }
                // `spec.name = "x"` is a call that assigns, as in Prism.
                "call" => Some(format!(
                    "call:{}.{}=",
                    left.field("receiver")?.text(),
                    left.field("method")?.text()
                )),
                _ => None,
            }
        }
        "CallNode" => {
            let name = node.fact("name")?;
            Some(call_key(
                name,
                text("receiver"),
                node.field("arguments").and_then(|list| list.children().next()).map(|a| a.text()),
                node.field("block").is_some_and(|block| block.node.kind == "BlockNode"),
            ))
        }
        "call" => Some(call_key(
            text("method")?,
            text("receiver"),
            node.field("arguments")
                .and_then(|list| list.children().find(|child| child.node.named))
                .map(|argument| argument.text()),
            node.field("block").is_some(),
        )),
        _ => None,
    }
}

/// Both parsers identify the marker independently of the data it introduces.
fn data_section(node: &ProfileNode<'_>) -> Option<(&'static str, usize)> {
    let marker = match node.node.kind.as_str() {
        "ProgramNode" => node.fact("data_start")?.parse().ok()?,
        "program" => {
            let data = node.child_of_kind("uninterpreted")?;
            let marker = data.node.span.range.start_byte.checked_sub("__END__".len())?;
            let relative = marker.checked_sub(node.node.span.range.start_byte)?;
            node.text().get(relative..)?.starts_with("__END__").then_some(marker)?
        }
        _ => return None,
    };
    Some(("data", marker))
}

/// A visibility switch controls the instance methods after it. Give the
/// walk both the visibility of a method and the name it still declares.
fn visibility_layout(container: &ProfileNode<'_>, level: &str, children: &mut [MergeNode]) {
    if matches!(container.node.kind.as_str(), "program" | "ProgramNode") {
        for child in children {
            child.rank = Some(0);
        }
        return;
    }
    // `included do` and `X.class_eval do` hold methods as a class body does.
    let block = matches!(container.node.kind.as_str(), "CallNode" | "call");
    if level != "members" && !(block && level == "statements") {
        return;
    }
    let mut rank = 0;
    let mut visibility = "public";
    for child in children {
        let switch = child.key.as_deref().and_then(|key| key.strip_prefix("visibility:"));
        child.heads_section = switch.is_some();
        match child.key.as_deref() {
            Some("visibility:public") => (rank, visibility) = (0, "public"),
            Some("visibility:protected") => (rank, visibility) = (1, "protected"),
            Some("visibility:private") => (rank, visibility) = (2, "private"),
            Some("visibility:module_function") => (rank, visibility) = (3, "module_function"),
            Some(key) => {
                let (access, method) = key
                    .strip_prefix("visibility-method:")
                    .and_then(|key| key.split_once(':'))
                    .unwrap_or((visibility, key));
                if is_visibility_member_key(method) {
                    child.names.push(method.to_owned());
                    child.key = Some(if access == "public" {
                        method.to_owned()
                    } else {
                        format!("{access}:{method}")
                    });
                }
            }
            None => {}
        }
        child.rank = Some(rank);
    }
}

fn is_visibility_member_key(key: &str) -> bool {
    (key.starts_with("def:") && !key.contains('.'))
        || key.starts_with("call:attr_reader(")
        || key.starts_with("call:attr_writer(")
        || key.starts_with("call:attr_accessor(")
        || key.starts_with("call:define_method(")
        || key.starts_with("block:define_method(")
}

/// A call that assigns is known by its receiver, any other by its first
/// argument. A call with a block is not the same call without one.
fn call_key(name: &str, receiver: Option<&str>, first: Option<&str>, block: bool) -> String {
    let label = if block { "block" } else { "call" };
    if name.ends_with('=') && !matches!(name, "==" | "!=" | "<=" | ">=" | "===") {
        return format!("{label}:{}.{name}", receiver.unwrap_or_default());
    }
    let receiver = receiver.map(|receiver| format!("{receiver}.")).unwrap_or_default();
    let first = first.unwrap_or_default();
    // The spellings 'name' and "name" identify the same Ruby string.
    // Retain source spelling when changing quotes could change its meaning.
    let single_quoted = first.strip_prefix('\'').and_then(|text| text.strip_suffix('\''));
    if let Some(text) = single_quoted
        && !text.contains(['\'', '"', '\\'])
        && !["#{", "#@", "#$"].iter().any(|marker| text.contains(marker))
    {
        return format!(r#"{label}:{receiver}{name}("{text}")"#);
    }
    format!("{label}:{receiver}{name}({first})")
}
