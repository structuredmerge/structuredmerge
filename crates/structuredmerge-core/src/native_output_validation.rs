//! Source and registry consistency for successful common native merge results.
//! This does not authenticate parser facts or independently prove merge semantics.
use crate::{operation_result::*, *};

pub(crate) fn validate(
    result: &OperationResult,
    request: &ValidatedOperationRequest,
) -> Result<(), ResultContractError> {
    use ResultContractError::InvalidSourceEvidence as Invalid;
    if !result.ok
        || !matches!(result.operation, OperationKind::Merge2 | OperationKind::Merge3)
        || !matches!(
            result.profile.profile_id.as_deref(),
            Some(
                profiles::YAML_MAPPING
                    | profiles::JSON_NESTED
                    | profiles::GIT_JSON
                    | profiles::PYTHON_DECLARATIONS
                    | profiles::BASH_OWNERS
                    | profiles::GO_OWNERS
                    | profiles::RUST_OWNERS
                    | profiles::MARKDOWN_SECTIONS
                    | profiles::RBS_DECLARATIONS
                    | profiles::RUBY_STATEMENTS
                    | profiles::TOML_DOCUMENT
                    | profiles::TYPESCRIPT_OWNERS
                    | profiles::C_DECLARATIONS
                    | profiles::CPP_DECLARATIONS
                    | profiles::CSHARP_DECLARATIONS
                    | profiles::JAVA_DECLARATIONS
                    | profiles::JAVASCRIPT_DECLARATIONS
                    | profiles::TEXT_LINES
                    | profiles::DOTENV_DOCUMENT
                    | profiles::GITIGNORE_DOCUMENT
                    | profiles::YAML_DOCUMENT
            )
        )
    {
        return Ok(());
    }
    let inputs: Vec<CoreParseResult> =
        serde_json::from_value(result.extra.get("input_parses").ok_or(Invalid)?.clone())
            .map_err(|_| Invalid)?;
    let roles = result.operation.source_roles();
    if inputs.len() != roles.len() || inputs.is_empty() {
        return Err(Invalid);
    }
    let first = &inputs[0].selection;
    let exact_selected_role = match (
        result.operation,
        result.render_report.get("strategy").and_then(|value| value.as_str()),
    ) {
        (OperationKind::Merge2, Some("exact-incoming-source-selection")) => {
            Some(SourceRole::Incoming)
        }
        (OperationKind::Merge3, Some("exact-revision-source-selection")) => result
            .render_report
            .get("selected_role")
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok()),
        _ => None,
    };
    // A text merge stands on no parse: at least one input was rejected by
    // its parser, or refused by the profile in a parse-error warning that
    // names it, and the output is claimed only as a partition of input bytes.
    let refused = result.diagnostics.iter().any(|record| {
        matches!(record, crate::portable_diagnostic::DiagnosticRecord::Canonical(diagnostic)
            if diagnostic.category == crate::portable_diagnostic::PortableCategory::ParseError
                && !diagnostic.blocking
                && !diagnostic.source_refs.is_empty())
    });
    let text_floor = result.operation == OperationKind::Merge3
        && result.render_report.get("strategy").and_then(|value| value.as_str())
            == Some("text-source-plan");
    if text_floor
        && ((inputs.iter().all(|input| input.parsed.ok) && !refused)
            || result.extra.contains_key("output_parse"))
    {
        return Err(Invalid);
    }
    for (parsed, role) in inputs.iter().zip(roles) {
        let source = request
            .sources()
            .get(&request.request().sources.get(role).ok_or(Invalid)?.source_id)
            .map_err(|_| Invalid)?;
        validate_parse_with_failure(
            parsed,
            source,
            text_floor || exact_selected_role.is_some_and(|selected| *role != selected),
        )?;
        if parsed.selection.generation != first.generation
            || parsed.selection.digest != first.digest
        {
            return Err(Invalid);
        }
    }
    if text_floor {
        return validate_partition(
            result,
            request,
            result.output.as_ref().ok_or(Invalid)?.as_bytes(),
        );
    }
    let output: CoreParseResult =
        serde_json::from_value(result.extra.get("output_parse").ok_or(Invalid)?.clone())
            .map_err(|_| Invalid)?;
    let text = result.output.as_ref().ok_or(Invalid)?;
    if output.parsed.source.role != SourceRole::Output
        || request
            .request()
            .sources
            .values()
            .any(|source| source.source_id == output.parsed.source.source_id)
        || output.selection.generation != first.generation
        || output.selection.digest != first.digest
        || !inputs.iter().any(|input| input.backend == output.backend)
    {
        return Err(Invalid);
    }
    let source = SourceDocument::validate(
        SourceInput { descriptor: output.parsed.source.clone(), bytes: text.as_bytes().to_vec() },
        text.len() as u64,
    )
    .map_err(|_| Invalid)?;
    validate_parse(&output, &source)?;
    validate_partition(result, request, text.as_bytes())
}

