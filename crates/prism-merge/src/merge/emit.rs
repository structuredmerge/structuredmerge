//! Writes statements and their comments into the result, each exactly once.
//!
//! Mirrors the gem's `NodeEmissionSupport` and `WrapperCommentSupport`.

use std::collections::HashSet;

use super::analysis::{Analysis, Comment, InlineComment, Orphans, is_blank};
use super::pragma::prefix_lines;
use super::{MergeOptions, Preference};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Side {
    Template,
    Destination,
}

#[derive(Debug)]
pub(super) struct OutputLine {
    pub(super) text: String,
    pub(super) template: Option<usize>,
    pub(super) destination: Option<usize>,
}

#[derive(Debug, Default)]
pub(super) struct Output {
    pub(super) lines: Vec<OutputLine>,
}

impl Output {
    pub(super) fn source(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(|line| line.text.as_str()).collect();
        format!("{}\n", lines.join("\n"))
    }

    pub(super) fn push(&mut self, side: Side, number: Option<usize>, text: String) {
        let (template, destination) = match side {
            Side::Template => (number, None),
            Side::Destination => (None, number),
        };
        self.lines.push(OutputLine { text, template, destination });
    }

    pub(super) fn drop_trailing_blanks(&mut self, limit: usize) {
        for _ in 0..limit {
            if self.lines.last().is_none_or(|line| !is_blank(&line.text)) {
                break;
            }
            self.lines.pop();
        }
    }

    pub(super) fn collapse_blank_runs(&mut self) {
        self.lines.dedup_by(|line, previous| is_blank(&line.text) && is_blank(&previous.text));
    }
}

/// What writing a statement did to the walk through the destination.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Emission {
    pub(super) last_destination: Option<usize>,
    pub(super) keeps_blank_progress: bool,
}

type Filtered = (Vec<Comment>, Option<usize>);

pub(super) struct Merger<'a> {
    pub(super) template: Analysis,
    pub(super) destination: Analysis,
    pub(super) options: &'a MergeOptions,
    pub(super) output: Output,
    pub(super) template_orphans: Orphans,
    pub(super) destination_orphans: Orphans,
    /// Destination comment lines already written or deliberately skipped.
    pub(super) written_comments: HashSet<usize>,
    template_trailing: HashSet<String>,
    template_leading: HashSet<String>,
    destination_comments: HashSet<String>,
}

fn block(comments: &[Comment]) -> Vec<&str> {
    comments.iter().map(|comment| comment.text.trim_end()).collect()
}

fn without(comments: Vec<Comment>, drop: impl Fn(&str) -> bool) -> Filtered {
    let mut last = None;
    let kept = comments.into_iter().filter(|comment| {
        let dropped = drop(comment.text.trim());
        if dropped {
            last = Some(comment.line);
        }
        !dropped
    });
    (kept.collect(), last)
}

fn remember(known: &mut HashSet<String>, comments: &[Comment]) {
    known.extend(comments.iter().map(|comment| comment.text.trim().to_string()));
}

pub(super) fn append_inline(mut line: String, comments: &[InlineComment]) -> String {
    for (index, comment) in comments.iter().enumerate() {
        if !line.is_empty() {
            let separator =
                if index == 0 && !comment.separator.is_empty() { &comment.separator } else { " " };
            line.push_str(separator);
        }
        line.push_str(comment.raw.trim_start());
    }
    line
}

impl<'a> Merger<'a> {
    pub(super) fn new(
        template: Analysis,
        destination: Analysis,
        options: &'a MergeOptions,
    ) -> Self {
        Self {
            template,
            destination,
            options,
            output: Output::default(),
            template_orphans: Orphans::default(),
            destination_orphans: Orphans::default(),
            written_comments: HashSet::new(),
            template_trailing: HashSet::new(),
            template_leading: HashSet::new(),
            destination_comments: HashSet::new(),
        }
    }

    pub(super) fn analysis(&self, side: Side) -> &Analysis {
        match side {
            Side::Template => &self.template,
            Side::Destination => &self.destination,
        }
    }

    pub(super) fn preferred(&self) -> Side {
        match self.options.preference {
            Preference::Template => Side::Template,
            Preference::Destination => Side::Destination,
        }
    }

    fn push_source(&mut self, side: Side, number: usize) {
        let text = self.analysis(side).text(number);
        self.output.push(side, Some(number), text);
    }

