#![doc = include_str!("../README.md")]
mod execution;
pub use execution::{
    PlannedEdits, StructuralEdit, StructuralEditAction, StructuralMatchLimit, plan_line_edits,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprOperationReport {
    pub operation_kind: String,
    pub operation_family: String,
    pub known_operation_kind: bool,
    pub source_requirement: String,
    pub known_source_requirement: bool,
    pub destination_requirement: String,
    pub known_destination_requirement: bool,
    pub replacement_source: String,
    pub known_replacement_source: bool,
    pub captures_source_text: bool,
    pub supports_if_missing: bool,
    pub selects_source: bool,
    pub requires_source: bool,
    pub supports_destination: bool,
    pub requires_destination: bool,
    pub explicit_replacement: bool,
    pub may_reuse_captured_text: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprBatchOperationReport {
    pub operation_count: usize,
    pub operation_kinds: Vec<String>,
    pub operation_profiles: Vec<CrisprOperationReport>,
}

pub const PACKAGE_NAME: &str = "ast-crispr";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprMatchReport {
    pub start_boundary: String,
    pub start_boundary_family: String,
    pub known_start_boundary: bool,
    pub end_boundary: String,
    pub end_boundary_family: String,
    pub known_end_boundary: bool,
    pub payload_kind: String,
    pub payload_family: String,
    pub known_payload_kind: bool,
    pub comment_anchored: bool,
    pub trailing_gap_extended: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprSelectionReport {
    pub owner_scope: String,
    pub owner_selector: String,
    pub owner_selector_family: String,
    pub known_owner_selector: bool,
    pub selector_kind: String,
    pub selector_kind_family: String,
    pub known_selector_kind: bool,
    pub selection_intent: String,
    pub selection_intent_family: String,
    pub known_selection_intent: bool,
    pub comment_region: Option<String>,
    pub comment_region_family: String,
    pub known_comment_region: bool,
    pub comment_anchored: bool,
    pub include_trailing_gap: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprDestinationReport {
    pub resolution_kind: String,
    pub resolution_family: String,
    pub known_resolution_kind: bool,
    pub resolution_source: String,
    pub resolution_source_family: String,
    pub known_resolution_source: bool,
    pub anchor_boundary: String,
    pub anchor_boundary_family: String,
    pub known_anchor_boundary: bool,
    pub used_if_missing: bool,
    pub append_fallback: bool,
    pub anchored: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Error {
    pub code: String,
    pub message: String,
}

type Predicate = fn(usize, usize) -> bool;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CrisprLimitOperator {
    Equal,
    NotEqual,
    AtMost,
    AtLeast,
    LessThan,
    GreaterThan,
}

impl CrisprLimitOperator {
    fn parts(self) -> (&'static str, Predicate) {
        match self {
            Self::Equal => ("==", |count, value| count == value),
            Self::NotEqual => ("!=", |count, value| count != value),
            Self::AtMost => ("<=", |count, value| count <= value),
            Self::AtLeast => (">=", |count, value| count >= value),
            Self::LessThan => ("<", |count, value| count < value),
            Self::GreaterThan => (">", |count, value| count > value),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprLimitConstraint {
    pub operator: CrisprLimitOperator,
    pub value: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprLimitReport {
    pub description: String,
    pub counts: Vec<usize>,
    pub allowed: Vec<bool>,
}

#[derive(Clone)]
struct LimitConstraint {
    description: String,
    value: usize,
    predicate: Predicate,
}

#[derive(Clone)]
pub struct Limit {
    constraints: Vec<LimitConstraint>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatchProfile {
    pub start_boundary: String,
    pub end_boundary: String,
    pub payload_kind: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelectionProfile {
    pub owner_scope: String,
    pub owner_selector: String,
    pub selector_kind: String,
    pub selection_intent: String,
    pub comment_region: Option<String>,
    pub include_trailing_gap: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DestinationProfile {
    pub resolution_kind: String,
    pub resolution_source: String,
    pub anchor_boundary: String,
    pub used_if_missing: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationProfile {
    pub operation_kind: String,
    pub source_requirement: String,
    pub destination_requirement: String,
    pub replacement_source: String,
    pub captures_source_text: bool,
    pub supports_if_missing: bool,
}

struct ProfileDescriptor {
    family: &'static str,
}

impl Limit {
    /// None preserves the default exactly-one constraint; an empty list is
    /// an empty conjunction, matching the existing array specification.
    pub fn from_constraints(constraints: Option<Vec<CrisprLimitConstraint>>) -> Self {
        let constraints = constraints.unwrap_or_else(|| {
            vec![CrisprLimitConstraint { operator: CrisprLimitOperator::Equal, value: 1 }]
        });
        Self {
            constraints: constraints
                .into_iter()
                .map(|constraint| {
                    let (operator, predicate) = constraint.operator.parts();
                    LimitConstraint {
                        description: format!("{operator} {}", constraint.value),
                        value: constraint.value,
                        predicate,
                    }
                })
                .collect(),
        }
    }

    pub fn new(spec: Option<&Value>) -> Result<Self, Error> {
        let default_spec = json!({"exactly": 1});
        let active_spec = match spec {
            Some(Value::Null) | None => &default_spec,
            Some(value) => value,
        };
        let constraints = normalize_limit(active_spec)?;
        Ok(Self { constraints })
    }

    pub fn allows(&self, count: usize) -> bool {
        self.constraints.iter().all(|constraint| (constraint.predicate)(count, constraint.value))
    }

    pub fn describe(&self) -> String {
        self.constraints
            .iter()
            .map(|constraint| constraint.description.as_str())
            .collect::<Vec<_>>()
            .join(" and ")
    }
}

impl MatchProfile {
    pub fn new(start_boundary: &str, end_boundary: &str, payload_kind: &str) -> Self {
        Self {
            start_boundary: start_boundary.to_string(),
            end_boundary: end_boundary.to_string(),
            payload_kind: payload_kind.to_string(),
        }
    }

    pub fn typed_report(&self) -> CrisprMatchReport {
        let (start_family, known_start_boundary) =
            descriptor_family(start_boundary_descriptor(&self.start_boundary));
        let (end_family, known_end_boundary) =
            descriptor_family(end_boundary_descriptor(&self.end_boundary));
        let (payload_family, known_payload_kind) =
            descriptor_family(payload_kind_descriptor(&self.payload_kind));
        CrisprMatchReport {
            start_boundary: self.start_boundary.clone(),
            start_boundary_family: start_family.into(),
            known_start_boundary,
            end_boundary: self.end_boundary.clone(),
            end_boundary_family: end_family.into(),
            known_end_boundary,
            payload_kind: self.payload_kind.clone(),
            payload_family: payload_family.into(),
            known_payload_kind,
            comment_anchored: start_family == "comment_anchor" || payload_family == "comment_owned",
            trailing_gap_extended: end_family == "gap_extension",
        }
    }

    pub fn report(&self) -> Value {
        json!(self.typed_report())
    }
}

impl SelectionProfile {
    pub fn new(
        owner_scope: &str,
        owner_selector: &str,
        selector_kind: &str,
        selection_intent: &str,
        comment_region: Option<&str>,
        include_trailing_gap: bool,
    ) -> Self {
        Self {
            owner_scope: defaulted(owner_scope, "shared_default"),
            owner_selector: defaulted(owner_selector, "line_bound_statements"),
            selector_kind: defaulted(selector_kind, "owner_filter"),
            selection_intent: defaulted(selection_intent, "predicate_filter"),
            comment_region: comment_region.map(str::to_string),
            include_trailing_gap,
        }
    }

    pub fn typed_report(&self) -> CrisprSelectionReport {
        let (owner_selector_family, known_owner_selector) =
            descriptor_family(owner_selector_descriptor(&self.owner_selector));
        let (selector_kind_family, known_selector_kind) =
            descriptor_family(selector_kind_descriptor(&self.selector_kind));
        let (selection_intent_family, known_selection_intent) =
            descriptor_family(selection_intent_descriptor(&self.selection_intent));
        let (comment_region_family, known_comment_region) = match self.comment_region.as_deref() {
            Some(comment_region) => descriptor_family(comment_region_descriptor(comment_region)),
            None => ("none", false),
        };
        CrisprSelectionReport {
            owner_scope: self.owner_scope.clone(),
            owner_selector: self.owner_selector.clone(),
            owner_selector_family: owner_selector_family.into(),
            known_owner_selector,
            selector_kind: self.selector_kind.clone(),
            selector_kind_family: selector_kind_family.into(),
            known_selector_kind,
            selection_intent: self.selection_intent.clone(),
            selection_intent_family: selection_intent_family.into(),
            known_selection_intent,
            comment_region: self.comment_region.clone(),
            comment_region_family: comment_region_family.into(),
            known_comment_region,
            comment_anchored: selector_kind_family == "comment_anchor"
                || selection_intent_family == "comment"
                || known_comment_region,
            include_trailing_gap: self.include_trailing_gap,
        }
    }

    pub fn report(&self) -> Value {
        json!(self.typed_report())
    }
}

impl DestinationProfile {
    pub fn new(
        resolution_kind: &str,
        resolution_source: &str,
        anchor_boundary: &str,
        used_if_missing: bool,
    ) -> Self {
        Self {
            resolution_kind: defaulted(resolution_kind, "append_fallback"),
            resolution_source: defaulted(resolution_source, "none"),
            anchor_boundary: defaulted(anchor_boundary, "none"),
            used_if_missing,
        }
    }

    pub fn typed_report(&self) -> CrisprDestinationReport {
        let (resolution_family, known_resolution_kind) =
            descriptor_family(resolution_kind_descriptor(&self.resolution_kind));
        let (resolution_source_family, known_resolution_source) =
            descriptor_family(resolution_source_descriptor(&self.resolution_source));
        let (anchor_boundary_family, known_anchor_boundary) =
            descriptor_family(anchor_boundary_descriptor(&self.anchor_boundary));
        CrisprDestinationReport {
            resolution_kind: self.resolution_kind.clone(),
            resolution_family: resolution_family.into(),
            known_resolution_kind,
            resolution_source: self.resolution_source.clone(),
            resolution_source_family: resolution_source_family.into(),
            known_resolution_source,
            anchor_boundary: self.anchor_boundary.clone(),
            anchor_boundary_family: anchor_boundary_family.into(),
            known_anchor_boundary,
            used_if_missing: self.used_if_missing,
            append_fallback: self.resolution_kind == "append_fallback",
            anchored: resolution_family == "anchored",
        }
    }

    pub fn report(&self) -> Value {
        json!(self.typed_report())
    }
}

impl OperationProfile {
    pub fn new(
        operation_kind: &str,
        source_requirement: &str,
        destination_requirement: &str,
        replacement_source: &str,
        captures_source_text: bool,
        supports_if_missing: bool,
    ) -> Self {
        Self {
            operation_kind: defaulted(operation_kind, "replace"),
            source_requirement: defaulted(source_requirement, "required"),
            destination_requirement: defaulted(destination_requirement, "none"),
            replacement_source: defaulted(replacement_source, "explicit_text"),
            captures_source_text,
            supports_if_missing,
        }
    }

    pub fn typed_report(&self) -> CrisprOperationReport {
        let (operation_family, known_operation_kind) =
            descriptor_family(operation_kind_descriptor(&self.operation_kind));
        CrisprOperationReport {
            operation_kind: self.operation_kind.clone(),
            operation_family: operation_family.into(),
            known_operation_kind,
            source_requirement: self.source_requirement.clone(),
            known_source_requirement: known_requirement(&self.source_requirement),
            destination_requirement: self.destination_requirement.clone(),
            known_destination_requirement: known_requirement(&self.destination_requirement),
            replacement_source: self.replacement_source.clone(),
            known_replacement_source: known_replacement_source(&self.replacement_source),
            captures_source_text: self.captures_source_text,
            supports_if_missing: self.supports_if_missing,
            selects_source: self.source_requirement != "none",
            requires_source: self.source_requirement == "required",
            supports_destination: self.destination_requirement != "none",
            requires_destination: self.destination_requirement == "required",
            explicit_replacement: self.replacement_source == "explicit_text",
            may_reuse_captured_text: self.replacement_source == "captured_text_or_explicit",
        }
    }

    pub fn report(&self) -> Value {
        json!(self.typed_report())
    }
}

pub fn replace_operation() -> OperationProfile {
    OperationProfile::new("replace", "required", "none", "explicit_text", true, false)
}

pub fn delete_operation() -> OperationProfile {
    OperationProfile::new("delete", "required", "none", "none", true, false)
}

pub fn insert_operation() -> OperationProfile {
    OperationProfile::new("insert", "none", "optional", "explicit_text", false, true)
}

pub fn move_operation() -> OperationProfile {
    OperationProfile::new("move", "optional", "optional", "captured_text_or_explicit", true, true)
}

pub fn batch_operation_report(profiles: &[OperationProfile]) -> Value {
    json!(typed_batch_operation_report(profiles))
}

pub fn typed_batch_operation_report(profiles: &[OperationProfile]) -> CrisprBatchOperationReport {
    CrisprBatchOperationReport {
        operation_count: profiles.len(),
        operation_kinds: profiles.iter().map(|profile| profile.operation_kind.clone()).collect(),
        operation_profiles: profiles.iter().map(OperationProfile::typed_report).collect(),
    }
}

fn defaulted(value: &str, fallback: &str) -> String {
    if value.is_empty() { fallback } else { value }.to_string()
}

fn descriptor_family(descriptor: Option<ProfileDescriptor>) -> (&'static str, bool) {
    match descriptor {
        Some(descriptor) => (descriptor.family, true),
        None => ("unknown", false),
    }
}

fn start_boundary_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "owner_start" => Some(ProfileDescriptor { family: "structural_owner" }),
        "comment_region_start" => Some(ProfileDescriptor { family: "comment_anchor" }),
        _ => None,
    }
}

fn end_boundary_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "owner_end" => Some(ProfileDescriptor { family: "structural_owner" }),
        "owner_end_plus_trailing_gap" => Some(ProfileDescriptor { family: "gap_extension" }),
        _ => None,
    }
}

fn payload_kind_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "structural_owner_body" => Some(ProfileDescriptor { family: "owner_body" }),
        "comment_owned_body" => Some(ProfileDescriptor { family: "comment_owned" }),
        "section_branch" => Some(ProfileDescriptor { family: "section_branch" }),
        _ => None,
    }
}

fn owner_selector_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "line_bound_statements" => Some(ProfileDescriptor { family: "line_oriented" }),
        "heading_sections" => Some(ProfileDescriptor { family: "section" }),
        _ => None,
    }
}

fn selector_kind_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "owner_filter" => Some(ProfileDescriptor { family: "owner_filter" }),
        "comment_region_owner" => Some(ProfileDescriptor { family: "comment_anchor" }),
        "heading_section" => Some(ProfileDescriptor { family: "section_branch" }),
        _ => None,
    }
}

fn selection_intent_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "predicate_filter" => Some(ProfileDescriptor { family: "predicate" }),
        "comment_region_filter" => Some(ProfileDescriptor { family: "comment" }),
        "section_heading" => Some(ProfileDescriptor { family: "section" }),
        _ => None,
    }
}

fn comment_region_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "leading" => Some(ProfileDescriptor { family: "leading" }),
        "trailing" => Some(ProfileDescriptor { family: "trailing" }),
        "inline" => Some(ProfileDescriptor { family: "inline" }),
        _ => None,
    }
}

