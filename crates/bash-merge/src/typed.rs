//! Existing Bash ownership/merge semantics over validated TreeHaver facts.
//! Parsing and output verification are supplied by the shared service caller.
use ast_merge::{
    LayoutAugmentation, LayoutOwner, NormalizedCommentEvidence, SourceLineDisposition,
    SourcePreservingMergeEvidence, SourcePreservingOwnerDocument, augment_layout,
    augment_normalized_comments_with_evidence_filter, source_line_dispositions_from_augmentations,
};
use std::collections::{HashMap, HashSet};
use tree_haver::service::ParsedResult;

pub fn owners(parsed: &ParsedResult) -> Result<SourcePreservingOwnerDocument, String> {
    analysis(parsed).map(|analysis| analysis.document)
}

pub fn analysis(
    parsed: &ParsedResult,
) -> Result<ast_merge::native_analysis::NativeOwnerAnalysis, String> {
    analysis_with_diagnostics(parsed).map_err(|error| error.message)
}

pub fn analysis_document_with_diagnostics(
    parsed: &ParsedResult,
) -> Result<SourcePreservingOwnerDocument, ast_merge::typed_merge::NativeAnalysisError> {
    analysis_with_diagnostics(parsed).map(|analysis| analysis.document)
}

pub fn analysis_with_diagnostics(
    parsed: &ParsedResult,
) -> Result<
    ast_merge::native_analysis::NativeOwnerAnalysis,
    ast_merge::typed_merge::NativeAnalysisError,
> {
    analysis_with_mode(parsed, true)
}

fn analysis_with_mode(
    parsed: &ParsedResult,
    reject_unsafe_source_ranges: bool,
) -> Result<
    ast_merge::native_analysis::NativeOwnerAnalysis,
    ast_merge::typed_merge::NativeAnalysisError,
> {
    if !parsed.backend.languages.iter().any(|language| language == "bash") {
        return Err(ast_merge::typed_merge::NativeAnalysisError::unsupported(
            "Bash analysis requires a Bash parser",
        ));
    }
    let nodes = parsed
        .normalized_nodes()
        .map_err(ast_merge::typed_merge::NativeAnalysisError::unsupported)?;
    let root = parsed.document.output().root_id.as_deref().ok_or_else(|| {
        ast_merge::typed_merge::NativeAnalysisError::unsupported("Bash parse omitted its root")
    })?;
    let source = std::str::from_utf8(parsed.source.bytes()).map_err(|error| {
        ast_merge::typed_merge::NativeAnalysisError::unsupported(error.to_string())
    })?;
    // Empty/comment-only documents are valid directional endpoints. Derive this
    // from the native root's children, never from textual source classification.
    let index = tree_haver::NormalizedTreeIndex::new(&nodes)
        .map_err(ast_merge::typed_merge::NativeAnalysisError::unsupported)?;
    let root_node =
        index.root(root).map_err(ast_merge::typed_merge::NativeAnalysisError::unsupported)?;
    let analysis = if index
        .children(root_node)
        .iter()
        .all(|node| node.role == tree_haver::NodeRole::Comment)
    {
        ast_merge::native_analysis::NativeOwnerAnalysis {
            document: SourcePreservingOwnerDocument { source: source.into(), owners: vec![] },
            owner_node_ids: Default::default(),
            attached_comment_node_ids: Default::default(),
        }
    } else {
        super::project_bash_analysis(source, root, &nodes, reject_unsafe_source_ranges).map_err(
            |error| match error {
                super::BashAnalysisError::Unsupported(message) => {
                    ast_merge::typed_merge::NativeAnalysisError::unsupported(message)
                }
                super::BashAnalysisError::UnsafeSourceRange(message) => {
                    ast_merge::typed_merge::NativeAnalysisError {
                        kind: ast_merge::typed_merge::NativeAnalysisFailureKind::UnsafeSourceRange,
                        message,
                    }
                }
            },
        )?
    };
    analysis.validate(parsed).map_err(ast_merge::typed_merge::NativeAnalysisError::unsupported)?;
    Ok(analysis)
}

/// Line-level Ruby-compatible ownership facts for one validated Bash parse.
#[derive(Clone, Debug, PartialEq)]
pub struct BashSourceLineAnalysis {
    pub owners: ast_merge::native_analysis::NativeOwnerAnalysis,
    pub comments: NormalizedCommentEvidence,
    pub layout: LayoutAugmentation,
    pub dispositions: Vec<SourceLineDisposition>,
    /// Provider-verified single-line owner kinds eligible for Ruby-compatible
    /// inline-comment promotion during removal/rehome planning.
    pub inline_promotion_owner_ids: HashSet<String>,
}

