//! Recursive merge of Bash sources: the shared walk read through
//! [`BASH_PROFILE`](crate::profile::BASH_PROFILE).

use ast_merge::merge_profile::build_merge_tree;
use ast_merge::recursive_merge::{FlooredMerge, MergeMode, MergeNode};
use tree_haver::service::ParsedResult;

use crate::profile::BASH_PROFILE;

fn text_tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&crate::parse_request(source));
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &BASH_PROFILE)
}

/// Three-way merge of Bash source texts, parsed here. See
/// [`ast_merge::merge_profile::merge_text`].
pub fn merge_text(base: &str, ours: &str, theirs: &str) -> ast_merge::ThreeWayMergeResult<String> {
    ast_merge::merge_profile::merge_text(&text_tree, base, ours, theirs)
}

/// Merge `template` into `destination` without a base. See
/// [`ast_merge::merge_profile::merge_text_two_way`].
pub fn merge_text_two_way(template: &str, destination: &str) -> Result<String, String> {
    ast_merge::merge_profile::merge_text_two_way(&text_tree, template, destination)
}

/// Walk two or three parsed Bash sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&BASH_PROFILE, base, ours, theirs, mode, reparse)
}
