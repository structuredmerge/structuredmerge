//! Recursive merge of Rust sources: the shared walk read through
//! [`RUST_PROFILE`](crate::profile::RUST_PROFILE).

use ast_merge::merge_profile::{build_merge_tree, parsed_merge_tree};
use ast_merge::recursive_merge::{FlooredMerge, MergeMode, MergeNode};
use tree_haver::service::ParsedResult;

use crate::RustBackend;
use crate::profile::RUST_PROFILE;

/// The merge tree of a Rust source text, parsed by `backend`.
pub fn text_tree(backend: RustBackend, source: &str) -> Result<MergeNode, String> {
    if backend == RustBackend::Native {
        let parsed = crate::parse_rust_with_syn_provider(source)?;
        if !parsed.document.output().ok {
            return Err("native Rust parser rejected the source".into());
        }
        return parsed_merge_tree(&parsed, &RUST_PROFILE);
    }
    let parsed = tree_haver::parse_normalized_with_language_pack(&crate::parse_request(source));
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &RUST_PROFILE)
}

/// Three-way merge of Rust source texts, parsed here. See
/// [`ast_merge::merge_profile::merge_text`].
pub fn merge_text(
    base: &str,
    ours: &str,
    theirs: &str,
    backend: RustBackend,
) -> ast_merge::ThreeWayMergeResult<String> {
    ast_merge::merge_profile::merge_text(&|source| text_tree(backend, source), base, ours, theirs)
}

/// Merge `template` into `destination` without a base. See
/// [`ast_merge::merge_profile::merge_text_two_way`].
pub fn merge_text_two_way(
    template: &str,
    destination: &str,
    backend: RustBackend,
) -> Result<String, String> {
    ast_merge::merge_profile::merge_text_two_way(
        &|source| text_tree(backend, source),
        template,
        destination,
    )
}

/// Walk two or three parsed Rust sources. See
/// [`ast_merge::merge_profile::merge_parsed`].
pub fn merge(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed(
        &crate::profile::RUST_PROFILE,
        base,
        ours,
        theirs,
        mode,
        reparse,
    )
}
