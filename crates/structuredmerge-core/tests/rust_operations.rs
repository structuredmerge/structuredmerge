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
    serde_json::from_value(json!({"schema":OPERATION_SCHEMA,"request_id":"rust-common",
        "operation":operation,"sources":sources,"extensions":[],"metadata":{},
        "provider_selection":{"provider_id":"kernel.rust","family":"rust","dialect":"rust","profile_id":"kernel.rust.owners.v1","required_capabilities":[operation]},
        "parser_selection":{"backend":"rust.common","preference":[],"required_capabilities":[]},
        "policy": match operation { "analyze" => json!({}), "diff2" => json!({"comparison_profile":"exact-source-owners","equivalence":["exact-source"]}),
            "merge2" => json!({"directional_merge":"template-into-current","render_policy":"source-preserving"}), _ => json!({"render_policy":"source-preserving"}) }
    })).unwrap()
}

fn setup() -> (ParserRegistrySnapshot, ExecutionContext) {
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(LanguagePackProvider::new("rust.common".into(), "rust".into()).unwrap()))
        .unwrap();
    registry
        .register(Arc::new(rust_merge::RustSynParserProvider::new("rust.syn.core-test")))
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

const BASE: &str = "use std::fmt;\n// é\nfn f() -> i32 { 1 }\nfn g() -> i32 { 1 }\n";
const OURS: &str = "use std::fmt;\n// é\nfn f() -> i32 { 2 }\nfn g() -> i32 { 1 }\n";
const THEIRS: &str = "use std::fmt;\n// é\nfn f() -> i32 { 1 }\nfn g() -> i32 { 2 }\n";

#[test]
fn exported_rust_operations_honor_selection_and_cancellation() {
    register_language_pack_parser("rust.facade".into(), "rust".into()).unwrap();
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
        input.parser_selection.backend = Some("rust.facade".into());
        assert_eq!(
            execute_operation_controlled(input.clone(), limits.clone(), &control).unwrap_err().code,
            "execution.cancelled"
        );
        assert!(execute_operation(input.clone(), limits.clone()).unwrap().ok);
        input.parser_selection.backend = Some("rust.missing".into());
        assert!(!execute_operation(input, limits.clone()).unwrap().ok);
    }
    unregister_parser_provider("rust.facade".into()).unwrap();
}

#[test]
fn analysis_revalidates_native_ownership_and_preserves_passive_metadata() {
    let (result, input) = run(request("analyze", &[BASE]));
    assert!(result.ok, "{:?}", result.diagnostics);
    let facts = &result.analysis.as_ref().unwrap().extra;
    let function = facts["owners"]
        .as_array()
        .unwrap()
        .iter()
        .find(|owner| owner["id"] == "/function:f")
        .unwrap();
    assert!(!function["node_ids"].as_array().unwrap().is_empty());
    let mut wrong = result.clone();
    wrong.analysis.as_mut().unwrap().extra.get_mut("owners").unwrap()[0]["node_ids"][0] =
        json!("invented");
    assert!(wrong.validate_against(&input).is_err());
    let mut future = result;
    future.analysis.as_mut().unwrap().extra.insert("future_passive".into(), json!(true));
    future.validate_against(&input).unwrap();
}

#[test]
fn diff_includes_complete_source_summary_for_use_and_comment_changes() {
    let (result, _) = run(request("diff2", &[BASE, OURS]));
    assert!(result.ok);
    assert_eq!(result.changes.len(), 2);
    assert!(result.changes.iter().any(|change| change.path.as_deref() == Some("/function:f")));
    for (changed, expected_owner_changes) in
        [(BASE.replace("// é", "// documentation"), 1), (BASE.replace("std::fmt", "std::io"), 2)]
    {
        let (result, _) = run(request("diff2", &[BASE, &changed]));
        assert!(result.ok);
        let document_changes = result
            .changes
            .iter()
            .filter(|change| change.subject_ref.as_deref() == Some("document"))
            .collect::<Vec<_>>();
        let owner_changes = result
            .changes
            .iter()
            .filter(|change| change.subject_ref.as_deref() != Some("document"))
            .collect::<Vec<_>>();
        assert_eq!(document_changes.len(), 1);
        assert_eq!(owner_changes.len(), expected_owner_changes);
        if expected_owner_changes == 1 {
            assert_eq!(owner_changes[0].path.as_deref(), Some("/function:f"));
        } else {
            assert!(owner_changes.iter().any(|change| change.classification == "added"));
            assert!(owner_changes.iter().any(|change| change.classification == "deleted"));
            assert!(owner_changes.iter().all(|change| {
                change.path.as_deref().is_some_and(|path| path.starts_with("/use:"))
            }));
        }
    }
    assert!(run(request("diff2", &[BASE, BASE])).0.changes.is_empty());
}

