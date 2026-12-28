//! Rust declaration ownership uses native syn item identities and spans when that
//! provider is selected, then applies shared comment and line ownership rules.
//! Nested owner/member semantics stay out of scope.
use ast_merge::{
    CommentScope, LayoutAugmentation, LayoutOwner, NormalizedCommentEvidence,
    SourceLineDisposition, SourcePreservingOwnerDocument, augment_layout_with_comment_augmentation,
    augment_normalized_comments_with_evidence_scope, native_analysis::NativeOwnerAnalysis,
    source_line_dispositions_from_augmentations,
};
use std::collections::HashMap;
use tree_haver::service::ParsedResult;

#[derive(Clone, Debug, PartialEq)]
pub struct RustSourceLineAnalysis {
    pub owners: NativeOwnerAnalysis,
    pub comments: NormalizedCommentEvidence,
    pub layout: LayoutAugmentation,
    pub dispositions: Vec<SourceLineDisposition>,
}

pub fn analysis(parsed: &ParsedResult) -> Result<NativeOwnerAnalysis, String> {
    analysis_with_diagnostics(parsed).map_err(|error| error.message)
}

pub fn analysis_with_diagnostics(
    parsed: &ParsedResult,
) -> Result<NativeOwnerAnalysis, ast_merge::native_analysis::NativeAnalysisError> {
    if !parsed.backend.languages.iter().any(|language| language == "rust") {
        return Err("Rust analysis requires a Rust parser".into());
    }
    let nodes = parsed.normalized_nodes()?;
    let root = parsed.document.output().root_id.as_deref().ok_or("Rust parse omitted its root")?;
    let index = tree_haver::NormalizedTreeIndex::new(&nodes)?;
    let root_node = index.root(root)?;
    let source = std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())?;
    let parser_is_syn = parsed.backend.parser == "syn";
    if index.children(root_node).iter().all(|node| node.role == tree_haver::NodeRole::Comment) {
        let empty_analysis = NativeOwnerAnalysis {
            document: SourcePreservingOwnerDocument { source: source.to_string(), owners: vec![] },
            owner_node_ids: Default::default(),
            attached_comment_node_ids: Default::default(),
        };
        empty_analysis.validate(parsed)?;
        return Ok(empty_analysis);
    }
    let mut analysis = ast_merge::project_named_top_level_analysis_with_classified_errors(
        source,
        root,
        &nodes,
        if parser_is_syn { super::owner_policy_for_syn() } else { super::owner_policy() },
        |node| {
            let fragment = node.source_fragment.trim_start();
            let inner_doc = node.semantic_roles.iter().any(|role| role == "inner_doc_comment")
                || fragment.starts_with("//!")
                || fragment.starts_with("/*!");
            if inner_doc && node.parent_id.as_deref() == Some(root) {
                CommentScope::Root
            } else {
                CommentScope::Owner
            }
        },
    )
    .map_err(|error| match error {
        ast_merge::NamedOwnerProjectionError::Unsupported(message) => {
            ast_merge::native_analysis::NativeAnalysisError::unsupported(message)
        }
        ast_merge::NamedOwnerProjectionError::AmbiguousOwner(message) => {
            ast_merge::native_analysis::NativeAnalysisError::ambiguous_owner(message)
        }
    })?;
    // A native `syn` provider already supplies authoritative Rust item spans.
    // Keep its projected owners and comment nodes as the source of truth instead
    // of reparsing through Tree-sitter as an acceptance gate. The legacy
    // Tree-sitter provider still gets the native identity cross-check.
    if parsed.backend.parser != "syn" {
        let native_document =
            super::parse_source_preserving_rust_native_with_treesitter_comments(source)?;
        let projected_ids =
            analysis.document.owners.iter().map(|owner| owner.id.as_str()).collect::<Vec<_>>();
        let native_ids =
            native_document.owners.iter().map(|owner| owner.id.as_str()).collect::<Vec<_>>();
        if projected_ids != native_ids {
            return Err("syn and TreeHaver disagree on supported Rust owner identity/order".into());
        }
        analysis.document = native_document;
    }
    analysis.validate(parsed)?;
    Ok(analysis)
}

