//! Recursive merge of TypeScript sources: the shared walk read through
//! [`TYPESCRIPT_PROFILE`](crate::profile::TYPESCRIPT_PROFILE).

use ast_merge::merge_profile::build_merge_tree;
use ast_merge::recursive_merge::{FlooredMerge, MergeMode, MergeNode};
use tree_haver::service::ParsedResult;

use crate::TypeScriptDialect;
use crate::profile::TYPESCRIPT_PROFILE;

/// The merge tree of one TypeScript source text.
pub fn text_tree(dialect: TypeScriptDialect, source: &str) -> Result<MergeNode, String> {
    let parsed =
        tree_haver::parse_normalized_with_language_pack(&crate::parse_request(source, dialect));
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &TYPESCRIPT_PROFILE)
}

/// Three-way merge of TypeScript source texts, parsed here. See
/// [`ast_merge::merge_profile::merge_text`].
pub fn merge_text(
    base: &str,
    ours: &str,
    theirs: &str,
    dialect: TypeScriptDialect,
) -> ast_merge::ThreeWayMergeResult<String> {
    ast_merge::merge_profile::merge_text(&|source| text_tree(dialect, source), base, ours, theirs)
}

/// Merge `template` into `destination` without a base. See
/// [`ast_merge::merge_profile::merge_text_two_way`].
pub fn merge_text_two_way(
    template: &str,
    destination: &str,
    dialect: TypeScriptDialect,
) -> Result<String, String> {
    ast_merge::merge_profile::merge_text_two_way(
        &|source| text_tree(dialect, source),
        template,
        destination,
    )
}

/// Walk two or three parsed TypeScript sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&TYPESCRIPT_PROFILE, base, ours, theirs, mode, reparse)
}