#[test]
fn merge3_matches_native_decisions_and_reparses_even_unchanged_output() {
    for texts in [[BASE, OURS, THEIRS], [BASE; 3], [BASE, BASE, OURS]] {
        let expected = rust_merge::merge_rust_three_way(
            texts[0],
            texts[1],
            texts[2],
            rust_merge::RustDialect::Rust,
        );
        let (result, _) = run(request("merge3", &texts));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output, expected.output);
        assert_eq!(result.verification.output_reparsed, Some(true));
        assert_eq!(result.verification.base_participated, Some(true));
        assert!(!result.verification.retained_source_regions.as_ref().unwrap().is_empty());
    }
    let other = BASE.replace("{ 1 }", "{ 3 }");
    let (result, _) = run(request("merge3", &[BASE, OURS, &other]));
    assert!(!result.ok);
    assert!(!result.conflicts.is_empty());
    assert!(result.output.is_none());
}

#[test]
fn common_rust_operation_matches_two_tip_addition_fixture() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_two_tip_additions.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let (result, request) = run(request("merge3", &texts));

    assert_eq!(result.ok, fixture["expected"]["ok"]);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    assert!(!result.verification.retained_source_regions.as_ref().unwrap().is_empty());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_operation_preserves_two_tip_preamble_and_postlude_additions() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_two_tip_additions_file_edges.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_operation_composes_same_preamble_gap_additions() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_two_tip_additions_same_preamble_gap.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let (result, request) = run(request("merge3", &texts));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_operation_preserves_syn_crate_docs_with_a_preamble_addition() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_addition_with_crate_docs.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let (result, request) = run(request("merge3", &texts));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_operation_composes_empty_base_additions_and_root_docs() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_two_tip_additions_empty_base.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let input = &case["input"];
        let texts = [
            input["base"].as_str().unwrap(),
            input["ours"].as_str().unwrap(),
            input["theirs"].as_str().unwrap(),
        ];
        let (result, request) = run(request("merge3", &texts));

        assert!(result.ok, "{}: {:?}", case["name"], result.diagnostics);
        assert_eq!(
            result.output.as_deref(),
            case["expected"]["output"].as_str(),
            "{}",
            case["name"]
        );
        assert_eq!(result.verification.output_reparsed, Some(true));
        result.validate_against(&request).unwrap();
    }
}

#[test]
fn common_rust_operation_composes_native_crate_doc_changes() {
    for fixture_source in [
        include_str!("../../../fixtures/polyglot/typed-core/rust_syn_crate_doc_additions.json"),
        include_str!(
            "../../../fixtures/polyglot/typed-core/rust_syn_crate_doc_edit_with_independent_addition.json"
        ),
    ] {
        let fixture: serde_json::Value = serde_json::from_str(fixture_source).unwrap();
        let input = &fixture["input"];
        let texts = [
            input["base"].as_str().unwrap(),
            input["ours"].as_str().unwrap(),
            input["theirs"].as_str().unwrap(),
        ];
        let (result, request) = run(request("merge3", &texts));

        assert!(result.ok, "{}: {:?}", fixture["id"], result.diagnostics);
        assert_eq!(
            result.output.as_deref(),
            fixture["expected"]["output"].as_str(),
            "{}",
            fixture["id"]
        );
        assert_eq!(result.verification.output_reparsed, Some(true));
        result.validate_against(&request).unwrap();
    }
}

#[test]
fn common_rust_operation_reports_divergent_crate_doc_conflict() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_syn_divergent_crate_doc_edits.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let (result, request) = run(request("merge3", &texts));

    assert!(!result.ok);
    assert!(result.output.is_none());
    assert!(!result.conflicts.is_empty());
    assert!(result.verification.output_reparsed.is_none());
    // A conflict's decisions are evidence the service holds, not the result.
    let _ = request;
}

#[test]
fn common_rust_operation_composes_file_edge_additions_with_owner_removals() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_edge_additions_with_owner_removals.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let input = &case["input"];
        let texts = [
            input["base"].as_str().unwrap(),
            input["ours"].as_str().unwrap(),
            input["theirs"].as_str().unwrap(),
        ];
        let (result, request) = run(request("merge3", &texts));

        assert!(result.ok, "{}: {:?}", case["name"], result.diagnostics);
        assert_eq!(
            result.output.as_deref(),
            case["expected"]["output"].as_str(),
            "{}",
            case["name"]
        );
        assert_eq!(result.verification.output_reparsed, Some(true));
        result.validate_against(&request).unwrap();
    }
}

