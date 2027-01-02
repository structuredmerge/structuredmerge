//! Recursive merge of C, C++, C# and Java sources: the shared walk read
//! through the profiles in [`crate::profile`].

use ast_merge::merge_profile::MergeProfile;
use ast_merge::recursive_merge::{FlooredMerge, MergeMode, MergeNode};
use tree_haver::service::ParsedResult;

use crate::profile::{
    C_PROFILE, CPP_PROFILE, CSHARP_PROFILE, DOTENV_PROFILE, GITIGNORE_PROFILE, JAVA_PROFILE,
    TEXT_PROFILE,
};

/// The profile of a language, or `None` when its files are merged as text.
pub fn profile(language: &str) -> Option<&'static MergeProfile> {
    match language {
        "c" => Some(&C_PROFILE),
        "cpp" => Some(&CPP_PROFILE),
        "csharp" => Some(&CSHARP_PROFILE),
        "java" => Some(&JAVA_PROFILE),
        _ => None,
    }
}

/// The merge tree of one source text. A language without a profile is one
/// text, once its grammar accepts it.
pub fn text_tree(language: &str, dialect: Option<&str>, source: &str) -> Result<MergeNode, String> {
    if let Some(profile) = profile(language) {
        return ast_merge::merge_profile::language_pack_tree(language, profile, source);
    }
    let parsed = tree_haver::parse_normalized_with_language_pack(&tree_haver::ParserRequest {
        source: source.to_owned(),
        language: language.to_owned(),
        dialect: Some(dialect.unwrap_or(language).to_owned()),
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    ast_merge::merge_profile::plain_text_tree(source)
}

macro_rules! walks {
    ($($name:ident: $profile:ident),* $(,)?) => {$(
        /// Walk two or three parsed sources. See
        /// [`ast_merge::merge_profile::merge_parsed`].
        pub fn $name(
            base: Option<&ParsedResult>,
            ours: &ParsedResult,
            theirs: &ParsedResult,
            mode: MergeMode,
            reparse: &dyn Fn(&str) -> Option<ParsedResult>,
        ) -> Result<FlooredMerge, String> {
            ast_merge::merge_profile::merge_parsed(&$profile, base, ours, theirs, mode, reparse)
        }
    )*};
}

/// Reject a `.env` file that defines the same variable more than once, so
/// merging cannot append a second definition that overrides the project's value.
pub fn validate_dotenv_input(parsed: &ParsedResult) -> Result<(), String> {
    let source = std::str::from_utf8(parsed.source.bytes())
        .map_err(|_| "dotenv source is not UTF-8".to_owned())?;
    let mut seen = std::collections::HashSet::new();
    for node in &parsed.document.output().nodes {
        if node.kind == "key" {
            let key = &source[node.span.range.start_byte..node.span.range.end_byte];
            if !seen.insert(key) {
                return Err(format!("duplicate dotenv key {key}"));
            }
        }
    }
    Ok(())
}

walks! {
    merge_c: C_PROFILE,
    merge_cpp: CPP_PROFILE,
    merge_csharp: CSHARP_PROFILE,
    merge_dotenv: DOTENV_PROFILE,
    merge_java: JAVA_PROFILE,
    merge_text: TEXT_PROFILE,
}

/// A line separator gitignore may write between two unterminated inputs.
pub const GITIGNORE_LINE_BREAK: &str = "\n";

pub fn merge_gitignore(
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    ast_merge::merge_profile::merge_parsed_with_line_break(
        &GITIGNORE_PROFILE,
        base,
        ours,
        theirs,
        mode,
        reparse,
        Some(GITIGNORE_LINE_BREAK),
    )
}
