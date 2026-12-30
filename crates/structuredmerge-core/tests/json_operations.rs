use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
use structuredmerge_core::*;
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*};

fn request(operation: &str, dialect: &str, texts: &[&str]) -> OperationRequest {
    let roles: &[&str] = match operation {
        "analyze" => &["source"],
        "diff2" => &["before", "after"],
        "merge2" => &["incoming", "current"],
        _ => &["base", "ours", "theirs"],
    };
    let mut sources = serde_json::Map::new();
    for (role, text) in roles.iter().zip(texts) {
        let input = source_input(
            role.to_string(),
            serde_json::from_value(json!(role)).unwrap(),
            SourceEncoding::Utf8,
            text.as_bytes().to_vec(),
        )
        .unwrap();
        sources.insert(role.to_string(), json!({"source_id":role,"role":role,"content":text,"encoding":"utf-8","byte_length":input.descriptor.byte_length,"sha256":input.descriptor.sha256}));
    }
    serde_json::from_value(json!({"schema": OPERATION_SCHEMA,"request_id":"json-common",
        "operation":operation,"provider_selection":{"provider_id":"kernel.json","family":"json","dialect":dialect,"profile_id":"kernel.json.nested.v1","required_capabilities":[operation]},
        "parser_selection":{"backend":"json.common","preference":[],"required_capabilities":[]},"sources":sources,
        "policy":match operation { "analyze" => json!({}), "diff2" => json!({"comparison_profile":"exact-source-owners","equivalence":["exact-source"]}), "merge2" => json!({"directional_merge":"template-into-current","render_policy":"source-preserving"}), _ => json!({"render_policy":"source-preserving"}) },
        "extensions":[],"metadata":{}})).unwrap()
}
fn run(request: OperationRequest) -> (OperationResult, ValidatedOperationRequest) {
    let language = if request.provider_selection.dialect.as_deref() == Some("json") {
        "json"
    } else {
        "json5"
    };
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(
            LanguagePackProvider::new("json.common".into(), language.into()).unwrap(),
        ))
        .unwrap();
    let context = ExecutionContext {
        cancelled: Arc::new(AtomicBool::new(false)),
        deadline: None,
        max_batch_items: 3,
        max_input_bytes: 100000,
        max_nodes: 10000,
        max_diagnostics: 100,
    };
    let validated = request.validate(100000, |_, _| panic!()).unwrap();
    let result = native_operation::execute_native_operation(
        &validated,
        &registry.snapshot().unwrap(),
        &context,
    )
    .unwrap();
    result.validate_with_conflict_evidence(&validated, &evidence(&result)).unwrap();
    (result, validated)
}

/// The decisions a conflict result's executor vouches for. Only the executor
/// can supply them: a result does not authorize its own conflicts.
fn evidence(result: &OperationResult) -> portable_conflict::ConflictEvidence {
    portable_conflict::ConflictEvidence {
        decisions: (0..result.conflicts.len())
            .map(|index| format!("decision.conflict.{index}"))
            .collect(),
        ..Default::default()
    }
}

fn git_request(dialect: &str, texts: &[&str]) -> OperationRequest {
    let mut input = request("merge3", dialect, texts);
    input.provider_selection.provider_id = Some("kernel.git.json".into());
    input.provider_selection.profile_id = Some("kernel.git.json.v1".into());
    input
}

#[test]
fn common_git_profile_has_verified_clean_output_for_all_json_dialects() {
    for (dialect, texts) in [
        ("json", ["{\"x\":0,\"y\":0}", "{\"x\":1,\"y\":0}", "{\"x\":0,\"y\":2}"]),
        ("jsonc", ["{/*c*/\"x\":0,\"y\":0}", "{/*c*/\"x\":1,\"y\":0}", "{/*c*/\"x\":0,\"y\":2}"]),
        ("json5", ["{x:0,y:0}", "{x:1,y:0}", "{x:0,y:2}"]),
    ] {
        let (result, validated) = run(git_request(dialect, &texts));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.provider.provider_id.as_deref(), Some("kernel.git.json"));
        assert_eq!(result.verification.output_reparsed, Some(true));
        assert_eq!(result.verification.base_participated, Some(true));
        assert!(result.output.as_ref().unwrap().contains('2'));
        let mut tampered = result.clone();
        tampered.output.as_mut().unwrap().push(' ');
        assert!(tampered.validate_against(&validated).is_err());
    }
}

#[test]
fn common_git_conflict_review_uses_the_callers_markers_and_rejects_tampering() {
    let mut input = git_request(
        "json",
        &["{\n\"x\":0,\n\"y\":0\n}\n", "{\n\"x\":1,\n\"y\":0\n}\n", "{\n\"x\":2,\n\"y\":5\n}\n"],
    );
    let OperationPolicy::Merge3(policy) = &mut input.operation else { panic!() };
    policy.conflict_marker_size = Some(9);
    policy.labels = Some([("ours".into(), "local-é".into())].into());
    let (result, validated) = run(input);
    assert!(!result.ok);
    assert!(result.output.is_none());
    assert_eq!(result.conflicts.len(), 1);
    // The conflict is the member both sides changed, with its line; the
    // member only theirs changed is merged.
    assert_eq!(
        result.conflicted_output.as_deref(),
        Some(concat!(
            "{\n<<<<<<<<< local-é\n\"x\":1,\n||||||||| base\n\"x\":0,\n=========\n\"x\":2,\n",
            ">>>>>>>>> theirs\n\"y\":5\n}\n"
        ))
    );
    assert_eq!(result.verification.output_reparsed, None);
    assert_eq!(result.render_report["outside_conflicts"], "merged");
    for mutation in ["bytes", "markers", "reparse", "omission", "conflicts"] {
        let mut changed = serde_json::to_value(&result).unwrap();
        match mutation {
            "bytes" => changed["conflicted_output"] = json!("wrong"),
            "markers" => {
                let review = result.conflicted_output.as_ref().unwrap().replace("local-é", "ours");
                changed["conflicted_output"] = json!(review)
            }
            "reparse" => changed["verification"]["output_reparsed"] = json!(true),
            "omission" => {
                changed.as_object_mut().unwrap().remove("conflicted_output");
            }
            _ => {
                changed["conflicts"] = json!([]);
                changed["diagnostics"] = json!([]);
            }
        }
        let changed: OperationResult = serde_json::from_value(changed).unwrap();
        assert!(
            changed.validate_with_conflict_evidence(&validated, &evidence(&result)).is_err(),
            "{mutation}"
        );
    }
    let mut compatible = result.clone();
    compatible.render_report.insert("future_passive_fact".into(), json!({"a":1}));
    compatible.validate_with_conflict_evidence(&validated, &evidence(&result)).unwrap();
    // A result does not authorize its own conflicts.
    assert!(result.validate_against(&validated).is_err());
}