    /// Writes the blank lines among `lines`, returning the last one.
    pub(super) fn push_blanks(
        &mut self,
        side: Side,
        lines: impl Iterator<Item = usize>,
    ) -> Option<usize> {
        let mut last = None;
        for number in lines {
            let written = side == Side::Destination && self.written_comments.contains(&number);
            if !written && self.analysis(side).is_blank_line(number) {
                self.push_source(side, number);
                last = Some(number);
            }
        }
        last
    }

    /// Blank lines between a comment and what follows it.
    pub(super) fn push_blanks_between(
        &mut self,
        side: Side,
        after: usize,
        before: usize,
    ) -> Option<usize> {
        let lines: Vec<usize> =
            (after + 1..before).filter(|number| !self.written_comments.contains(number)).collect();
        self.push_blanks(side, lines.into_iter())
    }

    /// Leading comments not written yet, and the last one skipped.
    pub(super) fn pending_leading(&self, side: Side, index: usize) -> Filtered {
        let comments = &self.analysis(side).statements[index].leading;
        let skip = match side {
            Side::Destination => self.written_comments.clone(),
            Side::Template if self.written_comments.is_empty() => HashSet::new(),
            Side::Template => prefix_lines(comments),
        };
        let mut last = None;
        let kept = comments.iter().filter(|comment| {
            let skipped = skip.contains(&comment.line);
            if skipped {
                last = Some(comment.line);
            }
            !skipped
        });
        (kept.cloned().collect(), last)
    }

    pub(super) fn push_leading(
        &mut self,
        side: Side,
        comments: &[Comment],
        mut previous: Option<usize>,
    ) {
        for comment in comments {
            if let Some(previous) = previous {
                for number in previous + 1..comment.line {
                    if !self.written_comments.contains(&number) {
                        self.push_source(side, number);
                    }
                }
            }
            self.push_source(side, comment.line);
            previous = Some(comment.line);
        }
    }

    pub(super) fn push_external_trailing(
        &mut self,
        side: Side,
        index: usize,
        comments: &[Comment],
    ) -> Option<usize> {
        let mut previous = self.analysis(side).statements[index].end;
        for comment in comments {
            self.push_blanks_between(side, previous, comment.line);
            self.push_source(side, comment.line);
            previous = comment.line;
        }
        if side == Side::Destination {
            remember(&mut self.destination_comments, comments);
        }
        comments.last().map(|comment| comment.line)
    }

    fn orphans(&self, side: Side, index: usize) -> Vec<Vec<usize>> {
        let orphans = match side {
            Side::Template => &self.template_orphans,
            Side::Destination => &self.destination_orphans,
        };
        orphans.by_owner.get(&index).cloned().unwrap_or_default()
    }

    fn push_orphans(
        &mut self,
        side: Side,
        groups: &[Vec<usize>],
        mut previous: usize,
    ) -> Option<usize> {
        for &number in groups.iter().flatten() {
            self.push_blanks_between(side, previous, number);
            self.push_source(side, number);
            previous = number;
        }
        groups.iter().flatten().last().copied()
    }

    fn drop_template_trailing(&self, comments: Vec<Comment>) -> Filtered {
        without(comments, |text| self.template_trailing.contains(text))
    }

    fn drop_template_leading(&mut self, comments: Vec<Comment>, last: Option<usize>) -> Filtered {
        let (dropped, kept): (Vec<_>, Vec<_>) = comments
            .into_iter()
            .partition(|comment| self.template_leading.contains(comment.text.trim()));
        self.written_comments.extend(dropped.iter().map(|comment| comment.line));
        (kept, dropped.last().map(|comment| comment.line).or(last))
    }

    fn drop_known(&self, comments: Vec<Comment>) -> Filtered {
        without(comments, |text| {
            self.destination_comments.contains(text) || self.template_leading.contains(text)
        })
    }

    /// Drops leading comments another statement already wrote. Both sides can
    /// hang the same floating comment on different statements.
    pub(super) fn claim_container_leading(
        &mut self,
        side: Side,
        comments: Vec<Comment>,
    ) -> Filtered {
        let (comments, trailing) = self.drop_template_trailing(comments);
        if side == Side::Template {
            let (comments, known) = self.drop_known(comments);
            remember(&mut self.template_leading, &comments);
            return (comments, known.or(trailing));
        }
        let (comments, leading) = self.drop_template_leading(comments, trailing);
        let (comments, known) = self.drop_known(comments);
        remember(&mut self.destination_comments, &comments);
        (comments, known.or(leading))
    }