fn resolution_kind_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "append_fallback" => Some(ProfileDescriptor { family: "append" }),
        "anchor_after_statement" => Some(ProfileDescriptor { family: "anchored" }),
        _ => None,
    }
}

fn resolution_source_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "none" => Some(ProfileDescriptor { family: "implicit" }),
        "callable" => Some(ProfileDescriptor { family: "callable" }),
        "selector" => Some(ProfileDescriptor { family: "selector" }),
        _ => None,
    }
}

fn anchor_boundary_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "none" => Some(ProfileDescriptor { family: "none" }),
        "statement_end_plus_following_gap" => {
            Some(ProfileDescriptor { family: "gap_preserving_statement" })
        }
        _ => None,
    }
}

fn operation_kind_descriptor(value: &str) -> Option<ProfileDescriptor> {
    match value {
        "replace" => Some(ProfileDescriptor { family: "rewrite" }),
        "delete" => Some(ProfileDescriptor { family: "removal" }),
        "insert" => Some(ProfileDescriptor { family: "insertion" }),
        "move" => Some(ProfileDescriptor { family: "relocation" }),
        _ => None,
    }
}

fn known_requirement(value: &str) -> bool {
    matches!(value, "none" | "optional" | "required")
}

fn known_replacement_source(value: &str) -> bool {
    matches!(value, "none" | "explicit_text" | "captured_text_or_explicit")
}

