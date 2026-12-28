//! Recursive merge of RBS sources: the shared walk read through
//! [`RBS_PROFILE`](crate::profile::RBS_PROFILE).

use ast_merge::recursive_merge::{FlooredMerge, MergeMode};
use tree_haver::service::ParsedResult;

use crate::profile::RBS_PROFILE;

/// Reject parses that `tree-sitter-rbs` accepted in inline mode instead of
/// document mode (such as `class Broken\n` missing `end`).
pub fn validate_input(parsed: &ParsedResult) -> Result<(), String> {
    let output = parsed.document.output();
    if !output.ok {
        return Ok(());
    }
    let Some(root_id) = output.root_id.as_deref() else {
        return Ok(());
    };
    for child in output.nodes.iter().filter(|node| node.parent_id.as_deref() == Some(root_id)) {
        if !matches!(child.kind.as_str(), "comment" | "decl" | "use_directive")
            && !child.kind.ends_with("_decl")
        {
            return Err(format!(
                "RBS merge requires document syntax; unsupported top-level {} node",
                child.kind
            ));
        }
    }
    Ok(())
}

/// Walk two or three parsed RBS sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    let validated_reparse =
        |text: &str| reparse(text).filter(|parsed| validate_input(parsed).is_ok());
    ast_merge::merge_profile::merge_parsed(
        &RBS_PROFILE,
        base,
        ours,
        theirs,
        mode,
        &validated_reparse,
    )
}
