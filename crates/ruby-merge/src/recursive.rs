//! Recursive merge of Ruby sources: the shared walk read through
//! [`RUBY_PROFILE`](crate::profile::RUBY_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::RUBY_PROFILE;

/// Walk two or three parsed Ruby sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(&RUBY_PROFILE, base, ours, theirs, mode, reparse)
}