#[test]
fn common_git_conflict_on_one_line_is_the_line() {
    for (texts, review) in [
        (
            ["{\"x\":0,\"y\":0}", "{\"x\":1,\"y\":1}", "{\"x\":2,\"y\":2}"],
            concat!(
                "<<<<<<< ours\n{\"x\":1,\"y\":1}\n||||||| base\n{\"x\":0,\"y\":0}\n=======\n",
                "{\"x\":2,\"y\":2}\n>>>>>>> theirs\n"
            ),
        ),
        // One side removed the member the other changed.
        (
            ["{\"x\":0}", "{}", "{\"x\":2}"],
            "<<<<<<< ours\n{}\n||||||| base\n{\"x\":0}\n=======\n{\"x\":2}\n>>>>>>> theirs\n",
        ),
    ] {
        let (result, _) = run(git_request("json", &texts));
        assert!(!result.ok);
        assert_eq!(result.conflicts.len(), 1);
        assert!(result.output.is_none());
        assert_eq!(result.conflicted_output.as_deref(), Some(review));
        assert_eq!(result.render_report["strategy"], "scoped-conflict-review");
        assert_eq!(result.verification.output_reparsed, None);
    }
}

#[test]
fn common_git_rejects_unsupported_operations_options_and_parser_failures() {
    for operation in ["analyze", "diff2", "merge2"] {
        let mut input = request(operation, "json", &["{}", "{}"]);
        input.provider_selection.provider_id = Some("kernel.git.json".into());
        input.provider_selection.profile_id = Some("kernel.git.json.v1".into());
        let (result, _) = run(input);
        assert!(!result.ok);
        assert!(result.conflicted_output.is_none());
    }
    for policy in [
        json!({"render_policy":"source-preserving","labels":{"unknown":"x"}}),
        json!({"render_policy":"source-preserving","labels":{"ours":"x\ny"}}),
        json!({"render_policy":"source-preserving","conflict_marker_size":1025}),
        json!({"render_policy":"source-preserving","fallback_policy":"text"}),
    ] {
        let input = git_request("json", &["{}", "{}", "{}"]);
        let mut value = serde_json::to_value(input).unwrap();
        value["policy"] = policy;
        let (result, _) = run(serde_json::from_value(value).unwrap());
        assert!(!result.ok);
        assert!(result.render_report.is_empty());
    }
    // An input the parser rejects is merged as text, with a warning.
    let (result, _) = run(git_request("json", &["{}", "{", "{}"]));
    assert!(result.ok);
    assert_eq!(result.output.as_deref(), Some("{"));
    assert_eq!(result.render_report["strategy"], "text-source-plan");
    let diagnostic = serde_json::to_value(&result.diagnostics[0]).unwrap();
    let diagnostic = diagnostic.get("canonical").unwrap_or(&diagnostic);
    assert_eq!(diagnostic["code"], "parse.rejected_merged_as_text");
    assert_eq!(diagnostic["severity"], "warning");
}

#[test]
fn common_json_analysis_has_resolvable_owners_comments_layout_and_native_evidence() {
    let (result, _) = run(request(
        "analyze",
        "json5",
        &["// pre\r\n{\r\n a:{x:'é'},\r\n\r\n // next\r\n b:[1,2]\r\n}\r\n// post\r\n"],
    ));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert!(result.output.is_none());
    assert!(result.diff.is_none());
    let analysis = result.analysis.unwrap().extra;
    let owners = analysis["owners"].as_array().unwrap();
    let ids =
        owners.iter().map(|o| o["id"].as_str().unwrap()).collect::<std::collections::BTreeSet<_>>();
    assert!(ids.contains("json:/a/x"));
    assert!(ids.contains("json:/b/1"));
    let nodes = analysis["parse_result"]["parsed"]["nodes"].as_array().unwrap();
    for owner in owners {
        let node = nodes.iter().find(|node| node["id"] == owner["node_id"]).unwrap();
        assert_eq!(owner["span"], node["span"]);
        for node_id in owner["node_ids"].as_array().unwrap() {
            assert!(nodes.iter().any(|node| &node["id"] == node_id));
        }
    }
    for comment in analysis["comment_regions"].as_array().unwrap() {
        for group_id in comment["family_region_ids"].as_array().unwrap() {
            assert!(
                analysis["family_comment_regions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|group| &group["id"] == group_id
                        && ids.contains(group["owner_id"].as_str().unwrap()))
            );
        }
        assert!(ids.contains(comment["owner_id"].as_str().unwrap()));
        assert_eq!(comment["node_ids"].as_array().unwrap().len(), 1);
        let node = nodes.iter().find(|node| node["id"] == comment["node_ids"][0]).unwrap();
        assert_eq!(node["span"], comment["span"]);
    }
    assert_eq!(analysis["comment_regions"].as_array().unwrap().len(), 3);
    for decision in analysis["ownership"].as_array().unwrap() {
        assert!(ids.contains(decision["selected_owner_ref"].as_str().unwrap()));
    }
    assert!(!analysis["layout_gaps"].as_array().unwrap().is_empty());
    for gap in analysis["layout_gaps"].as_array().unwrap() {
        let side = gap["controller_side"].as_str().unwrap();
        let controller = gap[format!("{side}_owner_id")].as_str().unwrap();
        assert!(ids.contains(controller));
        let decisions = analysis["ownership"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|decision| decision["subject_ref"] == gap["id"])
            .collect::<Vec<_>>();
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0]["selected_owner_ref"], controller);
    }
}

