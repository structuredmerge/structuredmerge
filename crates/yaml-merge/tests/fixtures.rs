#![allow(clippy::single_element_loop)]

use std::{fs, path::PathBuf};

use ast_merge::{
    ConformanceManifest, conformance_family_feature_profile_path, conformance_fixture_path,
};
use serde_json::Value;
use tree_haver::registered_backends;
use yaml_merge::{
    YamlBackend, YamlDialect, YamlOwnerKind, YamlRootKind, available_yaml_backends,
    match_yaml_owners, merge_yaml_with_backend, parse_yaml, parse_yaml_with_backend,
    yaml_backend_feature_profile, yaml_feature_profile, yaml_plan_context_with_backend,
};

fn fixture_path(parts: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("..");
    path.push("..");
    path.push("..");
    path.push("fixtures");

    for part in parts {
        path.push(part);
    }

    path
}

fn read_fixture(parts: &[&str]) -> Value {
    let source = fs::read_to_string(fixture_path(parts)).expect("fixture should be readable");
    serde_json::from_str(&source).expect("fixture should be valid json")
}

fn diagnostic_severity_name(severity: ast_merge::DiagnosticSeverity) -> &'static str {
    match severity {
        ast_merge::DiagnosticSeverity::Info => "info",
        ast_merge::DiagnosticSeverity::Warning => "warning",
        ast_merge::DiagnosticSeverity::Error => "error",
    }
}

fn diagnostic_category_name(category: ast_merge::DiagnosticCategory) -> &'static str {
    match category {
        ast_merge::DiagnosticCategory::ParseError => "parse_error",
        ast_merge::DiagnosticCategory::DestinationParseError => "destination_parse_error",
        ast_merge::DiagnosticCategory::UnsupportedFeature => "unsupported_feature",
        ast_merge::DiagnosticCategory::UnsafeSourceRange => "unsafe_source_range",
        ast_merge::DiagnosticCategory::FallbackApplied => "fallback_applied",
        ast_merge::DiagnosticCategory::Ambiguity => "ambiguity",
        ast_merge::DiagnosticCategory::MergeConflict => "merge_conflict",
        ast_merge::DiagnosticCategory::AssumedDefault => "assumed_default",
        ast_merge::DiagnosticCategory::ConfigurationError => "configuration_error",
        ast_merge::DiagnosticCategory::ReplayRejected => "replay_rejected",
        ast_merge::DiagnosticCategory::KindMismatch => "kind_mismatch",
        ast_merge::DiagnosticCategory::UnsupportedVersion => "unsupported_version",
    }
}

#[test]
fn conforms_to_slice_95_yaml_feature_profile_fixture() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-95-yaml-family-feature-profile",
        "yaml-feature-profile.json",
    ]);

    let profile = yaml_feature_profile();
    assert_eq!(profile.family, fixture["feature_profile"]["family"].as_str().unwrap());
    assert_eq!(profile.supported_dialects, vec![YamlDialect::Yaml]);
    assert_eq!(
        profile.supported_policies,
        vec![ast_merge::PolicyReference {
            surface: ast_merge::PolicySurface::Array,
            name: "destination_preferred_array".to_string()
        }]
    );
}

#[test]
fn conforms_to_slice_171_yaml_backend_feature_profiles() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-171-yaml-family-backend-feature-profiles",
        "rust-yaml-backend-feature-profiles.json",
    ]);

    assert_eq!(available_yaml_backends(), vec![YamlBackend::KreuzbergLanguagePack]);
    assert!(
        registered_backends()
            .iter()
            .any(|backend| backend.id == "kreuzberg-language-pack"
                && backend.family == "tree-sitter")
    );
    let tree_sitter = yaml_backend_feature_profile(YamlBackend::KreuzbergLanguagePack);
    assert_eq!(tree_sitter.backend, fixture["tree_sitter"]["backend"]);
    assert_eq!(
        tree_sitter.backend_ref.as_ref().map(|backend| serde_json::json!({
            "id": backend.id,
            "family": backend.family,
        })),
        Some(fixture["tree_sitter"]["backend_ref"].clone())
    );
}

#[test]
fn conforms_to_slice_183_yaml_polyglot_backend_feature_profiles() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-183-yaml-family-polyglot-backend-feature-profiles",
        "rust-yaml-polyglot-backend-feature-profiles.json",
    ]);

    let tree_sitter = yaml_backend_feature_profile(YamlBackend::KreuzbergLanguagePack);
    assert_eq!(tree_sitter.backend, fixture["tree_sitter"]["backend"]);
}

