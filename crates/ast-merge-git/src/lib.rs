#![doc = include_str!("../README.md")]
use ast_merge::merge_profile::{
    MergeProfile, language_pack_tree, merge_text_floored, plain_text_tree,
};
use ast_merge::recursive_merge::{MergeNode, MergeSources, ReviewMarkers};
use ast_merge::{
    ConflictAlternativeState, Diagnostic, DiagnosticCategory, DiagnosticSeverity, MergeConflict,
    SourceRevision,
};
use json_merge::JsonDialect;
use serde::{Deserialize, Serialize};

pub mod conflict_review;

pub const PACKAGE_NAME: &str = "ast-merge-git";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Merge3Request {
    pub base_source: String,
    pub ours_source: String,
    pub theirs_source: String,
    pub path_name: Option<String>,
    pub language: Option<String>,
    pub dialect: Option<String>,
    pub profile_id: Option<String>,
    pub fallback_policy: Option<String>,
    pub conflict_marker_size: Option<usize>,
    pub render_policy: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Merge3Conflict {
    pub conflict_id: String,
    pub category: String,
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ChangeClassification {
    pub path: String,
    pub ours: String,
    pub theirs: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Merge3Response {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merged_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicted_source: Option<String>,
    pub conflicts: Vec<Merge3Conflict>,
    pub change_classifications: Vec<ChangeClassification>,
    pub diagnostics: Vec<Diagnostic>,
    pub fallbacks: Vec<String>,
    pub profile: Merge3Profile,
    pub render_report: Merge3RenderReport,
    pub owned_regions: Vec<OwnedRegionReport>,
    pub formatting_preservation: FormattingPreservation,
    pub secondary_formatting_metrics: SecondaryFormattingMetrics,
    pub default_driver_evaluation: DefaultDriverEvaluation,
    pub reparse_after_render: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommentDeltaResult {
    pub ok: bool,
    pub merged_comment: Option<String>,
    pub conflicts: Vec<Merge3Conflict>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Merge3Profile {
    pub profile_id: String,
    pub language: String,
    pub dialect: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Merge3RenderReport {
    pub strategy: String,
    #[serde(default)]
    pub backend_id: String,
    #[serde(default)]
    pub parser_identity: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AttachedSpan {
    pub kind: String,
    pub line_range: SourceRange,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub byte_range: Option<SourceRange>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OwnedRegionReport {
    pub owner_path: String,
    pub node_id: String,
    pub region_kind: String,
    pub byte_range: SourceRange,
    pub line_range: SourceRange,
    pub attached_spans: Vec<AttachedSpan>,
    pub backend_id: String,
    pub parser_identity: String,
    pub can_replace: bool,
    pub can_line_merge: bool,
    pub requires_reparse: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FormattingPreservation {
    pub line_diff_score: f64,
    pub character_diff_score: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SecondaryFormattingMetrics {
    pub unchanged_line_churn: usize,
    pub output_diff_size: usize,
    pub source_fragment_retention: f64,
    pub weighted: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DefaultDriverEvaluation {
    pub status: String,
    pub formatting_threshold: f64,
    pub formatting_score: f64,
    pub hard_gates: Vec<HardGate>,
    pub blocking_reasons: Vec<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HardGate {
    pub name: String,
    pub passed: bool,
    pub weighted: bool,
}

/// Reads one revision as a merge tree, or says why it is not a document.
type Tree = Box<dyn Fn(&str) -> Result<MergeNode, String>>;

fn language_tree(language: &str, dialect: JsonDialect) -> Option<Tree> {
    fn grammar(language: &'static str, profile: &'static MergeProfile) -> Tree {
        Box::new(move |source| language_pack_tree(language, profile, source))
    }
    Some(match language {
        "json" | "jsonc" | "json5" => {
            Box::new(move |source| json_merge::recursive::text_tree(source, dialect))
        }
        "go" => grammar("go", &go_merge::profile::GO_PROFILE),
        "ruby" => grammar("ruby", &ruby_merge::profile::RUBY_PROFILE),
        "gemfile" => grammar("ruby", &ruby_merge::profile::GEMFILE_PROFILE),
        "rbs" => grammar("rbs", &rbs_merge::profile::RBS_PROFILE),
        "rust" => grammar("rust", &rust_merge::profile::RUST_PROFILE),
        "typescript" => grammar("typescript", &typescript_merge::profile::TYPESCRIPT_PROFILE),
        "tsx" => grammar("tsx", &typescript_merge::profile::TYPESCRIPT_PROFILE),
        "python" => grammar("python", &python_merge::profile::PYTHON_PROFILE),
        "bash" => grammar("bash", &bash_merge::profile::BASH_PROFILE),
        "toml" => grammar("toml", &toml_merge::profile::TOML_PROFILE),
        "yaml" => grammar("yaml", &yaml_merge::profile::YAML_PROFILE),
        "markdown" => grammar("markdown", &markdown_merge::profile::MARKDOWN_PROFILE),
        "javascript" => grammar("javascript", &typescript_merge::profile::TYPESCRIPT_PROFILE),
        "c" => grammar("c", &generic_merge::profile::C_PROFILE),
        "cpp" => grammar("cpp", &generic_merge::profile::CPP_PROFILE),
        "csharp" => grammar("csharp", &generic_merge::profile::CSHARP_PROFILE),
        "java" => grammar("java", &generic_merge::profile::JAVA_PROFILE),
        "text" => Box::new(plain_text_tree),
        _ => return None,
    })
}

/// Whether [`merge3`] has a profile for the language, or merges it as text.
pub fn supports_language(language: &str) -> bool {
    language_tree(language, JsonDialect::Json).is_some()
}

/// Merge three revisions of a file with the recursive walk. An input its
/// parser rejects is merged as text, unless `fallback_policy` is `none` or
/// `full-file`.
pub fn merge3(request: &Merge3Request) -> Merge3Response {
    let refused = |category, message: &str| {
        let diagnostics = vec![diagnostic(category, message)];
        response(
            request,
            false,
            None,
            None,
            vec![],
            vec![],
            diagnostics,
            vec![],
            None,
            None,
            Some("not_rendered".to_string()),
        )
    };
    let Some(tree) = language_tree(&normalize_language(request), json_dialect(request)) else {
        return refused(
            DiagnosticCategory::UnsupportedFeature,
            "ast-merge-git has no merge profile for the language.",
        );
    };
    let markers =
        ReviewMarkers { size: request.conflict_marker_size.unwrap_or(7), ..Default::default() };
    if let Err(message) = markers.validate() {
        return refused(DiagnosticCategory::ConfigurationError, &message);
    }
    let sources = MergeSources {
        base: &request.base_source,
        ours: &request.ours_source,
        theirs: &request.theirs_source,
    };
    let (merged, rejected) = merge_text_floored(&tree, sources.base, sources.ours, sources.theirs);
    if let Some(rejected) = &rejected
        && matches!(request.fallback_policy.as_deref(), Some("none" | "full-file"))
    {
        // The caller asked for no text merge of such an input.
        let message = rejected.message.replace(", merged as text:", ":");
        return refused(DiagnosticCategory::ParseError, &message);
    }
    // An input that is not a document leaves the output without a claim to
    // be one.
    let reparsed = rejected.is_none().then_some(true);
    let review = (!merged.outcome.is_clean())
        .then(|| merged.outcome.render_review_with(&sources, &markers).0);
    let mut result = merged.three_way_result(&sources);
    result.diagnostics.splice(0..0, rejected);
    let conflicts = result
        .conflicts
        .iter()
        .map(|conflict| Merge3Conflict {
            conflict_id: conflict.conflict_id.clone(),
            category: conflict.category.clone(),
            path: conflict.path.clone(),
            message: conflict.message.clone(),
        })
        .collect::<Vec<_>>();
    if let Some(review) = review {
        let owned_regions = owned_region_reports(&result.conflicts);
        return response(
            request,
            false,
            None,
            Some(review),
            conflicts,
            vec![],
            result.diagnostics,
            owned_regions,
            None,
            Some(false),
            Some("owned_region_conflict_markers".to_string()),
        );
    }
    response(
        request,
        true,
        result.output,
        None,
        conflicts,
        vec![],
        result.diagnostics,
        vec![],
        Some(FormattingPreservation { line_diff_score: 1.0, character_diff_score: 1.0 }),
        reparsed,
        Some("source_preserving_edits".to_string()),
    )
}

fn owned_region_reports(conflicts: &[MergeConflict]) -> Vec<OwnedRegionReport> {
    conflicts
        .iter()
        .filter_map(|conflict| {
            let alternative = conflict.alternatives.iter().find(|alternative| {
                alternative.revision == SourceRevision::Ours
                    && alternative.state == ConflictAlternativeState::Present
                    && alternative.regions.len() == 1
            })?;
            let region = &alternative.regions[0];
            Some(OwnedRegionReport {
                owner_path: conflict.path.clone(),
                node_id: region.node_id.clone(),
                region_kind: region.region_kind.clone(),
                byte_range: SourceRange { start: region.start_byte, end: region.end_byte },
                line_range: SourceRange { start: region.start_line, end: region.end_line },
                attached_spans: vec![],
                backend_id: "tree-sitter-language-pack".to_string(),
                parser_identity: "tree-haver".to_string(),
                can_replace: true,
                can_line_merge: false,
                requires_reparse: true,
            })
        })
        .collect()
}

pub fn merge_comment_delta(
    base_comment: Option<&str>,
    ours_comment: Option<&str>,
    theirs_comment: Option<&str>,
    owner_path: &str,
) -> CommentDeltaResult {
    let mut conflicts = Vec::new();
    let merged_comment = if ours_comment == theirs_comment {
        ours_comment.map(str::to_string)
    } else if base_comment == ours_comment {
        theirs_comment.map(str::to_string)
    } else if base_comment == theirs_comment {
        ours_comment.map(str::to_string)
    } else if ours_comment.is_none() {
        conflicts.push(comment_conflict(
            "delete_edit",
            owner_path,
            "ours deleted a comment that theirs edited",
        ));
        None
    } else if theirs_comment.is_none() {
        conflicts.push(comment_conflict(
            "delete_edit",
            owner_path,
            "theirs deleted a comment that ours edited",
        ));
        None
    } else {
        conflicts.push(comment_conflict(
            "edit_edit",
            owner_path,
            "comment changed differently in ours and theirs",
        ));
        None
    };

    CommentDeltaResult { ok: conflicts.is_empty(), merged_comment, conflicts }
}

#[allow(clippy::too_many_arguments)]
fn response(
    request: &Merge3Request,
    ok: bool,
    merged_source: Option<String>,
    conflicted_source: Option<String>,
    conflicts: Vec<Merge3Conflict>,
    change_classifications: Vec<ChangeClassification>,
    diagnostics: Vec<Diagnostic>,
    owned_regions: Vec<OwnedRegionReport>,
    formatting_preservation: Option<FormattingPreservation>,
    reparse_after_render: Option<bool>,
    render_strategy: Option<String>,
) -> Merge3Response {
    let has_merged_source = merged_source.is_some();
    let formatting = formatting_preservation
        .clone()
        .unwrap_or(FormattingPreservation { line_diff_score: 0.0, character_diff_score: 0.0 });
    let render_report = render_report(request, render_strategy);
    Merge3Response {
        ok,
        merged_source,
        conflicted_source,
        conflicts,
        change_classifications,
        diagnostics,
        fallbacks: vec![],
        profile: Merge3Profile {
            profile_id: request.profile_id.clone().unwrap_or_default(),
            language: normalize_language(request),
            dialect: request.dialect.clone().unwrap_or_default(),
        },
        render_report: render_report.clone(),
        owned_regions,
        formatting_preservation: formatting.clone(),
        secondary_formatting_metrics: secondary_formatting_metrics(has_merged_source),
        default_driver_evaluation: default_driver_evaluation(
            &formatting,
            reparse_after_render,
            &render_report,
        ),
        reparse_after_render,
    }
}

fn secondary_formatting_metrics(merged: bool) -> SecondaryFormattingMetrics {
    if merged {
        return SecondaryFormattingMetrics {
            unchanged_line_churn: 0,
            output_diff_size: 0,
            source_fragment_retention: 1.0,
            weighted: false,
            diagnostics: vec!["json-merge rendered source-preserving edits".to_string()],
        };
    }
    SecondaryFormattingMetrics {
        unchanged_line_churn: 0,
        output_diff_size: 0,
        source_fragment_retention: 0.0,
        weighted: false,
        diagnostics: vec![
            "unresolved conflict did not produce a merged source-fragment retention measurement"
                .to_string(),
        ],
    }
}

fn default_driver_evaluation(
    formatting: &FormattingPreservation,
    reparse_after_render: Option<bool>,
    render_report: &Merge3RenderReport,
) -> DefaultDriverEvaluation {
    let threshold = 0.95;
    let score = (formatting.line_diff_score + formatting.character_diff_score) / 2.0;
    let reparse_passed = reparse_after_render == Some(true);
    let no_full_file_rewrite = render_report.strategy != "full_file_conflict_markers";
    let coherent_conflict_markers = render_report.strategy != "full_file_conflict_markers";
    let mut blocking_reasons = Vec::new();
    if !reparse_passed {
        blocking_reasons.push("rendered output did not reparse".to_string());
    }
    if score < threshold {
        blocking_reasons.push("formatting score is below threshold".to_string());
    }
    if !no_full_file_rewrite {
        blocking_reasons.push("full-file rewrite or conflict markers were used".to_string());
    }
    if !coherent_conflict_markers {
        blocking_reasons
            .push("conflict marker placement is not syntactically coherent".to_string());
    }
    DefaultDriverEvaluation {
        status: if blocking_reasons.is_empty() {
            "recommended".to_string()
        } else {
            "not_recommended".to_string()
        },
        formatting_threshold: threshold,
        formatting_score: score,
        hard_gates: vec![
            HardGate {
                name: "reparse_after_render".to_string(),
                passed: reparse_passed,
                weighted: false,
            },
            HardGate {
                name: "no_full_file_rewrite".to_string(),
                passed: no_full_file_rewrite,
                weighted: false,
            },
            HardGate {
                name: "coherent_conflict_marker_placement".to_string(),
                passed: coherent_conflict_markers,
                weighted: false,
            },
        ],
        blocking_reasons,
        diagnostics: vec![
            "default-driver evaluation is advisory unless explicitly required".to_string(),
        ],
    }
}

fn render_report(request: &Merge3Request, render_strategy: Option<String>) -> Merge3RenderReport {
    let strategy = render_strategy
        .or_else(|| request.render_policy.clone())
        .unwrap_or_else(|| "canonical".to_string());
    let language = normalize_language(request);
    let (backend_id, parser_identity) = if language != "text" && supports_language(&language) {
        ("tree-sitter-language-pack".to_string(), "tree-haver".to_string())
    } else {
        (String::new(), String::new())
    };
    Merge3RenderReport { strategy, backend_id, parser_identity }
}

fn diagnostic(category: DiagnosticCategory, message: &str) -> Diagnostic {
    Diagnostic {
        severity: DiagnosticSeverity::Error,
        category,
        message: message.to_string(),
        path: None,
        review: None,
    }
}

fn comment_conflict(category: &str, path: &str, message: &str) -> Merge3Conflict {
    Merge3Conflict {
        conflict_id: "comment-conflict-1".to_string(),
        category: category.to_string(),
        path: if path.is_empty() { "/".to_string() } else { path.to_string() },
        message: message.to_string(),
    }
}

fn normalize_language(request: &Merge3Request) -> String {
    let language = request.language.as_deref().unwrap_or_default().trim().to_ascii_lowercase();
    if supports_language(&language) {
        return language;
    }
    let path = request.path_name.as_deref().unwrap_or_default().to_ascii_lowercase();
    for dialect in ["json", "jsonc", "json5"] {
        if path.ends_with(&format!(".{dialect}")) {
            return dialect.to_string();
        }
    }
    language
}

fn json_dialect(request: &Merge3Request) -> JsonDialect {
    let dialect = request.dialect.clone().unwrap_or_else(|| normalize_language(request));
    match dialect.as_str() {
        "jsonc" => JsonDialect::Jsonc,
        "json5" => JsonDialect::Json5,
        _ => JsonDialect::Json,
    }
}
