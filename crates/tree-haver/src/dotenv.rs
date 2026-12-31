//! Built-in `.env` parser for TreeHaver.
//!
//! Reads `.env` files into a small normalized tree (`document` containing
//! `assignment` and `comment` nodes, each `assignment` carrying a `key` field)
//! without invoking a shell grammar. Unquoted values such as `MSG=it's fine`
//! are valid, and `KEY=value` and `export KEY=value` share the same key.

use crate::{
    ByteRange, NodeRole, SourcePoint, SourceSpan,
    parsed::{
        AttachmentHint, ChildEdge, NativeExtension, ParseComment, ParseDiagnostic, ParseNode,
        ParseOutput, ParseSeverity,
    },
    service::{ExecutionContext, ParseRequest, ProviderFault},
    source::SourceDocument,
};

pub const DOTENV_LANGUAGE: &str = "dotenv";

fn node_flags() -> NativeExtension {
    NativeExtension {
        schema: "tree-haver.tree-sitter.node/v1".into(),
        namespace: "tree-sitter".into(),
        capabilities: vec!["node_flags".into()],
        payload: serde_json::json!({"extra": false}),
        extra: Default::default(),
    }
}

fn fault(code: &str, message: impl Into<String>) -> ProviderFault {
    ProviderFault { code: code.into(), message: message.into() }
}

/// Precomputed byte offsets of each line start for O(log N) `SourcePoint` lookup.
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let mut starts = vec![0];
        for (idx, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(idx + 1);
            }
        }
        Self { starts }
    }

    fn point(&self, offset: usize) -> SourcePoint {
        let row = match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        SourcePoint { row, column: offset - self.starts[row] }
    }

    fn span(&self, start: usize, end: usize) -> SourceSpan {
        SourceSpan {
            range: ByteRange { start_byte: start, end_byte: end },
            start_point: self.point(start),
            end_point: self.point(end),
        }
    }
}

fn is_hws(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

fn is_key_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_key_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn line_end(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos] != b'\n' {
        pos += 1;
    }
    pos
}

fn trim_cr(bytes: &[u8], start: usize, end: usize) -> usize {
    if end > start && bytes[end - 1] == b'\r' { end - 1 } else { end }
}

fn consume_eol(bytes: &[u8], pos: usize) -> usize {
    if pos < bytes.len() && bytes[pos] == b'\n' { pos + 1 } else { pos }
}

