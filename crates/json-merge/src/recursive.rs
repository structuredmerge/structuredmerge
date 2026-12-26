//! Recursive merge of JSON sources: the shared walk read through
//! [`JSON_PROFILE`](crate::profile::JSON_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::JSON_PROFILE;

/// Walk two or three parsed JSON sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&JSON_PROFILE, base, ours, theirs, mode, reparse)
}