#[test]
fn common_rust_operation_composes_edge_addition_with_one_sided_reorder() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_edge_addition_with_reorder.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let (result, request) = run(request("merge3", &texts));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    result.validate_against(&request).unwrap();
}

#[test]
fn a_membership_change_merges_with_an_edit_elsewhere() {
    for (texts, expected) in [
        (
            [BASE.to_string(), OURS.to_string(), format!("{BASE}fn added() {{}}\n")],
            format!("{OURS}fn added() {{}}\n"),
        ),
        (
            [BASE.to_string(), format!("{OURS}fn added() {{}}\n"), BASE.to_string()],
            format!("{OURS}fn added() {{}}\n"),
        ),
        (
            [BASE.to_string(), OURS.to_string(), BASE.replace("fn g() -> i32 { 1 }\n", "")],
            OURS.replace("fn g() -> i32 { 1 }\n", ""),
        ),
    ] {
        let (result, input) = run(request("merge3", &[&texts[0], &texts[1], &texts[2]]));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected.as_str()));
        assert_eq!(result.verification.base_participated, Some(true));
        assert!(result.conflicts.is_empty());
        result.validate_against(&input).unwrap();
    }
}

#[test]
fn common_rust_syn_operation_merges_compatible_two_sided_owner_reorders() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_compatible_two_sided_reorders.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn rust_test_attribute_is_supported_with_its_item_and_doc_comment() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_parser_owner_profile_failure_boundary.json"
    ))
    .unwrap();
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "Rust test attribute and doc comment stay with their item")
        .unwrap();
    let input = &case["merge3"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let (result, request) = run(request("merge3", &texts));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), case["expected"]["rust_treesitter_merge_output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn unsupported_shapes_and_policies_fail_closed() {
    for source in [
        "impl X {}\nfn f() {}\n",
        "fn f( {",
        "fn f() {}\nfn f() {}\n",
        "macro_rules! x { () => {} }\nfn f() {}\n",
    ] {
        let (result, _) = run(request("analyze", &[source]));
        assert!(!result.ok, "{source}");
        assert!(!result.diagnostics.is_empty());
    }
    let mut input = request("analyze", &[BASE]);
    input.provider_selection.dialect = Some("go".into());
    assert!(!run(input).0.ok);
    let mut input = request("merge3", &[BASE; 3]);
    let OperationPolicy::Merge3(policy) = &mut input.operation else { panic!() };
    policy.conflict_marker_size = Some(8);
    assert!(!run(input).0.ok);
}