fn validate_partition(
    result: &OperationResult,
    request: &ValidatedOperationRequest,
    output: &[u8],
) -> Result<(), ResultContractError> {
    use ResultContractError::InvalidSourceEvidence as Invalid;
    use ast_merge::{SourceRevision, byte_evidence, directional_render};
    let source = |role| {
        request
            .sources()
            .get(&request.request().sources.get(&role).ok_or(Invalid)?.source_id)
            .map_err(|_| Invalid)
    };
    let raw = result.render_report.get("source_segments").ok_or(Invalid)?;
    let regions = result.verification.retained_source_regions.as_ref().ok_or(Invalid)?;
    let strategy;
    if result.operation == OperationKind::Merge2 {
        if result.render_report.get("strategy").and_then(|value| value.as_str())
            == Some("exact-incoming-source-selection")
        {
            strategy = "exact-incoming-source-selection";
            let segments: Vec<directional_render::DirectionalByteSegment> =
                serde_json::from_value(raw.clone()).map_err(|_| Invalid)?;
            let incoming = source(SourceRole::Incoming)?;
            if result.profile.profile_id.as_deref() != Some(profiles::GO_OWNERS)
                || !matches!(&request.request().operation, OperationPolicy::Merge2(policy)
                if policy.directional_merge == "select-incoming-exact")
                || segments.len() != 1
                || regions.len() != 1
            {
                return Err(Invalid);
            }
            let segment = &segments[0];
            let full_range = ByteRange { start_byte: 0, end_byte: incoming.bytes().len() };
            let digest = incoming.descriptor().sha256.as_str();
            if segment.source_id != incoming.descriptor().source_id
                || segment.source_role != SourceRole::Incoming
                || segment.source_range != full_range
                || segment.output_range != full_range
                || segment.sha256 != digest
                || incoming.bytes() != output
            {
                return Err(Invalid);
            }
            validate_region(
                &regions[0],
                &segment.source_id,
                segment.source_role,
                &segment.source_range,
                &segment.output_range,
                &segment.sha256,
            )?;
        } else {
            let operation = &request.request().operation;
            strategy = operation.directional_strategy();
            let segments: Vec<directional_render::DirectionalByteSegment> =
                serde_json::from_value(raw.clone()).map_err(|_| Invalid)?;
            let verify = if operation.prefers_template() {
                if !matches!(
                    result.profile.profile_id.as_deref(),
                    Some(
                        profiles::RUBY_STATEMENTS
                            | profiles::YAML_MAPPING
                            | profiles::YAML_DOCUMENT
                            | profiles::JSON_NESTED
                    )
                ) {
                    return Err(Invalid);
                }
                directional_render::verify_directional_partition
            } else {
                validate_property(result, "all-current-bytes-retained")?;
                directional_render::verify_directional_segments
            };
            verify(output, source(SourceRole::Incoming)?, source(SourceRole::Current)?, &segments)
                .map_err(|_| Invalid)?;
            let written = segments.iter().filter_map(|segment| segment.written.as_deref());
            validate_written(result, written)?;
            let segments: Vec<_> =
                segments.iter().filter(|segment| segment.written.is_none()).collect();
            if regions.len() != segments.len() {
                return Err(Invalid);
            }
            for (region, segment) in regions.iter().zip(segments) {
                validate_region(
                    region,
                    &segment.source_id,
                    segment.source_role,
                    &segment.source_range,
                    &segment.output_range,
                    &segment.sha256,
                )?;
            }
        }
    } else if result.operation == OperationKind::Merge3
        && result.render_report.get("strategy").and_then(|value| value.as_str())
            == Some("exact-revision-source-selection")
    {
        strategy = "exact-revision-source-selection";
        let selected_role: SourceRole = serde_json::from_value(
            result.render_report.get("selected_role").ok_or(Invalid)?.clone(),
        )
        .map_err(|_| Invalid)?;
        let selected = source(selected_role)?;
        let segments: Vec<byte_evidence::SourceByteSegment> =
            serde_json::from_value(raw.clone()).map_err(|_| Invalid)?;
        if segments.len() != 1 || regions.len() != 1 {
            return Err(Invalid);
        }
        let segment = &segments[0];
        let full_range = ByteRange { start_byte: 0, end_byte: selected.bytes().len() };
        let expected_revision = match selected_role {
            SourceRole::Base => SourceRevision::Base,
            SourceRole::Ours => SourceRevision::Ours,
            SourceRole::Theirs => SourceRevision::Theirs,
            _ => return Err(Invalid),
        };
        if segment.id != "exact-source"
            || segment.revision != expected_revision
            || segment.source_range != full_range
            || segment.output_range != full_range
            || segment.sha256 != selected.descriptor().sha256
            || segment.owner_id.is_some()
            || selected.bytes() != output
        {
            return Err(Invalid);
        }
        validate_region(
            &regions[0],
            &selected.descriptor().source_id,
            selected_role,
            &segment.source_range,
            &segment.output_range,
            &segment.sha256,
        )?;
    } else {
        strategy = if result.render_report.get("strategy").and_then(|value| value.as_str())
            == Some("text-source-plan")
        {
            "text-source-plan"
        } else {
            "source-plan"
        };
        let segments: Vec<byte_evidence::SourceByteSegment> =
            serde_json::from_value(raw.clone()).map_err(|_| Invalid)?;
        let sources = [
            (SourceRevision::Base, source(SourceRole::Base)?.bytes()),
            (SourceRevision::Ours, source(SourceRole::Ours)?.bytes()),
            (SourceRevision::Theirs, source(SourceRole::Theirs)?.bytes()),
        ]
        .into();
        byte_evidence::verify_source_byte_segments(output, &sources, &segments)
            .map_err(|_| Invalid)?;
        validate_written(result, segments.iter().filter_map(|segment| segment.written.as_deref()))?;
        let segments: Vec<_> =
            segments.iter().filter(|segment| segment.written.is_none()).collect();
        if regions.len() != segments.len() {
            return Err(Invalid);
        }
        for (region, segment) in regions.iter().zip(segments) {
            let role = match segment.revision {
                SourceRevision::Base => SourceRole::Base,
                SourceRevision::Ours => SourceRole::Ours,
                SourceRevision::Theirs => SourceRole::Theirs,
            };
            validate_region(
                region,
                &request.request().sources[&role].source_id,
                role,
                &segment.source_range,
                &segment.output_range,
                &segment.sha256,
            )?;
        }
    }
    if result.render_report.get("strategy").and_then(|value| value.as_str()) != Some(strategy)
        || result.render_report.get("producer").and_then(|value| value.as_str())
            != Some(result.provider.provider_id.as_deref().ok_or(Invalid)?)
    {
        return Err(Invalid);
    }
    validate_property(result, "exact-source-partition")
}