/// Compose Rust owners, comments, gaps, and line dispositions using the shared
/// ast-merge rubric. The provider contributes syntax/comment facts only.
pub fn source_line_analysis(parsed: &ParsedResult) -> Result<RustSourceLineAnalysis, String> {
    let owners = analysis(parsed)?;
    let source = std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())?;
    let nodes = parsed.normalized_nodes()?;
    let root_id =
        parsed.document.output().root_id.as_deref().ok_or("Rust parse omitted its root")?;
    let parser_is_syn = parsed.backend.parser == "syn";
    let mut tree_to_semantic = HashMap::<String, String>::new();
    let mut native_owners = Vec::with_capacity(owners.document.owners.len());
    let mut semantic_owners = Vec::with_capacity(owners.document.owners.len());
    for owner in &owners.document.owners {
        let node_ids = owners
            .owner_node_ids
            .get(&owner.id)
            .ok_or_else(|| format!("Rust owner {} has no native node references", owner.id))?;
        let mut structural_nodes = Vec::new();
        for node_id in node_ids {
            let node = nodes.iter().find(|node| node.id == *node_id).ok_or_else(|| {
                format!("Rust owner {} references missing native node {node_id}", owner.id)
            })?;
            if node.role == tree_haver::NodeRole::Comment {
                continue;
            }
            if tree_to_semantic.insert(node_id.clone(), owner.id.clone()).is_some() {
                return Err(format!("native Rust node {node_id} maps to multiple owners"));
            }
            structural_nodes.push(node);
        }
        if structural_nodes.is_empty() {
            return Err(format!("Rust owner {} has no structural native nodes", owner.id));
        }
        let mut start_line = structural_nodes
            .iter()
            .map(|node| node.span.start_point.row + 1)
            .min()
            .ok_or_else(|| format!("Rust owner {} has no starting line", owner.id))?;
        // syn item spans include outer doc comments because Rust parses them as
        // doc attributes. Those lines are also emitted as comment facts, so the
        // structural line range starts after the leading doc-comment run.
        let source_line_text = source_lines(source);
        loop {
            while source_line_text
                .get(start_line.saturating_sub(1))
                .is_some_and(|line| line.trim().is_empty())
            {
                start_line += 1;
            }
            let leading_doc_end = nodes
                .iter()
                .filter(|node| {
                    node.role == tree_haver::NodeRole::Comment
                        && owner.start_byte <= node.span.range.start_byte
                        && node.span.range.end_byte <= owner.end_byte
                })
                .filter_map(|node| {
                    if node.span.start_point.row + 1 != start_line {
                        return None;
                    }
                    let text = node.source_fragment.trim_start();
                    let outer_doc = if parser_is_syn {
                        node.semantic_roles.iter().any(|role| role == "doc_comment")
                    } else {
                        // Tree-sitter does not expose Rust's doc-attribute semantics
                        // consistently, so keep this parser path's lexical projection
                        // separate from the native syn facts.
                        (text.starts_with("///") && !text.starts_with("////"))
                            || (text.starts_with("/**") && !text.starts_with("/***"))
                    };
                    outer_doc.then_some(node.span.last_line())
                })
                .max();
            match leading_doc_end {
                Some(end_line) => start_line = end_line + 1,
                None => break,
            }
        }
        let end_line = structural_nodes
            .iter()
            .map(|node| node.span.last_line())
            .max()
            .ok_or_else(|| format!("Rust owner {} has no ending line", owner.id))?;
        let primary_node_id = node_ids
            .last()
            .ok_or_else(|| format!("Rust owner {} has no primary node", owner.id))?;
        native_owners.push(LayoutOwner { owner_id: primary_node_id.clone(), start_line, end_line });
        semantic_owners.push(LayoutOwner { owner_id: owner.id.clone(), start_line, end_line });
    }
    let comments = augment_normalized_comments_with_evidence_scope(
        source,
        &native_owners,
        &nodes,
        "rust_comment",
        super::owner_policy().comment_attachment_policy,
        |node| {
            // tree-sitter-rust (1.27+) reports outer doc comments as their own kinds inside
            // the item's `attributes`; they are the item's leading comments.
            matches!(
                node.kind.as_str(),
                "line_comment"
                    | "block_comment"
                    | "line_outer_doc_comment"
                    | "block_outer_doc_comment"
            )
            .then(|| {
                if node.parent_id.as_deref() == Some(root_id)
                    && (node.source_fragment.trim_start().starts_with("//!")
                        || node.source_fragment.trim_start().starts_with("/*!"))
                {
                    CommentScope::Root
                } else {
                    CommentScope::Owner
                }
            })
        },
        normalize_rust_comment,
    )?;
    let mut comments = comments;
    for attachment in &mut comments.augmentation.attachments {
        attachment.owner_id = semantic_owner_id(&attachment.owner_id, &tree_to_semantic)?;
    }
    for region in &mut comments.augmentation.regions {
        if !region.owner_id.starts_with("document:") {
            region.owner_id = semantic_owner_id(&region.owner_id, &tree_to_semantic)?;
        }
    }
    for gap in &mut comments.augmentation.gaps {
        remap_optional_owner(&mut gap.before_owner_id, &tree_to_semantic)?;
        remap_optional_owner(&mut gap.after_owner_id, &tree_to_semantic)?;
    }
    let layout_lines = source_lines(source);
    let mut layout = augment_layout_with_comment_augmentation(
        &layout_lines,
        &semantic_owners,
        &comments.augmentation,
    )?;
    for gap in &mut layout.gaps {
        remap_optional_owner(&mut gap.before_owner_id, &tree_to_semantic)?;
        remap_optional_owner(&mut gap.after_owner_id, &tree_to_semantic)?;
    }
    for attachment in &mut layout.attachments {
        attachment.owner_id = semantic_owner_id(&attachment.owner_id, &tree_to_semantic)?;
    }
    let dispositions = source_line_dispositions_from_augmentations(
        source,
        &semantic_owners,
        &comments.augmentation,
        &layout,
    )?;
    Ok(RustSourceLineAnalysis { owners, comments, layout, dispositions })
}

