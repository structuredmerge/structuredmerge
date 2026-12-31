//! Merges by the recursive walk (`RECURSIVE_MERGE_CONTRACT`). The walk is the
//! engine: it reads the parses through the family's merge profile, and its
//! pieces, decisions and scoped conflicts are the result. A three-way merge
//! walks base, ours and theirs; a two-way merge walks the current source as
//! the destination and the incoming one as the template.

use crate::{
    ByteRange, CoreError, CoreParseResult, DiagnosticSeverity, Metadata, OperationKind,
    OperationPolicy, ParseRequest, SourceEncoding, SourceRole,
    native_operation::{
        diagnostic, execution_failure, finalize, parser_diagnostic_span, retain_parses,
        service_failure,
    },
    operation::ValidatedOperationRequest,
    operation_result::*,
    portable_conflict::*,
    portable_diagnostic::*,
    source_input,
};
use ast_merge::{
    SourceRevision,
    directional_render::{
        DirectionalByteSegment, verify_directional_partition, verify_directional_segments,
    },
    native_analysis::NativeMergeError,
    recursive_merge::{
        FlooredMerge, MergeConflictKind, MergeMode, MergeSources, RecursiveMergeOutcome,
        ReviewMarkers, ScopedConflict, merge_with_floor,
    },
};
use std::cell::RefCell;
use tree_haver::service::{ExecutionContext, ParseService, ParsedResult, ParserRegistrySnapshot};

/// A family's walk: its profile applied to three parses. `reparse` parses a
/// merged text with the parser that read the inputs.
pub(crate) type FamilyWalk = fn(
    Option<&ParsedResult>,
    &ParsedResult,
    &ParsedResult,
    MergeMode,
    &dyn Fn(&str) -> Option<ParsedResult>,
) -> Result<FlooredMerge, String>;

/// Why a profile refuses a parse: a diagnostic code and message.
pub(crate) type Refusal<'a> = dyn Fn(&ParsedResult) -> Option<(&'static str, &'static str)> + 'a;

/// What a profile asks of the walk beyond its family's tree.
#[derive(Default)]
pub(crate) struct WalkPolicy<'a> {
    /// A parse the profile refuses though its parser accepted it: the code
    /// and message of the parse error. A three-way merge then merges the
    /// files as text and says so in a warning; a two-way merge stops.
    pub refuse: Option<&'a Refusal<'a>>,
    /// The caller's conflict markers. The walk's own when `None`.
    pub markers: Option<ReviewMarkers>,
}

const ROLES: [SourceRole; 3] = [SourceRole::Base, SourceRole::Ours, SourceRole::Theirs];
const DIRECTIONAL: [SourceRole; 2] = [SourceRole::Incoming, SourceRole::Current];

