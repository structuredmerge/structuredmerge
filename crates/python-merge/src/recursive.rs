//! Recursive merge of Python sources: the shared walk read through
//! [`PYTHON_PROFILE`](crate::profile::PYTHON_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::PYTHON_PROFILE;

/// Walk two or three parsed Python sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&PYTHON_PROFILE, base, ours, theirs, mode, reparse)
}