    /// Everything above the destination's first statement that comes before its
    /// ordinary comments: shebang, magic comments and the blanks after them.
    pub(super) fn push_destination_prefix(&mut self) -> usize {
        let Some(first) = self.destination.statements.first() else {
            return 0;
        };
        let (start, leading) = (first.start, first.leading.clone());
        let content = leading.first().map_or(start, |comment| comment.line);
        let prefix = prefix_lines(&leading);
        let mut last = 0;
        for number in (1..content)
            .chain(leading.iter().map(|comment| comment.line).filter(|line| prefix.contains(line)))
        {
            self.push_source(Side::Destination, number);
            self.written_comments.insert(number);
            last = number;
        }
        if prefix.is_empty() {
            return last;
        }
        let next = leading
            .iter()
            .map(|comment| comment.line)
            .find(|line| !prefix.contains(line))
            .unwrap_or(start);
        for number in last + 1..next {
            if self.destination.is_blank_line(number) {
                self.push_source(Side::Destination, number);
                self.written_comments.insert(number);
                last = number;
            }
        }
        last
    }

    pub(super) fn push_destination_gap(&mut self, last: usize, index: usize) -> usize {
        if last == 0 {
            return last;
        }
        let statement = &self.destination.statements[index];
        let pending =
            statement.leading.iter().map(|comment| comment.line).find(|&line| line > last);
        let next = pending.unwrap_or(statement.start);
        if last + 1 >= next {
            return last;
        }
        if pending.is_none()
            && let Some(gap) = self.destination.leading_gap(index)
            && let Some(written) =
                self.push_blanks(Side::Destination, gap.start.max(last + 1)..=gap.end)
        {
            return last.max(written);
        }
        let written = self.push_blanks(Side::Destination, last + 1..next);
        written.map_or(last, |written| last.max(written))
    }

    fn blank_gap_before(&self, side: Side, index: usize, first_line: usize) -> bool {
        let Some(previous) = index.checked_sub(1) else {
            return false;
        };
        let analysis = self.analysis(side);
        let start = analysis.statements[previous].end + 1;
        start < first_line && (start..first_line).all(|number| analysis.is_blank_line(number))
    }

    fn last_template_line(&self) -> Option<usize> {
        self.output.lines.iter().rev().find_map(|line| line.template)
    }

    fn push_blanks_before_template_leading(&mut self, index: usize, comments: &[Comment]) {
        let (Some(first), Some(previous)) = (comments.first(), index.checked_sub(1)) else {
            return;
        };
        let written = self.template.trailing_gap(previous).is_some_and(|gap| {
            gap.start == self.template.statements[previous].end + 1
                && gap.end + 1 == first.line
                && self.last_template_line() == Some(gap.end)
        });
        if !written {
            let start = self.template.statements[previous].end + 1;
            self.push_blanks(Side::Template, start..first.line);
        }
    }

    /// The gem's cleanup for a destination that already repeats the template's
    /// comment block.
    fn collapse_repeated_block(
        &self,
        mut comments: Vec<Comment>,
        matched: Option<usize>,
    ) -> Vec<Comment> {
        let Some(matched) = matched else {
            return comments;
        };
        let (template, _) = self.pending_leading(Side::Template, matched);
        let template = block(&template);
        while !template.is_empty()
            && comments.len() > template.len()
            && block(&comments[..template.len()]) == template
        {
            comments.drain(..template.len());
        }
        comments
    }

