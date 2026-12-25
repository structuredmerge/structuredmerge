//! Structural two-way merge of Ruby source.
//!
//! A port of the Ruby [`prism-merge`][gem] gem's `SmartMerger`, which defines
//! the behavior. Every result is checked against merges recorded from the gem.
//! Where this port does not cover a construct yet, or the gem itself would lose
//! source, the merge fails with [`MergeError::Unsupported`] instead of
//! returning a result.
//!
//! [gem]: https://github.com/structuredmerge/structuredmerge-ruby/tree/main/gems/prism-merge

use std::fmt;

mod analysis;
mod emit;
mod emitted;
mod pragma;
mod runner;
mod signature;

/// Which side wins when both sides have the same statement.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Preference {
    Template,
    #[default]
    Destination,
}

/// Where statements only the template has are placed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TemplateOnlyPlacement {
    /// After the statement they follow in the template.
    #[default]
    AfterAnchor,
    /// Together at the end of the destination.
    DestinationTail,
}

/// How statements are recognized as the same statement.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Signatures {
    #[default]
    Structural,
    /// Also understands Gemfile and Rakefile calls: one `source`, one `gemspec`,
    /// and `gem "x"` matching `gem "x" if condition`.
    RubyDsl,
}

/// Defaults match the gem's `SmartMerger`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergeOptions {
    pub preference: Preference,
    pub add_template_only_nodes: bool,
    /// Drops statements only the destination has, keeping their comments.
    pub remove_template_missing_nodes: bool,
    /// Whether a top-level `require` only the template has may be added.
    pub merge_template_requires: bool,
    pub template_only_placement: TemplateOnlyPlacement,
    pub signatures: Signatures,
    /// The `token` in `# token:freeze`.
    pub freeze_token: String,
}

impl Default for MergeOptions {
    fn default() -> Self {
        Self {
            preference: Preference::default(),
            add_template_only_nodes: false,
            remove_template_missing_nodes: false,
            merge_template_requires: false,
            template_only_placement: TemplateOnlyPlacement::default(),
            signatures: Signatures::default(),
            freeze_token: "prism-merge".to_string(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MergeError {
    TemplateParse(Vec<String>),
    DestinationParse(Vec<String>),
    /// The merge would need something this crate does not do. `line` is relative
    /// to the innermost body being merged.
    Unsupported {
        construct: &'static str,
        line: usize,
    },
    /// The merged source is not valid Ruby.
    InvalidOutput(Vec<String>),
}

impl MergeError {
    pub(crate) fn unsupported(construct: &'static str, line: usize) -> Self {
        Self::Unsupported { construct, line }
    }
}

impl fmt::Display for MergeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TemplateParse(errors) => {
                write!(formatter, "template does not parse: {}", errors.join("; "))
            }
            Self::DestinationParse(errors) => {
                write!(formatter, "destination does not parse: {}", errors.join("; "))
            }
            Self::Unsupported { construct, line } => {
                write!(formatter, "cannot merge {construct} (line {line})")
            }
            Self::InvalidOutput(errors) => {
                write!(formatter, "merged source does not parse: {}", errors.join("; "))
            }
        }
    }
}

impl std::error::Error for MergeError {}

/// Merges `template` into `destination`.
///
/// # Errors
///
/// Fails when either side does not parse, when the merge needs a construct that
/// is not supported, or when the result would not be valid Ruby.
pub fn merge_ruby(
    template: &str,
    destination: &str,
    options: &MergeOptions,
) -> Result<String, MergeError> {
    let merged = runner::merge(template, destination, options, None, None)?.source();
    let errors: Vec<String> = ruby_prism::parse(merged.as_bytes())
        .errors()
        .map(|error| signature::text(error.message()))
        .collect();
    if errors.is_empty() { Ok(merged) } else { Err(MergeError::InvalidOutput(errors)) }
}
