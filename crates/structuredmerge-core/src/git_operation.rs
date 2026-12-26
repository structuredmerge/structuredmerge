//! Git-specific policy and evidence on the common operation carrier. Neither
//! host adapters nor the carrier infer merge decisions from rendered text.
use crate::{operation_result::*, *};
use ast_merge::recursive_merge::{MergeSources, ReviewMarkers};

pub(crate) fn options(policy: &OperationPolicy) -> Result<ReviewMarkers, String> {
    let OperationPolicy::Merge3(policy) = policy else {
        return Err("Git profile supports merge3 only".into());
    };
    if policy.render_policy != "source-preserving"
        || !policy.extra.is_empty()
        || policy.fallback_policy.as_deref().is_some_and(|p| p != "none")
    {
        return Err("unsupported Git merge policy".into());
    }
    let mut options = ReviewMarkers::default();
    if let Some(size) = policy.conflict_marker_size {
        options.size = usize::try_from(size).map_err(|e| e.to_string())?;
    }
    for (role, label) in policy.labels.iter().flatten() {
        match role.as_str() {
            "base" => options.base = label.clone(),
            "ours" => options.ours = label.clone(),
            "theirs" => options.theirs = label.clone(),
            _ => return Err("unknown Git conflict label role".into()),
        }
    }
    options.validate()?;
    Ok(options)
}

pub(crate) fn validate(
    result: &OperationResult,
    request: &ValidatedOperationRequest,
) -> Result<(), ResultContractError> {
    use ResultContractError::InvalidSourceEvidence as Invalid;
    // Selection/parser failures may precede classification. They must not carry
    // an output or rendering claim from this profile.
    if result.verification.classification_reached != Some(true) {
        return if !result.ok
            && result.output.is_none()
            && result.conflicted_output.is_none()
            && result.conflicts.is_empty()
            && result.render_report.is_empty()
        {
            Ok(())
        } else {
            Err(Invalid)
        };
    }
    let input = request.request();
    let options = options(&input.operation).map_err(|_| Invalid)?;
    if result.operation != OperationKind::Merge3
        || result.provider.provider_id.as_deref() != Some("kernel.git.json")
        || result.profile.profile_id.as_deref() != Some(crate::profiles::GIT_JSON)
        || result.verification.base_participated != Some(true)
    {
        return Err(Invalid);
    }
    let dialect = match input.provider_selection.dialect.as_deref().unwrap_or("json") {
        "json" => json_merge::JsonDialect::Json,
        "jsonc" => json_merge::JsonDialect::Jsonc,
        "json5" => json_merge::JsonDialect::Json5,
        _ => return Err(Invalid),
    };
    // A conflict review is replayed from the inputs. An input the parser
    // rejected has no parse to replay from: its text merge is not checked
    // here.
    if result.ok {
        return Ok(());
    }
    let Ok(parses) = crate::json_diff::validated_parses(result, request, dialect) else {
        return Ok(());
    };
    // No reparse: a replay cannot authorize a clean output, and a result
    // that conflicts does not depend on one.
    let merged = json_merge::recursive::merge(
        Some(&parses[0]),
        &parses[1],
        &parses[2],
        input.operation.three_way_mode(),
        &|_| None,
    )
    .map_err(|_| Invalid)?;
    let text =
        |index: usize| std::str::from_utf8(parses[index].source.bytes()).map_err(|_| Invalid);
    let sources = MergeSources { base: text(0)?, ours: text(1)?, theirs: text(2)? };
    let (review, _) = merged.outcome.render_review_with(&sources, &options);
    if result.conflicts.is_empty() {
        return if result.conflicted_output.is_none() { Ok(()) } else { Err(Invalid) };
    }
    if merged.outcome.conflicts.len() != result.conflicts.len()
        || result.conflicted_output.as_deref() != Some(review.as_str())
        || result.output.is_some()
        || result.verification.output_reparsed.is_some()
        || result.verification.structural_equivalence.is_some()
        || result.verification.preservation.is_some()
        || result.verification.retained_source_regions.is_some()
    {
        return Err(Invalid);
    }
    Ok(())
}