    /// Writes a statement from one side. `matched` is the template statement a
    /// kept destination statement was paired with.
    pub(super) fn push_statement(
        &mut self,
        side: Side,
        index: usize,
        matched: Option<usize>,
    ) -> Emission {
        let mut last_destination = None;
        let (mut comments, skipped) = self.pending_leading(side, index);
        let previous;
        if side == Side::Destination {
            let written: HashSet<usize> =
                self.output.lines.iter().filter_map(|line| line.destination).collect();
            comments.retain(|comment| !written.contains(&comment.line));
            comments = self.collapse_repeated_block(comments, matched);
            let (kept, last) = self.drop_template_trailing(comments);
            (comments, previous) = self.drop_template_leading(kept, last);
            remember(&mut self.destination_comments, &comments);
        } else {
            let (kept, trailing) = self.drop_template_trailing(comments);
            let (kept, known) = self.drop_known(kept);
            (comments, previous) = (kept, known.or(trailing));
            remember(&mut self.template_leading, &comments);
            if comments.is_empty() {
                if let Some(gap) = self.template.leading_gap(index) {
                    let start = gap.start.max(self.last_template_line().unwrap_or(0) + 1);
                    self.push_blanks(side, start..=gap.end);
                }
            } else if skipped.is_none() {
                self.push_blanks_before_template_leading(index, &comments);
            }
        }
        self.push_leading(side, &comments, previous);

        let (start, effective_end) = {
            let statement = &self.analysis(side).statements[index];
            (statement.start, statement.effective_end)
        };
        if let Some(last) = comments.last() {
            for number in last.line + 1..start {
                if !self.written_comments.contains(&number) {
                    self.push_source(side, number);
                    last_destination = Some(number);
                }
            }
        }

        let mut lines = self.analysis(side).statement_lines(index);
        if self.analysis(side).shares_line(index)
            && let Some(line) = lines.last_mut()
        {
            *line =
                append_inline(std::mem::take(line), &self.analysis(side).inline_comments(index));
        }
        for (offset, line) in lines.into_iter().enumerate() {
            self.output.push(side, Some(start + offset), line);
            last_destination = Some(start + offset);
        }

        let mut trailing = self.analysis(side).external_trailing(index);
        let (mut trailing_side, mut trailing_end) = (side, effective_end);
        if let (Side::Destination, Some(matched)) = (side, matched) {
            let theirs = self.template.external_trailing(matched);
            if !theirs.is_empty() {
                (trailing, trailing_side) = (theirs, Side::Template);
                trailing_end = self.template.statements[matched].effective_end;
            }
        }
        let orphans = self.orphans(side, index);
        if trailing.is_empty() && orphans.is_empty() {
            let gap = self.analysis(side).trailing_gap(index);
            let owned = gap.filter(|gap| gap.controlled_by(index));
            let written = owned.and_then(|gap| self.push_blanks(side, gap.start..=gap.end));
            if written.is_some() {
                last_destination = written;
            } else if (side == Side::Template || gap.is_none() || owned.is_some())
                && self.analysis(side).is_blank_line(effective_end + 1)
            {
                self.output.push(side, Some(effective_end + 1), String::new());
                last_destination = Some(effective_end + 1);
            }
        }
        for comment in &trailing {
            self.push_source(trailing_side, comment.line);
            if trailing_side == Side::Destination {
                last_destination = Some(comment.line);
            }
        }
        match trailing_side {
            Side::Template => remember(&mut self.template_trailing, &trailing),
            Side::Destination => remember(&mut self.destination_comments, &trailing),
        }
        let previous = trailing.last().map_or(trailing_end, |comment| comment.line);
        if let Some(written) = self.push_orphans(side, &orphans, previous) {
            last_destination = Some(written);
        }
        Emission {
            last_destination: last_destination.filter(|_| side == Side::Destination),
            keeps_blank_progress: false,
        }
    }

