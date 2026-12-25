//! Typed tree-sitter-language-pack process reports (structure and imports).
//!
//! Import records are normalized by tree-haver: when the pack reports a whole
//! import statement, the module path is recovered and `source_kind` says which
//! form the record is in.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProcessReportSpan {
    pub start_byte: u64,
    pub end_byte: u64,
    pub start_row: u64,
    pub start_col: u64,
    pub end_row: u64,
    pub end_col: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProcessReportItem {
    pub kind: String,
    pub name: Option<String>,
    pub span: ProcessReportSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProcessReportImport {
    pub source: String,
    /// `module` when `source` is the module path, `raw_source` otherwise.
    pub source_kind: String,
    pub items: Vec<String>,
    pub span: ProcessReportSpan,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProcessReportDiagnostic {
    pub severity: String,
    pub category: String,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProcessReport {
    pub ok: bool,
    pub language: String,
    pub diagnostics: Vec<ProcessReportDiagnostic>,
    pub structure: Vec<ProcessReportItem>,
    pub imports: Vec<ProcessReportImport>,
    /// Syntax diagnostics reported by the parser for an analyzed source.
    pub syntax_diagnostics: Vec<ProcessReportDiagnostic>,
}

fn span(span: &tree_haver::ProcessSpan) -> ProcessReportSpan {
    ProcessReportSpan {
        start_byte: span.start_byte as u64,
        end_byte: span.end_byte as u64,
        start_row: span.start_row as u64,
        start_col: span.start_col as u64,
        end_row: span.end_row as u64,
        end_col: span.end_col as u64,
    }
}

/// Extract structure and import records from source with tree-sitter-language-pack.
pub fn process_source(source: String, language: String) -> ProcessReport {
    let result = tree_haver::process_with_language_pack(&tree_haver::ProcessRequest {
        source,
        language: language.clone(),
    });
    let diagnostics = result
        .diagnostics
        .iter()
        .map(|diagnostic| ProcessReportDiagnostic {
            severity: match diagnostic.severity {
                tree_haver::DiagnosticSeverity::Info => "info",
                tree_haver::DiagnosticSeverity::Warning => "warning",
                tree_haver::DiagnosticSeverity::Error => "error",
            }
            .into(),
            category: match diagnostic.category {
                tree_haver::DiagnosticCategory::ParseError => "parse_error",
                tree_haver::DiagnosticCategory::UnsupportedFeature => "unsupported_feature",
            }
            .into(),
            message: diagnostic.message.clone(),
        })
        .collect();
    let Some(analysis) = result.analysis.filter(|_| result.ok) else {
        return ProcessReport {
            ok: false,
            language,
            diagnostics,
            structure: vec![],
            imports: vec![],
            syntax_diagnostics: vec![],
        };
    };
    ProcessReport {
        ok: true,
        language: analysis.language,
        diagnostics,
        structure: analysis
            .structure
            .iter()
            .map(|item| ProcessReportItem {
                kind: item.kind.clone(),
                name: item.name.clone(),
                span: span(&item.span),
            })
            .collect(),
        imports: analysis
            .imports
            .iter()
            .map(|item| ProcessReportImport {
                source: item.source.clone(),
                source_kind: match item.source_kind {
                    tree_haver::ProcessImportSourceKind::Module => "module",
                    tree_haver::ProcessImportSourceKind::RawSource => "raw_source",
                }
                .into(),
                items: item.items.clone(),
                span: span(&item.span),
            })
            .collect(),
        syntax_diagnostics: analysis
            .diagnostics
            .iter()
            .map(|item| ProcessReportDiagnostic {
                severity: item.severity.clone(),
                category: "syntax".into(),
                message: item.message.clone(),
            })
            .collect(),
    }
}
