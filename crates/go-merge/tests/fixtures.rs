use std::{fs, path::PathBuf};

use go_merge::{
    GoBackend, GoDialect, go_backend_feature_profile, go_backends, go_feature_profile,
    go_plan_context, match_go_owners, merge_go, merge_go_three_way, parse_go,
};
use serde_json::Value;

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

#[test]
fn merges_independent_function_edits_with_exact_source_preservation() {
    let base = "package main\n\nfunc left() int { return 1 }\n\nfunc right() int { return 1 }\n";
    let ours = "package main\n\nfunc left() int { return 2 }\n\nfunc right() int { return 1 }\n";
    let theirs = "package main\n\nfunc left() int { return 1 }\n\nfunc right() int { return 2 }\n";

    let result = merge_go_three_way(base, ours, theirs, GoDialect::Go);

    assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Clean);
    assert_eq!(
        result.output.as_deref(),
        Some("package main\n\nfunc left() int { return 2 }\n\nfunc right() int { return 2 }\n")
    );
}

#[test]
fn consumes_shared_comment_ownership_fixture() {
    let fixture = read_fixture(&["polyglot", "typed-core", "go_merge3_comment_ownership.json"]);
    let input = &fixture["input"];
    let result = merge_go_three_way(
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
        GoDialect::Go,
    );
    assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Clean);
    assert_eq!(result.output.as_deref(), fixture["assertions"][1]["value"].as_str());
}

#[test]
fn consumes_shared_conflict_fixture_and_records_diagnostic_category() {
    let fixture = read_fixture(&["polyglot", "typed-core", "go_merge3_conflict.json"]);
    let input = &fixture["input"];
    let result = merge_go_three_way(
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
        GoDialect::Go,
    );

    assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Conflict);
    assert_eq!(result.output, None);
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.diagnostics[0].category, ast_merge::DiagnosticCategory::MergeConflict);
}

#[test]
fn an_input_the_parser_rejects_is_merged_as_text() {
    let fixture = read_fixture(&["go", "slice-114-native", "merge3-one-sided-parser-failure.json"]);
    for case in fixture["cases"].as_array().unwrap() {
        let source = |key: &str| case[key].as_str().unwrap();
        let (base, ours, theirs) =
            (source("base_source"), source("ours_source"), source("theirs_source"));
        let result = merge_go_three_way(base, ours, theirs, GoDialect::Go);
        let name = source("name");
        let expected = &case["expected_merge"];
        let warning = &result.diagnostics[0];
        assert_eq!(warning.severity, ast_merge::DiagnosticSeverity::Warning, "{name}");
        assert_eq!(warning.category, ast_merge::DiagnosticCategory::ParseError, "{name}");
        assert!(
            warning
                .message
                .starts_with(&format!("{} parse error, merged as text", source("failed_role"))),
            "{name}: {}",
            warning.message
        );
        if expected["ok"] == true {
            assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Clean, "{name}");
            assert_eq!(result.output.as_deref(), expected["output"].as_str(), "{name}");
            continue;
        }
        assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Conflict, "{name}");
        assert_eq!(result.output, None, "{name}");
        assert_eq!(
            result.conflicts.len() as u64,
            expected["conflicts"].as_u64().unwrap(),
            "{name}"
        );
        let sources = ast_merge::recursive_merge::MergeSources { base, ours, theirs };
        let review = ast_merge::recursive_merge::merge_with_floor(
            sources,
            None,
            ast_merge::recursive_merge::MergeMode::three_way(),
            &|_| true,
        )
        .outcome
        .render_review(&sources)
        .0;
        assert_eq!(Some(review.as_str()), expected["conflicted_output"].as_str(), "{name}");
    }
}