    /// Writes the template's version of a matched statement, falling back to
    /// the destination's comments where the template has none.
    pub(super) fn push_matched_template(
        &mut self,
        template: usize,
        destination: usize,
    ) -> Emission {
        let mut last_destination = None;
        let (theirs, _) = self.pending_leading(Side::Destination, destination);
        let (mut comments, skipped) = self.pending_leading(Side::Template, template);
        if theirs.is_empty() && self.previous_destination_owns(destination, &comments) {
            comments.clear();
        }
        let mut side = Side::Template;
        if comments.is_empty() && !theirs.is_empty() {
            (comments, side) = (theirs.clone(), Side::Destination);
        }
        let mut previous = None;
        if !comments.is_empty() {
            (comments, previous) = self.drop_template_trailing(comments);
            if side == Side::Destination {
                (comments, _) = self.drop_template_leading(comments, previous);
            }
            (comments, previous) = self.drop_known(comments);
        }
        let destination_start = self.destination.statements[destination].start;
        if side == Side::Template && skipped.is_none() {
            let first = theirs.first().map_or(destination_start, |comment| comment.line);
            if !self.blank_gap_before(Side::Destination, destination, first) {
                self.push_blanks_before_template_leading(template, &comments);
            }
        }
        self.push_leading(side, &comments, previous);
        match side {
            Side::Template => remember(&mut self.template_leading, &comments),
            Side::Destination => remember(&mut self.destination_comments, &comments),
        }
        let template_start = self.template.statements[template].start;
        if let Some(last) = comments.last() {
            let next = if side == Side::Template { template_start } else { destination_start };
            let written = self.push_blanks_between(side, last.line, next);
            if side == Side::Destination {
                last_destination = written.or(Some(last.line));
            }
        }

        let mut lines = self.template.statement_lines(template);
        if self.template.inline_comments(template).is_empty()
            && let Some(line) = lines.last_mut()
        {
            *line =
                append_inline(std::mem::take(line), &self.destination.inline_comments(destination));
        }
        for (offset, line) in lines.into_iter().enumerate() {
            self.output.push(Side::Template, Some(template_start + offset), line);
        }

        let mut trailing = self.template.external_trailing(template);
        let (mut side, mut index) = (Side::Template, template);
        if trailing.is_empty() {
            trailing = self.destination.external_trailing(destination);
            (side, index) = (Side::Destination, destination);
        }
        if let Some(written) = self.push_external_trailing(side, index, &trailing) {
            if side == Side::Template {
                remember(&mut self.template_trailing, &trailing);
            } else {
                last_destination = Some(written);
            }
        }
        let mut orphans = self.orphans(Side::Template, template);
        let (mut side, mut end) = (Side::Template, self.template.statements[template].end);
        if orphans.is_empty() {
            orphans = self.orphans(Side::Destination, destination);
            (side, end) = (Side::Destination, self.destination.statements[destination].end);
        }
        let previous = trailing.last().map_or(end, |comment| comment.line);
        let written = self.push_orphans(side, &orphans, previous);
        if side == Side::Destination {
            last_destination = written.or(last_destination);
        }
        if trailing.is_empty() && orphans.is_empty() {
            let after = self.template.statements[template].effective_end + 1;
            let at_end = |analysis: &Analysis, index| {
                analysis.trailing_gap(index).is_some_and(|gap| gap.is_postlude())
            };
            // Blank lines at the end of the template are not blank lines here,
            // unless this is the end of the destination too.
            let applies =
                !at_end(&self.template, template) || at_end(&self.destination, destination);
            if applies && self.template.is_blank_line(after) {
                self.output.push(Side::Template, Some(after), String::new());
                let below = self.destination.statements[destination].end + 1;
                last_destination = Some(last_destination.unwrap_or(0).max(below));
            }
        }
        Emission { last_destination, keeps_blank_progress: !trailing.is_empty() }
    }

    /// Whether the statement right above already carries these comments.
    fn previous_destination_owns(&self, destination: usize, comments: &[Comment]) -> bool {
        let Some(previous) = destination.checked_sub(1) else {
            return false;
        };
        let statements = &self.destination.statements;
        if comments.is_empty() || statements[previous].end + 1 != statements[destination].start {
            return false;
        }
        let (theirs, _) = self.pending_leading(Side::Destination, previous);
        !theirs.is_empty() && block(&theirs) == block(comments)
    }

    /// Drops a destination statement but keeps its comments.
    pub(super) fn push_comments_of_removed(&mut self, index: usize) -> Emission {
        let side = Side::Destination;
        let mut last_destination = None;
        let (start, end) =
            (self.destination.statements[index].start, self.destination.statements[index].end);
        let rehomed = |merger: &Self, comments: Vec<Comment>| -> Vec<Comment> {
            comments
                .into_iter()
                .filter(|comment| !merger.destination_orphans.lines.contains(&comment.line))
                .collect()
        };
        let comments = rehomed(self, self.pending_leading(side, index).0);
        self.push_leading(side, &comments, None);
        if let Some(last) = comments.last() {
            last_destination = self.push_blanks_between(side, last.line, start).or(Some(last.line));
        }
        let indentation = self.destination.indentation(end);
        for comment in self.destination.inline_comments(index) {
            self.output.push(
                side,
                Some(comment.line),
                format!("{indentation}{}", comment.raw.trim()),
            );
            last_destination = Some(comment.line);
        }
        let trailing = rehomed(self, self.destination.external_trailing(index));
        last_destination = self.push_external_trailing(side, index, &trailing).or(last_destination);
        Emission { last_destination, keeps_blank_progress: false }
    }
}
