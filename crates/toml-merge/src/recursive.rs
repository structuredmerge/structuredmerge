//! Recursive merge of TOML sources: the shared walk read through
//! [`TOML_PROFILE`](crate::profile::TOML_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::TOML_PROFILE;

/// Validate that a parsed TOML document can participate in the walk.
pub fn validate_input(parsed: &ParsedResult) -> Result<(), String> {
    ast_merge::merge_profile::parsed_merge_tree(parsed, &TOML_PROFILE).map(|_| ())
}

/// Walk two or three parsed TOML sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&TOML_PROFILE, base, ours, theirs, mode, reparse)
}
