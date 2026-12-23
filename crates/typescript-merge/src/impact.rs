//! TypeScript/JavaScript symbol/call-graph extraction for `ast_merge::impact`,
//! built on `tree_haver::parse_normalized_with_language_pack` (TSLP) and
//! `NormalizedTreeIndex::canonical_ast_fingerprint`.

use ast_merge::impact::{CallSite, DynamicEscape, FileFacts, SymbolRecord};
use std::collections::HashSet;
use tree_haver::{
    NormalizedTreeIndex, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

/// Extract TypeScript/TSX/JS symbol definitions, call sites, and dynamic escapes
/// using TreeHaver's normalized tree.
pub fn extract_symbol_facts(source: &str, file: &str, is_tsx: bool) -> FileFacts {
    let language = if is_tsx { "tsx" } else { "typescript" };
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: language.to_string(),
        dialect: Some(language.to_string()),
    });

    let mut facts =
        FileFacts { file: file.to_string(), language: language.to_string(), ..Default::default() };

    if !parsed.ok {
        facts.parse_errors.extend(parsed.diagnostics.iter().cloned());
        if facts.parse_errors.is_empty() {
            facts.parse_errors.push(format!("TreeHaver could not parse {language} source"));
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

    walk_statements(&index, root, false, &mut Vec::new(), file, &mut facts);
    collect_calls_and_escapes(&index, root, file, &mut facts.calls, &mut facts.dynamic_escapes);

    facts
}

fn walk_statements(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    exported: bool,
    scope: &mut Vec<String>,
    file: &str,
    facts: &mut FileFacts,
) {
    for child in index.children(node) {
        match child.kind.as_str() {
            "export_statement" => {
                walk_statements(index, child, true, scope, file, facts);
            }
            "function_declaration" => {
                extract_function(index, child, exported, scope, file, facts);
            }
            "class_declaration" => {
                let name = child_by_field(index, child, "name")
                    .map(|n| n.source_fragment.trim().to_string())
                    .unwrap_or_default();
                if !name.is_empty() {
                    scope.push(name);
                    if let Some(body) = child_by_field(index, child, "body") {
                        for member in index.children(body) {
                            if member.kind == "method_definition" {
                                extract_function(index, member, exported, scope, file, facts);
                            }
                        }
                    }
                    scope.pop();
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                for decl in index.children(child) {
                    if decl.kind == "variable_declarator" {
                        let name = child_by_field(index, decl, "name")
                            .map(|n| n.source_fragment.trim().to_string())
                            .unwrap_or_default();
                        if let Some(value) = child_by_field(index, decl, "value") {
                            if matches!(
                                value.kind.as_str(),
                                "arrow_function" | "function_expression"
                            ) && !name.is_empty()
                            {
                                extract_named_callable(
                                    index, value, &name, exported, scope, file, facts,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn extract_function(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    exported: bool,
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
    extract_named_callable(index, node, &name, exported, scope, file, facts);
}

fn extract_named_callable(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    name: &str,
    exported: bool,
    scope: &[String],
    file: &str,
    facts: &mut FileFacts,
) {
    let id =
        if scope.is_empty() { name.to_string() } else { format!("{}.{name}", scope.join(".")) };

    let params = child_by_field(index, node, "parameters")
        .or_else(|| child_by_field(index, node, "parameter"))
        .map(|p| collapse_ws(&p.source_fragment))
        .unwrap_or_else(|| "()".to_string());
    let ret = child_by_field(index, node, "return_type")
        .map(|r| collapse_ws(&r.source_fragment))
        .unwrap_or_default();
    let signature = format!("{params}{ret}");

    let body_node = child_by_field(index, node, "body");
    let body_fingerprint = body_node
        .map(|b| index.canonical_ast_fingerprint(b))
        .unwrap_or_else(|| "empty".to_string());

    let mut callees_set = HashSet::new();
    if let Some(b) = body_node {
        let mut body_calls = Vec::new();
        let mut dummy_escapes = Vec::new();
        collect_calls_and_escapes(index, b, file, &mut body_calls, &mut dummy_escapes);
        for c in body_calls {
            if let Some(q) = c.qualifier {
                callees_set.insert(format!("{q}.{}", c.name));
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
        name: name.to_string(),
        kind: node.kind.clone(),
        signature,
        body_fingerprint,
        callees,
        exported,
        file: file.to_string(),
        line: node.span.start_point.row + 1,
    });
}

fn collect_calls_and_escapes(
    index: &NormalizedTreeIndex<'_>,
    node: &NormalizedTreeNode,
    file: &str,
    calls: &mut Vec<CallSite>,
    escapes: &mut Vec<DynamicEscape>,
) {
    if node.kind == "call_expression" {
        if let Some(func) = child_by_field(index, node, "function") {
            let line = node.span.start_point.row + 1;
            match func.kind.as_str() {
                "member_expression" => {
                    let q = child_by_field(index, func, "object")
                        .map(|o| o.source_fragment.trim().to_string());
                    let n = child_by_field(index, func, "property")
                        .map(|p| p.source_fragment.trim().to_string())
                        .unwrap_or_default();
                    if !n.is_empty() {
                        calls.push(CallSite {
                            arguments: None,
                            target: None,
                            offset: node.span.range.start_byte,
                            name: n,
                            qualifier: q,
                            file: file.to_string(),
                            line,
                        });
                    }
                }
                "subscript_expression" => {
                    escapes.push(DynamicEscape {
                        kind: "dynamic_bracket_call".into(),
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
                _ => {
                    let name = func.source_fragment.trim().to_string();
                    if matches!(name.as_str(), "eval" | "Function") {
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
                        calls.push(CallSite {
                            arguments: None,
                            target: None,
                            offset: node.span.range.start_byte,
                            name,
                            qualifier: None,
                            file: file.to_string(),
                            line,
                        });
                    }
                }
            }
        }
    }

    for child in index.children(node) {
        collect_calls_and_escapes(index, child, file, calls, escapes);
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
