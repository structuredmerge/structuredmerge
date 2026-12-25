//! The full-line comments a merge has written so far.
//!
//! Mirrors the gem's `EmittedComments`. Prism can give one comment to two
//! statements, and the two files can give it to different ones. It is written
//! once. Text alone does not identify a comment, so a block counts as written
//! when it is the same lines of the same file, repeats one block of the other
//! file, or repeats the block that trailed the statement right above.

use std::collections::HashSet;

use super::analysis::Comment;
use super::emit::Side;

#[derive(Debug)]
struct Block {
    side: Side,
    texts: Vec<String>,
    lines: Vec<usize>,
    trailing: bool,
    /// First line of the block in the other file this one stands for.
    repeated_at: Option<usize>,
}

#[derive(Debug, Default)]
pub(super) struct EmittedComments {
    lines: HashSet<(Side, usize)>,
    kept: HashSet<(Side, usize)>,
    blocks: Vec<Block>,
}

pub(super) fn texts(comments: &[Comment]) -> Vec<String> {
    comments.iter().map(|comment| comment.text.trim().to_string()).collect()
}

fn blocks(comments: &[Comment]) -> impl Iterator<Item = &[Comment]> {
    comments.chunk_by(|above, below| below.line <= above.line + 1)
}

impl EmittedComments {
    /// Exempts comments whose counterpart is left out in favor of them.
    pub(super) fn keep(&mut self, side: Side, comments: &[Comment]) {
        self.kept.extend(comments.iter().map(|comment| (side, comment.line)));
    }

    pub(super) fn track(&mut self, side: Side, comments: &[Comment], trailing: bool) {
        for block in blocks(comments) {
            let lines: Vec<usize> = block.iter().map(|comment| comment.line).collect();
            self.lines.extend(lines.iter().map(|&line| (side, line)));
            self.blocks.push(Block {
                side,
                texts: texts(block),
                lines,
                trailing,
                repeated_at: None,
            });
        }
    }

    /// Lines of the comments among these that are written already. `leading`
    /// is everything above the statement they belong to.
    pub(super) fn written(
        &mut self,
        side: Side,
        comments: &[Comment],
        leading: &[Comment],
    ) -> HashSet<usize> {
        let mut found = HashSet::new();
        for block in blocks(comments) {
            let repeated = if self.kept.contains(&(side, block[0].line)) {
                0
            } else {
                self.repeated(side, block, leading)
            };
            for (index, comment) in block.iter().enumerate() {
                if index < repeated || self.lines.contains(&(side, comment.line)) {
                    found.insert(comment.line);
                }
            }
        }
        found
    }

    /// How many comments at the start of the block repeat a written one.
    fn repeated(&mut self, side: Side, block: &[Comment], leading: &[Comment]) -> usize {
        let own = texts(block);
        let first = block[0].line;
        let mut best = 0;
        let mut source = None;
        for (index, written) in self.blocks.iter().enumerate() {
            let other_file = written.side != side;
            let applies = if other_file {
                written.repeated_at.is_none_or(|line| line == first)
            } else {
                written.trailing
                    && leading.iter().any(|comment| written.lines.contains(&comment.line))
            };
            if !applies {
                continue;
            }
            let count = if written.texts.windows(own.len()).any(|part| part == own) {
                own.len()
            } else if other_file && written.trailing && own.starts_with(&written.texts) {
                // Merging can put a trailing comment right above one from the
                // other file.
                written.texts.len()
            } else {
                0
            };
            if count > best {
                (best, source) = (count, Some(index));
            }
        }
        if let Some(source) = source.map(|index| &mut self.blocks[index])
            && source.side != side
        {
            source.repeated_at = Some(first);
        }
        best
    }
}
