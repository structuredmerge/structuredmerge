//! One parsed side of a merge: statements, who owns which comment, and gaps.
//!
//! Mirrors the gem's `FileAnalysis`, `NodeBodyLayout` and
//! `Ast::Merge::Layout::Augmenter`. Everything is copied out of the Prism tree
//! so the merger works on plain data.

use std::collections::{HashMap, HashSet};

use ruby_prism::Node;

use super::signature::{Signature, SignatureContext, is_block, line, text};
use super::{MergeError, MergeOptions};
use crate::prism_tree::children;

#[derive(Clone, Debug)]
pub(super) struct Comment {
    pub(super) line: usize,
    pub(super) text: String,
}

#[derive(Clone, Debug)]
pub(super) struct InlineComment {
    pub(super) line: usize,
    pub(super) raw: String,
    pub(super) separator: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ContainerKind {
    Class,
    Module,
    SingletonClass,
    Call,
    Begin,
}

/// A statement whose body can be merged statement by statement.
#[derive(Debug)]
pub(super) struct Container {
    pub(super) kind: ContainerKind,
    /// The body has statements the gem considers mergeable.
    pub(super) mergeable: bool,
    /// Why this body cannot be merged without losing source, if so.
    pub(super) refusal: Option<&'static str>,
    first: Option<(usize, usize)>,
    last: Option<(usize, usize)>,
    header_end: usize,
    body_end: usize,
}

#[derive(Debug)]
pub(super) struct Statement {
    pub(super) start: usize,
    pub(super) end: usize,
    /// Last line including heredoc bodies, which Prism leaves out of `end`.
    pub(super) effective_end: usize,
    pub(super) start_offset: usize,
    pub(super) end_offset: usize,
    pub(super) signature: Signature,
    /// What the gem calls the statement when it pairs doc comments.
    name: Option<String>,
    /// Statements nested in conditionals, `begin` and blocks.
    pub(super) nested: Vec<Nested>,
    pub(super) requires: bool,
    /// Body source of definitions, for similarity matching.
    pub(super) body_text: Option<String>,
    pub(super) container: Option<Container>,
    pub(super) leading: Vec<Comment>,
    pub(super) trailing: Vec<Comment>,
}

impl Statement {
    /// Whether the gem merges the bodies of these two statement by statement.
    pub(super) fn merges_with(&self, other: &Self) -> bool {
        merges(self.container.as_ref(), other.container.as_ref())
    }
}

/// A statement inside a conditional, `begin` or block of a top level statement.
#[derive(Debug)]
pub(super) struct Nested {
    pub(super) signature: Signature,
    container: Option<Container>,
    pub(super) nested: Vec<Nested>,
}

impl Nested {
    /// Whether the gem merges the bodies of these two statement by statement.
    pub(super) fn merges_with(&self, other: &Self) -> bool {
        merges(self.container.as_ref(), other.container.as_ref())
    }
}

fn merges(own: Option<&Container>, other: Option<&Container>) -> bool {
    match (own, other) {
        (Some(own), Some(other)) => own.kind == other.kind && own.mergeable && other.mergeable,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Gap {
    pub(super) start: usize,
    pub(super) end: usize,
    before: Option<usize>,
    after: Option<usize>,
}

impl Gap {
    /// A gap belongs to the statement after it, or to the last one at the end.
    pub(super) fn controlled_by(&self, owner: usize) -> bool {
        self.after.or(self.before) == Some(owner)
    }

    pub(super) fn is_postlude(&self) -> bool {
        self.after.is_none()
    }
}

#[derive(Debug)]
pub(super) struct Analysis {
    pub(super) source: String,
    pub(super) lines: Vec<String>,
    line_offsets: Vec<usize>,
    pub(super) statements: Vec<Statement>,
    pub(super) gemspec_var: Option<String>,
    comments: Vec<Comment>,
    gaps: Vec<Gap>,
}

pub(super) fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

pub(super) fn chomp(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

/// Whether a comment is a freeze or coverage directive. These protect or wrap
/// the code around them, which this port does not do yet.
fn is_directive(comment: &str, freeze_token: &str) -> bool {
    let content = comment.trim_start_matches('#').trim_start().to_ascii_lowercase();
    let token = freeze_token.to_ascii_lowercase();
    let simplecov = content.strip_prefix("simplecov").map(str::trim_start);
    let simplecov = simplecov.and_then(|rest| rest.strip_prefix(':')).map(str::trim_start);
    content.starts_with(":nocov:")
        || simplecov.is_some_and(|rest| rest.starts_with("disable") || rest.starts_with("enable"))
        || (!token.is_empty()
            && (content.contains(&format!("{token}:freeze"))
                || content.contains(&format!("{token}:unfreeze"))))
}

impl Analysis {
    pub(super) fn new(
        source: &str,
        options: &MergeOptions,
        gemspec_var: Option<&str>,
        parse_error: fn(Vec<String>) -> MergeError,
    ) -> Result<Self, MergeError> {
        let parsed = ruby_prism::parse(source.as_bytes());
        if parsed.is_failure() {
            return Err(parse_error(parsed.errors().map(|error| text(error.message())).collect()));
        }
        if let Some(data) = parsed.data_loc() {
            return Err(MergeError::unsupported("__END__ data", line(data.start_line())));
        }

        let lines: Vec<String> = source.split_inclusive('\n').map(str::to_string).collect();
        let mut offset = 0;
        let line_offsets = lines
            .iter()
            .map(|line| {
                let start = offset;
                offset += line.len();
                start
            })
            .collect();
        let program = parsed.node().as_program_node().expect("Prism returns a program");
        let nodes: Vec<Node<'_>> = program.statements().body().iter().collect();
        let gemspec_var =
            gemspec_var.map(str::to_string).or_else(|| nodes.iter().find_map(gemspec_block_var));
        let mut analysis = Self {
            source: source.to_string(),
            lines,
            line_offsets,
            statements: vec![],
            gemspec_var,
            comments: vec![],
            gaps: vec![],
        };

        let mut offsets = vec![];
        for comment in parsed.comments() {
            let at = line(comment.location().start_line());
            let source = text(comment.text());
            if source.starts_with("=begin") {
                return Err(MergeError::unsupported("=begin comment", at));
            }
            offsets.push(comment.location().start() as usize);
            analysis.comments.push(Comment { line: at, text: source });
        }
        if nodes.is_empty() && !analysis.lines.is_empty() {
            return Err(MergeError::unsupported("file without statements", 1));
        }

        let mut statements = vec![];
        {
            let context = SignatureContext {
                signatures: options.signatures,
                gemspec_var: analysis.gemspec_var.as_deref(),
            };
            for node in &nodes {
                statements.push(analysis.statement(node, &context));
            }
        }
        analysis.statements = statements;
        for comment in &analysis.comments {
            if analysis.is_top_level(comment.line)
                && is_directive(&comment.text, &options.freeze_token)
            {
                return Err(MergeError::unsupported("freeze or coverage directive", comment.line));
            }
        }
        analysis.assign_comments(&offsets);
        analysis.gaps = analysis.blank_gaps();
        Ok(analysis)
    }

    fn statement(&self, node: &Node<'_>, context: &SignatureContext<'_>) -> Statement {
        let location = node.location();
        let end_offset = location.end() as usize;
        let mut nested = vec![];
        self.nested(node, context, &mut nested);
        let body = match node {
            Node::DefNode { .. } => node.as_def_node().unwrap().body(),
            Node::ClassNode { .. } => node.as_class_node().unwrap().body(),
            Node::ModuleNode { .. } => node.as_module_node().unwrap().body(),
            _ => None,
        };
        Statement {
            start: line(location.start_line()),
            end: line(location.end_line()),
            effective_end: effective_end(node),
            start_offset: location.start() as usize,
            end_offset,
            signature: context.of(node),
            name: owner_name(node),
            nested,
            requires: node.as_call_node().is_some_and(|call| {
                matches!(call.name().as_slice(), b"require" | b"require_relative")
            }),
            body_text: body.map(|body| text(body.location().as_slice())),
            container: self.container(node),
            leading: vec![],
            trailing: vec![],
        }
    }

    /// Collects what sits inside conditionals, `begin` and blocks, where a moved
    /// statement is plausible. Definitions are separate scopes and are skipped.
    fn nested(&self, node: &Node<'_>, context: &SignatureContext<'_>, found: &mut Vec<Nested>) {
        let mut bodies = vec![];
        match node {
            Node::IfNode { .. } => {
                let node = node.as_if_node().unwrap();
                bodies.push(node.statements());
                if let Some(subsequent) = node.subsequent() {
                    if let Some(other) = subsequent.as_else_node() {
                        bodies.push(other.statements());
                    } else {
                        self.nested(&subsequent, context, found);
                    }
                }
            }
            Node::UnlessNode { .. } => {
                let node = node.as_unless_node().unwrap();
                bodies.push(node.statements());
                bodies.push(node.else_clause().and_then(|clause| clause.statements()));
            }
            Node::BeginNode { .. } => {
                let node = node.as_begin_node().unwrap();
                bodies.push(node.statements());
                bodies.push(node.rescue_clause().and_then(|clause| clause.statements()));
                bodies.push(node.else_clause().and_then(|clause| clause.statements()));
                bodies.push(node.ensure_clause().and_then(|clause| clause.statements()));
            }
            Node::CallNode { .. } => {
                let block = node.as_call_node().unwrap().block();
                if is_block(block.as_ref()) {
                    let body = block.and_then(|block| block.as_block_node()?.body());
                    bodies.push(body.and_then(|body| body.as_statements_node()));
                }
            }
            _ => {}
        }
        for child in
            bodies.into_iter().flatten().flat_map(|body| body.body().iter().collect::<Vec<_>>())
        {
            let mut nested = vec![];
            self.nested(&child, context, &mut nested);
            found.push(Nested {
                signature: context.of(&child),
                container: self.container(&child),
                nested,
            });
        }
    }

    fn container(&self, node: &Node<'_>) -> Option<Container> {
        let location = node.location();
        let (start, end) = (line(location.start_line()), line(location.end_line()));
        if start == end {
            return None;
        }
        // Header is `(last header line, body, first line after the body)`.
        let (kind, header_end, body, body_close) = match node {
            Node::ClassNode { .. } => {
                let node = node.as_class_node().unwrap();
                let header = node.superclass().unwrap_or_else(|| node.constant_path()).location();
                (
                    ContainerKind::Class,
                    line(header.end_line()),
                    node.body(),
                    node.end_keyword_loc().start_line(),
                )
            }
            Node::ModuleNode { .. } => {
                let node = node.as_module_node().unwrap();
                let header = node.constant_path().location();
                (
                    ContainerKind::Module,
                    line(header.end_line()),
                    node.body(),
                    node.end_keyword_loc().start_line(),
                )
            }
            Node::SingletonClassNode { .. } => {
                let node = node.as_singleton_class_node().unwrap();
                let header = node.expression().location();
                (
                    ContainerKind::SingletonClass,
                    line(header.end_line()),
                    node.body(),
                    node.end_keyword_loc().start_line(),
                )
            }
            Node::CallNode { .. } => {
                let block = node.as_call_node().unwrap().block()?;
                let block = block.as_block_node()?;
                let parameters = block.parameters();
                let parameters = parameters.map_or(0, |found| line(found.location().end_line()));
                (
                    ContainerKind::Call,
                    line(block.opening_loc().start_line()).max(parameters),
                    block.body(),
                    block.closing_loc().start_line(),
                )
            }
            Node::BeginNode { .. } => {
                return Some(Container {
                    kind: ContainerKind::Begin,
                    mergeable: true,
                    refusal: Some("begin block"),
                    first: None,
                    last: None,
                    header_end: start,
                    body_end: 0,
                });
            }
            _ => return None,
        };
        let body_close = line(body_close);
        // Its text is where the body would start.
        let heredoc_in_header = children(node)
            .iter()
            .take_while(|child| {
                body.as_ref().is_none_or(|body| child.location().start() < body.location().start())
            })
            .any(|child| child.as_block_node().is_none() && effective_end(child) > header_end);
        let statements: Vec<Node<'_>> = body
            .as_ref()
            .and_then(|body| Some(body.as_statements_node()?.body().iter().collect()))
            .unwrap_or_default();
        let edge = |node: Option<&Node<'_>>, last: bool| {
            node.map(|node| {
                let location = node.location();
                if last {
                    (line(location.end_line()), location.end() as usize)
                } else {
                    (line(location.start_line()), location.start() as usize)
                }
            })
        };
        let refusal = if statements.is_empty()
            && self.comments.iter().any(|comment| comment.line > start && comment.line < end)
        {
            Some("body with only comments")
        } else {
            None
        };
        Some(Container {
            kind,
            mergeable: !heredoc_in_header
                && match kind {
                    ContainerKind::Call => statements.iter().any(is_mergeable),
                    // With its own rescue the body is not a list of statements.
                    _ => body.is_none() || !statements.is_empty(),
                },
            refusal,
            first: edge(statements.first(), false),
            last: edge(statements.last(), true),
            header_end,
            body_end: body_close.saturating_sub(1),
        })
    }

    /// Gives each comment outside a statement to the statement ending on its
    /// line, else to the next statement, else to the last one.
    fn assign_comments(&mut self, offsets: &[usize]) {
        let mut next = 0;
        for (comment, &offset) in self.comments.iter().zip(offsets) {
            while next < self.statements.len() && self.statements[next].end_offset <= offset {
                next += 1;
            }
            let same_line = next > 0 && self.statements[next - 1].end == comment.line;
            match self.statements.get_mut(next) {
                Some(statement) if statement.start_offset < offset => {}
                Some(statement) if !same_line => statement.leading.push(comment.clone()),
                _ if next > 0 => self.statements[next - 1].trailing.push(comment.clone()),
                _ => {}
            }
        }
    }

    fn blank_gaps(&self) -> Vec<Gap> {
        let mut by_start = HashMap::new();
        let mut by_end = HashMap::new();
        for (index, statement) in self.statements.iter().enumerate() {
            by_start.entry(statement.start).or_insert(index);
            by_end.insert(statement.end, index);
        }
        let mut gaps = vec![];
        let mut number = 1;
        while number <= self.lines.len() {
            if !is_blank(&self.lines[number - 1]) {
                number += 1;
                continue;
            }
            let start = number;
            while number <= self.lines.len() && is_blank(&self.lines[number - 1]) {
                number += 1;
            }
            let before = by_end.get(&(start - 1)).copied();
            let after = by_start.get(&number).copied();
            if before.is_some() || after.is_some() {
                gaps.push(Gap { start, end: number - 1, before, after });
            }
        }
        gaps
    }

    pub(super) fn leading_gap(&self, owner: usize) -> Option<Gap> {
        self.gaps.iter().rev().find(|gap| gap.after == Some(owner)).copied()
    }

    pub(super) fn trailing_gap(&self, owner: usize) -> Option<Gap> {
        self.gaps.iter().rev().find(|gap| gap.before == Some(owner)).copied()
    }

    /// The line without its newline, or `None` past the end.
    pub(super) fn line(&self, number: usize) -> Option<&str> {
        self.lines.get(number.checked_sub(1)?).map(|line| chomp(line))
    }

    pub(super) fn text(&self, number: usize) -> String {
        self.line(number).unwrap_or_default().to_string()
    }

    pub(super) fn is_blank_line(&self, number: usize) -> bool {
        self.line(number).is_some_and(is_blank)
    }

    pub(super) fn is_comment_line(&self, number: usize) -> bool {
        self.line(number).is_some_and(|line| line.trim_start().starts_with('#'))
    }

    pub(super) fn indentation(&self, number: usize) -> String {
        let line = self.text(number);
        line[..line.len() - line.trim_start().len()].to_string()
    }

    /// Whether a line is outside every multi-line statement's body.
    fn is_top_level(&self, number: usize) -> bool {
        !self.statements.iter().any(|statement| statement.start < number && number <= statement.end)
    }

    fn inline(&self, comment: &Comment) -> InlineComment {
        let raw = chomp(&comment.text).to_string();
        let line = self.text(comment.line);
        let prefix = line.rfind(&raw).map_or("", |at| &line[..at]);
        let separator = &prefix[prefix.trim_end_matches([' ', '\t']).len()..];
        InlineComment { line: comment.line, separator: separator.to_string(), raw }
    }

    /// Comments on the statement's own lines, after its code.
    pub(super) fn inline_comments(&self, index: usize) -> Vec<InlineComment> {
        let statement = &self.statements[index];
        let own = statement.trailing.iter();
        own.filter(|comment| comment.line <= statement.end && !self.is_comment_line(comment.line))
            .map(|comment| self.inline(comment))
            .collect()
    }

    /// Comments on a container's opening or closing line.
    pub(super) fn boundary_comments(&self, index: usize, number: usize) -> Vec<InlineComment> {
        let statement = &self.statements[index];
        let mut found: Vec<InlineComment> = self
            .inline_comments(index)
            .into_iter()
            .filter(|comment| comment.line == number)
            .collect();
        if (number == statement.start || number == statement.end) && !self.is_comment_line(number) {
            for comment in self.comments.iter().filter(|comment| comment.line == number) {
                let inline = self.inline(comment);
                if !found.iter().any(|known| known.raw == inline.raw) {
                    found.push(inline);
                }
            }
        }
        found
    }

    /// Full-line comments directly below a statement that belong to it.
    pub(super) fn external_trailing(&self, index: usize) -> Vec<Comment> {
        let statement = &self.statements[index];
        let outside =
            |comment: &&Comment| comment.line < statement.start || comment.line > statement.end;
        let mut found: Vec<Comment> = statement.trailing.iter().filter(outside).cloned().collect();
        let mut below = vec![];
        let mut number = statement.end + 1;
        while let Some(comment) = self.comments.iter().find(|comment| comment.line == number) {
            if !self.is_comment_line(number) {
                break;
            }
            below.push(comment.clone());
            number += 1;
        }
        if !below.is_empty() && self.line(number).is_none_or(is_blank) {
            for comment in below {
                if !found.iter().any(|known| known.line == comment.line) {
                    found.push(comment);
                }
            }
        }
        found
    }

    /// Comment blocks whose owner is not kept, attached to the nearest kept
    /// statement above them.
    pub(super) fn orphans(&self, kept: &[usize]) -> Orphans {
        let mut orphans = Orphans::default();
        let (Some(&first), Some(&last)) = (kept.first(), kept.last()) else {
            return orphans;
        };
        let (first, last) = (self.statements[first].start, self.statements[last].end);
        let mut claimed = HashSet::new();
        for &index in kept {
            let statement = &self.statements[index];
            claimed.extend(statement.leading.iter().map(|comment| comment.line));
            claimed.extend(statement.trailing.iter().map(|comment| comment.line));
        }
        let mut groups: Vec<Vec<usize>> = vec![];
        for comment in &self.comments {
            let number = comment.line;
            if number < first
                || number > last
                || claimed.contains(&number)
                || !self.is_comment_line(number)
                || !self.is_top_level(number)
            {
                continue;
            }
            match groups.last_mut() {
                Some(group)
                    if (group[group.len() - 1] + 1..number)
                        .all(|line| self.is_blank_line(line)) =>
                {
                    group.push(number);
                }
                _ => groups.push(vec![number]),
            }
        }
        for group in groups {
            orphans.lines.extend(&group);
            let owner = kept.iter().rev().find(|&&index| self.statements[index].end < group[0]);
            if let Some(&owner) = owner {
                orphans.by_owner.entry(owner).or_default().push(group);
            }
        }
        orphans
    }

    /// The statement's source, line by line.
    pub(super) fn statement_lines(&self, index: usize) -> Vec<String> {
        let statement = &self.statements[index];
        if self.shares_line(index) {
            let own = &self.source[statement.start_offset..statement.end_offset];
            return vec![format!("{}{own}", self.indentation(statement.start))];
        }
        (statement.start..=statement.effective_end).map(|number| self.text(number)).collect()
    }

    /// Whether other code is on the statement's only line.
    pub(super) fn shares_line(&self, index: usize) -> bool {
        let statement = &self.statements[index];
        if statement.start != statement.end {
            return false;
        }
        let start = self.line_offsets[statement.start - 1];
        let end = start + self.lines[statement.start - 1].len();
        let before = &self.source[start..statement.start_offset];
        let after = self.source[statement.end_offset..end].trim();
        !is_blank(before) || !(after.is_empty() || after.starts_with('#'))
    }

    pub(super) fn body(&self, index: usize) -> Body<'_> {
        let statement = &self.statements[index];
        let container = statement.container.as_ref().expect("only containers have a body");
        Body { analysis: self, statement, container }
    }
}

#[derive(Debug, Default)]
pub(super) struct Orphans {
    pub(super) lines: HashSet<usize>,
    pub(super) by_owner: HashMap<usize, Vec<Vec<usize>>>,
}

/// Where a container's body sits, including bodies that share the opening or
/// closing line, as in `foo { |x| a`.
pub(super) struct Body<'a> {
    analysis: &'a Analysis,
    statement: &'a Statement,
    container: &'a Container,
}

impl Body<'_> {
    pub(super) fn on_opening_line(&self) -> bool {
        self.container.first.is_some_and(|(line, _)| line == self.container.header_end)
    }

