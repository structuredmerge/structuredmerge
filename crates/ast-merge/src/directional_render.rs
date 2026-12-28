//! Byte evidence of a two-way merge: which source each output byte is from.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use tree_haver::{
    ByteRange,
    source::{SourceDocument, SourceRole},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DirectionalByteSegment {
    pub id: String,
    pub source_id: String,
    pub source_role: SourceRole,
    pub source_range: ByteRange,
    pub output_range: ByteRange,
    pub sha256: String,
    /// The bytes of a segment that copies none: a separator the merge
    /// wrote. Its source range is empty, and is where the separator goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
}

/// Independently verify output partition, exact origins and complete, ordered
/// retention of current bytes. Current bytes may also be copied elsewhere. Owner semantics still require a native reparse.
pub fn verify_directional_segments(
    output: &[u8],
    incoming: &SourceDocument,
    current: &SourceDocument,
    segments: &[DirectionalByteSegment],
) -> Result<(), String> {
    if directional_partition(output, incoming, current, segments)? != current.bytes().len() {
        return Err("incomplete directional byte evidence".into());
    }
    Ok(())
}

/// Verify exact origins and the complete output partition when the caller
/// allows a template to replace matched destination content.
pub fn verify_directional_partition(
    output: &[u8],
    incoming: &SourceDocument,
    current: &SourceDocument,
    segments: &[DirectionalByteSegment],
) -> Result<(), String> {
    directional_partition(output, incoming, current, segments).map(|_| ())
}

fn directional_partition(
    output: &[u8],
    incoming: &SourceDocument,
    current: &SourceDocument,
    segments: &[DirectionalByteSegment],
) -> Result<usize, String> {
    if incoming.descriptor().role != SourceRole::Incoming
        || current.descriptor().role != SourceRole::Current
        || incoming.descriptor().source_id == current.descriptor().source_id
    {
        return Err("expected distinct incoming/current sources".into());
    }
    let mut ids = BTreeSet::new();
    let mut cursor = 0;
    let mut current_cursor = 0;
    for segment in segments {
        if segment.id.is_empty()
            || !ids.insert(&segment.id)
            || segment.output_range.start_byte != cursor
            || segment.output_range.end_byte <= cursor
            || (segment.source_range.start_byte >= segment.source_range.end_byte)
                != segment.written.is_some()
            || segment.source_range.start_byte > segment.source_range.end_byte
        {
            return Err("invalid directional output partition".into());
        }
        let source = match segment.source_role {
            SourceRole::Incoming => incoming,
            SourceRole::Current => current,
            _ => return Err("non-directional source role".into()),
        };
        if segment.source_id != source.descriptor().source_id {
            return Err("directional source identity mismatch".into());
        }
        let original = source
            .bytes()
            .get(segment.source_range.start_byte..segment.source_range.end_byte)
            .ok_or("invalid directional source range")?;
        let original = segment.written.as_ref().map_or(original, |written| written.as_bytes());
        let rendered = output
            .get(segment.output_range.start_byte..segment.output_range.end_byte)
            .ok_or("invalid directional output range")?;
        if original != rendered || segment.sha256 != format!("{:x}", Sha256::digest(original)) {
            return Err("directional source bytes or digest mismatch".into());
        }
        // A current segment either continues the retained run or is a copy
        // of current bytes placed elsewhere (a separator a member gains). A
        // copy adds bytes; it never stands for the bytes it copies, so an
        // omitted or reordered run still leaves the cursor short of the end.
        if segment.source_role == SourceRole::Current
            && segment.source_range.start_byte == current_cursor
        {
            current_cursor = segment.source_range.end_byte;
        }
        cursor = segment.output_range.end_byte;
    }
    if cursor != output.len() {
        return Err("incomplete directional byte evidence".into());
    }
    Ok(current_cursor)
}
