use std::collections::{BTreeMap, HashMap};

use ast_merge::{
    LayoutOwner, NormalizedCommentEvidence, OwnedSourceRegion,
    augment_normalized_comments_with_evidence,
};
use tree_haver::{
    ByteRange, NormalizedTreeNode, ParserRequest, parse_normalized_with_language_pack,
};

use crate::{JsonAnalysis, JsonDialect, JsonOwner, JsonOwnerKind, JsonRootKind};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum JsonSemanticValue {
    Object(BTreeMap<String, JsonSemanticValue>),
    Array(Vec<JsonSemanticValue>),
    Scalar { kind: String, value: String },
}

#[derive(Clone, Debug)]
pub(crate) struct JsonSyntaxMember {
    pub node_id: String,
    pub key: String,
    pub pair_range: ByteRange,
    pub owned_region: OwnedSourceRegion,
    pub pair_source: String,
    pub value: JsonSyntaxValue,
}

#[derive(Clone, Debug)]
pub(crate) struct JsonSyntaxValue {
    pub node_id: String,
    pub range: ByteRange,
    pub owned_region: OwnedSourceRegion,
    pub source: String,
    pub semantic: JsonSemanticValue,
    pub members: Vec<JsonSyntaxMember>,
    pub elements: Vec<JsonSyntaxValue>,
}

#[derive(Clone, Debug)]
pub(crate) struct JsonSyntaxDocument {
    pub source: String,
    pub root: JsonSyntaxValue,
    pub comment_augmentation: NormalizedCommentEvidence,
}

pub(crate) fn parser_language(dialect: JsonDialect) -> &'static str {
    match dialect {
        JsonDialect::Json => "json",
        JsonDialect::Jsonc | JsonDialect::Json5 => "json5",
    }
}

pub(crate) fn parse_document(
    source: &str,
    dialect: JsonDialect,
) -> Result<JsonSyntaxDocument, String> {
    let language = parser_language(dialect);
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: language.to_string(),
        dialect: Some(
            match dialect {
                JsonDialect::Json => "json",
                JsonDialect::Jsonc => "jsonc",
                JsonDialect::Json5 => "json5",
            }
            .to_string(),
        ),
    });
    if !parsed.ok {
        return Err(parsed
            .diagnostics
            .first()
            .cloned()
            .unwrap_or_else(|| format!("TreeHaver could not parse {language} source.")));
    }
    document_from_nodes(source, dialect, &parsed.root_id, &parsed.nodes)
}

pub(crate) fn document_from_nodes(
    source: &str,
    dialect: JsonDialect,
    root_id: &str,
    parsed_nodes: &[NormalizedTreeNode],
) -> Result<JsonSyntaxDocument, String> {
    if dialect == JsonDialect::Json && parsed_nodes.iter().any(|node| node.kind == "comment") {
        return Err("Comments are not supported in strict JSON.".to_string());
    }
    if dialect == JsonDialect::Jsonc {
        validate_jsonc_nodes(parsed_nodes)?;
    }

    let nodes = parsed_nodes.iter().map(|node| (node.id.as_str(), node)).collect::<HashMap<_, _>>();
    let root = nodes
        .get(root_id)
        .copied()
        .ok_or_else(|| "TreeHaver normalized parse omitted its root node.".to_string())?;
    let value_node = find_root_value(root, &nodes).ok_or_else(|| {
        "TreeHaver normalized parse did not contain a JSON root value.".to_string()
    })?;
    let root = build_value(value_node, &nodes)?;
    let comment_augmentation = json_comment_augmentation(source, &root, parsed_nodes)?;
    Ok(JsonSyntaxDocument { source: source.to_string(), root, comment_augmentation })
}

pub(crate) fn validate_jsonc_nodes(nodes: &[NormalizedTreeNode]) -> Result<(), String> {
    for node in nodes {
        let reason = match node.kind.as_str() {
            "identifier" => Some("unquoted object keys are JSON5-only"),
            "string" if serde_json::from_str::<String>(&node.source_fragment).is_err() => {
                Some("single-quoted strings and JSON5 escapes are not supported")
            }
            "number"
                if serde_json::from_str::<serde_json::Value>(&node.source_fragment).is_err() =>
            {
                Some("JSON5 numeric literals are not supported")
            }
            _ => None,
        };
        if let Some(reason) = reason {
            return Err(format!(
                "JSONC rejects {reason} at line {}, column {}.",
                node.span.start_point.row + 1,
                node.span.start_point.column + 1
            ));
        }
    }
    Ok(())
}

pub(crate) fn analyze_document(source: &str, dialect: JsonDialect) -> Result<JsonAnalysis, String> {
    let document = parse_document(source, dialect)?;
    Ok(analyze_syntax(document, dialect))
}

