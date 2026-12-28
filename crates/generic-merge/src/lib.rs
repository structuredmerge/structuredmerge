#![doc = include_str!("../README.md")]
pub mod profile;
pub mod recursive;

use ast_merge::{
    CommentAttachmentPolicy, MergeResult, NamedOwnerProjectionPolicy, ParseResult,
    SourcePreservingOwnerDocument, ThreeWayMergeResult, normalized_parse_error_result,
    parse_error_result, project_named_top_level_owners,
};
use serde::Serialize;
use tree_haver::{ParserRequest, parse_normalized_with_language_pack};

pub const PACKAGE_NAME: &str = "generic-merge";
pub const PROVIDER_ID: &str = "rust.generic.tslp";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GenericProviderStatus {
    Experimental,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct GenericTslpCapability {
    pub provider_id: &'static str,
    pub package: &'static str,
    pub parser_boundary: &'static str,
    pub parser_backend: &'static str,
    pub status: GenericProviderStatus,
    pub language: String,
    pub dialect: String,
    pub operations: Vec<&'static str>,
    pub constraints: Vec<&'static str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenericOwner {
    pub path: String,
    pub source: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenericAnalysis {
    pub language: String,
    pub dialect: String,
    pub source: String,
    pub owners: Vec<GenericOwner>,
}

pub fn generic_tslp_capability(language: &str, dialect: Option<&str>) -> GenericTslpCapability {
    GenericTslpCapability {
        provider_id: PROVIDER_ID,
        package: PACKAGE_NAME,
        parser_boundary: "tree-haver",
        parser_backend: "tree-sitter-language-pack",
        status: GenericProviderStatus::Experimental,
        language: language.to_string(),
        dialect: dialect.unwrap_or(language).to_string(),
        operations: vec!["merge2", "merge3"],
        constraints: vec![
            "C, C++, C# and Java merge by structure; any other language merges as text",
            "a clean output reparses through the same TreeHaver provider",
            "an input the grammar rejects is merged as text with a warning",
        ],
    }
}

pub fn parse_generic_tslp(
    source: &str,
    language: &str,
    dialect: Option<&str>,
) -> ParseResult<GenericAnalysis> {
    let document = match parse_source_preserving_generic(source, language, dialect) {
        Ok(document) => document,
        Err(GenericParseFailure::Parser(diagnostics)) => {
            return normalized_parse_error_result(diagnostics);
        }
        Err(GenericParseFailure::Projection(message)) => return parse_error_result(message),
    };
    let owners = document
        .owners
        .iter()
        .map(|owner| GenericOwner {
            path: owner.path.clone(),
            source: source[owner.start_byte..owner.end_byte].to_string(),
        })
        .collect();
    ParseResult {
        ok: true,
        diagnostics: vec![],
        analysis: Some(GenericAnalysis {
            language: language.to_string(),
            dialect: dialect.unwrap_or(language).to_string(),
            source: source.to_string(),
            owners,
        }),
        policies: vec![],
    }
}

/// Three-way merge through the recursive walk. C, C++, C# and Java merge by
/// structure. No profile says what another language's nodes mean, so its file
/// is one text; the grammar decides which inputs and which output are
/// documents.
pub fn merge_generic_tslp_three_way(
    base_source: &str,
    ours_source: &str,
    theirs_source: &str,
    language: &str,
    dialect: Option<&str>,
) -> ThreeWayMergeResult<String> {
    let tree = |source: &str| recursive::text_tree(language, dialect, source);
    ast_merge::merge_profile::merge_text(&tree, base_source, ours_source, theirs_source)
}

/// Merge `template` into `destination` through the recursive walk: the
/// destination is preferred and what only the template has is added.
pub fn merge_generic_tslp(
    template: &str,
    destination: &str,
    language: &str,
    dialect: Option<&str>,
) -> MergeResult<String> {
    let tree = |source: &str| recursive::text_tree(language, dialect, source);
    ast_merge::merge_profile::merge_profile_two_way(&tree, template, destination)
}

enum GenericParseFailure {
    Parser(Vec<String>),
    Projection(String),
}

fn parse_source_preserving_generic(
    source: &str,
    language: &str,
    dialect: Option<&str>,
) -> Result<SourcePreservingOwnerDocument, GenericParseFailure> {
    let language = language.trim();
    if language.is_empty() {
        return Err(GenericParseFailure::Projection(
            "generic TreeHaver provider requires a language".to_string(),
        ));
    }
    let parsed = parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: language.to_string(),
        dialect: Some(dialect.unwrap_or(language).to_string()),
    });
    if !parsed.ok {
        return Err(GenericParseFailure::Parser(parsed.diagnostics));
    }
    if !parsed.source_fragments_available {
        return Err(GenericParseFailure::Projection(format!(
            "{language} parser did not retain source fragments"
        )));
    }

    project_named_top_level_owners(
        source,
        &parsed.root_id,
        &parsed.nodes,
        NamedOwnerProjectionPolicy {
            family: language,
            owner_kinds: &[],
            ignored_kinds: &[],
            wrapper_kinds: &[],
            prefix_node_kinds: &[],
            leading_container_kinds: &[],
            name_fields: &["name"],
            fallback_name_kinds: &[],
            accept_any_named_kind: true,
            comment_attachment_policy: CommentAttachmentPolicy::PrecedingOwner,
        },
    )
    .map_err(GenericParseFailure::Projection)
}

