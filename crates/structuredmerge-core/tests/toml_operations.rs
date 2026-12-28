//! `kernel.toml.document.v1`: TOML merges by the recursive walk.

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
    serde_json::from_value(json!({"schema":OPERATION_SCHEMA,"request_id":"toml-common",
        "operation":operation,"sources":sources,"extensions":[],"metadata":{},
        "provider_selection":{"provider_id":"kernel.toml","family":"toml","dialect":"toml",
            "profile_id":"kernel.toml.document.v1","required_capabilities":[operation]},
        "parser_selection":{"backend":"toml.common","preference":[],"required_capabilities":[]},
        "policy":match operation {"analyze" => json!({}), "diff2" => json!({}),
            "merge2" => json!({"directional_merge":"template-into-current","render_policy":"source-preserving"}), _ => json!({"render_policy":"source-preserving"})}
    })).unwrap()
}

fn run(input: OperationRequest) -> (OperationResult, ValidatedOperationRequest) {
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(LanguagePackProvider::new("toml.common".into(), "toml".into()).unwrap()))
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

/// The assertions the bindings' generated tests make from the shared TOML
/// fixtures hold in the kernel.
#[test]
fn toml_shared_fixture_assertions_hold() {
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
            Some("toml_common_merge2") => ("merge2", &["incoming", "current"]),
            Some("toml_common_merge3") => ("merge3", &["base", "ours", "theirs"]),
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
    assert!(checked >= 14, "{checked} fixtures checked");
}

#[test]
fn toml_merges_are_source_plans_of_input_bytes() {
    let (result, _) =
        run(request("merge3", &["[a]\nx = 1\n", "[a]\nx = 1\ny = 2\n", "[a]\nx = 1\nz = 3\n"]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.render_report["producer"], "kernel.toml");
    assert_eq!(result.extra["output_parse"]["parsed"]["source"]["role"], "output");
    assert!(!result.verification.retained_source_regions.as_ref().unwrap().is_empty());
}

#[test]
fn toml_merge_writes_a_comma_between_the_first_inline_table_pairs() {
    let (result, _) = run(request("merge3", &["t = {}\n", "t = { a = 1 }\n", "t = { b = 2 }\n"]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("t = { a = 1,b = 2 }\n"));
    let segments = result.render_report["source_segments"].as_array().unwrap();
    let written: Vec<_> = segments.iter().filter_map(|segment| segment.get("written")).collect();
    assert_eq!(written, vec![&json!(",")]);
}

#[test]
fn toml_input_the_parser_rejects_is_merged_as_text_with_a_warning() {
    let (result, _) =
        run(request("merge3", &["[a\nx = 1\ny = 1\n", "[a\nx = 2\ny = 1\n", "[a\nx = 1\ny = 2\n"]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("[a\nx = 2\ny = 2\n"));
    assert_eq!(code(&result), "parse.rejected_merged_as_text");
}

#[test]
fn toml_declares_merges_only() {
    for (operation, texts) in [("analyze", vec!["x = 1\n"]), ("diff2", vec!["x = 1\n", "x = 2\n"])]
    {
        let (result, _) = run(request(operation, &texts));
        assert!(!result.ok);
        assert_eq!(code(&result), "operation.unsupported_requirements");
    }
}

#[test]
fn a_conflict_review_uses_the_callers_markers() {
    let mut labelled = request("merge3", &["x = 1\n", "x = 2\n", "x = 3\n"]);
    let OperationPolicy::Merge3(policy) = &mut labelled.operation else { panic!() };
    policy.conflict_marker_size = Some(9);
    policy.labels = Some([("ours".into(), "local".into())].into());
    let (result, _) = run(labelled.clone());
    assert_eq!(
        result.conflicted_output.as_deref(),
        Some(concat!(
            "<<<<<<<<< local\nx = 2\n||||||||| base\nx = 1\n=========\nx = 3\n",
            ">>>>>>>>> theirs\n"
        ))
    );
    let OperationPolicy::Merge3(policy) = &mut labelled.operation else { panic!() };
    policy.conflict_marker_size = Some(0);
    let (result, _) = run(labelled);
    assert_eq!(code(&result), "operation.unsupported_requirements");
}

#[test]
fn toml_merge2_rejects_duplicate_definitions_even_when_the_grammar_parses_them() {
    for duplicate in [
        "name = 'first'\n\"name\" = 'second'\n",
        "[package]\nname = 'first'\n\n[package]\nversion = '1'\n",
        "name = 'first'\n\n[name]\nvalue = 'second'\n",
        "name = 'first'\nname.value = 'second'\n",
        "name.value = 'first'\nname = 'second'\n",
        "name.value = 1\n[name]\nother = 2\n",
        "name.value = 1\n[[name]]\nother = 2\n",
        "[name.detail]\nother = 2\n[[name]]\nvalue = 1\n",
        "[[outer]]\n[outer.inner.detail]\nother = 2\n[[outer.inner]]\nvalue = 1\n",
        "name = { value = 'first' }\n\n[name.detail]\nfoo = 'second'\n",
    ] {
        let (result, _) = run(request("merge2", &[duplicate, "existing = true\n"]));
        assert!(!result.ok, "{duplicate:?}: {:?}", result.output);
        assert!(result.output.is_none());
        let Some(DiagnosticRecord::Canonical(diagnostic)) = result.diagnostics.first() else {
            panic!("expected a TOML diagnostic for {duplicate:?}");
        };
        assert_eq!(diagnostic.code, "toml.conflicting_definition");
        assert_eq!(diagnostic.source_refs[0].role, SourceRole::Incoming);
    }
}

#[test]
fn toml_allows_one_nested_table_per_array_instance() {
    for text in [
        "[[bin]]\nname = 'a'\n[bin.meta]\nrelease = false\n\n[[bin]]\nname = 'b'\n[bin.meta]\nrelease = true\n",
        "[[outer]]\n[outer.inner.detail]\nother = 2\n[[outer]]\n[[outer.inner]]\nvalue = 1\n",
    ] {
        let (result, _) = run(request("merge2", &[text, text]));
        assert!(result.ok, "{:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(text));
    }
}

#[test]
fn toml_merge2_keeps_the_destination_when_definition_kinds_clash() {
    let value = "name = 'value'\n";
    let table = "[name]\nvalue = 'table'\n";
    let tables = "[[\"name\"]]\nvalue = 'table array'\n";
    for (incoming, current) in [
        (value, table),
        (table, value),
        (value, tables),
        (tables, value),
        (table, tables),
        (tables, table),
    ] {
        let incoming = format!("added = true\n{incoming}");
        let (result, _) = run(request("merge2", &[&incoming, current]));
        assert!(result.ok, "{incoming:?} into {current:?}: {:?}", result.diagnostics);
        let expected = format!("added = true\n{current}");
        assert_eq!(result.output.as_deref(), Some(expected.as_str()));
    }
}

#[test]
fn toml_does_not_treat_quoted_dots_as_scope_boundaries() {
    let text = "name = 'first'\n\"name.value\" = 'second'\n";
    let (result, _) = run(request("merge2", &[text, text]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(text));
}

#[test]
fn toml_allows_a_new_subtable_below_a_dotted_key_prefix() {
    let text = "name.value = 1\n[name.detail]\nother = 2\n";
    let (result, _) = run(request("merge2", &[text, text]));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(text));
}
