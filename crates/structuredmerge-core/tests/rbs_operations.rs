//! `kernel.rbs.declarations.v1`: RBS merges by the recursive walk.

use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
use structuredmerge_core::*;
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*};

fn request(operation: &str, texts: &[&str]) -> OperationRequest {
    let roles: &[&str] = match operation {
        "analyze" => &["source"],
        "diff2" => &["before", "after"],
        "merge2" => &["incoming", "current"],
        _ => &["base", "ours", "theirs"],
    };
    let sources: serde_json::Map<_, _> = roles
        .iter()
        .zip(texts)
        .map(|(role, text)| {
            let source = source_input(
                role.to_string(),
                serde_json::from_value(json!(role)).unwrap(),
                SourceEncoding::Utf8,
                text.as_bytes().to_vec(),
            )
            .unwrap();
            (
                role.to_string(),
                json!({"source_id":role,"role":role,"content":text,"encoding":"utf-8",
            "byte_length":source.descriptor.byte_length,"sha256":source.descriptor.sha256}),
            )
        })
        .collect();
    serde_json::from_value(json!({"schema":OPERATION_SCHEMA,"request_id":"rbs-common",
        "operation":operation,"sources":sources,"extensions":[],"metadata":{},
        "provider_selection":{"provider_id":"kernel.rbs","family":"rbs","dialect":"rbs",
            "profile_id":"kernel.rbs.declarations.v1","required_capabilities":[operation]},
        "parser_selection":{"backend":"rbs.common","preference":[],"required_capabilities":[]},
        "policy":match operation {"analyze" => json!({}), "diff2" => json!({}),
            "merge2" => json!({"directional_merge":"template-into-current","render_policy":"source-preserving"}), _ => json!({"render_policy":"source-preserving"})}
    })).unwrap()
}

fn run(input: OperationRequest) -> (OperationResult, ValidatedOperationRequest) {
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(LanguagePackProvider::new("rbs.common".into(), "rbs".into()).unwrap()))
        .unwrap();
    let context = ExecutionContext {
        cancelled: Arc::new(AtomicBool::new(false)),
        deadline: None,
        max_batch_items: 3,
        max_input_bytes: 100000,
        max_nodes: 10000,
        max_diagnostics: 100,
    };
    let input = input.validate(100000, |_, _| panic!()).unwrap();
    let result =
        native_operation::execute_native_operation(&input, &registry.snapshot().unwrap(), &context)
            .unwrap();
    // A conflict result is vouched for by its executor, never by itself.
    let evidence = portable_conflict::ConflictEvidence {
        decisions: (0..result.conflicts.len())
            .map(|index| format!("decision.conflict.{index}"))
            .collect(),
        ..Default::default()
    };
    result.validate_with_conflict_evidence(&input, &evidence).unwrap();
    (result, input)
}

fn code(result: &OperationResult) -> &str {
    let DiagnosticRecord::Canonical(diagnostic) = &result.diagnostics[0] else { panic!() };
    &diagnostic.code
}

fn fixture_field<'a>(result: &'a Value, field: &str) -> &'a Value {
    let mut value = result;
    for part in field.split('.') {
        let (name, index) = match part.split_once('[') {
            Some((name, index)) => (name, Some(index.trim_end_matches(']'))),
            None => (part, None),
        };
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

/// The assertions the bindings' generated tests make from the shared RBS
/// fixtures hold in the kernel.
#[test]
fn rbs_shared_fixture_assertions_hold() {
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
        let (operation, roles): (&str, &[&str]) = match fixture["call"].as_str() {
            Some("rbs_common_merge2") => ("merge2", &["incoming", "current"]),
            Some("rbs_common_merge3") => ("merge3", &["base", "ours", "theirs"]),
            _ => continue,
        };
        let name = fixture["id"].as_str().unwrap().to_string();
        let texts: Vec<&str> =
            roles.iter().map(|role| fixture["input"][*role].as_str().unwrap()).collect();
        let (result, _) = run(request(operation, &texts));
        let result = serde_json::to_value(&result).unwrap();
        for assertion in fixture["assertions"].as_array().unwrap() {
            let field = assertion["field"].as_str().unwrap();
            let actual = fixture_field(&result, field);
            let expected = &assertion["value"];
            let holds = match assertion["type"].as_str().unwrap() {
                "equals" => actual == expected,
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
    assert!(checked >= 9, "{checked} fixtures checked");
}

#[test]
fn rbs_merges_are_source_plans_of_input_bytes() {
    let (result, _) = run(request(
        "merge3",
        &[
            "class A\n  def a: () -> void\nend\n",
            "class A\n  def a: () -> void\n  def b: () -> void\nend\n",
            "class A\n  def a: () -> void\n  def c: () -> void\nend\n",
        ],
    ));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some("class A\n  def a: () -> void\n  def b: () -> void\n  def c: () -> void\nend\n")
    );
    assert_eq!(result.render_report["producer"], "kernel.rbs");
    assert_eq!(result.extra["output_parse"]["parsed"]["source"]["role"], "output");
}

#[test]
fn rbs_template_can_fill_the_empty_body_of_a_class() {
    let template = "class A[T] < B[T]\n  def first: () -> T\nend\n";
    let destination = "# current class\nclass A[T] < B[T]\nend # current terminator\n";
    let (result, _) = run(request("merge2", &[template, destination]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some(
            "# current class\nclass A[T] < B[T]\n  def first: () -> T\nend # current terminator\n"
        )
    );
    assert_eq!(result.verification.directional_roles_preserved, Some(true));
    assert_eq!(result.verification.output_reparsed, Some(true));
}

#[test]
fn rbs_declares_merges_only() {
    for (operation, texts) in
        [("analyze", vec!["class A\nend\n"]), ("diff2", vec!["class A\nend\n", "class B\nend\n"])]
    {
        let (result, _) = run(request(operation, &texts));
        assert!(!result.ok);
        assert_eq!(code(&result), "operation.unsupported_requirements");
    }
}

#[test]
fn rbs_rejects_broken_inline_mode_syntax() {
    let (merge2, _) = run(request("merge2", &["class Api\nend\n", "class Broken\n"]));
    assert!(!merge2.ok);
    assert_eq!(code(&merge2), "rbs.inline_mode_rejected");

    let (merge3, _) =
        run(request("merge3", &["class Api\nend\n", "class Broken\n", "class Api\nend\n"]));
    assert!(merge3.ok, "{:?}", merge3.diagnostics);
    assert_eq!(code(&merge3), "rbs.inline_mode_rejected");
    assert_eq!(merge3.render_report["strategy"], "text-source-plan");
}