#[test]
fn conforms_to_slice_172_yaml_backend_plan_context_fixture() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-172-yaml-family-backend-plan-contexts",
        "rust-yaml-plan-contexts.json",
    ]);

    let tree_sitter = yaml_plan_context_with_backend(YamlBackend::KreuzbergLanguagePack);
    assert_eq!(
        tree_sitter.family_profile.family,
        fixture["tree_sitter"]["family_profile"]["family"]
    );
    let tree_sitter_feature =
        tree_sitter.feature_profile.expect("feature profile should be present");
    assert_eq!(tree_sitter_feature.backend, fixture["tree_sitter"]["feature_profile"]["backend"]);
}

#[test]
fn conforms_to_slice_184_yaml_polyglot_backend_plan_context_fixture() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-184-yaml-family-polyglot-backend-plan-contexts",
        "rust-yaml-polyglot-plan-contexts.json",
    ]);

    let tree_sitter = yaml_plan_context_with_backend(YamlBackend::KreuzbergLanguagePack);
    assert_eq!(
        tree_sitter.family_profile.family,
        fixture["tree_sitter"]["family_profile"]["family"]
    );
    let tree_sitter_feature =
        tree_sitter.feature_profile.expect("feature profile should be present");
    assert_eq!(tree_sitter_feature.backend, fixture["tree_sitter"]["feature_profile"]["backend"]);
    assert_eq!(
        tree_sitter_feature.supports_dialects,
        fixture["tree_sitter"]["feature_profile"]["supports_dialects"]
    );
}

#[test]
fn conforms_to_slice_143_yaml_family_manifest_fixture() {
    let fixture = read_fixture(&[
        "conformance",
        "slice-143-yaml-family-manifest",
        "yaml-family-manifest.json",
    ]);
    let manifest: ConformanceManifest = serde_json::from_value(fixture).expect("valid manifest");

    assert_eq!(
        conformance_family_feature_profile_path(&manifest, "yaml"),
        Some(
            &[
                "diagnostics".to_string(),
                "slice-95-yaml-family-feature-profile".to_string(),
                "yaml-feature-profile.json".to_string()
            ][..]
        )
    );
    assert_eq!(
        conformance_fixture_path(&manifest, "yaml", "analysis"),
        Some(
            &[
                "yaml".to_string(),
                "slice-97-structure".to_string(),
                "mapping-and-sequence.json".to_string()
            ][..]
        )
    );
    assert_eq!(
        conformance_fixture_path(&manifest, "yaml", "merge"),
        Some(
            &["yaml".to_string(), "slice-99-merge".to_string(), "mapping-merge.json".to_string()][..]
        )
    );
}

#[test]
fn conforms_to_slice_173_yaml_backend_named_suite_plans_fixture() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-173-yaml-family-backend-named-suite-plans",
        "rust-yaml-backend-named-suite-plans.json",
    ]);
    let manifest = serde_json::from_value::<ConformanceManifest>(fixture["manifest"].clone())
        .expect("manifest should deserialize");
    let contexts = serde_json::from_value::<
        std::collections::HashMap<String, ast_merge::ConformanceFamilyPlanContext>,
    >(fixture["contexts"].clone())
    .expect("contexts should deserialize");
    let expected = serde_json::from_value::<Vec<ast_merge::NamedConformanceSuitePlan>>(
        fixture["expected_entries"].clone(),
    )
    .expect("expected entries should deserialize");

    assert_eq!(ast_merge::plan_named_conformance_suites(&manifest, &contexts), expected);
}

#[test]
fn conforms_to_slice_174_yaml_backend_manifest_report_fixture() {
    let fixture = read_fixture(&[
        "diagnostics",
        "slice-174-yaml-family-backend-manifest-report",
        "rust-yaml-backend-manifest-report.json",
    ]);
    let manifest = serde_json::from_value::<ConformanceManifest>(fixture["manifest"].clone())
        .expect("manifest should deserialize");
    let options = serde_json::from_value::<ast_merge::ConformanceManifestPlanningOptions>(
        fixture["options"].clone(),
    )
    .expect("options should deserialize");
    let expected = serde_json::from_value::<ast_merge::ConformanceManifestReport>(
        fixture["expected_report"].clone(),
    )
    .expect("expected report should deserialize");
    let executions = fixture["executions"].as_object().expect("executions should be an object");

    let report = ast_merge::report_conformance_manifest(&manifest, &options, |run| {
        let key = format!("{}:{}:{}", run.ref_.family, run.ref_.role, run.ref_.case);
        serde_json::from_value::<ast_merge::ConformanceCaseExecution>(
            executions.get(&key).cloned().unwrap_or_else(
                || serde_json::json!({"outcome":"failed","messages":["missing execution"]}),
            ),
        )
        .expect("execution should deserialize")
    });

    assert_eq!(report, expected);
}