fn normalize_limit(spec: &Value) -> Result<Vec<LimitConstraint>, Error> {
    match spec {
        Value::Object(map) => normalize_limit_map(spec, map),
        Value::Array(entries) => {
            let mut constraints = Vec::new();
            for entry in entries {
                constraints.extend(normalize_limit(entry)?);
            }
            Ok(constraints)
        }
        Value::String(expression) => Ok(vec![constraint_for_operator(expression)?]),
        _ => Err(Error {
            code: "ast_crispr_limit_unsupported".to_string(),
            message: "Unsupported ast-crispr limit specification".to_string(),
        }),
    }
}

fn normalize_limit_map(
    spec: &Value,
    map: &serde_json::Map<String, Value>,
) -> Result<Vec<LimitConstraint>, Error> {
    let mut constraints = Vec::new();
    if let Some(value) = map.get("exactly").and_then(Value::as_u64) {
        constraints.push(LimitConstraint {
            description: format!("== {value}"),
            value: value as usize,
            predicate: |count, value| count == value,
        });
    }
    if let Some(value) = map.get("at_most").and_then(Value::as_u64) {
        constraints.push(LimitConstraint {
            description: format!("<= {value}"),
            value: value as usize,
            predicate: |count, value| count <= value,
        });
    }
    if let Some(value) = map.get("at_least").and_then(Value::as_u64) {
        constraints.push(LimitConstraint {
            description: format!(">= {value}"),
            value: value as usize,
            predicate: |count, value| count >= value,
        });
    }
    if map.get("none_or_one").and_then(Value::as_bool).unwrap_or(false) {
        constraints.push(LimitConstraint {
            description: "<= 1".to_string(),
            value: 1,
            predicate: |count, value| count <= value,
        });
    }
    if constraints.is_empty() {
        return Err(Error {
            code: "ast_crispr_limit_empty".to_string(),
            message: format!("ast-crispr limit must define at least one constraint: {spec}"),
        });
    }
    Ok(constraints)
}