#[cfg(test)]
mod tests {
    use ast_merge::{DiagnosticCategory, ThreeWayMergeOutcome};

    use super::*;

    #[test]
    fn merges_independent_python_functions_with_exact_source_preservation() {
        let base = "# retained\ndef left():\n    return 1\n\ndef right():\n    return 1\n";
        let ours = "# retained\ndef left():\n    return 2\n\ndef right():\n    return 1\n";
        let theirs = "# retained\ndef left():\n    return 1\n\ndef right():\n    return 2\n";

        let parsed = parse_generic_tslp(base, "python", None);
        assert!(parsed.ok, "diagnostics: {:?}", parsed.diagnostics);
        assert_eq!(
            parsed
                .analysis
                .unwrap()
                .owners
                .iter()
                .map(|owner| owner.path.as_str())
                .collect::<Vec<_>>(),
            vec!["/function_definition:left", "/function_definition:right"]
        );

        let result = merge_generic_tslp_three_way(base, ours, theirs, "python", None);
        assert_eq!(result.outcome, ThreeWayMergeOutcome::Clean);
        assert_eq!(
            result.output.as_deref(),
            Some("# retained\ndef left():\n    return 2\n\ndef right():\n    return 2\n")
        );
    }

    #[test]
    fn merges_a_rename_beside_an_edit_and_analyzes_named_owners_only() {
        let assignment = parse_generic_tslp("answer = 42\n", "python", None);
        assert!(!assignment.ok);
        assert_eq!(assignment.diagnostics[0].category, DiagnosticCategory::ParseError);
        assert!(assignment.diagnostics[0].message.contains("no stable name"));

        let base = "def left():\n    return 1\n";
        let ours = "def left():\n    return 2\n";
        let theirs = "def renamed():\n    return 1\n";
        let renamed = merge_generic_tslp_three_way(base, ours, theirs, "python", None);
        assert_eq!(renamed.outcome, ThreeWayMergeOutcome::Clean);
        assert_eq!(renamed.output.as_deref(), Some("def renamed():\n    return 2\n"));
    }

    #[test]
    fn advertises_the_experimental_contract() {
        let capability = generic_tslp_capability("python", Some("python"));

        assert_eq!(capability.provider_id, "rust.generic.tslp");
        assert_eq!(capability.status, GenericProviderStatus::Experimental);
        assert_eq!(capability.operations, vec!["merge2", "merge3"]);
        assert_eq!(capability.constraints.len(), 3);
    }
}
