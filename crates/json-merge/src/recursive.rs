//! Recursive merge of JSON sources: the shared walk read through
//! [`JSON_PROFILE`](crate::profile::JSON_PROFILE).

use ast_merge::merge_profile::build_merge_tree;
use ast_merge::recursive_merge::{FlooredMerge, MergeMode, MergeNode};
use tree_haver::service::ParsedResult;

use crate::JsonDialect;
use crate::profile::JSON_PROFILE;

/// The merge tree of one JSON source text. A text that is not a document of
/// `dialect` has none.
pub fn text_tree(source: &str, dialect: JsonDialect) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&crate::json_parse_request(
        source, dialect,
    ));
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    match dialect {
        JsonDialect::Json if parsed.nodes.iter().any(|node| node.kind == "comment") => {
            return Err("Comments are not supported in strict JSON.".into());
        }
        JsonDialect::Jsonc => crate::source_preserving::validate_jsonc_nodes(&parsed.nodes)?,
        _ => {}
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &JSON_PROFILE)
}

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
