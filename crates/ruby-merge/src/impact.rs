//! Ruby symbol/call-graph extraction for `ast_merge::impact`, built on
//! `tree_haver::parse_normalized_with_language_pack` (TSLP) and
//! `NormalizedTreeIndex::canonical_ast_fingerprint`.

use ast_merge::impact::{
    CallShape, CallSite, CallableSignature, DynamicEscape, FileFacts, SymbolRecord,
};
use std::collections::HashSet;
use tree_haver::{
    NormalizedTreeIndex, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

const DYNAMIC_DISPATCH_METHODS: &[&str] = &[
    "send",
    "public_send",
    "__send__",
    "eval",
    "instance_eval",
    "class_eval",
    "module_eval",
    "const_get",
    "define_method",
    "define_singleton_method",
    "alias_method",
    "module_function",
];

/// Extract symbol definitions, call sites, and dynamic-dispatch escapes from
/// Ruby source using TreeHaver's normalized TSLP tree.
pub fn extract_symbol_facts(source: &str, file: &str) -> FileFacts {
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "ruby".to_string(),
        dialect: Some("ruby".to_string()),
    });

    let mut facts =
        FileFacts { file: file.to_string(), language: "ruby".to_string(), ..Default::default() };

    if !parsed.ok {
        facts.parse_errors.extend(parsed.diagnostics.iter().cloned());
        if facts.parse_errors.is_empty() {
            facts.parse_errors.push("TreeHaver could not parse Ruby source".to_string());
        }
        return facts;
    }

    let index = match NormalizedTreeIndex::new(&parsed.nodes) {
        Ok(idx) => idx,
        Err(err) => {
            facts.parse_errors.push(err);
            return facts;
        }
    };

    let root = match index.root(&parsed.root_id) {
        Ok(root) => root,
        Err(err) => {
            facts.parse_errors.push(err);
            return facts;
        }
    };

    let mut scope: Vec<String> = Vec::new();
    walk_scope(&index, root, &mut scope, false, file, &mut facts);

    // Also collect all call sites & dynamic escapes across the entire file for consumer analysis.
    let top_locals = collect_assigned_locals(&index, root);
    collect_calls_and_escapes(
        &index,
        root,
        &top_locals,
        file,
        &mut facts.calls,
        &mut facts.dynamic_escapes,
    );

    facts
}

