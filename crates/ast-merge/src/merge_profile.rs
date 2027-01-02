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
    ChildOrder, FlooredMerge, LeadGap, MergeMode, MergeNode, MergeShape, MergeSources, Tail,
    identities_kept, merge_with_floor, merge_with_floor_with_line_break,
};
use tree_haver::service::ParsedResult;

use crate::recursive_merge::HELD_KEY;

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

    /// A fact the parser reported of the node beyond its children: the name
    /// of a method a parser holds as a value, not as a child with a span.
    pub fn fact(&self, name: &str) -> Option<&'a str> {
        self.node.metadata.get(tree_haver::NATIVE_FACTS)?.get(name).map(String::as_str)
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
    /// A step starting with `>` hands over to the rule of the node it
    /// reaches: that node's kind decides the group, or that there is none.
    pub via: &'static [&'static str],
    /// The token between two members (`,` in JSON). It belongs to the group:
    /// a member is the same member with or without one after it, and the
    /// merged group has one between every two members.
    pub separator: Option<&'static str>,
    /// Kinds of children that belong to the opening syntax. Field names
    /// also match when the container itself holds the children, such as a
    /// Ruby superclass when the parser omitted an empty class body.
    pub opening: &'static [&'static str],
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

/// Decide whether the rule applies to this spelling of a container.
pub type GroupFilter = fn(&str, &ProfileNode<'_>) -> bool;

/// Check constraints the parser does not enforce and record what each node
/// defines for the whole document ([`crate::recursive_merge::Claim`]).
pub type TreeResolution = fn(&str, &mut MergeNode) -> Result<(), String>;

/// The stable key and starting byte of a container's final opaque member.
pub type TrailingMember = fn(&ProfileNode<'_>) -> Option<(&'static str, usize)>;

/// Apply contextual identities and placement rules to a container's members.
pub type MemberLayout = fn(&ProfileNode<'_>, &str, &mut [MergeNode]);

#[derive(Clone, Copy)]
pub struct MergeProfile {
    pub rules: &'static [KindRule],
    /// Whether a comment documents what contains it (`//!` in Rust). Such a
    /// comment is never part of the child below it.
    pub inner_comment: Option<fn(&str) -> bool>,
    /// The names a keyed node declares in the scope its siblings share (what
    /// an import binds). Two siblings with different keys cannot declare one
    /// name: a merge never adds the second.
    pub names: Option<fn(&ProfileNode<'_>) -> Vec<String>>,
    /// Refine members after their source ranges have been established and
    /// before the walk matches them. The callback receives the container and group level.
    pub member_layout: Option<MemberLayout>,
    pub group_filter: Option<GroupFilter>,
    /// A final, opaque member that starts at the reported byte offset.
    pub trailing_member: Option<TrailingMember>,
    /// Kinds emitted as siblings by a parser that continue the preceding member.
    pub continuations: &'static [&'static str],
    /// Resolve what the finished tree defines, or reject a tree that parses
    /// but breaks a condition of the profile.
    pub resolve: Option<TreeResolution>,
    /// The field names of a key and its value, for a parser that lists a
    /// mapping's keys and values as alternating children (Psych). The two
    /// are one member: keyed by the key's text, shaped by the value.
    pub pair_fields: Option<(&'static str, &'static str)>,
}

impl MergeProfile {
    /// Every separator a group of the profile declares: what a merge may
    /// write where it has none to copy.
    pub fn separators(&self) -> impl Iterator<Item = &'static str> {
        self.rules
            .iter()
            .filter_map(|rule| rule.children.as_ref().and_then(|group| group.separator))
    }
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
    // Where every node but the root begins and ends: a line none of them
    // touches is one the parser gave to no node.
    let inner = || nodes.iter().filter(|node| node.id != root_id).map(|node| &node.span.range);
    let mut starts = inner().map(|range| range.start_byte).collect::<Vec<_>>();
    let mut ends = inner().map(|range| range.end_byte).collect::<Vec<_>>();
    starts.sort_unstable();
    ends.sort_unstable();
    let builder = Builder { source, nodes: &by_id, comments, starts, ends, profile };
    let mut tree = builder.node(root, 0..source.len());
    if let Some(resolve) = profile.resolve {
        resolve(source, &mut tree)?;
    }
    Ok(tree)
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

/// A keyed member of a document group with source coordinates independent
/// of merge comment ownership and line coalescing.
#[derive(Debug)]
pub struct LineMember {
    pub key: String,
    pub body: Range<usize>,
    pub whole_line: Option<Range<usize>>,
}

/// Project a direct, line-oriented document group from a validated parse.
/// More complex layouts require their own verified edit geometry.
pub fn project_line_members(
    parsed: &ParsedResult,
    profile: &MergeProfile,
) -> Result<Vec<LineMember>, String> {
    let source = std::str::from_utf8(parsed.source.bytes()).map_err(|error| error.to_string())?;
    let nodes = parsed.normalized_nodes()?;
    let by_id = nodes.iter().map(|node| (node.id.as_str(), node)).collect::<HashMap<_, _>>();
    let root = parsed.document.output().root_id.as_deref().and_then(|id| by_id.get(id));
    let root = root.ok_or("normalized tree has no root")?;
    let rule = profile.rules.iter().find(|rule| rule.kind == root.kind);
    let group = rule.and_then(|rule| rule.children).ok_or("profile has no document group")?;
    if !group.via.is_empty()
        || group.separator.is_some()
        || profile.pair_fields.is_some()
        || profile.member_layout.is_some()
        || profile.group_filter.is_some()
        || profile.trailing_member.is_some()
        || profile.resolve.is_some()
        || !profile.continuations.is_empty()
    {
        return Err("profile group requires another edit boundary policy".into());
    }
    let view = ProfileNode { node: root, source, nodes: &by_id };
    let mut line_starts = vec![0];
    line_starts.extend(source.match_indices('\n').map(|(index, _)| index + 1));
    let mut members = Vec::new();
    for member in view.children().filter(|member| is_group_member(member, &view, &view, &group)) {
        let key =
            profile_key(profile.rules.iter().find(|rule| rule.kind == member.node.kind), &member)
                .ok_or("document group has a member without a profile key")?;
        let range = &member.node.span.range;
        let body = range.start_byte..range.end_byte;
        let line_index = line_starts.partition_point(|start| *start <= body.start) - 1;
        let mut line_start = line_starts[line_index];
        let line_end = line_starts.get(line_index + 1).copied().unwrap_or(source.len());
        if line_start == 0 && source.starts_with('\u{feff}') {
            line_start = '\u{feff}'.len_utf8();
        }
        let horizontal_space = |text: &str| text.bytes().all(|byte| matches!(byte, b' ' | b'\t'));
        let whole_line = (line_start <= body.start
            && !body.is_empty()
            && body.end <= line_end
            && !source[body.clone()].contains(['\r', '\n'])
            && horizontal_space(&source[line_start..body.start])
            && horizontal_space(
                source[body.end..line_end]
                    .strip_suffix("\r\n")
                    .or_else(|| source[body.end..line_end].strip_suffix(['\r', '\n']))
                    .unwrap_or(&source[body.end..line_end]),
            ))
        .then_some(line_start..line_end);
        members.push(LineMember { key, body, whole_line });
    }
    members.sort_by_key(|member| member.body.start);
    Ok(members)
}

fn profile_key(rule: Option<&KindRule>, view: &ProfileNode<'_>) -> Option<String> {
    rule.and_then(|rule| match rule.key {
        KeyRule::Content => None,
        KeyRule::Fixed(key) => Some(key.to_string()),
        KeyRule::Field { label, field } => {
            view.field(field).map(|field| format!("{label}:{}", field.text()))
        }
        KeyRule::With(key) => key(view),
    })
}

fn is_group_member(
    member: &ProfileNode<'_>,
    holder: &ProfileNode<'_>,
    owner: &ProfileNode<'_>,
    group: &ChildGroupRule,
) -> bool {
    member.node.named
        && member.node.role != NodeRole::Comment
        && !group.opening.contains(&member.node.kind.as_str())
        && !(holder.node.id == owner.node.id
            && member
                .node
                .field_name
                .as_deref()
                .is_some_and(|field| group.opening.contains(&field)))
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
    merge_parsed_with_line_break(profile, base, ours, theirs, mode, reparse, None)
}

/// Like `merge_parsed`, with an explicit line terminator the structured
/// walk may write if it cannot copy one from any input.
pub fn merge_parsed_with_line_break(
    profile: &MergeProfile,
    base: Option<&ParsedResult>,
    ours: &ParsedResult,
    theirs: &ParsedResult,
    mode: MergeMode,
    reparse: &dyn Fn(&str) -> Option<ParsedResult>,
    written_line_break: Option<&'static str>,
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
    Ok(merge_with_floor_with_line_break(
        sources,
        trees.as_ref().map(|(base, ours, theirs)| (base.as_ref(), ours, theirs)),
        mode,
        &accepted,
        written_line_break,
    ))
}

/// Three-way merge of source texts through the walk, parsed by `tree`. An
/// input the parser rejects does not stop the merge: text is the floor, so
/// the texts are merged as lines and the result says why.
pub fn merge_text(
    tree: &dyn Fn(&str) -> Result<MergeNode, String>,
    base: &str,
    ours: &str,
    theirs: &str,
) -> crate::ThreeWayMergeResult<String> {
    let (merged, rejected) = merge_text_floored(tree, base, ours, theirs);
    let mut result = merged.three_way_result(&MergeSources { base, ours, theirs });
    result.diagnostics.splice(0..0, rejected);
    result
}

/// [`merge_text`] before its result is projected, for a caller that renders
/// the conflict review itself. The diagnostic names the input that was
/// rejected, when one was.
pub fn merge_text_floored(
    tree: &dyn Fn(&str) -> Result<MergeNode, String>,
    base: &str,
    ours: &str,
    theirs: &str,
) -> (FlooredMerge, Option<crate::Diagnostic>) {
    let sources = MergeSources { base, ours, theirs };
    let mode = MergeMode::three_way();
    let mut trees = Vec::with_capacity(3);
    for (role, source) in [("base", base), ("ours", ours), ("theirs", theirs)] {
        match tree(source) {
            Ok(tree) => trees.push(tree),
            Err(message) => {
                let rejected = crate::Diagnostic {
                    severity: crate::DiagnosticSeverity::Warning,
                    category: crate::DiagnosticCategory::ParseError,
                    message: format!("{role} parse error, merged as text: {message}"),
                    path: None,
                    review: None,
                };
                return (merge_with_floor(sources, None, mode, &|_| true), Some(rejected));
            }
        }
    }
    let accepted =
        |text: &str| tree(text).is_ok_and(|output| identities_kept(&output, &trees[1], &trees[2]));
    let trees = Some((Some(&trees[0]), &trees[1], &trees[2]));
    (merge_with_floor(sources, trees, mode, &accepted), None)
}

/// Merge `template` into `destination` without a base, parsed by `tree`: the
/// destination is preferred and what only the template has is added. The
/// output parses and holds no keyed child that neither side has, or the texts
/// are merged as text.
pub fn merge_text_two_way(
    tree: &dyn Fn(&str) -> Result<MergeNode, String>,
    template: &str,
    destination: &str,
) -> Result<String, String> {
    let (ours, theirs) = (tree(destination)?, tree(template)?);
    merge_two_way_from_trees(tree, template, destination, &ours, &theirs)
}

/// The merge tree of a source text parsed by a language-pack grammar.
pub fn language_pack_tree(
    language: &str,
    profile: &MergeProfile,
    source: &str,
) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&tree_haver::ParserRequest {
        source: source.to_owned(),
        language: language.to_owned(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, profile)
}

/// The merge tree of a text no grammar describes: one text, merged as lines.
pub fn plain_text_tree(source: &str) -> Result<MergeNode, String> {
    Ok(MergeNode::text(0..source.len()))
}

/// Merge a template with a declared language-pack profile. Reparse output
/// with the same grammar and distinguish template and destination failures.
pub fn merge_language_pack_two_way(
    language: &str,
    profile: &MergeProfile,
    template: &str,
    destination: &str,
) -> crate::MergeResult<String> {
    let tree = |source: &str| language_pack_tree(language, profile, source);
    merge_profile_two_way(&tree, template, destination)
}

/// Run a profile's destination-preferred two-way merge and report which
/// input could not be parsed.
pub fn merge_profile_two_way(
    tree: &dyn Fn(&str) -> Result<MergeNode, String>,
    template: &str,
    destination: &str,
) -> crate::MergeResult<String> {
    use crate::{
        Diagnostic, DiagnosticCategory, DiagnosticSeverity, MergeResult,
        diagnostics::error_diagnostic,
    };

    let result = (|| {
        let theirs = tree(template)
            .map_err(|message| error_diagnostic(DiagnosticCategory::ParseError, message))?;
        let ours = tree(destination).map_err(|message| {
            error_diagnostic(DiagnosticCategory::DestinationParseError, message)
        })?;
        merge_two_way_from_trees_with_floor(tree, template, destination, &ours, &theirs)
            .map_err(|message| error_diagnostic(DiagnosticCategory::MergeConflict, message))
    })();
    match result {
        Ok((output, floor)) => {
            let diagnostics = floor
                .map(|reason| Diagnostic {
                    severity: DiagnosticSeverity::Warning,
                    category: DiagnosticCategory::FallbackApplied,
                    message: format!("structured merge fell back to line merge: {reason}"),
                    path: Some("/".to_string()),
                    review: None,
                })
                .into_iter()
                .collect();
            MergeResult { ok: true, output: Some(output), diagnostics, policies: vec![] }
        }
        Err(diagnostic) => {
            MergeResult { ok: false, output: None, diagnostics: vec![diagnostic], policies: vec![] }
        }
    }
}

fn merge_two_way_from_trees(
    tree: &dyn Fn(&str) -> Result<MergeNode, String>,
    template: &str,
    destination: &str,
    ours: &MergeNode,
    theirs: &MergeNode,
) -> Result<String, String> {
    merge_two_way_from_trees_with_floor(tree, template, destination, ours, theirs)
        .map(|(output, _)| output)
}

fn merge_two_way_from_trees_with_floor(
    tree: &dyn Fn(&str) -> Result<MergeNode, String>,
    template: &str,
    destination: &str,
    ours: &MergeNode,
    theirs: &MergeNode,
) -> Result<(String, Option<&'static str>), String> {
    let sources = MergeSources { base: "", ours: destination, theirs: template };
    let accepted =
        |text: &str| tree(text).is_ok_and(|output| identities_kept(&output, ours, theirs));
    let mode =
        MergeMode::TwoWay { prefer_template: false, add_template_only: true, add_items: true };
    let merged = merge_with_floor(sources, Some((None, ours, theirs)), mode, &accepted);
    if !merged.outcome.is_clean() {
        return Err("two-way merge left a conflict".into());
    }
    let mut retained = 0;
    for piece in &merged.outcome.pieces {
        if piece.revision == crate::SourceRevision::Ours
            && piece.written.is_none()
            && piece.range.start == retained
        {
            retained = piece.range.end;
        }
    }
    if retained != destination.len() {
        return Err("two-way merge did not retain every destination byte in order".into());
    }
    Ok((merged.output, merged.floor))
}

struct Builder<'a> {
    source: &'a str,
    nodes: &'a HashMap<&'a str, &'a NormalizedTreeNode>,
    comments: Vec<Range<usize>>,
    /// The start of every node but the root, sorted; and the end of each.
    starts: Vec<usize>,
    ends: Vec<usize>,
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
        let key = profile_key(rule, &view);
        let shape = rule
            .and_then(|rule| rule.children)
            .and_then(|group| self.group(&view, &range, &group))
            .unwrap_or(MergeShape::Text);
        let names = match (self.profile.names, &key) {
            (Some(names), Some(_)) => names(&view),
            _ => Vec::new(),
        };
        MergeNode {
            range,
            key,
            rank: rule.and_then(|rule| rule.rank),
            lead: None,
            names,
            parts: Vec::new(),
            claims: Vec::new(),
            heads_section: false,
            tail: None,
            shape,
        }
    }

    /// The merge node of a group's member: the node's own, keyed by its key's
    /// text when it is the value of a pair.
    fn member(
        &self,
        node: &'a NormalizedTreeNode,
        range: Range<usize>,
        pair_keys: &HashMap<&'a str, &'a str>,
    ) -> MergeNode {
        let mut child = self.node(node, range);
        if let Some(key) = pair_keys.get(node.id.as_str()) {
            child.key = Some(format!("key:{key}"));
        }
        child
    }

    /// Partition `range` into the members of the group and the text between
    /// them. Members that share a line are one text child: a line is never
    /// split between two children. `None` when the first member does not
    /// begin its line or a member runs past the group: the node is then
    /// text.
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
            if let Some(name) = name.strip_prefix('>') {
                match holder.field(name).or_else(|| holder.child_of_kind(name)) {
                    Some(next) => {
                        let rule =
                            self.profile.rules.iter().find(|rule| rule.kind == next.node.kind)?;
                        return self.group(&next, range, &rule.children?);
                    }
                    None if optional => continue,
                    None => return None,
                }
            }
            match holder.field(name).or_else(|| holder.child_of_kind(name)) {
                Some(next) => holder = next,
                None if optional => {}
                None => return None,
            }
        }
        if self.profile.group_filter.is_some_and(|accept| !accept(group.level, &holder)) {
            return None;
        }
        if let Some(separator) = group.separator
            && let Some(shape) = self.inline_group(&holder, range, group, separator)
        {
            return Some(shape);
        }
        let trailing = self
            .profile
            .trailing_member
            .and_then(|trailing| trailing(view))
            .filter(|(_, start)| range.contains(start) && self.source.is_char_boundary(*start));
        let body_end = trailing.map_or(range.end, |(_, start)| start);
        let bytes = self.source.as_bytes();
        // Each member with the lines it owns: its own, and the blank and
        // comment lines directly above it.
        // The last number is where the member's own text ends.
        let mut members: Vec<(Vec<&'a NormalizedTreeNode>, Range<usize>, usize, usize)> =
            Vec::new();
        let mut cursor = range.start;
        let mut leading_separator = false;
        // A key and the value after it are one member, spanning both.
        let mut pending_key: Option<ProfileNode<'a>> = None;
        let mut pair_keys: HashMap<&'a str, &'a str> = HashMap::new();
        for member in holder.children() {
            let field = member.node.field_name.as_deref();
            if member.node.span.range.start_byte >= body_end
                || !is_group_member(&member, &holder, view, group)
            {
                continue;
            }
            let mut start_byte = member.node.span.range.start_byte;
            if let Some((key_field, value_field)) = self.profile.pair_fields {
                if field == Some(key_field) {
                    pending_key = Some(member);
                    continue;
                }
                if field == Some(value_field)
                    && let Some(key) = pending_key.take()
                {
                    start_byte = key.node.span.range.start_byte;
                    pair_keys.insert(member.node.id.as_str(), key.text());
                }
            }
            // Space a parser leaves at the end of a span is not the node's:
            // some end a block where the next token begins.
            let mut end_byte = start_byte
                + self.source[start_byte..member.node.span.range.end_byte.max(start_byte)]
                    .trim_end()
                    .len();
            // Some grammars include a following full-line comment in the
            // preceding member's span (for example after a YAML block sequence).
            // Strip trailing full-line comments so they attach to the next member.
            loop {
                let trailing_comment = self.comments.iter().rev().find(|comment| {
                    comment.start > start_byte
                        && comment.end <= end_byte
                        && self.source[comment.end..end_byte].trim().is_empty()
                        && {
                            let comment_line_start = bytes[..comment.start]
                                .iter()
                                .rposition(|byte| *byte == b'\n')
                                .map_or(0, |at| at + 1);
                            self.source[comment_line_start..comment.start].trim().is_empty()
                        }
                });
                let Some(comment) = trailing_comment else { break };
                end_byte = start_byte + self.source[start_byte..comment.start].trim_end().len();
            }
            let span = &tree_haver::ByteRange { start_byte, end_byte };
            let mut line_start = bytes[..span.start_byte]
                .iter()
                .rposition(|byte| *byte == b'\n')
                .map_or(0, |at| at + 1);
            let mut line_end = bytes[span.end_byte..]
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |at| span.end_byte + at + 1);
            // A comment that begins on the member's last line is the
            // member's to its end, however many lines it runs.
            for comment in &self.comments {
                if comment.start >= span.end_byte
                    && comment.start < line_end
                    && comment.end > line_end
                {
                    line_end = bytes[comment.end..]
                        .iter()
                        .position(|byte| *byte == b'\n')
                        .map_or(bytes.len(), |at| comment.end + at + 1);
                }
            }
            if line_end > body_end {
                return None;
            }
            // The member begins on the line the member above ends on: the
            // two are one text child, through the end of this one.
            if let Some(above) = members.last_mut()
                && line_start < cursor
                && above.2 <= line_start
            {
                above.1.end = above.1.end.max(line_end);
                if self.profile.continuations.contains(&member.node.kind.as_str()) {
                    above.3 = span.end_byte;
                } else {
                    above.0.push(member.node);
                }
                cursor = above.1.end;
                continue;
            }
            // A separator at the start of this line belongs to the
            // previous member's tail.
            if line_start == cursor
                && let Some(separator) = group.separator
                && let Some(above) = members.last_mut()
                && above.0.len() == 1
                && self.separator_after(above.3, cursor, separator).is_empty()
            {
                let leading = self.separator_after(line_start, span.start_byte, separator);
                if !leading.is_empty()
                    && self.source[line_start..leading.start].trim().is_empty()
                    && self.source[leading.end..span.start_byte].trim().is_empty()
                {
                    above.1.end = leading.end;
                    line_start = leading.end;
                    cursor = leading.end;
                    leading_separator = true;
                }
            }
            // A byte order mark begins the file, not the member's line.
            // The dash of a YAML sequence item opens the line of the item's
            // first entry, and goes with that entry.
            let before = self.source[line_start..span.start_byte].trim_start_matches('\u{feff}');
            let dash = members.is_empty() && group.level == "entries" && before.trim() == "-";
            if line_start < cursor || !(before.trim().is_empty() || dash) {
                return None;
            }
            // What a member owns above its own lines: the comment lines
            // directly above it, then the blank lines above those. A comment
            // above that gap belongs to no member.
            let mut start = line_start;
            let mut in_gap = false;
            while start > cursor {
                let previous = bytes[..start - 1]
                    .iter()
                    .rposition(|byte| *byte == b'\n')
                    .map_or(0, |at| at + 1);
                if previous < cursor
                    || !self.is_trivia(previous..start)
                    || self
                        .profile
                        .inner_comment
                        .is_some_and(|inner| inner(self.source[previous..start].trim()))
                {
                    break;
                }
                let blank = self.source[previous..start].trim().is_empty();
                if in_gap && !blank {
                    break;
                }
                in_gap = blank;
                start = previous;
            }
            members.push((vec![member.node], start..line_end, line_start, end_byte));
            cursor = line_end;
        }
        let mut children: Vec<MergeNode> = Vec::new();
        let mut after = range.start;
        let mut first_member = None;
        // A group with no member is still one: the line that closes it is
        // apart from what opens it, so a member can be added between them.
        let closing = if members.is_empty() {
            holder
                .children()
                .last()
                .filter(|last| {
                    last.node.role == NodeRole::Delimiter
                        || (last.node.anonymous && last.node.kind == "end")
                })
                .map(|last| last.node.span.range.start_byte)
                .or_else(|| holder.fact("closing_delimiter_start")?.parse().ok())
                .filter(|start| (range.start..body_end).contains(start))
                .map(|start| {
                    bytes[..start].iter().rposition(|byte| *byte == b'\n').map_or(0, |at| at + 1)
                })
                .filter(|line| *line > range.start)
        } else {
            None
        };
        if let Some(line) = closing {
            children.extend(self.between(range.start..line));
            cursor = line;
        }
        for (nodes, owned, line_start, content_end) in members {
            // In a separated group a member ends where its text does: the
            // separator and the rest of the line are the group's.
            let tail = group.separator.map(|text| {
                let mut separator = self.separator_after(content_end, owned.end, text);
                if leading_separator && separator.is_empty() {
                    // Copy a leading separator after the member's final newline.
                    separator = owned.end..owned.end;
                } else if let Some(newline) = self.source[content_end..separator.start].rfind('\n')
                {
                    // The copied comma brings its indentation.
                    separator.start = content_end + newline + 1;
                }
                Tail { text, separator, end: owned.end }
            });
            let end = if tail.is_some() { content_end } else { owned.end };
            if owned.start > after {
                children.extend(self.between(after..owned.start));
            }
            first_member.get_or_insert(children.len());
            let node = nodes[0];
            if nodes.len() > 1 {
                // The line's text is one child. It still holds the
                // identities of the members on it.
                let mut child = MergeNode::text(owned.clone());
                child.names = nodes
                    .iter()
                    .filter_map(|node| self.member(node, owned.clone(), &pair_keys).key)
                    .map(|key| format!("{HELD_KEY}{key}"))
                    .collect();
                after = owned.end;
                children.push(child);
                continue;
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
            let mut child = self.member(node, gap_end..end, &pair_keys);
            if gap_end > owned.start {
                if child.key.is_some() {
                    child.lead = Some(LeadGap {
                        start: owned.start,
                        held_by_previous: gap_end < line_start
                            && owned.start == after
                            && children.last().is_some_and(|above| above.key.is_some()),
                    });
                } else {
                    child = self.member(node, owned.start..end, &pair_keys);
                }
            }
            child.tail = tail;
            after = owned.end;
            children.push(child);
        }
        if let (Some(layout), Some(first)) = (self.profile.member_layout, first_member) {
            layout(view, group.level, &mut children[first..]);
        }
        if cursor < body_end {
            children.extend(self.between(cursor..body_end));
        }
        if let Some((key, start)) = trailing {
            let mut member = MergeNode::text(start..range.end);
            member.key = Some(key.to_owned());
            member.rank = Some(u8::MAX);
            member.shape = MergeShape::Atom;
            children.push(member);
        }
        Some(MergeShape::Group {
            level: group.level.to_string(),
            order: group.order,
            inline: false,
            children,
        })
    }

    /// A separated group written on one line: its members are told apart by
    /// their separators, not by their lines. A member's tail runs to the
    /// member after it; the last one takes its separator and same-line
    /// comments before the closing delimiter. `None` for multiline groups.
    fn inline_group(
        &self,
        holder: &ProfileNode<'a>,
        range: &Range<usize>,
        group: &ChildGroupRule,
        separator: &'static str,
    ) -> Option<MergeShape> {
        let span = &holder.node.span.range;
        if span.start_byte < range.start
            || span.end_byte > range.end
            || self.source[span.start_byte..span.end_byte].contains('\n')
            || (self.profile.pair_fields.is_some() && group.level == "entries")
        {
            return None;
        }
        let members = holder
            .children()
            .filter(|member| member.node.named && member.node.role != NodeRole::Comment)
            .collect::<Vec<_>>();
        // Where the members end: at the delimiter that closes the group.
        let close = holder
            .children()
            .last()
            .filter(|last| last.node.role == NodeRole::Delimiter)
            .map(|last| last.node.span.range.start_byte)
            .or_else(|| holder.fact("closing_delimiter_start")?.parse().ok())
            .unwrap_or(span.end_byte);
        let mut children = Vec::new();
        let mut after = range.start;
        for (index, member) in members.iter().enumerate() {
            let start = member.node.span.range.start_byte;
            let end = start + self.source[start..member.node.span.range.end_byte].trim_end().len();
            let next = members.get(index + 1).map(|next| next.node.span.range.start_byte);
            if start < after || end > next.unwrap_or(close) {
                return None;
            }
            let found = self.separator_after(end, next.unwrap_or(close), separator);
            let tail = match next {
                // Two members with nothing between them are not separated.
                Some(_) if found.is_empty() => return None,
                Some(next) => Tail { separator: found, end: next, text: separator },
                None => {
                    let trailing_end = self
                        .comments
                        .iter()
                        .filter(|comment| comment.start >= end && comment.end <= close)
                        .map(|comment| comment.end)
                        .max()
                        .unwrap_or(found.end)
                        .max(found.end);
                    Tail { end: trailing_end, separator: found, text: separator }
                }
            };
            if start > after {
                children.push(MergeNode::text(after..start));
            }
            after = tail.end;
            let mut child = self.member(member.node, start..end, &HashMap::new());
            child.tail = Some(tail);
            children.push(child);
        }
        // With no member, what closes the group is apart from what opens it.
        if members.is_empty() && close > after && close < range.end {
            children.push(MergeNode::text(after..close));
            after = close;
        }
        if after < range.end {
            children.push(MergeNode::text(after..range.end));
        }
        Some(MergeShape::Group {
            level: group.level.to_string(),
            order: group.order,
            inline: true,
            children,
        })
    }

    /// The text between two members. The lines that document the container,
    /// down to the last of them, are a keyed child of its own, before every
    /// ranked member: its lines are kept from both sides.
    fn between(&self, range: Range<usize>) -> Vec<MergeNode> {
        let text = &self.source[range.clone()];
        let mut at = range.start;
        let mut lines = Vec::new();
        let mut docs_end = range.start;
        for line in text.split_inclusive('\n') {
            lines.push(at..at + line.len());
            at += line.len();
            if self.profile.inner_comment.is_some_and(|inner| inner(line.trim())) {
                docs_end = at;
            }
        }
        let mut nodes = Vec::new();
        if docs_end > range.start {
            let children = lines
                .into_iter()
                .filter(|line| line.end <= docs_end)
                .map(|range| MergeNode {
                    names: Vec::new(),
                    parts: Vec::new(),
                    claims: Vec::new(),
                    heads_section: false,
                    range,
                    key: None,
                    rank: None,
                    lead: None,
                    tail: None,
                    shape: MergeShape::Atom,
                })
                .collect();
            nodes.push(MergeNode {
                names: Vec::new(),
                parts: Vec::new(),
                claims: Vec::new(),
                heads_section: false,
                range: range.start..docs_end,
                key: Some("inner-docs".to_string()),
                rank: Some(0),
                lead: None,
                tail: None,
                shape: MergeShape::Group {
                    level: "lines".to_string(),
                    order: ChildOrder::Unordered,
                    inline: false,
                    children,
                },
            });
        }
        if docs_end < range.end {
            nodes.push(MergeNode::text(docs_end..range.end));
        }
        nodes
    }

    /// The separator that follows a member whose text ends at `from`, on
    /// what is left of its tail: after whitespace and comments only. Empty, at
    /// `from`, when there is none.
    fn separator_after(&self, from: usize, until: usize, separator: &str) -> Range<usize> {
        let mut at = from;
        loop {
            let rest = &self.source[at..until];
            at += rest.len() - rest.trim_start_matches([' ', '\t', '\r', '\n']).len();
            let comment = self
                .comments
                .iter()
                .find(|comment| comment.start == at && comment.end > at && comment.end <= until);
            match comment {
                Some(comment) => at = comment.end,
                None => break,
            }
        }
        if self.source[at..until].starts_with(separator) {
            at..at + separator.len()
        } else {
            from..from
        }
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
        if self.comments.iter().any(|comment| comment.start <= start && comment.end >= end) {
            return true;
        }
        // A parser that reports no comments leaves their lines to no node:
        // a line on which no node begins or ends is layout.
        let begins = self.starts.partition_point(|at| *at < start);
        let finishes = self.ends.partition_point(|at| *at <= start);
        self.starts.get(begins).is_none_or(|at| *at >= end)
            && self.ends.get(finishes).is_none_or(|at| *at > end)
    }
}
