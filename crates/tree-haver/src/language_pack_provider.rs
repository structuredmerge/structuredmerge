//! Explicit typed TreeHaver provider for the existing Rust language pack.
//! Construction never loads a grammar. `new` retains the language pack's
//! configured cache/download behavior; `new_cached_only` forbids acquisition.
//! Registration is not default selection or asset-provenance verification.
use crate::{
    ByteRange, NodeRole, SourcePoint, SourceSpan,
    parsed::{
        AttachmentHint, ChildEdge, NativeExtension, ParseComment, ParseDiagnostic, ParseNode,
        ParseOutput, ParseSeverity,
    },
    service::{
        ExecutionContext, PARSE_RESULT_SCHEMA, ParseRequest, ParserProbeRequest, ParserProbeResult,
        ParserProvider, ParserProviderDescriptor, ProviderFault,
    },
    source::{SourceDocument, SourceEncoding},
};

pub struct LanguagePackProvider {
    descriptor: ParserProviderDescriptor,
    cached_only: bool,
}

fn fault(code: &str, message: impl Into<String>) -> ProviderFault {
    ProviderFault { code: code.into(), message: message.into() }
}

fn node_flags(payload: serde_json::Value) -> NativeExtension {
    NativeExtension {
        schema: "tree-haver.tree-sitter.node/v1".into(),
        namespace: "tree-sitter".into(),
        capabilities: vec!["node_flags".into()],
        payload,
        extra: Default::default(),
    }
}

/// The parse of a text: one node that covers it.
fn text_output(request: &ParseRequest, source: &SourceDocument, text: &str) -> ParseOutput {
    let last_line = text.rfind('\n').map_or(0, |at| at + 1);
    let id = "text:0".to_owned();
    ParseOutput {
        request_id: request.request_id.clone(),
        source: source.descriptor().clone(),
        ok: true,
        root_id: Some(id.clone()),
        nodes: vec![ParseNode {
            id,
            kind: TEXT_LANGUAGE.into(),
            native_type: TEXT_LANGUAGE.into(),
            role: NodeRole::Structural,
            named: true,
            missing: false,
            has_error: false,
            span: SourceSpan {
                range: ByteRange { start_byte: 0, end_byte: text.len() },
                start_point: SourcePoint { row: 0, column: 0 },
                end_point: SourcePoint {
                    row: text.matches('\n').count(),
                    column: text.len() - last_line,
                },
            },
            parent_id: None,
            children: vec![],
            semantic_roles: vec![],
            unsupported_features: vec![],
            extensions: if request.options.native_extensions {
                vec![node_flags(serde_json::json!({"extra": false}))]
            } else {
                vec![]
            },
            metadata: Default::default(),
            extra: Default::default(),
        }],
        comments: vec![],
        diagnostics: vec![],
        extensions: vec![],
        metadata: request.metadata.clone(),
        extra: [("request_extra".into(), serde_json::to_value(request.extra.clone()).unwrap())]
            .into(),
    }
}

/// The language of a text no grammar describes. TreeHaver parses it itself:
/// one node that covers the source.
pub const TEXT_LANGUAGE: &str = "text";

/// The language of a `.env` file. TreeHaver parses it itself so unquoted
/// apostrophes and `export KEY=value` assignments work without a shell grammar.
pub const DOTENV_LANGUAGE: &str = crate::dotenv::DOTENV_LANGUAGE;

impl LanguagePackProvider {
    pub fn new(id: String, language: String) -> Result<Self, ProviderFault> {
        if id.trim().is_empty() || language.trim().is_empty() {
            return Err(fault("request.invalid", "provider ID and language must not be empty"));
        }
        Ok(Self {
            cached_only: false,
            descriptor: ParserProviderDescriptor {
                id: id.clone(),
                family: "tree-sitter".into(),
                runtime: "rust".into(),
                package: "tree-haver".into(),
                package_version: env!("CARGO_PKG_VERSION").into(),
                parser: "tree-sitter-language-pack".into(),
                parser_version: "runtime".into(),
                grammar: Some(language.clone()),
                grammar_version: None,
                languages: vec![language],
                dialects: vec![],
                contracts: vec![PARSE_RESULT_SCHEMA.into()],
                capabilities: vec![
                    "comments".into(),
                    "diagnostics".into(),
                    "native_extensions".into(),
                    "partial_trees".into(),
                    "source_spans".into(),
                ],
                probe_id: id,
                priority: 0,
                metadata: Default::default(),
                extensions: vec![node_flags(serde_json::json!({}))],
            },
        })
    }