fn walk_scope(
    index: &NormalizedTreeIndex<'_>,
    scope_node: &NormalizedTreeNode,
    scope: &mut Vec<String>,
    in_singleton_class: bool,
    file: &str,
    facts: &mut FileFacts,
) {
    let mut visibility = "public";

    for child in index.children(scope_node) {
        match child.kind.as_str() {
            "identifier" => match child.source_fragment.trim() {
                "public" => visibility = "public",
                "private" => visibility = "private",
                "protected" => visibility = "protected",
                _ => {}
            },
            "assignment" => {
                if let (Some(left), Some(right)) =
                    (child_by_field(index, child, "left"), child_by_field(index, child, "right"))
                    && left.kind == "constant"
                {
                    let name = left.source_fragment.clone();
                    let id = if scope.is_empty() {
                        name.clone()
                    } else {
                        format!("{}::{name}", scope.join("::"))
                    };
                    facts.symbols.push(SymbolRecord {
                        parameters: None,
                        id,
                        name,
                        kind: "constant".into(),
                        signature: String::new(),
                        body_fingerprint: index.canonical_ast_fingerprint(right),
                        callees: vec![],
                        exported: true,
                        file: file.into(),
                        line: child.span.start_point.row + 1,
                    });
                }
            }
            "call" => {
                // Handle `private def foo` or `private :foo`
                let method_name = child_by_field(index, child, "method")
                    .map(|n| n.source_fragment.trim())
                    .unwrap_or("");
                if let Some(args) = child_by_field(index, child, "arguments") {
                    for arg in
                        index.children(args).into_iter().filter(|a| a.kind == "simple_symbol")
                    {
                        let name = arg.source_fragment.trim_start_matches(':');
                        let sep = if in_singleton_class || method_name.ends_with("_class_method") {
                            "."
                        } else {
                            "#"
                        };
                        let id = format!("{}{sep}{name}", scope.join("::"));
                        if matches!(
                            method_name,
                            "private"
                                | "public"
                                | "protected"
                                | "private_class_method"
                                | "public_class_method"
                        ) && let Some(sym) = facts.symbols.iter_mut().find(|s| s.id == id)
                        {
                            sym.exported = method_name.starts_with("public");
                        }
                        if matches!(method_name, "attr_reader" | "attr_writer" | "attr_accessor") {
                            for suffix in ["", "="] {
                                if (suffix.is_empty() && method_name == "attr_writer")
                                    || (suffix == "=" && method_name == "attr_reader")
                                {
                                    continue;
                                }
                                facts.symbols.push(SymbolRecord {
                                    parameters: None,
                                    id: format!("{id}{suffix}"),
                                    name: format!("{name}{suffix}"),
                                    kind: "method".into(),
                                    signature: if suffix.is_empty() { "()" } else { "(_)" }.into(),
                                    body_fingerprint: "attribute".into(),
                                    callees: vec![],
                                    exported: visibility == "public",
                                    file: file.into(),
                                    line: child.span.start_point.row + 1,
                                });
                            }
                        }
                    }
                }
                if matches!(method_name, "private" | "protected" | "public") {
                    if let Some(args) = child_by_field(index, child, "arguments") {
                        for arg in index.children(args) {
                            if matches!(arg.kind.as_str(), "method" | "singleton_method") {
                                extract_method(
                                    index,
                                    arg,
                                    scope,
                                    in_singleton_class,
                                    method_name == "public",
                                    file,
                                    facts,
                                );
                            }
                        }
                    }
                }
            }
            "class" | "module" => {
                let name = child_by_field(index, child, "name")
                    .map(|n| n.source_fragment.trim().to_string())
                    .unwrap_or_default();
                if !name.is_empty() {
                    scope.push(name);
                    if let Some(body) = child_by_field(index, child, "body") {
                        walk_scope(index, body, scope, false, file, facts);
                    }
                    scope.pop();
                }
            }
            "singleton_class" => {
                if let Some(body) = child_by_field(index, child, "body") {
                    walk_scope(index, body, scope, true, file, facts);
                }
            }
            "method" | "singleton_method" => {
                extract_method(
                    index,
                    child,
                    scope,
                    in_singleton_class,
                    visibility == "public" || child.kind == "singleton_method",
                    file,
                    facts,
                );
            }
            "body_statement" => {
                walk_scope(index, child, scope, in_singleton_class, file, facts);
            }
            _ => {}
        }
    }
}

