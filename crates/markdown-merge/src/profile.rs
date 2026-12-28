//! The Markdown merge profile: what a Markdown tree means to the recursive
//! walk.
//!
//! A document is its blocks in order. The grammar nests a section under the
//! section of the heading above it, so a section is a group too: its
//! heading, its blocks and its subsections, in order. A section is
//! identified by the text of its heading, and a link reference definition
//! by its label. Every other block (paragraph, list, table, code block,
//! quote) is identified by its text and merged as lines.
//!
//! Order carries meaning in prose, so the groups are ordered: two sides that
//! add different blocks at one place conflict there, and only there.

use ast_merge::merge_profile::{ChildGroupRule, KeyRule, KindRule, MergeProfile, ProfileNode};
use ast_merge::recursive_merge::{ChildOrder::Ordered, Claim, ClaimKind, MergeNode, MergeShape};

const BLOCKS: Option<ChildGroupRule> = Some(ChildGroupRule {
    level: "blocks",
    order: Ordered,
    separator: None,
    opening: &[],
    via: &[],
});

pub const MARKDOWN_PROFILE: MergeProfile = MergeProfile {
    inner_comment: None,
    names: None,
    member_layout: None,
    group_filter: None,
    trailing_member: None,
    continuations: &[],
    resolve: Some(resolve_references),
    pair_fields: None,
    rules: &[
        KindRule { kind: "document", key: KeyRule::Content, children: BLOCKS, rank: None },
        KindRule { kind: "section", key: KeyRule::With(section_key), children: BLOCKS, rank: None },
        KindRule {
            kind: "link_reference_definition",
            key: KeyRule::With(reference_key),
            children: None,
            rank: None,
        },
    ],
};

/// Link reference definitions are document-scoped in CommonMark: a label
/// already defined in the destination is not re-added from another section.
fn resolve_references(_source: &str, node: &mut MergeNode) -> Result<(), String> {
    if let Some(key) = &node.key
        && key.starts_with("ref:")
    {
        node.claims.push(Claim { name: key.clone(), kind: ClaimKind::Whole, content: None });
    }
    if let MergeShape::Group { children, .. } = &mut node.shape {
        for child in children {
            resolve_references(_source, child)?;
        }
    }
    Ok(())
}

/// `section:` and the text of the heading the section begins with. A section
/// with no heading (what comes before the first one) has no key.
fn section_key(node: &ProfileNode<'_>) -> Option<String> {
    // The grammar opens a section at an ATX heading only. A setext heading
    // is a block of the section it is written in.
    let heading = node.child_of_kind("atx_heading")?;
    let text = heading.field("heading_content").map_or("", |content| content.text());
    Some(format!("section:{}", text.trim().trim_end_matches('#').trim_end()))
}

fn reference_key(node: &ProfileNode<'_>) -> Option<String> {
    Some(format!("ref:{}", node.child_of_kind("link_label")?.text().to_lowercase()))
}
