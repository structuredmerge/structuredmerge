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
