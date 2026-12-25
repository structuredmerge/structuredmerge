//! Pairs statements and walks the destination in order.
//!
//! Mirrors the gem's `TopLevelMergeRunner` and `RecursiveNodeBodyMerger`.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::analysis::{Analysis, ContainerKind, Nested, check_examples, is_blank, rename_receiver};
use super::emit::{Emission, Merger, Output, Side, append_inline};
use super::pragma::{self, prefix_lines};
use super::signature::Signature;
use super::{MergeError, MergeOptions, Preference, TemplateOnlyPlacement};

/// Below this Jaccard score two definitions are not the same one renamed.
const SIMILARITY_THRESHOLD: f64 = 0.6;
/// Shorter bodies would match by accident.
const MIN_BODY_TOKENS: usize = 3;

type BySignature<'a> = HashMap<&'a Signature, Vec<usize>>;

pub(super) fn merge(
    template: &str,
    destination: &str,
    options: &MergeOptions,
    template_var: Option<&str>,
    destination_var: Option<&str>,
) -> Result<Output, MergeError> {
    let template_analysis =
        Analysis::new(template, options, template_var, MergeError::TemplateParse)?;
    let destination_analysis =
        Analysis::new(destination, options, destination_var, MergeError::DestinationParse)?;
    check_examples(&template_analysis, &destination_analysis, options)?;
    let plan = Plan::new(&template_analysis, &destination_analysis, options);
    let mut merger = Merger::new(template_analysis, destination_analysis, options);
    merger.run(plan)?;
    let mut output = merger.output;

    let merged = output.source();
    let pinned = pragma::pin(&merged, template, destination, options);
    if pinned != merged {
        // Line origins only matter to an enclosing body, which cannot tell
        // them apart once lines moved. The gem keeps them by position too.
        let lines = pinned.strip_suffix('\n').unwrap_or(&pinned).split('\n').map(str::to_string);
        let mut origins = output.lines.into_iter().map(|line| (line.template, line.destination));
        output = Output::default();
        for text in lines {
            let (template, destination) = origins.next().unwrap_or_default();
            output.lines.push(super::emit::OutputLine { text, template, destination });
        }
        // Taking a pragma out joins the gaps above and below it.
        output.collapse_blank_runs();
    }
    Ok(output)
}

/// The pairing, decided before anything is written.
struct Plan {
    /// Template statements with the same signature, per destination statement.
    candidates: Vec<Option<Vec<usize>>>,
    signature_ids: Vec<usize>,
    /// The template statement each destination statement will be paired with.
    pairs: Vec<Option<usize>>,
    /// Template-only runs, keyed by the matched statement above them.
    groups: BTreeMap<Option<usize>, Vec<usize>>,
}

impl Plan {
    fn new(template: &Analysis, destination: &Analysis, options: &MergeOptions) -> Self {
        let by_template = by_signature(template);
        let by_destination = by_signature(destination);
        let mut ids = HashMap::new();
        let mut signature_ids = vec![];
        let mut candidates = vec![];
        let mut used: HashMap<&Signature, usize> = HashMap::new();
        let mut pairs = vec![];
        for statement in &destination.statements {
            let next = ids.len();
            signature_ids.push(*ids.entry(&statement.signature).or_insert(next));
            let same = by_template.get(&statement.signature);
            candidates.push(same.cloned());
            let cursor = used.entry(&statement.signature).or_default();
            let pair = same.and_then(|same| same.get(*cursor).copied());
            *cursor += usize::from(pair.is_some());
            pairs.push(pair);
        }

        let mut groups: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
        if options.add_template_only_nodes {
            let renamed = renamed(template, destination, &by_template, &by_destination);
            let mut moved = HashSet::new();
            for (statement, pair) in destination.statements.iter().zip(&pairs) {
                let ours = pair.map(|ours| &template.statements[ours]);
                if ours.is_none() && options.remove_template_missing_nodes {
                    continue;
                }
                let merges = ours.is_some_and(|ours| ours.merges_with(statement));
                if ours.is_some() && !merges && options.preference == Preference::Template {
                    // Nothing nested in it is kept when the template's is written
                    // instead.
                    continue;
                }
                let ours = ours.map_or(&[][..], |ours| &ours.nested);
                kept_nested(&mut moved, &statement.nested, ours, !merges, options);
            }
            let mut anchor = None;
            for (index, statement) in template.statements.iter().enumerate() {
                let signature = &statement.signature;
                if by_destination.contains_key(signature)
                    || renamed.contains(signature)
                    || moved.contains(signature)
                {
                    anchor = Some(index);
                } else {
                    groups.entry(anchor).or_default().push(index);
                }
            }
        }
        Self { candidates, signature_ids, pairs, groups }
    }