#[test]
fn common_json_analysis_supports_nested_arrays_scalar_roots_and_explicit_enrichment() {
    for (dialect, source) in [
        ("json", "42"),
        ("json", "[1,{\"x\":[2]}]"),
        ("jsonc", "{\n // note\n \"x\":1,\n}"),
        ("json5", "{x:'é'}"),
    ] {
        let mut input = request("analyze", dialect, &[source]);
        let OperationPolicy::Analyze(policy) = &mut input.operation else { panic!() };
        policy.comments = Some(true);
        policy.ownership = Some(true);
        policy.native_extensions = Some(true);
        let (result, _) = run(input);
        assert!(result.ok, "{dialect} {source}: {:?}", result.diagnostics);
        let analysis = result.analysis.unwrap();
        assert!(!analysis.extra["owners"].as_array().unwrap().is_empty());
        assert!(
            analysis.extra["parse_result"]["parsed"]["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|node| !node["extensions"].as_array().unwrap().is_empty())
        );
    }
    for source in ["{", r#"{"x":1,"x":2}"#, "// forbidden\n{}"] {
        let (result, _) = run(request("analyze", "json", &[source]));
        assert!(!result.ok);
        assert!(result.analysis.is_none());
    }
}

#[test]
fn common_json_analysis_reports_unclaimed_comments_and_never_merges_comment_bytes_with_code() {
    for (source, count, unresolved) in [("{/*same*/x:1,/*same*/y:2}", 2, 0), ("{} /*tail*/", 1, 1)]
    {
        let (result, _) = run(request("analyze", "json5", &[source]));
        assert!(result.ok);
        let analysis = result.analysis.unwrap().extra;
        assert_eq!(analysis["comment_regions"].as_array().unwrap().len(), count);
        assert_eq!(
            analysis["metadata"]["unresolved_comment_node_ids"].as_array().unwrap().len(),
            unresolved
        );
        if unresolved == 1 {
            assert_eq!(analysis["comment_regions"][0]["attachment_resolved"], false);
            assert_eq!(analysis["ownership"][0]["confidence"], "unresolved");
            assert_eq!(analysis["diagnostics"][0]["code"], "json.comment_attachment_unresolved");
            assert_eq!(analysis["diagnostics"][0]["blocking"], false);
        }
        for region in analysis["comment_regions"].as_array().unwrap() {
            let start = region["span"]["range"]["start_byte"].as_u64().unwrap() as usize;
            let end = region["span"]["range"]["end_byte"].as_u64().unwrap() as usize;
            assert!(matches!(&source[start..end], "/*same*/" | "/*tail*/"));
        }
    }
}

#[test]
fn common_json_analysis_declares_the_existing_shared_gap_fallback() {
    let (result, _) = run(request("analyze", "json", &["{\n \"a\":1,\n\n \"b\":2\n}"]));
    assert!(result.ok);
    let analysis = result.analysis.unwrap();
    let gap = &analysis.extra["layout_gaps"][0];
    assert_eq!(gap["before_owner_id"], "json:/a");
    assert_eq!(gap["after_owner_id"], "json:/b");
    assert_eq!(gap["controller_side"], "after");
    assert_eq!(gap["fallback_controller_side"], "before");
}

#[test]
fn common_json_analysis_rejects_tampered_decisions_and_unsupported_policies() {
    let (result, request) = run(request("analyze", "json5", &["// note\n{x:1}\n\n"]));
    assert!(result.ok);
    for mutation in 0..6 {
        let mut forged = result.clone();
        let analysis = &mut forged.analysis.as_mut().unwrap().extra;
        match mutation {
            0 => analysis.get_mut("owners").unwrap()[1]["node_id"] = json!("missing"),
            1 => {
                analysis.get_mut("comment_regions").unwrap()[0]["source_sha256"] =
                    json!("0".repeat(64))
            }
            2 => analysis.get_mut("ownership").unwrap()[0]["selected_owner_ref"] = json!("missing"),
            3 => analysis.get_mut("attachments").unwrap()[0]["owner_id"] = json!("missing"),
            4 => analysis.get_mut("layout_gaps").unwrap()[0]["controller_side"] = json!("after"),
            _ => {
                analysis.insert("comment_regions".into(), json!([]));
            }
        }
        assert!(forged.validate_against(&request).is_err(), "mutation {mutation}");
    }
    let mut future = result.clone();
    future.analysis.as_mut().unwrap().extra.get_mut("owners").unwrap()[0]["future"] = json!(true);
    future.validate_against(&request).unwrap();
    let mut unsupported = request.request().clone();
    let OperationPolicy::Analyze(policy) = &mut unsupported.operation else { panic!() };
    policy.tokens = Some(true);
    let (result, _) = run(unsupported);
    assert!(!result.ok);
    assert!(!result.extra.contains_key("input_parses"));
}

#[test]
fn common_json_diff_compares_complete_bytes_and_native_nested_subjects() {
    let (result, _) = run(request(
        "diff2",
        "json5",
        &["// old\r\n{a:{x:1},b:{x:1},gone:0}", "// new\r\n{a:{x:1},b:{x:2},added:0}"],
    ));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert!(result.output.is_none());
    assert!(result.render_report.is_empty());
    assert_ne!(result.verification.output_reparsed, Some(true));
    assert_eq!(
        result
            .changes
            .iter()
            .map(|c| (c.path.as_deref(), c.classification.as_str()))
            .collect::<Vec<_>>(),
        [
            (None, "edited"),
            (Some(""), "edited"),
            (Some("/added"), "added"),
            (Some("/b"), "edited"),
            (Some("/b/x"), "edited"),
            (Some("/gone"), "deleted")
        ]
    );
    let nested = &result.changes[4];
    assert_eq!(nested.role_states["before"]["owner"]["path"], "/b/x");
    assert_eq!(nested.role_states["before"]["source"]["role"], "before");
    assert_eq!(result.diff.unwrap().extra["document_bytes_compared"], true);
}

#[test]
fn common_json_diff_covers_trivia_only_edits_noops_scalars_and_positional_arrays() {
    for (left, right, count) in [
        ("// old\n{}", "// new\n{}", 1),
        ("{}", "{}\r\n", 1),
        ("1", "2", 2),
        ("[1,2]", "[0,1,2]", 5),
        ("{x:1}", "{x:1}", 0),
    ] {
        let (result, _) = run(request("diff2", "json5", &[left, right]));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.changes.len(), count, "{left:?} -> {right:?}");
        assert_eq!(
            result.verification.consumed_source_roles,
            Some(vec![SourceRole::Before, SourceRole::After])
        );
    }
}