#[test]
fn directional_rust_keeps_inner_module_docs_out_of_declaration_ownership() {
    let incoming = "/// \u{e9} added\nfn added() {}\nfn f() {}\n";
    let current = "//! module\n/// current f\nfn f() {} // inline\n// footer\n";
    let expected = "//! module\n/// \u{e9} added\nfn added() {}\n/// current f\nfn f() {} // inline\n// footer\n";
    let (result, _) = run(request("merge2", &[incoming, current]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(expected));
}

#[test]
fn directional_rust_preserves_current_bytes_comments_and_module_scope() {
    for (incoming, current, expected) in [
        (
            "fn f() { incoming(); }\nfn g() {}\n",
            "fn f() { current(); }\n",
            "fn f() { current(); }\nfn g() {}\n",
        ),
        (
            "/// é added\nfn added() {}\nfn f() {}\n",
            "//! module\n/// current f\nfn f() {} // inline\n// footer\n",
            "//! module\n/// é added\nfn added() {}\n/// current f\nfn f() {} // inline\n// footer\n",
        ),
        (
            "//! incoming module\n/// added\nfn added() {}\n",
            "//! current module\n// footer\n",
            "//! current module\n/// added\nfn added() {}\n// footer\n",
        ),
        (
            "/*! incoming module */\n/** added */\nstruct T;\n",
            "/*! current module */\n",
            "/*! current module */\n/** added */\nstruct T;\n",
        ),
        (
            "use std::fmt;\n/// first\nfn f() {}\n",
            "use std::fmt;\n// footer\n",
            "use std::fmt;\n/// first\nfn f() {}\n// footer\n",
        ),
        (
            "fn f() {}\nuse std::fmt;\n// added\nfn g() {}\n",
            "use std::fmt;\nfn f() { current(); } // inline\n// footer\n",
            "use std::fmt;\nfn f() { current(); } // inline\n// added\nfn g() {}\n// footer\n",
        ),
        (
            "const C: u8 = 1;\nenum E { A }\nfn f() {}\nmod m {}\nstatic S: u8 = 1;\nstruct T;\ntrait Q {}\ntype A = u8;\nunion U { x: u8 }\n",
            "",
            "const C: u8 = 1;\nenum E { A }\nfn f() {}\nmod m {}\nstatic S: u8 = 1;\nstruct T;\ntrait Q {}\ntype A = u8;\nunion U { x: u8 }\n",
        ),
        (
            "fn f() {}\nfn g() {}\nuse std::fmt;\n",
            "fn g() { current(); }\nuse std::fmt;\n",
            "fn f() {}\nfn g() { current(); }\nuse std::fmt;\n",
        ),
        ("", "// footer", "// footer"),
        ("#[test]\nfn f() {}\n", "", "#[test]\nfn f() {}\n"),
        (
            "use std::io;\nfn f() { incoming(); }\n",
            "use std::fmt;\nfn f() {}",
            "use std::io;\nuse std::fmt;\nfn f() {}",
        ),
        (
            "fn f() {}\r\nfn g() {}\r\n",
            "fn f() { current(); }\r\n",
            "fn f() { current(); }\r\nfn g() {}\r\n",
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
fn directional_rust_matches_shared_comment_and_gap_ownership_fixture() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge2_directional_comment_gap_ownership.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let (result, _) = run(request(
        "merge2",
        &[input["incoming"].as_str().unwrap(), input["current"].as_str().unwrap()],
    ));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.directional_roles_preserved, Some(true));
    assert_eq!(result.verification.output_reparsed, Some(true));
}

#[test]
fn directional_rust_merges_what_the_insertion_planner_refused() {
    for (incoming, current, expected) in [
        (
            "use std::io;\nfn g() {}\n",
            "use std::fmt;\nfn f() {}\n",
            "use std::io;\nfn g() {}\nuse std::fmt;\nfn f() {}\n",
        ),
        ("use std::fmt;\nfn g() {}\n", "fn f() {}\n", "use std::fmt;\nfn g() {}\nfn f() {}\n"),
        (
            "fn b() {}\nfn new() {}\nfn a() {}\n",
            "fn a() {}\nfn b() {}\n",
            "fn a() {}\nfn b() {}\nfn new() {}\n",
        ),
        ("fn f() {}\nfn g() {}", "fn f() {}\n", "fn f() {}\nfn g() {}"),
        ("fn f() {}\nfn g() {}\n", "fn f() {}", "fn f() {}\nfn g() {}\n"),
        ("impl T {}\nfn f() {}\n", "fn f() {}\n", "impl T {}\nfn f() {}\n"),
        // Two items on one line are one line of text: the current line is kept.
        ("fn f() {} fn g() {}\n", "fn f() {}\n", "fn f() {}\n"),
    ] {
        let (result, _) = run(request("merge2", &[incoming, current]));
        assert!(result.ok, "{incoming:?} into {current:?}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected), "{incoming:?} into {current:?}");
        assert_eq!(result.verification.directional_roles_preserved, Some(true));
    }
}

#[test]
fn common_rust_operation_merges_foreign_module_with_independent_function_edit() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_foreign_mod_owner_merge3.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    assert_eq!(result.verification.output_reparsed, Some(true));
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_keeps_ours_order_when_both_sides_reorder() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_two_sided_owner_reorder_boundary.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, _request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn common_rust_syn_operation_selects_same_spelling_items_by_namespace() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_same_spelling_type_and_value_owners.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_reorder_with_interior_addition_gap() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_reorder_with_interior_addition.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_compatible_reorders_with_interior_addition() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_compatible_reorders_with_interior_addition.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_compatible_reorders_with_two_interior_additions() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_compatible_reorders_with_two_interior_additions.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_deletes_owner_with_its_trailing_comment() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_delete_owner_trailing_comment_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_deletes_owner_with_its_trailing_block_comment() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_delete_owner_trailing_block_comment_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_deletes_owner_with_its_multiline_trailing_block_comment() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_delete_owner_multiline_trailing_block_comment_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_owner_membership_change_with_edit() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_owner_membership_change_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_rehomes_comment_and_preserves_separator() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_comment_rehome_on_owner_deletion_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    let expected = &fixture["rust_host_expected"]["rust_syn"];
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), expected["output"].as_str());
    assert!(result.conflicts.is_empty());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_documented_enum_variant_with_function_edit() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_enum_doc_attributes_with_independent_function_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_two_sided_reorders_additions_removal_and_owned_gaps() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_two_sided_reorders_additions_removal_owned_gaps.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_two_sided_reorders_with_additions_and_removal() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_compatible_two_sided_reorders_additions_and_removal.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_compatible_reorder_with_two_removals() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_compatible_reorder_with_two_removals.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_reorder_with_interior_addition_and_independent_removal() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_reorder_with_interior_addition_and_removal.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_reorder_with_interior_addition_and_two_removals() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_reorder_with_interior_addition_and_two_removals.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_crate_doc_edit_with_reorder_and_removal() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_root_doc_edit_reorder_with_removal.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_preserves_unicode_crlf_and_missing_final_newline() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_crlf_unicode_comments_no_final_newline.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
    result.validate_against(&request).unwrap();
}

