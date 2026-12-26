//! Recursive merge of YAML sources: the shared walk read through
//! [`YAML_PROFILE`](crate::profile::YAML_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::YAML_PROFILE;

/// Walk two or three parsed YAML sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&YAML_PROFILE, base, ours, theirs, mode, reparse)
}