pub(crate) fn analyze_syntax(document: JsonSyntaxDocument, dialect: JsonDialect) -> JsonAnalysis {
    let root_kind = match document.root.semantic {
        JsonSemanticValue::Object(_) => JsonRootKind::Object,
        JsonSemanticValue::Array(_) => JsonRootKind::Array,
        JsonSemanticValue::Scalar { .. } => JsonRootKind::Scalar,
    };
    let mut owners = Vec::new();
    collect_owners(&document.root, "", &mut owners);
    owners.sort_by(|left, right| left.path.cmp(&right.path));

    JsonAnalysis {
        dialect,
        allows_comments: matches!(dialect, JsonDialect::Jsonc | JsonDialect::Json5),
        normalized_source: document.source,
        root_kind,
        owners,
        comment_regions: document.comment_augmentation.augmentation.regions,
        layout_gaps: document.comment_augmentation.augmentation.gaps,
        comment_attachments: document.comment_augmentation.augmentation.attachments,
    }
}

fn json_comment_augmentation(
    source: &str,
    root: &JsonSyntaxValue,
    nodes: &[NormalizedTreeNode],
) -> Result<NormalizedCommentEvidence, String> {
    let owners = if root.members.is_empty() {
        root.elements
            .iter()
            .map(|element| layout_owner(&element.node_id, &element.owned_region))
            .collect::<Vec<_>>()
    } else {
        root.members
            .iter()
            .map(|member| layout_owner(&member.value.node_id, &member.owned_region))
            .collect::<Vec<_>>()
    };
    let owners = if owners.windows(2).any(|pair| pair[1].start_line <= pair[0].end_line) {
        vec![layout_owner(&root.node_id, &root.owned_region)]
    } else {
        owners
    };
    augment_normalized_comments_with_evidence(source, &owners, nodes, "slash_comment", |text| {
        normalize_json_comment(text)
    })
}

fn layout_owner(node_id: &str, region: &OwnedSourceRegion) -> LayoutOwner {
    LayoutOwner {
        owner_id: node_id.to_string(),
        start_line: region.start_line,
        end_line: region.end_line,
    }
}

fn normalize_json_comment(text: &str) -> String {
    text.trim()
        .strip_prefix("//")
        .or_else(|| text.trim().strip_prefix("/*"))
        .unwrap_or_else(|| text.trim().trim_start_matches('*'))
        .trim_end_matches("*/")
        .trim()
        .to_string()
}

pub fn json_semantically_equivalent(
    left_source: &str,
    right_source: &str,
    dialect: JsonDialect,
) -> Result<bool, String> {
    let left = parse_document(left_source, dialect)?;
    let right = parse_document(right_source, dialect)?;
    Ok(left.root.semantic == right.root.semantic)
}

fn collect_owners(value: &JsonSyntaxValue, path: &str, owners: &mut Vec<JsonOwner>) {
    for member in &value.members {
        let child_path = join_path(path, &member.key);
        owners.push(JsonOwner {
            path: child_path.clone(),
            owner_kind: JsonOwnerKind::Member,
            match_key: Some(member.key.clone()),
            source_fragment: Some(member.pair_source.clone()),
        });
        collect_owners(&member.value, &child_path, owners);
    }
    for (index, element) in value.elements.iter().enumerate() {
        let child_path = format!("{path}/{index}");
        owners.push(JsonOwner {
            path: child_path.clone(),
            owner_kind: JsonOwnerKind::Element,
            match_key: None,
            source_fragment: Some(element.source.clone()),
        });
        collect_owners(element, &child_path, owners);
    }
}

fn find_root_value<'a>(
    node: &'a NormalizedTreeNode,
    nodes: &HashMap<&str, &'a NormalizedTreeNode>,
) -> Option<&'a NormalizedTreeNode> {
    if json_value_kind(&node.kind) {
        return Some(node);
    }
    node.child_ids
        .iter()
        .filter_map(|id| nodes.get(id.as_str()).copied())
        .find_map(|child| find_root_value(child, nodes))
}

fn json_value_kind(kind: &str) -> bool {
    matches!(
        kind,
        "object"
            | "array"
            | "string"
            | "number"
            | "true"
            | "false"
            | "null"
            | "identifier"
            | "unary_expression"
    )
}

fn build_value(
    node: &NormalizedTreeNode,
    nodes: &HashMap<&str, &NormalizedTreeNode>,
) -> Result<JsonSyntaxValue, String> {
    let range = node.span.range.clone();
    let owned_region = owned_region(node);
    match node.kind.as_str() {
        "object" => build_object(node, nodes, range),
        "array" => {
            let elements = semantic_children(node, nodes)
                .filter(|child| json_value_kind(&child.kind))
                .map(|child| build_value(child, nodes))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(JsonSyntaxValue {
                node_id: node.id.clone(),
                range,
                owned_region,
                source: node.source_fragment.clone(),
                semantic: JsonSemanticValue::Array(
                    elements.iter().map(|element| element.semantic.clone()).collect(),
                ),
                members: vec![],
                elements,
            })
        }
        _ => Ok(JsonSyntaxValue {
            node_id: node.id.clone(),
            range,
            owned_region,
            source: node.source_fragment.clone(),
            semantic: JsonSemanticValue::Scalar {
                kind: node.kind.clone(),
                value: normalized_scalar(node),
            },
            members: vec![],
            elements: vec![],
        }),
    }
}

