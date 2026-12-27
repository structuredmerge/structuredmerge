//! Explicit JSON-family execution through the shared TreeHaver snapshot.
use crate::{
    native_operation::{diagnostic, empty_result, finalize, retain_parses, service_failure},
    operation_result::*,
    portable_conflict::*,
    portable_diagnostic::*,
    *,
};
use tree_haver::service::{
    ExecutionContext, PARSE_REQUEST_SCHEMA, ParseService, ParserRegistrySnapshot,
    TreeHaverParseService,
};

/// Verify exported edit/retention evidence against request bytes. This does not
/// turn a foreign result into authority for the semantic decisions in its plan.
pub(crate) fn validate_render(
    result: &OperationResult,
    request: &ValidatedOperationRequest,
) -> Result<(), ResultContractError> {
    let git = request.request().provider_selection.profile_id.as_deref()
        == Some(crate::profiles::GIT_JSON);
    if git {
        crate::git_operation::validate(result, request)?;
    }
    if !matches!(
        result.profile.profile_id.as_deref(),
        Some(crate::profiles::JSON_NESTED | crate::profiles::GIT_JSON)
    ) || !result.ok
    {
        return Ok(());
    }
    if result.operation == OperationKind::Diff2 {
        return crate::json_diff::validate(result, request);
    }
    if result.operation == OperationKind::Analyze {
        return crate::json_analysis::validate(result, request);
    }
    // A merge is the recursive walk's: its bytes are checked with every
    // other walk result's. Here its parses are bound to this request.
    use ResultContractError::InvalidSourceEvidence as Invalid;
    if result.render_report.get("strategy").and_then(|value| value.as_str())
        == Some("text-source-plan")
    {
        // A text merge stands on no parse.
        return Ok(());
    }
    let core: CoreParseResult =
        serde_json::from_value(result.extra.get("output_parse").ok_or(Invalid)?.clone())
            .map_err(|_| Invalid)?;
    let dialect = match request.request().provider_selection.dialect.as_deref().unwrap_or("json") {
        "json" => json_merge::JsonDialect::Json,
        "jsonc" => json_merge::JsonDialect::Jsonc,
        "json5" => json_merge::JsonDialect::Json5,
        _ => return Err(Invalid),
    };
    let inputs = crate::json_diff::validated_parses(result, request, dialect)?;
    let selected = inputs.get(1).ok_or(Invalid)?;
    let mut expected_selection = selected.selection.requested.clone();
    expected_selection.backend_id = Some(selected.backend.id.clone());
    let candidates: Vec<_> = core.selection.candidates.iter().filter(|c| c.selected).collect();
    if !core.parsed.ok
        || core.schema != service::PARSE_RESULT_SCHEMA
        || core.backend != selected.backend
        || core.selection.generation != selected.selection.generation
        || core.selection.digest != selected.selection.digest
        || core.selection.selected_backend.as_ref() != Some(&core.backend.id)
        || core.parsed.request_id != "merge-verification"
        || core.selection.requested != expected_selection
        || candidates.len() != 1
        || candidates[0].backend_id != core.backend.id
        || !candidates[0].rejections.is_empty()
        || candidates[0].available != Some(true)
        || candidates[0].loadable != Some(true)
        || candidates[0].probe_fault.is_some()
    {
        return Err(Invalid);
    }
    Ok(())
}

fn analysis_rejected(result: &mut OperationResult, error: &str) {
    if error.contains("duplicate JSON owner identity is ambiguous") {
        diagnostic(
            result,
            PortableCategory::Ambiguity,
            "json.duplicate_owner_ambiguous",
            "Duplicate JSON member identity is ambiguous.",
            DiagnosticLayer::Analysis,
            vec![],
        );
    } else {
        diagnostic(
            result,
            PortableCategory::UnsupportedFeature,
            "json.analysis_rejected",
            "JSON family analysis rejected the parsed input",
            DiagnosticLayer::Analysis,
            vec![],
        );
    }
}

