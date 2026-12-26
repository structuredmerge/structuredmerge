//! Recursive merge of Go sources: the shared walk read through [`GO_PROFILE`].

use ast_merge::merge_profile::build_merge_tree;
use ast_merge::recursive_merge::{
    FlooredMerge, MergeMode, MergeNode, MergeSources, identities_kept, merge_with_floor,
};
use tree_haver::service::ParsedResult;

use crate::profile::GO_PROFILE;

/// The merge tree of one parsed Go source.
pub fn merge_tree(parsed: &ParsedResult) -> Result<MergeNode, String> {
    let source = source_text(parsed)?;
    let nodes = parsed.normalized_nodes()?;
    let root = parsed.document.output().root_id.as_deref().ok_or("Go parse omitted its root")?;
    build_merge_tree(source, &nodes, root, &GO_PROFILE)
}

fn source_text(parsed: &ParsedResult) -> Result<&str, String> {
    std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())
}

/// Walk two or three parsed Go sources and hold the result to the text
/// baseline. In a two-way merge `ours` is the destination, `theirs` the
/// template, and `base` is not read. `reparse` parses a merged text. A clean
/// result is accepted when Go parses it and it holds no keyed child that
/// neither side has.
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> ParsedResult,
) -> Result<FlooredMerge, String> {
    let sources = MergeSources {
        base: base.map(source_text).transpose()?.unwrap_or_default(),
        ours: source_text(ours)?,
        theirs: source_text(theirs)?,
    };
    let parsed = base.into_iter().chain([ours, theirs]).all(|input| input.document.output().ok);
    let trees = if parsed {
        Some((base.map(merge_tree).transpose()?, merge_tree(ours)?, merge_tree(theirs)?))
    } else {
        None
    };
    let accepted = |text: &str| {
        let output = reparse(text);
        if !output.document.output().ok {
            return false;
        }
        match (&trees, merge_tree(&output)) {
            (Some((_, ours, theirs)), Ok(output)) => identities_kept(&output, ours, theirs),
            (Some(_), Err(_)) => false,
            (None, _) => true,
        }
    };
    Ok(merge_with_floor(
        sources,
        trees.as_ref().map(|(base, ours, theirs)| (base.as_ref(), ours, theirs)),
        mode,
        &accepted,
    ))
}
