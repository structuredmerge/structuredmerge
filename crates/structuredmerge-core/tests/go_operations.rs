use serde_json::json;
use std::sync::{Arc, atomic::AtomicBool};
use structuredmerge_core::*;
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*};

fn request(operation: &str, texts: &[&str]) -> OperationRequest {
    let roles = match operation {
        "analyze" => vec!["source"],
        "diff2" => vec!["before", "after"],
        "merge2" => vec!["incoming", "current"],
        _ => vec!["base", "ours", "theirs"],
    };
    let sources: serde_json::Map<_, _> = roles
        .into_iter()
        .zip(texts)
        .map(|(role, text)| {
            let source = source_input(
                role.into(),
                serde_json::from_value(json!(role)).unwrap(),
                SourceEncoding::Utf8,
                text.as_bytes().to_vec(),
            )
            .unwrap();
            (
                role.into(),
                json!({"source_id":role,"role":role,"content":text,"encoding":"utf-8",
            "byte_length":source.descriptor.byte_length,"sha256":source.descriptor.sha256}),
            )
        })
        .collect();
    serde_json::from_value(json!({"schema":OPERATION_SCHEMA,"request_id":"go-common",
        "operation":operation,"sources":sources,"extensions":[],"metadata":{},
        "provider_selection":{"provider_id":"kernel.go","family":"go","dialect":"go","profile_id":"kernel.go.owners.v1","required_capabilities":[operation]},
        "parser_selection":{"backend":"go.common","preference":[],"required_capabilities":[]},
        "policy": match operation { "analyze" => json!({}), "diff2" => json!({"comparison_profile":"exact-source-owners","equivalence":["exact-source"]}),
            "merge2" => json!({"directional_merge":"template-into-current","render_policy":"source-preserving"}), _ => json!({"render_policy":"source-preserving"}) }
    })).unwrap()
}

fn setup() -> (ParserRegistrySnapshot, ExecutionContext) {
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(LanguagePackProvider::new("go.common".into(), "go".into()).unwrap()))
        .unwrap();
    (
        registry.snapshot().unwrap(),
        ExecutionContext {
            cancelled: Arc::new(AtomicBool::new(false)),
            deadline: None,
            max_batch_items: 3,
            max_input_bytes: 100000,
            max_nodes: 10000,
            max_diagnostics: 100,
        },
    )
}

fn run(input: OperationRequest) -> (OperationResult, ValidatedOperationRequest) {
    let (snapshot, context) = setup();
    let input = input.validate(100000, |_, _| panic!()).unwrap();
    let result = native_operation::execute_native_operation(&input, &snapshot, &context).unwrap();
    if result.conflicts.is_empty() {
        result.validate_against(&input).unwrap();
    }
    (result, input)
}

const BASE: &str = "package main\n// é\nfunc f() { println(1) }\nfunc g() { println(1) }\n";
const OURS: &str = "package main\n// é\nfunc f() { println(2) }\nfunc g() { println(1) }\n";
const THEIRS: &str = "package main\n// é\nfunc f() { println(1) }\nfunc g() { println(2) }\n";

#[test]
fn exported_go_operations_honor_selection_and_cancellation() {
    register_language_pack_parser("go.facade".into(), "go".into()).unwrap();
    let limits = ParseLimits {
        max_batch_items: 3,
        max_input_bytes: 100000,
        max_nodes: 10000,
        max_diagnostics: 100,
        timeout_millis: None,
    };
    let control = create_operation_control();
    control.cancel();
    for operation in ["analyze", "diff2", "merge2", "merge3"] {
        let mut input = request(operation, &[BASE; 3]);
        input.parser_selection.backend = Some("go.facade".into());
        assert_eq!(
            execute_operation_controlled(input.clone(), limits.clone(), &control).unwrap_err().code,
            "execution.cancelled"
        );
        assert!(execute_operation(input.clone(), limits.clone()).unwrap().ok);
        input.parser_selection.backend = Some("go.missing".into());
        assert!(!execute_operation(input, limits.clone()).unwrap().ok);
    }
    unregister_parser_provider("go.facade".into()).unwrap();
}

