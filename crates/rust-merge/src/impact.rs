//! Rust symbol/call-graph extraction for `ast_merge::impact`, built on
//! `tree_haver::parse_normalized_with_language_pack` (TSLP) and
//! `NormalizedTreeIndex::canonical_ast_fingerprint`.

use ast_merge::impact::{CallSite, FileFacts, SymbolRecord};
use std::collections::HashSet;
use tree_haver::{
    NormalizedTreeIndex, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

/// Extract Rust symbol definitions and call sites using TreeHaver's normalized tree.
pub fn extract_symbol_facts(source: &str, file: &str) -> FileFacts {
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "rust".to_string(),
        dialect: Some("rust".to_string()),
    });

    let mut facts =
        FileFacts { file: file.to_string(), language: "rust".to_string(), ..Default::default() };

    if !parsed.ok {
        facts.parse_errors.extend(parsed.diagnostics.iter().cloned());
        if facts.parse_errors.is_empty() {
            facts.parse_errors.push("TreeHaver could not parse Rust source".to_string());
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

    let mut scope = Vec::new();
    walk_items(&index, root, &mut scope, file, &mut facts);
    collect_calls(&index, root, file, &mut facts.calls);

    facts
}

fn walk_items(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    scope: &mut Vec<String>,
    file: &str,
    facts: &mut FileFacts,
) {
    for child in index.children(node) {
        match child.kind.as_str() {
            "function_item" => {
                extract_function(index, child, scope, file, facts);
            }
            "impl_item" => {
                let ty = child_by_field(index, child, "type")
                    .map(|n| n.source_fragment.trim().to_string())
                    .unwrap_or_default();
                if !ty.is_empty() {
                    scope.push(ty);
                    if let Some(body) = child_by_field(index, child, "body") {
                        walk_items(index, body, scope, file, facts);
                    }
                    scope.pop();
                }
            }
            "mod_item" => {
                let name = child_by_field(index, child, "name")
                    .map(|n| n.source_fragment.trim().to_string())
                    .unwrap_or_default();
                if !name.is_empty() {
                    scope.push(name);
                    if let Some(body) = child_by_field(index, child, "body") {
                        walk_items(index, body, scope, file, facts);
                    }
                    scope.pop();
                }
            }
            _ => {}
        }
    }
}

fn extract_function(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    scope: &[String],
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

    let id = if scope.is_empty() { name.clone() } else { format!("{}::{name}", scope.join("::")) };

    let exported = index
        .children(node)
        .into_iter()
        .any(|c| c.kind == "visibility_modifier" && c.source_fragment.trim().starts_with("pub"));

    let params = child_by_field(index, node, "parameters")
        .map(|p| collapse_ws(&p.source_fragment))
        .unwrap_or_else(|| "()".to_string());
    let ret = child_by_field(index, node, "return_type")
        .map(|r| format!(" -> {}", collapse_ws(&r.source_fragment)))
        .unwrap_or_default();
    let signature = format!("{params}{ret}");

    let body_node = child_by_field(index, node, "body");
    let body_fingerprint = body_node
        .map(|b| index.canonical_ast_fingerprint(b))
        .unwrap_or_else(|| "empty".to_string());

    let mut callees_set = HashSet::new();
    if let Some(b) = body_node {
        let mut body_calls = Vec::new();
        collect_calls(index, b, file, &mut body_calls);
        for c in body_calls {
            if let Some(q) = c.qualifier {
                callees_set.insert(format!("{q}::{}", c.name));
            } else {
                callees_set.insert(c.name);
            }
        }
    }
    let mut callees: Vec<String> = callees_set.into_iter().collect();
    callees.sort();

    facts.symbols.push(SymbolRecord {
        parameters: None,
        id,
        name,
        kind: "function".into(),
        signature,
        body_fingerprint,
        callees,
        exported,
        file: file.to_string(),
        line: node.span.start_point.row + 1,
    });
}

fn collect_calls(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    file: &str,
    calls: &mut Vec<CallSite>,
) {
    if node.kind == "call_expression" {
        if let Some(func) = child_by_field(index, node, "function") {
            let (qualifier, name) = match func.kind.as_str() {
                "field_expression" => {
                    let q = child_by_field(index, func, "value")
                        .map(|v| v.source_fragment.trim().to_string());
                    let n = child_by_field(index, func, "field")
                        .map(|f| f.source_fragment.trim().to_string())
                        .unwrap_or_default();
                    (q, n)
                }
                "scoped_identifier" => {
                    let q = child_by_field(index, func, "path")
                        .map(|p| p.source_fragment.trim().to_string());
                    let n = child_by_field(index, func, "name")
                        .map(|f| f.source_fragment.trim().to_string())
                        .unwrap_or_default();
                    (q, n)
                }
                _ => (None, func.source_fragment.trim().to_string()),
            };
            if !name.is_empty() {
                calls.push(CallSite {
                    arguments: None,
                    target: None,
                    offset: node.span.range.start_byte,
                    name,
                    qualifier,
                    file: file.to_string(),
                    line: node.span.start_point.row + 1,
                });
            }
        }
    }

    for child in index.children(node) {
        collect_calls(index, child, file, calls);
    }
}

fn child_by_field<'a>(
    index: &NormalizedTreeIndex<'a>,
    node: &NormalizedTreeNode,
    field: &str,
) -> Option<&'a NormalizedTreeNode> {
    index.children(node).into_iter().find(|c| c.field_name.as_deref() == Some(field))
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