    pub(super) fn on_closing_line(&self) -> bool {
        self.container.last.is_some_and(|(line, _)| line == self.statement.end)
    }

    fn line_span(&self, number: usize) -> (usize, usize) {
        let start = self.analysis.line_offsets[number - 1];
        (start, start + self.analysis.lines[number - 1].len())
    }

    /// Source line of each body line.
    pub(super) fn source_lines(&self) -> Vec<usize> {
        if self.container.first.is_none() {
            return vec![];
        }
        let mut lines = vec![];
        let (start, mut end) = (self.container.header_end + 1, self.container.body_end);
        if self.on_opening_line() {
            lines.push(self.container.header_end);
        }
        if self.on_closing_line() {
            end = self.statement.end - 1;
        }
        lines.extend(start..=end);
        if self.on_closing_line() {
            lines.push(self.statement.end);
        }
        lines
    }

    pub(super) fn text(&self) -> String {
        let (Some((_, first)), Some((_, last))) = (self.container.first, self.container.last)
        else {
            return String::new();
        };
        let mut body = String::new();
        for number in self.source_lines() {
            let (start, end) = self.line_span(number);
            let source = &self.analysis.source;
            body.push_str(chomp(if number == self.container.header_end {
                &source[first..end]
            } else if number == self.statement.end {
                &source[start..last]
            } else {
                &source[start..end]
            }));
            body.push('\n');
        }
        body
    }

