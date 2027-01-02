//! The recursive merge walk (`RECURSIVE_MERGE_CONTRACT.md`, spec slice 1056).
//!
//! One walk serves three-way and two-way merges. It runs over a [`MergeNode`]
//! tree: every node covers a byte range of its source, and a container's
//! children partition that range. A family supplies the tree's shape through
//! a profile; text (lines, then tokens) is the shape of every node a profile
//! does not describe, so a line merge is this walk and not a fallback beside
//! it.
//!
//! The walk copies bytes and never writes any: its result is a list of
//! [`MergePiece`]s, each a byte range of one input.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::SourceRevision;
use crate::sibling_identity::{aligned, same_name, unconditioned};

/// How the children of one group are placed when both sides add some.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChildOrder {
    /// Position carries meaning. Two different insertions at one position
    /// cannot be ordered and conflict.
    Ordered,
    /// Position carries none. Both insertions are kept, ours first.
    Unordered,
}

/// What a node is to the walk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MergeShape {
    /// Compared whole.
    Atom,
    /// A run of text: its children are its lines.
    Text,
    /// One line: its children are its tokens.
    Line,
    /// A node a profile describes: `children` partition the node's range.
    /// An `inline` group is written on one line, which its members share: a
    /// conflict among them is the whole node.
    Group { level: String, order: ChildOrder, inline: bool, children: Vec<MergeNode> },
}

/// One node of a merge tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergeNode {
    pub range: Range<usize>,
    /// The identity a profile gives the node among its siblings. A node
    /// without one is identified by its text.
    pub key: Option<String>,
    /// Where the node's kind belongs among its siblings, when its profile
    /// orders kinds: a lower rank comes before a higher one. `None` may sit
    /// anywhere.
    pub rank: Option<u8>,
    /// The blank lines directly above the node, which `range` leaves out.
    pub lead: Option<LeadGap>,
    /// The names the node declares in the scope its siblings share. Two
    /// siblings with different keys cannot declare one name. A text child
    /// that is a line several keyed members share holds each member's key
    /// here, behind [`HELD_KEY`].
    pub names: Vec<String>,
    /// The parts of the node a merge can add it without, such as one import
    /// of a grouped `use`. See [`Part`].
    pub parts: Vec<Part>,
    /// What the node defines for the whole document, whatever group it sits
    /// in. See [`Claim`].
    pub claims: Vec<Claim>,
    /// The child only says something of the siblings below it, such as Ruby's
    /// `private`. A template's is added for the children it brings, never
    /// alone.
    pub heads_section: bool,
    /// What follows the node on its last line, which `range` leaves out, in
    /// a group whose members a separator divides.
    pub tail: Option<Tail>,
    pub shape: MergeShape,
}

/// A part of a node that declares some of its names, and the bytes to leave
/// out so that the node no longer declares them. A template's node that
/// declares names the destination has is added without the parts that do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Part {
    pub names: Vec<String>,
    /// The part with the separator after it.
    pub range: Range<usize>,
    /// The part with the separator before it: left out instead when no part
    /// below it in its list stays, so that none of them leaves a separator.
    pub last: Range<usize>,
    /// Where the list the part is in ends.
    pub list_end: usize,
}

/// A definition that holds in the whole document, not only among siblings: a
/// TOML path, or a name a Go file declares at its top level. A merge never
/// adds one that contradicts a definition the other side already makes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claim {
    pub name: String,
    pub kind: ClaimKind,
    /// The complete definition, when two claims with the same content are the
    /// same definition written in two places.
    pub content: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClaimKind {
    /// Defines the name and everything below it. No other claim may name it.
    Whole,
    /// Opens the name as a container in one particular way.
    Opens(&'static str),
    /// Passes through the name to define something below it.
    Through,
}

impl ClaimKind {
    fn allows(self, other: Self) -> bool {
        match (self, other) {
            (Self::Whole, _) | (_, Self::Whole) => false,
            (Self::Opens(left), Self::Opens(right)) => left == right,
            _ => true,
        }
    }
}

/// What follows a member of a separated group, from the end of its range to
/// `end`: the separator and the rest of the line. The separator belongs to
/// the group, not to the member: a member has one when another follows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tail {
    /// The separator after the member; empty, and where one would go, when
    /// the member has none.
    pub separator: Range<usize>,
    pub end: usize,
    /// What the group writes its separator as.
    pub text: &'static str,
}

/// The blank lines between a keyed child and what is above it: they run from
/// `start` to the child's range. The gap is a unit of its own, placed above
/// the child and merged apart from it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LeadGap {
    pub start: usize,
    /// The child begins with a comment and a keyed sibling ends right above
    /// the gap: the gap stays below that sibling when the child is removed.
    pub held_by_previous: bool,
}

/// Marks, in [`MergeNode::names`], the key of a member that shares its line.
pub const HELD_KEY: &str = "\u{0}key:";

/// A group's level without what qualifies it: `entries` for `entries:key:a`.
/// Two groups of one level with different qualifiers cannot be matched child
/// by child.
fn plain_level(level: &str) -> &str {
    level.split(':').next().unwrap_or(level)
}

impl MergeNode {
    /// Whether this node and `other` are different children that hold one
    /// name: a name both declare, or the key of one on a line the other is.
    fn clashes_with(&self, other: &MergeNode) -> bool {
        if self.key.is_some() && self.key == other.key {
            return false;
        }
        let holds = |node: &MergeNode, name: &str| {
            node.names.iter().any(|held| same_name(held, name))
                || name.strip_prefix(HELD_KEY).is_some_and(|key| node.key.as_deref() == Some(key))
        };
        self.names
            .iter()
            .cloned()
            .chain(self.key.iter().map(|key| format!("{HELD_KEY}{key}")))
            .any(|name| holds(other, &name))
            || other.names.iter().any(|name| holds(self, name))
    }

    pub fn text(range: Range<usize>) -> Self {
        Self {
            range,
            key: None,
            rank: None,
            lead: None,
            names: Vec::new(),
            parts: Vec::new(),
            claims: Vec::new(),
            heads_section: false,
            tail: None,
            shape: MergeShape::Text,
        }
    }

    /// Where the node ends with what follows it on its line.
    fn tail_end(&self) -> usize {
        self.tail.as_ref().map_or(self.range.end, |tail| tail.end)
    }

    /// Every claim in the tree.
    fn all_claims<'n>(&'n self, found: &mut Vec<&'n Claim>) {
        found.extend(&self.claims);
        if let MergeShape::Group { children, .. } = &self.shape {
            children.iter().for_each(|child| child.all_claims(found));
        }
    }

    /// The first separator in the tree.
    fn first_separator(&self) -> Option<Range<usize>> {
        if let Some(tail) = self.tail.as_ref().filter(|tail| !tail.separator.is_empty()) {
            return Some(tail.separator.clone());
        }
        let MergeShape::Group { children, .. } = &self.shape else { return None };
        children.iter().find_map(MergeNode::first_separator)
    }

    /// The node's range with the gap above it.
    fn span(&self) -> Range<usize> {
        self.lead.as_ref().map_or(self.range.start, |lead| lead.start)..self.range.end
    }
}

/// A run of output bytes and the input bytes it copies.
///
/// One kind of piece copies nothing: a separator its group declares, written
/// after a member that gained a sibling where no revision has a separator to
/// copy. Its range is empty, and is where the separator goes in `revision`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergePiece {
    pub revision: SourceRevision,
    pub range: Range<usize>,
    pub written: Option<&'static str>,
}

impl MergePiece {
    /// The piece's bytes in the output.
    pub fn text<'a>(&self, sources: &MergeSources<'a>) -> &'a str {
        self.written.unwrap_or_else(|| &sources.of(self.revision)[self.range.clone()])
    }

    /// How many bytes of output the piece is.
    pub fn len(&self) -> usize {
        self.written.map_or(self.range.len(), str::len)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MergeConflictKind {
    EditEdit,
    DeleteEdit,
    InsertInsert,
}

impl MergeConflictKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EditEdit => "edit_edit",
            Self::DeleteEdit => "delete_edit",
            Self::InsertInsert => "insert_insert",
        }
    }

    /// What happened, in words.
    pub fn message(self) -> &'static str {
        match self {
            Self::EditEdit => "ours and theirs changed this differently",
            Self::DeleteEdit => "one side removed what the other side changed",
            Self::InsertInsert => {
                "ours and theirs added different content at one place where order matters"
            }
        }
    }
}

/// A conflict, scoped to the node where the walk decided it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScopedConflict {
    pub path: String,
    pub level: String,
    pub kind: MergeConflictKind,
    /// The stand-in for the conflict in the merged text.
    pub output_range: Range<usize>,
    /// What each revision holds at the conflict: byte ranges of its own
    /// text, in order. Empty where the revision has nothing there.
    pub base: Vec<Range<usize>>,
    pub ours: Vec<Range<usize>>,
    pub theirs: Vec<Range<usize>>,
}

/// The three sides of a conflict, as ranges of each revision's text.
#[derive(Default)]
struct Sides {
    base: Vec<Range<usize>>,
    ours: Vec<Range<usize>>,
    theirs: Vec<Range<usize>>,
}

/// The whole of a text as a conflict side; nothing when it is empty.
fn whole(text: &str) -> Vec<Range<usize>> {
    std::iter::once(0..text.len()).filter(|range| !range.is_empty()).collect()
}

/// The ranges of a run of children, joined where they touch.
fn regions<'i>(items: impl IntoIterator<Item = &'i MergeNode>) -> Vec<Range<usize>> {
    let mut joined = Vec::<Range<usize>>::new();
    for node in items {
        match joined.last_mut() {
            Some(last) if last.end == node.span().start => last.end = node.tail_end(),
            _ if node.range.is_empty() => {}
            _ => joined.push(node.range.start..node.tail_end()),
        }
    }
    joined
}

/// One decision of the walk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergeDecision {
    pub path: String,
    pub level: String,
    pub child: String,
    pub rule: &'static str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MergeMode {
    /// `Base`, `Ours` and `Theirs` are all read.
    ThreeWay {
        /// What becomes of the different children two sides add at one
        /// place of an ordered group.
        additions: Additions,
        /// Where the sides cannot both be had, ours stands and there is no
        /// conflict. What ours deleted stays deleted.
        keep_ours: bool,
    },
    /// No base. `Ours` is the destination and `Theirs` the template.
    TwoWay {
        prefer_template: bool,
        add_template_only: bool,
        /// Whether a list both sides hold may change: without it the
        /// destination's items are the list's items.
        add_items: bool,
    },
}

impl MergeMode {
    /// A three-way merge in which different additions at one place of an
    /// ordered group conflict.
    pub const fn three_way() -> Self {
        Self::ThreeWay { additions: Additions::Conflict, keep_ours: false }
    }

    pub const fn is_three_way(self) -> bool {
        matches!(self, Self::ThreeWay { .. })
    }

    fn keeps_both(self) -> bool {
        matches!(self, Self::ThreeWay { additions: Additions::KeepBoth, .. })
    }

    fn keeps_ours(self) -> bool {
        matches!(self, Self::ThreeWay { keep_ours: true, .. })
    }
}

/// What becomes of the different children two sides add at one place of an
/// ordered group. Their order cannot be proven, so it is the caller's to
/// choose: what suits a list of dependencies does not suit a program.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Additions {
    /// They are a conflict.
    #[default]
    Conflict,
    /// Both are kept, ours first. The lines of a text and the tokens of a
    /// line still conflict.
    KeepBoth,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RecursiveMergeOutcome {
    pub pieces: Vec<MergePiece>,
    pub conflicts: Vec<ScopedConflict>,
    pub decisions: Vec<MergeDecision>,
}

impl RecursiveMergeOutcome {
    pub fn is_clean(&self) -> bool {
        self.conflicts.is_empty()
    }

    /// Take what stands in for each conflict, ours' side, as its resolution.
    fn settle_for_ours(&mut self) {
        self.decisions.extend(self.conflicts.drain(..).map(|conflict| MergeDecision {
            path: conflict.path,
            level: conflict.level,
            child: String::new(),
            rule: "conflict_kept_ours",
        }));
    }

    /// The merged text. With conflicts, each one holds ours' side.
    pub fn render(&self, sources: &MergeSources<'_>) -> String {
        self.pieces.iter().map(|piece| piece.text(sources)).collect()
    }

    /// The merged text as the input bytes it copies, in output order.
    pub fn source_segments(
        &self,
        sources: &MergeSources<'_>,
    ) -> Vec<crate::byte_evidence::SourceByteSegment> {
        let (mut output, mut segments) = (String::new(), Vec::new());
        for piece in &self.pieces {
            if let Some(written) = piece.written {
                crate::byte_evidence::append_written_segment(
                    &mut output,
                    &mut segments,
                    written,
                    piece.revision,
                    piece.range.start,
                );
                continue;
            }
            crate::byte_evidence::append_source_segment(
                &mut output,
                &mut segments,
                sources.of(piece.revision),
                piece.revision,
                tree_haver::ByteRange { start_byte: piece.range.start, end_byte: piece.range.end },
                None,
            );
        }
        segments
    }

    /// The merged text with each conflict shown in place as a marker block
    /// holding ours, base and theirs. Everything outside the blocks is
    /// merged. Also gives each conflict's block as a range of the text.
    pub fn render_review(&self, sources: &MergeSources<'_>) -> (String, Vec<Range<usize>>) {
        self.render_review_with(sources, &ReviewMarkers::default())
    }

    /// [`Self::render_review`] with the caller's marker width and labels.
    pub fn render_review_with(
        &self,
        sources: &MergeSources<'_>,
        markers: &ReviewMarkers,
    ) -> (String, Vec<Range<usize>>) {
        let line = |review: &mut String, mark: char, label: &str| {
            review.extend(std::iter::repeat_n(mark, markers.size));
            if !label.is_empty() {
                review.push(' ');
                review.push_str(label);
            }
            review.push('\n');
        };
        let merged = self.render(sources);
        let mut review = String::with_capacity(merged.len());
        let mut blocks = Vec::with_capacity(self.conflicts.len());
        let mut at = 0;
        let side = |review: &mut String, text: &str, ranges: &[Range<usize>]| {
            for range in ranges {
                review.push_str(&text[range.clone()]);
            }
            if !review.ends_with('\n') {
                review.push('\n');
            }
        };
        for conflict in &self.conflicts {
            review.push_str(&merged[at..conflict.output_range.start]);
            at = conflict.output_range.end;
            if !review.is_empty() && !review.ends_with('\n') {
                review.push('\n');
            }
            let start = review.len();
            line(&mut review, '<', &markers.ours);
            side(&mut review, sources.ours, &conflict.ours);
            line(&mut review, '|', &markers.base);
            side(&mut review, sources.base, &conflict.base);
            line(&mut review, '=', "");
            side(&mut review, sources.theirs, &conflict.theirs);
            line(&mut review, '>', &markers.theirs);
            blocks.push(start..review.len());
        }
        review.push_str(&merged[at..]);
        (review, blocks)
    }
}

/// The markers of a conflict review: their width and what each side is
/// called.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReviewMarkers {
    pub size: usize,
    pub base: String,
    pub ours: String,
    pub theirs: String,
}

impl Default for ReviewMarkers {
    fn default() -> Self {
        Self { size: 7, base: "base".into(), ours: "ours".into(), theirs: "theirs".into() }
    }
}

impl ReviewMarkers {
    /// Bound the caller's marker width and refuse a label that is not one
    /// line of text.
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=1024).contains(&self.size) {
            return Err("conflict marker size must be between 1 and 1024".into());
        }
        for label in [&self.base, &self.ours, &self.theirs] {
            if label.is_empty() || label.len() > 1024 || label.chars().any(char::is_control) {
                return Err(
                    "conflict labels must be nonempty single-line text (max 1024 bytes)".into()
                );
            }
        }
        Ok(())
    }
}