fn constraint_for_operator(expression: &str) -> Result<LimitConstraint, Error> {
    let trimmed = expression.trim();
    for kind in [
        CrisprLimitOperator::Equal,
        CrisprLimitOperator::NotEqual,
        CrisprLimitOperator::AtMost,
        CrisprLimitOperator::AtLeast,
        CrisprLimitOperator::LessThan,
        CrisprLimitOperator::GreaterThan,
    ] {
        let (operator, predicate) = kind.parts();
        if let Some(rest) = trimmed.strip_prefix(operator) {
            let value = rest.trim().parse::<usize>().map_err(|_| Error {
                code: "ast_crispr_limit_invalid_expression".to_string(),
                message: "Invalid ast-crispr limit expression".to_string(),
            })?;
            return Ok(LimitConstraint {
                description: format!("{operator} {value}"),
                value,
                predicate,
            });
        }
    }
    Err(Error {
        code: "ast_crispr_limit_invalid_expression".to_string(),
        message: "Invalid ast-crispr limit expression".to_string(),
    })
}

pub fn ast_merge_contract_anchor() -> &'static str {
    std::any::type_name::<ast_merge::StructuredEditCrisprExampleParityReport>()
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprBoundaryRelationships {
    pub ast_merge: Vec<String>,
    pub ast_crispr: Vec<String>,
    pub provider_packages: Vec<String>,
    pub ast_template: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprBoundaryImplementation {
    pub language: String,
    pub package_name: String,
    #[serde(rename = "import", skip_serializing_if = "Option::is_none")]
    pub import_path: Option<String>,
    #[serde(rename = "require", skip_serializing_if = "Option::is_none")]
    pub require_path: Option<String>,
    #[serde(rename = "crate", skip_serializing_if = "Option::is_none")]
    pub crate_name: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprBoundaryMetadata {
    pub source: String,
    pub decision: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CrisprBoundaryReport {
    pub package: String,
    pub layer: String,
    pub status: String,
    pub base_contract_package: String,
    pub relationship: CrisprBoundaryRelationships,
    pub implementations: Vec<CrisprBoundaryImplementation>,
    pub initial_exports: Vec<String>,
    pub future_exports: Vec<String>,
    pub metadata: CrisprBoundaryMetadata,
}

/// Historical package-boundary contract, not runtime capability negotiation.
pub fn typed_boundary_report() -> CrisprBoundaryReport {
    let strings = |items: &[&str]| items.iter().map(|value| (*value).to_owned()).collect();
    CrisprBoundaryReport {
        package: PACKAGE_NAME.into(),
        layer: "structural_edit_tool".into(),
        status: "active_thin_package".into(),
        base_contract_package: "ast-merge".into(),
        relationship: CrisprBoundaryRelationships {
            ast_merge: strings(&[
                "owns portable structured-edit envelope contracts",
                "owns transport, report, replay, review, and provider handoff vocabulary",
                "remains the substrate for provider-neutral fixtures"
            ]),
            ast_crispr: strings(&[
                "owns ergonomic structural-edit selectors, profiles, and operation helpers",
                "wraps ast-merge contracts instead of forking them",
                "may grow compatibility helpers for old ast-crispr concepts after fixture-backed review"
            ]),
            provider_packages: strings(&[
                "own parser-specific execution and metadata projection",
                "may expose provider adapters consumed by ast-crispr",
                "keep raw parser details behind normalized tree metadata or semantic sidecars"
            ]),
            ast_template: strings(&[
                "orchestrates template and directory workflows",
                "invokes structural edits through ast-merge or ast-crispr registries/envelopes",
                "does not own parser-specific selectors"
            ]),
        },
        implementations: vec![
            CrisprBoundaryImplementation {
                language: "go".into(), package_name: "astcrispr".into(),
                import_path: Some("github.com/structuredmerge/structuredmerge-go/astcrispr".into()),
                require_path: None, crate_name: None,
            },
            CrisprBoundaryImplementation {
                language: "ruby".into(), package_name: "ast-crispr".into(),
                require_path: Some("ast/crispr".into()), import_path: None, crate_name: None,
            },
            CrisprBoundaryImplementation {
                language: "rust".into(), package_name: "ast-crispr".into(),
                crate_name: Some("ast_crispr".into()), import_path: None, require_path: None,
            },
            CrisprBoundaryImplementation {
                language: "typescript".into(), package_name: "@structuredmerge/ast-crispr".into(),
                import_path: Some("@structuredmerge/ast-crispr".into()), require_path: None, crate_name: None,
            },
        ],
        initial_exports: strings(&[
            "package identity",
            "boundary report",
            "ast-merge structured-edit contract anchor",
            "limit helpers",
            "match profile helpers",
            "selection profile helpers",
            "destination profile helpers",
            "operation profile helpers",
            "replace/delete/insert/move helpers",
            "batch operation helpers"
        ]),
        future_exports: vec![],
        metadata: CrisprBoundaryMetadata {
            source: "legacy_crispr_reference".into(),
            decision: "Keep ast-merge as the base contract layer and revive ast-crispr as a separate thin package in every implementation.".into(),
        },
    }
}

pub fn boundary_report() -> Value {
    json!(typed_boundary_report())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn boundary_report_matches_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-916-ast-crispr-package-boundary")
            .join("ast-crispr-package-boundary.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        assert_eq!(boundary_report(), fixture["boundary"]);
        assert!(ast_merge_contract_anchor().ends_with("StructuredEditCrisprExampleParityReport"));
    }

    #[test]
    fn limit_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-917-ast-crispr-limit-helpers")
            .join("ast-crispr-limit-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let limit = Limit::new(test_case.get("spec")).expect("limit");
            assert_eq!(limit.describe(), test_case["expected_description"]);
            for expectation in test_case["expectations"].as_array().expect("expectations") {
                let count = expectation["count"].as_u64().expect("count") as usize;
                assert_eq!(limit.allows(count), expectation["allowed"]);
            }
        }

        for test_case in fixture["invalid_cases"].as_array().expect("invalid cases") {
            let result = Limit::new(test_case.get("spec"));
            assert!(result.is_err());
            assert_eq!(result.err().expect("invalid limit").code, test_case["expected_error"]);
        }
    }

    #[test]
    fn match_profile_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-918-ast-crispr-match-profile-helpers")
            .join("ast-crispr-match-profile-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let profile_fixture = &test_case["profile"];
            let profile = MatchProfile::new(
                profile_fixture["start_boundary"].as_str().expect("start boundary"),
                profile_fixture["end_boundary"].as_str().expect("end boundary"),
                profile_fixture["payload_kind"].as_str().expect("payload kind"),
            );
            assert_eq!(profile.report(), test_case["expected"]);
        }
    }

    #[test]
    fn selection_profile_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-919-ast-crispr-selection-profile-helpers")
            .join("ast-crispr-selection-profile-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let profile_fixture = &test_case["profile"];
            let profile = SelectionProfile::new(
                profile_fixture["owner_scope"].as_str().expect("owner scope"),
                profile_fixture["owner_selector"].as_str().expect("owner selector"),
                profile_fixture["selector_kind"].as_str().expect("selector kind"),
                profile_fixture["selection_intent"].as_str().expect("selection intent"),
                profile_fixture["comment_region"].as_str(),
                profile_fixture["include_trailing_gap"].as_bool().expect("include trailing gap"),
            );
            assert_eq!(profile.report(), test_case["expected"]);
        }
    }

    #[test]
    fn destination_profile_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-920-ast-crispr-destination-profile-helpers")
            .join("ast-crispr-destination-profile-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let profile_fixture = &test_case["profile"];
            let profile = DestinationProfile::new(
                profile_fixture["resolution_kind"].as_str().expect("resolution kind"),
                profile_fixture["resolution_source"].as_str().expect("resolution source"),
                profile_fixture["anchor_boundary"].as_str().expect("anchor boundary"),
                profile_fixture["used_if_missing"].as_bool().expect("used if missing"),
            );
            assert_eq!(profile.report(), test_case["expected"]);
        }
    }

    #[test]
    fn operation_profile_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-921-ast-crispr-operation-profile-helpers")
            .join("ast-crispr-operation-profile-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let profile_fixture = &test_case["profile"];
            let profile = OperationProfile::new(
                profile_fixture["operation_kind"].as_str().expect("operation kind"),
                profile_fixture["source_requirement"].as_str().expect("source requirement"),
                profile_fixture["destination_requirement"]
                    .as_str()
                    .expect("destination requirement"),
                profile_fixture["replacement_source"].as_str().expect("replacement source"),
                profile_fixture["captures_source_text"].as_bool().expect("captures source text"),
                profile_fixture["supports_if_missing"].as_bool().expect("supports if missing"),
            );
            assert_eq!(profile.report(), test_case["expected"]);
        }
    }

    #[test]
    fn operation_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-922-ast-crispr-operation-helpers")
            .join("ast-crispr-operation-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let profile = match test_case["helper"].as_str().expect("helper") {
                "replace" => replace_operation(),
                "delete" => delete_operation(),
                "insert" => insert_operation(),
                "move" => move_operation(),
                helper => panic!("unknown helper {helper}"),
            };
            assert_eq!(profile.report(), test_case["expected_operation_profile"]);
        }
    }

    #[test]
    fn batch_operation_helpers_match_fixture() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("fixtures")
            .join("diagnostics")
            .join("slice-923-ast-crispr-batch-operation-helpers")
            .join("ast-crispr-batch-operation-helpers.json");
        let source = fs::read_to_string(fixture_path).expect("read fixture");
        let fixture: Value = serde_json::from_str(&source).expect("parse fixture");

        for test_case in fixture["cases"].as_array().expect("cases") {
            let profiles = test_case["helpers"]
                .as_array()
                .expect("helpers")
                .iter()
                .map(|helper| match helper.as_str().expect("helper") {
                    "replace" => replace_operation(),
                    "delete" => delete_operation(),
                    "insert" => insert_operation(),
                    "move" => move_operation(),
                    helper => panic!("unknown helper {helper}"),
                })
                .collect::<Vec<_>>();
            assert_eq!(batch_operation_report(&profiles), test_case["expected"]);
        }
    }
}
