//! Merge profiles: how a family tells the recursive walk what its tree means.
//!
//! A profile is data. It names, per node kind of the TreeHaver normalized
//! tree, the identity of the node among its siblings and the child group the
//! walk descends into. [`build_merge_tree`] reads a normalized tree through a
//! profile and produces the [`MergeNode`] tree the walk runs on. A kind the
//! profile does not describe is text.

use std::collections::HashMap;
use std::ops::Range;

use tree_haver::{NodeRole, NormalizedTreeNode};

use crate::recursive_merge::{
    ChildOrder, FlooredMerge, LeadGap, MergeMode, MergeNode, MergeShape, MergeSources,
    identities_kept, merge_with_floor,
};
use tree_haver::service::ParsedResult;

/// What a key function may read: the node, its source text and its children.
pub struct ProfileNode<'a> {
    pub node: &'a NormalizedTreeNode,
    source: &'a str,
    nodes: &'a HashMap<&'a str, &'a NormalizedTreeNode>,
}

impl<'a> ProfileNode<'a> {
    pub fn text(&self) -> &'a str {
        &self.source[self.node.span.range.start_byte..self.node.span.range.end_byte]
    }

    pub fn children(&self) -> impl Iterator<Item = ProfileNode<'a>> + '_ {
        self.node.child_ids.iter().filter_map(|id| {
            let node = self.nodes.get(id.as_str())?;
            Some(ProfileNode { node, source: self.source, nodes: self.nodes })
        })
    }

    /// The child the grammar gives this field name.
    pub fn field(&self, name: &str) -> Option<ProfileNode<'a>> {
        self.children().find(|child| child.node.field_name.as_deref() == Some(name))
    }

    pub fn child_of_kind(&self, kind: &str) -> Option<ProfileNode<'a>> {
        self.children().find(|child| child.node.kind == kind)
    }
}

