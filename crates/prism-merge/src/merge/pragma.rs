//! File-level pragmas, resolved apart from the statements they sit above.
//!
//! Mirrors the gem's `PragmaMerger`: Ruby ignores a magic comment below the
//! first statement, so pragmas are stripped from the merged text and the
//! resolved set is pinned to the top.

use std::collections::HashSet;

use super::analysis::is_blank;
use super::signature::text;
use super::{MergeOptions, Preference};

const KEYS: [&str; 5] =
    ["frozen_string_literal", "encoding", "coding", "warn_indent", "shareable_constant_value"];

struct Entry {
    key: String,
    value: String,
    line: usize,
}

fn entries(source: &str) -> Vec<Entry> {
    let parsed = ruby_prism::parse(source.as_bytes());
    let base = source.as_ptr() as usize;
    parsed
        .magic_comments()
        .filter_map(|comment| {
            let key = text(comment.key());
            let offset = (comment.value().as_ptr() as usize).checked_sub(base)?;
            let line =
                source.as_bytes().get(..offset)?.iter().filter(|&&byte| byte == b'\n').count();
            KEYS.contains(&key.as_str()).then(|| Entry { key, value: text(comment.value()), line })
        })
        .collect()
}

fn resolve(template: &str, destination: &str, options: &MergeOptions) -> Vec<(String, String)> {
    let (template, destination) = (entries(template), entries(destination));
    let mut resolved: Vec<(String, String)> = vec![];
    for entry in &template {
        if resolved.iter().any(|(key, _)| *key == entry.key) {
            continue;
        }
        let theirs = destination.iter().rfind(|other| other.key == entry.key);
        let value = match theirs {
            Some(theirs) if options.preference == Preference::Destination => &theirs.value,
            None if !options.add_template_only_nodes => continue,
            _ => &entry.value,
        };
        resolved.push((entry.key.clone(), value.clone()));
    }
    if !options.remove_template_missing_nodes {
        for entry in &destination {
            if template.iter().any(|other| other.key == entry.key) {
                continue;
            }
            // A repeated key keeps its first position and, like the gem, the
            // value the preferred side saw last.
            match resolved.iter_mut().find(|(key, _)| *key == entry.key) {
                Some(known) if options.preference == Preference::Destination => {
                    known.1.clone_from(&entry.value);
                }
                Some(_) => {}
                None => resolved.push((entry.key.clone(), entry.value.clone())),
            }
        }
    }
    resolved
}

/// `merged` with the resolved pragmas pinned below any shebang.
pub(super) fn pin(
    merged: &str,
    template: &str,
    destination: &str,
    options: &MergeOptions,
) -> String {
    let lines: Vec<&str> = merged.split_inclusive('\n').collect();
    let stale: HashSet<usize> = entries(merged)
        .into_iter()
        .map(|entry| entry.line)
        .filter(|&line| lines[line].trim_start().starts_with('#'))
        .collect();
    let kept = lines.iter().enumerate().filter(|(index, _)| !stale.contains(index));
    let mut kept: Vec<&str> = kept.map(|(_, line)| *line).collect();
    let resolved = resolve(template, destination, options);
    if resolved.is_empty() {
        return kept.concat();
    }
    let mut pinned = String::new();
    if kept.first().is_some_and(|line| line.starts_with("#!")) {
        pinned.push_str(kept.remove(0));
    }
    for (key, value) in resolved {
        pinned.push_str(&format!("# {key}: {value}\n"));
    }
    pinned.push('\n');
    pinned.extend(kept.into_iter().skip_while(|line| is_blank(line)));
    pinned
}

/// Lines (1-based) of a comment run that starts the file with a shebang or
/// magic comments.
pub(super) fn prefix_lines(comments: &[super::analysis::Comment]) -> HashSet<usize> {
    let mut lines = HashSet::new();
    for (index, comment) in comments.iter().enumerate() {
        let shebang = index == 0 && comment.text.starts_with("#!");
        if !shebang && (comment.line != index + 1 || !is_magic(&comment.text)) {
            break;
        }
        lines.insert(if shebang { 1 } else { comment.line });
    }
    lines
}

/// Same patterns as the gem's `MAGIC_COMMENT_PATTERNS`, which classify one
/// comment at a time and so cannot use the parser's magic comment list.
pub(super) fn is_magic(comment: &str) -> bool {
    let content =
        comment.trim_start().strip_prefix('#').unwrap_or(comment).trim().to_ascii_lowercase();
    let Some((key, value)) = content.split_once(':') else {
        return false;
    };
    let value = value.trim_start();
    match key {
        "frozen_string_literal" | "warn_indent" => matches!(value, "true" | "false"),
        "encoding" | "coding" | "shareable_constant_value" => {
            !value.is_empty() && !value.contains(char::is_whitespace)
        }
        _ => false,
    }
}
