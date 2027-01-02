//! Plan structural edits against the members of one source snapshot.

use crate::{CrisprLimitConstraint, Error, Limit};
use ast_merge::{SourceEdit, merge_profile::LineMember};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StructuralEdit {
    pub action: StructuralEditAction,
    pub keys: Vec<String>,
    pub limit: Option<StructuralMatchLimit>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StructuralEditAction {
    Delete,
}

/// The wrapper keeps an omitted limit distinct from an empty constraint list
/// in bindings that omit empty optional arrays during serialization.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StructuralMatchLimit {
    pub constraints: Vec<CrisprLimitConstraint>,
}

pub struct PlannedEdits {
    pub edits: Vec<SourceEdit>,
    pub original_ranges: Vec<Vec<Range<usize>>>,
    pub removed_members: HashSet<usize>,
}

pub fn plan_line_edits(
    members: &[LineMember],
    operations: Vec<StructuralEdit>,
    max_edits: usize,
) -> Result<PlannedEdits, Error> {
    let mut by_key = HashMap::<&str, Vec<usize>>::new();
    for (index, member) in members.iter().enumerate() {
        by_key.entry(&member.key).or_default().push(index);
    }
    let mut edits = Vec::new();
    let mut original_ranges = Vec::with_capacity(operations.len());
    let mut removed_members = HashSet::new();
    for StructuralEdit { action: StructuralEditAction::Delete, keys, limit } in operations {
        let limit = Limit::from_constraints(limit.map(|limit| limit.constraints));
        let mut matches = Vec::new();
        for key in keys.iter().collect::<HashSet<_>>() {
            if let Some(indices) = by_key.get(key.as_str()) {
                if indices.len() > max_edits - edits.len() - matches.len() {
                    return Err(error("resource.limit", "expanded structural edit limit exceeded"));
                }
                matches.extend_from_slice(indices);
            }
        }
        if !limit.allows(matches.len()) {
            return Err(error(
                "selection.cardinality",
                format!(
                    "operation {} expected {} matches, found {}",
                    original_ranges.len(),
                    limit.describe(),
                    matches.len()
                ),
            ));
        }
        matches.sort_unstable();
        let mut ranges = Vec::with_capacity(matches.len());
        for index in matches {
            let range = members[index].whole_line.clone().ok_or_else(|| {
                error(
                    "selection.unsupported_boundary",
                    "selected member does not occupy its own line",
                )
            })?;
            edits.push(SourceEdit::replace(range.start, range.end, ""));
            ranges.push(range);
            removed_members.insert(index);
        }
        original_ranges.push(ranges);
    }
    Ok(PlannedEdits { edits, original_ranges, removed_members })
}

fn error(code: &str, message: impl Into<String>) -> Error {
    Error { code: code.into(), message: message.into() }
}