#[test]
fn an_added_function_merges_with_an_edit_to_another() {
    let base = "package main\n\nfunc left() int { return 1 }\n\nfunc right() int { return 1 }\n";
    let ours = "package main\n\nfunc left() int { return 2 }\n\nfunc right() int { return 1 }\n";
    let theirs = "package main\n\nfunc left() int { return 1 }\n\nfunc right() int { return 1 }\n\nfunc added() int { return 3 }\n";

    let result = merge_go_three_way(base, ours, theirs, GoDialect::Go);

    assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Clean);
    assert_eq!(
        result.output.as_deref(),
        Some(
            "package main\n\nfunc left() int { return 2 }\n\nfunc right() int { return 1 }\n\nfunc added() int { return 3 }\n"
        )
    );
}

#[test]
fn preserves_the_package_clause_in_two_way_merges() {
    let template = "package main\n\nfunc incoming() int { return 2 }\n";
    let destination = "package main\n\nfunc existing() int { return 1 }\n";

    let result = merge_go(template, destination, GoDialect::Go);

    assert!(result.ok);
    assert_eq!(
        result.output.as_deref(),
        Some(
            "package main\n\nfunc incoming() int { return 2 }\n\nfunc existing() int { return 1 }\n"
        )
    );
}

#[test]
fn conflicts_are_scoped_to_their_lines() {
    let base = "package main\n\nfunc value() int { return 1 }\n";
    let ours = "package main\n\nfunc value() int { return 2 }\n";
    let theirs = "package main\n\nfunc value() int { return 3 }\n";
    let conflict = merge_go_three_way(base, ours, theirs, GoDialect::Go);
    assert_eq!(conflict.outcome, ast_merge::ThreeWayMergeOutcome::Conflict);
    assert_eq!(conflict.conflicts[0].path, "/function:value");
    assert_eq!(conflict.conflicts[0].category, "edit_edit");
    assert_eq!(conflict.conflicts[0].fallback_scope, "lines");
    let [base_side, ours_side, theirs_side] = conflict.conflicts[0].alternatives.as_slice() else {
        panic!("{:?}", conflict.conflicts)
    };
    for (side, text) in [(base_side, base), (ours_side, ours), (theirs_side, theirs)] {
        let region = &side.regions[0];
        assert_eq!(
            &text[region.start_byte..region.end_byte],
            text.lines().nth(2).unwrap().to_owned() + "\n"
        );
        assert_eq!((region.start_line, region.end_line), (3, 3));
    }

    // A package rename on one side and an edit on the other are two changes
    // to two children.
    let renamed = merge_go_three_way(
        base,
        ours,
        "package changed\n\nfunc value() int { return 1 }\n",
        GoDialect::Go,
    );
    assert_eq!(renamed.outcome, ast_merge::ThreeWayMergeOutcome::Clean);
    assert_eq!(
        renamed.output.as_deref(),
        Some("package changed\n\nfunc value() int { return 2 }\n")
    );
}

fn read_fixture(parts: &[&str]) -> Value {
    let source = fs::read_to_string(fixture_path(parts)).expect("fixture should be readable");
    serde_json::from_str(&source).expect("fixture should be valid json")
}