/// A segment that copies no input holds only a separator the result's
/// profile declares, and only in a merge that stands on a parse.
fn validate_written<'a>(
    result: &OperationResult,
    mut written: impl Iterator<Item = &'a str>,
) -> Result<(), ResultContractError> {
    let declared: Vec<&str> = match result.profile.profile_id.as_deref() {
        _ if result.render_report.get("strategy").and_then(|value| value.as_str())
            == Some("text-source-plan") =>
        {
            Vec::new()
        }
        Some(profiles::JSON_NESTED | profiles::GIT_JSON) => {
            json_merge::profile::JSON_PROFILE.separators().collect()
        }
        Some(profiles::GITIGNORE_DOCUMENT) => vec![generic_merge::recursive::GITIGNORE_LINE_BREAK],
        Some(profiles::RUBY_STATEMENTS) => ruby_merge::profile::RUBY_PROFILE.separators().collect(),
        Some(profiles::TOML_DOCUMENT) => toml_merge::profile::TOML_PROFILE.separators().collect(),
        Some(profiles::YAML_MAPPING | profiles::YAML_DOCUMENT) => {
            yaml_merge::profile::YAML_PROFILE.separators().collect()
        }
        _ => Vec::new(),
    };
    if written.all(|text| declared.contains(&text)) {
        Ok(())
    } else {
        Err(ResultContractError::InvalidSourceEvidence)
    }
}

