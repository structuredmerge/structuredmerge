use structuredmerge_core::*;

#[test]
fn process_source_replays_the_shared_process_baseline_fixture() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/diagnostics/slice-100-tree-haver-process-baseline/process-typescript.json"
    ))
    .unwrap();
    let report = process_source(
        fixture["request"]["source"].as_str().unwrap().into(),
        fixture["request"]["language"].as_str().unwrap().into(),
    );
    assert!(report.ok, "{:?}", report.diagnostics);
    assert_eq!(report.language, fixture["expected"]["language"]);
    let structure: Vec<_> = report
        .structure
        .iter()
        .map(|item| serde_json::json!({"kind": item.kind, "name": item.name}))
        .collect();
    assert_eq!(serde_json::Value::Array(structure), fixture["expected"]["structure"]);
    let imports: Vec<_> = report
        .imports
        .iter()
        .map(|item| serde_json::json!({"source": item.source, "items": item.items}))
        .collect();
    assert_eq!(serde_json::Value::Array(imports), fixture["expected"]["imports"]);
    assert!(report.imports.iter().all(|item| item.source_kind == "module"));
    assert_eq!(report.imports[0].span.start_byte, 0);
}

#[test]
fn process_source_fails_closed_for_unknown_languages() {
    let report = process_source("x".into(), "no-such-language".into());
    assert!(!report.ok);
    assert!(report.imports.is_empty() && report.structure.is_empty());
    assert!(!report.diagnostics.is_empty());
}
