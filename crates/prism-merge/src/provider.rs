//! Typed TreeHaver provider for Prism, so that Prism takes part in parser
//! selection like any other backend: it is probed, ranked by the caller's
//! preference and reported in the selection report.
//!
//! Registration is not default selection. A caller that prefers Prism says so
//! in its `ParserSelection` or in the service's language profile.
use tree_haver::{
    ByteRange, NodeRole, SourcePoint, SourceSpan,
    parsed::{ChildEdge, Metadata, ParseDiagnostic, ParseNode, ParseOutput, ParseSeverity},
    service::{
        ExecutionContext, PARSE_RESULT_SCHEMA, ParseRequest, ParserProbeRequest, ParserProbeResult,
        ParserProvider, ParserProviderDescriptor, ProviderFault,
    },
    source::{SourceDocument, SourceEncoding},
};

use crate::{
    BACKEND_ID, PACKAGE_NAME,
    prism_tree::{fields, kind, name},
};

const LANGUAGE: &str = "ruby";

pub struct PrismProvider {
    descriptor: ParserProviderDescriptor,
}

fn fault(code: &str, message: impl Into<String>) -> ProviderFault {
    ProviderFault { code: code.into(), message: message.into() }
}

impl Default for PrismProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PrismProvider {
    pub fn new() -> Self {
        crate::ensure_backend_registered();
        Self {
            descriptor: ParserProviderDescriptor {
                id: BACKEND_ID.into(),
                family: "native".into(),
                runtime: "rust".into(),
                package: PACKAGE_NAME.into(),
                package_version: env!("CARGO_PKG_VERSION").into(),
                parser: "ruby-prism".into(),
                parser_version: "runtime".into(),
                grammar: None,
                grammar_version: None,
                languages: vec![LANGUAGE.into()],
                dialects: vec![],
                contracts: vec![PARSE_RESULT_SCHEMA.into()],
                capabilities: vec!["diagnostics".into(), "source_spans".into()],
                probe_id: BACKEND_ID.into(),
                priority: 0,
                metadata: Default::default(),
                extensions: vec![],
            },
        }
    }

    fn parse(
        &self,
        request: ParseRequest,
        context: &ExecutionContext,
    ) -> Result<ParseOutput, ProviderFault> {
        let interrupted = |e| fault("execution.interrupted", format!("{e:?}"));
        context.check().map_err(interrupted)?;
        if request.language != LANGUAGE
            || request.dialect.is_some()
            || request.options.tokens
            || request.options.comments
            || request.source.descriptor.encoding != SourceEncoding::Utf8
        {
            return Err(fault(
                "request.unsupported",
                "unsupported language, dialect, encoding or parser option",
            ));
        }
        let source = SourceDocument::validate(request.source.clone(), context.max_input_bytes)
            .map_err(|e| fault("source.invalid", e.to_string()))?;
        let bytes = source.bytes();
        let parsed = ruby_prism::parse(bytes);
        context.check().map_err(interrupted)?;

        let mut diagnostics = Vec::new();
        for (index, error) in parsed.errors().enumerate() {
            if diagnostics.len() >= context.max_diagnostics {
                break;
            }
            diagnostics.push(ParseDiagnostic {
                id: format!("parse.syntax-error.{index}"),
                severity: ParseSeverity::Error,
                category: "parse_error".into(),
                code: Some("prism.syntax-error".into()),
                message: String::from_utf8_lossy(error.message()).into_owned(),
                source_role: source.descriptor().role,
                span: Some(span(&error.location(), bytes)),
                node_id: None,
                blocking: true,
                metadata: Default::default(),
                extra: Default::default(),
            });
        }
        let ok = diagnostics.is_empty();
        let mut nodes: Vec<ParseNode> = Vec::new();
        // Prism recovers from errors, but this provider does not claim partial trees.
        if ok {
            // Iterative traversal avoids adding a Rust call-stack limit to the tree.
            let mut stack = vec![(parsed.node(), None::<usize>, None::<&'static str>)];
            while let Some((node, parent, field_name)) = stack.pop() {
                context.check().map_err(interrupted)?;
                if nodes.len() >= context.max_nodes {
                    return Err(fault("resource.limit", "native node projection exceeds budget"));
                }
                let index = nodes.len();
                let id = format!("prism:{index}");
                if let Some(parent) = parent {
                    let edge_index = nodes[parent].children.len() as u64;
                    nodes[parent].children.push(ChildEdge {
                        node_id: id.clone(),
                        index: edge_index,
                        field_name: field_name.map(str::to_string),
                        extra: Default::default(),
                    });
                }
                let below = fields(&node);
                let mut metadata = Metadata::new();
                if let Some(name) = name(&node) {
                    metadata.insert("name".into(), serde_json::Value::String(name));
                }
                if let Some(location) = closing_delimiter(&node) {
                    let start = span(&location, bytes).range.start_byte;
                    metadata.insert("closing_delimiter_start".into(), start.to_string().into());
                }
                nodes.push(ParseNode {
                    id,
                    kind: snake_case(kind(&node)),
                    native_type: kind(&node).into(),
                    role: if below.is_empty() { NodeRole::Token } else { NodeRole::Structural },
                    named: true,
                    missing: false,
                    has_error: false,
                    span: span(&node.location(), bytes),
                    parent_id: parent.map(|p| nodes[p].id.clone()),
                    children: vec![],
                    semantic_roles: vec![],
                    unsupported_features: vec![],
                    extensions: vec![],
                    metadata,
                    extra: Default::default(),
                });
                stack.extend(
                    below.into_iter().rev().map(|(field, child)| (child, Some(index), Some(field))),
                );
            }
            if let Some(data) = parsed.data_loc() {
                let start = span(&data, bytes).range.start_byte;
                nodes[0].metadata.insert("data_start".into(), start.to_string().into());
            }
            cover_children(&mut nodes);
        }
        Ok(ParseOutput {
            request_id: request.request_id,
            source: source.descriptor().clone(),
            ok,
            root_id: nodes.first().map(|n| n.id.clone()),
            nodes,
            comments: vec![],
            diagnostics,
            extensions: vec![],
            metadata: request.metadata,
            extra: [(
                "request_extra".into(),
                serde_json::to_value(request.extra).unwrap_or_default(),
            )]
            .into(),
        })
    }
}

/// Prism reports closing delimiters as locations rather than child nodes.
fn closing_delimiter<'pr>(node: &ruby_prism::Node<'pr>) -> Option<ruby_prism::Location<'pr>> {
    match node {
        ruby_prism::Node::ArrayNode { .. } => node.as_array_node()?.closing_loc(),
        ruby_prism::Node::BlockNode { .. } => Some(node.as_block_node()?.closing_loc()),
        ruby_prism::Node::ClassNode { .. } => Some(node.as_class_node()?.end_keyword_loc()),
        ruby_prism::Node::ModuleNode { .. } => Some(node.as_module_node()?.end_keyword_loc()),
        ruby_prism::Node::SingletonClassNode { .. } => {
            Some(node.as_singleton_class_node()?.end_keyword_loc())
        }
        _ => None,
    }
}