/// The identity of a node among its siblings.
#[derive(Clone, Copy)]
pub enum KeyRule {
    /// Identified by its text.
    Content,
    /// Every node of the kind shares this key; siblings pair by occurrence.
    Fixed(&'static str),
    /// `label:` followed by the text of a field.
    Field { label: &'static str, field: &'static str },
    /// Computed from the node. `None` falls back to content identity.
    With(fn(&ProfileNode<'_>) -> Option<String>),
}

/// The child group of a container kind.
#[derive(Clone, Copy)]
pub struct ChildGroupRule {
    /// The name decisions and conflicts report for the group.
    pub level: &'static str,
    pub order: ChildOrder,
    /// Steps from the node to the node whose children are the members. Each
    /// step names a field or a kind; a step starting with `?` may be absent.
    pub via: &'static [&'static str],
}

#[derive(Clone, Copy)]
pub struct KindRule {
    pub kind: &'static str,
    pub key: KeyRule,
    /// `None`: the node is text.
    pub children: Option<ChildGroupRule>,
    /// Where the kind belongs among its siblings: a lower rank comes before
    /// a higher one. `None` may sit anywhere. This is the group's order
    /// policy, for a language whose grammar fixes where kinds go.
    pub rank: Option<u8>,
}

#[derive(Clone, Copy)]
pub struct MergeProfile {
    pub rules: &'static [KindRule],
}

/// Read a normalized tree through `profile`.
pub fn build_merge_tree(
    source: &str,
    nodes: &[NormalizedTreeNode],
    root_id: &str,
    profile: &MergeProfile,
) -> Result<MergeNode, String> {
    let by_id = nodes.iter().map(|node| (node.id.as_str(), node)).collect::<HashMap<_, _>>();
    let root = by_id.get(root_id).ok_or("normalized tree has no root")?;
    let mut comments = nodes
        .iter()
        .filter(|node| node.role == NodeRole::Comment)
        .map(|node| node.span.range.start_byte..node.span.range.end_byte)
        .collect::<Vec<_>>();
    comments.sort_by_key(|range| range.start);
    let builder = Builder { source, nodes: &by_id, comments, profile };
    Ok(builder.node(root, 0..source.len()))
}

/// The merge tree of one parsed source, read through `profile`.
pub fn parsed_merge_tree(
    parsed: &ParsedResult,
    profile: &MergeProfile,
) -> Result<MergeNode, String> {
    let source = std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())?;
    let nodes = parsed.normalized_nodes()?;
    let root = parsed.document.output().root_id.as_deref().ok_or("the parse omitted its root")?;
    build_merge_tree(source, &nodes, root, profile)
}

/// Walk two or three parsed sources through `profile` and hold the result to
/// the text baseline. In a two-way merge `ours` is the destination, `theirs`
/// the template, and `base` is not read. `reparse` parses a merged text, or
/// gives `None` when it cannot. A clean result is accepted when it parses
/// and holds no keyed child that neither side has. An input that did not
/// parse has no structure: the texts are then merged as text.
pub fn merge_parsed(
    profile: &MergeProfile,
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String> {
    fn text(parsed: &ParsedResult) -> Result<&str, String> {
        std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())
    }
    let sources = MergeSources {
        base: match base {
            Some(base) => text(base)?,
            None => "",
        },
        ours: text(ours)?,
        theirs: text(theirs)?,
    };
    let parsed = base.into_iter().chain([ours, theirs]).all(|input| input.document.output().ok);
    let trees = if parsed {
        let tree = |parsed| parsed_merge_tree(parsed, profile);
        Some((base.map(tree).transpose()?, tree(ours)?, tree(theirs)?))
    } else {
        None
    };
    let accepted = |text: &str| {
        let Some(output) = reparse(text).filter(|output| output.document.output().ok) else {
            return false;
        };
        match (&trees, parsed_merge_tree(&output, profile)) {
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

struct Builder<'a> {
    source: &'a str,
    nodes: &'a HashMap<&'a str, &'a NormalizedTreeNode>,
    comments: Vec<Range<usize>>,
    profile: &'a MergeProfile,
}

impl<'a> Builder<'a> {
    fn view(&self, node: &'a NormalizedTreeNode) -> ProfileNode<'a> {
        ProfileNode { node, source: self.source, nodes: self.nodes }
    }

    /// The merge node for `node`, covering `range`: the node's own lines plus
    /// the blank and comment lines above it that travel with it.
    fn node(&self, node: &'a NormalizedTreeNode, range: Range<usize>) -> MergeNode {
        let rule = self.profile.rules.iter().find(|rule| rule.kind == node.kind);
        let view = self.view(node);
        let key = rule.and_then(|rule| match rule.key {
            KeyRule::Content => None,
            KeyRule::Fixed(key) => Some(key.to_string()),
            KeyRule::Field { label, field } => {
                view.field(field).map(|field| format!("{label}:{}", field.text()))
            }
            KeyRule::With(key) => key(&view),
        });
        let shape = rule
            .and_then(|rule| rule.children)
            .and_then(|group| self.group(&view, &range, &group))
            .unwrap_or(MergeShape::Text);
        MergeNode { range, key, rank: rule.and_then(|rule| rule.rank), lead: None, shape }
    }

    /// Partition `range` into the members of the group and the text between
    /// them. `None` when the members do not each occupy lines of their own:
    /// the node is then text.
    fn group(
        &self,
        view: &ProfileNode<'a>,
        range: &Range<usize>,
        group: &ChildGroupRule,
    ) -> Option<MergeShape> {
        let mut holder = ProfileNode { node: view.node, source: self.source, nodes: self.nodes };
        for step in group.via {
            let (name, optional) = match step.strip_prefix('?') {
                Some(name) => (name, true),
                None => (*step, false),
            };
            match holder.field(name).or_else(|| holder.child_of_kind(name)) {
                Some(next) => holder = next,
                None if optional => {}
                None => return None,
            }
        }
        let bytes = self.source.as_bytes();
        // Each member with the lines it owns: its own, and the blank and
        // comment lines directly above it.
        let mut members: Vec<(&'a NormalizedTreeNode, Range<usize>, usize)> = Vec::new();
        let mut cursor = range.start;
        for member in holder.children() {
            if !member.node.named || member.node.role == NodeRole::Comment {
                continue;
            }
            let span = &member.node.span.range;
            let line_start = bytes[..span.start_byte]
                .iter()
                .rposition(|byte| *byte == b'\n')
                .map_or(0, |at| at + 1);
            let line_end = bytes[span.end_byte..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |at| span.end_byte + at + 1);
            if line_start < cursor
                || line_end > range.end
                || !self.source[line_start..span.start_byte].trim().is_empty()
            {
                return None;
            }
            let mut start = line_start;
            while start > cursor {
                let previous = bytes[..start - 1]
                    .iter()
                    .rposition(|byte| *byte == b'\n')
                    .map_or(0, |at| at + 1);
                if previous < cursor || !self.is_trivia(previous..start) {
                    break;
                }
                start = previous;
            }
            members.push((member.node, start..line_end, line_start));
            cursor = line_end;
        }
        let mut children: Vec<MergeNode> = Vec::new();
        let mut after = range.start;
        for (node, owned, line_start) in members {
            if owned.start > after {
                children.push(MergeNode::text(after..owned.start));
            }
            // The blank lines at the top of what the member owns are a gap
            // of their own when the member is keyed.
            let mut gap_end = owned.start;
            while gap_end < line_start {
                let next = bytes[gap_end..line_start]
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map_or(line_start, |at| gap_end + at + 1);
                if !self.source[gap_end..next].trim().is_empty() {
                    break;
                }
                gap_end = next;
            }
            let mut child = self.node(node, gap_end..owned.end);
            if gap_end > owned.start {
                if child.key.is_some() {
                    child.lead = Some(LeadGap {
                        start: owned.start,
                        held_by_previous: gap_end < line_start
                            && owned.start == after
                            && children.last().is_some_and(|above| above.key.is_some()),
                    });
                } else {
                    child = self.node(node, owned.clone());
                }
            }
            after = owned.end;
            children.push(child);
        }
        if cursor < range.end {
            children.push(MergeNode::text(cursor..range.end));
        }
        Some(MergeShape::Group { level: group.level.to_string(), order: group.order, children })
    }

    /// A line that is blank or holds nothing but a comment.
    fn is_trivia(&self, line: Range<usize>) -> bool {
        let text = &self.source[line.clone()];
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return true;
        }
        let start = line.start + (text.len() - text.trim_start().len());
        let end = start + trimmed.len();
        self.comments.iter().any(|comment| comment.start <= start && comment.end >= end)
    }
}