fn semantic_owner_id(id: &str, mapping: &HashMap<String, String>) -> Result<String, String> {
    mapping
        .get(id)
        .cloned()
        .or_else(|| mapping.values().any(|value| value == id).then(|| id.to_string()))
        .ok_or_else(|| format!("line fact refers to unknown native Rust owner {id}"))
}

fn remap_optional_owner(
    id: &mut Option<String>,
    mapping: &HashMap<String, String>,
) -> Result<(), String> {
    if let Some(value) = id {
        *value = semantic_owner_id(value, mapping)?;
    }
    Ok(())
}

fn source_lines(source: &str) -> Vec<String> {
    let mut lines = source
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect::<Vec<_>>();
    if source.ends_with('\n') && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn normalize_rust_comment(text: &str) -> String {
    let text = text.trim();
    if let Some(body) = text.strip_prefix("///").or_else(|| text.strip_prefix("//!")) {
        body.trim_start().to_string()
    } else if let Some(body) = text.strip_prefix("//") {
        body.trim_start().to_string()
    } else if let Some(body) = text
        .strip_prefix("/**")
        .or_else(|| text.strip_prefix("/*!"))
        .or_else(|| text.strip_prefix("/*"))
    {
        let content = body.strip_suffix("*/").unwrap_or(body).trim();
        content.strip_prefix('*').unwrap_or(content).trim_start().to_string()
    } else {
        text.to_string()
    }
}

pub fn owners(parsed: &ParsedResult) -> Result<SourcePreservingOwnerDocument, String> {
    analysis(parsed).map(|analysis| analysis.document)
}