#[test]
fn common_analysis_retains_native_references_and_revalidates_owner_claims() {
    let (result, input) = run(request("analyze", &[BASE]));
    assert!(result.ok, "{:?}", result.diagnostics);
    let facts = &result.analysis.as_ref().unwrap().extra;
    let owners = facts["owners"].as_array().unwrap();
    let functions: Vec<_> = owners
        .iter()
        .filter(|owner| owner["id"].as_str().is_some_and(|id| id.starts_with("/function:")))
        .collect();
    assert_eq!(
        functions.iter().map(|owner| owner["id"].as_str().unwrap()).collect::<Vec<_>>(),
        ["/function:f", "/function:g"]
    );
    let function_index = owners.iter().position(|owner| owner["id"] == "/function:f").unwrap();
    assert!(!owners[function_index]["node_ids"].as_array().unwrap().is_empty());
    let mut wrong = result.clone();
    wrong.analysis.as_mut().unwrap().extra.get_mut("owners").unwrap()[function_index]["node_id"] =
        json!("invented");
    assert!(wrong.validate_against(&input).is_err());
    let mut future = result;
    future.analysis.as_mut().unwrap().extra.insert("future_passive".into(), json!(true));
    future.validate_against(&input).unwrap();
}

#[test]
fn diff_reports_owner_and_whole_document_changes() {
    let (result, _) = run(request("diff2", &[BASE, OURS]));
    assert!(result.ok);
    assert!(result.changes.iter().any(|change| change.path.as_deref() == Some("/function:f")));
    assert_eq!(result.changes.len(), 2);
    for changed in
        [BASE.replace("// é", "// documentation"), BASE.replace("package main", "package other")]
    {
        let (result, _) = run(request("diff2", &[BASE, &changed]));
        assert!(result.ok);
        let owner_changes = result
            .changes
            .iter()
            .filter(|change| change.subject_ref.as_deref() != Some("document"))
            .count();
        let expected_owner_changes = 1 + usize::from(changed.contains("package other"));
        assert_eq!(owner_changes, expected_owner_changes);
        assert_eq!(result.changes.len(), owner_changes + 1);
        assert_eq!(
            result
                .changes
                .iter()
                .filter(|change| change.subject_ref.as_deref() == Some("document"))
                .count(),
            1
        );
    }
}

#[test]
fn merge3_verifies_every_clean_output_and_agrees_with_the_text_entry_point() {
    for texts in [[BASE, OURS, THEIRS], [BASE; 3], [BASE, BASE, OURS]] {
        let expected =
            go_merge::merge_go_three_way(texts[0], texts[1], texts[2], go_merge::GoDialect::Go);
        let (result, _) = run(request("merge3", &texts));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output, expected.output);
        assert_eq!(result.verification.output_reparsed, Some(true));
        assert_eq!(result.verification.base_participated, Some(true));
        assert!(!result.verification.retained_source_regions.unwrap().is_empty());
    }
    let other = BASE.replace("println(1)", "println(3)");
    let (result, _) = run(request("merge3", &[BASE, OURS, &other]));
    assert!(!result.ok);
    assert!(!result.conflicts.is_empty());
    assert!(result.output.is_none());
}

#[test]
fn a_conflict_is_scoped_to_its_line_and_the_rest_of_the_file_is_merged() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/go_merge3_conflict.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let base = input["base"].as_str().unwrap();
    let ours = input["ours"].as_str().unwrap();
    let theirs = input["theirs"].as_str().unwrap();
    let (result, _) = run(request("merge3", &[base, ours, theirs]));

    assert!(!result.ok);
    assert_eq!(result.output, None);
    assert_eq!(
        result.conflicted_output.as_deref(),
        fixture["expected_conflicted_output"]["rust_host"].as_str()
    );
    assert_eq!(result.render_report["strategy"], "scoped-conflict-review");
    assert_eq!(result.render_report["artifact_kind"], "unresolved-conflict-review");
    assert_eq!(result.render_report["outside_conflicts"], "merged");
    let [ConflictRecord::Canonical(conflict)] = result.conflicts.as_slice() else {
        panic!("{:?}", result.conflicts)
    };
    assert_eq!(conflict.code, "merge.edit_edit");
    assert_eq!(conflict.subject.structural_path.as_deref(), Some("/function:f"));
    assert_eq!(conflict.subject.whole_document, Some(false));
    assert_eq!(conflict.classification.extra["level"], "lines");
    assert_eq!(conflict.classification.extra["kind"], "edit_edit");
    assert_eq!(conflict.localization.status, LocalizationStatus::Exact);
    for (alternative, text) in conflict.alternatives.iter().zip([base, ours, theirs]) {
        let [region] = alternative.regions.as_slice() else { panic!("{alternative:?}") };
        let held = &text[region.range.start_byte..region.range.end_byte];
        assert!(held.starts_with("func f() { println("), "{held:?}");
        assert!(held.ends_with('\n') && held.lines().count() == 1, "{held:?}");
    }
    let block = &conflict.localization.extra["review_range"];
    let review = result.conflicted_output.as_deref().unwrap();
    let shown = &review[block["start_byte"].as_u64().unwrap() as usize
        ..block["end_byte"].as_u64().unwrap() as usize];
    assert!(shown.starts_with("<<<<<<< ours\n") && shown.ends_with(">>>>>>> theirs\n"));
    assert!(result.verification.extra["floor"].is_null());
}

