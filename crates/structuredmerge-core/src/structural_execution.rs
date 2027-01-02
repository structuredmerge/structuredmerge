//! Parse, apply and verify profile-driven edits against one immutable source.

use crate::{
    ByteRange, CoreError, OperationControl, ParseLimits, ParseRequest, ParserProviderDescriptor,
    ParserSelection, SourceDescriptor, SourceEditLimits, SourceEncoding, SourceInput, SourceRole,
    edits::render_source_edits, profiles::GITIGNORE_DOCUMENT, source_input,
};
use ast_crispr::{StructuralEdit, plan_line_edits};
use ast_merge::merge_profile::{LineMember, project_line_members};
use generic_merge::profile::GITIGNORE_PROFILE;
use serde::{Deserialize, Serialize};
use tree_haver::service::{
    ExecutionContext, PARSE_REQUEST_SCHEMA, ParseService, ParsedResult, ParserConstraints,
    ParserRegistrySnapshot, ServiceError, TreeHaverParseService,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StructuralEditRequest {
    pub request_id: String,
    pub source: SourceInput,
    pub profile_id: String,
    pub dialect: Option<String>,
    pub operations: Vec<StructuralEdit>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StructuralEditLimits {
    pub source_edits: SourceEditLimits,
    pub parse: ParseLimits,
    pub max_operations: usize,
    /// Combined number of selector keys and cardinality constraints.
    pub max_selectors: usize,
    pub max_selector_bytes: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StructuralEditOperationResult {
    pub matched_count: usize,
    pub original_ranges: Vec<ByteRange>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct StructuralEditResult {
    pub request_id: String,
    pub source: SourceDescriptor,
    pub profile_id: String,
    pub parser_identity: ParserProviderDescriptor,
    pub output: String,
    pub operations: Vec<StructuralEditOperationResult>,
}

/// The first supported profile is gitignore. Register its cached language-pack
/// parser before execution. Both parses use the same registry snapshot.
pub fn execute_structural_edits(
    request: StructuralEditRequest,
    limits: StructuralEditLimits,
) -> Result<StructuralEditResult, CoreError> {
    execute_structural_edits_controlled(request, limits, &OperationControl::new())
}

pub fn execute_structural_edits_controlled(
    request: StructuralEditRequest,
    limits: StructuralEditLimits,
    control: &OperationControl,
) -> Result<StructuralEditResult, CoreError> {
    let context = limits.parse.clone().controlled_context(control)?;
    context.check()?;
    let snapshot = crate::host::registry()
        .snapshot()
        .map_err(|error| failure("registry", format!("{error:?}")))?;
    execute(request, limits, &snapshot, context)
}

fn execute(
    request: StructuralEditRequest,
    limits: StructuralEditLimits,
    snapshot: &ParserRegistrySnapshot,
    mut context: ExecutionContext,
) -> Result<StructuralEditResult, CoreError> {
    validate_request(&request, &limits)?;
    if request.profile_id != GITIGNORE_DOCUMENT
        || request.dialect.as_deref().is_some_and(|dialect| dialect != "gitignore")
    {
        return Err(failure(
            "selection.unsupported_profile",
            "profile or dialect does not support structural edits",
        ));
    }
    context.max_input_bytes = context.max_input_bytes.min(limits.source_edits.max_input_bytes);
    let source = crate::SourceDocument::validate(request.source, context.max_input_bytes)
        .map_err(tree_haver::service::ServiceError::Source)?;
    let language = "gitignore";
    let allowed_backend_ids: Vec<_> = snapshot
        .inventory()
        .providers
        .into_iter()
        .filter(|provider| {
            provider.parser == "tree-sitter-language-pack"
                && provider.grammar.as_deref() == Some(language)
                && provider.metadata.get("grammar_policy").and_then(serde_json::Value::as_str)
                    == Some("cached-only")
        })
        .map(|provider| provider.id)
        .collect();
    if allowed_backend_ids.is_empty() {
        return Err(failure("selection.no_parser", "register a cached gitignore parser"));
    }
    let service = TreeHaverParseService::default()
        .with_constraints(ParserConstraints { allowed_backend_ids, ..Default::default() })?;
    let parse_request = |source, backend_id| ParseRequest {
        schema: PARSE_REQUEST_SCHEMA.into(),
        request_id: request.request_id.clone(),
        source,
        language: language.into(),
        // The registry uses the unsuffixed grammar language for this profile.
        dialect: None,
        selection: ParserSelection {
            backend_id,
            preference: vec![],
            required_capabilities: vec!["source_spans".into()],
        },
        options: Default::default(),
        metadata: Default::default(),
        extra: Default::default(),
    };
    let input =
        SourceInput { descriptor: source.descriptor().clone(), bytes: source.bytes().to_vec() };
    let parsed = parse_one(&service, parse_request(input, None), snapshot, &context)?;
    let members = gitignore_members(&parsed)?;
    let plan = plan_line_edits(&members, request.operations, limits.source_edits.max_edits)
        .map_err(|error| failure(&error.code, error.message))?;
    context.check()?;
    let output = render_source_edits(&source, &plan.edits, &limits.source_edits)?;

    if !plan.edits.is_empty() {
        let candidate = source_input(
            source.descriptor().source_id.clone(),
            SourceRole::Source,
            SourceEncoding::Utf8,
            output.as_bytes().to_vec(),
        )
        .map_err(tree_haver::service::ServiceError::Source)?;
        let verified = parse_one(
            &service,
            parse_request(candidate, Some(parsed.backend.id.clone())),
            snapshot,
            &context,
        )?;
        let surviving = gitignore_members(&verified)?;
        let expected = members
            .iter()
            .enumerate()
            .filter(|(index, _)| !plan.removed_members.contains(index))
            .map(|(_, member)| &member.key);
        if verified.backend != parsed.backend
            || !expected.eq(surviving.iter().map(|member| &member.key))
        {
            return Err(failure(
                "source_edit.rejected",
                "edited gitignore did not retain the expected rules and parser identity",
            ));
        }
    }
    context.check()?;

    Ok(StructuralEditResult {
        request_id: request.request_id,
        source: source.descriptor().clone(),
        profile_id: request.profile_id,
        parser_identity: parsed.backend,
        output,
        operations: plan
            .original_ranges
            .into_iter()
            .map(|ranges| StructuralEditOperationResult {
                matched_count: ranges.len(),
                original_ranges: ranges
                    .into_iter()
                    .map(|range| ByteRange { start_byte: range.start, end_byte: range.end })
                    .collect(),
            })
            .collect(),
    })
}

fn validate_request(
    request: &StructuralEditRequest,
    limits: &StructuralEditLimits,
) -> Result<(), CoreError> {
    if request.request_id.is_empty()
        || request.source.descriptor.role != SourceRole::Source
        || request.source.descriptor.encoding != SourceEncoding::Utf8
    {
        return Err(failure(
            "request.invalid",
            "structural edits require request identity and a UTF-8 source-role input",
        ));
    }
    if request.operations.len() > limits.max_operations {
        return Err(failure("resource.limit", "structural operation limit exceeded"));
    }
    let mut selectors = limits.max_selectors;
    let mut bytes = limits.max_selector_bytes;
    let limit_error = || failure("resource.limit", "structural selector limit exceeded");
    for StructuralEdit { keys, limit, .. } in &request.operations {
        selectors = selectors.checked_sub(keys.len()).ok_or_else(limit_error)?;
        selectors = selectors
            .checked_sub(limit.as_ref().map_or(0, |limit| limit.constraints.len()))
            .ok_or_else(limit_error)?;
        if keys.is_empty() || keys.iter().any(String::is_empty) {
            return Err(failure("request.invalid", "structural delete requires nonempty keys"));
        }
        for key in keys {
            bytes = bytes.checked_sub(key.len()).ok_or_else(limit_error)?;
        }
    }
    Ok(())
}

fn parse_one(
    service: &TreeHaverParseService,
    request: ParseRequest,
    snapshot: &ParserRegistrySnapshot,
    context: &ExecutionContext,
) -> Result<ParsedResult, CoreError> {
    let expected = request.source.descriptor.clone();
    let parses = service.parse_batch(vec![request], snapshot, context);
    context.check()?;
    let mut parses = parses.map_err(|error| match error {
        ServiceError::Provider { fault, .. } if fault.code == "resource.limit" => {
            failure("resource.limit", fault.message)
        }
        error => CoreError::from(error),
    })?;
    if parses.len() != 1 || parses[0].source.descriptor() != &expected {
        return Err(failure(
            "parser.invalid_result",
            "structural edit parser did not return its input",
        ));
    }
    let parsed = parses.remove(0);
    if !parsed.document.output().ok {
        return Err(failure("parse.rejected", "gitignore parser rejected the document"));
    }
    Ok(parsed)
}

fn gitignore_members(parsed: &ParsedResult) -> Result<Vec<LineMember>, CoreError> {
    project_line_members(parsed, &GITIGNORE_PROFILE)
        .map_err(|message| failure("selection.unsupported_boundary", message))
}

fn failure(code: &str, message: impl Into<String>) -> CoreError {
    CoreError { code: code.into(), message: message.into() }
}