fn extract_method(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    scope: &[String],
    in_singleton_class: bool,
    exported: bool,
    file: &str,
    facts: &mut FileFacts,
) {
    let Some(name_node) = child_by_field(index, node, "name") else {
        return;
    };
    let name = name_node.source_fragment.trim().to_string();
    if name.is_empty() {
        return;
    }

    let is_singleton = node.kind == "singleton_method" || in_singleton_class;
    let id = if let Some(obj) = child_by_field(index, node, "object").filter(|n| n.kind != "self") {
        format!("{}.{name}", obj.source_fragment)
    } else if scope.is_empty() {
        if is_singleton { format!("self.{name}") } else { name.clone() }
    } else {
        let sep = if is_singleton { "." } else { "#" };
        format!("{}{sep}{name}", scope.join("::"))
    };

    let params_node = child_by_field(index, node, "parameters");
    let signature =
        params_node.map(|p| normalize_signature(index, p)).unwrap_or_else(|| "()".to_string());

    let mut param_names = HashSet::new();
    if let Some(p) = params_node {
        collect_param_names(index, p, &mut param_names);
    }

    let body_node = child_by_field(index, node, "body");
    let mut body_fingerprint = body_node
        .map(|b| index.canonical_ast_fingerprint(b))
        .unwrap_or_else(|| "empty".to_string());

    if let Some(params) = params_node {
        for param in index.children(params) {
            if let Some(value) = child_by_field(index, param, "value") {
                body_fingerprint.push_str(&index.canonical_ast_fingerprint(value));
            }
        }
    }
    let mut callees_set: HashSet<String> = HashSet::new();
    if let Some(b) = body_node {
        let mut locals = param_names;
        locals.extend(collect_assigned_locals(index, b));
        collect_body_callees(index, b, &locals, &mut callees_set);
        for item in std::iter::once(b).chain(index.descendants(b)) {
            if item.kind == "constant" || item.kind == "scope_resolution" {
                callees_set.insert(format!("{}::{}", scope.join("::"), item.source_fragment));
                callees_set.insert(item.source_fragment.clone());
            }
        }
    }
    let prefix = &id[..id.len() - name.len()];
    let mut callees: Vec<String> = callees_set
        .into_iter()
        .map(|c| {
            if c.contains('.')
                || c.contains('#')
                || c.contains("::")
                || c.starts_with(char::is_uppercase)
            {
                c
            } else {
                format!("{prefix}{c}")
            }
        })
        .collect();
    callees.sort();

    facts.symbols.push(SymbolRecord {
        parameters: parameter_shape(index, params_node),
        id,
        name,
        kind: if is_singleton { "singleton_method".into() } else { "method".into() },
        signature,
        body_fingerprint,
        callees,
        exported,
        file: file.to_string(),
        line: node.span.start_point.row + 1,
    });
}

fn parameter_shape(
    index: &NormalizedTreeIndex<'_>,
    params: Option<&NormalizedTreeNode>,
) -> Option<CallableSignature> {
    let mut shape = CallableSignature::default();
    if let Some(params) = params {
        for n in index.children(params).into_iter().filter(|n| n.named) {
            match n.kind.as_str() {
                "identifier" | "destructured_parameter" => shape.required += 1,
                "optional_parameter" => shape.optional += 1,
                "keyword_parameter" => {
                    let key = child_by_field(index, n, "name")?.source_fragment.clone();
                    if child_by_field(index, n, "value").is_some() {
                        shape.optional_keywords.push(key)
                    } else {
                        shape.required_keywords.push(key)
                    }
                }
                "comment" | "block_parameter" => {}
                _ => return None,
            }
        }
    }
    Some(shape)
}

fn call_shape(index: &NormalizedTreeIndex<'_>, node: &NormalizedTreeNode) -> Option<CallShape> {
    let mut shape = CallShape { positional: 0, keywords: vec![] };
    if let Some(args) = child_by_field(index, node, "arguments") {
        for arg in index.children(args).into_iter().filter(|a| a.named) {
            match arg.kind.as_str() {
                "pair" => {
                    let key = child_by_field(index, arg, "key")?;
                    if key.kind != "hash_key_symbol" {
                        return None;
                    }
                    shape.keywords.push(key.source_fragment.clone());
                }
                "splat_argument" | "hash_splat_argument" | "forward_argument" => return None,
                "block_argument" | "comment" => {}
                _ => shape.positional += 1,
            }
        }
    }
    Some(shape)
}

fn normalize_signature(
    index: &NormalizedTreeIndex<'_>,
    params_node: &NormalizedTreeNode,
) -> String {
    let parts = index
        .children(params_node)
        .into_iter()
        .filter(|n| n.named && n.kind != "comment")
        .map(|n| match n.kind.as_str() {
            "identifier" => "_".to_string(),
            "optional_parameter" => "_=?".to_string(),
            "keyword_parameter" => format!(
                "{}:{}",
                child_by_field(index, n, "name").map_or("", |p| p.source_fragment.as_str()),
                if child_by_field(index, n, "value").is_some() { "?" } else { "" }
            ),
            _ => n.source_fragment.clone(),
        })
        .collect::<Vec<_>>();
    format!("({})", parts.join(", "))
}

