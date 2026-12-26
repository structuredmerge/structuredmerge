//! Recursive merge of RBS sources: the shared walk read through
//! [`RBS_PROFILE`](crate::profile::RBS_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::RBS_PROFILE;

/// Walk two or three parsed RBS sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&RBS_PROFILE, base, ours, theirs, mode, reparse)
}