/// The input texts. A two-way merge leaves `base` empty.
#[derive(Clone, Copy, Debug)]
pub struct MergeSources<'a> {
    pub base: &'a str,
    pub ours: &'a str,
    pub theirs: &'a str,
}

impl<'a> MergeSources<'a> {
    fn of(&self, revision: SourceRevision) -> &'a str {
        match revision {
            SourceRevision::Base => self.base,
            SourceRevision::Ours => self.ours,
            SourceRevision::Theirs => self.theirs,
        }
    }
}

/// Merge three trees, or two when `mode` is two-way (`base` is then ignored).
pub fn merge_trees(
    sources: MergeSources<'_>,
    base: Option<&MergeNode>,
    ours: &MergeNode,
    theirs: &MergeNode,
    mode: MergeMode,
) -> RecursiveMergeOutcome {
    merge_trees_with_line_break(sources, base, ours, theirs, mode, None)
}

fn merge_trees_with_line_break(
    sources: MergeSources<'_>,
    base: Option<&MergeNode>,
    ours: &MergeNode,
    theirs: &MergeNode,
    mode: MergeMode,
    written_line_break: Option<&'static str>,
) -> RecursiveMergeOutcome {
    let none = MergeNode::text(0..0);
    let trees = aligned([ours, theirs, base.unwrap_or(&none)]);
    let (base, ours, theirs) = match &trees {
        Some([ours, theirs, held]) => (base.map(|_| held), ours, theirs),
        None => (base, ours, theirs),
    };
    let mut walk = Walk {
        sources,
        mode,
        outcome: RecursiveMergeOutcome::default(),
        length: 0,
        added_twice: HashMap::new(),
        siblings: Vec::new(),
        ends: None,
        seal: usize::MAX,
        spare: None,
        written_line_break,
        claimed: Claimed::of(base.filter(|_| mode.is_three_way()), ours),
    };
    // Without a base the destination's bytes are each kept once, so a
    // separator is copied from the template when it has one.
    let mut sides = [(SourceRevision::Ours, ours), (SourceRevision::Theirs, theirs)];
    if !mode.is_three_way() {
        sides.reverse();
    }
    let base = if mode.is_three_way() { base } else { None };
    walk.spare = sides
        .into_iter()
        .chain(base.map(|base| (SourceRevision::Base, base)))
        .find_map(|(revision, tree)| Some((revision, tree.first_separator()?)));
    walk.node("", "root", base, Some(ours), Some(theirs));
    let mut outcome = walk.outcome;
    if mode.keeps_ours() {
        outcome.settle_for_ours();
    }
    outcome
}

/// Begins the key of a list's item that is known only by its value, such as a
/// YAML scalar. An item with any other key has a name.
pub const VALUE: &str = "value:";

/// What a child of a list is to a two-way merge.
#[derive(Clone, Copy, PartialEq)]
enum ListItem {
    /// A comment, or a line that opens or closes the list.
    NoItem,
    /// An item known by its value, without the comment above it.
    Value,
    /// An item with a name of its own, such as a workflow step.
    Named,
}

/// A text without the space around it and the comments above it. Empty when
/// there is nothing else.
fn without_comments(text: &str) -> &str {
    let mut text = text.trim();
    loop {
        let below = if text.starts_with('#') || text.starts_with("//") {
            text.split_once('\n').map_or("", |(_, below)| below)
        } else if text.starts_with("/*") {
            text.split_once("*/").map_or("", |(_, below)| below)
        } else {
            return text;
        };
        text = below.trim_start();
    }
}

/// Whether each item of a separated list begins a line. `None` for any other
/// list, and for one without items.
fn on_lines(source: &str, items: &[Item<'_>]) -> Option<bool> {
    let first = items.iter().find(|item| item.node.tail.is_some())?;
    Some(source[..first.node.range.start].ends_with('\n'))
}

/// The first of `children` that is not blank, when it is no item: the line
/// that opens the list, or closes it when read from the end.
fn delimiter<'t, 'a: 't>(
    mut children: impl Iterator<Item = (usize, &'t Item<'a>)>,
    items: &[ListItem],
) -> Option<usize> {
    let (index, _) = children.find(|(_, child)| !child.text.trim().is_empty())?;
    items.get(index).is_some_and(|item| *item == ListItem::NoItem).then_some(index)
}

/// What each child of a list is, with the identity of its value given to an
/// item that has no key. The items of a separated list have a tail, but for
/// those that share a line; those of a YAML block sequence have a dash.
fn list_items<'a>(items: &[Item<'a>]) -> (Vec<Item<'a>>, Vec<ListItem>) {
    let separated = items.iter().any(|item| item.node.tail.is_some());
    let opener = items.iter().position(|item| !item.text.trim().is_empty());
    let mut seen = HashMap::<&str, usize>::new();
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            if let Some(key) = &item.node.key {
                let value = key.starts_with(VALUE);
                return (item.clone(), if value { ListItem::Value } else { ListItem::Named });
            }
            let mut text = without_comments(item.text);
            if text.is_empty() && item.node.tail.is_some() {
                // Ruby's `//` is a regular expression.
                text = item.text.trim();
            }
            let is_item = !text.is_empty()
                && (item.node.tail.is_some()
                    || if separated {
                        Some(index) != opener && index + 1 != items.len()
                    } else {
                        text.starts_with('-')
                    });
            let mut item = item.clone();
            if !is_item {
                return (item, ListItem::NoItem);
            }
            let occurrence = seen.entry(text).or_default();
            *occurrence += 1;
            item.id = Some(format!("{VALUE}{text}#{occurrence}"));
            (item, ListItem::Value)
        })
        .unzip()
}

/// Whether `side` holds nothing in a run that `base` does not.
fn only_removed(base: &[Item<'_>], side: &[Item<'_>]) -> bool {
    side.iter().all(|item| base.iter().any(|old| old.same_identity(item)))
}

/// `items` with every one known by an identity: its key, or its value.
fn known_by_value<'a>(items: &[Item<'a>]) -> Vec<Item<'a>> {
    let mut seen = HashMap::<&str, usize>::new();
    let named = |item: &Item<'a>| {
        let mut item = item.clone();
        if item.id.is_none() {
            let text = Some(without_comments(item.text)).filter(|text| !text.is_empty());
            let text = text.unwrap_or(item.text.trim());
            let occurrence = seen.entry(text).or_default();
            *occurrence += 1;
            item.id = Some(format!("{VALUE}{text}#{occurrence}"));
        }
        item
    };
    items.iter().map(named).collect()
}

/// Largest longest-common-subsequence table built for one child group.
const MAX_LCS_CELLS: usize = 4_000_000;

/// A child with the identity it is matched by.
#[derive(Clone)]
struct Item<'a> {
    node: MergeNode,
    text: &'a str,
    /// `key#occurrence` for a keyed child.
    id: Option<String>,
    /// The path segment shown for a keyed child.
    label: Option<String>,
    inline_edge: Option<InlineEdge>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum InlineEdge {
    Opening,
    Closing,
}

#[derive(PartialEq, Eq, Hash)]
enum ItemIdentity<'a> {
    Key(&'a str),
    Text(&'a str),
    InlineEdge(InlineEdge),
}

impl Item<'_> {
    fn identity(&self) -> ItemIdentity<'_> {
        match (self.id.as_deref(), self.inline_edge) {
            (Some(key), _) => ItemIdentity::Key(key),
            (None, Some(edge)) => ItemIdentity::InlineEdge(edge),
            (None, None) => ItemIdentity::Text(self.text),
        }
    }

    fn same_identity(&self, other: &Item<'_>) -> bool {
        self.identity() == other.identity()
    }

    fn same(&self, other: &Item<'_>) -> bool {
        self.text == other.text && self.same_identity(other)
    }
}

impl<'a> Item<'a> {
    /// A list's item without its indentation, the comment above it and what
    /// follows its separator: what is left can stand on a line of any list.
    fn inline(&self) -> Item<'a> {
        let mut item = self.clone();
        let Some(tail) = &mut item.node.tail else { return item };
        tail.end = tail.separator.end;
        let text = without_comments(self.text);
        let start = self.node.range.start + self.text.trim_end().len() - text.len();
        item.node.range.start = start;
        item.text = &self.text[start - self.node.range.start..];
        if let MergeShape::Group { children, .. } = &mut item.node.shape {
            children.retain(|child| child.range.end > start);
            if let Some(first) = children.first_mut() {
                first.range.start = first.range.start.max(start);
            }
        }
        item
    }

    /// The item without the `gap` bytes of blank lines it begins with.
    fn without_gap(&self, gap: usize) -> Item<'a> {
        let mut item = self.clone();
        item.node.range.start += gap;
        item.text = &self.text[gap..];
        let start = item.node.range.start;
        if let MergeShape::Group { children, .. } = &mut item.node.shape
            && children.first().is_some_and(|first| first.key.is_none() && first.range.end == start)
        {
            children.remove(0);
        }
        item
    }
}

/// How many bytes of blank lines a text begins with.
fn blank_lines(text: &str) -> usize {
    let mut length = 0;
    for line in text.split_inclusive('\n') {
        if !line.ends_with('\n') || !line.trim().is_empty() {
            break;
        }
        length += line.len();
    }
    length
}

struct Children<'a> {
    level: String,
    order: ChildOrder,
    items: Vec<Item<'a>>,
    /// The blank lines that end the group, below its last child.
    end: Range<usize>,
}

/// The claims an addition from theirs must not contradict.
#[derive(Default)]
struct Claimed {
    base: HashSet<String>,
    ours: HashMap<String, Vec<(ClaimKind, Option<String>)>>,
}

impl Claimed {
    fn of(base: Option<&MergeNode>, ours: &MergeNode) -> Self {
        let mut claimed = Self::default();
        let mut found = Vec::new();
        if let Some(base) = base {
            base.all_claims(&mut found);
        }
        claimed.base = found.drain(..).map(|claim| claim.name.clone()).collect();
        ours.all_claims(&mut found);
        for claim in found {
            let held = claimed.ours.entry(claim.name.clone()).or_default();
            held.push((claim.kind, claim.content.clone()));
        }
        claimed
    }

    /// Whether ours already makes a definition `claim` cannot stand beside.
    /// With a base, only a copy of a definition ours added is left out: two
    /// definitions that differ are a conflict, which the gate reports.
    fn refuses(&self, claim: &Claim, three_way: bool) -> bool {
        let Some(held) = self.ours.get(&claim.name) else { return false };
        if three_way {
            return claim.kind == ClaimKind::Whole
                && claim.content.is_some()
                && !self.base.contains(&claim.name)
                && held.iter().all(|(_, content)| *content == claim.content);
        }
        held.iter().any(|(kind, _)| !kind.allows(claim.kind))
    }
}

struct Walk<'a> {
    sources: MergeSources<'a>,
    mode: MergeMode,
    outcome: RecursiveMergeOutcome,
    /// Bytes emitted so far.
    length: usize,
    /// Theirs' copy of a keyed child both sides added, by group path and
    /// identity, until ours' copy is reached.
    added_twice: HashMap<(String, String), Item<'a>>,
    /// The groups being merged, innermost last.
    siblings: Vec<Siblings>,
    /// The end gaps of the group about to be merged: base, ours, theirs.
    ends: Option<[Range<usize>; 3]>,
    /// The number of pieces when a slot was last opened: the piece before
    /// it ends at the slot, and is not grown past it.
    seal: usize,
    /// A separator to copy where a member needs one and its group has none.
    spare: Option<(SourceRevision, Range<usize>)>,
    /// A line terminator the profile permits writing when no input has one.
    written_line_break: Option<&'static str>,
    claimed: Claimed,
}

/// What follows a member that was emitted: the tail of one revision.
struct Trail {
    revision: SourceRevision,
    start: usize,
    separator: Range<usize>,
    end: usize,
    text: &'static str,
}

/// Where a separator goes after the member a group emitted last, once
/// another member follows it.
struct Slot {
    /// The index a separator piece is inserted at, and its output offset.
    piece: usize,
    offset: usize,
    /// The member's own separator.
    own: Option<(SourceRevision, Range<usize>)>,
    /// Where the member's separator would go, and what the group writes
    /// one as.
    write: (SourceRevision, usize, &'static str),
    /// The conflict whose stand-in the slot is inside.
    conflict: Option<usize>,
}

/// A child of a group as its gap rules see it.
struct Member {
    id: Option<String>,
    gap: Option<Range<usize>>,
    held: bool,
}

/// One group's children in every revision, and the keyed child emitted last.
#[derive(Default)]
struct Siblings {
    base: Vec<Member>,
    ours: Vec<Member>,
    theirs: Vec<Member>,
    previous: Option<String>,
    /// Whether the group has emitted a child.
    emitted: bool,
    /// The separator slot of the member emitted last.
    slot: Option<Slot>,
    /// A separator of the group's own to copy.
    spare: Option<(SourceRevision, Range<usize>)>,
    /// Whether the group's last member keeps a separator: the deciding
    /// side's last member has one.
    trailing: bool,
    /// Shared non-empty leading indentation of `ours`'s keyed members, when
    /// they all begin on their own lines at the same column.
    indent: Option<String>,
}

impl Siblings {
    fn members(items: &[Item<'_>]) -> Vec<Member> {
        items
            .iter()
            .map(|item| Member {
                id: item.id.clone(),
                gap: item.node.lead.as_ref().map(|lead| lead.start..item.node.range.start),
                held: item.node.lead.as_ref().is_some_and(|lead| lead.held_by_previous),
            })
            .collect()
    }

    fn of(&self, revision: SourceRevision) -> &[Member] {
        match revision {
            SourceRevision::Base => &self.base,
            SourceRevision::Ours => &self.ours,
            SourceRevision::Theirs => &self.theirs,
        }
    }

    fn at(&self, revision: SourceRevision, id: &str) -> Option<usize> {
        self.of(revision).iter().position(|member| member.id.as_deref() == Some(id))
    }

    /// A base child a side removed.
    fn gone(&self, id: &str) -> bool {
        use SourceRevision::{Base, Ours, Theirs};
        self.at(Base, id).is_some()
            && (self.at(Ours, id).is_none() || self.at(Theirs, id).is_none())
    }

    /// The gap the child keeps below it in `revision`: the one it held
    /// above a sibling that was removed.
    fn kept_below(&self, revision: SourceRevision, id: &str) -> Option<Range<usize>> {
        let at = self.at(revision, id)?;
        let below = self.of(revision).get(at + 1);
        Some(
            below
                .filter(|below| {
                    below.held && below.id.as_deref().is_some_and(|below| self.gone(below))
                })
                .and_then(|below| below.gap.clone())
                .unwrap_or(0..0),
        )
    }

    /// The gap above the child in `revision`. `None` when the revision has
    /// no such child.
    fn own(&self, revision: SourceRevision, id: &str) -> Option<Range<usize>> {
        let at = self.at(revision, id)?;
        Some(self.of(revision)[at].gap.clone().unwrap_or(0..0))
    }
}

impl<'a> Walk<'a> {
    fn text(&self, revision: SourceRevision, node: &MergeNode) -> &'a str {
        &self.sources.of(revision)[node.range.clone()]
    }

    fn emit(&mut self, revision: SourceRevision, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        self.length += range.len();
        if self.outcome.pieces.len() != self.seal
            && let Some(last) = self.outcome.pieces.last_mut()
            && last.written.is_none()
            && last.revision == revision
            && last.range.end == range.start
        {
            last.range.end = range.end;
            return;
        }
        self.outcome.pieces.push(MergePiece { revision, range, written: None });
    }