#[test]
fn changes_inside_one_function_merge_and_every_decision_is_reported() {
    let body = |x: u8, y: u8| {
        format!(
            "package main\n\nfunc a() {{\n\tx := {x}\n\tprintln(x)\n\ty := {y}\n\tprintln(y)\n}}\n"
        )
    };
    let (result, request) = run(request("merge3", &[&body(1, 1), &body(2, 1), &body(1, 2)]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(body(2, 2).as_str()));
    assert_eq!(result.render_report["strategy"], "source-plan");
    let decisions = result.verification.extra["merge_decisions"].as_array().unwrap();
    for (child, rule) in [("x := 1", "changed_in_ours"), ("y := 1", "changed_in_theirs")] {
        assert!(
            decisions.iter().any(|decision| decision["path"] == "/function:a"
                && decision["child"] == child
                && decision["rule"] == rule),
            "{decisions:?}"
        );
    }
    result.validate_against(&request).unwrap();
}

#[test]
fn a_deletion_merges_with_an_edit_elsewhere() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/go_merge3_membership_edit_conflict.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let base = input["base"].as_str().unwrap();
    let ours = input["ours"].as_str().unwrap();
    let theirs = input["theirs"].as_str().unwrap();
    let (result, request) = run(request("merge3", &[base, ours, theirs]));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["rust_host_expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    assert!(!result.verification.retained_source_regions.as_ref().unwrap().is_empty());
    result.validate_against(&request).unwrap();
}

#[test]
fn an_addition_merges_with_an_edit_elsewhere() {
    for texts in [
        [BASE.to_string(), OURS.to_string(), format!("{BASE}func added() {{}}\n")],
        [BASE.to_string(), format!("{OURS}func added() {{}}\n"), BASE.to_string()],
    ] {
        let expected =
            go_merge::merge_go_three_way(&texts[0], &texts[1], &texts[2], go_merge::GoDialect::Go);
        let (result, _) = run(request("merge3", &[&texts[0], &texts[1], &texts[2]]));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output, expected.output);
        assert!(result.conflicts.is_empty());
    }
}