    /// Last line of the header: `class A <\n  B` and `foo(\n  1\n) do` take
    /// several.
    pub(super) fn header_end(&self) -> usize {
        self.container.header_end
    }

    /// The lines of the header above its last one.
    pub(super) fn header(&self) -> Vec<String> {
        let lines = self.statement.start..self.container.header_end;
        lines.map(|number| self.analysis.text(number)).collect()
    }

    pub(super) fn opening(&self) -> String {
        let (start, end) = self.line_span(self.container.header_end);
        let end = if self.on_opening_line() { self.container.first.unwrap().1 } else { end };
        chomp(&self.analysis.source[start..end]).to_string()
    }

    pub(super) fn closing(&self) -> String {
        let (start, end) = self.line_span(self.statement.end);
        let start = if self.on_closing_line() { self.container.last.unwrap().1 } else { start };
        chomp(&self.analysis.source[start..end]).to_string()
    }
}

fn owner_name(node: &Node<'_>) -> Option<String> {
    let name = match node {
        Node::CallNode { .. } => node.as_call_node()?.name(),
        Node::DefNode { .. } => node.as_def_node()?.name(),
        Node::ClassNode { .. } => node.as_class_node()?.name(),
        Node::ModuleNode { .. } => node.as_module_node()?.name(),
        Node::ConstantWriteNode { .. } => node.as_constant_write_node()?.name(),
        _ => return None,
    };
    Some(text(name.as_slice()))
}