    /// Restrict probing and parsing to grammars already usable in this process
    /// or in TSLP's configured local library/cache directories. Never acquire a
    /// missing grammar. Construction itself does not configure or load TSLP.
    pub fn new_cached_only(id: String, language: String) -> Result<Self, ProviderFault> {
        let mut provider = Self::new(id, language)?;
        provider.cached_only = true;
        provider.descriptor.metadata.insert("grammar_policy".into(), "cached-only".into());
        Ok(provider)
    }

    fn parser(&self, language: &str) -> Result<tree_sitter_language_pack::Parser, ProviderFault> {
        let pack = crate::language_pack().map_err(|e| fault("parser.unavailable", e))?;
        // TSLP's Pack::has_parser never downloads. Success loads/pins the
        // Language in its registry; Pack::parser then uses that same cached
        // Language. Cache-file removal/clean_cache do not evict loaded
        // Languages. Do not replace this with has_language (which also accepts
        // known-but-uninstalled grammar names) or a file stat.
        if self.cached_only && !pack.has_parser(language) {
            return Err(fault(
                "parser.local_unavailable",
                "no usable local grammar; cached-only policy forbids acquisition",
            ));
        }
        pack.parser(language).map_err(|e| fault("parser.unavailable", e.to_string()))
    }

    fn parse(
        &self,
        request: ParseRequest,
        context: &ExecutionContext,
    ) -> Result<ParseOutput, ProviderFault> {
        context.check().map_err(|e| fault("execution.interrupted", format!("{e:?}")))?;
        if request.language != self.descriptor.languages[0]
            || request.dialect.is_some()
            || request.options.tokens
            || request.source.descriptor.encoding != SourceEncoding::Utf8
        {
            return Err(fault(
                "request.unsupported",
                "unsupported language, dialect, encoding or parser option",
            ));
        }
        let source = SourceDocument::validate(request.source.clone(), context.max_input_bytes)
            .map_err(|e| fault("source.invalid", e.to_string()))?;
        let text = std::str::from_utf8(source.bytes())
            .map_err(|e| fault("source.invalid", e.to_string()))?;
        if request.language == TEXT_LANGUAGE {
            return Ok(text_output(&request, &source, text));
        }
        if request.language == DOTENV_LANGUAGE {
            return crate::dotenv::parse_output(&request, &source, text, context);
        }
        let mut parser = self.parser(&request.language)?;
        let tree =
            parser.parse(text).ok_or_else(|| fault("parser.failed", "parser returned no tree"))?;
        context.check().map_err(|e| fault("execution.interrupted", format!("{e:?}")))?;
        let root = tree.root_node();
        let ok = !root.has_error();
        let mut nodes: Vec<ParseNode> = Vec::new();
        let mut comments = Vec::new();
        // Iterative traversal avoids adding a Rust call-stack limit to the tree.
        let mut stack = vec![(root, None::<usize>, None::<String>)];
        while let Some((node, parent, field_name)) = stack.pop() {
            context.check().map_err(|e| fault("execution.interrupted", format!("{e:?}")))?;
            if nodes.len() >= context.max_nodes {
                return Err(fault("resource.limit", "native node projection exceeds budget"));
            }
            let index = nodes.len();
            let id = format!("tslp:{}:{index}", request.language);
            let fragment = text
                .get(node.start_byte()..node.end_byte())
                .ok_or_else(|| fault("parser.invalid_span", "native span cuts source bytes"))?;
            let mut role = crate::tree_sitter_node_role(&node, fragment);
            // Pieces of a comment (tree-sitter-rust's `doc_comment` payload inside a
            // doc `line_comment`) are not independent comments.
            if role == NodeRole::Comment
                && parent.is_some_and(|parent| nodes[parent].role == NodeRole::Comment)
            {
                role = NodeRole::Token;
            }
            let start = node.start_position();
            let end = node.end_position();
            // The parse contract requires every native Comment-role node to
            // have a comment record, even without optional comment enrichment.
            if role == NodeRole::Comment {
                comments.push(ParseComment {
                    node_id: id.clone(),
                    native_kind: node.kind(),
                    attachment_hint: AttachmentHint::Unknown,
                    metadata: Default::default(),
                    extra: Default::default(),
                });
            }
            if let Some(parent) = parent {
                let edge_index = nodes[parent].children.len() as u64;
                nodes[parent].children.push(ChildEdge {
                    node_id: id.clone(),
                    index: edge_index,
                    field_name,
                    extra: Default::default(),
                });
            }
            nodes.push(ParseNode {
                id,
                kind: node.kind(),
                native_type: node.kind(),
                role,
                named: node.is_named(),
                missing: node.is_missing(),
                has_error: node.has_error(),
                span: SourceSpan {
                    range: ByteRange { start_byte: node.start_byte(), end_byte: node.end_byte() },
                    start_point: SourcePoint { row: start.row, column: start.column },
                    end_point: SourcePoint { row: end.row, column: end.column },
                },
                parent_id: parent.map(|p| nodes[p].id.clone()),
                children: vec![],
                semantic_roles: vec![],
                unsupported_features: vec![],
                extensions: if request.options.native_extensions {
                    vec![node_flags(serde_json::json!({"extra": node.is_extra()}))]
                } else {
                    vec![]
                },
                metadata: Default::default(),
                extra: Default::default(),
            });
            if node.child_count() > context.max_nodes.saturating_sub(nodes.len() + stack.len()) {
                return Err(fault("resource.limit", "native node projection exceeds budget"));
            }
            let mut children = Vec::new();
            let mut cursor = node.walk();
            if cursor.goto_first_child() {
                loop {
                    children.push((cursor.node(), Some(index), cursor.field_name()));
                    if !cursor.goto_next_sibling() {
                        break;
                    }
                }
            }
            stack.extend(children.into_iter().rev());
        }
        let diagnostics = if ok {
            vec![]
        } else {
            vec![ParseDiagnostic {
                id: "parse.syntax-error".into(),
                severity: ParseSeverity::Error,
                category: "parse_error".into(),
                code: Some("tree-sitter.syntax-error".into()),
                message: "native parser reported syntax errors".into(),
                source_role: source.descriptor().role,
                span: None,
                node_id: None,
                blocking: true,
                metadata: Default::default(),
                extra: Default::default(),
            }]
        };
        Ok(ParseOutput {
            request_id: request.request_id,
            source: source.descriptor().clone(),
            ok,
            root_id: nodes.first().map(|n| n.id.clone()),
            nodes,
            comments,
            diagnostics,
            extensions: vec![],
            metadata: request.metadata,
            extra: [("request_extra".into(), serde_json::to_value(request.extra).unwrap())].into(),
        })
    }
}

impl ParserProvider for LanguagePackProvider {
    fn descriptor(&self) -> &ParserProviderDescriptor {
        &self.descriptor
    }

    fn probe(&self, request: &ParserProbeRequest) -> Result<ParserProbeResult, ProviderFault> {
        if request.language != self.descriptor.languages[0] || request.dialect.is_some() {
            return Ok(ParserProbeResult { available: false, loadable: false });
        }
        if !matches!(request.language.as_str(), TEXT_LANGUAGE | DOTENV_LANGUAGE) {
            self.parser(&request.language)?;
        }
        Ok(ParserProbeResult { available: true, loadable: true })
    }

    fn parse_batch(
        &self,
        requests: Vec<ParseRequest>,
        context: &ExecutionContext,
    ) -> Result<Vec<ParseOutput>, ProviderFault> {
        if requests.len() > context.max_batch_items {
            return Err(fault("resource.limit", "parse batch exceeds budget"));
        }
        requests.into_iter().map(|request| self.parse(request, context)).collect()
    }
}