#[test]
fn unsupported_operations_syntax_selection_and_cancellation_remain_fail_closed() {
    let (missing_package, _) = run(request("analyze", &["func f() {}\n"]));
    assert!(!missing_package.ok);
    let (missing_package_merge, _) = run(request("merge3", &["func f() {}\n"; 3]));
    assert!(!missing_package_merge.ok);
    assert!(missing_package_merge.output.is_none());

    let (result, _) = run(request("analyze", &["package main\nvar x=1\n"]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert!(
        result.analysis.unwrap().extra["owners"]
            .as_array()
            .unwrap()
            .iter()
            .any(|owner| owner["id"] == "/var:x")
    );
    let mut input = request("analyze", &[BASE]);
    input.provider_selection.dialect = Some("bash".into());
    assert!(!run(input).0.ok);
    let mut input = request("merge3", &[BASE; 3]);
    let OperationPolicy::Merge3(policy) = &mut input.operation else { panic!() };
    policy.conflict_marker_size = Some(0);
    assert!(!run(input).0.ok);
    let (snapshot, context) = setup();
    context.cancelled.store(true, std::sync::atomic::Ordering::SeqCst);
    let input = request("analyze", &[BASE]).validate(100000, |_, _| panic!()).unwrap();
    let result = native_operation::execute_native_operation(&input, &snapshot, &context).unwrap();
    assert!(!result.ok);
    assert!(result.analysis.is_none());
}

#[test]
fn go_merge3_exact_revision_ignores_rejected_unselected_base() {
    let malformed_base = "package main\nfunc f() {\n";
    let valid_tips = "package main\nfunc f() {}\n";
    let (result, _) = run(request("merge3", &[malformed_base, valid_tips, valid_tips]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(valid_tips));
    assert_eq!(result.verification.base_participated, Some(true));
    assert_eq!(result.verification.output_reparsed, Some(true));
    assert_eq!(result.diagnostics.len(), 1);
    let DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0] else { panic!() };
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Warning);
    assert_eq!(diagnostic.category, PortableCategory::ParseError);
    assert!(!diagnostic.blocking);
    assert_eq!(diagnostic.source_refs[0].role, SourceRole::Base);
}

#[test]
fn an_input_the_parser_rejects_is_merged_as_text() {
    let base = "package main\n\nfunc a() int { return 1 }\n\nfunc keep() {}\n\nfunc b() int { return 1 }\n";
    let broken = base.replace("func a() int", "func a( int");
    let edited = base.replace("func b() int { return 1 }", "func b() int { return 2 }");
    let merged = broken.replace("func b() int { return 1 }", "func b() int { return 2 }");

    // run() also holds the clean result to the result contract.
    let (result, _) = run(request("merge3", &[base, &broken, &edited]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(merged.as_str()));
    assert_eq!(result.verification.output_reparsed, Some(false));
    assert_eq!(result.verification.structural_equivalence, None);
    assert_eq!(result.verification.extra["floor"], "input_has_no_structure");
    assert_eq!(result.render_report["strategy"], "text-source-plan");
    assert!(!result.extra.contains_key("output_parse"));
    assert_eq!(result.diagnostics.len(), 1);
    let DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0] else { panic!() };
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Warning);
    assert_eq!(diagnostic.category, PortableCategory::ParseError);
    assert_eq!(diagnostic.code, "parse.rejected_merged_as_text");
    assert!(!diagnostic.blocking);
    assert_eq!(diagnostic.source_refs[0].role, SourceRole::Ours);

    // Both sides changing the same word of a line is a conflict, shown in
    // place.
    let other = base.replace("func a() int { return 1 }", "func a2() int { return 1 }");
    let (result, _) = run(request("merge3", &[base, &broken, &other]));
    assert!(!result.ok);
    assert_eq!(result.output, None);
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(
        result.conflicted_output.as_deref(),
        Some(
            "package main\n\n<<<<<<< ours\nfunc a( int { return 1 }\n||||||| base\nfunc a() int { return 1 }\n=======\nfunc a2() int { return 1 }\n>>>>>>> theirs\n\nfunc keep() {}\n\nfunc b() int { return 1 }\n"
        )
    );
    assert_eq!(result.render_report["strategy"], "scoped-conflict-review");
    let DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0] else { panic!() };
    assert_eq!(diagnostic.code, "parse.rejected_merged_as_text");
    assert!(!diagnostic.blocking);
}

#[test]
fn a_text_merge_result_cannot_claim_a_parsed_output() {
    let base = "package main\n\nfunc a() int { return 1 }\n\nfunc keep() {}\n\nfunc b() int { return 1 }\n";
    let broken = base.replace("func a() int", "func a( int");
    let edited = base.replace("func b() int { return 1 }", "func b() int { return 2 }");
    let (result, input) = run(request("merge3", &[base, &broken, &edited]));

    let mut claimed = result.clone();
    claimed.verification.output_reparsed = Some(true);
    assert!(claimed.validate_against(&input).is_err());

    // Nor can a merge whose inputs all parsed call itself a text merge.
    let (mut parsed, input) = run(request("merge3", &[BASE, OURS, THEIRS]));
    parsed.render_report.insert("strategy".into(), json!("text-source-plan"));
    parsed.verification.output_reparsed = Some(false);
    parsed.verification.structural_equivalence = None;
    assert!(parsed.validate_against(&input).is_err());
}