/// The `@example` blocks of a doc comment, with their line offsets in it.
fn examples(comments: &[Comment]) -> Vec<(usize, &str)> {
    let content = |comment: &'_ Comment| comment.text.trim_start_matches('#').trim().to_string();
    let mut inside = false;
    comments
        .iter()
        .skip_while(|comment| content(comment).is_empty() || super::pragma::is_magic(&comment.text))
        .enumerate()
        .filter(|(_, comment)| {
            let content = content(comment);
            if content.starts_with('@') {
                inside = content.starts_with("@example");
            }
            inside
        })
        .map(|(index, comment)| (index, comment.text.trim_end()))
        .collect()
}

/// Refuses `@example` blocks that differ between the two sides.
///
/// The gem merges those one by one, by title, which this port does not do yet.
/// When the sides agree that changes nothing.
pub(super) fn check_examples(
    template: &Analysis,
    destination: &Analysis,
    options: &MergeOptions,
) -> Result<(), MergeError> {
    for (side, other, removed) in [
        (template, destination, false),
        (destination, template, options.remove_template_missing_nodes),
    ] {
        for statement in &side.statements {
            let ours = examples(&statement.leading);
            let Some(comment) = statement.leading.first().filter(|_| !ours.is_empty()) else {
                continue;
            };
            let mut namesakes = side
                .statements
                .iter()
                .chain(&other.statements)
                .filter(|peer| peer.name == statement.name);
            let paired = other.statements.iter().any(|peer| peer.name == statement.name);
            // The gem's offsets are only right when the doc comment is one run
            // of lines that starts and ends with text, apart from magic comments.
            let doc: Vec<_> = statement
                .leading
                .iter()
                .skip_while(|comment| super::pragma::is_magic(&comment.text))
                .collect();
            let bare = |comment: Option<&&Comment>| {
                comment.is_some_and(|comment| comment.text.trim_matches('#').trim().is_empty())
            };
            let shifted = bare(doc.first())
                || bare(doc.last())
                || doc.windows(2).any(|pair| pair[0].line + 1 != pair[1].line)
                || statement.leading.iter().any(|comment| comment.line + 1 == doc[0].line);
            if shifted
                || statement.name.is_none()
                || (removed && !paired)
                || namesakes.any(|peer| examples(&peer.leading) != ours)
            {
                return Err(MergeError::unsupported("YARD @example", comment.line));
            }
        }
    }
    Ok(())
}