    /// The parts of a child theirs adds that contradict no definition ours
    /// makes: all of it, none, or a group without the members that do.
    fn addable(&self, node: &MergeNode) -> Vec<Range<usize>> {
        let refused = |node: &MergeNode| {
            node.claims.iter().any(|claim| self.claimed.refuses(claim, self.mode.is_three_way()))
        };
        let mut found = Vec::new();
        node.all_claims(&mut found);
        if !found.iter().any(|claim| self.claimed.refuses(claim, self.mode.is_three_way())) {
            return vec![node.range.clone()];
        }
        if refused(node) {
            return Vec::new();
        }
        let (members, level) = match &node.shape {
            MergeShape::Group { children, level, .. } => (children.as_slice(), level.as_str()),
            _ => (&[][..], ""),
        };
        let prunable = matches!(
            &node.shape,
            MergeShape::Group { order, inline: false, .. }
                if *order == ChildOrder::Unordered || level == "blocks"
        ) && members.iter().all(|child| child.tail.is_none());
        if !prunable {
            // Its members cannot be left out one by one. Leaving out all of it
            // is a preference; with a base it would lose an edit, unless every
            // member is refused, so it stays and the gate reports the
            // contradiction.
            let mut keyed = members.iter().filter(|child| child.key.is_some()).peekable();
            let nothing_new = keyed.peek().is_some() && keyed.all(refused);
            return if nothing_new || !self.mode.is_three_way() {
                Vec::new()
            } else {
                vec![node.range.clone()]
            };
        }
        let mut parts: Vec<Range<usize>> = Vec::new();
        let mut kept = 0;
        let mut carried_gap: Option<Range<usize>> = None;
        let mut headed = level != "blocks";
        for child in members {
            let mut child_parts = self.addable(child);
            if child_parts.is_empty() {
                if carried_gap.is_none() {
                    let gap = blank_lines(&self.sources.theirs[child.span()]);
                    if gap > 0 {
                        carried_gap = Some(child.span().start..child.span().start + gap);
                    }
                }
                continue;
            }
            // Prose has no key. What a section holds below its heading is
            // reason enough to add the section.
            let written =
                level == "blocks" && !self.text(SourceRevision::Theirs, child).trim().is_empty();
            let prose = headed && written;
            headed |= written;
            kept += usize::from(child.key.is_some() || prose);
            child_parts[0].start = child.span().start;
            if let Some(gap) = carried_gap.take()
                && blank_lines(&self.sources.theirs[child_parts[0].clone()]) == 0
            {
                parts.push(gap);
            }
            for part in child_parts {
                match parts.last_mut() {
                    Some(last) if last.end == part.start => last.end = part.end,
                    _ => parts.push(part),
                }
            }
        }
        if kept == 0 { Vec::new() } else { parts }
    }

    /// Emit a child theirs adds, without what ours already defines.
    fn emit_added(&mut self, path: &str, level: &str, node: &MergeNode) {
        let parts = self.addable(node);
        if parts != [node.range.clone()] {
            self.decide(path, level, self.text(SourceRevision::Theirs, node), "already_defined");
        }
        for part in parts {
            self.emit_theirs_aligned(part);
        }
    }

