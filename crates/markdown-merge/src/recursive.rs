//! Recursive merge of Markdown sources: the shared walk read through
//! [`MARKDOWN_PROFILE`](crate::profile::MARKDOWN_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::MARKDOWN_PROFILE;

/// Walk two or three parsed Markdown sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&MARKDOWN_PROFILE, base, ours, theirs, mode, reparse)
}