enum ParsedItem {
    Comment { start: usize, end: usize, next: usize },
    Assignment { start: usize, end: usize, key_start: usize, key_end: usize, next: usize },
    Error { start: usize, end: usize, next: usize, message: &'static str },
}

fn parse_quoted_value(
    bytes: &[u8],
    quote_pos: usize,
    quote: u8,
) -> Result<(usize, usize), (usize, &'static str)> {
    let mut pos = quote_pos + 1;
    let mut closed = false;
    while pos < bytes.len() {
        let b = bytes[pos];
        if quote == b'"' && b == b'\\' && pos + 1 < bytes.len() {
            pos += 2;
            continue;
        }
        if b == quote {
            pos += 1;
            closed = true;
            break;
        }
        pos += 1;
    }
    if !closed {
        return Err((bytes.len(), "unterminated quoted value in dotenv assignment"));
    }
    // After the closing quote, allow horizontal whitespace and an optional `# comment`.
    let mut tail = pos;
    while tail < bytes.len() && is_hws(bytes[tail]) {
        tail += 1;
    }
    if tail >= bytes.len()
        || bytes[tail] == b'\n'
        || (bytes[tail] == b'\r' && (tail + 1 >= bytes.len() || bytes[tail + 1] == b'\n'))
    {
        let eol = line_end(bytes, tail);
        return Ok((pos, consume_eol(bytes, eol)));
    }
    if bytes[tail] == b'#' {
        let eol = line_end(bytes, tail);
        let content_end = trim_cr(bytes, tail, eol);
        return Ok((content_end, consume_eol(bytes, eol)));
    }
    let eol = line_end(bytes, tail);
    Err((trim_cr(bytes, tail, eol), "unexpected characters after quoted dotenv value"))
}

fn scan_item(bytes: &[u8], mut pos: usize) -> Option<ParsedItem> {
    // Skip blank lines and leading horizontal whitespace.
    loop {
        while pos < bytes.len() && is_hws(bytes[pos]) {
            pos += 1;
        }
        if pos >= bytes.len() {
            return None;
        }
        if bytes[pos] == b'\r' {
            pos += 1;
            if pos < bytes.len() && bytes[pos] == b'\n' {
                pos += 1;
            }
            continue;
        }
        if bytes[pos] == b'\n' {
            pos += 1;
            continue;
        }
        break;
    }

    let start = pos;
    if bytes[pos] == b'#' {
        let eol = line_end(bytes, pos);
        let end = trim_cr(bytes, start, eol);
        return Some(ParsedItem::Comment { start, end, next: consume_eol(bytes, eol) });
    }

    // Optional `export` keyword followed by horizontal whitespace and another key.
    let mut key_pos = pos;
    if bytes[key_pos..].starts_with(b"export") && bytes.get(key_pos + 6).is_some_and(|&b| is_hws(b))
    {
        let mut after_export = key_pos + 6;
        while after_export < bytes.len() && is_hws(bytes[after_export]) {
            after_export += 1;
        }
        if after_export < bytes.len() && is_key_start(bytes[after_export]) {
            key_pos = after_export;
        }
    }

    if key_pos >= bytes.len() || !is_key_start(bytes[key_pos]) {
        let eol = line_end(bytes, start);
        let end = trim_cr(bytes, start, eol);
        return Some(ParsedItem::Error {
            start,
            end,
            next: consume_eol(bytes, eol),
            message: "expected KEY=value assignment in dotenv file",
        });
    }

    let key_start = key_pos;
    key_pos += 1;
    while key_pos < bytes.len() && is_key_continue(bytes[key_pos]) {
        key_pos += 1;
    }
    let key_end = key_pos;

    while key_pos < bytes.len() && is_hws(bytes[key_pos]) {
        key_pos += 1;
    }
    if key_pos >= bytes.len() || bytes[key_pos] != b'=' {
        let eol = line_end(bytes, start);
        let end = trim_cr(bytes, start, eol);
        return Some(ParsedItem::Error {
            start,
            end,
            next: consume_eol(bytes, eol),
            message: "expected '=' after key in dotenv assignment",
        });
    }

    let mut val_pos = key_pos + 1;
    while val_pos < bytes.len() && is_hws(bytes[val_pos]) {
        val_pos += 1;
    }

    if val_pos < bytes.len() && matches!(bytes[val_pos], b'"' | b'\'' | b'`') {
        let quote = bytes[val_pos];
        match parse_quoted_value(bytes, val_pos, quote) {
            Ok((end, next)) => {
                return Some(ParsedItem::Assignment { start, end, key_start, key_end, next });
            }
            Err((err_end, message)) => {
                let next = consume_eol(bytes, line_end(bytes, err_end));
                return Some(ParsedItem::Error { start, end: err_end, next, message });
            }
        }
    }

    // Unquoted value runs to end of line; apostrophes, quotes, URLs, etc. are literal.
    let eol = line_end(bytes, val_pos);
    let end = trim_cr(bytes, start, eol);
    Some(ParsedItem::Assignment { start, end, key_start, key_end, next: consume_eol(bytes, eol) })
}

pub(crate) fn parse_output(
    request: &ParseRequest,
    source: &SourceDocument,
    text: &str,
    context: &ExecutionContext,
) -> Result<ParseOutput, ProviderFault> {
    let lines = LineIndex::new(text);
    let bytes = text.as_bytes();
    let root_id = "dotenv:0".to_owned();
    let mut nodes = vec![ParseNode {
        id: root_id.clone(),
        kind: "document".into(),
        native_type: "document".into(),
        role: NodeRole::Structural,
        named: true,
        missing: false,
        has_error: false,
        span: lines.span(0, text.len()),
        parent_id: None,
        children: vec![],
        semantic_roles: vec![],
        unsupported_features: vec![],
        extensions: if request.options.native_extensions { vec![node_flags()] } else { vec![] },
        metadata: Default::default(),
        extra: Default::default(),
    }];
    let mut comments = Vec::new();
    let mut diagnostics = Vec::new();
    let mut ok = true;

    let mut pos = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut root_child_index: u64 = 0;

    while let Some(item) = scan_item(bytes, pos) {
        context.check().map_err(|e| fault("execution.interrupted", format!("{e:?}")))?;
        let needed = match &item {
            ParsedItem::Assignment { .. } => 2,
            ParsedItem::Comment { .. } | ParsedItem::Error { .. } => 1,
        };
        if nodes.len() + needed > context.max_nodes {
            return Err(fault("resource.limit", "native node projection exceeds budget"));
        }
        match item {
            ParsedItem::Comment { start, end, next } => {
                let id = format!("dotenv:{}", nodes.len());
                let span = lines.span(start, end);
                comments.push(ParseComment {
                    node_id: id.clone(),
                    native_kind: "comment".into(),
                    attachment_hint: AttachmentHint::Leading,
                    metadata: Default::default(),
                    extra: Default::default(),
                });
                nodes[0].children.push(ChildEdge {
                    node_id: id.clone(),
                    index: root_child_index,
                    field_name: None,
                    extra: Default::default(),
                });
                root_child_index += 1;
                nodes.push(ParseNode {
                    id,
                    kind: "comment".into(),
                    native_type: "comment".into(),
                    role: NodeRole::Comment,
                    named: true,
                    missing: false,
                    has_error: false,
                    span,
                    parent_id: Some(root_id.clone()),
                    children: vec![],
                    semantic_roles: vec![],
                    unsupported_features: vec![],
                    extensions: if request.options.native_extensions {
                        vec![node_flags()]
                    } else {
                        vec![]
                    },
                    metadata: Default::default(),
                    extra: Default::default(),
                });
                pos = next;
            }
            ParsedItem::Assignment { start, end, key_start, key_end, next } => {
                let assign_id = format!("dotenv:{}", nodes.len());
                let key_id = format!("dotenv:{}", nodes.len() + 1);
                nodes[0].children.push(ChildEdge {
                    node_id: assign_id.clone(),
                    index: root_child_index,
                    field_name: None,
                    extra: Default::default(),
                });
                root_child_index += 1;
                nodes.push(ParseNode {
                    id: assign_id.clone(),
                    kind: "assignment".into(),
                    native_type: "assignment".into(),
                    role: NodeRole::Structural,
                    named: true,
                    missing: false,
                    has_error: false,
                    span: lines.span(start, end),
                    parent_id: Some(root_id.clone()),
                    children: vec![ChildEdge {
                        node_id: key_id.clone(),
                        index: 0,
                        field_name: Some("key".into()),
                        extra: Default::default(),
                    }],
                    semantic_roles: vec![],
                    unsupported_features: vec![],
                    extensions: if request.options.native_extensions {
                        vec![node_flags()]
                    } else {
                        vec![]
                    },
                    metadata: Default::default(),
                    extra: Default::default(),
                });
                nodes.push(ParseNode {
                    id: key_id,
                    kind: "key".into(),
                    native_type: "key".into(),
                    role: NodeRole::Structural,
                    named: true,
                    missing: false,
                    has_error: false,
                    span: lines.span(key_start, key_end),
                    parent_id: Some(assign_id),
                    children: vec![],
                    semantic_roles: vec![],
                    unsupported_features: vec![],
                    extensions: if request.options.native_extensions {
                        vec![node_flags()]
                    } else {
                        vec![]
                    },
                    metadata: Default::default(),
                    extra: Default::default(),
                });
                pos = next;
            }
            ParsedItem::Error { start, end, next, message } => {
                ok = false;
                nodes[0].has_error = true;
                let id = format!("dotenv:{}", nodes.len());
                let span = lines.span(start, end);
                nodes[0].children.push(ChildEdge {
                    node_id: id.clone(),
                    index: root_child_index,
                    field_name: None,
                    extra: Default::default(),
                });
                root_child_index += 1;
                nodes.push(ParseNode {
                    id: id.clone(),
                    kind: "ERROR".into(),
                    native_type: "ERROR".into(),
                    role: NodeRole::Error,
                    named: false,
                    missing: false,
                    has_error: true,
                    span: span.clone(),
                    parent_id: Some(root_id.clone()),
                    children: vec![],
                    semantic_roles: vec![],
                    unsupported_features: vec![],
                    extensions: if request.options.native_extensions {
                        vec![node_flags()]
                    } else {
                        vec![]
                    },
                    metadata: Default::default(),
                    extra: Default::default(),
                });
                diagnostics.push(ParseDiagnostic {
                    id: format!("dotenv.syntax-error.{}", diagnostics.len()),
                    severity: ParseSeverity::Error,
                    category: "parse_error".into(),
                    code: Some("dotenv.syntax-error".into()),
                    message: message.into(),
                    source_role: source.descriptor().role,
                    span: Some(span),
                    node_id: Some(id),
                    blocking: true,
                    metadata: Default::default(),
                    extra: Default::default(),
                });
                pos = next;
            }
        }
    }

    Ok(ParseOutput {
        request_id: request.request_id.clone(),
        source: source.descriptor().clone(),
        ok,
        root_id: Some(root_id),
        nodes,
        comments,
        diagnostics,
        extensions: vec![],
        metadata: request.metadata.clone(),
        extra: [("request_extra".into(), serde_json::to_value(request.extra.clone()).unwrap())]
            .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_all(text: &str) -> (Vec<&str>, Vec<&'static str>) {
        let bytes = text.as_bytes();
        let mut pos = if text.starts_with('\u{feff}') { 3 } else { 0 };
        let mut keys = Vec::new();
        let mut errors = Vec::new();
        while let Some(item) = scan_item(bytes, pos) {
            match item {
                ParsedItem::Comment { next, .. } => pos = next,
                ParsedItem::Assignment { key_start, key_end, next, .. } => {
                    keys.push(&text[key_start..key_end]);
                    pos = next;
                }
                ParsedItem::Error { message, next, .. } => {
                    errors.push(message);
                    pos = next;
                }
            }
        }
        (keys, errors)
    }

    #[test]
    fn parses_unquoted_apostrophes_bom_crlf_and_exports() {
        let src = "\u{feff}# header\r\nMSG=it's fine\r\nexport  FOO = bar\r\nexport=literal\r\nexport = spaced\r\nEMPTY=\r\nURL=https://a.test/#frag\r\n";
        let (keys, errors) = scan_all(src);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(keys, vec!["MSG", "FOO", "export", "export", "EMPTY", "URL"]);
    }

    #[test]
    fn parses_quoted_multiline_and_rejects_unclosed_or_malformed() {
        let (keys, errors) =
            scan_all("A=\"hi\\n\\\"there\\\"\" # note\nB='line1\nline2'\nC=`it's \"ok\"`\n");
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(keys, vec!["A", "B", "C"]);

        for bad in [
            "NO_EQUALS\n",
            "1BAD=x\n",
            "A=\"unclosed\n",
            "A='unclosed\n",
            "A=\"ok\" junk\n",
            "A=\"ok\"\rjunk\nB=2\n",
        ] {
            let (_keys, errors) = scan_all(bad);
            assert!(!errors.is_empty(), "expected parse error for {bad:?}");
        }
    }
}
