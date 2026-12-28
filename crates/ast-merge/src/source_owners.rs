//! The structural owners a family finds in one source.
use std::collections::HashSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePreservingOwner {
    pub id: String,
    pub path: String,
    pub fingerprint: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePreservingOwnerDocument {
    pub source: String,
    pub owners: Vec<SourcePreservingOwner>,
}

impl SourcePreservingOwnerDocument {
    pub(crate) fn validate(&self, role: &str) -> Result<(), String> {
        let mut ids = HashSet::new();
        let mut previous_end = 0;
        for owner in &self.owners {
            if owner.id.is_empty() || !ids.insert(owner.id.as_str()) {
                return Err(format!("{role} has an empty or duplicate owner identity"));
            }
            if owner.start_byte >= owner.end_byte
                || owner.end_byte > self.source.len()
                || !self.source.is_char_boundary(owner.start_byte)
                || !self.source.is_char_boundary(owner.end_byte)
            {
                return Err(format!("{role} owner {} has an invalid byte range", owner.path));
            }
            if owner.start_byte < previous_end {
                return Err(format!("{role} owner {} overlaps a prior owner", owner.path));
            }
            if owner.start_line == 0 || owner.end_line < owner.start_line {
                return Err(format!("{role} owner {} has an invalid line range", owner.path));
            }
            previous_end = owner.end_byte;
        }
        Ok(())
    }
}