#[test]
fn directional_go_retains_current_bytes_and_native_function_comments() {
    for (incoming, current, expected) in [
        (
            "package main\nfunc f() { println(1) }\nfunc g() {}\n",
            "package main\nfunc f() { println(9) }\n",
            "package main\nfunc f() { println(9) }\nfunc g() {}\n",
        ),
        (
            "package main\n\n// é new\nfunc added() {}\nfunc f() {}\n",
            "// current module\npackage main\n\n// current f\nfunc f() { println(9) }\n// footer\n",
            "// current module\npackage main\n\n// é new\nfunc added() {}\n\n// current f\nfunc f() { println(9) }\n// footer\n",
        ),
        (
            "package main\n\n// first\nfunc f() {}\n",
            "package main\n// footer\n",
            "package main\n\n// first\nfunc f() {}\n// footer\n",
        ),
        ("package main\n", "package main\nfunc f() {}", "package main\nfunc f() {}"),
        (
            "package other\nfunc f() { println(1) }\n",
            "package main\nfunc f() {}",
            "package main\nfunc f() {}",
        ),
        (
            "package main\nimport \"fmt\"\nfunc f() {}\n// g\nfunc g() { fmt.Println(1) }\n",
            "package main\nimport \"fmt\"\nfunc f() {} // current\n// footer\n",
            "package main\nimport \"fmt\"\nfunc f() {} // current\n// g\nfunc g() { fmt.Println(1) }\n// footer\n",
        ),
    ] {
        let (result, _) = run(request("merge2", &[incoming, current]));
        assert!(result.ok, "{incoming:?} into {current:?}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected));
        assert_eq!(result.verification.output_reparsed, Some(true));
        assert_eq!(result.verification.directional_roles_preserved, Some(true));
        assert_eq!(result.verification.base_participated, None);
        let mut retained_current = vec![];
        for region in result.verification.retained_source_regions.unwrap() {
            let source =
                if region.source_role == SourceRole::Incoming { incoming } else { current };
            let output = &region.extra["output_range"];
            assert_eq!(
                &source.as_bytes()[region.range.start_byte..region.range.end_byte],
                &expected.as_bytes()[output["start_byte"].as_u64().unwrap() as usize
                    ..output["end_byte"].as_u64().unwrap() as usize]
            );
            if region.source_role == SourceRole::Current {
                retained_current.extend_from_slice(
                    &current.as_bytes()[region.range.start_byte..region.range.end_byte],
                );
            }
        }
        assert_eq!(retained_current, current.as_bytes());
    }
}

#[test]
fn go_merge2_exact_incoming_selects_and_reparses_incoming_source() {
    use structuredmerge_core::operation::OperationPolicy;
    let incoming = "package other\n\nfunc added() {}\n";
    let current = "package main\nfunc broken( {\n";
    let mut input = request("merge2", &[incoming, current]);
    let OperationPolicy::Merge2(policy) = &mut input.operation else { panic!() };
    policy.directional_merge = "select-incoming-exact".into();
    let (result, _) = run(input);
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(incoming));
    assert_eq!(result.verification.output_reparsed, Some(true));
    assert_eq!(result.verification.directional_roles_preserved, Some(true));
    assert_eq!(result.verification.base_participated, None);
    assert!(result.conflicts.is_empty());
    let regions = result.verification.retained_source_regions.unwrap();
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].source_role, SourceRole::Incoming);
}