fn role_of(revision: SourceRevision) -> SourceRole {
    match revision {
        SourceRevision::Base => SourceRole::Base,
        SourceRevision::Ours => SourceRole::Ours,
        SourceRevision::Theirs => SourceRole::Theirs,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute(
    mut result: OperationResult,
    request: &ValidatedOperationRequest,
    parses: Vec<ParseRequest>,
    snapshot: &ParserRegistrySnapshot,
    context: &ExecutionContext,
    service: &dyn ParseService,
    provider: &str,
    walk: FamilyWalk,
    policy: &WalkPolicy<'_>,
) -> Result<OperationResult, CoreError> {
    let none = ConflictEvidence::default();
    let markers = policy.markers.clone().unwrap_or_default();
    let input = request.request();
    let two_way = input.operation.kind() == OperationKind::Merge2;
    let roles: &[SourceRole] = if two_way { &DIRECTIONAL } else { &ROLES };
    let mut verification = parses[0].clone();
    let mut parsed = match service.parse_batch(parses, snapshot, context) {
        Ok(parsed) => parsed,
        Err(error) => {
            service_failure(&mut result, error);
            return finalize(result, request, &none, context);
        }
    };
    if let Err(error) = context.check() {
        service_failure(&mut result, error);
        return finalize(result, request, &none, context);
    }
    parsed.sort_by_key(|item| item.source.descriptor().role);
    let bound = parsed.len() == roles.len()
        && parsed.iter().zip(roles).all(|(item, role)| {
            input.sources.get(role).is_some_and(|source| {
                request
                    .sources()
                    .get(&source.source_id)
                    .is_ok_and(|document| document.descriptor() == item.source.descriptor())
            })
        })
        && parsed.iter().all(|item| item.backend == parsed[0].backend);
    if !bound {
        execution_failure(&mut result, NativeMergeError::InvalidInputs);
        return finalize(result, request, &none, context);
    }
    retain_parses(&mut result, &parsed);
    // What a profile refuses though its parser accepted it (a comment in
    // strict JSON) has no structure the profile may walk, exactly like what
    // a parser rejects.
    let refused: Vec<Option<(&'static str, &'static str)>> = parsed
        .iter()
        .map(|item| {
            policy.refuse.and_then(|refuse| {
                Some(item).filter(|item| item.document.output().ok).and_then(refuse)
            })
        })
        .collect();
    if two_way && refused.iter().any(Option::is_some) {
        for (item, (code, message)) in
            parsed.iter().zip(&refused).filter_map(|(item, refusal)| Some((item, (*refusal)?)))
        {
            diagnostic(
                &mut result,
                PortableCategory::ParseError,
                code,
                message,
                DiagnosticLayer::Parser,
                vec![DiagnosticSourceRef {
                    source_id: item.source.descriptor().source_id.clone(),
                    role: item.source.descriptor().role,
                    span: None,
                    extra: Metadata::new(),
                }],
            );
        }
        return finalize(result, request, &none, context);
    }
    let texts = parsed
        .iter()
        .map(|item| std::str::from_utf8(item.source.bytes()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| CoreError {
            code: "operation.invalid_source".into(),
            message: error.to_string(),
        })?;
    result.verification.consumed_source_roles = Some(roles.to_vec());
    // A two-way merge has no base: the current source is the destination
    // and the incoming one the template.
    let sources = if two_way {
        MergeSources { base: "", ours: texts[1], theirs: texts[0] }
    } else {
        result.verification.base_participated = Some(true);
        MergeSources { base: texts[0], ours: texts[1], theirs: texts[2] }
    };
    if two_way && parsed.iter().any(|item| !item.document.output().ok) {
        execution_failure(
            &mut result,
            NativeMergeError::NativeParseRejected { parses: parsed, sources: vec![] },
        );
        return finalize(result, request, &none, context);
    }

    // Text is the floor. An input the parser rejects has no structure to
    // walk, so the three files are merged as text and the result says so.
    if parsed
        .iter()
        .zip(&refused)
        .any(|(item, refusal)| !item.document.output().ok || refusal.is_some())
    {
        for (item, refusal) in parsed
            .iter()
            .zip(&refused)
            .filter(|(item, refusal)| !item.document.output().ok || refusal.is_some())
        {
            let (code, message) = match refusal {
                Some((code, message)) => (*code, (*message).to_string()),
                None => {
                    let role = match item.source.descriptor().role {
                        SourceRole::Base => "base",
                        SourceRole::Ours => "ours",
                        SourceRole::Theirs => "theirs",
                        SourceRole::Incoming => "incoming",
                        SourceRole::Current => "current",
                        _ => "input",
                    };
                    (
                        "parse.rejected_merged_as_text",
                        format!("the parser rejected {role}; the files were merged as text"),
                    )
                }
            };
            diagnostic(
                &mut result,
                PortableCategory::ParseError,
                code,
                &message,
                DiagnosticLayer::Parser,
                vec![DiagnosticSourceRef {
                    source_id: item.source.descriptor().source_id.clone(),
                    role: item.source.descriptor().role,
                    span: parser_diagnostic_span(item),
                    extra: Metadata::new(),
                }],
            );
            if let Some(DiagnosticRecord::Canonical(record)) = result.diagnostics.last_mut() {
                record.severity = DiagnosticSeverity::Warning;
                record.blocking = false;
            }
        }
        let mode = input.operation.three_way_mode();
        let merged = merge_with_floor(sources, None, mode, &|_| true);
        result.verification.classification_reached = Some(true);
        result.verification.extra.insert("merge_decisions".into(), decisions(&merged.outcome));
        result.verification.extra.insert("floor".into(), serde_json::json!(merged.floor));
        if !merged.outcome.is_clean() {
            let evidence =
                conflicts(&mut result, request, provider, &merged.outcome, &sources, &markers)?;
            return finalize(result, request, &evidence, context);
        }
        let segments = merged.outcome.source_segments(&sources);
        result.ok = true;
        result.output = Some(merged.output);
        result.verification.output_reparsed = Some(false);
        clean(&mut result, request, provider, "text-source-plan", segments);
        return finalize(result, request, &none, context);
    }

    let mut output_id = "merge-output".to_owned();
    while input.sources.values().any(|source| source.source_id == output_id) {
        output_id.push('_');
    }
    verification.request_id = "merge-verification".into();
    verification.selection.backend_id = Some(parsed[0].backend.id.clone());
    let last = RefCell::new(None::<(String, ParsedResult)>);
    let failure = RefCell::new(None);
    let reparse = |text: &str| -> Option<ParsedResult> {
        // A parser that failed is not asked again.
        if failure.borrow().is_some() {
            return None;
        }
        let mut verification = verification.clone();
        verification.source = source_input(
            output_id.clone(),
            SourceRole::Output,
            SourceEncoding::Utf8,
            text.as_bytes().to_vec(),
        )
        .ok()?;
        match service.parse_batch(vec![verification], snapshot, context) {
            Ok(mut parses) if parses.len() == 1 => {
                let parse = parses.remove(0);
                let own = parse.source.descriptor().role == SourceRole::Output
                    && parse.source.bytes() == text.as_bytes()
                    && parse.backend == parsed[0].backend;
                *last.borrow_mut() = own.then(|| (text.to_string(), parse.clone()));
                own.then_some(parse)
            }
            Ok(_) => None,
            Err(error) => {
                *failure.borrow_mut() = Some(error);
                None
            }
        }
    };
    let prefer_template = input.operation.prefers_template();
    let merged = if let OperationPolicy::Merge2(policy) = &input.operation {
        let add_template_only = policy.add_template_only_nodes.unwrap_or(true);
        let mode = MergeMode::TwoWay {
            prefer_template,
            add_template_only,
            add_items: policy.add_template_only_items.unwrap_or(true),
        };
        walk(None, &parsed[1], &parsed[0], mode, &reparse)
    } else {
        walk(Some(&parsed[0]), &parsed[1], &parsed[2], input.operation.three_way_mode(), &reparse)
    };
    if let Some(error) = failure.borrow_mut().take() {
        service_failure(&mut result, error);
        return finalize(result, request, &none, context);
    }
    if let Err(error) = context.check() {
        service_failure(&mut result, error);
        return finalize(result, request, &none, context);
    }
    let merged = match merged {
        Ok(merged) => merged,
        Err(message) => {
            execution_failure(&mut result, NativeMergeError::Unsupported(message));
            return finalize(result, request, &none, context);
        }
    };
    result.verification.classification_reached = Some(true);
    if two_way {
        result.verification.directional_roles_preserved = Some(true);
    }
    result.verification.extra.insert("merge_decisions".into(), decisions(&merged.outcome));
    result.verification.extra.insert("floor".into(), serde_json::json!(merged.floor));

    if !merged.outcome.is_clean() && !two_way {
        let evidence =
            conflicts(&mut result, request, provider, &merged.outcome, &sources, &markers)?;
        return finalize(result, request, &evidence, context);
    }

    // A clean result is the walk's only when a fresh parse of exactly these
    // bytes stands behind it.
    let fresh = last.borrow().as_ref().is_some_and(|(text, _)| *text == merged.output);
    if !fresh {
        reparse(&merged.output);
        if let Some(error) = failure.borrow_mut().take() {
            service_failure(&mut result, error);
            return finalize(result, request, &none, context);
        }
    }
    let output_parse = last
        .borrow_mut()
        .take()
        .filter(|(text, parse)| *text == merged.output && parse.document.output().ok)
        .map(|(_, parse)| parse);
    if two_way {
        let source = |role: SourceRole| {
            request.sources().get(&input.sources[&role].source_id).map_err(|error| CoreError {
                code: "operation.invalid_evidence".into(),
                message: error.to_string(),
            })
        };
        let (incoming, current) = (source(SourceRole::Incoming)?, source(SourceRole::Current)?);
        let mut at = 0;
        let mut segments = Vec::new();
        for (index, piece) in merged.outcome.pieces.iter().enumerate() {
            let document =
                if piece.revision == SourceRevision::Theirs { incoming } else { current };
            let source_range =
                ByteRange { start_byte: piece.range.start, end_byte: piece.range.end };
            let output_range = ByteRange { start_byte: at, end_byte: at + piece.len() };
            at = output_range.end_byte;
            let digest = match piece.written {
                Some(written) => ast_merge::byte_evidence::digest(written.as_bytes()),
                None => document.range_digest(source_range.clone()).map_err(|error| CoreError {
                    code: "operation.invalid_evidence".into(),
                    message: error.to_string(),
                })?,
            };
            segments.push(DirectionalByteSegment {
                id: format!("directional-fragment-{index}"),
                source_id: document.descriptor().source_id.clone(),
                source_role: document.descriptor().role,
                sha256: digest,
                written: piece.written.map(str::to_owned),
                source_range,
                output_range,
            });
        }
        let verify = if prefer_template {
            verify_directional_partition
        } else {
            verify_directional_segments
        };
        let proven = merged.outcome.is_clean()
            && (!prefer_template || merged.floor.is_none())
            && verify(merged.output.as_bytes(), incoming, current, &segments).is_ok();
        let (Some(output_parse), true) = (output_parse, proven) else {
            diagnostic(
                &mut result,
                PortableCategory::VerificationError,
                "merge2.verification_rejected",
                "directional merge could not prove an accepted output",
                DiagnosticLayer::Verifier,
                vec![],
            );
            return finalize(result, request, &none, context);
        };
        result.extra.insert(
            "output_parse".into(),
            serde_json::to_value(CoreParseResult::from(output_parse)).unwrap(),
        );
        if merged.floor.is_some() {
            // The destination's lines stand, but a template addition may be
            // missing: the caller has to know.
            diagnostic(
                &mut result,
                PortableCategory::FallbackApplied,
                "merge2.merged_as_text",
                "the structured merge was rejected; the files were merged as text and template additions may be missing",
                DiagnosticLayer::Provider,
                vec![],
            );
            if let Some(DiagnosticRecord::Canonical(record)) = result.diagnostics.last_mut() {
                record.severity = DiagnosticSeverity::Warning;
                record.blocking = false;
            }
        }
        result.ok = true;
        result.output = Some(merged.output);
        result.verification.output_reparsed = Some(true);
        result.verification.structural_equivalence = Some(true);
        result.verification.preservation = Some(
            ["exact-source-partition", "all-current-bytes-retained"]
                .into_iter()
                .filter(|property| !prefer_template || *property == "exact-source-partition")
                .map(|property| PreservationProperty {
                    property: property.into(),
                    required: true,
                    status: "passed".into(),
                    extra: Metadata::new(),
                })
                .collect(),
        );
        result.verification.retained_source_regions = Some(
            segments
                .iter()
                .filter(|segment| segment.written.is_none())
                .map(|segment| ResultSourceRegion {
                    source_id: segment.source_id.clone(),
                    source_role: segment.source_role,
                    range: ResultRange {
                        start_byte: segment.source_range.start_byte,
                        end_byte: segment.source_range.end_byte,
                        extra: Metadata::new(),
                    },
                    sha256: Some(segment.sha256.clone()),
                    extra: [(
                        "output_range".into(),
                        serde_json::to_value(&segment.output_range).unwrap(),
                    )]
                    .into(),
                })
                .collect(),
        );
        result.render_report = [
            ("producer".into(), serde_json::json!(provider)),
            ("strategy".into(), serde_json::json!(input.operation.directional_strategy())),
            ("source_segments".into(), serde_json::to_value(segments).unwrap()),
        ]
        .into();
        return finalize(result, request, &none, context);
    }
    let segments = merged.outcome.source_segments(&sources);
    let proven = ast_merge::byte_evidence::verify_source_byte_segments(
        merged.output.as_bytes(),
        &[
            (SourceRevision::Base, sources.base.as_bytes()),
            (SourceRevision::Ours, sources.ours.as_bytes()),
            (SourceRevision::Theirs, sources.theirs.as_bytes()),
        ]
        .into(),
        &segments,
    )
    .is_ok();
    // An empty merged text is valid when the edits genuinely emptied the file
    // and the parser accepts empty input.
    let (Some(output_parse), true) =
        (output_parse, proven && (!segments.is_empty() || merged.output.is_empty()))
    else {
        diagnostic(
            &mut result,
            PortableCategory::VerificationError,
            "merge.not_accepted",
            "recursive merge could not prove an accepted output",
            DiagnosticLayer::Verifier,
            vec![],
        );
        return finalize(result, request, &none, context);
    };
    result.extra.insert(
        "output_parse".into(),
        serde_json::to_value(CoreParseResult::from(output_parse)).unwrap(),
    );
    result.ok = true;
    result.output = Some(merged.output);
    result.verification.output_reparsed = Some(true);
    result.verification.structural_equivalence = Some(true);
    clean(&mut result, request, provider, "source-plan", segments);
    finalize(result, request, &none, context)
}

/// Report a clean output as a partition of exact input byte ranges.
fn clean(
    result: &mut OperationResult,
    request: &ValidatedOperationRequest,
    provider: &str,
    strategy: &str,
    segments: Vec<ast_merge::byte_evidence::SourceByteSegment>,
) {
    let input = request.request();
    result.verification.preservation = Some(vec![PreservationProperty {
        property: "exact-source-partition".into(),
        required: true,
        status: "passed".into(),
        extra: Metadata::new(),
    }]);
    result.verification.retained_source_regions = Some(
        segments
            .iter()
            .filter(|segment| segment.written.is_none())
            .map(|segment| {
                let role = role_of(segment.revision);
                ResultSourceRegion {
                    source_id: input.sources[&role].source_id.clone(),
                    source_role: role,
                    range: ResultRange {
                        start_byte: segment.source_range.start_byte,
                        end_byte: segment.source_range.end_byte,
                        extra: Metadata::new(),
                    },
                    sha256: Some(segment.sha256.clone()),
                    extra: [(
                        "output_range".into(),
                        serde_json::to_value(&segment.output_range).unwrap(),
                    )]
                    .into(),
                }
            })
            .collect(),
    );
    result.render_report = [
        ("producer".into(), serde_json::json!(provider)),
        ("strategy".into(), serde_json::json!(strategy)),
        ("source_segments".into(), serde_json::to_value(segments).unwrap()),
    ]
    .into();
}

/// The walk's decisions as report evidence. A child is shown by its first
/// line; the path and level say where it is.
fn decisions(outcome: &RecursiveMergeOutcome) -> serde_json::Value {
    outcome
        .decisions
        .iter()
        .map(|decision| {
            serde_json::json!({
                "path": decision.path,
                "level": decision.level,
                "child": decision.child.lines().next().unwrap_or(""),
                "rule": decision.rule,
            })
        })
        .collect()
}

fn describe(conflict: &ScopedConflict) -> (ConflictCategory, &'static str, &'static str) {
    let (category, code) = match conflict.kind {
        MergeConflictKind::EditEdit => (ConflictCategory::Content, "merge.edit_edit"),
        MergeConflictKind::DeleteEdit => (ConflictCategory::DeleteModify, "merge.delete_edit"),
        MergeConflictKind::InsertInsert => (ConflictCategory::AddAdd, "merge.add_add"),
    };
    (category, code, conflict.kind.message())
}

/// Project the walk's scoped conflicts and the review text that shows them.
fn conflicts(
    result: &mut OperationResult,
    request: &ValidatedOperationRequest,
    provider: &str,
    outcome: &RecursiveMergeOutcome,
    sources: &MergeSources<'_>,
    markers: &ReviewMarkers,
) -> Result<ConflictEvidence, CoreError> {
    let invalid = |error: tree_haver::source::SourceError| CoreError {
        code: "operation.invalid_evidence".into(),
        message: error.to_string(),
    };
    let input = request.request();
    let (review, blocks) = outcome.render_review_with(sources, markers);
    let mut evidence = ConflictEvidence::default();
    let mut shown = Vec::new();
    for (index, (conflict, block)) in outcome.conflicts.iter().zip(&blocks).enumerate() {
        let id = format!("conflict.{index}");
        let decision_id = format!("decision.conflict.{index}");
        let diagnostic_id = format!("diagnostic.conflict.{index}");
        evidence.decisions.insert(decision_id.clone());
        let (category, code, message) = describe(conflict);
        let whole = conflict.level == "root";
        let mut alternatives = Vec::new();
        let mut source_refs = Vec::new();
        for (role, ranges) in
            ROLES.into_iter().zip([&conflict.base, &conflict.ours, &conflict.theirs])
        {
            let source = &input.sources[&role];
            let document = request.sources().get(&source.source_id).map_err(invalid)?;
            let mut regions = Vec::new();
            for range in ranges {
                let bytes = ByteRange { start_byte: range.start, end_byte: range.end };
                let range = ResultRange {
                    start_byte: range.start,
                    end_byte: range.end,
                    extra: Metadata::new(),
                };
                let point = |offset| {
                    document.point(offset).map(|point| ResultPoint {
                        row: point.row,
                        column: point.column,
                        extra: Metadata::new(),
                    })
                };
                source_refs.push(DiagnosticSourceRef {
                    source_id: source.source_id.clone(),
                    role,
                    span: Some(ResultSpan {
                        start_point: point(range.start_byte).map_err(invalid)?,
                        end_point: point(range.end_byte).map_err(invalid)?,
                        range: range.clone(),
                        extra: Metadata::new(),
                    }),
                    extra: Metadata::new(),
                });
                regions.push(ExactConflictRegion {
                    byte_length: (range.end_byte - range.start_byte) as u64,
                    sha256: document.range_digest(bytes).map_err(invalid)?,
                    range,
                    extra: Metadata::new(),
                });
            }
            let present = !regions.is_empty();
            alternatives.push(ConflictSourceAlternative {
                role,
                state: if present { AlternativeState::Present } else { AlternativeState::Absent },
                source_id: present.then(|| source.source_id.clone()),
                regions,
                change_ids: vec![],
                extra: Metadata::new(),
            });
        }
        let sequence = result.diagnostics.len() as u64;
        result.diagnostics.push(DiagnosticRecord::Canonical(PortableDiagnostic {
            schema: DIAGNOSTIC_SCHEMA.into(),
            id: diagnostic_id.clone(),
            sequence,
            severity: DiagnosticSeverity::Error,
            category: PortableCategory::MergeConflict,
            code: code.into(),
            message: message.into(),
            blocking: true,
            operation: Some(OperationKind::Merge3),
            request_id: Some(input.request_id.clone()),
            source_refs,
            subject_refs: Some(vec![DiagnosticSubjectRef {
                kind: "conflict".into(),
                id: id.clone(),
                extra: Metadata::new(),
            }]),
            cause_ids: vec![],
            related_ids: vec![],
            origin: DiagnosticOrigin {
                layer: DiagnosticLayer::Provider,
                provider_id: Some(provider.into()),
                backend_id: None,
                package: None,
                package_version: None,
                native_code: None,
                extra: Metadata::new(),
            },
            data: Metadata::new(),
            extensions: vec![],
            metadata: Metadata::new(),
            extra: Metadata::new(),
        }));
        let review_range = serde_json::json!({"start_byte": block.start, "end_byte": block.end});
        shown.push(serde_json::json!({"conflict_id": id, "range": review_range}));
        let path = if conflict.path.is_empty() { "/".to_string() } else { conflict.path.clone() };
        result.conflicts.push(ConflictRecord::Canonical(Box::new(PortableConflict {
            schema: CONFLICT_SCHEMA.into(),
            id,
            operation: OperationKind::Merge3,
            category,
            code: code.into(),
            message: Some(message.into()),
            subject: ConflictSubject {
                structural_path: Some(path),
                owner_ref: None,
                node_ref: None,
                archive_entry: None,
                binary_region: None,
                whole_document: Some(whole),
                extra: Metadata::new(),
            },
            roles: ROLES.to_vec(),
            alternatives,
            classification: ConflictClassification {
                base_participated: Some(true),
                change_ids: vec![],
                decision_ids: vec![decision_id.clone()],
                extra: [
                    ("level".into(), serde_json::json!(conflict.level)),
                    ("kind".into(), serde_json::json!(conflict.kind.as_str())),
                ]
                .into(),
            },
            localization: ConflictLocalization {
                status: if whole {
                    LocalizationStatus::WholeDocument
                } else {
                    LocalizationStatus::Exact
                },
                verified: true,
                output_regions: vec![],
                extra: [("review_range".into(), review_range)].into(),
            },
            resolution: ConflictResolution {
                status: ResolutionStatus::Unresolved,
                strategy: ResolutionStrategy::None,
                selected_roles: vec![],
                decision_id: None,
                resolver: None,
                reason: None,
                extra: Metadata::new(),
            },
            diagnostic_ids: vec![diagnostic_id],
            change_ids: vec![],
            decision_ids: vec![decision_id],
            render_fragment_ids: vec![],
            extensions: vec![],
            metadata: Metadata::new(),
            extra: Metadata::new(),
        })));
    }
    result.conflicted_output = Some(review);
    result.render_report = [
        ("producer".into(), serde_json::json!(provider)),
        ("strategy".into(), serde_json::json!("scoped-conflict-review")),
        ("artifact_kind".into(), serde_json::json!("unresolved-conflict-review")),
        ("outside_conflicts".into(), serde_json::json!("merged")),
        ("conflict_blocks".into(), serde_json::json!(shown)),
    ]
    .into();
    Ok(evidence)
}
