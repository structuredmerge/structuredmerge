//! Recursive merge of Go sources: the shared walk read through [`GO_PROFILE`].

use ast_merge::merge_profile::build_merge_tree;
use ast_merge::recursive_merge::{FlooredMerge, MergeMode, MergeNode};
use tree_haver::service::ParsedResult;

use crate::profile::GO_PROFILE;

/// The merge tree of one parsed Go source.
pub fn merge_tree(parsed: &ParsedResult) -> Result<MergeNode, String> {
    ast_merge::merge_profile::parsed_merge_tree(parsed, &GO_PROFILE)
}

/// The merge tree of one Go source text.
pub fn text_tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&crate::parse_request(source));
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &GO_PROFILE)
}

/// Three-way merge of Go source texts, parsed here. See
/// [`ast_merge::merge_profile::merge_text`].
pub fn merge_text(base: &str, ours: &str, theirs: &str) -> ast_merge::ThreeWayMergeResult<String> {
    ast_merge::merge_profile::merge_text(&text_tree, base, ours, theirs)
}

/// Merge `template` into `destination` without a base. See
/// [`ast_merge::merge_profile::merge_text_two_way`].
pub fn merge_text_two_way(template: &str, destination: &str) -> Result<String, String> {
    ast_merge::merge_profile::merge_text_two_way(&text_tree, template, destination)
}

/// Walk two or three parsed Go sources through [`GO_PROFILE`]. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    // A Go source file has one package clause. A text without it is not
    // one, whatever the parser made of it.
    for input in base.into_iter().chain([ours, theirs]) {
        if input.document.output().ok {
            crate::typed::validate_package_clause(input)?;
        }
    }
    ast_merge::merge_profile::merge_parsed(&GO_PROFILE, base, ours, theirs, mode, reparse)
}