    /// A repeated statement waits when an earlier template statement is still
    /// to come and the same statement appears again later.
    fn defers(&self, position: usize, pair: usize, consumed: &HashSet<usize>) -> bool {
        let later = position + 1..self.pairs.len();
        later.clone().any(|other| self.signature_ids[other] == self.signature_ids[position])
            && later
                .filter_map(|other| self.pairs[other])
                .any(|other| other < pair && !consumed.contains(&other))
    }
}

/// Collects the nested destination statements that stay in the result. Only a
/// body merged statement by statement can lose one of its statements.
fn kept_nested<'a>(
    found: &mut HashSet<&'a Signature>,
    theirs: &'a [Nested],
    ours: &[Nested],
    kept_whole: bool,
    options: &MergeOptions,
) {
    let mut used = vec![false; ours.len()];
    for child in theirs {
        let pair = (0..ours.len()).find(|&at| !used[at] && ours[at].signature == child.signature);
        if let Some(at) = pair {
            used[at] = true;
        }
        let pair = pair.map(|at| &ours[at]);
        if !kept_whole && pair.is_none() && options.remove_template_missing_nodes {
            continue;
        }
        found.insert(&child.signature);
        let merges = pair.is_some_and(|ours| ours.merges_with(child));
        if !kept_whole && pair.is_some() && !merges && options.preference == Preference::Template {
            continue;
        }
        let ours = pair.map_or(&[][..], |ours| &ours.nested);
        kept_nested(found, &child.nested, ours, kept_whole || !merges, options);
    }
}

fn by_signature(analysis: &Analysis) -> BySignature<'_> {
    let mut map = BySignature::new();
    for (index, statement) in analysis.statements.iter().enumerate() {
        map.entry(&statement.signature).or_default().push(index);
    }
    map
}

/// Lowercase words of two or more characters, as `/[[:alpha:]][[:alnum:]_-]+/`.
fn tokens(source: &str) -> HashSet<String> {
    let source = source.to_lowercase();
    let mut found = HashSet::new();
    for run in source
        .split(|character: char| !(character.is_alphanumeric() || matches!(character, '_' | '-')))
    {
        let word = run.trim_start_matches(|character: char| !character.is_alphabetic());
        if word.chars().nth(1).is_some() {
            found.insert(word.to_string());
        }
    }
    found
}

/// Signatures of template definitions that a destination definition with a
/// similar body stands in for.
fn renamed<'a>(
    template: &'a Analysis,
    destination: &'a Analysis,
    by_template: &BySignature<'a>,
    by_destination: &BySignature<'a>,
) -> HashSet<&'a Signature> {
    let unmatched = |analysis: &'a Analysis, own: &BySignature<'a>, other: &BySignature<'a>| {
        let mut found = vec![];
        for (index, statement) in analysis.statements.iter().enumerate() {
            if other.contains_key(&statement.signature) || own[&statement.signature][0] != index {
                continue;
            }
            let words = statement.body_text.as_deref().map(tokens).unwrap_or_default();
            if words.len() >= MIN_BODY_TOKENS {
                found.push((&statement.signature, words));
            }
        }
        found
    };
    let ours = unmatched(template, by_template, by_destination);
    let theirs = unmatched(destination, by_destination, by_template);
    let mut scored = vec![];
    for (ours, our_words) in &ours {
        for (theirs, their_words) in &theirs {
            let shared = our_words.intersection(their_words).count();
            #[allow(clippy::cast_precision_loss)]
            let score = shared as f64 / our_words.union(their_words).count() as f64;
            if score > SIMILARITY_THRESHOLD {
                scored.push((score, *ours, *theirs));
            }
        }
    }
    scored.sort_by(|left, right| right.0.total_cmp(&left.0));
    let (mut renamed, mut taken) = (HashSet::new(), HashSet::new());
    for (_, ours, theirs) in scored {
        if !renamed.contains(ours) && taken.insert(theirs) {
            renamed.insert(ours);
        }
    }
    renamed
}