fn validate_region(
    region: &ResultSourceRegion,
    source_id: &str,
    role: SourceRole,
    source_range: &ByteRange,
    output_range: &ByteRange,
    sha256: &str,
) -> Result<(), ResultContractError> {
    use ResultContractError::InvalidSourceEvidence as Invalid;
    let projected: ByteRange =
        serde_json::from_value(region.extra.get("output_range").ok_or(Invalid)?.clone())
            .map_err(|_| Invalid)?;
    if region.source_id != source_id
        || region.source_role != role
        || region.range.start_byte != source_range.start_byte
        || region.range.end_byte != source_range.end_byte
        || region.sha256.as_deref() != Some(sha256)
        || projected != *output_range
    {
        return Err(Invalid);
    }
    Ok(())
}

fn validate_property(result: &OperationResult, name: &str) -> Result<(), ResultContractError> {
    use ResultContractError::InvalidSourceEvidence as Invalid;
    let mut properties = result
        .verification
        .preservation
        .as_ref()
        .ok_or(Invalid)?
        .iter()
        .filter(|property| property.property == name);
    let property = properties.next().ok_or(Invalid)?;
    if !property.required || property.status != "passed" || properties.next().is_some() {
        return Err(Invalid);
    }
    Ok(())
}

fn validate_parse(
    core: &CoreParseResult,
    source: &SourceDocument,
) -> Result<(), ResultContractError> {
    validate_parse_with_failure(core, source, false)
}

fn validate_parse_with_failure(
    core: &CoreParseResult,
    source: &SourceDocument,
    allow_rejected: bool,
) -> Result<(), ResultContractError> {
    use ResultContractError::InvalidSourceEvidence as Invalid;
    let selected: Vec<_> =
        core.selection.candidates.iter().filter(|candidate| candidate.selected).collect();
    if core.schema != service::PARSE_RESULT_SCHEMA
        || (!core.parsed.ok && !allow_rejected)
        || core.selection.selected_backend.as_ref() != Some(&core.backend.id)
        || selected.len() != 1
        || selected[0].backend_id != core.backend.id
        || selected[0].available != Some(true)
        || selected[0].loadable != Some(true)
        || !selected[0].rejections.is_empty()
        || selected[0].probe_fault.is_some()
    {
        return Err(Invalid);
    }
    parsed::ParsedDocument::validate(
        core.parsed.clone(),
        &core.parsed.request_id,
        source,
        parsed::ParseValidationLimits {
            max_nodes: core.parsed.nodes.len(),
            max_diagnostics: core.parsed.diagnostics.len(),
            partial_tree_allowed: allow_rejected,
            comments_supported: core
                .backend
                .capabilities
                .iter()
                .any(|capability| capability == "comments"),
        },
    )
    .map_err(|_| Invalid)?;
    Ok(())
}