fn is_mergeable(node: &Node<'_>) -> bool {
    matches!(
        node,
        Node::CallNode { .. }
            | Node::DefNode { .. }
            | Node::ClassNode { .. }
            | Node::ModuleNode { .. }
            | Node::SingletonClassNode { .. }
            | Node::ConstantWriteNode { .. }
            | Node::ConstantPathWriteNode { .. }
            | Node::LocalVariableWriteNode { .. }
            | Node::InstanceVariableWriteNode { .. }
            | Node::ClassVariableWriteNode { .. }
            | Node::GlobalVariableWriteNode { .. }
            | Node::MultiWriteNode { .. }
            | Node::IfNode { .. }
            | Node::UnlessNode { .. }
            | Node::CaseNode { .. }
            | Node::BeginNode { .. }
    )
}

/// The last line a node reaches once heredoc terminators are counted.
fn effective_end(node: &Node<'_>) -> usize {
    let mut end = line(node.location().end_line());
    for child in children(node) {
        let closing = match &child {
            Node::StringNode { .. } => child.as_string_node().unwrap().closing_loc(),
            Node::XStringNode { .. } => Some(child.as_x_string_node().unwrap().closing_loc()),
            Node::InterpolatedStringNode { .. } => {
                child.as_interpolated_string_node().unwrap().closing_loc()
            }
            Node::InterpolatedXStringNode { .. } => {
                Some(child.as_interpolated_x_string_node().unwrap().closing_loc())
            }
            _ => None,
        };
        end = end.max(closing.map_or(0, |closing| line(closing.start_line())));
        end = end.max(effective_end(&child));
    }
    end
}