#[test]
fn directional_go_places_what_the_template_adds_by_rule() {
    for (incoming, current, expected) in [
        // The destination's package clause is kept.
        (
            "package other\nfunc g() {}\n",
            "package main\nfunc f() {}\n",
            "package main\nfunc g() {}\nfunc f() {}\n",
        ),
        // An import the template adds follows the package clause.
        (
            "package main\nimport \"fmt\"\nfunc g() { fmt.Println(1) }\n",
            "package main\nfunc f() {}\n",
            "package main\nimport \"fmt\"\nfunc g() { fmt.Println(1) }\nfunc f() {}\n",
        ),
        // Go puts imports before other declarations: a function the template
        // has after an import both hold goes after the destination's last
        // import, not between its imports.
        (
            "package main\nimport \"a\"\nfunc g() {}\nfunc f() {}\n",
            "package main\nimport \"a\"\nimport \"b\"\nfunc f() {}\n",
            "package main\nimport \"a\"\nimport \"b\"\nfunc g() {}\nfunc f() {}\n",
        ),
        // The destination's order is kept; an addition waits for the sibling
        // before it and every paired sibling before that one.
        (
            "package main\nfunc b() {}\nfunc new() {}\nfunc a() {}\n",
            "package main\nfunc a() {}\nfunc b() {}\n",
            "package main\nfunc a() {}\nfunc b() {}\nfunc new() {}\n",
        ),
        // A missing final newline on either side does not join two lines.
        (
            "package main\nfunc g() {}",
            "package main\nfunc f() {}\n",
            "package main\nfunc g() {}\nfunc f() {}\n",
        ),
        (
            "package main\nfunc g() {}\n",
            "package main\nfunc f() {}",
            "package main\nfunc g() {}\nfunc f() {}",
        ),
        (
            "package main\nvar x=1\nfunc g() {}\n",
            "package main\nfunc f() {}\n",
            "package main\nvar x=1\nfunc g() {}\nfunc f() {}\n",
        ),
        // Inside a function both hold, a statement only the template has is
        // added and the destination's own statements are kept.
        (
            "package main\n\nfunc f() {\n\ta()\n\tb()\n\tc()\n}\n",
            "package main\n\nfunc f() {\n\ta()\n\tc()\n\tmine()\n}\n",
            "package main\n\nfunc f() {\n\ta()\n\tb()\n\tc()\n\tmine()\n}\n",
        ),
        // Two declarations on one line are one child: the destination's line
        // is kept.
        (
            "package main\nfunc f() {}; func g() {}\n",
            "package main\nfunc f() {}\n",
            "package main\nfunc f() {}\n",
        ),
    ] {
        let (result, _) = run(request("merge2", &[incoming, current]));
        assert!(result.ok, "{incoming:?} into {current:?}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected), "{incoming:?} into {current:?}");
        assert_eq!(result.verification.output_reparsed, Some(true));
        assert_eq!(result.render_report["strategy"], "directional-source-plan");
        assert!(result.verification.extra["floor"].is_null());
    }
}

#[test]
fn directional_go_reports_every_decision_and_refuses_a_file_that_is_not_go() {
    let (result, _) = run(request(
        "merge2",
        &[
            "package main\nfunc f() { println(1) }\nfunc g() {}\n",
            "package main\nfunc f() { println(9) }\n",
        ],
    ));
    let decisions = result.verification.extra["merge_decisions"].as_array().unwrap();
    assert!(decisions.iter().any(|decision| {
        decision["path"] == "/function:g" && decision["rule"] == "template_only_added"
    }));
    assert!(decisions.iter().any(|decision| {
        decision["path"] == "/function:f" && decision["rule"] == "preference_destination"
    }));
    assert!(!result.verification.extra.contains_key("owner_classification"));

    let (result, _) = run(request("merge2", &["package main\nfunc g() {}\n", ""]));
    assert!(!result.ok);
    assert!(result.output.is_none());
    assert!(result.verification.retained_source_regions.is_none());
}

#[test]
fn go_analysis_attributes_grouped_import_syntax_and_comments() {
    for (open, close) in [("import (", ")"), ("import ( // opening", ") // closing")] {
        let header = format!("// Standard imports.\n{open}");
        let source = format!(
            "package main\n\n{header}\n\t\"fmt\" // formatting\n\tstrings \"strings\"\n{close}\n"
        );
        let (result, _) = run(request("analyze", &[&source]));
        assert!(result.ok, "{:?}", result.diagnostics);
        let analysis = result.analysis.unwrap();
        let owners = analysis.extra["owners"].as_array().unwrap();
        let expected = [
            ("/package:main", "package main"),
            ("/import_block:0:open", header.as_str()),
            ("/import:None:\"fmt\"", "\"fmt\" // formatting"),
            ("/import:Some(\"strings\"):\"strings\"", "strings \"strings\""),
            ("/import_block:0:close", close),
        ];
        assert_eq!(owners.len(), expected.len());
        for (owner, (id, fragment)) in owners.iter().zip(expected) {
            assert_eq!(owner["id"], id);
            let range = &owner["span"]["range"];
            let start = range["start_byte"].as_u64().unwrap() as usize;
            let end = range["end_byte"].as_u64().unwrap() as usize;
            assert_eq!(&source[start..end], fragment, "{id}");
        }
    }
}