fn build_object(
    node: &NormalizedTreeNode,
    nodes: &HashMap<&str, &NormalizedTreeNode>,
    range: ByteRange,
) -> Result<JsonSyntaxValue, String> {
    let pair_nodes = semantic_children(node, nodes)
        .filter(|child| matches!(child.kind.as_str(), "pair" | "member"));
    let mut members = Vec::new();
    let mut semantic = BTreeMap::new();
    for pair in pair_nodes {
        let children = semantic_children(pair, nodes).collect::<Vec<_>>();
        let key_node = children
            .iter()
            .copied()
            .find(|child| child.field_name.as_deref() == Some("key"))
            .or_else(|| children.first().copied())
            .ok_or_else(|| format!("JSON {} node omitted its key.", pair.kind))?;
        let value_node = children
            .iter()
            .copied()
            .find(|child| child.field_name.as_deref() == Some("value"))
            .or_else(|| children.iter().copied().find(|child| child.id != key_node.id))
            .ok_or_else(|| format!("JSON {} node omitted its value.", pair.kind))?;
        let key = normalized_key(&key_node.source_fragment);
        let value = build_value(value_node, nodes)?;
        semantic.insert(key.clone(), value.semantic.clone());
        members.push(JsonSyntaxMember {
            node_id: pair.id.clone(),
            key,
            pair_range: pair.span.range.clone(),
            owned_region: owned_region(pair),
            pair_source: pair.source_fragment.clone(),
            value,
        });
    }

    Ok(JsonSyntaxValue {
        node_id: node.id.clone(),
        range,
        owned_region: owned_region(node),
        source: node.source_fragment.clone(),
        semantic: JsonSemanticValue::Object(semantic),
        members,
        elements: vec![],
    })
}

fn owned_region(node: &NormalizedTreeNode) -> OwnedSourceRegion {
    OwnedSourceRegion {
        node_id: node.id.clone(),
        region_kind: "node".to_string(),
        start_byte: node.span.range.start_byte,
        end_byte: node.span.range.end_byte,
        start_line: node.span.start_point.row + 1,
        end_line: node.span.end_point.row + 1,
    }
}

fn semantic_children<'a>(
    node: &'a NormalizedTreeNode,
    nodes: &'a HashMap<&str, &'a NormalizedTreeNode>,
) -> impl Iterator<Item = &'a NormalizedTreeNode> + 'a {
    node.child_ids
        .iter()
        .filter_map(|id| nodes.get(id.as_str()).copied())
        .filter(|child| child.named && child.kind != "comment")
}

fn normalized_key(source: &str) -> String {
    let source = source.trim();
    if source.starts_with('"') {
        return serde_json::from_str::<String>(source).unwrap_or_else(|_| source.to_string());
    }
    if source.starts_with('\'') && source.ends_with('\'') && source.len() >= 2 {
        return source[1..source.len() - 1].replace("\\'", "'").replace("\\\\", "\\");
    }
    source.to_string()
}

fn normalized_scalar(node: &NormalizedTreeNode) -> String {
    let source = node.source_fragment.trim();
    if node.kind == "string" && source.starts_with('"') {
        return serde_json::from_str::<String>(source).unwrap_or_else(|_| source.to_string());
    }
    if node.kind == "string"
        && source.starts_with('\'')
        && source.ends_with('\'')
        && source.len() >= 2
    {
        return source[1..source.len() - 1].replace("\\'", "'").replace("\\\\", "\\");
    }
    source.to_string()
}

fn join_path(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_strict_json_members_from_tree_haver() {
        let source = "{\r\n  \"name\" : \"structuredmerge\",\r\n  \"enabled\": true\r\n}\r\n";
        let document = parse_document(source, JsonDialect::Json).unwrap();

        assert_eq!(document.source, source);
        assert_eq!(document.root.source, source.trim());
        assert_eq!(document.root.members.len(), 2);
        assert_eq!(document.root.members[0].key, "name");
        assert_eq!(document.root.members[0].pair_source, "\"name\" : \"structuredmerge\"");
        assert_eq!(document.root.members[0].value.source, "\"structuredmerge\"");
    }

    #[test]
    fn uses_the_json5_grammar_for_jsonc_and_json5() {
        let jsonc =
            parse_document("{\n  // note\n  \"enabled\": true\n}\n", JsonDialect::Jsonc).unwrap();
        let json5 =
            parse_document("{\n  first: 1,\n  second: 2,\n}\n", JsonDialect::Json5).unwrap();

        assert_eq!(jsonc.root.members[0].key, "enabled");
        assert_eq!(
            json5.root.members.iter().map(|member| member.key.as_str()).collect::<Vec<_>>(),
            ["first", "second"]
        );
    }

    #[test]
    fn rejects_malformed_source_through_tree_haver() {
        let error = parse_document("{\"enabled\": tru", JsonDialect::Json).unwrap_err();
        assert!(error.contains("tree-sitter-language-pack reported syntax errors for json"));
    }
}