pub(crate) fn execute(
    request: &ValidatedOperationRequest,
    snapshot: &ParserRegistrySnapshot,
    context: &ExecutionContext,
    service: &TreeHaverParseService,
) -> Result<OperationResult, CoreError> {
    let mut result = empty_result(request);
    let evidence = ConflictEvidence::default();
    let input = request.request();
    let git = input.provider_selection.profile_id.as_deref() == Some(crate::profiles::GIT_JSON);
    let provider = if git { "kernel.git.json" } else { "kernel.json" };
    let git_options = if git { crate::git_operation::options(&input.operation).ok() } else { None };
    let finish = |result| finalize(result, request, &evidence, context);
    let dialect = match input.provider_selection.dialect.as_deref().unwrap_or("json") {
        "json" => json_merge::JsonDialect::Json,
        "jsonc" => json_merge::JsonDialect::Jsonc,
        "json5" => json_merge::JsonDialect::Json5,
        _ => {
            diagnostic(
                &mut result,
                PortableCategory::SelectionError,
                "json.unsupported_dialect",
                "unsupported JSON dialect",
                DiagnosticLayer::Registry,
                vec![],
            );
            return finish(result);
        }
    };
    let operation = match &input.operation {
        OperationPolicy::Analyze(policy) if !git && crate::json_analysis::supports(policy) => {
            "analyze"
        }
        OperationPolicy::Diff2(policy) if !git && crate::json_diff::supports(policy) => "diff2",
        OperationPolicy::Merge2(policy)
            if !git
                && policy.directional_merge == "template-into-current"
                && policy.preference.is_none()
                && policy.add_template_only_nodes.is_none()
                && policy.render_policy == "source-preserving"
                && policy.extra.is_empty()
                && policy.fallback_policy.as_deref().is_none_or(|p| p == "none") =>
        {
            "merge2"
        }
        OperationPolicy::Merge3(policy)
            if policy.render_policy == "source-preserving"
                && ((!git && policy.labels.is_none() && policy.conflict_marker_size.is_none())
                    || (git && git_options.is_some()))
                && policy.concurrent_additions_known()
                && policy.extra.is_empty()
                && policy.fallback_policy.as_deref().is_none_or(|p| p == "none") =>
        {
            "merge3"
        }
        _ => "unsupported",
    };
    if !crate::profiles::profile_operations(
        input.provider_selection.profile_id.as_deref().unwrap_or(""),
    )
    .contains(&input.operation.kind())
        || operation == "unsupported"
        || input.provider_selection.provider_id.as_deref().is_some_and(|id| id != provider)
        || input.provider_selection.family.as_deref().is_some_and(|family| family != "json")
        || !input.provider_selection.extra.is_empty()
        || input.parser_selection.profile_id.is_some()
        || input.parser_selection.language_version.is_some()
        || !input.parser_selection.extra.is_empty()
        || input
            .provider_selection
            .required_capabilities
            .iter()
            .any(|capability| capability != operation)
        || input.extensions.iter().any(|extension| !extension.capabilities.is_empty())
    {
        diagnostic(
            &mut result,
            PortableCategory::UnsupportedFeature,
            "json.unsupported_requirements",
            "JSON profile cannot honor the requested operation or constraints",
            DiagnosticLayer::Registry,
            vec![],
        );
        return finish(result);
    }
    result.provider.provider_id = Some(provider.into());
    result.provider.family = Some("json".into());
    result.profile.profile_id =
        Some(if git { crate::profiles::GIT_JSON } else { crate::profiles::JSON_NESTED }.into());
    let language = if dialect == json_merge::JsonDialect::Json { "json" } else { "json5" };
    let roles = input.operation.kind().source_roles();
    let mut requests = vec![];
    for role in roles {
        let source = request
            .sources()
            .get(&input.sources[role].source_id)
            .map_err(|e| CoreError::new(e.to_string()))?;
        requests.push(ParseRequest {
            schema: PARSE_REQUEST_SCHEMA.into(),
            request_id: format!("{}:{role:?}", input.request_id),
            source: SourceInput {
                descriptor: source.descriptor().clone(),
                bytes: source.bytes().to_vec(),
            },
            language: language.into(),
            dialect: None,
            selection: ParserSelection {
                backend_id: input.parser_selection.backend.clone(),
                preference: input.parser_selection.preference.clone(),
                required_capabilities: input.parser_selection.required_capabilities.clone(),
            },
            options: crate::profiles::operation_parse_options(
                if git { crate::profiles::GIT_JSON } else { crate::profiles::JSON_NESTED },
                input.operation.kind(),
            ),
            metadata: input.metadata.clone(),
            extra: Metadata::new(),
        });
    }
    if matches!(operation, "merge2" | "merge3") {
        // A parse its parser accepted may still not be a document of the
        // requested dialect: the profile refuses it.
        let refuse = |parsed: &tree_haver::service::ParsedResult| {
            json_merge::recursive::refused(parsed, dialect)
        };
        let policy =
            crate::recursive_operation::WalkPolicy { refuse: Some(&refuse), markers: git_options };
        return crate::recursive_operation::execute(
            result,
            request,
            requests,
            snapshot,
            context,
            service,
            provider,
            json_merge::recursive::merge,
            &policy,
        );
    }
    let parses = match service.parse_batch(requests, snapshot, context) {
        Ok(parses) => parses,
        Err(error) => {
            service_failure(&mut result, error);
            return finish(result);
        }
    };
    retain_parses(&mut result, &parses);
    for parsed in &parses {
        if !parsed.document.output().ok {
            diagnostic(
                &mut result,
                PortableCategory::ParseError,
                "json.parse_rejected",
                "JSON parser rejected input",
                DiagnosticLayer::Parser,
                vec![DiagnosticSourceRef {
                    source_id: parsed.source.descriptor().source_id.clone(),
                    role: parsed.source.descriptor().role,
                    span: None,
                    extra: Metadata::new(),
                }],
            );
        }
    }
    // Comments are a syntax error in strict JSON. The grammar tolerates them,
    // so reject them here as a parse error of the role that carries them.
    if dialect == json_merge::JsonDialect::Json {
        for parsed in &parses {
            let output = parsed.document.output();
            if output.ok && output.nodes.iter().any(|node| node.kind == "comment") {
                diagnostic(
                    &mut result,
                    PortableCategory::ParseError,
                    "json.strict_comment_rejected",
                    "Comments are not supported in strict JSON.",
                    DiagnosticLayer::Parser,
                    vec![DiagnosticSourceRef {
                        source_id: parsed.source.descriptor().source_id.clone(),
                        role: parsed.source.descriptor().role,
                        span: None,
                        extra: Metadata::new(),
                    }],
                );
            }
        }
    }
    if !result.diagnostics.is_empty() {
        return finish(result);
    }
    if let Err(error) = context.check() {
        service_failure(&mut result, error);
        return finish(result);
    }
    if operation == "analyze" {
        match crate::json_analysis::project(&parses[0], dialect) {
            Ok(analysis) => {
                result.ok = true;
                result.analysis = Some(analysis);
                result.verification.classification_reached = Some(true);
                result.verification.consumed_source_roles = Some(roles.to_vec());
            }
            Err(error) => analysis_rejected(&mut result, &error),
        }
        return finish(result);
    }
    match crate::json_diff::project(&parses[0], &parses[1], dialect) {
        Ok((changes, diff)) => {
            result.ok = true;
            result.changes = changes;
            result.diff = Some(diff);
            result.verification.classification_reached = Some(true);
            result.verification.consumed_source_roles = Some(roles.to_vec());
        }
        Err(error) => analysis_rejected(&mut result, &error),
    }
    finish(result)
}
