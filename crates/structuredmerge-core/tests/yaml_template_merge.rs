use serde_json::Value;
use std::{fs, path::PathBuf};
use structuredmerge_core::*;

fn fixture(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/yaml/slice-99-merge")
        .join(name);
    serde_json::from_str(&fs::read_to_string(path).expect("fixture should be readable"))
        .expect("fixture should be valid json")
}

fn limits() -> ParseLimits {
    ParseLimits {
        max_batch_items: 3,
        max_input_bytes: 1 << 20,
        max_nodes: 100_000,
        max_diagnostics: 100,
        timeout_millis: None,
    }
}

fn merge(fixture: &Value, limits: ParseLimits) -> Result<YamlTemplateMergeResult, CoreError> {
    merge_yaml_template(
        fixture["template"].as_str().unwrap().into(),
        fixture["destination"].as_str().unwrap().into(),
        limits,
    )
}

fn categories(result: &YamlTemplateMergeResult) -> Vec<Value> {
    result
        .diagnostics
        .iter()
        .map(|diagnostic| serde_json::to_value(diagnostic).unwrap())
        .map(|value| serde_json::json!({"severity": value["severity"], "category": value["category"]}))
        .collect()
}

#[test]
fn merges_the_slice_99_mapping_fixture() {
    let fixture = fixture("mapping-merge.json");
    let result = merge(&fixture, limits()).unwrap();

    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn reports_the_slice_99_invalid_inputs_by_side() {
    for name in ["invalid-template.json", "invalid-destination.json"] {
        let fixture = fixture(name);
        let result = merge(&fixture, limits()).unwrap();

        assert_eq!(result.ok, fixture["expected"]["ok"].as_bool().unwrap(), "{name}");
        assert_eq!(result.output, None, "{name}");
        assert_eq!(
            categories(&result),
            fixture["expected"]["diagnostics"].as_array().unwrap().clone(),
            "{name}"
        );
    }
}

#[test]
fn rejects_input_over_the_byte_limit() {
    let fixture = fixture("mapping-merge.json");
    let error = merge(&fixture, ParseLimits { max_input_bytes: 8, ..limits() }).unwrap_err();

    assert_eq!(error.code, "resource.limit");
}

#[test]
fn yaml_merge2_honors_preference_and_add_template_only_nodes() {
    let incoming = "a: 1\nb: 2\n";
    let current = "a: 5\nc: 3\n";
    let source = |role: &str, text: &str| {
        let doc = source_input(
            role.into(),
            serde_json::from_value(serde_json::json!(role)).unwrap(),
            SourceEncoding::Utf8,
            text.as_bytes().to_vec(),
        )
        .unwrap();
        serde_json::json!({
            "source_id": role,
            "role": role,
            "content": text,
            "encoding": "utf-8",
            "byte_length": doc.descriptor.byte_length,
            "sha256": doc.descriptor.sha256,
        })
    };
    let request: OperationRequest = serde_json::from_value(serde_json::json!({
        "schema": OPERATION_SCHEMA,
        "request_id": "yaml-options",
        "operation": "merge2",
        "sources": {
            "incoming": source("incoming", incoming),
            "current": source("current", current),
        },
        "extensions": [],
        "metadata": {},
        "provider_selection": {
            "provider_id": "kernel.yaml.document",
            "family": "yaml",
            "dialect": "yaml",
            "profile_id": "kernel.yaml.document.v1",
            "required_capabilities": ["merge2"],
        },
        "parser_selection": {
            "backend": "yaml.common",
            "preference": [],
            "required_capabilities": [],
        },
        "policy": {
            "directional_merge": "template-into-current",
            "render_policy": "source-preserving",
            "preference": "template",
            "add_template_only_nodes": false,
        },
    }))
    .unwrap();
    let registry = tree_haver::service::ParserRegistry::default();
    registry
        .register(std::sync::Arc::new(
            tree_haver::language_pack_provider::LanguagePackProvider::new(
                "yaml.common".into(),
                "yaml".into(),
            )
            .unwrap(),
        ))
        .unwrap();
    let context = tree_haver::service::ExecutionContext {
        cancelled: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        deadline: None,
        max_batch_items: 3,
        max_input_bytes: 100_000,
        max_nodes: 10_000,
        max_diagnostics: 100,
    };
    let validated = request.validate(100_000, |_, _| panic!()).unwrap();
    let result = native_operation::execute_native_operation(
        &validated,
        &registry.snapshot().unwrap(),
        &context,
    )
    .unwrap();
    result.validate_against(&validated).unwrap();
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("a: 1\nc: 3\n"));
}
