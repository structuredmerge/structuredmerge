#![doc = include_str!("../README.md")]
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};
use tree_sitter_language_pack::{Pack, PackConfig, ProcessConfig};

pub const PACKAGE_NAME: &str = "tree-haver";

pub mod dotenv;
pub mod language_pack_provider;
pub mod parsed;
pub mod service;
pub mod source;

pub trait AnalysisHandle {
    fn kind(&self) -> &'static str;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParserRequest {
    pub source: String,
    pub language: String,
    pub dialect: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackendReference {
    pub id: String,
    pub family: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticCategory {
    ParseError,
    UnsupportedFeature,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub severity: DiagnosticSeverity,
    pub category: DiagnosticCategory,
    pub message: String,
    pub path: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolicySurface {
    Fallback,
    Array,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyReference {
    pub surface: PolicySurface,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseResult<TAnalysis> {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub analysis: Option<TAnalysis>,
    pub policies: Vec<PolicyReference>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdapterInfo {
    pub backend: String,
    pub backend_ref: Option<BackendReference>,
    pub supports_dialects: bool,
    pub supported_policies: Vec<PolicyReference>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeatureProfile {
    pub backend: String,
    pub backend_ref: Option<BackendReference>,
    pub supports_dialects: bool,
    pub supported_policies: Vec<PolicyReference>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ParserIdentity {
    pub name: String,
    pub version: String,
    pub implementation: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LanguageVersion {
    pub version: String,
    pub dialect: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackendCapability {
    pub backend_ref: BackendReference,
    pub language: String,
    pub parser_identity: ParserIdentity,
    pub language_version: LanguageVersion,
    pub parse_error_behavior: String,
    pub source_span_support: String,
    pub source_fragment_support: String,
    pub render_strategies: Vec<String>,
    pub semantic_role_support: String,
    pub normalized_tree_support: bool,
    pub native_node_access: bool,
    #[serde(default)]
    pub known_node_kinds: Vec<String>,
    #[serde(default)]
    pub known_fields: Vec<String>,
    #[serde(default)]
    pub grammar_inventory: String,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ParseErrorNode {
    pub kind: String,
    pub span: SourceSpan,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ParseErrorTolerance {
    pub backend_ref: BackendReference,
    pub language: String,
    pub behavior: String,
    pub tolerates_errors: bool,
    pub error_nodes: Vec<ParseErrorNode>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NativeParserProvider {
    pub id: String,
    pub family: String,
    pub language: String,
    pub operations: Vec<String>,
    pub retains_native_tree: bool,
    pub native_tree_visibility: String,
    pub metadata_policy: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NativeProviderMetadata {
    pub provider_id: String,
    pub family: String,
    pub host_language: String,
    pub target_language: String,
    pub parser_name: String,
    pub parser_version: String,
    pub language_version: String,
    pub dialect: String,
    pub parse_error_behavior: String,
    pub source_span_support: String,
    pub render_support: String,
    pub semantic_role_support: String,
    pub retains_native_tree: bool,
    pub native_tree_visibility: String,
    pub metadata_policy: String,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NormalizedParseResult {
    pub ok: bool,
    pub backend_capability: BackendCapability,
    pub root_id: String,
    pub nodes: Vec<NormalizedTreeNode>,
    pub parse_error_tolerance: ParseErrorTolerance,
    pub source_fragments_available: bool,
    pub diagnostics: Vec<String>,
    pub metadata: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TreeHaverProfile {
    pub profile_id: String,
    pub language: String,
    pub backend_ref: BackendReference,
    pub provider_id: String,
    pub node_roles: Vec<NodeRole>,
    pub normalized_node_fields: Vec<String>,
    pub optional_node_features: Vec<String>,
    pub unsupported_defaults: BTreeMap<String, String>,
    pub capability: BackendCapability,
    pub fixture_slices: Vec<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionSupport {
    pub backend_ref: BackendReference,
    pub language: String,
    pub supports_edit_projection: bool,
    pub native_edit_target: String,
    pub normalized_edit_target: String,
    pub supported_operations: Vec<String>,
    pub required_node_fields: Vec<String>,
    pub correlation_keys: Vec<String>,
    pub preserves_source_fragments: bool,
    pub unsupported_reason: Option<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LibraryPathValidation {
    pub path: String,
    pub valid: bool,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackendAvailabilityCheck {
    pub name: String,
    pub status: String,
    pub required: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackendAvailabilityReport {
    pub backend_ref: BackendReference,
    pub status: String,
    pub checks: Vec<BackendAvailabilityCheck>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderDiagnostic {
    pub severity: String,
    pub category: String,
    pub code: String,
    pub message: String,
    pub path: String,
    pub blocking: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProviderDiagnosticsReport {
    pub provider_id: String,
    pub backend_ref: BackendReference,
    pub language: String,
    pub status: String,
    pub diagnostics: Vec<ProviderDiagnostic>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionOperationRequest {
    pub operation: String,
    pub target_node_id: String,
    pub target_node_path: String,
    pub replacement_source: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionExecutionRequest {
    pub provider_id: String,
    pub backend_ref: BackendReference,
    pub language: String,
    pub source: String,
    pub operations: Vec<EditProjectionOperationRequest>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppliedEditProjectionOperation {
    pub operation: String,
    pub target_node_id: String,
    pub correlation_key: String,
    pub correlation_value: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionExecutionResult {
    pub ok: bool,
    pub status: String,
    pub source: String,
    pub applied_operations: Vec<AppliedEditProjectionOperation>,
    pub diagnostics: Vec<ProviderDiagnostic>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionProviderOperation {
    pub operation: String,
    pub status: String,
    pub node_scope: String,
    pub correlation_keys: Vec<String>,
    pub fixture_slices: Vec<String>,
    pub formatting_preservation: String,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionProviderMatrixEntry {
    pub provider_id: String,
    pub backend_ref: BackendReference,
    pub language: String,
    pub formatting_preservation: String,
    pub preserves_source_fragments: bool,
    pub operations: Vec<EditProjectionProviderOperation>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EditProjectionProviderMatrix {
    pub operations: Vec<String>,
    pub providers: Vec<EditProjectionProviderMatrixEntry>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OrderedSiblingEdge {
    pub parent_id: String,
    pub node_id: String,
    pub previous_sibling_id: Option<String>,
    pub next_sibling_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OrderedTreePrimitives {
    pub root_id: String,
    pub child_order: BTreeMap<String, Vec<String>>,
    pub sibling_edges: Vec<OrderedSiblingEdge>,
    pub diagnostics: Vec<String>,
}

pub trait ParserAdapter<TAnalysis: AnalysisHandle> {
    fn info(&self) -> AdapterInfo;
    fn parse(&self, request: &ParserRequest) -> ParseResult<TAnalysis>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParserDiagnostics {
    pub backend: String,
    pub backend_ref: Option<BackendReference>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessRequest {
    pub source: String,
    pub language: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessSpan {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_row: usize,
    pub start_col: usize,
    pub end_row: usize,
    pub end_col: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ByteRange {
    pub start_byte: usize,
    pub end_byte: usize,
}

impl ByteRange {
    pub fn is_valid(&self) -> bool {
        self.end_byte >= self.start_byte
    }

    pub fn len(&self) -> usize {
        self.end_byte.saturating_sub(self.start_byte)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn contains_byte(&self, offset: usize) -> bool {
        self.is_valid() && offset >= self.start_byte && offset < self.end_byte
    }

    pub fn contains_range(&self, other: &ByteRange) -> bool {
        self.is_valid()
            && other.is_valid()
            && other.start_byte >= self.start_byte
            && other.end_byte <= self.end_byte
    }

    pub fn overlaps(&self, other: &ByteRange) -> bool {
        self.is_valid()
            && other.is_valid()
            && self.start_byte < other.end_byte
            && other.start_byte < self.end_byte
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourcePoint {
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceSpan {
    pub range: ByteRange,
    pub start_point: SourcePoint,
    pub end_point: SourcePoint,
}

impl SourceSpan {
    /// One-based last source line the span occupies. Grammars whose nodes include
    /// their terminating newline (tree-sitter-rust doc comments, TOML) end such a
    /// node at column 0 of the following row, which holds none of the node's text.
    pub fn last_line(&self) -> usize {
        if self.end_point.column == 0 && self.end_point.row > self.start_point.row {
            self.end_point.row
        } else {
            self.end_point.row + 1
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeRole {
    Structural,
    Token,
    Trivia,
    Comment,
    Delimiter,
    Separator,
    Virtual,
    Error,
    Opaque,
}

pub fn node_roles() -> Vec<NodeRole> {
    vec![
        NodeRole::Structural,
        NodeRole::Token,
        NodeRole::Trivia,
        NodeRole::Comment,
        NodeRole::Delimiter,
        NodeRole::Separator,
        NodeRole::Virtual,
        NodeRole::Error,
        NodeRole::Opaque,
    ]
}

/// The key of [`NormalizedTreeNode::metadata`] that holds what the parser
/// reported of a node beyond its children: a name with no span of its own.
pub const NATIVE_FACTS: &str = "native";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NormalizedTreeNode {
    pub id: String,
    pub kind: String,
    pub role: NodeRole,
    pub parent_id: Option<String>,
    pub child_ids: Vec<String>,
    pub span: SourceSpan,
    pub field_name: Option<String>,
    pub named: bool,
    pub anonymous: bool,
    pub has_source_text: bool,
    pub source_fragment: String,
    pub backend_kind: Option<String>,
    #[serde(default)]
    pub semantic_roles: Vec<String>,
    #[serde(default)]
    pub backend_roles: Vec<String>,
    #[serde(default)]
    pub unsupported_features: Vec<String>,
    #[serde(default)]
    pub metadata: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug)]
pub struct NormalizedTreeIndex<'a> {
    nodes_by_id: HashMap<&'a str, &'a NormalizedTreeNode>,
}

impl<'a> NormalizedTreeIndex<'a> {
    pub fn new(nodes: &'a [NormalizedTreeNode]) -> Result<Self, String> {
        let mut nodes_by_id = HashMap::with_capacity(nodes.len());
        for node in nodes {
            if nodes_by_id.insert(node.id.as_str(), node).is_some() {
                return Err(format!("normalized tree contains duplicate node id {:?}", node.id));
            }
        }
        for node in nodes {
            if let Some(parent_id) = node.parent_id.as_deref()
                && !nodes_by_id.contains_key(parent_id)
            {
                return Err(format!(
                    "normalized node {:?} references missing parent {:?}",
                    node.id, parent_id
                ));
            }
            for child_id in &node.child_ids {
                let child = nodes_by_id.get(child_id.as_str()).ok_or_else(|| {
                    format!("normalized node {:?} references missing child {:?}", node.id, child_id)
                })?;
                if child.parent_id.as_deref() != Some(node.id.as_str()) {
                    return Err(format!(
                        "normalized child {:?} does not reference parent {:?}",
                        child.id, node.id
                    ));
                }
            }
        }
        Ok(Self { nodes_by_id })
    }

    pub fn node(&self, id: &str) -> Option<&'a NormalizedTreeNode> {
        self.nodes_by_id.get(id).copied()
    }

    pub fn root(&self, id: &str) -> Result<&'a NormalizedTreeNode, String> {
        let node =
            self.node(id).ok_or_else(|| format!("normalized tree has no root node {id:?}"))?;
        if node.parent_id.is_some() {
            return Err(format!("normalized root node {id:?} has a parent"));
        }
        Ok(node)
    }

    pub fn children(&self, node: &NormalizedTreeNode) -> Vec<&'a NormalizedTreeNode> {
        node.child_ids.iter().filter_map(|id| self.node(id)).collect()
    }

    pub fn descendants(&self, node: &NormalizedTreeNode) -> Vec<&'a NormalizedTreeNode> {
        let mut descendants = Vec::new();
        self.collect_descendants(node, &mut descendants);
        descendants
    }

    pub fn find_descendant(
        &self,
        node: &NormalizedTreeNode,
        predicate: impl Fn(&NormalizedTreeNode) -> bool,
    ) -> Option<&'a NormalizedTreeNode> {
        self.find_descendant_with(node, &predicate)
    }

    fn find_descendant_with(
        &self,
        node: &NormalizedTreeNode,
        predicate: &impl Fn(&NormalizedTreeNode) -> bool,
    ) -> Option<&'a NormalizedTreeNode> {
        for child in self.children(node) {
            if predicate(child) {
                return Some(child);
            }
            if let Some(found) = self.find_descendant_with(child, predicate) {
                return Some(found);
            }
        }
        None
    }

    fn collect_descendants(
        &self,
        node: &NormalizedTreeNode,
        descendants: &mut Vec<&'a NormalizedTreeNode>,
    ) {
        for child in self.children(node) {
            descendants.push(child);
            self.collect_descendants(child, descendants);
        }
    }

    /// Produce a deterministic, comment-free, span-free canonical S-expression
    /// for `node` and its subtree. Useful for semantic equivalence checks and
    /// AST-level diffing without formatting or comment noise.
    ///
    /// Comments and layout-only tokens (statement separators, commas and
    /// parentheses, whose grouping the tree already encodes) are left out.
    pub fn canonical_ast_sexp(&self, node: &NormalizedTreeNode) -> String {
        let mut out = String::new();
        self.write_canonical_sexp(node, &mut out);
        out
    }

    /// SHA-256 hex digest of [`Self::canonical_ast_sexp`].
    pub fn canonical_ast_fingerprint(&self, node: &NormalizedTreeNode) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(self.canonical_ast_sexp(node).as_bytes()))
    }

    fn write_canonical_sexp(&self, node: &NormalizedTreeNode, out: &mut String) {
        self.write_canonical_node(node, node.field_name.as_deref(), out);
    }

    fn write_canonical_node(
        &self,
        node: &NormalizedTreeNode,
        field: Option<&str>,
        out: &mut String,
    ) {
        if is_layout_node(node) {
            return;
        }
        if let Some(expression) = self.single_expression_body(node) {
            return self.write_canonical_node(expression, field, out);
        }
        out.push('(');
        if let Some(field) = field {
            out.push_str(field);
            out.push(':');
        }
        if let Some((keyword, condition, body)) = self.guarded_statement(node) {
            out.push_str(keyword);
            for part in [condition, body] {
                out.push(' ');
                self.write_canonical_node(part, None, out);
            }
        } else if let Some(symbol) = word_operator(node) {
            out.push_str(symbol);
            out.push(' ');
            out.push_str(&serde_json::to_string(symbol).unwrap_or_default());
        } else if node.child_ids.is_empty() {
            out.push_str(&node.kind);
            out.push(' ');
            out.push_str(
                &serde_json::to_string(&node.source_fragment)
                    .unwrap_or_else(|_| "\"\"".to_string()),
            );
        } else {
            out.push_str(&node.kind);
            for child in self.children(node) {
                if !is_layout_node(child)
                    && !is_string_quote(node, child)
                    && !is_method_delimiter(node, child)
                {
                    out.push(' ');
                    self.write_canonical_sexp(child, out);
                }
            }
        }
        out.push(')');
    }

    /// Ruby writes a one-expression method two ways: `def name = expression`
    /// and `def name` / `expression` / `end`. The block form wraps the
    /// expression in a body node; this returns the expression so both read
    /// the same.
    ///
    /// A body with `rescue`, `else` or `ensure` has no endless form and is
    /// left alone.
    fn single_expression_body(&self, node: &NormalizedTreeNode) -> Option<&NormalizedTreeNode> {
        if node.kind != "body_statement" {
            return None;
        }
        let mut statements = self.children(node).into_iter().filter(|c| !is_layout_node(c));
        let only = statements.next()?;
        let alone = statements.next().is_none();
        let plain = only.named && !matches!(only.kind.as_str(), "rescue" | "else" | "ensure");
        (alone && plain).then_some(only)
    }

    /// Ruby writes one guarded statement two ways: `body if condition` and
    /// `if condition` / `body` / `end`. Returns `(keyword, condition, body)`
    /// for either, so both read the same.
    ///
    /// A condition that assigns is left alone: a local it introduces is
    /// visible to the body of the block form only.
    fn guarded_statement(
        &self,
        node: &NormalizedTreeNode,
    ) -> Option<(&'static str, &NormalizedTreeNode, &NormalizedTreeNode)> {
        let keyword = match node.kind.as_str() {
            "if" | "if_modifier" => "if?",
            "unless" | "unless_modifier" => "unless?",
            _ => return None,
        };
        let children = self.children(node);
        let field =
            |name: &str| children.iter().copied().find(|c| c.field_name.as_deref() == Some(name));
        let condition = field("condition")?;
        let body = if node.kind.ends_with("_modifier") {
            field("body")?
        } else {
            if field("alternative").is_some() {
                return None;
            }
            let consequence = field("consequence").filter(|c| c.kind == "then")?;
            let mut statements =
                self.children(consequence).into_iter().filter(|c| c.named && !is_layout_node(c));
            let only = statements.next()?;
            if statements.next().is_some() {
                return None;
            }
            only
        };
        (!self.assigns(condition)).then_some((keyword, condition, body))
    }

    fn assigns(&self, node: &NormalizedTreeNode) -> bool {
        matches!(node.kind.as_str(), "assignment" | "operator_assignment")
            || self.children(node).into_iter().any(|child| self.assigns(child))
    }
}

/// Comments and tokens that only separate or group what the tree already structures.
fn is_layout_node(node: &NormalizedTreeNode) -> bool {
    node.role == NodeRole::Comment
        || matches!(
            node.kind.as_str(),
            "comment" | "line_comment" | "block_comment" | "doc_comment"
        )
        || (node.anonymous
            && node.child_ids.is_empty()
            && matches!(node.kind.as_str(), ";" | "," | "(" | ")"))
}

/// The `=` of an endless method or the `end` of a block one: the two forms
/// of the same definition differ only in these.
fn is_method_delimiter(parent: &NormalizedTreeNode, child: &NormalizedTreeNode) -> bool {
    matches!(parent.kind.as_str(), "method" | "singleton_method")
        && !child.named
        && matches!(child.kind.as_str(), "=" | "end")
}

/// Ruby spells three operators as words too: `and`, `or`, `not`. They bind
/// more loosely than `&&`, `||` and `!`, which the shape of the tree already
/// records, so each reads as its symbol.
fn word_operator(node: &NormalizedTreeNode) -> Option<&'static str> {
    if node.named || !node.child_ids.is_empty() {
        return None;
    }
    match node.kind.as_str() {
        "and" => Some("&&"),
        "or" => Some("||"),
        "not" => Some("!"),
        _ => None,
    }
}

/// The quote that opens or closes a plain string. Escapes and interpolation
/// are nodes of their own, so `'a'` and `"a"` hold the same content.
fn is_string_quote(parent: &NormalizedTreeNode, child: &NormalizedTreeNode) -> bool {
    parent.kind == "string"
        && child.anonymous
        && child.child_ids.is_empty()
        && matches!(child.kind.as_str(), "'" | "\"")
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceFragment {
    pub text: String,
    pub span: SourceSpan,
    pub available: bool,
    pub strategy: String,
    pub byte_length: usize,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ByteEditSpan {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub start_point: SourcePoint,
    pub old_end_point: SourcePoint,
    pub new_end_point: SourcePoint,
}

impl ByteEditSpan {
    pub fn old_range(&self) -> ByteRange {
        ByteRange { start_byte: self.start_byte, end_byte: self.old_end_byte }
    }

    pub fn new_range(&self) -> ByteRange {
        ByteRange { start_byte: self.start_byte, end_byte: self.new_end_byte }
    }

    pub fn byte_delta(&self) -> isize {
        self.new_end_byte as isize - self.old_end_byte as isize
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BinaryScalarValue {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Enum { symbol: String, raw_value: i64 },
    Bytes { encoding: String, value: String },
    Timestamp(String),
    Opaque { format: String, description: String },
    Null,
}

impl BinaryScalarValue {
    pub fn kind(&self) -> &'static str {
        match self {
            BinaryScalarValue::String(_) => "string",
            BinaryScalarValue::Integer(_) => "integer",
            BinaryScalarValue::Float(_) => "float",
            BinaryScalarValue::Boolean(_) => "boolean",
            BinaryScalarValue::Enum { .. } => "enum",
            BinaryScalarValue::Bytes { .. } => "bytes",
            BinaryScalarValue::Timestamp(_) => "timestamp",
            BinaryScalarValue::Opaque { .. } => "opaque",
            BinaryScalarValue::Null => "null",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinaryRenderPolicy {
    pub schema_path: String,
    pub byte_range: Option<ByteRange>,
    pub operation: String,
    pub disposition: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinaryDiagnostic {
    pub severity: String,
    pub category: String,
    pub message: String,
    pub schema_path: String,
    pub byte_range: Option<ByteRange>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinaryNestedDispatch {
    pub schema_path: String,
    pub family: String,
    pub status: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinaryPayloadRegion {
    pub kind: String,
    pub schema_path: String,
    pub byte_range: ByteRange,
    pub expected_hex: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinaryRawPayload {
    pub encoding: String,
    pub value: String,
    pub byte_length: usize,
    pub regions: Vec<BinaryPayloadRegion>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BinaryMergeReport {
    pub format: String,
    pub schema: String,
    pub matched_schema_paths: Vec<String>,
    pub preserved_ranges: Vec<ByteRange>,
    pub rewritten_nodes: Vec<String>,
    pub checksum_updates: Vec<String>,
    pub nested_dispatches: Vec<BinaryNestedDispatch>,
    pub diagnostics: Vec<BinaryDiagnostic>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZipArchiveInfo {
    pub format: String,
    pub schema: String,
    pub entry_count: usize,
    pub central_directory_range: ByteRange,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZipArchiveEntry {
    pub path: String,
    pub normalized_path: String,
    pub directory: bool,
    pub compression: String,
    pub compressed_size: usize,
    pub uncompressed_size: usize,
    pub crc32: String,
    pub local_header_range: ByteRange,
    pub data_range: ByteRange,
    pub central_directory_range: ByteRange,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZipMemberDecision {
    pub normalized_path: String,
    pub operation: String,
    pub disposition: String,
    pub nested_family: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZipUnsafeEntry {
    pub path: String,
    pub normalized_path: String,
    pub category: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZipFamilyReport {
    pub archive: ZipArchiveInfo,
    pub entries: Vec<ZipArchiveEntry>,
    pub member_decisions: Vec<ZipMemberDecision>,
    pub unsafe_entries: Vec<ZipUnsafeEntry>,
    pub merge_report: BinaryMergeReport,
}

pub fn slice_byte_range(source: &str, byte_range: &ByteRange) -> Result<String, String> {
    if !byte_range.is_valid() || byte_range.end_byte > source.len() {
        return Err(format!(
            "invalid byte range [{}, {}) for source length {}",
            byte_range.start_byte,
            byte_range.end_byte,
            source.len()
        ));
    }

    Ok(source[byte_range.start_byte..byte_range.end_byte].to_string())
}

pub fn extract_source_fragment(source: &str, span: &SourceSpan, strategy: &str) -> SourceFragment {
    match slice_byte_range(source, &span.range) {
        Ok(text) => SourceFragment {
            byte_length: text.len(),
            text,
            span: span.clone(),
            available: true,
            strategy: strategy.to_string(),
            diagnostics: vec![],
        },
        Err(error) => SourceFragment {
            text: String::new(),
            span: span.clone(),
            available: false,
            strategy: strategy.to_string(),
            byte_length: 0,
            diagnostics: vec![error],
        },
    }
}

pub fn byte_offset_for_point(source: &str, point: &SourcePoint) -> Result<usize, String> {
    let mut row = 0;
    let mut column = 0;

    for (offset, value) in source.as_bytes().iter().enumerate() {
        if row == point.row && column == point.column {
            return Ok(offset);
        }
        if *value == b'\n' {
            row += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    if row == point.row && column == point.column {
        return Ok(source.len());
    }

    Err(format!("source point ({}, {}) is outside source", point.row, point.column))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessStructureItem {
    pub kind: String,
    pub name: Option<String>,
    pub span: ProcessSpan,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessImportInfo {
    pub source: String,
    pub source_kind: ProcessImportSourceKind,
    pub items: Vec<String>,
    pub span: ProcessSpan,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessImportSourceKind {
    Module,
    RawSource,
}

pub fn structured_import_source_diagnostics(
    language: &str,
    imports: &[ProcessImportInfo],
) -> Vec<Diagnostic> {
    if imports.iter().all(|item| item.source_kind == ProcessImportSourceKind::Module) {
        return vec![];
    }

    vec![Diagnostic {
        severity: DiagnosticSeverity::Error,
        category: DiagnosticCategory::UnsupportedFeature,
        message: format!(
            "tree-sitter-language-pack did not provide structured import module fields for {language}; report this as a backend import-record bug."
        ),
        path: None,
    }]
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProcessDiagnostic {
    pub message: String,
    pub severity: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LanguagePackAnalysis {
    pub language: String,
    pub dialect: Option<String>,
    pub root_type: String,
    pub has_error: bool,
    pub backend_ref: BackendReference,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LanguagePackProcessAnalysis {
    pub language: String,
    pub structure: Vec<ProcessStructureItem>,
    pub imports: Vec<ProcessImportInfo>,
    pub diagnostics: Vec<ProcessDiagnostic>,
    pub backend_ref: BackendReference,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KaitaiByteSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KaitaiTreeNode {
    pub kind: String,
    pub schema_path: String,
    pub span: KaitaiByteSpan,
    pub fields: HashMap<String, String>,
    pub children: Vec<KaitaiTreeNode>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KaitaiTreeAnalysis {
    pub schema: String,
    pub source_byte_length: usize,
    pub root: KaitaiTreeNode,
    pub backend_ref: BackendReference,
    pub diagnostics: Vec<BinaryDiagnostic>,
}

impl AnalysisHandle for LanguagePackAnalysis {
    fn kind(&self) -> &'static str {
        "tree-sitter"
    }
}

impl AnalysisHandle for LanguagePackProcessAnalysis {
    fn kind(&self) -> &'static str {
        "tree-sitter-process"
    }
}

impl AnalysisHandle for KaitaiTreeAnalysis {
    fn kind(&self) -> &'static str {
        "kaitai-tree"
    }
}

pub fn kreuzberg_language_pack_backend() -> BackendReference {
    BackendReference {
        id: "kreuzberg-language-pack".to_string(),
        family: "tree-sitter".to_string(),
    }
}

pub fn pest_backend() -> BackendReference {
    BackendReference { id: "pest".to_string(), family: "peg".to_string() }
}

pub fn kaitai_struct_backend() -> BackendReference {
    BackendReference { id: "kaitai-struct".to_string(), family: "kaitai".to_string() }
}

fn backend_registry() -> &'static Mutex<HashMap<String, BackendReference>> {
    static BACKEND_REGISTRY: OnceLock<Mutex<HashMap<String, BackendReference>>> = OnceLock::new();
    BACKEND_REGISTRY.get_or_init(|| {
        let mut backends = HashMap::new();
        let language_pack = kreuzberg_language_pack_backend();
        let pest = pest_backend();
        let kaitai = kaitai_struct_backend();
        backends.insert(language_pack.id.clone(), language_pack);
        backends.insert(pest.id.clone(), pest);
        backends.insert(kaitai.id.clone(), kaitai);
        Mutex::new(backends)
    })
}

pub fn register_backend(backend: BackendReference) {
    let mut backends =
        backend_registry().lock().expect("backend registry lock should not be poisoned");
    backends.insert(backend.id.clone(), backend);
}

pub fn backend_reference(id: &str) -> Option<BackendReference> {
    backend_registry()
        .lock()
        .expect("backend registry lock should not be poisoned")
        .get(id)
        .cloned()
}

pub fn registered_backends() -> Vec<BackendReference> {
    let mut backends = backend_registry()
        .lock()
        .expect("backend registry lock should not be poisoned")
        .values()
        .cloned()
        .collect::<Vec<_>>();
    backends.sort_by(|left, right| left.id.cmp(&right.id));
    backends
}

pub const MAX_LIBRARY_PATH_LENGTH: usize = 4096;

pub fn validate_library_path(path: &str) -> LibraryPathValidation {
    let errors = library_path_errors(path);
    LibraryPathValidation { path: path.to_string(), valid: errors.is_empty(), errors }
}

pub fn library_path_errors(path: &str) -> Vec<String> {
    if path.is_empty() {
        return vec!["path_empty".to_string()];
    }
    let mut errors = Vec::new();
    if path.len() > MAX_LIBRARY_PATH_LENGTH {
        errors.push("path_too_long".to_string());
    }
    if path.contains('\0') {
        errors.push("path_contains_null_byte".to_string());
    }
    if !path.starts_with('/') && !windows_absolute_path(path) {
        errors.push("path_not_absolute".to_string());
    }
    let segments = path.split(['/', '\\']).collect::<Vec<_>>();
    if segments.contains(&"..") {
        errors.push("path_contains_parent_traversal".to_string());
    }
    if segments.contains(&".") {
        errors.push("path_contains_current_directory_traversal".to_string());
    }
    if !has_allowed_library_extension(path) {
        errors.push("path_extension_not_allowed".to_string());
    }
    if !valid_library_filename(filename(path)) {
        errors.push("filename_contains_invalid_characters".to_string());
    }
    errors
}

pub fn safe_language_name(name: &str) -> bool {
    name.len() <= 64
        && name.chars().next().is_some_and(|ch| ch.is_ascii_lowercase())
        && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

pub fn sanitize_language_name(name: &str) -> Option<String> {
    let sanitized = name
        .to_ascii_lowercase()
        .chars()
        .filter(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || *ch == '_')
        .collect::<String>();
    if sanitized.chars().next().is_some_and(|ch| ch.is_ascii_lowercase()) {
        Some(sanitized)
    } else {
        None
    }
}

pub fn safe_symbol_name(symbol: &str) -> bool {
    symbol.len() <= 256
        && symbol.chars().next().is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && symbol.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

pub fn safe_backend_name(name: &str) -> bool {
    name == "auto" || backend_reference(name).is_some()
}

pub fn build_backend_availability_report(
    backend_ref: BackendReference,
    checks: Vec<BackendAvailabilityCheck>,
) -> BackendAvailabilityReport {
    if checks.is_empty() {
        return BackendAvailabilityReport {
            backend_ref,
            status: "unknown".to_string(),
            checks,
            diagnostics: vec!["backend availability unknown: no checks supplied".to_string()],
        };
    }

    let mut diagnostics = Vec::new();
    let mut status = "available".to_string();
    for check in &checks {
        if check.required && check.status != "available" {
            status = "unavailable".to_string();
            diagnostics.push(format!(
                "backend unavailable: required check {} is {}",
                check.name, check.status
            ));
        }
    }
    BackendAvailabilityReport { backend_ref, status, checks, diagnostics }
}

pub fn build_provider_diagnostics_report(
    provider_id: String,
    backend_ref: BackendReference,
    language: String,
    diagnostics: Vec<ProviderDiagnostic>,
) -> ProviderDiagnosticsReport {
    let mut status = "clean".to_string();
    for diagnostic in &diagnostics {
        if diagnostic.blocking {
            status = "blocked".to_string();
            break;
        }
        if diagnostic.severity == "warning" {
            status = "warning".to_string();
        }
    }
    ProviderDiagnosticsReport { provider_id, backend_ref, language, status, diagnostics }
}

pub fn build_edit_projection_execution_result(
    source: String,
    applied_operations: Vec<AppliedEditProjectionOperation>,
    diagnostics: Vec<ProviderDiagnostic>,
) -> EditProjectionExecutionResult {
    if diagnostics.iter().any(|diagnostic| diagnostic.blocking) {
        return EditProjectionExecutionResult {
            ok: false,
            status: "rejected".to_string(),
            source,
            applied_operations: Vec::new(),
            diagnostics,
        };
    }

    EditProjectionExecutionResult {
        ok: true,
        status: "applied".to_string(),
        source,
        applied_operations,
        diagnostics,
    }
}

pub fn build_edit_projection_provider_matrix(
    operations: Vec<String>,
    providers: Vec<EditProjectionProviderMatrixEntry>,
    diagnostics: Vec<String>,
) -> EditProjectionProviderMatrix {
    EditProjectionProviderMatrix { operations, providers, diagnostics }
}

fn windows_absolute_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

fn has_allowed_library_extension(path: &str) -> bool {
    path.ends_with(".so")
        || path.ends_with(".dylib")
        || path.ends_with(".dll")
        || path.rsplit_once(".so.").is_some_and(|(_, version)| {
            !version.is_empty() && version.chars().all(|ch| ch.is_ascii_digit())
        })
}

fn filename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn valid_library_filename(filename: &str) -> bool {
    filename.chars().next().is_some_and(|ch| ch.is_ascii_alphanumeric())
        && filename
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-')
}

pub fn pest_adapter_info() -> AdapterInfo {
    AdapterInfo {
        backend: "pest".to_string(),
        backend_ref: Some(pest_backend()),
        supports_dialects: false,
        supported_policies: vec![],
    }
}

pub fn pest_feature_profile() -> FeatureProfile {
    FeatureProfile {
        backend: "pest".to_string(),
        backend_ref: Some(pest_backend()),
        supports_dialects: false,
        supported_policies: vec![],
    }
}

pub fn kaitai_adapter_info() -> AdapterInfo {
    AdapterInfo {
        backend: "kaitai-struct".to_string(),
        backend_ref: Some(kaitai_struct_backend()),
        supports_dialects: false,
        supported_policies: vec![],
    }
}

pub fn kaitai_feature_profile() -> FeatureProfile {
    FeatureProfile {
        backend: "kaitai-struct".to_string(),
        backend_ref: Some(kaitai_struct_backend()),
        supports_dialects: false,
        supported_policies: vec![],
    }
}

thread_local! {
    static CURRENT_BACKEND_ID: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn current_backend_id() -> Option<String> {
    CURRENT_BACKEND_ID.with(|current| current.borrow().clone())
}

/// Environment variable that names the backend to use when no `with_backend`
/// block is active, as in the Ruby `tree_haver`.
pub const BACKEND_ENV: &str = "TREE_HAVER_BACKEND";

/// The backend the caller asked for: the one of the enclosing `with_backend`
/// block, or else the registered backend named by `TREE_HAVER_BACKEND`. An
/// empty value, `auto` or an id that is not registered asks for nothing, so
/// selection falls through to the caller's ordered preference.
pub fn requested_backend_id() -> Option<String> {
    current_backend_id().or_else(|| backend_id_named(std::env::var(BACKEND_ENV).ok().as_deref()))
}

fn backend_id_named(value: Option<&str>) -> Option<String> {
    let id = value?.trim();
    if id.is_empty() || id.eq_ignore_ascii_case("auto") {
        return None;
    }
    backend_reference(id).map(|backend| backend.id)
}

pub fn with_backend<T>(backend_id: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    let backend = backend_reference(backend_id)
        .ok_or_else(|| format!("Unknown tree-haver backend {backend_id}."))?;

    Ok(CURRENT_BACKEND_ID.with(|current| {
        let previous_backend = current.replace(Some(backend.id));
        let result = f();
        current.replace(previous_backend);
        result
    }))
}

pub fn language_pack_adapter_info() -> AdapterInfo {
    AdapterInfo {
        backend: "kreuzberg-language-pack".to_string(),
        backend_ref: Some(kreuzberg_language_pack_backend()),
        supports_dialects: false,
        supported_policies: vec![],
    }
}

fn language_pack_backend_capability(request: &ParserRequest) -> BackendCapability {
    BackendCapability {
        backend_ref: kreuzberg_language_pack_backend(),
        language: request.language.clone(),
        parser_identity: ParserIdentity {
            name: "tree-sitter-language-pack".to_string(),
            version: "runtime".to_string(),
            implementation: "rust".to_string(),
        },
        language_version: LanguageVersion {
            version: request.dialect.clone().unwrap_or_else(|| request.language.clone()),
            dialect: request.dialect.clone(),
        },
        parse_error_behavior: "diagnostic_and_partial_tree".to_string(),
        source_span_support: "byte_range_and_points".to_string(),
        source_fragment_support: "exact_source_slice".to_string(),
        render_strategies: vec!["source_fragment_reuse".to_string()],
        semantic_role_support: "tree_sitter_syntax_roles".to_string(),
        normalized_tree_support: true,
        native_node_access: false,
        known_node_kinds: vec![],
        known_fields: vec![],
        grammar_inventory: "tree-sitter-language-pack".to_string(),
        diagnostics: vec![],
    }
}

fn tree_sitter_node_role(
    node: &tree_sitter_language_pack::Node,
    source_fragment: &str,
) -> NodeRole {
    if node.is_error() || node.is_missing() {
        return NodeRole::Error;
    }
    let kind = node.kind();
    if node.is_named() {
        return if tree_sitter_comment_kind(&kind)
            || (kind.contains("html") && source_fragment.trim_start().starts_with("<!--"))
        {
            NodeRole::Comment
        } else {
            NodeRole::Structural
        };
    }
    match kind.as_str() {
        "," | ";" => NodeRole::Separator,
        "(" | ")" | "[" | "]" | "{" | "}" => NodeRole::Delimiter,
        _ => NodeRole::Token,
    }
}

fn tree_sitter_comment_kind(kind: &str) -> bool {
    kind == "comment" || kind.ends_with("_comment") || kind.starts_with("comment_")
}

/// The pinned gitignore grammar requires a line terminator even at EOF
/// (shunsambongi/tree-sitter-gitignore#5). The parser may see one extra LF,
/// but both projections report only original source bytes and points.
struct LanguagePackSource<'a> {
    original: &'a str,
    parser_text: std::borrow::Cow<'a, str>,
    original_eof: Option<SourcePoint>,
}

impl<'a> LanguagePackSource<'a> {
    fn new(language: &str, original: &'a str) -> Self {
        if language == "gitignore" && !original.is_empty() && !original.ends_with('\n') {
            let mut parser_text = String::with_capacity(original.len() + 1);
            parser_text.push_str(original);
            parser_text.push('\n');
            let original_eof = SourcePoint {
                row: original.bytes().filter(|byte| *byte == b'\n').count(),
                column: original.rsplit('\n').next().unwrap_or_default().len(),
            };
            Self { original, parser_text: parser_text.into(), original_eof: Some(original_eof) }
        } else {
            Self { original, parser_text: original.into(), original_eof: None }
        }
    }

    fn span(&self, node: &tree_sitter_language_pack::Node) -> SourceSpan {
        let offset = |byte: usize| {
            if self.original_eof.is_some() { byte.min(self.original.len()) } else { byte }
        };
        let point = |byte: usize, row, column| {
            if byte > self.original.len()
                && let Some(eof) = &self.original_eof
            {
                return eof.clone();
            }
            SourcePoint { row, column }
        };
        let start_byte = node.start_byte();
        let end_byte = node.end_byte();
        let start = node.start_position();
        let end = node.end_position();
        SourceSpan {
            range: ByteRange { start_byte: offset(start_byte), end_byte: offset(end_byte) },
            start_point: point(start_byte, start.row, start.column),
            end_point: point(end_byte, end.row, end.column),
        }
    }
}

fn push_language_pack_node(
    node: tree_sitter_language_pack::Node,
    source: &LanguagePackSource<'_>,
    language: &str,
    parent_id: Option<String>,
    parent_is_comment: bool,
    field_name: Option<String>,
    nodes: &mut Vec<NormalizedTreeNode>,
) -> String {
    let id = format!("tslp:{language}:{}", nodes.len());
    let span = source.span(&node);
    let source_fragment =
        source.original.get(span.range.start_byte..span.range.end_byte).unwrap_or_default();
    let kind = node.kind();
    let node_index = nodes.len();
    let mut role = tree_sitter_node_role(&node, source_fragment);
    // Pieces of a comment are not independent comments (see the provider projection).
    if role == NodeRole::Comment && parent_is_comment {
        role = NodeRole::Token;
    }
    nodes.push(NormalizedTreeNode {
        id: id.clone(),
        kind: kind.clone(),
        role,
        parent_id,
        child_ids: vec![],
        span,
        field_name,
        named: node.is_named(),
        anonymous: !node.is_named(),
        has_source_text: true,
        source_fragment: source_fragment.to_string(),
        backend_kind: Some(kind),
        semantic_roles: vec![],
        backend_roles: vec!["tree-sitter".to_string()],
        unsupported_features: vec![],
        metadata: BTreeMap::new(),
    });

    let mut child_ids = Vec::with_capacity(node.child_count());
    let mut cursor = node.walk();
    if cursor.goto_first_child() {
        loop {
            child_ids.push(push_language_pack_node(
                cursor.node(),
                source,
                language,
                Some(id.clone()),
                nodes[node_index].role == NodeRole::Comment,
                cursor.field_name(),
                nodes,
            ));
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }
    nodes[node_index].child_ids = child_ids;
    id
}

pub fn parse_normalized_with_language_pack(request: &ParserRequest) -> NormalizedParseResult {
    let backend_capability = language_pack_backend_capability(request);
    let backend_ref = backend_capability.backend_ref.clone();
    let failure = |message: String| NormalizedParseResult {
        ok: false,
        backend_capability: backend_capability.clone(),
        root_id: String::new(),
        nodes: vec![],
        parse_error_tolerance: ParseErrorTolerance {
            backend_ref: backend_ref.clone(),
            language: request.language.clone(),
            behavior: "fail_closed".to_string(),
            tolerates_errors: false,
            error_nodes: vec![],
            diagnostics: vec![message.clone()],
        },
        source_fragments_available: false,
        diagnostics: vec![message],
        metadata: BTreeMap::new(),
    };

    let pack = match language_pack() {
        Ok(pack) => pack,
        Err(error) => return failure(error),
    };
    let source = LanguagePackSource::new(&request.language, &request.source);
    let tree = match pack.parser(&request.language).and_then(|mut parser| {
        parser.parse(source.parser_text.as_ref()).ok_or_else(|| {
            tree_sitter_language_pack::Error::ParserSetup("parser returned no tree".to_string())
        })
    }) {
        Ok(tree) => tree,
        Err(error) => return failure(error.to_string()),
    };

    let mut nodes = Vec::new();
    let root_id = push_language_pack_node(
        tree.root_node(),
        &source,
        &request.language,
        None,
        false,
        None,
        &mut nodes,
    );
    let error_nodes = nodes
        .iter()
        .filter(|node| node.role == NodeRole::Error)
        .map(|node| ParseErrorNode {
            kind: node.kind.clone(),
            span: node.span.clone(),
            message: format!("tree-sitter reported a {} node", node.kind),
        })
        .collect::<Vec<_>>();
    let has_error = tree.root_node().has_error();
    let diagnostics = if has_error {
        vec![format!("tree-sitter-language-pack reported syntax errors for {}.", request.language)]
    } else {
        vec![]
    };

    NormalizedParseResult {
        ok: !has_error,
        backend_capability,
        root_id,
        nodes,
        parse_error_tolerance: ParseErrorTolerance {
            backend_ref,
            language: request.language.clone(),
            behavior: "diagnostic_and_partial_tree".to_string(),
            tolerates_errors: false,
            error_nodes,
            diagnostics: diagnostics.clone(),
        },
        source_fragments_available: true,
        diagnostics,
        metadata: BTreeMap::new(),
    }
}

pub(crate) fn language_pack() -> Result<Arc<Pack>, String> {
    static PACKS: OnceLock<Mutex<HashMap<Option<PathBuf>, Arc<Pack>>>> = OnceLock::new();
    let cache_dir = language_pack_cache_dir();
    let packs = PACKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut packs =
        packs.lock().map_err(|_| "language-pack initialization lock poisoned".to_string())?;

    if let Some(pack) = packs.get(&cache_dir) {
        return Ok(Arc::clone(pack));
    }

    let pack = Arc::new(
        Pack::with_config(PackConfig {
            cache_dir: cache_dir.clone(),
            languages: None,
            groups: None,
        })
        .map_err(|error| error.to_string())?,
    );
    packs.insert(cache_dir, Arc::clone(&pack));
    Ok(pack)
}

fn language_pack_cache_dir() -> Option<PathBuf> {
    std::env::var("TREE_HAVER_LANGUAGE_PACK_CACHE_DIR")
        .ok()
        .or_else(|| std::env::var("TREE_SITTER_LANGUAGE_PACK_CACHE_DIR").ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub fn parse_with_language_pack(request: &ParserRequest) -> ParseResult<LanguagePackAnalysis> {
    let pack = match language_pack() {
        Ok(pack) => pack,
        Err(error) => {
            return ParseResult {
                ok: false,
                diagnostics: vec![Diagnostic {
                    severity: DiagnosticSeverity::Error,
                    category: DiagnosticCategory::UnsupportedFeature,
                    message: error,
                    path: None,
                }],
                analysis: None,
                policies: vec![],
            };
        }
    };

    match pack.parser(&request.language).and_then(|mut parser| {
        parser.parse(&request.source).ok_or_else(|| {
            tree_sitter_language_pack::Error::ParserSetup("parser returned no tree".to_string())
        })
    }) {
        Ok(tree) => {
            let has_error = tree.root_node().has_error();
            if has_error {
                ParseResult {
                    ok: false,
                    diagnostics: vec![Diagnostic {
                        severity: DiagnosticSeverity::Error,
                        category: DiagnosticCategory::ParseError,
                        message: format!(
                            "tree-sitter-language-pack reported syntax errors for {}.",
                            request.language
                        ),
                        path: None,
                    }],
                    analysis: None,
                    policies: vec![],
                }
            } else {
                ParseResult {
                    ok: true,
                    diagnostics: vec![],
                    analysis: Some(LanguagePackAnalysis {
                        language: request.language.clone(),
                        dialect: request.dialect.clone(),
                        root_type: tree.root_node().kind().to_string(),
                        has_error: false,
                        backend_ref: kreuzberg_language_pack_backend(),
                    }),
                    policies: vec![],
                }
            }
        }
        Err(error) => ParseResult {
            ok: false,
            diagnostics: vec![Diagnostic {
                severity: DiagnosticSeverity::Error,
                category: DiagnosticCategory::UnsupportedFeature,
                message: error.to_string(),
                path: None,
            }],
            analysis: None,
            policies: vec![],
        },
    }
}

fn structure_kind_name(kind: &tree_sitter_language_pack::StructureKind) -> String {
    match kind {
        tree_sitter_language_pack::StructureKind::Function => "function".to_string(),
        tree_sitter_language_pack::StructureKind::Method => "method".to_string(),
        tree_sitter_language_pack::StructureKind::Class => "class".to_string(),
        tree_sitter_language_pack::StructureKind::Struct => "struct".to_string(),
        tree_sitter_language_pack::StructureKind::Interface => "interface".to_string(),
        tree_sitter_language_pack::StructureKind::Enum => "enum".to_string(),
        tree_sitter_language_pack::StructureKind::Module => "module".to_string(),
        tree_sitter_language_pack::StructureKind::Trait => "trait".to_string(),
        tree_sitter_language_pack::StructureKind::Impl => "impl".to_string(),
        tree_sitter_language_pack::StructureKind::Namespace => "namespace".to_string(),
        tree_sitter_language_pack::StructureKind::Other(other) => other.clone(),
    }
}

fn quoted_module_source(source: &str) -> Option<String> {
    let trimmed = source.trim();
    let quote_index = trimmed.find(['"', '\''])?;
    let quote = trimmed.as_bytes()[quote_index] as char;
    let rest = &trimmed[quote_index + 1..];
    let end_index = rest.find(quote)?;
    Some(rest[..end_index].to_string())
}

fn raw_import_module_source(language: &str, import_source: &str) -> Option<String> {
    let trimmed = import_source.trim().trim_end_matches(';').trim();
    if trimmed.is_empty() || trimmed.contains('\n') {
        return None;
    }

    match language {
        "rust" => trimmed
            .strip_prefix("use ")
            .or_else(|| trimmed.strip_prefix("pub use "))
            .map(str::trim)
            .filter(|module| !module.is_empty())
            .map(ToString::to_string),
        "go" => trimmed
            .strip_prefix("import ")
            .and_then(quoted_module_source)
            .or_else(|| quoted_module_source(trimmed)),
        "typescript" | "javascript" => {
            if let Some((_, module_part)) = trimmed.split_once(" from ") {
                quoted_module_source(module_part)
            } else {
                trimmed.strip_prefix("import ").and_then(quoted_module_source)
            }
        }
        _ => None,
    }
}

fn raw_import_items(language: &str, import_source: &str) -> Vec<String> {
    if !matches!(language, "typescript" | "javascript") {
        return vec![];
    }

    let Some(start_index) = import_source.find('{') else {
        return vec![];
    };
    let Some(end_offset) = import_source[start_index + 1..].find('}') else {
        return vec![];
    };
    let items_source = &import_source[start_index + 1..start_index + 1 + end_offset];

    items_source
        .split(',')
        .filter_map(|item| {
            let item = item.trim().strip_prefix("type ").unwrap_or(item.trim()).trim();
            if item.is_empty() {
                return None;
            }
            Some(item.split_once(" as ").map(|(_, alias)| alias).unwrap_or(item).trim().to_string())
        })
        .collect()
}

fn process_import_source(
    language: &str,
    source: &str,
    item: &tree_sitter_language_pack::ImportInfo,
) -> (String, ProcessImportSourceKind) {
    let import_source = item.source.trim();
    if let Some(module_source) = raw_import_module_source(language, import_source) {
        return (module_source, ProcessImportSourceKind::Module);
    }

    let span_source =
        source.get(item.span.start_byte..item.span.end_byte).map(str::trim).unwrap_or_default();

    if span_source == import_source {
        (item.source.clone(), ProcessImportSourceKind::RawSource)
    } else {
        (item.source.clone(), ProcessImportSourceKind::Module)
    }
}

fn process_import_info(
    language: &str,
    source: &str,
    item: &tree_sitter_language_pack::ImportInfo,
) -> ProcessImportInfo {
    let (source, source_kind) = process_import_source(language, source, item);
    let items = if item.items.is_empty() {
        raw_import_items(language, &item.source)
    } else {
        item.items.clone()
    };

    ProcessImportInfo {
        source,
        source_kind,
        items,
        span: ProcessSpan {
            start_byte: item.span.start_byte,
            end_byte: item.span.end_byte,
            start_row: item.span.start_line,
            start_col: item.span.start_column,
            end_row: item.span.end_line,
            end_col: item.span.end_column,
        },
    }
}

fn diagnostic_severity_name(severity: &tree_sitter_language_pack::DiagnosticSeverity) -> String {
    match severity {
        tree_sitter_language_pack::DiagnosticSeverity::Error => "error".to_string(),
        tree_sitter_language_pack::DiagnosticSeverity::Warning => "warning".to_string(),
        tree_sitter_language_pack::DiagnosticSeverity::Info => "info".to_string(),
    }
}

pub fn process_with_language_pack(
    request: &ProcessRequest,
) -> ParseResult<LanguagePackProcessAnalysis> {
    let pack = match language_pack() {
        Ok(pack) => pack,
        Err(error) => {
            return ParseResult {
                ok: false,
                diagnostics: vec![Diagnostic {
                    severity: DiagnosticSeverity::Error,
                    category: DiagnosticCategory::UnsupportedFeature,
                    message: error,
                    path: None,
                }],
                analysis: None,
                policies: vec![],
            };
        }
    };

    match pack.process(&request.source, &ProcessConfig::new(&request.language).all()) {
        Ok(result) => ParseResult {
            ok: true,
            diagnostics: vec![],
            analysis: Some(LanguagePackProcessAnalysis {
                language: result.language,
                structure: result
                    .structure
                    .iter()
                    .map(|item| ProcessStructureItem {
                        kind: structure_kind_name(&item.kind),
                        name: item.name.clone(),
                        span: ProcessSpan {
                            start_byte: item.span.start_byte,
                            end_byte: item.span.end_byte,
                            start_row: item.span.start_line,
                            start_col: item.span.start_column,
                            end_row: item.span.end_line,
                            end_col: item.span.end_column,
                        },
                    })
                    .collect(),
                imports: result
                    .imports
                    .iter()
                    .map(|item| process_import_info(&request.language, &request.source, item))
                    .collect(),
                diagnostics: result
                    .diagnostics
                    .iter()
                    .map(|diagnostic| ProcessDiagnostic {
                        message: diagnostic.message.clone(),
                        severity: diagnostic_severity_name(&diagnostic.severity),
                    })
                    .collect(),
                backend_ref: kreuzberg_language_pack_backend(),
            }),
            policies: vec![],
        },
        Err(error) => ParseResult {
            ok: false,
            diagnostics: vec![Diagnostic {
                severity: DiagnosticSeverity::Error,
                category: DiagnosticCategory::UnsupportedFeature,
                message: error.to_string(),
                path: None,
            }],
            analysis: None,
            policies: vec![],
        },
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn normalizes_unterminated_gitignore_without_projecting_the_parser_lf() {
        let source = "# café\r\nGemfile.lock\t";
        let result = super::parse_normalized_with_language_pack(&super::ParserRequest {
            source: source.into(),
            language: "gitignore".into(),
            dialect: None,
        });
        assert!(result.ok, "{:?}", result.diagnostics);
        assert!(result.nodes.iter().all(|node| {
            let range = &node.span.range;
            source.get(range.start_byte..range.end_byte) == Some(node.source_fragment.as_str())
        }));
        let root = result.nodes.iter().find(|node| node.id == result.root_id).unwrap();
        assert_eq!(root.span.end_point, super::SourcePoint { row: 1, column: 13 });
        assert_eq!(root.span.range.end_byte, source.len());
        assert!(
            result
                .nodes
                .iter()
                .any(|node| node.kind == "pattern" && node.source_fragment == "Gemfile.lock\t")
        );
    }

    use super::*;

    #[test]
    fn an_environment_value_names_a_registered_backend_or_nothing() {
        assert_eq!(backend_id_named(Some(" pest ")).as_deref(), Some("pest"));
        for nothing in [None, Some(""), Some("  "), Some("auto"), Some("AUTO"), Some("no-such")] {
            assert_eq!(backend_id_named(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn parses_valid_json_with_language_pack() {
        let result = parse_with_language_pack(&ParserRequest {
            source: "{\"alpha\":1}".to_string(),
            language: "json".to_string(),
            dialect: None,
        });

        assert!(result.ok);
        assert_eq!(
            result.analysis,
            Some(LanguagePackAnalysis {
                language: "json".to_string(),
                dialect: None,
                root_type: "document".to_string(),
                has_error: false,
                backend_ref: kreuzberg_language_pack_backend(),
            })
        );
        assert!(result.diagnostics.is_empty());
    }

    #[test]
    fn reports_invalid_json_with_language_pack() {
        let result = parse_with_language_pack(&ParserRequest {
            source: "{\"alpha\":1,}".to_string(),
            language: "json".to_string(),
            dialect: None,
        });

        assert!(!result.ok);
        assert!(result.analysis.is_none());
        assert_eq!(
            result.diagnostics[0].message,
            "tree-sitter-language-pack reported syntax errors for json."
        );
    }

    #[test]
    fn normalizes_language_pack_nodes_with_exact_source_spans() {
        let source = "{\r\n  \"name\" : \"structuredmerge\",\r\n  \"enabled\": true\r\n}\r\n";
        let result = parse_normalized_with_language_pack(&ParserRequest {
            source: source.to_string(),
            language: "json".to_string(),
            dialect: Some("json".to_string()),
        });

        assert!(result.ok);
        assert!(result.source_fragments_available);
        assert_eq!(result.root_id, "tslp:json:0");
        assert_eq!(result.nodes[0].source_fragment, source);
        let pair = result
            .nodes
            .iter()
            .find(|node| node.kind == "pair" && node.source_fragment.contains("name"))
            .expect("name pair should be normalized");
        assert_eq!(pair.source_fragment, "\"name\" : \"structuredmerge\"");
        assert!(result.nodes.iter().any(|node| {
            node.field_name.as_deref() == Some("key") && node.source_fragment == "\"name\""
        }));
        assert!(
            result.nodes.iter().any(|node| node.kind == "{" && node.role == NodeRole::Delimiter)
        );
        assert!(
            result.nodes.iter().any(|node| node.kind == "," && node.role == NodeRole::Separator)
        );

        let index = NormalizedTreeIndex::new(&result.nodes).expect("normalized tree should index");
        let root = index.root(&result.root_id).expect("normalized tree should expose its root");
        assert_eq!(root.kind, "document");
        assert!(index.find_descendant(root, |node| node.kind == "pair").is_some());
        assert_eq!(index.descendants(root).len(), result.nodes.len() - 1);
    }

    #[test]
    fn normalized_tree_index_rejects_broken_relationships() {
        let result = parse_normalized_with_language_pack(&ParserRequest {
            source: "{\"answer\": 42}\n".to_string(),
            language: "json".to_string(),
            dialect: Some("json".to_string()),
        });
        let mut nodes = result.nodes;
        nodes[0].child_ids.push("missing".to_string());

        assert_eq!(
            NormalizedTreeIndex::new(&nodes).unwrap_err(),
            format!("normalized node {:?} references missing child \"missing\"", nodes[0].id)
        );
    }

    #[test]
    fn normalizes_language_specific_comment_node_kinds() {
        let result = parse_normalized_with_language_pack(&ParserRequest {
            source: "// retained\nfn answer() -> i32 { 42 }\n".to_string(),
            language: "rust".to_string(),
            dialect: Some("rust".to_string()),
        });

        assert!(result.ok);
        assert!(result.nodes.iter().any(|node| {
            node.kind == "line_comment"
                && node.role == NodeRole::Comment
                && node.source_fragment == "// retained"
        }));
    }

    #[test]
    fn retains_partial_normalized_tree_for_language_pack_parse_errors() {
        let result = parse_normalized_with_language_pack(&ParserRequest {
            source: "{\"trailing\":true,}".to_string(),
            language: "json".to_string(),
            dialect: Some("json".to_string()),
        });

        assert!(!result.ok);
        assert!(!result.nodes.is_empty());
        assert!(!result.parse_error_tolerance.error_nodes.is_empty());
        assert_eq!(result.diagnostics.len(), 1);
    }

    #[test]
    fn classifies_structured_import_module_sources() {
        let cases = [
            ("rust", "use std::fmt;\n\npub fn answer() -> i32 {\n    2\n}\n", "std::fmt"),
            (
                "typescript",
                "import { x } from './x';\n\nexport function answer() {\n  return 2;\n}\n",
                "./x",
            ),
            ("go", "package main\n\nimport \"fmt\"\n\nfunc answer() int {\n\treturn 2\n}\n", "fmt"),
        ];

        for (language, source, expected_source) in cases {
            let result = process_with_language_pack(&ProcessRequest {
                source: source.to_string(),
                language: language.to_string(),
            });
            assert!(result.ok, "{language} diagnostics: {:?}", result.diagnostics);
            let analysis = result.analysis.expect("process should include analysis");
            assert_eq!(
                analysis.imports.first().map(|item| item.source.as_str()),
                Some(expected_source),
                "{language} import source"
            );
            assert!(
                analysis
                    .imports
                    .iter()
                    .all(|item| item.source_kind == ProcessImportSourceKind::Module),
                "{language} imports should be classified as module sources: {:?}",
                analysis.imports
            );
        }
    }
}