fn gemspec_block_var(node: &Node<'_>) -> Option<String> {
    let call = node.as_call_node()?;
    let receiver = call.receiver()?;
    receiver.as_constant_path_node()?;
    if call.name().as_slice() != b"new" || receiver.location().as_slice() != b"Gem::Specification" {
        return None;
    }
    let parameters = call.block()?.as_block_node()?.parameters()?;
    let first = parameters.as_block_parameters_node()?.parameters()?.requireds().iter().next()?;
    Some(text(first.as_required_parameter_node()?.name().as_slice()))
}

/// Renames a gemspec block variable wherever it is the root receiver of a call.
pub(super) fn rename_receiver(source: &str, from: &str, to: &str) -> String {
    let parsed = ruby_prism::parse(source.as_bytes());
    if from == to || parsed.is_failure() {
        return source.to_string();
    }
    let mut offsets = std::collections::BTreeSet::new();
    let mut pending = vec![parsed.node()];
    while let Some(node) = pending.pop() {
        let receiver = match &node {
            Node::CallNode { .. } => node.as_call_node().unwrap().receiver(),
            Node::CallOperatorWriteNode { .. } => {
                node.as_call_operator_write_node().unwrap().receiver()
            }
            Node::CallAndWriteNode { .. } => node.as_call_and_write_node().unwrap().receiver(),
            Node::CallOrWriteNode { .. } => node.as_call_or_write_node().unwrap().receiver(),
            _ => None,
        };
        if let Some(mut root) = receiver {
            while let Some(next) = root.as_call_node().and_then(|call| call.receiver()) {
                root = next;
            }
            if root.location().as_slice() == from.as_bytes() {
                offsets.insert(root.location().start() as usize);
            }
        }
        pending.extend(children(&node));
    }
    let mut renamed = source.to_string();
    for offset in offsets.into_iter().rev() {
        renamed.replace_range(offset..offset + from.len(), to);
    }
    renamed
}