fn diagnostic_shape(diagnostics: &[ast_merge::Diagnostic]) -> Value {
    Value::Array(
        diagnostics
            .iter()
            .map(|diagnostic| {
                serde_json::json!({
                    "severity": match diagnostic.severity {
                        ast_merge::DiagnosticSeverity::Info => "info",
                        ast_merge::DiagnosticSeverity::Warning => "warning",
                        ast_merge::DiagnosticSeverity::Error => "error",
                    },
                    "category": match diagnostic.category {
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
                })
            })
            .collect(),
    )
}

fn assert_structured_import_failure(diagnostics: &[ast_merge::Diagnostic]) {
    assert_eq!(
        diagnostics.first().map(|diagnostic| diagnostic.category),
        Some(ast_merge::DiagnosticCategory::UnsupportedFeature)
    );
    assert!(
        diagnostics.first().is_some_and(|diagnostic| diagnostic
            .message
            .contains("structured import module fields"))
    );
}

#[test]
fn conforms_to_go_fixtures() {
    let profile_fixture = read_fixture(&[
        "diagnostics",
        "slice-109-go-family-feature-profile",
        "go-feature-profile.json",
    ]);
    let profile = go_feature_profile();
    assert_eq!(profile.family, profile_fixture["feature_profile"]["family"].as_str().unwrap());

    let analysis_fixture = read_fixture(&["go", "slice-110-analysis", "module-owners.json"]);
    let analysis = parse_go(analysis_fixture["source"].as_str().unwrap(), GoDialect::Go);
    if analysis.ok {
        let owners = analysis
            .analysis
            .as_ref()
            .unwrap()
            .owners
            .iter()
            .map(|owner| {
                serde_json::json!({
                    "path": owner.path,
                    "owner_kind": match owner.owner_kind {
                        go_merge::GoOwnerKind::Import => "import",
                        go_merge::GoOwnerKind::Declaration => "declaration",
                    },
                    "match_key": owner.match_key,
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(Value::Array(owners), analysis_fixture["expected"]["owners"]);
    } else {
        assert_structured_import_failure(&analysis.diagnostics);
    }

    let matching_fixture = read_fixture(&["go", "slice-111-matching", "path-equality.json"]);
    let template = parse_go(matching_fixture["template"].as_str().unwrap(), GoDialect::Go);
    let destination = parse_go(matching_fixture["destination"].as_str().unwrap(), GoDialect::Go);
    if template.ok && destination.ok {
        let matched = match_go_owners(
            template.analysis.as_ref().unwrap(),
            destination.analysis.as_ref().unwrap(),
        );
        assert_eq!(
            Value::Array(
                matched
                    .matched
                    .iter()
                    .map(|entry| serde_json::json!([entry.template_path, entry.destination_path]))
                    .collect()
            ),
            matching_fixture["expected"]["matched"]
        );
    } else {
        assert_structured_import_failure(if template.ok {
            &destination.diagnostics
        } else {
            &template.diagnostics
        });
    }

    let merge_fixture = read_fixture(&["go", "slice-112-merge", "module-merge.json"]);
    let merge_result = merge_go(
        merge_fixture["template"].as_str().unwrap(),
        merge_fixture["destination"].as_str().unwrap(),
        GoDialect::Go,
    );
    if merge_result.ok {
        assert_eq!(
            merge_result.output,
            merge_fixture["expected"]["output"].as_str().map(str::to_string)
        );
    } else {
        assert_structured_import_failure(&merge_result.diagnostics);
    }

    let invalid_template = read_fixture(&["go", "slice-112-merge", "invalid-template.json"]);
    let invalid_template_result = merge_go(
        invalid_template["template"].as_str().unwrap(),
        invalid_template["destination"].as_str().unwrap(),
        GoDialect::Go,
    );
    assert!(!invalid_template_result.ok);
    assert_eq!(
        diagnostic_shape(&invalid_template_result.diagnostics),
        invalid_template["expected"]["diagnostics"]
    );

    let invalid_destination = read_fixture(&["go", "slice-112-merge", "invalid-destination.json"]);
    let invalid_destination_result = merge_go(
        invalid_destination["template"].as_str().unwrap(),
        invalid_destination["destination"].as_str().unwrap(),
        GoDialect::Go,
    );
    assert!(!invalid_destination_result.ok);
    assert_eq!(
        diagnostic_shape(&invalid_destination_result.diagnostics),
        invalid_destination["expected"]["diagnostics"]
    );

    let backends_fixture =
        read_fixture(&["diagnostics", "slice-113-go-family-backends", "go-backends.json"]);
    assert_eq!(go_backends(), vec![GoBackend::TreeSitter]);
    assert_eq!(
        Value::Array(vec![Value::String("kreuzberg-language-pack".to_string())]),
        backends_fixture["backends"]
    );

    let backend_fixture = read_fixture(&[
        "diagnostics",
        "slice-122-source-family-backend-feature-profiles",
        "go-backend-feature-profiles.json",
    ]);
    let backend_profile = go_backend_feature_profile(GoBackend::TreeSitter);
    let backend_ref = backend_profile
        .backend_ref
        .as_ref()
        .map(|reference| {
            serde_json::json!({
                "id": reference.id,
                "family": reference.family,
            })
        })
        .unwrap_or(Value::Null);
    assert_eq!(
        serde_json::json!({
            "backend": backend_profile.backend,
            "supports_dialects": backend_profile.supports_dialects,
            "supported_policies": backend_profile.supported_policies,
            "backend_ref": backend_ref,
        }),
        backend_fixture["tree_sitter"]
    );

    let plan_fixture = read_fixture(&[
        "diagnostics",
        "slice-123-source-family-plan-contexts",
        "go-plan-contexts.json",
    ]);
    assert_eq!(
        serde_json::to_value(go_plan_context(GoBackend::TreeSitter))
            .expect("go plan context should serialize"),
        plan_fixture["tree_sitter"]
    );

    let source_manifest_fixture = read_fixture(&[
        "conformance",
        "slice-124-source-family-manifest",
        "source-family-manifest.json",
    ]);
    let source_manifest =
        serde_json::from_value::<ast_merge::ConformanceManifest>(source_manifest_fixture)
            .expect("source manifest should deserialize");
    assert_eq!(
        ast_merge::conformance_family_feature_profile_path(&source_manifest, "go"),
        Some(vec![
            "diagnostics".to_string(),
            "slice-109-go-family-feature-profile".to_string(),
            "go-feature-profile.json".to_string(),
        ])
        .as_deref()
    );
    assert_eq!(
        ast_merge::conformance_fixture_path(&source_manifest, "go", "analysis"),
        Some(vec![
            "go".to_string(),
            "slice-110-analysis".to_string(),
            "module-owners.json".to_string(),
        ])
        .as_deref()
    );
    assert_eq!(
        ast_merge::conformance_fixture_path(&source_manifest, "go", "matching"),
        Some(vec![
            "go".to_string(),
            "slice-111-matching".to_string(),
            "path-equality.json".to_string(),
        ])
        .as_deref()
    );
    assert_eq!(
        ast_merge::conformance_fixture_path(&source_manifest, "go", "merge"),
        Some(vec![
            "go".to_string(),
            "slice-112-merge".to_string(),
            "module-merge.json".to_string(),
        ])
        .as_deref()
    );

    let canonical_manifest_fixture =
        read_fixture(&["conformance", "slice-24-manifest", "family-feature-profiles.json"]);
    let canonical_manifest =
        serde_json::from_value::<ast_merge::ConformanceManifest>(canonical_manifest_fixture)
            .expect("canonical manifest should deserialize");
    assert_eq!(
        ast_merge::conformance_family_feature_profile_path(&canonical_manifest, "go"),
        Some(vec![
            "diagnostics".to_string(),
            "slice-109-go-family-feature-profile".to_string(),
            "go-feature-profile.json".to_string(),
        ])
        .as_deref()
    );
    assert_eq!(
        ast_merge::conformance_fixture_path(&canonical_manifest, "go", "analysis"),
        Some(vec![
            "go".to_string(),
            "slice-110-analysis".to_string(),
            "module-owners.json".to_string(),
        ])
        .as_deref()
    );
    assert_eq!(
        ast_merge::conformance_fixture_path(&canonical_manifest, "go", "matching"),
        Some(vec![
            "go".to_string(),
            "slice-111-matching".to_string(),
            "path-equality.json".to_string(),
        ])
        .as_deref()
    );
    assert_eq!(
        ast_merge::conformance_fixture_path(&canonical_manifest, "go", "merge"),
        Some(vec![
            "go".to_string(),
            "slice-112-merge".to_string(),
            "module-merge.json".to_string(),
        ])
        .as_deref()
    );
}