impl Merger<'_> {
    fn run(&mut self, plan: Plan) -> Result<(), MergeError> {
        let everything = 0..self.template.statements.len();
        let paired: HashSet<usize> = plan.pairs.iter().flatten().copied().collect();
        let kept: Vec<usize> = everything
            .clone()
            .filter(|index| self.options.add_template_only_nodes || paired.contains(index))
            .collect();
        self.template_orphans = self.template.orphans(&kept);
        let kept: Vec<usize> = (0..plan.pairs.len())
            .filter(|&index| {
                !self.options.remove_template_missing_nodes || plan.pairs[index].is_some()
            })
            .collect();
        self.destination_orphans = self.destination.orphans(&kept);

        let at_tail =
            self.options.template_only_placement == TemplateOnlyPlacement::DestinationTail;
        let mut consumed = HashSet::new();
        let mut used: HashMap<usize, usize> = HashMap::new();
        let mut last = self.push_destination_prefix();
        if !at_tail {
            self.push_group(&plan.groups, None, &mut consumed);
        }
        for position in 0..plan.pairs.len() {
            last = self.place(position, &plan, &mut consumed, &mut used, last)?;
            if at_tail {
                continue;
            }
            for (anchor, group) in &plan.groups {
                let reached = anchor.is_some_and(|anchor| consumed.contains(&anchor));
                let Some(first) = group.iter().copied().find(|index| !consumed.contains(index))
                else {
                    continue;
                };
                let earlier_pending = plan.pairs[position + 1..]
                    .iter()
                    .flatten()
                    .any(|other| *other < first && !consumed.contains(other));
                if reached && !earlier_pending {
                    self.push_group(&plan.groups, *anchor, &mut consumed);
                }
            }
        }
        if at_tail {
            if self.options.add_template_only_nodes {
                for index in everything.filter(|index| !consumed.contains(index)) {
                    if self.may_add(index) {
                        if self.output.lines.last().is_some_and(|line| !line.text.is_empty()) {
                            self.output.push(Side::Destination, None, String::new());
                        }
                        self.push_statement(Side::Template, index, None);
                    }
                }
            }
        } else {
            for anchor in plan.groups.keys() {
                self.push_group(&plan.groups, *anchor, &mut consumed);
            }
        }

        let end = self.destination.lines.len();
        // Only what follows the last line with content. Blank lines above that one
        // were written with their owner, or belong to replaced comments.
        let content = self.destination.lines.iter().rposition(|line| !is_blank(line));
        let rest = last.max(content.map_or(0, |index| index + 1)) + 1..=end;
        for number in rest {
            if self.destination.is_blank_line(number) {
                self.output.push(Side::Destination, Some(number), self.destination.text(number));
            }
        }
        self.output.collapse_blank_runs();
        Ok(())
    }

    fn may_add(&self, index: usize) -> bool {
        self.options.merge_template_requires || !self.template.statements[index].requires
    }

    fn push_group(
        &mut self,
        groups: &BTreeMap<Option<usize>, Vec<usize>>,
        anchor: Option<usize>,
        consumed: &mut HashSet<usize>,
    ) {
        for &index in groups.get(&anchor).into_iter().flatten() {
            if consumed.insert(index) && self.may_add(index) {
                self.push_statement(Side::Template, index, None);
            }
        }
    }

    /// Writes one destination statement, or its paired version, and returns the
    /// last destination line accounted for.
    fn place(
        &mut self,
        position: usize,
        plan: &Plan,
        consumed: &mut HashSet<usize>,
        used: &mut HashMap<usize, usize>,
        last: usize,
    ) -> Result<usize, MergeError> {
        let statement = &self.destination.statements[position];
        let end = statement.end;
        let cursor = used.entry(plan.signature_ids[position]).or_default();
        let candidates = plan.candidates[position].as_deref().unwrap_or_default();
        let pair = candidates.get(*cursor).copied();
        let identity = |source: &str| source.replace("\r\n", "\n").trim().to_string();
        let own = identity(&self.destination.source[statement.start_offset..statement.end_offset]);
        let repeated = !candidates.is_empty()
            && candidates.iter().all(|index| consumed.contains(index))
            && candidates.iter().any(|&index| {
                let statement = &self.template.statements[index];
                identity(&self.template.source[statement.start_offset..statement.end_offset]) == own
            });
        if repeated || pair.is_some_and(|pair| plan.defers(position, pair, consumed)) {
            if let Some(gap) = self.destination.leading_gap(position) {
                self.output.drop_trailing_blanks(gap.end + 1 - gap.start);
            }
            return Ok(end);
        }

        let last = self.push_destination_gap(last, position);
        let Some(pair) = pair else {
            if self.options.remove_template_missing_nodes {
                let emission = self.push_comments_of_removed(position);
                return Ok(last.max(emission.last_destination.unwrap_or(0)));
            }
            let emission = self.push_statement(Side::Destination, position, None);
            return Ok(last.max(end).max(emission.last_destination.unwrap_or(0)));
        };
        consumed.insert(pair);
        *cursor += 1;
        let (emission, side) = if self.merges_bodies(pair, position)? {
            (self.merge_bodies(pair, position)?, self.preferred())
        } else if self.preferred() == Side::Template {
            (self.push_matched_template(pair, position), Side::Template)
        } else {
            (self.push_statement(Side::Destination, position, Some(pair)), Side::Destination)
        };
        let last = last.max(end).max(emission.last_destination.unwrap_or(0));
        let written_end = match side {
            Side::Template => self.template.statements[pair].end,
            Side::Destination => end,
        };
        let blank_below = self.analysis(side).is_blank_line(written_end + 1)
            && self.destination.is_blank_line(end + 1);
        Ok(if emission.keeps_blank_progress && blank_below { last.max(end + 1) } else { last })
    }

    fn merges_bodies(&self, template: usize, destination: usize) -> Result<bool, MergeError> {
        let ours = &self.template.statements[template];
        let theirs = &self.destination.statements[destination];
        if !ours.merges_with(theirs) {
            return Ok(false);
        }
        let (Some(our_body), Some(their_body)) = (&ours.container, &theirs.container) else {
            return Ok(false);
        };
        for (container, statement) in [(our_body, ours), (their_body, theirs)] {
            if let Some(construct) = container.refusal {
                return Err(MergeError::unsupported(construct, statement.start));
            }
        }
        debug_assert_ne!(our_body.kind, ContainerKind::Begin);
        Ok(true)
    }

    fn merge_bodies(
        &mut self,
        template: usize,
        destination: usize,
    ) -> Result<Emission, MergeError> {
        let preferred = self.preferred();
        let index = |side| if side == Side::Template { template } else { destination };
        let source = index(preferred);
        let template_var = self.template.gemspec_var.clone();
        let destination_var = self.destination.gemspec_var.clone();
        // Two names for the gemspec variable: the template's is used throughout.
        let renamed = match (&template_var, &destination_var) {
            (Some(ours), Some(theirs)) if ours != theirs => Some((theirs.clone(), ours.clone())),
            _ => None,
        };
        let our_text = self.template.body(template).text();
        let mut their_text = self.destination.body(destination).text();
        if let Some((from, to)) = &renamed {
            their_text = rename_receiver(&their_text, from, to);
        }
        let canonical = renamed.as_ref().map(|(_, to)| to.as_str());
        let ours_start = self.template.statements[template].start;
        let mut body = if our_text.is_empty() && their_text.is_empty() {
            Output::default()
        } else {
            let options = MergeOptions {
                merge_template_requires: false,
                template_only_placement: TemplateOnlyPlacement::AfterAnchor,
                ..self.options.clone()
            };
            merge(
                &our_text,
                &their_text,
                &options,
                canonical.or(template_var.as_deref()),
                canonical.or(destination_var.as_deref()),
            )
            .map_err(|error| match error {
                // Both files parsed, so this is `next`, `break`, `yield` or
                // the like, which only parse inside their block or method.
                MergeError::TemplateParse(_) | MergeError::DestinationParse(_) => {
                    MergeError::unsupported("body that does not parse on its own", ours_start)
                }
                error => error,
            })?
        };

        let ours = &self.template.statements[template];
        let theirs = &self.destination.statements[destination];
        let (our_start, our_end) = (ours.start, ours.end);
        let (their_start, their_end) = (theirs.start, theirs.end);
        let mut skipped = None;
        let mut our_comments = ours.leading.clone();
        if !self.written_comments.is_empty() {
            let prefix = prefix_lines(&our_comments);
            our_comments.retain(|comment| {
                let written = prefix.contains(&comment.line);
                if written {
                    skipped = Some(comment.line);
                }
                !written
            });
        }
        let mut their_comments = theirs.leading.clone();
        their_comments.retain(|comment| !self.written_comments.contains(&comment.line));
        let use_ours =
            preferred == Side::Template && (!our_comments.is_empty() || their_comments.is_empty());
        let (side, comments) = if use_ours {
            (Side::Template, our_comments.clone())
        } else {
            (Side::Destination, their_comments.clone())
        };
        if side == Side::Template {
            self.push_floating_destination(&comments, &their_comments);
        }
        let leading = comments.clone();
        let (comments, mut previous) = self.drop_written(side, comments, &leading);
        self.emitted.track(side, &comments, false);
        match side {
            Side::Template => self.claim_replaced(Side::Destination, &their_comments),
            Side::Destination => self.claim_replaced(Side::Template, &our_comments),
        }
        let start = if side == Side::Template { our_start } else { their_start };
        let dropped = previous;
        if side == Side::Template {
            previous = previous.max(skipped);
        }
        self.push_leading(side, &comments, previous);
        if let (true, Some(dropped)) = (comments.is_empty(), dropped) {
            self.push_gap_after_written(side, dropped, start);
        }
        let mut last_destination = None;
        if let Some(last) = comments.last() {
            let blank = self.push_blanks_between(side, last.line, start);
            if side == Side::Destination {
                last_destination = blank.or(Some(last.line));
            }
        }

        let layout = self.analysis(preferred).body(source);
        let (header, header_end) = (layout.header(), layout.header_end());
        let mut opening = layout.opening();
        let mut closing = layout.closing();
        if let (Side::Destination, Some((from, to))) = (preferred, &renamed) {
            opening = opening.replacen(&format!("|{from}|"), &format!("|{to}|"), 1);
        }
        let borrows_comment = |line| {
            preferred == Side::Template
                && self.template.boundary_comments(template, line).is_empty()
        };
        if borrows_comment(our_start) && !layout.on_opening_line() {
            opening = append_inline(
                opening,
                &self.destination.boundary_comments(destination, their_start),
            );
        }
        if layout.on_opening_line() && !body.lines.is_empty() {
            opening.push_str(&body.lines.remove(0).text);
        }
        if borrows_comment(our_end) {
            closing =
                append_inline(closing, &self.destination.boundary_comments(destination, their_end));
        }
        if layout.on_closing_line()
            && let Some(line) = body.lines.pop()
        {
            closing = format!("{}{closing}", line.text);
        }
        let our_lines = self.template.body(template).source_lines();
        let their_lines = self.destination.body(destination).source_lines();
        let origin =
            |lines: &[usize], number: Option<usize>| lines.get(number?.checked_sub(1)?).copied();
        for line in &mut body.lines {
            line.template = origin(&our_lines, line.template);
            line.destination = origin(&their_lines, line.destination);
        }
        let (start, end) = match preferred {
            Side::Template => (our_start, our_end),
            Side::Destination => (their_start, their_end),
        };
        for (line, text) in (start..).zip(header) {
            self.output.push(preferred, Some(line), text);
        }
        self.output.push(preferred, Some(header_end), opening);
        self.output.lines.append(&mut body.lines);
        self.output.push(preferred, Some(end), closing);

        let mut trailing_side = preferred;
        let mut trailing = self.analysis(preferred).external_trailing(source);
        if preferred == Side::Template && trailing.is_empty() {
            trailing_side = Side::Destination;
            trailing = self.destination.external_trailing(destination);
        }
        if !trailing.is_empty() {
            let end = if trailing_side == Side::Template { our_end } else { their_end };
            let mut written = self.push_external_trailing(trailing_side, end, &trailing);
            if trailing_side == Side::Template {
                written = self.push_added_trailing(destination, &trailing);
            }
            last_destination = written.or(last_destination);
            return Ok(Emission { last_destination, keeps_blank_progress: true });
        }
        let gap =
            self.analysis(preferred).trailing_gap(source).filter(|gap| gap.controlled_by(source));
        let below = match gap {
            Some(gap) => {
                let lines: Vec<String> =
                    (gap.start..=gap.end).map(|line| self.analysis(preferred).text(line)).collect();
                for (line, text) in (gap.start..).zip(lines) {
                    self.output.push(preferred, Some(line), text);
                }
                Some(gap.end)
            }
            None if self.analysis(preferred).line(end + 1).is_some_and(is_blank) => {
                self.output.push(preferred, Some(end + 1), String::new());
                Some(end + 1)
            }
            None => None,
        };
        if preferred == Side::Destination {
            last_destination = below.or(last_destination);
        }
        Ok(Emission { last_destination, keeps_blank_progress: true })
    }
}