/// `ClassNode` as `class_node`: the kind the Ruby Prism backend reports.
fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (at, ch) in name.chars().enumerate() {
        if ch.is_ascii_uppercase() && at > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

/// A Prism location as a span of `source`.
fn span(location: &ruby_prism::Location<'_>, source: &[u8]) -> SourceSpan {
    let slice = location.as_slice();
    let start = (slice.as_ptr() as usize).saturating_sub(source.as_ptr() as usize);
    let row = |line: i32| usize::try_from(line).unwrap_or(1).saturating_sub(1);
    SourceSpan {
        range: ByteRange { start_byte: start, end_byte: start + slice.len() },
        start_point: SourcePoint {
            row: row(location.start_line()),
            column: location.start_column() as usize,
        },
        end_point: SourcePoint {
            row: row(location.end_line()),
            column: location.end_column() as usize,
        },
    }
}

/// The parse contract has every node span its children. Prism gives a heredoc
/// the location of its opening tag while its body sits further down, so widen
/// each parent to cover what is below it. Nodes are in pre-order: a reverse
/// pass sees every child before its parent.
fn cover_children(nodes: &mut [ParseNode]) {
    let index: std::collections::HashMap<String, usize> =
        nodes.iter().enumerate().map(|(at, node)| (node.id.clone(), at)).collect();
    for at in (0..nodes.len()).rev() {
        let Some(parent) = nodes[at].parent_id.as_ref().and_then(|id| index.get(id)).copied()
        else {
            continue;
        };
        let child = nodes[at].span.clone();
        let span = &mut nodes[parent].span;
        if child.range.start_byte < span.range.start_byte {
            span.range.start_byte = child.range.start_byte;
            span.start_point = child.start_point;
        }
        if child.range.end_byte > span.range.end_byte {
            span.range.end_byte = child.range.end_byte;
            span.end_point = child.end_point;
        }
    }
}

impl ParserProvider for PrismProvider {
    fn descriptor(&self) -> &ParserProviderDescriptor {
        &self.descriptor
    }

    /// Prism is compiled in: where this crate is built, the parser is there.
    fn probe(&self, request: &ParserProbeRequest) -> Result<ParserProbeResult, ProviderFault> {
        let available = request.language == LANGUAGE && request.dialect.is_none();
        Ok(ParserProbeResult { available, loadable: available })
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tree_haver::{
        language_pack_provider::LanguagePackProvider,
        service::{
            ParseOptions, ParseService, ParserRegistry, ParserSelection, ParserSelectionRequest,
            TreeHaverParseService,
        },
        source::{SourceRole, source_input},
    };

    use super::*;

    fn context() -> ExecutionContext {
        ExecutionContext {
            cancelled: Default::default(),
            deadline: None,
            max_batch_items: 1,
            max_input_bytes: u64::MAX,
            max_nodes: usize::MAX,
            max_diagnostics: usize::MAX,
        }
    }

    fn options() -> ParseOptions {
        ParseOptions { comments: false, tokens: false, diagnostics: true, native_extensions: false }
    }

    fn registry() -> ParserRegistry {
        let registry = ParserRegistry::default();
        registry.register(Arc::new(PrismProvider::new())).unwrap();
        registry
    }

    fn request(source: &str) -> ParseRequest {
        ParseRequest {
            schema: tree_haver::service::PARSE_REQUEST_SCHEMA.into(),
            request_id: "prism-test".into(),
            source: source_input(
                "prism-test".into(),
                SourceRole::Source,
                SourceEncoding::Utf8,
                source.as_bytes().to_vec(),
            )
            .unwrap(),
            language: LANGUAGE.into(),
            dialect: None,
            selection: ParserSelection {
                backend_id: Some(BACKEND_ID.into()),
                preference: vec![],
                required_capabilities: vec![],
            },
            options: options(),
            metadata: Default::default(),
            extra: Default::default(),
        }
    }

    // The service validates every document a provider returns, so a result
    // here is a tree that meets the parse contract: connected, ordered edges,
    // every parent spanning its children.
    #[test]
    fn the_service_accepts_a_prism_tree() {
        let source = "class Greeter\n  def hi(name) = puts(<<~TEXT)\n    hi #{name}\n  TEXT\nend\n";
        let results = TreeHaverParseService::default()
            .parse_batch(vec![request(source)], &registry().snapshot().unwrap(), &context())
            .unwrap();
        let document = &results[0].document;
        assert_eq!(results[0].backend.id, "prism");
        let kind = |id: &str| document.node(id).unwrap().kind.clone();
        assert_eq!(
            [kind("prism:0"), kind("prism:1"), kind("prism:2")],
            ["program_node", "statements_node", "class_node"]
        );
        let class = document.node("prism:2").unwrap();
        assert_eq!(class.children[0].field_name.as_deref(), Some("constant_path"));
        assert_eq!(&source[class.span.range.start_byte..class.span.range.end_byte], source.trim());
    }

    #[test]
    fn names_prism_holds_as_values_ride_along_on_their_nodes() {
        let source = "LIMIT = 1\ndef self.hi(name) = puts(name)\n@seen ||= []\n";
        let results = TreeHaverParseService::default()
            .parse_batch(vec![request(source)], &registry().snapshot().unwrap(), &context())
            .unwrap();
        let nodes = results[0].normalized_nodes().unwrap();
        let named: Vec<(&str, &str)> = nodes
            .iter()
            .filter_map(|node| {
                let name = node.metadata.get(tree_haver::NATIVE_FACTS)?.get("name")?;
                Some((node.kind.as_str(), name.as_str()))
            })
            .collect();
        assert_eq!(
            named,
            [
                ("ConstantWriteNode", "LIMIT"),
                ("DefNode", "hi"),
                ("CallNode", "puts"),
                ("InstanceVariableOrWriteNode", "@seen"),
            ]
        );
    }

    #[test]
    fn a_syntax_error_is_a_blocking_diagnostic_without_a_tree() {
        let output =
            PrismProvider::new().parse_batch(vec![request("def (")], &context()).unwrap().remove(0);
        assert!(!output.ok);
        assert!(output.nodes.is_empty());
        assert!(output.diagnostics.iter().all(|diagnostic| diagnostic.blocking));
    }

    #[test]
    fn selection_follows_the_preference_order() {
        let registry = registry();
        registry
            .register(Arc::new(
                LanguagePackProvider::new_cached_only("other".into(), LANGUAGE.into()).unwrap(),
            ))
            .unwrap();
        let select = |order: [&str; 2]| {
            let request = ParserSelectionRequest {
                language: LANGUAGE.into(),
                dialect: None,
                selection: ParserSelection {
                    backend_id: None,
                    preference: order.iter().map(|id| id.to_string()).collect(),
                    required_capabilities: vec![],
                },
                options: options(),
            };
            TreeHaverParseService::default()
                .selection_report(&request, &registry.snapshot().unwrap(), &context())
                .unwrap()
        };
        assert_eq!(select(["prism", "other"]).selected_backend.as_deref(), Some("prism"));
        // Preferred but not loadable is skipped; preferred and loadable wins.
        let report = select(["other", "prism"]);
        let other = report.candidates.iter().find(|c| c.backend_id == "other").unwrap();
        let expected = if other.loadable == Some(true) { "other" } else { "prism" };
        assert_eq!(report.selected_backend.as_deref(), Some(expected));
    }
}