    /// Leading horizontal whitespace of the first non-blank line in `range`,
    /// when `range` begins at column 0 of its line.
    fn line_indent<'s>(source: &'s str, range: &Range<usize>) -> Option<&'s str> {
        if range.start != 0 && source.as_bytes()[range.start - 1] != b'\n' {
            return None;
        }
        let text = &source[range.clone()];
        for line in text.split('\n') {
            let trimmed = line.trim_end_matches('\r');
            if trimmed.trim_start_matches([' ', '\t']).is_empty() {
                continue;
            }
            let indent_len = trimmed.len() - trimmed.trim_start_matches([' ', '\t']).len();
            return Some(&trimmed[..indent_len]);
        }
        None
    }

    /// The column of the text after the `-` that opens the first non-blank,
    /// non-comment line of `range`, when one does.
    fn after_dash(source: &str, range: &Range<usize>, indent: &str) -> Option<usize> {
        let line = source[range.clone()].lines().find(|line| {
            let text = line.trim_start();
            !text.is_empty() && !text.starts_with('#')
        })?;
        let rest = line.strip_prefix(indent)?.strip_prefix('-')?;
        let text = rest.trim_start_matches(' ');
        (text.len() < rest.len()).then(|| indent.len() + 1 + rest.len() - text.len())
    }

    /// Where the text after that dash begins, below any comment above it.
    fn dash_end(source: &str, range: &Range<usize>) -> Option<usize> {
        let mut at = range.start;
        for line in source[range.clone()].split_inclusive('\n') {
            let text = line.trim_start();
            if text.is_empty() || text.starts_with('#') {
                at += line.len();
                continue;
            }
            let indent = &line[..line.len() - text.len()];
            return Some(at + Self::after_dash(source, &(at..range.end), indent)?);
        }
        None
    }

    /// The width of the line above `at` when it is only a dash and spaces.
    fn dash_width(source: &str, at: usize) -> Option<usize> {
        let line = &source[source[..at].rfind('\n').map_or(0, |end| end + 1)..at];
        (line.trim() == "-" && line.ends_with(' ')).then_some(line.len())
    }

    /// The entries of a template's sequence item without its dash, so that
    /// they can be added to an item that opens with another entry.
    fn without_dash(&self, node: &MergeNode) -> Option<MergeNode> {
        let MergeShape::Group { children, .. } = &node.shape else { return None };
        let first = children.iter().position(|child| child.key.is_some())?;
        let start = children[first].range.start;
        let end = Self::dash_end(self.sources.theirs, &children[first].range)?;
        let mut node = node.clone();
        node.range.start = start;
        if let MergeShape::Group { children, .. } = &mut node.shape {
            children.drain(..first);
        }
        let mut at = &mut node;
        while at.range.start == start {
            at.range.start = end;
            match &mut at.shape {
                MergeShape::Group { children, .. } if !children.is_empty() => at = &mut children[0],
                _ => break,
            }
        }
        Some(node)
    }

    fn group_indent(source: &str, items: &[Item<'_>]) -> Option<String> {
        let mut common: Option<String> = None;
        for item in items {
            if item.id.is_none() || item.inline_edge.is_some() {
                continue;
            }
            let indent = Self::line_indent(source, &item.node.range)?;
            // The first entry of a YAML sequence item follows its dash.
            let indent = match Self::after_dash(source, &item.node.range, indent) {
                Some(width) => " ".repeat(width),
                None => indent.to_owned(),
            };
            if indent.is_empty() {
                return None;
            }
            match &common {
                None => common = Some(indent),
                Some(prev) if *prev == indent => {}
                Some(_) => return None,
            }
        }
        common
    }

    fn emit_theirs_aligned(&mut self, range: Range<usize>) {
        let Some(target) = self.siblings.last().and_then(|group| group.indent.as_deref()) else {
            self.emit(SourceRevision::Theirs, range);
            return;
        };
        let source = self.sources.theirs;
        // An entry taken from behind a dash begins within its line.
        let dash = Self::dash_width(source, range.start);
        let spaces = " ".repeat(dash.unwrap_or(0));
        let current = match dash {
            Some(_) => Some(spaces.as_str()),
            None => Self::line_indent(source, &range),
        };
        let Some(current) = current else {
            self.emit(SourceRevision::Theirs, range);
            return;
        };
        if dash.is_none() && (current.is_empty() || current == target) {
            self.emit(SourceRevision::Theirs, range);
            return;
        }
        let text = &source[range.clone()];
        let all_indented = text.split('\n').skip(usize::from(dash.is_some())).all(|line| {
            let trimmed = line.trim_end_matches('\r');
            trimmed.trim_start_matches([' ', '\t']).is_empty() || trimmed.starts_with(current)
        });
        if !all_indented {
            self.emit(SourceRevision::Theirs, range);
            return;
        }
        let target = target.to_owned();
        let space_at = self.sources.theirs.find(' ');
        let tab_at = self.sources.theirs.find('\t');
        let can_copy = target.bytes().all(|b| match b {
            b' ' => space_at.is_some(),
            b'\t' => tab_at.is_some(),
            _ => false,
        });
        if !can_copy {
            self.emit(SourceRevision::Theirs, range);
            return;
        }
        if dash.is_some()
            && self.length > 0
            && !self.emitted_bytes_since(self.length - 1).ends_with(b"\n")
            && let Some(at) = source.find('\n')
        {
            self.emit(SourceRevision::Theirs, at..at + 1);
        }
        let current_len = current.len();
        let mut offset = range.start;
        for segment in text.split_inclusive('\n') {
            let trimmed = segment.trim_end_matches(['\r', '\n']);
            if trimmed.trim_start_matches([' ', '\t']).is_empty() {
                self.emit(SourceRevision::Theirs, offset..offset + segment.len());
            } else {
                for byte in target.bytes() {
                    let at = if byte == b' ' { space_at.unwrap() } else { tab_at.unwrap() };
                    self.emit(SourceRevision::Theirs, at..at + 1);
                }
                let written = dash.is_some() && offset == range.start;
                let skipped = if written { 0 } else { current_len };
                self.emit(SourceRevision::Theirs, offset + skipped..offset + segment.len());
            }
            offset += segment.len();
        }
    }

    /// A child that began a line in its own revision begins one in the
    /// output: a line end comes along when the output lacks one. The
    /// template's child brings the one before it. The destination's child
    /// cannot, because every destination byte is kept exactly once, so it
    /// takes a line end of the template's, as does the template's first
    /// child, which has none before it.
    fn begin_line(&mut self, revision: SourceRevision, start: usize) {
        if self.length == 0
            || (start != 0 && self.sources.of(revision).as_bytes()[start - 1] != b'\n')
            || self.emitted_bytes_since(self.length - 1).ends_with(b"\n")
        {
            return;
        }
        if revision == SourceRevision::Theirs && start != 0 {
            self.emit(revision, start - 1..start);
        } else if let Some(at) = self.sources.theirs.find('\n') {
            self.emit(SourceRevision::Theirs, at..at + 1);
        } else if self.mode.is_three_way()
            && let Some(at) = self.sources.base.find('\n')
        {
            self.emit(SourceRevision::Base, at..at + 1);
        } else if self.mode.is_three_way()
            && let Some(at) = self.sources.ours.find('\n')
        {
            self.emit(SourceRevision::Ours, at..at + 1);
        } else if let Some(line_break) = self.written_line_break {
            // Two unterminated lines need a separator where they are joined.
            self.outcome.pieces.push(MergePiece {
                revision,
                range: start..start,
                written: Some(line_break),
            });
            self.length += line_break.len();
        }
    }

    /// Write an indentation with spaces and tabs copied from the template.
    fn copy_space(&mut self, indent: &str) {
        for space in indent.chars() {
            if let Some(at) = self.sources.theirs.find(space) {
                self.emit(SourceRevision::Theirs, at..at + 1);
            }
        }
    }

    /// Leave a blank line, with a line end of the template's. The output must
    /// be at the start of a line.
    fn blank_line(&mut self) {
        let Some(at) = self.sources.theirs.find('\n') else { return };
        let start = at - usize::from(self.sources.theirs[..at].ends_with('\r'));
        self.emit(SourceRevision::Theirs, start..at + 1);
    }

    /// The bytes emitted after the output was `length` bytes long. A suffix
    /// used to test for a line ending can start inside a UTF-8 character.
    fn emitted_bytes_since(&self, length: usize) -> Vec<u8> {
        let mut wanted = self.length - length;
        let mut parts = Vec::new();
        for piece in self.outcome.pieces.iter().rev() {
            if wanted == 0 {
                break;
            }
            let text = piece.text(&self.sources);
            let taken = wanted.min(text.len());
            parts.push(&text.as_bytes()[text.len() - taken..]);
            wanted -= taken;
        }
        parts.into_iter().rev().flatten().copied().collect()
    }

    /// The tail of an item, as what follows it when `revision`'s copy is
    /// the one emitted.
    fn trail_of(revision: SourceRevision, item: &Item<'a>) -> Option<Trail> {
        let tail = item.node.tail.as_ref()?;
        Some(Trail {
            revision,
            start: item.node.range.end,
            separator: tail.separator.clone(),
            end: tail.end,
            text: tail.text,
        })
    }

    /// What follows a member every given revision holds: the tail of the
    /// side that changed it, the separator aside, and ours' when both did.
    fn trail(
        &self,
        base: Option<&Item<'a>>,
        ours: Option<&Item<'a>>,
        theirs: Option<&Item<'a>>,
    ) -> Option<Trail> {
        use SourceRevision::{Base, Ours, Theirs};
        let rest = |trail: &Trail| {
            let source = self.sources.of(trail.revision);
            [&source[trail.start..trail.separator.start], &source[trail.separator.end..trail.end]]
                .concat()
        };
        let base = base.and_then(|item| Self::trail_of(Base, item));
        let ours = ours.and_then(|item| Self::trail_of(Ours, item));
        let theirs = theirs.and_then(|item| Self::trail_of(Theirs, item));
        match (base, ours, theirs) {
            (Some(base), Some(ours), Some(theirs))
                if rest(&base) == rest(&ours) && rest(&ours) != rest(&theirs) =>
            {
                Some(theirs)
            }
            (_, Some(ours), _) => Some(ours),
            (_, None, theirs) => theirs,
        }
    }

    /// Give the member the group emitted last a separator: another member
    /// follows it, or it ends a group that ends with one. The separator is
    /// the member's own, or a copy of another. When no revision has one to
    /// copy, it is written: a member that gains a sibling gains a
    /// separator, as it would in the tree.
    fn separate(&mut self) {
        let Some(group) = self.siblings.last_mut() else { return };
        let Some(slot) = group.slot.take() else { return };
        let piece =
            match slot.own.clone().or_else(|| group.spare.clone()).or_else(|| self.spare.clone()) {
                Some((revision, range)) => MergePiece { revision, range, written: None },
                None if slot.write.2.is_empty() => return,
                None => {
                    let (revision, at, text) = slot.write;
                    MergePiece { revision, range: at..at, written: Some(text) }
                }
            };
        let length = piece.len();
        self.outcome.pieces.insert(slot.piece, piece);
        self.length += length;
        if self.seal != usize::MAX && self.seal >= slot.piece {
            self.seal += 1;
        }
        for (index, conflict) in self.outcome.conflicts.iter_mut().enumerate() {
            if slot.conflict == Some(index) {
                conflict.output_range.end += length;
            } else if conflict.output_range.start >= slot.offset {
                conflict.output_range.start += length;
                conflict.output_range.end += length;
            }
        }
        for other in &mut self.siblings {
            if let Some(open) = &mut other.slot
                && open.offset >= slot.offset
            {
                open.piece += 1;
                open.offset += length;
            }
        }
    }

    /// A member of a separated group was emitted: the member before it gets
    /// its separator, and what follows this one on its line is emitted
    /// without one, which waits for the next member. A conflict that ends
    /// where the member does holds the rest of the member's line too:
    /// `conflicts` is how many conflicts there were before the member, and
    /// `ends` is where the member ends in each revision, without and with
    /// its tail.
    fn finish(
        &mut self,
        trail: Option<Trail>,
        conflicts: usize,
        ends: [Option<(usize, usize)>; 3],
    ) {
        let Some(trail) = trail else { return };
        self.separate();
        let content_end = self.length;
        self.emit(trail.revision, trail.start..trail.separator.start);
        let mut slot = Slot {
            piece: self.outcome.pieces.len(),
            offset: self.length,
            own: (!trail.separator.is_empty()).then(|| (trail.revision, trail.separator.clone())),
            write: (trail.revision, trail.separator.start, trail.text),
            conflict: None,
        };
        self.seal = slot.piece;
        self.emit(trail.revision, trail.separator.end..trail.end);
        let last = self.outcome.conflicts.len().wrapping_sub(1);
        if self.outcome.conflicts.len() > conflicts
            && let Some(conflict) = self.outcome.conflicts.last_mut()
            && conflict.output_range.end == content_end
        {
            conflict.output_range.end = self.length;
            slot.conflict = Some(last);
            for (side, end) in
                [&mut conflict.base, &mut conflict.ours, &mut conflict.theirs].into_iter().zip(ends)
            {
                if let (Some(range), Some((content, tail))) = (side.last_mut(), end)
                    && range.end == content
                {
                    range.end = tail;
                }
            }
        }
        if let Some(group) = self.siblings.last_mut() {
            group.slot = Some(slot);
        }
    }

    /// Where an item ends, without and with its tail.
    fn ends_of(item: Option<&Item<'a>>) -> Option<(usize, usize)> {
        item.map(|item| (item.node.range.end, item.node.tail_end()))
    }

    fn decide(&mut self, path: &str, level: &str, child: &str, rule: &'static str) {
        self.outcome.decisions.push(MergeDecision {
            path: path.to_string(),
            level: level.to_string(),
            child: child.trim().to_string(),
            rule,
        });
    }

    /// Record a conflict and emit `stand_in` in its place.
    fn conflict(
        &mut self,
        path: &str,
        level: &str,
        kind: MergeConflictKind,
        stand_in: &[(SourceRevision, Range<usize>)],
        sides: Sides,
    ) {
        let start = self.length;
        for (revision, range) in stand_in {
            self.emit(*revision, range.clone());
        }
        self.outcome.conflicts.push(ScopedConflict {
            path: path.to_string(),
            level: level.to_string(),
            kind,
            output_range: start..self.length,
            base: sides.base,
            ours: sides.ours,
            theirs: sides.theirs,
        });
    }

    fn children(
        &self,
        revision: SourceRevision,
        node: &MergeNode,
        match_inline_edges: bool,
    ) -> Option<Children<'a>> {
        let source = self.sources.of(revision);
        let (level, order, nodes) = match &node.shape {
            MergeShape::Atom => return None,
            MergeShape::Text => {
                let mut nodes = Vec::new();
                let mut at = node.range.start;
                for line in source[node.range.clone()].split_inclusive('\n') {
                    nodes.push(MergeNode {
                        names: Vec::new(),
                        parts: Vec::new(),
                        claims: Vec::new(),
                        heads_section: false,
                        range: at..at + line.len(),
                        key: None,
                        rank: None,
                        lead: None,
                        tail: None,
                        shape: MergeShape::Line,
                    });
                    at += line.len();
                }
                ("lines".to_string(), ChildOrder::Ordered, nodes)
            }
            MergeShape::Line => {
                let text = &source[node.range.clone()];
                let mut nodes = Vec::new();
                let mut start = 0;
                let mut space = None;
                for (index, character) in text.char_indices() {
                    let is_space = character.is_whitespace();
                    if space.is_some_and(|previous| previous != is_space) {
                        nodes.push(start..index);
                        start = index;
                    }
                    space = Some(is_space);
                }
                if start < text.len() {
                    nodes.push(start..text.len());
                }
                let nodes = nodes
                    .into_iter()
                    .map(|range| MergeNode {
                        names: Vec::new(),
                        parts: Vec::new(),
                        claims: Vec::new(),
                        heads_section: false,
                        range: node.range.start + range.start..node.range.start + range.end,
                        key: None,
                        rank: None,
                        lead: None,
                        tail: None,
                        shape: MergeShape::Atom,
                    })
                    .collect();
                ("tokens".to_string(), ChildOrder::Ordered, nodes)
            }
            MergeShape::Group { level, order, children, .. } => {
                let mut children = children.clone();
                if !self.mode.is_three_way() {
                    // Without a base a gap has no history to merge: it stays
                    // with the child below it.
                    for child in &mut children {
                        let gap = child.span().start..child.range.start;
                        if let MergeShape::Group { children: inner, .. } = &mut child.shape
                            && !gap.is_empty()
                        {
                            inner.insert(0, MergeNode::text(gap.clone()));
                        }
                        child.range.start = gap.start;
                        child.lead = None;
                    }
                }
                (level.clone(), *order, children)
            }
        };
        let mut totals = HashMap::<&str, usize>::new();
        for child in &nodes {
            if let Some(key) = &child.key {
                *totals.entry(key.as_str()).or_default() += 1;
            }
        }
        let mut seen = HashMap::<String, usize>::new();
        let mut items = Vec::with_capacity(nodes.len());
        let inline = match_inline_edges && nodes.len() >= 2;
        for (index, child) in nodes.iter().enumerate() {
            let (id, label) = match &child.key {
                Some(key) => {
                    let occurrence = seen.entry(key.clone()).or_default();
                    *occurrence += 1;
                    let shown = unconditioned(key);
                    let label = if totals[key.as_str()] > 1 {
                        format!("{shown}#{occurrence}")
                    } else {
                        shown.to_owned()
                    };
                    (Some(format!("{key}#{occurrence}")), Some(label))
                }
                None => (None, None),
            };
            // The delimiters bound the run of members even when the space
            // next to them changes as an empty group gains its first member.
            let inline_edge =
                if inline && child.tail.is_none() && matches!(child.shape, MergeShape::Text) {
                    match index {
                        0 => Some(InlineEdge::Opening),
                        last if last + 1 == nodes.len() => Some(InlineEdge::Closing),
                        _ => None,
                    }
                } else {
                    None
                };
            items.push(Item {
                text: &source[child.range.clone()],
                node: child.clone(),
                id,
                label,
                inline_edge,
            });
        }
        // Blank lines that end a group of keyed children are a gap with no
        // child below it, not a child.
        let mut end = node.range.end..node.range.end;
        if self.mode.is_three_way()
            && matches!(node.shape, MergeShape::Group { .. })
            && items.len() > 1
            && items.last().is_some_and(|last| last.id.is_none() && last.text.trim().is_empty())
            && items[items.len() - 2].id.is_some()
        {
            end = items.pop().expect("a last child").node.range;
        }
        Some(Children { level, order, items, end })
    }

    /// The walk at one node. `level` names the group the node is a child of.
    fn node(
        &mut self,
        path: &str,
        level: &str,
        base: Option<&MergeNode>,
        ours: Option<&MergeNode>,
        theirs: Option<&MergeNode>,
    ) {
        use SourceRevision::{Base, Ours, Theirs};
        let two_way = !self.mode.is_three_way();
        match (base, ours, theirs) {
            (_, None, None) => {}
            (_, Some(ours), Some(theirs)) if self.text(Ours, ours) == self.text(Theirs, theirs) => {
                self.emit(Ours, ours.range.clone());
            }
            (Some(base), Some(ours), Some(theirs))
                if self.text(Base, base) == self.text(Ours, ours) =>
            {
                self.decide(path, level, self.text(Base, base), "changed_in_theirs");
                self.emit(Theirs, theirs.range.clone());
            }
            (Some(base), Some(ours), Some(theirs))
                if self.text(Base, base) == self.text(Theirs, theirs) =>
            {
                self.decide(path, level, self.text(Base, base), "changed_in_ours");
                self.emit(Ours, ours.range.clone());
            }
            (base, Some(ours), Some(theirs)) => {
                let match_inline_edges = !two_way
                    && [base, Some(ours), Some(theirs)]
                        .into_iter()
                        .flatten()
                        .all(|node| matches!(node.shape, MergeShape::Group { inline: true, .. }));
                let groups = (
                    base.map(|base| self.children(Base, base, match_inline_edges)),
                    self.children(Ours, ours, match_inline_edges),
                    self.children(Theirs, theirs, match_inline_edges),
                );
                match groups {
                    (base_group, Some(ours_group), Some(theirs_group))
                        if ours_group.level == theirs_group.level
                            && base_group.as_ref().is_none_or(|group| {
                                group.as_ref().is_some_and(|base| base.level == ours_group.level)
                            }) =>
                    {
                        let shown =
                            base.map_or(self.text(Ours, ours), |base| self.text(Base, base));
                        // A conflict is never smaller than a line: a line whose
                        // tokens conflict is itself the conflict.
                        // Nor is it smaller than a group its line holds.
                        let inline = !two_way
                            && matches!(ours.shape, MergeShape::Group { inline: true, .. });
                        let line = (inline || matches!(ours.shape, MergeShape::Line)).then(|| {
                            (
                                self.outcome.pieces.len(),
                                self.outcome.pieces.last().cloned(),
                                self.length,
                                self.outcome.conflicts.len(),
                                self.outcome.decisions.len(),
                            )
                        });
                        self.decide(path, level, shown, "descend");
                        let base_group = base_group.flatten();
                        self.ends = Some([
                            base_group.as_ref().map_or(0..0, |group| group.end.clone()),
                            ours_group.end.clone(),
                            theirs_group.end.clone(),
                        ]);
                        let base_items = base_group.map(|group| group.items).unwrap_or_default();
                        self.group(
                            path,
                            plain_level(&ours_group.level),
                            ours_group.order,
                            &base_items,
                            &ours_group.items,
                            &theirs_group.items,
                        );
                        // Nor is a line mixed from two sides without a base:
                        // it is the preferred side's line, whole.
                        if let Some((pieces, last, length, _, decisions)) = line.clone()
                            && two_way
                        {
                            let (side, kept) = if matches!(
                                self.mode,
                                MergeMode::TwoWay { prefer_template: true, .. }
                            ) {
                                (Theirs, theirs)
                            } else {
                                (Ours, ours)
                            };
                            if self.emitted_bytes_since(length) != self.text(side, kept).as_bytes()
                            {
                                self.outcome.pieces.truncate(pieces);
                                if let (Some(held), Some(last)) =
                                    (self.outcome.pieces.last_mut(), last)
                                {
                                    *held = last;
                                }
                                self.length = length;
                                self.outcome.decisions.truncate(decisions);
                                self.prefer(path, level, ours, theirs);
                            }
                        } else if let Some((pieces, last, length, conflicts, decisions)) = line
                            && self.outcome.conflicts.len() > conflicts
                        {
                            self.outcome.pieces.truncate(pieces);
                            if let (Some(kept), Some(last)) = (self.outcome.pieces.last_mut(), last)
                            {
                                *kept = last;
                            }
                            self.length = length;
                            self.outcome.conflicts.truncate(conflicts);
                            self.outcome.decisions.truncate(decisions);
                            self.conflict(
                                path,
                                level,
                                MergeConflictKind::EditEdit,
                                &[(Ours, ours.range.clone())],
                                Sides {
                                    base: regions(base),
                                    ours: regions([ours]),
                                    theirs: regions([theirs]),
                                },
                            );
                        }
                    }
                    (_, Some(ours_group), Some(theirs_group))
                        if matches!(
                            self.mode,
                            MergeMode::TwoWay { prefer_template: false, .. }
                        ) && plain_level(&ours_group.level) == "entries"
                            && plain_level(&theirs_group.level) == "entries"
                            && let Some(undashed) = self.without_dash(theirs) =>
                    {
                        // Two sequence items that open with different
                        // entries: the destination keeps its dash, and the
                        // template's entries go below it.
                        let theirs_group = self
                            .children(Theirs, &undashed, match_inline_edges)
                            .expect("a group without its dash is a group");
                        self.decide(path, level, self.text(Ours, ours), "descend");
                        self.group(
                            path,
                            "entries",
                            ours_group.order,
                            &[],
                            &ours_group.items,
                            &theirs_group.items,
                        );
                    }
                    _ if two_way => {
                        self.prefer(path, level, ours, theirs);
                    }
                    (Some(Some(base_group)), Some(ours_group), Some(theirs_group))
                        if plain_level(&base_group.level) == plain_level(&ours_group.level)
                            && plain_level(&base_group.level)
                                == plain_level(&theirs_group.level) =>
                    {
                        // One group written in ways that cannot be matched
                        // child by child: its lines still can.
                        let lines = |node: &MergeNode| MergeNode::text(node.range.clone());
                        let base = base.map(lines);
                        self.node(
                            path,
                            level,
                            base.as_ref(),
                            Some(&lines(ours)),
                            Some(&lines(theirs)),
                        );
                    }
                    _ => self.conflict(
                        path,
                        level,
                        MergeConflictKind::EditEdit,
                        &[(Ours, ours.range.clone())],
                        Sides {
                            base: regions(base),
                            ours: regions([ours]),
                            theirs: regions([theirs]),
                        },
                    ),
                }
            }
            (Some(base), Some(kept), None) | (Some(base), None, Some(kept)) => {
                let revision = if ours.is_some() { Ours } else { Theirs };
                if ours.is_none() && self.mode.keeps_ours() {
                    self.decide(path, level, self.text(Base, base), "deleted_in_ours");
                } else if self.text(Base, base) != self.text(revision, kept) {
                    let (ours, theirs) = (regions(ours), regions(theirs));
                    self.conflict(
                        path,
                        level,
                        MergeConflictKind::DeleteEdit,
                        &[(revision, kept.range.clone())],
                        Sides { base: regions([base]), ours, theirs },
                    );
                }
            }
            (None, Some(ours), None) => {
                let rule = if two_way { "destination_only_kept" } else { "added_in_ours" };
                self.decide(path, level, self.text(Ours, ours), rule);
                self.emit(Ours, ours.range.clone());
            }
            (None, None, Some(theirs)) => {
                if let MergeMode::TwoWay { add_template_only: false, .. } = self.mode
                    && !theirs.heads_section
                {
                    return;
                }
                let rule = if two_way { "template_only_added" } else { "added_in_theirs" };
                self.decide(path, level, self.text(Theirs, theirs), rule);
                self.emit_added(path, level, theirs);
            }
        }
    }

    /// Two present nodes differ and cannot be walked further: the configured
    /// preference decides, here and no wider.
    fn prefer(&mut self, path: &str, level: &str, ours: &MergeNode, theirs: &MergeNode) {
        let child = self.text(SourceRevision::Theirs, theirs);
        if matches!(self.mode, MergeMode::TwoWay { prefer_template: true, .. }) {
            self.decide(path, level, child, "preference_template");
            self.emit(SourceRevision::Theirs, theirs.range.clone());
        } else {
            self.decide(path, level, child, "preference_destination");
            self.emit(SourceRevision::Ours, ours.range.clone());
        }
    }

    /// One gap out of the three revisions' gaps for one controller: the
    /// side that changed it decides, and ours when both did.
    fn gap_of(
        &self,
        gap: impl Fn(SourceRevision) -> Option<Range<usize>>,
    ) -> Option<(SourceRevision, Range<usize>)> {
        use SourceRevision::{Base, Ours, Theirs};
        let text = |revision, range: &Range<usize>| &self.sources.of(revision)[range.clone()];
        let chosen = match (gap(Base), gap(Ours), gap(Theirs)) {
            (Some(base), Some(ours), Some(theirs))
                if text(Base, &base) == text(Ours, &ours)
                    && text(Ours, &ours) != text(Theirs, &theirs) =>
            {
                (Theirs, theirs)
            }
            (_, Some(ours), _) => (Ours, ours),
            (_, None, Some(theirs)) => (Theirs, theirs),
            _ => return None,
        };
        (!chosen.1.is_empty()).then_some(chosen)
    }

    /// Emit the gap above `item`: the one the child emitted before it kept
    /// from a removed sibling, or else its own, or else the gap that followed
    /// the child before it where one side alone added that child.
    fn boundary(&mut self, item: &Item<'a>) {
        use SourceRevision::{Base, Ours, Theirs};
        let (Some(group), Some(id)) = (self.siblings.last(), item.id.as_deref()) else {
            return;
        };
        // A gap separates two children. The first child the group emits
        // has one only where it is the first child of its revision.
        let first = group.previous.is_none() && !group.emitted;
        let kept = group
            .previous
            .as_deref()
            .and_then(|above| self.gap_of(|revision| group.kept_below(revision, above)));
        let own = |revision| {
            let gap = group.own(revision, id)?;
            Some(if first && group.at(revision, id) != Some(0) { 0..0 } else { gap })
        };
        let gap = kept.or_else(|| self.gap_of(own)).or_else(|| {
            let above = group.previous.as_deref()?;
            if group.at(Base, above).is_some() {
                return None;
            }
            let revision = match (group.at(Ours, above), group.at(Theirs, above)) {
                (Some(_), None) => Ours,
                (None, Some(_)) => Theirs,
                _ => return None,
            };
            let below = group.of(revision).get(group.at(revision, above)? + 1)?;
            let gap = below.gap.clone()?;
            (below.id.as_deref() != Some(id)).then_some((revision, gap))
        });
        if let Some((revision, range)) = gap {
            self.emit(revision, range);
        }
    }

    /// Emit a child of a group with the gap above it. The gap is not kept
    /// when the child turns out to emit nothing.
    fn member(
        &mut self,
        item: &Item<'a>,
        trail: Option<Trail>,
        ends: [Option<(usize, usize)>; 3],
        emit: impl FnOnce(&mut Self),
    ) {
        let mark = (
            self.outcome.pieces.len(),
            self.outcome.pieces.last().cloned(),
            self.length,
            self.outcome.conflicts.len(),
        );
        self.boundary(item);
        if item.inline_edge.is_none()
            && item.node.tail.is_none()
            && self.siblings.last().is_some_and(|group| group.emitted)
        {
            if ends[1].is_some() {
                self.begin_line(SourceRevision::Ours, item.node.range.start);
            } else if ends[2].is_some() {
                self.begin_line(SourceRevision::Theirs, item.node.range.start);
            }
        }
        let after_gap = self.length;
        emit(self);
        if self.length == after_gap && self.outcome.conflicts.len() == mark.3 {
            self.outcome.pieces.truncate(mark.0);
            if let (Some(held), Some(last)) = (self.outcome.pieces.last_mut(), mark.1) {
                *held = last;
            }
            self.length = mark.2;
        } else {
            if let Some(group) = self.siblings.last_mut() {
                group.previous = item.id.clone();
                group.emitted = true;
            }
            self.finish(trail, mark.3, ends);
        }
    }

    /// A run of children emitted as one: the gap above it, then nothing of
    /// the run's is a gap to place.
    fn run_boundary(&mut self, items: &[Item<'a>]) {
        if let Some(first) = items.first() {
            self.boundary(first);
        }
        if let Some(group) = self.siblings.last_mut() {
            group.previous = items.last().and_then(|item| item.id.clone());
        }
    }

    fn child_path(path: &str, item: &Item<'_>) -> String {
        match &item.label {
            Some(label) => format!("{path}/{label}"),
            None => path.to_string(),
        }
    }

    fn child(
        &mut self,
        path: &str,
        level: &str,
        base: Option<&Item<'a>>,
        ours: Option<&Item<'a>>,
        theirs: Option<&Item<'a>>,
    ) {
        let named = ours.or(theirs).or(base).expect("a child comes from a revision");
        let twin = match (base, ours, theirs, ours.and_then(|item| item.id.as_ref())) {
            (None, Some(_), None, Some(id)) => {
                self.added_twice.remove(&(path.to_string(), id.clone()))
            }
            _ => None,
        };
        let theirs = theirs.or(twin.as_ref());
        let path = Self::child_path(path, named);
        if base.is_some() && ours.is_some() != theirs.is_some() {
            // One side removed the child. Its gap goes with it, and stays
            // with it inside the conflict when the other side changed it.
            let whole = |item: &Item<'a>| MergeNode {
                names: Vec::new(),
                parts: Vec::new(),
                claims: Vec::new(),
                heads_section: false,
                range: item.node.span(),
                lead: None,
                ..item.node.clone()
            };
            let kept = ours.or(theirs).expect("one side kept the child");
            if base.is_some_and(|base| base.text == kept.text) {
                return;
            }
            let (before, conflicts) = (self.length, self.outcome.conflicts.len());
            let trail = self.trail(None, ours, theirs);
            let ends = [Self::ends_of(base), Self::ends_of(ours), Self::ends_of(theirs)];
            let (base, ours, theirs) = (base.map(whole), ours.map(whole), theirs.map(whole));
            self.node(&path, level, base.as_ref(), ours.as_ref(), theirs.as_ref());
            if self.length > before {
                if let Some(group) = self.siblings.last_mut() {
                    group.previous = named.id.clone();
                }
                self.finish(trail, conflicts, ends);
            }
            return;
        }
        let trail = self.trail(base, ours, theirs);
        let ends = [Self::ends_of(base), Self::ends_of(ours), Self::ends_of(theirs)];
        self.member(named, trail, ends, |walk| {
            walk.node(
                &path,
                level,
                base.map(|item| &item.node),
                ours.map(|item| &item.node),
                theirs.map(|item| &item.node),
            );
        });
    }

    /// Merge one child group.
    fn group(
        &mut self,
        path: &str,
        level: &str,
        order: ChildOrder,
        base: &[Item<'a>],
        ours: &[Item<'a>],
        theirs: &[Item<'a>],
    ) {
        use SourceRevision::{Base, Ours, Theirs};
        let sides = [(Ours, ours), (Theirs, theirs), (Base, base)];
        let separator = |item: &Item<'a>| {
            item.node
                .tail
                .as_ref()
                .map(|tail| tail.separator.clone())
                .filter(|range| !range.is_empty())
        };
        // A copied separator brings the space that follows it on a line the
        // members share.
        let spare = |revision: SourceRevision, item: &Item<'a>| {
            let (found, tail) = (separator(item)?, item.node.tail.as_ref()?);
            let rest = &self.sources.of(revision)[found.end..tail.end];
            let spaced = !rest.is_empty() && rest.bytes().all(|byte| byte == b' ' || byte == b'\t');
            Some(found.start..if spaced { tail.end } else { found.end })
        };
        let mut copied = sides;
        if !self.mode.is_three_way() {
            // The destination's bytes are each kept once: the template's
            // separator is the one to copy.
            copied.swap(0, 1);
        }
        let spare = copied.iter().find_map(|(revision, items)| {
            Some((*revision, items.iter().find_map(|item| spare(*revision, item))?))
        });
        let indent = (level == "entries" && spare.is_none())
            .then(|| Self::group_indent(self.sources.ours, ours))
            .flatten();
        self.siblings.push(Siblings {
            base: Siblings::members(base),
            ours: Siblings::members(ours),
            theirs: Siblings::members(theirs),
            previous: None,
            emitted: false,
            slot: None,
            spare,
            trailing: sides[..2]
                .iter()
                .find_map(|(_, items)| items.iter().rev().find(|item| item.node.tail.is_some()))
                .is_some_and(|last| separator(last).is_some()),
            indent,
        });
        let ends = self.ends.take();
        self.members(path, level, order, base, ours, theirs);
        if self.siblings.last().is_some_and(|group| group.trailing) {
            self.separate();
        }
        if let (Some(ends), Some(group)) = (ends, self.siblings.last()) {
            // What follows the last child in each revision: the gap that
            // ends the group, or the gap above a child that is not kept. The
            // group ends with a gap only when the side that decides ends so.
            let end = |revision| match revision {
                Base => ends[0].clone(),
                Ours => ends[1].clone(),
                Theirs => ends[2].clone(),
            };
            let after = |revision| -> Option<(Range<usize>, bool)> {
                let members = group.of(revision);
                match group.previous.as_deref() {
                    Some(last) => match members.get(group.at(revision, last)? + 1) {
                        Some(below) => Some((below.gap.clone().unwrap_or(0..0), false)),
                        None => Some((end(revision), true)),
                    },
                    None => Some((end(revision), true)),
                }
            };
            let chosen = self.gap_of(|revision| after(revision).map(|(gap, _)| gap));
            if let Some((revision, gap)) = chosen
                && after(revision).is_some_and(|(_, ends)| ends)
            {
                self.emit(revision, gap);
            }
        }
        self.siblings.pop();
    }

    fn members(
        &mut self,
        path: &str,
        level: &str,
        order: ChildOrder,
        base: &[Item<'a>],
        ours: &[Item<'a>],
        theirs: &[Item<'a>],
    ) {
        if !self.mode.is_three_way() {
            return self.two_way(path, level, ours, theirs);
        }
        if base.is_empty() {
            return self.without_base(path, level, order, ours, theirs);
        }
        if order == ChildOrder::Unordered
            && [base, ours, theirs].iter().all(|side| side.iter().all(|item| item.id.is_some()))
        {
            return self.by_identity(path, level, base, ours, theirs);
        }
        // A keyed child both sides added is one child, wherever each side put
        // it: it stays where ours has it and is merged with theirs' there.
        let twin = |item: &Item<'a>| {
            item.id.as_ref()?;
            if base.iter().any(|kept| kept.id == item.id) {
                return None;
            }
            ours.iter().find(|added| added.id == item.id)
        };
        let once: Vec<Item<'a>>;
        let theirs = if theirs.iter().any(|item| twin(item).is_some()) {
            for item in theirs {
                if let (Some(added), Some(id)) = (twin(item), &item.id)
                    && !added.same(item)
                {
                    self.added_twice.insert((path.to_string(), id.clone()), item.clone());
                }
            }
            once = theirs.iter().filter(|item| twin(item).is_none()).cloned().collect();
            &once[..]
        } else {
            theirs
        };
        let in_ours = matched(base, ours);
        let in_theirs = matched(base, theirs);
        let (mut base_at, mut ours_at, mut theirs_at) = (0, 0, 0);
        loop {
            // The next base child both sides kept bounds the run to resolve.
            let stable = (base_at..base.len()).find_map(|index| {
                let (ours_index, theirs_index) = (in_ours[index]?, in_theirs[index]?);
                (ours_index >= ours_at && theirs_index >= theirs_at).then_some((
                    index,
                    ours_index,
                    theirs_index,
                ))
            });
            let (base_to, ours_to, theirs_to) =
                stable.unwrap_or((base.len(), ours.len(), theirs.len()));
            self.run(
                path,
                level,
                order,
                &base[base_at..base_to],
                &ours[ours_at..ours_to],
                &theirs[theirs_at..theirs_to],
            );
            if stable.is_none() {
                break;
            }
            self.child(
                path,
                level,
                Some(&base[base_to]),
                Some(&ours[ours_to]),
                Some(&theirs[theirs_to]),
            );
            (base_at, ours_at, theirs_at) = (base_to + 1, ours_to + 1, theirs_to + 1);
        }
    }

    /// Merge a group whose children are all keyed and whose order carries no
    /// meaning: a child is the same child wherever each side has it.
    ///
    /// The children every revision holds are cut into stretches each revision
    /// keeps together. A stretch has ours' order, or theirs' when ours kept
    /// the base's. What one side alone holds follows the sibling before it
    /// there, ours' before theirs'.
    fn by_identity(
        &mut self,
        path: &str,
        level: &str,
        base: &[Item<'a>],
        ours: &[Item<'a>],
        theirs: &[Item<'a>],
    ) {
        let find = |items: &'_ [Item<'a>], id: &Option<String>| {
            items.iter().position(|item| &item.id == id)
        };
        let has = |items: &[Item<'a>], item: &Item<'a>| find(items, &item.id).is_some();
        let shared = |from: &[Item<'a>]| {
            from.iter()
                .filter(|item| has(base, item) && has(ours, item) && has(theirs, item))
                .map(|item| item.id.clone())
                .collect::<Vec<_>>()
        };
        let (in_base, in_ours, in_theirs) = (shared(base), shared(ours), shared(theirs));
        let mut order: Vec<Option<String>> = Vec::with_capacity(in_base.len());
        let mut start = 0;
        for end in 1..=in_base.len() {
            let same_set = |side: &[Option<String>]| {
                in_base[start..end].iter().all(|id| side[start..end].contains(id))
            };
            if same_set(&in_ours) && same_set(&in_theirs) {
                let stretch = if in_ours[start..end] == in_base[start..end] {
                    &in_theirs[start..end]
                } else {
                    &in_ours[start..end]
                };
                order.extend(stretch.iter().cloned());
                start = end;
            }
        }
        let mut sequence: Vec<(Option<String>, bool, Option<u8>)> = order
            .into_iter()
            .map(|id| {
                let rank = find(ours, &id)
                    .and_then(|i| ours[i].node.rank)
                    .or_else(|| find(theirs, &id).and_then(|i| theirs[i].node.rank));
                (id, true, rank)
            })
            .collect();
        for (side, mine) in [(ours, true), (theirs, false)] {
            let mut above: Option<&Option<String>> = None;
            for item in side {
                if sequence.iter().any(|(id, _, _)| id == &item.id) {
                    above = Some(&item.id);
                    continue;
                }
                let mut at = above
                    .and_then(|above| sequence.iter().position(|(id, _, _)| id == above))
                    .map_or(0, |at| at + 1);
                // Ours comes first where both sides put something of compatible rank.
                while !mine
                    && sequence.get(at).is_some_and(|(_, shared, other_rank)| {
                        !shared
                            && item
                                .node
                                .rank
                                .is_none_or(|rank| other_rank.is_none_or(|other| other <= rank))
                    })
                {
                    at += 1;
                }
                if let Some(rank) = item.node.rank {
                    let after = sequence
                        .iter()
                        .rposition(|(_, _, other)| other.is_some_and(|other| other < rank))
                        .map_or(0, |last| last + 1);
                    let before = sequence
                        .iter()
                        .position(|(_, _, other)| other.is_some_and(|other| other > rank))
                        .unwrap_or(sequence.len());
                    let ordered = !sequence[before..]
                        .iter()
                        .any(|(_, _, other)| other.is_some_and(|other| other <= rank));
                    if after <= before && ordered {
                        at = at.clamp(after, before);
                    }
                }
                sequence.insert(at, (item.id.clone(), false, item.node.rank));
                above = Some(&item.id);
            }
        }
        for (id, _, _) in &sequence {
            let base = find(base, id).map(|index| &base[index]);
            let ours = find(ours, id).map(|index| &ours[index]);
            let theirs = find(theirs, id).map(|index| &theirs[index]);
            self.child(path, level, base, ours, theirs);
        }
    }

    /// Resolve the children between two children every revision kept.
    fn run(
        &mut self,
        path: &str,
        level: &str,
        order: ChildOrder,
        base: &[Item<'a>],
        ours: &[Item<'a>],
        theirs: &[Item<'a>],
    ) {
        use SourceRevision::{Ours, Theirs};
        let same = |left: &[Item<'a>], right: &[Item<'a>]| {
            left.len() == right.len() && left.iter().zip(right).all(|(a, b)| a.same(b))
        };
        if same(ours, theirs) || same(theirs, base) {
            if !same(ours, base) {
                self.changed(path, level, base, ours, "changed_in_ours", "added_in_ours");
            }
            for item in ours {
                let twin = item.id.as_ref().is_some_and(|id| {
                    self.added_twice.contains_key(&(path.to_string(), id.clone()))
                });
                if twin {
                    self.child(path, level, None, Some(item), None);
                } else {
                    let ends = [None, Self::ends_of(Some(item)), None];
                    self.member(item, Self::trail_of(Ours, item), ends, |walk| {
                        walk.emit(Ours, item.node.range.clone());
                    });
                }
            }
        } else if same(ours, base) {
            self.changed(path, level, base, theirs, "changed_in_theirs", "added_in_theirs");
            for item in theirs {
                let ends = [None, None, Self::ends_of(Some(item))];
                self.member(item, Self::trail_of(Theirs, item), ends, |walk| {
                    walk.emit_added(path, level, &item.node);
                });
            }
        } else if base.is_empty() {
            self.without_base(path, level, order, ours, theirs);
        } else if [base, ours, theirs].iter().all(|side| side.iter().all(|item| item.id.is_some()))
        {
            self.keyed_run(path, level, order, base, ours, theirs);
        } else if ours.is_empty()
            && self.mode.keeps_ours()
            && (matches!(level, "lines" | "tokens")
                || (level != "elements"
                    && theirs.len() <= base.len()
                    && !theirs.iter().any(|item| base.iter().any(|old| old.same_identity(item)))))
        {
            // Theirs only reworded what ours removed.
            self.changed(path, level, base, ours, "deleted_in_ours", "added_in_ours");
        } else if !(self.mode.keeps_ours()
            && level == "elements"
            && base.iter().any(|item| !matches!(item.node.shape, MergeShape::Group { .. })))
            && base.len() == ours.len()
            && base.len() == theirs.len()
            && (0..base.len())
                .all(|index| base[index].id == ours[index].id && base[index].id == theirs[index].id)
        {
            for index in 0..base.len() {
                self.child(
                    path,
                    level,
                    Some(&base[index]),
                    Some(&ours[index]),
                    Some(&theirs[index]),
                );
            }
        } else if self.mode.keeps_ours()
            && !matches!(level, "lines" | "tokens")
            && (level == "elements" || only_removed(base, ours) || only_removed(base, theirs))
        {
            if level == "elements"
                && list_items(base).1.iter().all(|item| *item == ListItem::NoItem)
            {
                // The brackets of a list that was empty.
                return self.without_base(path, level, order, ours, theirs);
            }
            // A child one side removed says nothing about its neighbours. A
            // side that added nothing here leaves no order to decide.
            let [base, ours, theirs] = [base, ours, theirs].map(known_by_value);
            self.keyed_run(path, level, order, &base, &ours, &theirs);
        } else if level != "lines" && level != "tokens" {
            // The run cannot be resolved child by child. Its children hide
            // the lines both sides kept, so the run is walked as text.
            let lines = |walk: &Self, revision: SourceRevision, items: &[Item<'a>]| {
                let (Some(first), Some(last)) = (items.first(), items.last()) else {
                    return Vec::new();
                };
                let text = MergeNode::text(first.node.span().start..last.node.tail_end());
                walk.children(revision, &text, false).map(|group| group.items).unwrap_or_default()
            };
            let before = self.length;
            let (base, ours, theirs) = (
                lines(self, SourceRevision::Base, base),
                lines(self, Ours, ours),
                lines(self, Theirs, theirs),
            );
            self.group(path, "lines", ChildOrder::Ordered, &base, &ours, &theirs);
            if let Some(group) = self.siblings.last_mut() {
                group.previous = None;
            }
            // The lines hold their own separators; the member above them
            // is followed by what they kept.
            if self.length > before {
                self.separate();
            }
        } else {
            let (kind, side, items) = if ours.is_empty() {
                (MergeConflictKind::DeleteEdit, Theirs, theirs)
            } else if theirs.is_empty() {
                (MergeConflictKind::DeleteEdit, Ours, ours)
            } else {
                (MergeConflictKind::EditEdit, Ours, ours)
            };
            self.run_boundary(items);
            let stand_in = Self::spans(side, items);
            let of = |items: &[Item<'a>]| regions(items.iter().map(|item| &item.node));
            let sides = Sides { base: of(base), ours: of(ours), theirs: of(theirs) };
            self.stand_in(path, level, kind, side, items, &stand_in, sides);
        }
    }

    /// The ranges of a run of children: each with the gap above it, but for
    /// the first, whose gap is placed by the group.
    ///
    /// Each but the last runs through its tail, separator and all: the
    /// revision has a member after it. The last one's tail is the group's
    /// to place.
    fn spans(revision: SourceRevision, items: &[Item<'a>]) -> Vec<(SourceRevision, Range<usize>)> {
        items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let start = if index == 0 { item.node.range.start } else { item.node.span().start };
                let end = if index + 1 == items.len() {
                    item.node.range.end
                } else {
                    item.node.tail_end()
                };
                (revision, start..end)
            })
            .collect()
    }

    /// Record a conflict over a run of children with `items` of `revision`
    /// standing in for it.
    #[allow(clippy::too_many_arguments)]
    fn stand_in(
        &mut self,
        path: &str,
        level: &str,
        kind: MergeConflictKind,
        revision: SourceRevision,
        items: &[Item<'a>],
        stand_in: &[(SourceRevision, Range<usize>)],
        sides: Sides,
    ) {
        let conflicts = self.outcome.conflicts.len();
        self.conflict(path, level, kind, stand_in, sides);
        if let Some(last) = items.last() {
            self.finish(Self::trail_of(revision, last), conflicts, [None, None, None]);
        }
    }

    /// Record what one side did to a run the other side left alone.
    fn changed(
        &mut self,
        path: &str,
        level: &str,
        base: &[Item<'a>],
        side: &[Item<'a>],
        changed: &'static str,
        added: &'static str,
    ) {
        if base.is_empty() {
            for item in side {
                let path = Self::child_path(path, item);
                self.decide(&path, level, item.text, added);
            }
        } else {
            for item in base {
                let path = Self::child_path(path, item);
                self.decide(&path, level, item.text, changed);
            }
        }
    }

    /// Whether the caller keeps both sides' different additions at one
    /// place of a group at `level`. A text's lines and a line's tokens are
    /// not a group a profile declares: they conflict.
    fn keeps_both(&self, level: &str) -> bool {
        self.mode.keeps_both() && level != "lines" && level != "tokens"
    }

    /// A run of keyed children only: each identity is resolved on its own.
    fn keyed_run(
        &mut self,
        path: &str,
        level: &str,
        order: ChildOrder,
        base: &[Item<'a>],
        ours: &[Item<'a>],
        theirs: &[Item<'a>],
    ) {
        let find = |items: &'_ [Item<'a>], id: &Option<String>| {
            items.iter().position(|item| &item.id == id)
        };
        let added = |item: &Item<'a>, other: &[Item<'a>]| {
            find(base, &item.id).is_none() && find(other, &item.id).is_none()
        };
        // Both sides add different children to an ordered run: their order is
        // undecided, so the additions are the conflict.
        let undecided = order == ChildOrder::Ordered
            && !self.keeps_both(level)
            && ours.iter().any(|item| added(item, theirs))
            && theirs.iter().any(|item| added(item, ours));
        for item in ours {
            if undecided && added(item, theirs) {
                continue;
            }
            let base_item = find(base, &item.id).map(|index| &base[index]);
            let theirs_item = find(theirs, &item.id).map(|index| &theirs[index]);
            self.child(path, level, base_item, Some(item), theirs_item);
        }
        let mut theirs_only = Vec::new();
        for item in theirs {
            if find(ours, &item.id).is_some() {
                continue;
            }
            match find(base, &item.id) {
                Some(index) => self.child(path, level, Some(&base[index]), None, Some(item)),
                None => theirs_only.push(item),
            }
        }
        // Both sides put items of their own where a list's item stood: ours
        // stand, as they do in a contested spot without a base.
        if self.mode.keeps_ours()
            && level == "elements"
            && ours.iter().any(|item| added(item, theirs))
            && base
                .iter()
                .any(|item| find(ours, &item.id).is_none() && find(theirs, &item.id).is_none())
        {
            for item in theirs_only.drain(..) {
                self.decide(path, level, item.text, "conflict_kept_ours");
            }
        }
        if !undecided {
            for item in theirs_only {
                self.child(path, level, None, None, Some(item));
            }
            return;
        }
        let ours_only = ours.iter().filter(|item| added(item, theirs)).cloned().collect::<Vec<_>>();
        let stand_in = ours_only
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let end = if index + 1 == ours_only.len() {
                    item.node.range.end
                } else {
                    item.node.tail_end()
                };
                (SourceRevision::Ours, item.node.span().start..end)
            })
            .collect::<Vec<_>>();
        let sides = Sides {
            base: Vec::new(),
            ours: regions(ours_only.iter().map(|item| &item.node)),
            theirs: regions(theirs_only.iter().map(|item| &item.node)),
        };
        let kind = MergeConflictKind::InsertInsert;
        self.stand_in(path, level, kind, SourceRevision::Ours, &ours_only, &stand_in, sides);
    }

    /// Merge one child group of a two-way merge. `ours` is the destination
    /// and `theirs` the template.
    ///
    /// The destination's order is kept. A keyed child is paired with the
    /// child of the same identity wherever the other side has it. Between
    /// two children both sides hold, unkeyed children that differ are the
    /// same children changed when there are as many on each side, and are
    /// otherwise the preferred side's alone. An item of a list pairs by its
    /// value wherever it is. A template-only child follows
    /// the paired template sibling before it, once the destination has
    /// reached that sibling and every paired sibling before it.
    fn two_way(&mut self, path: &str, level: &str, ours: &[Item<'a>], theirs: &[Item<'a>]) {
        let MergeMode::TwoWay { prefer_template, add_template_only, add_items } = self.mode else {
            return;
        };
        let list = plain_level(level) == "elements";
        // Without additions a list's items are the destination's, whichever
        // side is preferred. An item both sides hold is still merged.
        let settled = list && !add_items;
        let (prefer_template, add_template_only) =
            (prefer_template && !settled, add_template_only && !settled);
        let lines = (on_lines(self.sources.ours, ours), on_lines(self.sources.theirs, theirs));
        // One side writes the list on one line and the other on several, or
        // the template's is empty: the destination's layout stands.
        let relaid = list && lines.0.is_some() && lines.0 != lines.1;
        let inline = relaid.then(|| theirs.iter().map(Item::inline).collect::<Vec<_>>());
        let theirs = inline.as_deref().unwrap_or(theirs);
        let indent = ours
            .iter()
            .find(|item| item.node.tail.is_some())
            .filter(|_| relaid && lines.0 == Some(true))
            .and_then(|item| Self::line_indent(self.sources.ours, &item.node.range))
            .unwrap_or_default();
        if relaid
            && let Some(group) = self.siblings.last_mut()
            && let Some((_, spare)) = &mut group.spare
            && let Some(separator) = theirs
                .iter()
                .chain(ours)
                .filter_map(|item| item.node.tail.as_ref())
                .find(|tail| tail.separator.start == spare.start)
        {
            spare.end = separator.separator.end;
        }
        let known = list.then(|| (list_items(ours), list_items(theirs)));
        let (ours, ours_items, theirs, theirs_items) = match &known {
            Some((ours, theirs)) => (&*ours.0, &*ours.1, &*theirs.0, &*theirs.1),
            None => (ours, &[][..], theirs, &[][..]),
        };
        let mut pair = matched(ours, theirs);
        let mut paired = vec![false; theirs.len()];
        for at in pair.iter().flatten() {
            paired[*at] = true;
        }
        // Whole runs replaced by the preference, on either side.
        let mut dropped_ours = vec![false; ours.len()];
        let mut dropped_theirs = vec![false; theirs.len()];
        let mut replaces = vec![false; theirs.len()];
        let (mut ours_at, mut theirs_at) = (0, 0);
        // The lines that open the two lists are one line, as are those that
        // close them.
        for (index, at) in [
            delimiter(ours.iter().enumerate(), ours_items)
                .zip(delimiter(theirs.iter().enumerate(), theirs_items)),
            delimiter(ours.iter().enumerate().rev(), ours_items)
                .zip(delimiter(theirs.iter().enumerate().rev(), theirs_items)),
        ]
        .into_iter()
        .flatten()
        {
            if pair[index].is_none() && !paired[at] {
                pair[index] = Some(at);
                paired[at] = true;
            }
        }
        let anchors = pair.clone();
        // A list's item is the same item wherever each side has it.
        let mut elsewhere = (0..theirs_items.len())
            .filter(|at| !paired[*at])
            .filter_map(|at| Some((theirs[at].id.as_deref()?, at)))
            .collect::<HashMap<_, _>>();
        for index in (0..ours_items.len()).filter(|index| anchors[*index].is_none()) {
            if let Some(at) = ours[index].id.as_deref().and_then(|id| elsewhere.remove(id)) {
                pair[index] = Some(at);
                paired[at] = true;
            }
        }
        loop {
            let stable = (ours_at..ours.len())
                .find_map(|index| Some((index, anchors[index].filter(|at| *at >= theirs_at)?)));
            let (ours_to, theirs_to) = stable.unwrap_or((ours.len(), theirs.len()));
            // In a list, items are compared with items, and the comments and
            // delimiters between them with each other.
            for values in if list { &[true, false][..] } else { &[false][..] } {
                let run = |items: &[Item<'a>], kinds: &[ListItem], range: Range<usize>| {
                    range
                        .filter(|index| match kinds.get(*index) {
                            Some(ListItem::Value) => *values,
                            Some(ListItem::NoItem) => !*values,
                            Some(ListItem::Named) => false,
                            None => items[*index].id.is_none(),
                        })
                        .collect::<Vec<_>>()
                };
                let mut ours_run = run(ours, ours_items, ours_at..ours_to);
                let mut theirs_run = run(theirs, theirs_items, theirs_at..theirs_to);
                if list {
                    ours_run.retain(|index| pair[*index].is_none());
                    theirs_run.retain(|at| !paired[*at]);
                }
                if settled {
                    theirs_run.into_iter().for_each(|at| dropped_theirs[at] = true);
                } else if ours_run.len() == theirs_run.len() {
                    for (index, at) in ours_run.into_iter().zip(theirs_run) {
                        pair[index] = Some(at);
                        paired[at] = true;
                    }
                } else if !ours_run.is_empty() && !theirs_run.is_empty() {
                    if prefer_template {
                        ours_run.into_iter().for_each(|index| dropped_ours[index] = true);
                        theirs_run.into_iter().for_each(|at| replaces[at] = true);
                    } else {
                        theirs_run.into_iter().for_each(|at| dropped_theirs[at] = true);
                    }
                }
            }
            // Where the destination has an item of its own, named or not, the
            // template's are not added beside it.
            let own = |items: &[ListItem], range: Range<usize>, taken: &dyn Fn(usize) -> bool| {
                range
                    .filter(|index| !taken(*index))
                    .filter(|index| items.get(*index).is_some_and(|item| *item != ListItem::NoItem))
                    .collect::<Vec<_>>()
            };
            if !prefer_template
                && !own(ours_items, ours_at..ours_to, &|index| pair[index].is_some()).is_empty()
            {
                own(theirs_items, theirs_at..theirs_to, &|at| paired[at])
                    .into_iter()
                    .for_each(|at| dropped_theirs[at] = true);
            }
            let Some((ours_to, theirs_to)) = stable else { break };
            (ours_at, theirs_at) = (ours_to + 1, theirs_to + 1);
        }
        if relaid {
            for at in (0..theirs.len()).filter(|at| theirs_items[*at] == ListItem::NoItem) {
                dropped_theirs[at] = true;
                replaces[at] = false;
            }
            for (index, dropped) in dropped_ours.iter_mut().enumerate() {
                *dropped &= ours_items[index] != ListItem::NoItem;
            }
        }
        // A keyed child that moved is still the same child.
        for (index, item) in ours.iter().enumerate() {
            if pair[index].is_some() || item.id.is_none() {
                continue;
            }
            let found = theirs.iter().position(|other| other.id == item.id);
            if let Some(at) = found.filter(|at| !paired[*at]) {
                pair[index] = Some(at);
                paired[at] = true;
            }
        }

        // A template child that declares what a destination child of another
        // identity does replaces it when the template is preferred, unless
        // the destination's declares more.
        if prefer_template {
            for at in 0..theirs.len() {
                if paired[at] || replaces[at] || theirs[at].node.names.is_empty() {
                    continue;
                }
                let template = &theirs[at].node;
                let mut clashing =
                    (0..ours.len()).filter(|index| ours[*index].node.clashes_with(template));
                if let (Some(index), None) = (clashing.next(), clashing.next())
                    && pair[index].is_none()
                    && !dropped_ours[index]
                    && !ours[index].node.names.is_empty()
                    && ours[index].node.names.iter().all(|name| template.names.contains(name))
                {
                    dropped_ours[index] = true;
                    replaces[at] = true;
                }
            }
        }

        // Template-only children, grouped under the paired sibling before
        // them; `None` holds those before the first.
        let mut groups: Vec<(Option<usize>, Vec<usize>)> = Vec::new();
        let mut anchor = None;
        for at in 0..theirs.len() {
            if paired[at] {
                anchor = Some(at);
            } else if !dropped_theirs[at] {
                match groups.last_mut() {
                    Some((under, group)) if *under == anchor => group.push(at),
                    _ => groups.push((anchor, vec![at])),
                }
            }
        }
        // The output order: the destination's children in their order, each
        // group of template-only children after the sibling it follows.
        let mut order: Vec<(bool, usize)> = Vec::new();
        let mut consumed = vec![false; theirs.len()];
        let mut waiting = 0;
        let mut next_group = 0;
        // Template-only children with no sibling above them go below the
        // text the destination opens with: a comment or inner-doc (such as a
        // shebang) that belongs to no child heads the group, and stays its head.
        let is_opening = |index: usize| {
            pair[index].is_none()
                && (ours[index].id.is_none()
                    || ours[index].node.key.as_deref() == Some("inner-docs"))
        };
        let opening = (0..ours.len())
            .take_while(|index| is_opening(*index))
            .filter(|index| !dropped_ours[*index])
            .count();
        // Nothing goes above the entry that follows a sequence item's dash.
        let dashed = ours.iter().position(|item| item.id.is_some()).filter(|first| {
            level == "entries"
                && Self::dash_end(self.sources.ours, &ours[*first].node.range).is_some()
        });
        let opening = opening.max(dashed.map_or(0, |first| first + 1));
        let mut leading = match groups.first() {
            Some((None, group)) => {
                next_group = 1;
                Some(group)
            }
            _ => None,
        };
        let kept_ours: Vec<usize> = (0..ours.len()).filter(|index| !dropped_ours[*index]).collect();
        let mut active_array_scope: Option<&str> = None;
        for (count, &index) in kept_ours.iter().enumerate() {
            if count == opening
                && let Some(group) = leading.take()
            {
                order.extend(group.iter().map(|at| (true, *at)));
            }
            order.push((false, index));
            if dashed == Some(index)
                && let Some(group) = leading.take()
            {
                order.extend(group.iter().map(|at| (true, *at)));
            }
            if let Some(at) = pair[index] {
                consumed[at] = true;
                while waiting < theirs.len() && (!paired[waiting] || consumed[waiting]) {
                    waiting += 1;
                }
            }
            // Track when a destination item opens an array scope (e.g. TOML `[[a]]`)
            // so following unpaired subtables (`[a.c]`) stay attached to it before
            // template-only siblings are inserted after it.
            if let Some(opened) =
                ours[index].node.claims.iter().find(|claim| claim.kind == ClaimKind::Opens("array"))
            {
                active_array_scope = Some(opened.name.as_str());
            } else if active_array_scope.is_some_and(|scope| {
                !ours[index]
                    .node
                    .claims
                    .iter()
                    .any(|claim| claim.kind == ClaimKind::Through && claim.name == scope)
            }) {
                active_array_scope = None;
            }
            let next_attached =
                active_array_scope.is_some_and(|scope| {
                    kept_ours.get(count + 1).is_some_and(|&next| {
                        pair[next].is_none()
                            && ours[next].node.claims.iter().any(|claim| {
                                claim.kind == ClaimKind::Through && claim.name == scope
                            })
                    })
                });
            if !next_attached {
                while let Some((Some(under), group)) = groups.get(next_group)
                    && *under < waiting
                {
                    order.extend(group.iter().map(|at| (true, *at)));
                    next_group += 1;
                }
            }
        }
        if let Some(group) = leading {
            order.extend(group.iter().map(|at| (true, *at)));
        }
        for (_, group) in &groups[next_group.min(groups.len())..] {
            order.extend(group.iter().map(|at| (true, *at)));
        }
        Self::rank_order(&mut order, ours, theirs);

        // The heading of a section goes with what the template adds to it.
        let adds = |at: usize| {
            let template = &theirs[at].node;
            replaces[at]
                || (add_template_only
                    && !ours.iter().any(|kept| kept.node.clashes_with(template))
                    && !self.addable(template).is_empty())
        };
        let idle = (0..order.len())
            .filter(|position| {
                let (template, at) = order[*position];
                template
                    && theirs[at].node.heads_section
                    && !order[position + 1..]
                        .iter()
                        .take_while(|(template, at)| {
                            let side = if *template { theirs } else { ours };
                            !side[*at].node.heads_section
                        })
                        .any(|(template, at)| *template && adds(*at))
            })
            .map(|position| order[position].1)
            .collect::<HashSet<_>>();
        order.retain(|(template, at)| !(*template && idle.contains(at)));

        // Without a base a gap is carried by the child below it. The gap
        // below a child the template adds is the addition's all the same: it
        // is what keeps the addition apart from what follows it. Where the
        // destination child that now follows has no gap of its own, the
        // addition brings the one that followed it in the template.
        let members = level != "lines" && level != "tokens";
        let mut added: Option<usize> = None;
        // The gap below the text the destination opens with is carried by the
        // destination's first child. It stays below that text when an addition
        // is placed between the two, or a file header would become the
        // addition's own comment; the addition then brings the gap below it.
        let first = ours
            .iter()
            .enumerate()
            .take_while(|(index, item)| {
                pair[*index].is_none()
                    && (item.id.is_none() || item.node.key.as_deref() == Some("inner-docs"))
            })
            .count();
        let heading_gap = ours
            .get(first)
            .filter(|_| members && opening > 0)
            .map_or(0, |below| blank_lines(below.text));
        let mut moved = false;
        let mut kept = 0;
        let mut lifted_gap: Option<(usize, usize)> = None;
        for (pos, &(template, index)) in order.iter().enumerate() {
            if !template {
                kept += 1;
                let lifted = lifted_gap.take_if(|(at, _)| *at == index).map(|(_, gap)| gap);
                let parted = if let Some(gap) = lifted {
                    Some(ours[index].without_gap(gap))
                } else {
                    (moved && index == first).then(|| ours[index].without_gap(heading_gap))
                };
                let item = parted.as_ref().unwrap_or(&ours[index]);
                self.begin_line(SourceRevision::Ours, item.node.range.start);
                let twin = pair[index]
                    .filter(|at| !relaid || ours[index].id != theirs[*at].id)
                    .map(|at| &theirs[at]);
                let was_added = added.take();
                let below = was_added.and_then(|at| theirs.get(at + 1));
                let gap = below.map_or(0, |below| blank_lines(below.text));
                let needs_block_gap = was_added.is_some()
                    && level == "blocks"
                    && blank_lines(item.text) == 0
                    && !self.emitted_bytes_since(self.length.saturating_sub(2)).ends_with(b"\n\n");
                if (parted.is_some() || needs_block_gap) && gap == 0 {
                    self.blank_line();
                    let twin = twin.map(|twin| twin.without_gap(blank_lines(twin.text)));
                    self.child(path, level, None, Some(item), twin.as_ref());
                    continue;
                }
                if gap == 0 || blank_lines(item.text) != 0 {
                    // A destination child without a gap is given none.
                    let bare = twin
                        .filter(|_| members && (!prefer_template || index == 0))
                        .filter(|_| blank_lines(item.text) == 0)
                        .map(|twin| twin.without_gap(blank_lines(twin.text)));
                    self.child(path, level, None, Some(item), bare.as_ref().or(twin));
                    continue;
                }
                let start = below.map_or(0, |below| below.node.range.start);
                self.emit(SourceRevision::Theirs, start..start + gap);
                // The gap is placed: the template's copy of this child no
                // longer carries one to add.
                let twin = twin.map(|twin| twin.without_gap(blank_lines(twin.text)));
                self.child(path, level, None, Some(item), twin.as_ref());
                continue;
            }
            let item = &theirs[index];
            if !replaces[index] && !add_template_only && !item.node.heads_section {
                continue;
            }
            // The destination already declares the name under another key:
            // adding the template's child would declare it twice.
            if !replaces[index] && ours.iter().any(|kept| kept.node.clashes_with(&item.node)) {
                let left = Self::without_declared(&item.node, ours);
                if !left.is_empty() {
                    let path = Self::child_path(path, item);
                    self.begin_line(SourceRevision::Theirs, item.node.range.start);
                    self.decide(&path, level, item.text, "template_only_added");
                    let conflicts = self.outcome.conflicts.len();
                    left.into_iter().for_each(|part| self.emit(SourceRevision::Theirs, part));
                    let trail = Self::trail_of(SourceRevision::Theirs, item);
                    self.finish(trail, conflicts, [None, None, None]);
                    added = Some(index);
                    continue;
                }
                let path = Self::child_path(path, item);
                self.decide(&path, level, item.text, "template_only_name_declared");
                continue;
            }
            if !replaces[index] && self.addable(&item.node).is_empty() {
                let path = Self::child_path(path, item);
                self.decide(&path, level, item.text, "already_defined");
                continue;
            }
            if kept == opening && heading_gap > 0 && !moved && blank_lines(item.text) == 0 {
                moved = true;
                let start = ours[first].node.range.start;
                self.emit(SourceRevision::Ours, start..start + heading_gap);
            }
            let stripped = if level == "blocks" && lifted_gap.is_none() {
                let next_ours = order[pos + 1..].iter().find_map(|&(t, idx)| (!t).then_some(idx));
                next_ours.and_then(|next_idx| {
                    let ours_gap = blank_lines(ours[next_idx].text);
                    let theirs_gap = blank_lines(item.text);
                    let ours_lines = ours[next_idx].text[..ours_gap].matches('\n').count();
                    let theirs_lines = item.text[..theirs_gap].matches('\n').count();
                    (ours_lines > theirs_lines && theirs_lines > 0).then(|| {
                        let start = ours[next_idx].node.range.start;
                        self.emit(SourceRevision::Ours, start..start + ours_gap);
                        lifted_gap = Some((next_idx, ours_gap));
                        item.without_gap(theirs_gap)
                    })
                })
            } else {
                None
            };
            let item = stripped.as_ref().unwrap_or(item);
            self.begin_line(SourceRevision::Theirs, item.node.range.start);
            let before = self.length;
            if !indent.is_empty()
                && self.length > 0
                && self.emitted_bytes_since(self.length - 1).ends_with(b"\n")
            {
                self.copy_space(indent);
            }
            if replaces[index] {
                let path = Self::child_path(path, item);
                self.decide(&path, level, item.text, "preference_template");
                let conflicts = self.outcome.conflicts.len();
                self.emit_theirs_aligned(item.node.range.clone());
                let trail = Self::trail_of(SourceRevision::Theirs, item);
                self.finish(trail, conflicts, [None, None, None]);
            } else {
                self.child(path, level, None, None, Some(item));
            }
            if (members || level == "blocks") && self.length > before {
                added = Some(index);
            }
        }
    }

    /// What is left of a template's child without the parts whose every name
    /// a destination child declares. Empty when nothing new is left, or when
    /// the child cannot go without a name it shares.
    fn without_declared(node: &MergeNode, ours: &[Item<'a>]) -> Vec<Range<usize>> {
        let declared = |name: &String| {
            ours.iter().any(|kept| kept.node.names.iter().any(|held| same_name(held, name)))
        };
        let (held, kept): (Vec<&Part>, Vec<&Part>) =
            node.parts.iter().partition(|part| part.names.iter().all(declared));
        let covered =
            |name: &String| !declared(name) || held.iter().any(|part| part.names.contains(name));
        if held.is_empty() || kept.is_empty() || !node.names.iter().all(covered) {
            return Vec::new();
        }
        let mut out = held
            .iter()
            .map(|part| {
                let stays = |other: &&&Part| {
                    other.list_end == part.list_end && other.range.start > part.range.start
                };
                if kept.iter().any(|other| stays(&other)) { &part.range } else { &part.last }
            })
            .cloned()
            .collect::<Vec<_>>();
        out.sort_by_key(|range| range.start);
        let mut left = Vec::new();
        let mut at = node.range.start;
        for range in out {
            if range.start > at {
                left.push(at..range.start);
            }
            at = at.max(range.end);
        }
        if at < node.range.end {
            left.push(at..node.range.end);
        }
        left
    }

    /// Apply the profile's order of kinds to where template-only children
    /// go. A ranked template child is moved, as little as possible, to sit
    /// after every destination child of a lower rank and before every one of
    /// a higher rank. Destination children are never moved; when their own
    /// order breaks the ranks there is no such place and the child stays.
    fn rank_order(order: &mut Vec<(bool, usize)>, ours: &[Item<'a>], theirs: &[Item<'a>]) {
        if theirs.iter().all(|item| item.node.rank.is_none()) {
            return;
        }
        let kept: Vec<Option<u8>> = order
            .iter()
            .filter(|(template, _)| !template)
            .map(|(_, index)| ours[*index].node.rank)
            .collect();
        // Each entry's slot: how many destination children come before it.
        let mut slot = 0;
        let mut placed: Vec<(usize, usize, (bool, usize))> = Vec::new();
        for (position, entry) in order.iter().enumerate() {
            let (template, index) = *entry;
            if !template {
                placed.push((2 * slot + 1, position, *entry));
                slot += 1;
                continue;
            }
            let mut at = slot;
            if let Some(rank) = theirs[index].node.rank {
                let after = kept
                    .iter()
                    .rposition(|other| other.is_some_and(|other| other < rank))
                    .map_or(0, |last| last + 1);
                let before = kept
                    .iter()
                    .position(|other| other.is_some_and(|other| other > rank))
                    .unwrap_or(kept.len());
                let ordered =
                    !kept[before..].iter().any(|other| other.is_some_and(|other| other <= rank));
                if after <= before && ordered {
                    at = at.clamp(after, before);
                }
            }
            placed.push((2 * at, position, *entry));
        }
        placed.sort();
        *order = placed.into_iter().map(|(_, _, entry)| entry).collect();
    }

    /// Children with no base between them: both sides added them.
    fn without_base(
        &mut self,
        path: &str,
        level: &str,
        order: ChildOrder,
        ours: &[Item<'a>],
        theirs: &[Item<'a>],
    ) {
        use SourceRevision::Ours;
        let in_theirs = matched(ours, theirs);
        let (mut ours_at, mut theirs_at) = (0, 0);
        loop {
            let stable = (ours_at..ours.len())
                .find_map(|index| Some((index, in_theirs[index].filter(|at| *at >= theirs_at)?)));
            let (ours_to, theirs_to) = stable.unwrap_or((ours.len(), theirs.len()));
            let (ours_run, theirs_run) = (&ours[ours_at..ours_to], &theirs[theirs_at..theirs_to]);
            if ours_run.is_empty()
                || theirs_run.is_empty()
                || order == ChildOrder::Unordered
                || self.keeps_both(level)
            {
                // Both sides' children are kept, ours first within a rank.
                // An unranked child stays with the ranked one before it.
                let ranks = |run: &[Item<'a>]| {
                    let mut rank = 0;
                    run.iter()
                        .map(|item| {
                            rank = item.node.rank.unwrap_or(rank);
                            rank
                        })
                        .collect::<Vec<_>>()
                };
                let mut both = ranks(ours_run)
                    .into_iter()
                    .zip(ours_run)
                    .map(|(rank, item)| (rank, true, item))
                    .chain(
                        ranks(theirs_run)
                            .into_iter()
                            .zip(theirs_run)
                            .map(|(rank, item)| (rank, false, item)),
                    )
                    .collect::<Vec<_>>();
                both.sort_by_key(|(rank, _, _)| *rank);
                for (_, mine, item) in both {
                    if mine {
                        self.child(path, level, None, Some(item), None);
                    } else {
                        self.child(path, level, None, None, Some(item));
                    }
                }
            } else {
                self.run_boundary(ours_run);
                let stand_in = Self::spans(Ours, ours_run);
                let sides = Sides {
                    base: Vec::new(),
                    ours: regions(ours_run.iter().map(|item| &item.node)),
                    theirs: regions(theirs_run.iter().map(|item| &item.node)),
                };
                let kind = MergeConflictKind::InsertInsert;
                self.stand_in(path, level, kind, Ours, ours_run, &stand_in, sides);
            }
            let Some((ours_to, theirs_to)) = stable else { break };
            self.child(path, level, None, Some(&ours[ours_to]), Some(&theirs[theirs_to]));
            (ours_at, theirs_at) = (ours_to + 1, theirs_to + 1);
        }
    }
}

/// For every item of `left`, the item of `right` a longest common subsequence
/// over identities pairs it with. A keyed child that moved is therefore seen
/// as removed and added.
fn matched(left: &[Item<'_>], right: &[Item<'_>]) -> Vec<Option<usize>> {
    let mut matches = vec![None; left.len()];
    let mut prefix = 0;
    while prefix < left.len() && prefix < right.len() && left[prefix].same_identity(&right[prefix])
    {
        matches[prefix] = Some(prefix);
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < left.len() - prefix
        && suffix < right.len() - prefix
        && left[left.len() - 1 - suffix].same_identity(&right[right.len() - 1 - suffix])
    {
        matches[left.len() - 1 - suffix] = Some(right.len() - 1 - suffix);
        suffix += 1;
    }
    align(left, right, prefix..left.len() - suffix, prefix..right.len() - suffix, &mut matches);
    settle(left, right, &mut matches);
    matches
}

/// Pair `left[rows]` with `right[columns]` by a longest common subsequence.
/// A range too large for the table is first cut at the children that occur
/// exactly once on each side, kept in their common order.
fn align(
    left: &[Item<'_>],
    right: &[Item<'_>],
    rows: Range<usize>,
    columns: Range<usize>,
    matches: &mut [Option<usize>],
) {
    if rows.is_empty() || columns.is_empty() {
        return;
    }
    if rows.len().saturating_mul(columns.len()) > MAX_LCS_CELLS {
        let mut seen = HashMap::<_, (usize, usize, usize, usize)>::new();
        for index in rows.clone() {
            let entry = seen.entry(left[index].identity()).or_default();
            entry.0 += 1;
            entry.1 = index;
        }
        for index in columns.clone() {
            if let Some(entry) = seen.get_mut(&right[index].identity()) {
                entry.2 += 1;
                entry.3 = index;
            }
        }
        let mut unique = seen
            .into_values()
            .filter(|entry| entry.0 == 1 && entry.2 == 1)
            .map(|entry| (entry.1, entry.3))
            .collect::<Vec<_>>();
        unique.sort_unstable();
        // Longest run of pairs that also rises on the right.
        let mut tails = Vec::<usize>::new();
        let mut before = vec![usize::MAX; unique.len()];
        for (index, pair) in unique.iter().enumerate() {
            let at = tails.partition_point(|tail| unique[*tail].1 < pair.1);
            if at > 0 {
                before[index] = tails[at - 1];
            }
            if at == tails.len() {
                tails.push(index);
            } else {
                tails[at] = index;
            }
        }
        let mut anchors = Vec::new();
        let mut at = tails.last().copied().unwrap_or(usize::MAX);
        while at != usize::MAX {
            anchors.push(unique[at]);
            at = before[at];
        }
        anchors.reverse();
        if anchors.is_empty() {
            return;
        }
        let (mut row, mut column) = (rows.start, columns.start);
        for (anchor_row, anchor_column) in anchors {
            align(left, right, row..anchor_row, column..anchor_column, matches);
            matches[anchor_row] = Some(anchor_column);
            (row, column) = (anchor_row + 1, anchor_column + 1);
        }
        align(left, right, row..rows.end, column..columns.end, matches);
        return;
    }
    let (prefix, column_start) = (rows.start, columns.start);
    let (rows, columns) = (rows.len(), columns.len());
    let equal =
        |row: usize, column: usize| left[prefix + row].same_identity(&right[column_start + column]);
    let width = columns + 1;
    let mut table = vec![0u32; (rows + 1) * width];
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            table[row * width + column] = if equal(row, column) {
                table[(row + 1) * width + column + 1] + 1
            } else {
                table[(row + 1) * width + column].max(table[row * width + column + 1])
            };
        }
    }
    let (mut row, mut column) = (0, 0);
    while row < rows && column < columns {
        if equal(row, column) {
            matches[prefix + row] = Some(column_start + column);
            row += 1;
            column += 1;
        } else if table[(row + 1) * width + column] >= table[row * width + column + 1] {
            row += 1;
        } else {
            column += 1;
        }
    }
}

/// Move every pure insertion and pure deletion as far down as it can go.
///
/// Next to repeated children (blank lines, closing braces) one edit has
/// several equally long alignments. Two sides that made the same edit must
/// get the same one, or the walk sees two different edits and keeps both.
fn settle(left: &[Item<'_>], right: &[Item<'_>], matches: &mut [Option<usize>]) {
    // Insertions: right children with no partner, between two left neighbours.
    let mut previous: Option<usize> = None;
    for index in 0..left.len() {
        let Some(at) = matches[index] else {
            previous = None;
            continue;
        };
        let first = match (index, previous) {
            (0, _) => Some(0),
            (_, Some(previous)) => Some(previous + 1),
            _ => None,
        };
        if let Some(first) = first
            && first < at
            && left[index].same_identity(&right[first])
        {
            matches[index] = Some(first);
        }
        previous = matches[index];
    }
    // Deletions: left children with no partner, between two right neighbours.
    let mut index = 0;
    while index < left.len() {
        if matches[index].is_some() {
            index += 1;
            continue;
        }
        let Some(next) = (index + 1..left.len()).find(|at| matches[*at].is_some()) else { break };
        let at = matches[next].expect("found as matched");
        let adjacent =
            if index == 0 { at == 0 } else { matches[index - 1] == at.checked_sub(1) && at > 0 };
        if adjacent && left[index].same_identity(&left[next]) {
            matches[index] = Some(at);
            matches[next] = None;
            index += 1;
        } else {
            index = next + 1;
        }
    }
}

/// Every keyed identity in a tree, as the path of `key#occurrence` segments
/// that leads to it.
pub fn identities(root: &MergeNode) -> HashSet<String> {
    fn collect(node: &MergeNode, path: &str, found: &mut HashSet<String>) {
        let MergeShape::Group { children, .. } = &node.shape else { return };
        let mut seen = HashMap::<&str, usize>::new();
        for child in children {
            let Some(key) = child.key.as_deref() else { continue };
            if !child.parts.is_empty() {
                // It may be added without some of its parts: it is known by
                // what is left of it.
                let names = child.parts.iter().flat_map(|part| &part.names);
                found.extend(names.map(|name| format!("{path}/{name}")));
                continue;
            }
            let occurrence = seen.entry(key).or_default();
            *occurrence += 1;
            let path = format!("{path}/{key}#{occurrence}");
            collect(child, &path, found);
            found.insert(path);
        }
    }
    let mut found = HashSet::new();
    collect(root, "", &mut found);
    found
}

/// Every pair of siblings in a tree that are different children holding one
/// name, as the path of their group followed by what they hold.
pub fn name_clashes(root: &MergeNode) -> HashSet<String> {
    fn collect(node: &MergeNode, path: &str, found: &mut HashSet<String>) {
        let MergeShape::Group { children, .. } = &node.shape else { return };
        let holders: Vec<&MergeNode> =
            children.iter().filter(|child| !child.names.is_empty()).collect();
        for holder in &holders {
            for child in children {
                if !std::ptr::eq(*holder, child) && holder.clashes_with(child) {
                    let mut pair = [holder.names.join(","), child.names.join(",")];
                    pair.sort();
                    found.insert(format!("{path}/ {} {}", pair[0], pair[1]));
                }
            }
        }
        for child in children {
            if let Some(key) = child.key.as_deref() {
                collect(child, &format!("{path}/{key}"), found);
            }
        }
    }
    let mut found = HashSet::new();
    collect(root, "", &mut found);
    found
}

/// Every name in a tree that two claims define in ways that exclude each
/// other.
fn claim_clashes(root: &MergeNode) -> HashSet<String> {
    let mut found = Vec::new();
    root.all_claims(&mut found);
    let mut held = HashMap::<&str, Vec<ClaimKind>>::new();
    let mut clashes = HashSet::new();
    for claim in found {
        let kinds = held.entry(&claim.name).or_default();
        if kinds.iter().any(|kind| !kind.allows(claim.kind)) {
            clashes.insert(claim.name.clone());
        }
        kinds.push(claim.kind);
    }
    clashes
}

/// `theirs` as a merge adds it: without the children that only define what
/// ours already does. Leaving one out renumbers the siblings that share its
/// key, so their identities are neither side's as written.
fn without_held(theirs: &MergeNode, held: &Claimed) -> MergeNode {
    fn all_held(node: &MergeNode, held: &Claimed) -> bool {
        if node.claims.iter().any(|claim| held.refuses(claim, false)) {
            return true;
        }
        let MergeShape::Group { children, .. } = &node.shape else { return false };
        let mut keyed = children.iter().filter(|child| child.key.is_some()).peekable();
        keyed.peek().is_some() && keyed.all(|child| all_held(child, held))
    }
    let mut node = theirs.clone();
    if let MergeShape::Group { children, .. } = &mut node.shape {
        children.retain(|child| !all_held(child, held));
        for child in children {
            *child = without_held(child, held);
        }
    }
    node
}

/// Whether a merged tree holds only identities one of the merged sides has,
/// and declares no name twice that neither side declares twice. A merge that
/// repeats a keyed child, invents one, or brings together two children that
/// declare one name fails this.
pub fn identities_kept(output: &MergeNode, ours: &MergeNode, theirs: &MergeNode) -> bool {
    let trees = aligned([output, ours, theirs]);
    let [output, ours, theirs] =
        trees.as_ref().map_or([output, ours, theirs], |trees| trees.each_ref());
    let (clash_ours, clash_theirs) = (name_clashes(ours), name_clashes(theirs));
    let (claims_ours, claims_theirs) = (claim_clashes(ours), claim_clashes(theirs));
    let added = identities(&without_held(theirs, &Claimed::of(None, ours)));
    let (ours, mut theirs) = (identities(ours), identities(theirs));
    theirs.extend(added);
    identities(output).iter().all(|identity| ours.contains(identity) || theirs.contains(identity))
        && name_clashes(output)
            .iter()
            .all(|clash| clash_ours.contains(clash) || clash_theirs.contains(clash))
        && claim_clashes(output)
            .iter()
            .all(|clash| claims_ours.contains(clash) || claims_theirs.contains(clash))
}

/// A merge result after the never-worse gate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlooredMerge {
    pub outcome: RecursiveMergeOutcome,
    pub output: String,
    /// Why the text-profile baseline replaced the structured result, if it did.
    pub floor: Option<&'static str>,
}

/// Merge the trees, then hold the result to the baseline: the same inputs
/// merged with each file as one text node. The baseline replaces a structured
/// result that has more conflicts, or that is clean but not `accepted` (the
/// caller's reparse check). Pass `None` trees when an input has no usable
/// structure; the baseline is then the result.
pub fn merge_with_floor(
    sources: MergeSources<'_>,
    trees: Option<(Option<&MergeNode>, &MergeNode, &MergeNode)>,
    mode: MergeMode,
    accepted: &dyn Fn(&str) -> bool,
) -> FlooredMerge {
    merge_with_floor_with_line_break(sources, trees, mode, accepted, None)
}

pub(crate) fn merge_with_floor_with_line_break(
    sources: MergeSources<'_>,
    trees: Option<(Option<&MergeNode>, &MergeNode, &MergeNode)>,
    mode: MergeMode,
    accepted: &dyn Fn(&str) -> bool,
    written_line_break: Option<&'static str>,
) -> FlooredMerge {
    let baseline = || {
        let outcome = merge_trees(
            sources,
            Some(&MergeNode::text(0..sources.base.len())),
            &MergeNode::text(0..sources.ours.len()),
            &MergeNode::text(0..sources.theirs.len()),
            mode,
        );
        let output = outcome.render(&sources);
        (outcome, output)
    };
    let Some((base, ours, theirs)) = trees else {
        let (outcome, output) = baseline();
        return FlooredMerge { outcome, output, floor: Some("input_has_no_structure") };
    };
    let outcome =
        merge_trees_with_line_break(sources, base, ours, theirs, mode, written_line_break);
    let output = outcome.render(&sources);
    if outcome.is_clean() && accepted(&output) {
        return FlooredMerge { outcome, output, floor: None };
    }
    let reason = if outcome.is_clean() {
        "structured_output_rejected"
    } else {
        "baseline_has_fewer_conflicts"
    };
    let (text_outcome, text_output) = baseline();
    let better = if outcome.is_clean() {
        // A clean result that was rejected is not a result.
        !text_outcome.is_clean() || accepted(&text_output)
    } else {
        text_outcome.conflicts.len() < outcome.conflicts.len()
            && (!text_outcome.is_clean() || accepted(&text_output))
    };
    if better {
        FlooredMerge { outcome: text_outcome, output: text_output, floor: Some(reason) }
    } else if outcome.is_clean() {
        // Neither result is acceptable: report the whole file as one conflict.
        let mut outcome = outcome;
        outcome.conflicts.push(ScopedConflict {
            path: String::new(),
            level: "root".to_string(),
            kind: MergeConflictKind::EditEdit,
            output_range: 0..output.len(),
            base: whole(sources.base),
            ours: whole(sources.ours),
            theirs: whole(sources.theirs),
        });
        if mode.keeps_ours() {
            outcome.pieces = vec![MergePiece {
                revision: SourceRevision::Ours,
                range: 0..sources.ours.len(),
                written: None,
            }];
            outcome.settle_for_ours();
            return FlooredMerge {
                outcome,
                output: sources.ours.to_owned(),
                floor: Some("structured_output_rejected"),
            };
        }
        FlooredMerge { outcome, output, floor: None }
    } else {
        FlooredMerge { outcome, output, floor: None }
    }
}

impl FlooredMerge {
    /// This result as the three-way merge result families report. A conflict
    /// names what each revision holds at it; the merged text is withheld.
    pub fn three_way_result(
        self,
        sources: &MergeSources<'_>,
    ) -> crate::ThreeWayMergeResult<String> {
        use crate::{
            ConflictAlternative, ConflictAlternativeState, Diagnostic, DiagnosticCategory,
            DiagnosticSeverity, MergeConflict, OwnedSourceRegion, ThreeWayMergeOutcome,
        };
        if self.outcome.is_clean() {
            return crate::ThreeWayMergeResult {
                outcome: ThreeWayMergeOutcome::Clean,
                diagnostics: vec![],
                conflicts: vec![],
                output: Some(self.output),
                policies: vec![],
            };
        }
        let line = |text: &str, offset: usize| text[..offset].matches('\n').count() + 1;
        let conflicts = self
            .outcome
            .conflicts
            .iter()
            .enumerate()
            .map(|(index, conflict)| {
                let side = |revision, name: &str, text: &str, ranges: &[Range<usize>]| {
                    ConflictAlternative {
                        revision,
                        state: if ranges.is_empty() {
                            ConflictAlternativeState::Absent
                        } else {
                            ConflictAlternativeState::Present
                        },
                        regions: ranges
                            .iter()
                            .enumerate()
                            .map(|(part, range)| OwnedSourceRegion {
                                node_id: format!("conflict.{index}:{name}:{part}"),
                                region_kind: conflict.level.clone(),
                                start_byte: range.start,
                                end_byte: range.end,
                                start_line: line(text, range.start),
                                end_line: line(text, range.end.max(range.start + 1) - 1),
                            })
                            .collect(),
                    }
                };
                MergeConflict {
                    conflict_id: format!("conflict.{index}"),
                    category: conflict.kind.as_str().to_string(),
                    path: if conflict.path.is_empty() { "/".into() } else { conflict.path.clone() },
                    fallback_scope: conflict.level.clone(),
                    message: conflict.kind.message().to_string(),
                    alternatives: vec![
                        side(SourceRevision::Base, "base", sources.base, &conflict.base),
                        side(SourceRevision::Ours, "ours", sources.ours, &conflict.ours),
                        side(SourceRevision::Theirs, "theirs", sources.theirs, &conflict.theirs),
                    ],
                }
            })
            .collect::<Vec<_>>();
        crate::ThreeWayMergeResult {
            outcome: ThreeWayMergeOutcome::Conflict,
            diagnostics: conflicts
                .iter()
                .map(|conflict| Diagnostic {
                    severity: DiagnosticSeverity::Error,
                    category: DiagnosticCategory::MergeConflict,
                    message: conflict.message.clone(),
                    path: Some(conflict.path.clone()),
                    review: None,
                })
                .collect(),
            conflicts,
            output: None,
            policies: vec![],
        }
    }
}
