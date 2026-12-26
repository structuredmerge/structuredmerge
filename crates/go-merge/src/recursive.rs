//! Recursive merge of Go sources: the shared walk read through [`GO_PROFILE`].

use ast_merge::merge_profile::build_merge_tree;
use ast_merge::recursive_merge::{
    FlooredMerge, MergeMode, MergeNode, MergeSources, identities_kept, merge_with_floor,
};
use tree_haver::service::ParsedResult;

use crate::profile::GO_PROFILE;

/// The merge tree of one parsed Go source.
pub fn merge_tree(parsed: &ParsedResult) -> Result<MergeNode, String> {
    ast_merge::merge_profile::parsed_merge_tree(parsed, &GO_PROFILE)
}

/// Three-way merge of Go source texts, parsed here. An input Go does not
/// parse is an error naming it; nothing is merged around it.
pub fn merge_text(base: &str, ours: &str, theirs: &str) -> ast_merge::ThreeWayMergeResult<String> {
    use tree_haver::parse_normalized_with_language_pack as parse;
    let tree = |source: &str| -> Result<MergeNode, String> {
        let parsed = parse(&crate::parse_request(source));
        if !parsed.ok {
            return Err(parsed.diagnostics.join("; "));
        }
        build_merge_tree(source, &parsed.nodes, &parsed.root_id, &GO_PROFILE)
    };
    let sources = MergeSources { base, ours, theirs };
    let mode = ast_merge::recursive_merge::MergeMode::ThreeWay;
    let mut trees = Vec::with_capacity(3);
    for (role, source) in [("base", base), ("ours", ours), ("theirs", theirs)] {
        match tree(source) {
            Ok(tree) => trees.push(tree),
            Err(message) => {
                // Text is the floor: an input the parser cannot read is
                // still merged, as lines, and the result says why.
                let mut result =
                    merge_with_floor(sources, None, mode, &|_| true).three_way_result(&sources);
                result.diagnostics.insert(
                    0,
                    ast_merge::Diagnostic {
                        severity: ast_merge::DiagnosticSeverity::Warning,
                        category: ast_merge::DiagnosticCategory::ParseError,
                        message: format!("{role} parse error, merged as text: {message}"),
                        path: None,
                        review: None,
                    },
                );
                return result;
            }
        }
    }
    let accepted =
        |text: &str| tree(text).is_ok_and(|output| identities_kept(&output, &trees[1], &trees[2]));
    merge_with_floor(sources, Some((Some(&trees[0]), &trees[1], &trees[2])), mode, &accepted)
        .three_way_result(&sources)
}

/// Merge `template` into `destination` without a base: the destination is
/// preferred and what only the template has is added. The output parses and
/// holds no keyed child that neither side has, or the texts are merged as
/// text.
pub fn merge_text_two_way(template: &str, destination: &str) -> Result<String, String> {
    let tree = |source: &str| -> Result<MergeNode, String> {
        let parsed = tree_haver::parse_normalized_with_language_pack(&crate::parse_request(source));
        if !parsed.ok {
            return Err(parsed.diagnostics.join("; "));
        }
        build_merge_tree(source, &parsed.nodes, &parsed.root_id, &GO_PROFILE)
    };
    let (ours, theirs) = (tree(destination)?, tree(template)?);
    let sources = MergeSources { base: "", ours: destination, theirs: template };
    let accepted =
        |text: &str| tree(text).is_ok_and(|output| identities_kept(&output, &ours, &theirs));
    let mode = MergeMode::TwoWay { prefer_template: false, add_template_only: true };
    let merged = merge_with_floor(sources, Some((None, &ours, &theirs)), mode, &accepted);
    merged.outcome.is_clean().then_some(merged.output).ok_or("two-way merge left a conflict".into())
}

/// Walk two or three parsed Go sources through [`GO_PROFILE`]. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    // A Go source file has one package clause. A text without it is not
    // one, whatever the parser made of it.
    for input in base.into_iter().chain([ours, theirs]) {
        if input.document.output().ok {
            crate::typed::validate_package_clause(input)?;
        }
    }
    ast_merge::merge_profile::merge_parsed(&GO_PROFILE, base, ours, theirs, mode, reparse)
}