#[test]
fn resolves_yaml_paths_through_the_canonical_manifest() {
    let fixture =
        read_fixture(&["conformance", "slice-24-manifest", "family-feature-profiles.json"]);
    let manifest: ConformanceManifest = serde_json::from_value(fixture).expect("valid manifest");

    assert_eq!(
        conformance_family_feature_profile_path(&manifest, "yaml"),
        Some(
            &[
                "diagnostics".to_string(),
                "slice-95-yaml-family-feature-profile".to_string(),
                "yaml-feature-profile.json".to_string()
            ][..]
        )
    );
    assert_eq!(
        conformance_fixture_path(&manifest, "yaml", "matching"),
        Some(
            &[
                "yaml".to_string(),
                "slice-98-matching".to_string(),
                "path-equality.json".to_string()
            ][..]
        )
    );
}

#[test]
fn conforms_to_slice_96_yaml_parse_fixtures() {
    let valid = read_fixture(&["yaml", "slice-96-parse", "valid-document.json"]);
    let invalid = read_fixture(&["yaml", "slice-96-parse", "invalid-document.json"]);

    for backend in [YamlBackend::KreuzbergLanguagePack] {
        let valid_result =
            parse_yaml_with_backend(valid["source"].as_str().unwrap(), YamlDialect::Yaml, backend);
        assert!(valid_result.ok);
        assert_eq!(
            valid_result.analysis.as_ref().map(|analysis| analysis.root_kind),
            Some(YamlRootKind::Mapping)
        );
        assert!(valid_result.diagnostics.is_empty());

        let invalid_result = parse_yaml_with_backend(
            invalid["source"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );
        assert!(!invalid_result.ok);
        let diagnostics = invalid_result
            .diagnostics
            .iter()
            .map(|diagnostic| {
                serde_json::json!({
                    "severity": diagnostic_severity_name(diagnostic.severity),
                    "category": diagnostic_category_name(diagnostic.category),
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(Value::Array(diagnostics), invalid["expected"]["diagnostics"]);
    }
}

#[test]
fn projects_yaml_comments_and_blank_lines_through_shared_ownership() {
    let result = parse_yaml_with_backend(
        "# package\nname: structuredmerge\n\n# status\nenabled: true\n",
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );
    let analysis = result.analysis.expect("analysis should exist");

    assert_eq!(analysis.comment_regions.len(), 2);
    assert_eq!(analysis.comment_regions[0].normalized_content(), "package");
    assert_eq!(analysis.comment_regions[1].normalized_content(), "status");
    assert_eq!(analysis.layout_gaps.len(), 1);
    assert_eq!(analysis.layout_gaps[0].lines, [""]);
    assert_eq!(analysis.comment_attachments.len(), 2);
}

#[test]
fn conforms_to_slice_97_yaml_structure_fixture() {
    let fixture = read_fixture(&["yaml", "slice-97-structure", "mapping-and-sequence.json"]);

    for backend in [YamlBackend::KreuzbergLanguagePack] {
        let result = parse_yaml_with_backend(
            fixture["source"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );

        assert!(result.ok);
        assert_eq!(
            result.analysis.as_ref().map(|analysis| analysis.root_kind),
            Some(YamlRootKind::Mapping)
        );
        let owners = result
            .analysis
            .as_ref()
            .unwrap()
            .owners
            .iter()
            .map(|owner| {
                let mut value = serde_json::json!({
                    "path": owner.path,
                    "owner_kind": match owner.owner_kind {
                        YamlOwnerKind::Mapping => "mapping",
                        YamlOwnerKind::KeyValue => "key_value",
                        YamlOwnerKind::SequenceItem => "sequence_item",
                    }
                });
                if let Some(match_key) = &owner.match_key {
                    value["match_key"] = serde_json::json!(match_key);
                }
                value
            })
            .collect::<Vec<_>>();
        assert_eq!(Value::Array(owners), fixture["expected"]["owners"]);
    }
}

#[test]
fn conforms_to_slice_98_yaml_matching_fixture() {
    let fixture = read_fixture(&["yaml", "slice-98-matching", "path-equality.json"]);

    for backend in [YamlBackend::KreuzbergLanguagePack] {
        let template = parse_yaml_with_backend(
            fixture["template"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );
        let destination = parse_yaml_with_backend(
            fixture["destination"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );
        let result = match_yaml_owners(
            template.analysis.as_ref().unwrap(),
            destination.analysis.as_ref().unwrap(),
        );

        let matched = result
            .matched
            .iter()
            .map(|entry| serde_json::json!([entry.template_path, entry.destination_path]))
            .collect::<Vec<_>>();
        assert_eq!(Value::Array(matched), fixture["expected"]["matched"]);
        assert_eq!(
            result.unmatched_template,
            fixture["expected"]["unmatched_template"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            result.unmatched_destination,
            fixture["expected"]["unmatched_destination"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn conforms_to_slice_99_yaml_merge_fixtures() {
    let merge_fixture = read_fixture(&["yaml", "slice-99-merge", "mapping-merge.json"]);
    let invalid_template = read_fixture(&["yaml", "slice-99-merge", "invalid-template.json"]);
    let invalid_destination = read_fixture(&["yaml", "slice-99-merge", "invalid-destination.json"]);

    for backend in [YamlBackend::KreuzbergLanguagePack] {
        let merge_result = merge_yaml_with_backend(
            merge_fixture["template"].as_str().unwrap(),
            merge_fixture["destination"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );
        assert!(merge_result.ok);
        assert_eq!(
            merge_result.output,
            merge_fixture["expected"]["output"].as_str().map(str::to_string)
        );

        let invalid_template_result = merge_yaml_with_backend(
            invalid_template["template"].as_str().unwrap(),
            invalid_template["destination"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );
        assert!(!invalid_template_result.ok);
        let invalid_template_diagnostics = invalid_template_result
            .diagnostics
            .iter()
            .map(|diagnostic| {
                serde_json::json!({
                    "severity": diagnostic_severity_name(diagnostic.severity),
                    "category": diagnostic_category_name(diagnostic.category),
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(
            Value::Array(invalid_template_diagnostics),
            invalid_template["expected"]["diagnostics"]
        );

        let invalid_destination_result = merge_yaml_with_backend(
            invalid_destination["template"].as_str().unwrap(),
            invalid_destination["destination"].as_str().unwrap(),
            YamlDialect::Yaml,
            backend,
        );
        assert!(!invalid_destination_result.ok);
        let invalid_destination_diagnostics = invalid_destination_result
            .diagnostics
            .iter()
            .map(|diagnostic| {
                serde_json::json!({
                    "severity": diagnostic_severity_name(diagnostic.severity),
                    "category": diagnostic_category_name(diagnostic.category),
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(
            Value::Array(invalid_destination_diagnostics),
            invalid_destination["expected"]["diagnostics"]
        );
    }
}

#[test]
fn preserves_mapping_order_and_safe_plain_string_types() {
    let result = merge_yaml_with_backend(
        "label: \"true\"\nphrase: Structured Merge\n",
        "enabled: true\n",
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );

    assert!(result.ok);
    assert_eq!(
        result.output.as_deref(),
        Some("label: \"true\"\nphrase: Structured Merge\nenabled: true\n")
    );
}

#[test]
fn conforms_to_the_ruby_gm_advanced_leaf_merge_fixture() {
    let fixture =
        read_fixture(&["yaml", "slice-720-advanced-leaf-merge", "nested-mapping-leaf-merge.json"]);
    let result = merge_yaml_with_backend(
        fixture["template"].as_str().unwrap(),
        fixture["destination"].as_str().unwrap(),
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn fails_closed_for_the_unsupported_multi_document_anchor_fixture() {
    let fixture = read_fixture(&[
        "yaml",
        "slice-721-formatting-preservation",
        "comments-anchors-documents-sequences.json",
    ]);
    let result = merge_yaml_with_backend(
        fixture["template"].as_str().unwrap(),
        fixture["destination"].as_str().unwrap(),
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );

    assert!(!result.ok);
    assert!(result.output.is_none());
    assert!(!result.diagnostics.is_empty());
}

#[test]
fn uses_kreuzberg_backend_by_default() {
    let valid = read_fixture(&["yaml", "slice-96-parse", "valid-document.json"]);
    let result = parse_yaml(valid["source"].as_str().unwrap(), YamlDialect::Yaml);
    assert!(result.ok);
    assert_eq!(
        result.analysis.as_ref().map(|analysis| analysis.root_kind),
        Some(YamlRootKind::Mapping)
    );
}

#[test]
fn comment_after_sequence_is_not_duplicated_and_quoted_keys_match_bare_keys() {
    let template = "# the jobs\njobs: 1\n";
    let destination = "on:\n  - push\n# the jobs\njobs: 1\n";
    let first = merge_yaml_with_backend(
        template,
        destination,
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );
    assert!(first.ok, "{:?}", first.diagnostics);
    let out1 = first.output.unwrap();
    assert_eq!(out1.matches("# the jobs").count(), 1, "{out1}");

    let second = merge_yaml_with_backend(
        template,
        &out1,
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );
    assert!(second.ok, "{:?}", second.diagnostics);
    let out2 = second.output.unwrap();
    assert_eq!(out2.matches("# the jobs").count(), 1, "{out2}");

    let quoted = merge_yaml_with_backend(
        "a: 1\n",
        "\"a\": 2\n",
        YamlDialect::Yaml,
        YamlBackend::KreuzbergLanguagePack,
    );
    assert!(quoted.ok, "{:?}", quoted.diagnostics);
    assert_eq!(quoted.output.as_deref(), Some("\"a\": 2\n"));
}