/// Compose the native Bash owner projection with TreeHaver comments and the
/// shared comment/layout augmenters before a merge chooses source regions.
pub fn source_line_analysis(parsed: &ParsedResult) -> Result<BashSourceLineAnalysis, String> {
    let owners = analysis_with_mode(parsed, false).map_err(|error| error.message)?;
    let source = std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())?;
    let nodes = parsed.normalized_nodes()?;
    let mut tree_to_semantic = HashMap::<String, String>::new();
    let mut inline_promotion_owner_ids = HashSet::new();
    let mut native_layout_owners = Vec::with_capacity(owners.document.owners.len());
    let mut semantic_layout_owners = Vec::with_capacity(owners.document.owners.len());
    for owner in &owners.document.owners {
        let node_ids = owners
            .owner_node_ids
            .get(&owner.id)
            .ok_or_else(|| format!("Bash owner {} has no native node references", owner.id))?;
        if node_ids.len() != 1 {
            return Err(format!("Bash owner {} does not map to exactly one native node", owner.id));
        }
        let node_id = &node_ids[0];
        let native_node = nodes
            .iter()
            .find(|node| node.id == *node_id)
            .ok_or_else(|| format!("Bash owner {} references a missing native node", owner.id))?;
        let ruby_inline_safe_kind = native_node.kind == "variable_assignment"
            || (native_node.kind == "command" && owner.id.starts_with("/test_harness_call:"));
        if owner.start_line == owner.end_line && ruby_inline_safe_kind {
            inline_promotion_owner_ids.insert(owner.id.clone());
        }
        if tree_to_semantic.insert(node_id.clone(), owner.id.clone()).is_some() {
            return Err(format!("native Bash node {node_id} maps to multiple owners"));
        }
        native_layout_owners.push(LayoutOwner {
            owner_id: node_id.clone(),
            start_line: owner.start_line,
            end_line: owner.end_line,
        });
        semantic_layout_owners.push(LayoutOwner {
            owner_id: owner.id.clone(),
            start_line: owner.start_line,
            end_line: owner.end_line,
        });
    }

    let first_line = source.lines().next().unwrap_or_default();
    let comments = augment_normalized_comments_with_evidence_filter(
        source,
        &native_layout_owners,
        &nodes,
        "hash_comment",
        ast_merge::CommentAttachmentPolicy::PrecedingOwner,
        |node| !(node.span.start_point.row == 0 && first_line.starts_with("#!")),
        normalize_bash_comment,
    )?;
    let mut comments = comments;
    remap_comment_owner_ids(&mut comments.augmentation, &tree_to_semantic)?;
    let lines = source_line_contents(source);
    let mut layout = augment_layout(&lines, &native_layout_owners)?;
    remap_layout_owner_ids(&mut layout, &tree_to_semantic)?;
    let dispositions = source_line_dispositions_from_augmentations(
        source,
        &semantic_layout_owners,
        &comments.augmentation,
        &layout,
    )?;

    Ok(BashSourceLineAnalysis {
        owners,
        comments,
        layout,
        dispositions,
        inline_promotion_owner_ids,
    })
}

fn normalize_bash_comment(text: &str) -> String {
    text.trim_start().strip_prefix('#').unwrap_or(text.trim_start()).trim_start().to_string()
}

fn source_line_contents(source: &str) -> Vec<String> {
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

fn remap_comment_owner_ids(
    comments: &mut ast_merge::CommentAugmentation,
    tree_to_semantic: &HashMap<String, String>,
) -> Result<(), String> {
    for attachment in &mut comments.attachments {
        attachment.owner_id =
            semantic_owner_id(&attachment.owner_id, tree_to_semantic)?.to_string();
    }
    for region in &mut comments.regions {
        if !region.owner_id.starts_with("document:") {
            region.owner_id = semantic_owner_id(&region.owner_id, tree_to_semantic)?.to_string();
        }
    }
    for gap in &mut comments.gaps {
        remap_optional_owner(&mut gap.before_owner_id, tree_to_semantic)?;
        remap_optional_owner(&mut gap.after_owner_id, tree_to_semantic)?;
    }
    Ok(())
}

fn remap_layout_owner_ids(
    layout: &mut LayoutAugmentation,
    tree_to_semantic: &HashMap<String, String>,
) -> Result<(), String> {
    for gap in &mut layout.gaps {
        remap_optional_owner(&mut gap.before_owner_id, tree_to_semantic)?;
        remap_optional_owner(&mut gap.after_owner_id, tree_to_semantic)?;
    }
    for attachment in &mut layout.attachments {
        attachment.owner_id =
            semantic_owner_id(&attachment.owner_id, tree_to_semantic)?.to_string();
    }
    Ok(())
}

fn remap_optional_owner(
    owner_id: &mut Option<String>,
    tree_to_semantic: &HashMap<String, String>,
) -> Result<(), String> {
    if let Some(owner_id_value) = owner_id {
        *owner_id_value = semantic_owner_id(owner_id_value, tree_to_semantic)?.to_string();
    }
    Ok(())
}

fn semantic_owner_id<'a>(
    tree_id: &str,
    tree_to_semantic: &'a HashMap<String, String>,
) -> Result<&'a str, String> {
    tree_to_semantic
        .get(tree_id)
        .map(String::as_str)
        .ok_or_else(|| format!("layout fact refers to unknown native Bash owner {tree_id}"))
}

#[derive(Clone, Debug)]
pub struct BashMergeExecution {
    pub evidence: SourcePreservingMergeEvidence,
    /// True only when the shared ordered physical-line plan produced the
    /// verified owner-merge output.
    pub ordered_line_render_applied: bool,
    /// Present only for a clean, freshly verified result. No input parse is
    /// relabeled as an output parse, including whole-source/no-op selections.
    pub output_parse: Option<ParsedResult>,
}