fn collect_param_names(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    out: &mut HashSet<String>,
) {
    if node.kind == "identifier" {
        out.insert(node.source_fragment.trim().to_string());
        return;
    }
    for child in index.children(node) {
        if child.field_name.as_deref() == Some("value") {
            continue;
        }
        collect_param_names(index, child, out);
    }
}

fn collect_assigned_locals(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
) -> HashSet<String> {
    let mut locals = HashSet::new();
    for desc in index.descendants(node) {
        if desc.kind == "assignment" || desc.kind == "operator_assignment" {
            if let Some(left) = child_by_field(index, desc, "left") {
                if left.kind == "identifier" {
                    locals.insert(left.source_fragment.trim().to_string());
                }
            }
        } else if desc.kind == "block_parameters" {
            collect_param_names(index, desc, &mut locals);
        }
    }
    locals
}

fn collect_body_callees(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    locals: &HashSet<String>,
    callees: &mut HashSet<String>,
) {
    match node.kind.as_str() {
        "call" => {
            if let Some(method_node) = child_by_field(index, node, "method") {
                let m = method_node.source_fragment.trim();
                if !m.is_empty() {
                    if let Some(recv) = child_by_field(index, node, "receiver") {
                        let r = recv.source_fragment.trim();
                        if !r.is_empty() && r != "self" {
                            callees.insert(format!("{r}.{m}"));
                        }
                    }
                    if child_by_field(index, node, "receiver").is_none_or(|r| r.kind == "self") {
                        callees.insert(m.to_string());
                    }
                }
            }
        }
        "identifier" => {
            // In tree-sitter-ruby, a paren-free zero-arg method call (`helper`) parses
            // as an `identifier` when not in an assignment LHS, parameter, or method name.
            if !is_non_call_identifier(index, node) {
                let name = node.source_fragment.trim();
                if !name.is_empty() && !locals.contains(name) {
                    callees.insert(name.to_string());
                }
            }
        }
        // Do not descend into nested string/comment/symbol literals.
        "string_content" | "comment" | "simple_symbol" | "hash_key_symbol" => return,
        _ => {}
    }

    for child in index.children(node) {
        collect_body_callees(index, child, locals, callees);
    }
}