#[test]
fn common_rust_syn_operation_composes_a_reorder_with_an_addition_between() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_reorder_crossed_gap_boundary.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, _request) = run(operation);

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn rust_syn_conflict_review_uses_native_owner_ranges() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_conflict.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let texts = [
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
    ];
    let mut operation = request("merge3", &texts);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, _) = run(operation);

    assert!(!result.ok);
    assert_eq!(
        result.conflicted_output.as_deref(),
        fixture["expected_conflicted_output"]["rust_syn"].as_str()
    );
    assert_eq!(result.render_report.get("strategy"), Some(&json!("scoped-conflict-review")));
}

#[test]
fn rust_syn_parse_diagnostic_preserves_utf8_byte_span_through_core() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_syn_parse_diagnostic_span.json"
    ))
    .unwrap();
    let source = fixture["input"]["source"].as_str().unwrap();
    let mut operation = request("analyze", &[source]);
    operation.parser_selection.backend = Some("rust.syn.core-test".into());
    let (result, _) = run(operation);

    assert!(!result.ok);
    let DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0] else {
        panic!("syn parse errors should retain the canonical diagnostic");
    };
    assert_eq!(diagnostic.category, PortableCategory::ParseError);
    let span = &diagnostic.source_refs[0].span.as_ref().unwrap().range;
    assert_eq!(span.start_byte, fixture["expected"]["diagnostic_byte_range"][0]);
    assert_eq!(span.end_byte, fixture["expected"]["diagnostic_byte_range"][1]);
    assert_eq!(
        &source[span.start_byte..span.end_byte],
        fixture["expected"]["diagnostic_text"].as_str().unwrap()
    );
}

/// The assertions the bindings' generated tests make from the shared
/// fixtures hold in the kernel: `ok`, `output` and the conflict count.
#[test]
fn shared_fixture_assertions_hold_for_merges() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/polyglot/typed-core");
    let mut checked = 0;
    let mut paths: Vec<_> =
        std::fs::read_dir(&dir).unwrap().filter_map(|entry| Some(entry.ok()?.path())).collect();
    paths.sort();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !(["rust_merge"].iter().any(|prefix| name.starts_with(prefix))
            && name.ends_with(".json"))
        {
            continue;
        }
        let fixture: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let (input, call) = (&fixture["input"], fixture["call"].as_str().unwrap_or(""));
        let text = |role: &str| input[role].as_str();
        let (operation, texts) = if call.ends_with("_common_merge3") {
            let (Some(base), Some(ours), Some(theirs)) =
                (text("base"), text("ours"), text("theirs"))
            else {
                continue;
            };
            ("merge3", vec![base, ours, theirs])
        } else if call.ends_with("_common_merge2") {
            let (Some(incoming), Some(current)) = (text("incoming"), text("current")) else {
                continue;
            };
            ("merge2", vec![incoming, current])
        } else {
            continue;
        };
        let Some(assertions) = fixture["assertions"].as_array() else { continue };
        let (result, _) = run(request(operation, &texts));
        for assertion in assertions {
            let value = &assertion["value"];
            match (assertion["field"].as_str().unwrap(), assertion["type"].as_str().unwrap()) {
                ("ok", "equals") => assert_eq!(Some(result.ok), value.as_bool(), "{name}"),
                ("output", "equals") => {
                    assert_eq!(result.output.as_deref(), value.as_str(), "{name}")
                }
                ("conflicts", "count_equals") => {
                    assert_eq!(Some(result.conflicts.len() as u64), value.as_u64(), "{name}")
                }
                _ => {}
            }
        }
        checked += 1;
    }
    assert!(checked >= 10, "only checked {checked} fixtures");
}