#[test]
fn common_json_diff_rejects_ambiguous_keys_and_unsupported_equivalence() {
    let (result, _) = run(request("diff2", "json", &[r#"{"x":1,"x":2}"#, "{}"]));
    assert!(!result.ok);
    assert!(result.diff.is_none());
    let mut unsupported = request("diff2", "json", &["{}", "{}"]);
    let OperationPolicy::Diff2(policy) = &mut unsupported.operation else { panic!() };
    policy.equivalence = Some(vec!["ignore-whitespace".into()]);
    let (result, _) = run(unsupported);
    assert!(!result.ok);
    assert!(!result.extra.contains_key("input_parses"));
}

#[test]
fn common_json_diff_recomputes_evidence_and_preserves_compatible_unknown_fields() {
    let (result, request) = run(request("diff2", "json", &[r#"{"x":1}"#, r#"{"x":2}"#]));
    assert!(result.ok);
    for mutation in 0..8 {
        let mut forged = result.clone();
        match mutation {
            0 => forged.changes[1].classification = "added".into(),
            1 => {
                forged.changes[1].role_states.get_mut("before").unwrap()["owner"]["sha256"] =
                    json!("0".repeat(64))
            }
            2 => {
                forged.changes.remove(0);
                forged.diff.as_mut().unwrap().change_ids.remove(0);
            }
            3 => {
                forged.extra.get_mut("input_parses").unwrap()[0]["parsed"]["source"]["role"] =
                    json!("after")
            }
            4 => {
                forged.extra.get_mut("input_parses").unwrap()[0]["backend"]["languages"] =
                    json!(["yaml"])
            }
            5 => {
                forged.extra.get_mut("input_parses").unwrap()[0]["parsed"]["nodes"][0]["span"]["range"]
                    ["end_byte"] = json!(99999)
            }
            6 => forged
                .diff
                .as_mut()
                .unwrap()
                .extra
                .insert("document_bytes_compared".into(), json!(false))
                .map(|_| ())
                .unwrap(),
            _ => forged.verification.output_reparsed = Some(true),
        }
        assert!(forged.validate_against(&request).is_err(), "mutation {mutation}");
    }
    let mut extended = result.clone();
    extended.changes[0].extra.insert("future".into(), json!({"passive":true}));
    extended.changes[1].role_states.get_mut("before").unwrap()["owner"]["future"] =
        json!(["retained"]);
    extended.diff.as_mut().unwrap().extra.insert("future".into(), json!(true));
    extended.validate_against(&request).unwrap();
    let roundtrip: OperationResult =
        serde_json::from_value(serde_json::to_value(&extended).unwrap()).unwrap();
    assert_eq!(roundtrip, extended);
}

#[test]
fn common_directional_nested_json_has_replayed_source_evidence() {
    let (result, request) = run(request(
        "merge2",
        "json5",
        &["{x:{added:'é'},arr:[3]}", "// note\r\n{\r\n x:{keep:1},\r\n arr:[1,2]\r\n}"],
    ));
    assert!(result.ok, "{:?}", result.diagnostics);
    // The current source's values and comment stand. What only the
    // incoming one has is added inside the object it belongs to, with a
    // comma copied from the incoming source.
    assert_eq!(result.verification.directional_roles_preserved, Some(true));
    assert_eq!(result.verification.base_participated, None);
    assert_eq!(
        result.output.as_deref(),
        Some("// note\r\n{\r\n x:{added:'é',keep:1},\r\n arr:[1,2]\r\n}")
    );
    assert_eq!(result.render_report["strategy"], "directional-source-plan");
    result.validate_against(&request).unwrap();
    assert!(!result.verification.retained_source_regions.unwrap().is_empty());
}

#[test]
fn common_json_policy_selection_preserves_one_registry_snapshot() {
    for operation in ["diff2", "merge2", "merge3"] {
        let texts = if operation == "merge3" { vec!["{}", "{}", "{}"] } else { vec!["{}", "{}"] };
        let mut input = request(operation, "json", &texts);
        input.parser_selection.backend = None;
        input.parser_selection.preference = vec!["json.common".into()];
        let (result, request) = run(input);
        assert!(result.ok);
        assert_eq!(
            result.profile.parser.as_ref().unwrap().selection_mode.as_deref(),
            Some("policy")
        );
        let snapshot = &result.extra["input_parses"][0]["selection"];
        for parse in result.extra["input_parses"].as_array().unwrap() {
            assert_eq!(parse["selection"]["generation"], snapshot["generation"]);
            assert_eq!(parse["selection"]["digest"], snapshot["digest"]);
        }
        for field in ["generation", "digest"] {
            let changed = if field == "generation" {
                json!(snapshot[field].as_u64().unwrap() + 1)
            } else {
                json!("0".repeat(64))
            };
            let mut forged = result.clone();
            forged.extra.get_mut("input_parses").unwrap()[1]["selection"][field] = changed.clone();
            assert!(forged.validate_against(&request).is_err(), "{operation}: input {field}");
            if operation != "diff2" {
                let mut forged = result.clone();
                forged.extra.get_mut("output_parse").unwrap()["selection"][field] = changed;
                assert!(forged.validate_against(&request).is_err(), "{operation}: output {field}");
            }
        }
    }
}

#[test]
fn common_json_merge_rejects_forged_input_and_output_selection_evidence() {
    for operation in ["merge2", "merge3"] {
        let texts = if operation == "merge2" {
            vec!["{\"add\":1}", "{\"keep\":2}"]
        } else {
            vec!["{\"x\":0}", "{\"x\":0}", "{\"x\":1}"]
        };
        let (result, request) = run(request(operation, "json", &texts));
        assert!(result.ok);
        for mutation in 0..8 {
            let mut forged = result.clone();
            match mutation {
                0 => {
                    forged.extra.get_mut("input_parses").unwrap()[0]["parsed"]["source"]["sha256"] =
                        json!("0".repeat(64))
                }
                1 => {
                    forged.extra.get_mut("input_parses").unwrap()[0]["parsed"]["request_id"] =
                        json!("another-request")
                }
                2 => {
                    forged.extra.get_mut("input_parses").unwrap().as_array_mut().unwrap().pop();
                }
                3 => {
                    forged.extra.get_mut("output_parse").unwrap()["parsed"]["request_id"] =
                        json!("another-request")
                }
                4 => {
                    forged.extra.get_mut("output_parse").unwrap()["selection"]["requested"]["backend_id"] =
                        json!("wrong")
                }
                5 => {
                    forged.extra.get_mut("output_parse").unwrap()["selection"]["candidates"] =
                        json!([])
                }
                6 => {
                    forged.extra.get_mut("output_parse").unwrap()["selection"]["candidates"][0]["available"] =
                        json!(false)
                }
                _ => {
                    forged.extra.get_mut("output_parse").unwrap()["selection"]["candidates"][0]["loadable"] =
                        json!(false)
                }
            }
            assert!(forged.validate_against(&request).is_err(), "{operation}, mutation {mutation}");
        }
    }
}

#[test]
fn common_json_rejects_tampered_render_and_output_parse_evidence() {
    let (result, request) = run(request("merge2", "json", &["{\"add\":1}", "{\n\"keep\":2\n}"]));
    assert!(result.ok);
    for mutation in 0..5 {
        let mut forged = result.clone();
        match mutation {
            0 => {
                forged.render_report.get_mut("source_segments").unwrap()[0]["sha256"] =
                    json!("0".repeat(64))
            }
            1 => forged.output.as_mut().unwrap().push(' '),
            2 => forged.verification.retained_source_regions.as_mut().unwrap().clear(),
            3 => forged.extra.get_mut("output_parse").unwrap()["backend"]["id"] = json!("wrong"),
            _ => {
                forged.render_report.remove("source_segments");
            }
        }
        assert!(forged.validate_against(&request).is_err());
    }
}

#[test]
fn common_merge3_proves_selected_theirs_and_nested_independent_changes() {
    let (selected, _) =
        run(request("merge3", "json", &["{\"x\":1}", "{\"x\":1}", "{\r\n\"x\":2\r\n}"]));
    assert!(selected.ok);
    assert_eq!(selected.output.as_deref(), Some("{\r\n\"x\":2\r\n}"));
    assert_eq!(selected.verification.base_participated, Some(true));
    let (merged, _) = run(request(
        "merge3",
        "json",
        &[r#"{"x":{"a":1,"b":2}}"#, r#"{"x":{"a":3,"b":2}}"#, r#"{"x":{"a":1,"b":4}}"#],
    ));
    assert!(merged.ok, "{:?}", merged.diagnostics);
    assert_eq!(
        serde_json::from_str::<Value>(merged.output.as_ref().unwrap()).unwrap(),
        json!({"x":{"a":3,"b":4}})
    );
}

#[test]
fn duplicate_member_keys_preserve_exact_revisions_and_fail_closed_on_ambiguity() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/json_duplicate_object_keys.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let expected = &fixture["expected"]["rust_tslp"];
    let base = input["base"].as_str().unwrap();
    let ours = input["ours"].as_str().unwrap();
    let theirs = input["theirs"].as_str().unwrap();

    for (operation, texts) in [("analyze", vec![base]), ("diff2", vec![base, ours])] {
        let (result, _) = run(request(operation, "json", &texts));
        assert!(!result.ok, "{operation} should reject ambiguous duplicate owners");
        let portable_diagnostic::DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0]
        else {
            panic!("expected canonical diagnostic")
        };
        assert_eq!(diagnostic.category, PortableCategory::Ambiguity, "{operation}");
        assert_eq!(
            serde_json::to_value(diagnostic.category).unwrap(),
            expected[operation]["diagnostic_category"]
        );
    }

    // A merge pairs a name written twice by occurrence.
    let (result, _) = run(request("merge2", "json", &[ours, base]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), expected["merge2"]["output"].as_str());

    for (texts, key) in
        [([base, base, base], "merge3_exact"), ([base, ours, base], "merge3_one_sided")]
    {
        let (result, _) = run(request("merge3", "json", &texts));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), expected[key]["output"].as_str());
    }

    let (result, _) = run(request("merge3", "json", &[base, ours, theirs]));
    assert!(!result.ok);
    assert!(result.output.is_none());
    assert_eq!(result.conflicts.len(), 1);
    let portable_conflict::ConflictRecord::Canonical(conflict) = &result.conflicts[0] else {
        panic!("expected canonical duplicate-owner conflict")
    };
    assert_eq!(
        conflict.subject.structural_path.as_deref(),
        expected["merge3_conflicting"]["conflict_path"].as_str()
    );
    assert_eq!(conflict.alternatives.len(), 3);
    assert!(conflict.alternatives.iter().all(|alternative| !alternative.regions.is_empty()));
    assert_eq!(
        conflict.classification.extra["kind"],
        expected["merge3_conflicting"]["conflict_category"]
    );
}

#[test]
fn common_conflicts_keep_native_categories_and_real_present_absent_regions() {
    for texts in [
        [r#"{"x":1}"#, r#"{"x":2}"#, r#"{"x":3}"#],
        [r#"{"x":1}"#, "{}", r#"{"x":3}"#],
        ["1", "2", "3"],
    ] {
        let (result, _) = run(request("merge3", "json", &texts));
        assert!(!result.ok);
        assert!(result.output.is_none());
        assert!(!result.conflicts.is_empty());
        let portable_conflict::ConflictRecord::Canonical(conflict) = &result.conflicts[0] else {
            panic!()
        };
        assert!(!conflict.classification.extra["kind"].as_str().unwrap().is_empty());
        assert_eq!(conflict.alternatives.len(), 3);
        for alternative in &conflict.alternatives {
            if alternative.state == portable_conflict::AlternativeState::Absent {
                assert!(alternative.regions.is_empty());
            } else {
                assert!(!alternative.regions.is_empty());
            }
        }
    }
}

#[test]
fn common_json_rejects_invalid_dialects_syntax_and_unimplemented_constraints() {
    for (dialect, texts) in [
        ("json", ["{}", "{"]),
        ("json", ["{}", "// forbidden\n{}"]),
        ("jsonc", ["{}", "{unquoted:1}"]),
    ] {
        let (result, _) = run(request("merge2", dialect, &texts));
        assert!(!result.ok);
        assert!(result.output.is_none());
        assert!(!result.diagnostics.is_empty());
    }
    let mut unsupported = request("merge2", "json", &["{}", "{}"]);
    unsupported.provider_selection.required_capabilities.push("invented".into());
    unsupported.provider_selection.required_capabilities.sort();
    let (result, _) = run(unsupported);
    assert!(!result.ok);
    assert!(!result.extra.contains_key("input_parses"));
}

#[test]
fn exported_facade_routes_json_and_honors_cancellation() {
    register_language_pack_parser("json.common.api".into(), "json".into()).unwrap();
    let limits = ParseLimits {
        max_batch_items: 3,
        max_input_bytes: 100000,
        max_nodes: 10000,
        max_diagnostics: 100,
        timeout_millis: None,
    };
    let control = create_operation_control();
    control.cancel();
    for operation in ["merge2", "diff2", "analyze"] {
        let mut request = request(operation, "json", &["{\"add\":1}", "{}"]);
        request.parser_selection.backend = Some("json.common.api".into());
        assert_eq!(
            execute_operation_controlled(request.clone(), limits.clone(), &control)
                .unwrap_err()
                .code,
            "execution.cancelled"
        );
        assert!(execute_operation(request, limits.clone()).unwrap().ok);
    }
    let mut request = git_request("json", &["{\"x\":0}", "{\"x\":1}", "{\"x\":2}"]);
    request.parser_selection.backend = Some("json.common.api".into());
    assert_eq!(
        execute_operation_controlled(request.clone(), limits.clone(), &control).unwrap_err().code,
        "execution.cancelled"
    );
    let result = execute_operation(request, limits).unwrap();
    assert!(!result.ok);
    assert!(result.conflicted_output.unwrap().contains("<<<<<<< ours"));
    unregister_parser_provider("json.common.api".into()).unwrap();
}

#[test]
fn output_parser_failure_never_exposes_success_or_a_render() {
    struct FailingOutput(LanguagePackProvider);
    impl ParserProvider for FailingOutput {
        fn descriptor(&self) -> &ParserProviderDescriptor {
            self.0.descriptor()
        }
        fn probe(&self, request: &ParserProbeRequest) -> Result<ParserProbeResult, ProviderFault> {
            self.0.probe(request)
        }
        fn parse_batch(
            &self,
            requests: Vec<ParseRequest>,
            context: &ExecutionContext,
        ) -> Result<Vec<ParseOutput>, ProviderFault> {
            if requests.iter().any(|request| request.source.descriptor.role == SourceRole::Output) {
                return Err(ProviderFault {
                    code: "test.output_refused".into(),
                    message: "private parser exception".into(),
                });
            }
            self.0.parse_batch(requests, context)
        }
    }
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(FailingOutput(
            LanguagePackProvider::new("json.common".into(), "json".into()).unwrap(),
        )))
        .unwrap();
    let context = ExecutionContext {
        cancelled: Arc::new(AtomicBool::new(false)),
        deadline: None,
        max_batch_items: 3,
        max_input_bytes: 10000,
        max_nodes: 1000,
        max_diagnostics: 20,
    };
    for operation in ["merge2", "merge3"] {
        let texts = if operation == "merge2" { vec!["{}", "{}"] } else { vec!["{}", "{}", "{}"] };
        let request = request(operation, "json", &texts).validate(10000, |_, _| panic!()).unwrap();
        let result = native_operation::execute_native_operation(
            &request,
            &registry.snapshot().unwrap(),
            &context,
        )
        .unwrap();
        assert!(!result.ok);
        assert!(result.output.is_none());
        assert!(result.render_report.is_empty());
        let portable_diagnostic::DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0]
        else {
            panic!()
        };
        assert_eq!(diagnostic.origin.native_code.as_deref(), Some("test.output_refused"));
        assert!(!diagnostic.message.contains("private"));
        result.validate_against(&request).unwrap();
    }
}

#[test]
fn common_strict_json_comments_are_parse_errors_of_their_role() {
    for (operation, texts, role) in [
        ("analyze", ["{\n  // note\n  \"a\": 1\n}\n", ""], "source"),
        ("merge2", ["{\"a\": 1}\n", "{\n  // note\n  \"b\": 2\n}\n"], "current"),
        ("merge2", ["/* note */ {\"a\": 1}\n", "{\"b\": 2}\n"], "incoming"),
    ] {
        let (result, _) = run(request(operation, "json", &texts));
        assert!(!result.ok, "{operation} {role}");
        assert!(result.output.is_none());
        let diagnostic = serde_json::to_value(&result.diagnostics[0]).unwrap();
        let diagnostic = diagnostic.get("canonical").unwrap_or(&diagnostic);
        assert_eq!(diagnostic["category"], "parse_error", "{diagnostic}");
        assert_eq!(diagnostic["code"], "json.strict_comment_rejected");
        assert_eq!(diagnostic["source_refs"][0]["role"], role);
    }
    // JSONC keeps accepting the same comment.
    let (result, _) =
        run(request("merge2", "jsonc", &["{\"a\": 1}\n", "{\n  // note\n  \"b\": 2\n}\n"]));
    assert!(result.ok, "{:?}", result.diagnostics);
}

/// A three-way merge does not fail on what its dialect refuses: the files
/// are merged as text, and a warning names the source and the reason.
#[test]
fn common_merge3_of_a_refused_dialect_is_text_with_a_warning() {
    for (dialect, texts, code, expected) in [
        (
            "json",
            [
                "{\n  \"a\": 1,\n  \"m\": 0,\n  \"n\": 0,\n  \"b\": 1\n}\n",
                "{\n  // note\n  \"a\": 2,\n  \"m\": 0,\n  \"n\": 0,\n  \"b\": 1\n}\n",
                "{\n  \"a\": 1,\n  \"m\": 0,\n  \"n\": 0,\n  \"b\": 2\n}\n",
            ],
            "json.strict_comment_rejected",
            "{\n  // note\n  \"a\": 2,\n  \"m\": 0,\n  \"n\": 0,\n  \"b\": 2\n}\n",
        ),
        (
            "jsonc",
            [
                "{\n  a: 1,\n  m: 0,\n  n: 0,\n  b: 1\n}\n",
                "{\n  a: 2,\n  m: 0,\n  n: 0,\n  b: 1\n}\n",
                "{\n  a: 1,\n  m: 0,\n  n: 0,\n  b: 2\n}\n",
            ],
            "json.dialect_rejected",
            "{\n  a: 2,\n  m: 0,\n  n: 0,\n  b: 2\n}\n",
        ),
    ] {
        let (result, _) = run(request("merge3", dialect, &texts));
        assert!(result.ok, "{dialect} {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected));
        assert_eq!(result.render_report["strategy"], "text-source-plan");
        assert_eq!(result.verification.output_reparsed, Some(false));
        let diagnostic = serde_json::to_value(&result.diagnostics[0]).unwrap();
        let diagnostic = diagnostic.get("canonical").unwrap_or(&diagnostic);
        assert_eq!(diagnostic["code"], code);
        assert_eq!(diagnostic["severity"], "warning");
        assert_eq!(diagnostic["blocking"], false);
    }
}

/// The value a fixture assertion names: `a.b[0].c`, or `a[key]`.
fn fixture_field<'a>(result: &'a Value, field: &str) -> &'a Value {
    let mut value = result;
    for part in field.split('.') {
        let (name, index) = match part.split_once('[') {
            Some((name, index)) => (name, Some(index.trim_end_matches(']'))),
            None => (part, None),
        };
        // A binding shows a canonical record under that name; here it is the
        // record itself.
        if name != "canonical" || !value[name].is_null() {
            value = &value[name];
        }
        if let Some(index) = index {
            value = match index.parse::<usize>() {
                Ok(index) => &value[index],
                Err(_) => &value[index],
            };
        }
    }
    value
}

/// The assertions the bindings' generated tests make from the shared JSON
/// and Git fixtures hold in the kernel.
#[test]
fn json_shared_fixture_assertions_hold_for_merges() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/polyglot/typed-core");
    let mut checked = 0;
    let mut failures = Vec::new();
    let mut names = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect::<Vec<_>>();
    names.sort();
    for path in names {
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let (operation, git) = match fixture["call"].as_str() {
            Some("json_common_merge2") => ("merge2", false),
            Some("json_common_merge3") => ("merge3", false),
            Some("git_common_merge3") => ("merge3", true),
            _ => continue,
        };
        let name = fixture["id"].as_str().unwrap().to_string();
        let input = &fixture["input"];
        let roles: &[&str] = if operation == "merge2" {
            &["incoming", "current"]
        } else {
            &["base", "ours", "theirs"]
        };
        let texts: Vec<&str> = roles.iter().map(|role| input[*role].as_str().unwrap()).collect();
        let dialect = input["dialect"].as_str().unwrap_or("json");
        let mut wire =
            if git { git_request(dialect, &texts) } else { request(operation, dialect, &texts) };
        if let OperationPolicy::Merge3(policy) = &mut wire.operation {
            policy.conflict_marker_size = input["marker_size"].as_u64();
            if let Some(label) = input["ours_label"].as_str() {
                policy.labels = Some([("ours".into(), label.into())].into());
            }
        }
        let (result, _) = run(wire);
        let result = serde_json::to_value(&result).unwrap();
        for assertion in fixture["assertions"].as_array().unwrap() {
            let field = assertion["field"].as_str().unwrap();
            let actual = fixture_field(&result, field);
            let expected = &assertion["value"];
            let holds = match assertion["type"].as_str().unwrap() {
                "equals" => actual == expected,
                "contains" => {
                    actual.as_str().is_some_and(|text| text.contains(expected.as_str().unwrap()))
                }
                "count_equals" => {
                    actual.as_array().map(|items| items.len() as u64) == expected.as_u64()
                }
                other => panic!("{name}: unknown assertion type {other}"),
            };
            if !holds {
                failures.push(format!("{name}: {field} is {actual}, expected {assertion}"));
            }
        }
        checked += 1;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(checked >= 17, "{checked} fixtures checked");
}

#[test]
fn common_directional_json_copies_what_the_template_adds() {
    for (incoming, current, expected) in [
        (
            "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
            "{\n  \"a\": 3\n}\n",
            "{\n  \"a\": 3,\n  \"b\": 2\n}\n",
        ),
        // What is added is copied, indentation and all.
        (
            "{\n  \"a\": 1,\n  \"b\": 2\n}\n",
            "{\n    \"a\": 5\n}\n",
            "{\n    \"a\": 5,\n  \"b\": 2\n}\n",
        ),
        (
            "{\"x\":{\"add\":2},\"y\":0}",
            "{\"x\":{\"keep\":1}}",
            "{\"x\":{\"add\":2,\"keep\":1},\"y\":0}",
        ),
    ] {
        let (result, _) = run(request("merge2", "json", &[incoming, current]));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected));
    }
    // Neither source has a comma to copy: the member that gains a sibling
    // gains the separator its group declares, and the report says it was
    // written, not copied.
    let (result, validated) =
        run(request("merge2", "json", &["{\"x\":{\"add\":2}}", "{\"x\":{\"keep\":1}}"]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("{\"x\":{\"add\":2,\"keep\":1}}"));
    assert!(result.verification.extra.get("floor").is_none_or(Value::is_null));
    let segments = result.render_report["source_segments"].as_array().unwrap();
    let written: Vec<_> =
        segments.iter().filter(|segment| segment.get("written").is_some()).collect();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["written"], ",");
    assert_eq!(written[0]["source_range"]["start_byte"], written[0]["source_range"]["end_byte"]);
    assert_eq!(
        result.verification.retained_source_regions.as_ref().unwrap().len(),
        segments.len() - 1
    );
    // Only a separator the profile declares may be written.
    let mut forged = result.clone();
    let at = segments.iter().position(|segment| segment.get("written").is_some()).unwrap();
    forged.render_report.get_mut("source_segments").unwrap()[at]["written"] = json!(";");
    forged.render_report.get_mut("source_segments").unwrap()[at]["sha256"] =
        json!("41b805ea7ac014e23556e98bb374702a08344268f92489a02f0880849394a1e4");
    *forged.output.as_mut().unwrap() = "{\"x\":{\"add\":2;\"keep\":1}}".into();
    assert!(forged.validate_against(&validated).is_err());
    // Both sides of a merge3 add the first member of an object, and no
    // revision has a comma.
    let (result, _) =
        run(request("merge3", "json", &["{\"o\":{}}", "{\"o\":{\"a\":1}}", "{\"o\":{\"b\":2}}"]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("{\"o\":{\"a\":1,\"b\":2}}"));
    assert_eq!(result.render_report["strategy"], "source-plan");
    // A current source the parser rejects stops a directional merge.
    let (result, _) = run(request("merge2", "json", &["{\"a\": 1}\n", "{\"a\": 1,}\n"]));
    assert!(!result.ok && result.output.is_none());
    let diagnostic = serde_json::to_value(&result.diagnostics[0]).unwrap();
    let diagnostic = diagnostic.get("canonical").unwrap_or(&diagnostic);
    assert_eq!(diagnostic["category"], "parse_error");
}

#[test]
fn compact_jsonc_keeps_the_last_members_comment_when_it_gains_a_sibling() {
    let (result, _) = run(request(
        "merge2",
        "jsonc",
        &[r#"{"config":{"keep":9,"add":2}}"#, r#"{"config":{"keep":9 /* keep inline */}}"#],
    ));

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some(r#"{"config":{"keep":9, /* keep inline */"add":2}}"#),
    );
    assert_eq!(result.verification.output_reparsed, Some(true));
}

#[test]
fn common_directional_json_honors_preference_and_add_template_only_nodes() {
    let mut prefer = request(
        "merge2",
        "json",
        &["{\n  \"a\": 1,\n  \"b\": 2\n}\n", "{\n  \"a\": 5,\n  \"c\": 3\n}\n"],
    );
    if let OperationPolicy::Merge2(ref mut policy) = prefer.operation {
        policy.preference = Some("template".into());
        policy.add_template_only_nodes = Some(false);
    }
    let (result, _) = run(prefer);
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("{\n  \"a\": 1,\n  \"c\": 3\n}\n"));
}