fn collect_calls_and_escapes(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    locals: &HashSet<String>,
    file: &str,
    calls: &mut Vec<CallSite>,
    escapes: &mut Vec<DynamicEscape>,
) {
    match node.kind.as_str() {
        "string_content" | "comment" | "simple_symbol" | "hash_key_symbol" => return,
        "method" | "singleton_method" => {
            // Recurse into method body with method-local scope so params aren't treated as bare calls.
            let mut inner_locals = locals.clone();
            if let Some(p) = child_by_field(index, node, "parameters") {
                collect_param_names(index, p, &mut inner_locals);
            }
            if let Some(b) = child_by_field(index, node, "body") {
                inner_locals.extend(collect_assigned_locals(index, b));
                collect_calls_and_escapes(index, b, &inner_locals, file, calls, escapes);
            }
            return;
        }
        "call" => {
            if let Some(method_node) = child_by_field(index, node, "method") {
                let name = method_node.source_fragment.trim().to_string();
                let qualifier = child_by_field(index, node, "receiver")
                    .map(|r| r.source_fragment.trim().to_string())
                    .filter(|r| !r.is_empty() && r != "self");
                let line = node.span.start_point.row + 1;

                if DYNAMIC_DISPATCH_METHODS.contains(&name.as_str()) {
                    escapes.push(DynamicEscape {
                        kind: name.clone(),
                        file: file.to_string(),
                        line,
                        snippet: node
                            .source_fragment
                            .lines()
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_string(),
                    });
                }

                if !name.is_empty() {
                    let target =
                        child_by_field(index, node, "receiver").and_then(|receiver| match receiver
                            .kind
                            .as_str()
                        {
                            "constant" | "scope_resolution" => Some(format!(
                                "{}.{name}",
                                receiver.source_fragment.trim_start_matches("::")
                            )),
                            "call"
                                if child_by_field(index, receiver, "method")?.source_fragment
                                    == "new" =>
                            {
                                let owner = child_by_field(index, receiver, "receiver")?;
                                matches!(owner.kind.as_str(), "constant" | "scope_resolution")
                                    .then(|| format!("{}#{name}", owner.source_fragment))
                            }
                            _ => None,
                        });
                    calls.push(CallSite {
                        arguments: call_shape(index, node),
                        target,
                        offset: node.span.range.start_byte,
                        name,
                        qualifier,
                        file: file.to_string(),
                        line,
                    });
                }
            }
        }
        "scope_resolution" | "constant" => {
            calls.push(CallSite {
                arguments: None,
                target: Some(node.source_fragment.clone()),
                offset: node.span.range.start_byte,
                name: node.source_fragment.clone(),
                qualifier: None,
                file: file.into(),
                line: node.span.start_point.row + 1,
            });
        }
        "identifier" if !is_non_call_identifier(index, node) => {
            let name = node.source_fragment.trim().to_string();
            if !name.is_empty()
                && !locals.contains(&name)
                && !matches!(
                    name.as_str(),
                    "public" | "private" | "protected" | "require" | "require_relative"
                )
            {
                calls.push(CallSite {
                    arguments: None,
                    target: None,
                    offset: node.span.range.start_byte,
                    name,
                    qualifier: None,
                    file: file.to_string(),
                    line: node.span.start_point.row + 1,
                });
            }
        }
        _ => {}
    }

    for child in index.children(node) {
        collect_calls_and_escapes(index, child, locals, file, calls, escapes);
    }
}

fn is_non_call_identifier(index: &NormalizedTreeIndex<'_>, node: &NormalizedTreeNode) -> bool {
    if matches!(node.field_name.as_deref(), Some("name" | "method" | "left")) {
        return true;
    }
    let Some(parent_id) = node.parent_id.as_deref() else {
        return false;
    };
    let Some(parent) = index.node(parent_id) else {
        return false;
    };
    matches!(
        parent.kind.as_str(),
        "method_parameters"
            | "block_parameters"
            | "optional_parameter"
            | "keyword_parameter"
            | "splat_parameter"
            | "hash_splat_parameter"
            | "block_parameter"
            | "pair"
            | "symbol"
    )
}

fn child_by_field<'a>(
    index: &NormalizedTreeIndex<'a>,
    node: &NormalizedTreeNode,
    field: &str,
) -> Option<&'a NormalizedTreeNode> {
    index.children(node).into_iter().find(|c| c.field_name.as_deref() == Some(field))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_ruby_methods_callees_and_ignores_string_literals() {
        let src = r#"
class Calc
  def add(a, b)
    # comment
    helper
    a + b
  end

  private

  def helper
    "send eval const_get"
  end
end
"#;
        let facts = extract_symbol_facts(src, "calc.rb");
        assert!(facts.parse_errors.is_empty());
        assert!(facts.dynamic_escapes.is_empty(), "string literal must not trigger escape");
        let add = facts.symbols.iter().find(|s| s.id == "Calc#add").expect("Calc#add");
        assert!(add.exported);
        assert_eq!(add.signature, "(_, _)");
        assert!(add.callees.contains(&"Calc#helper".to_string()));
        let helper = facts.symbols.iter().find(|s| s.id == "Calc#helper").expect("Calc#helper");
        assert!(!helper.exported);
    }
}
