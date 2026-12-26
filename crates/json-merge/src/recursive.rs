//! Recursive merge of JSON sources: the shared walk read through
//! [`JSON_PROFILE`](crate::profile::JSON_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::JsonDialect;
use crate::profile::JSON_PROFILE;

/// Why `parsed` is not a document of `dialect` though its parser accepted
/// it, as a diagnostic code and message. The JSON grammar tolerates comments
/// and the JSON5 grammar reads JSONC.
pub fn refused(
    parsed: &ParsedResult,
    dialect: JsonDialect,
) -> Option<(&'static str, &'static str)> {
    match dialect {
        JsonDialect::Json => {
            parsed.document.output().nodes.iter().any(|node| node.kind == "comment").then_some((
                "json.strict_comment_rejected",
                "Comments are not supported in strict JSON.",
            ))
        }
        JsonDialect::Jsonc => parsed
            .normalized_nodes()
            .is_ok_and(|nodes| crate::source_preserving::validate_jsonc_nodes(&nodes).is_err())
            .then_some(("json.dialect_rejected", "JSONC does not accept JSON5-only syntax.")),
        JsonDialect::Json5 => None,
    }
}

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
