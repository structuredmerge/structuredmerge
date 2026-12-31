//! Every family with lists holds to one contract for the items a two-way
//! merge adds: `polyglot/ast-merge/two_way_list_items.json`.

use serde_json::{Value, json};
use std::sync::{Arc, atomic::AtomicBool};
use structuredmerge_core::*;
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*};

struct Family {
    name: &'static str,
    provider: &'static str,
    profile: &'static str,
    /// Whether its merges take `preference: template`.
    prefers: bool,
    write: fn(&[&str], bool) -> String,
}

fn quoted(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| format!("\"{item}\"")).collect()
}

fn bracketed(items: &[&str], lines: bool, indent: &str, last: &str) -> String {
    let items = quoted(items);
    if !lines || items.is_empty() {
        return format!("[{}]", items.join(", "));
    }
    let separator = format!(",\n{indent}  ");
    format!("[\n{indent}  {}{last}\n{indent}]", items.join(&separator))
}

const FAMILIES: [Family; 4] = [
    Family {
        name: "yaml",
        provider: "kernel.yaml.document",
        profile: "kernel.yaml.document.v1",
        prefers: true,
        write: |items, lines| {
            if !lines || items.is_empty() {
                return format!("list: {}\n", bracketed(items, false, "", ""));
            }
            let items =
                quoted(items).iter().map(|item| format!("  - {item}\n")).collect::<String>();
            format!("list:\n{items}")
        },
    },
    Family {
        name: "json",
        provider: "kernel.json",
        profile: "kernel.json.nested.v1",
        prefers: true,
        write: |items, lines| {
            format!("{{\n  \"list\": {}\n}}\n", bracketed(items, lines, "  ", ""))
        },
    },
    Family {
        name: "toml",
        provider: "kernel.toml",
        profile: "kernel.toml.document.v1",
        prefers: false,
        write: |items, lines| format!("list = {}\n", bracketed(items, lines, "", ",")),
    },
    Family {
        name: "ruby",
        provider: "kernel.ruby",
        profile: "kernel.ruby.statements.v1",
        prefers: true,
        write: |items, lines| format!("LIST = {}\n", bracketed(items, lines, "", "")),
    },
];

fn merge(family: &Family, template: &str, destination: &str, preference: &str) -> OperationResult {
    let source = |role: &str, content: &str| {
        let role_value = serde_json::from_value(json!(role)).unwrap();
        let bytes = content.as_bytes().to_vec();
        let input = source_input(role.into(), role_value, SourceEncoding::Utf8, bytes).unwrap();
        json!({"source_id": role, "role": role, "content": content, "encoding": "utf-8",
            "byte_length": input.descriptor.byte_length, "sha256": input.descriptor.sha256})
    };
    let mut policy = json!({
        "render_policy": "source-preserving",
        "directional_merge": "template-into-current",
    });
    if family.prefers {
        policy["preference"] = json!(preference);
    }
    let request: OperationRequest = serde_json::from_value(json!({
        "schema": OPERATION_SCHEMA, "request_id": "list-items", "operation": "merge2",
        "sources": {"incoming": source("incoming", template), "current": source("current", destination)},
        "extensions": [], "metadata": {},
        "provider_selection": {"provider_id": family.provider, "family": family.name,
            "dialect": family.name, "profile_id": family.profile, "required_capabilities": ["merge2"]},
        "parser_selection": {"backend": "lists", "preference": [], "required_capabilities": []},
        "policy": policy,
    }))
    .unwrap();
    let registry = ParserRegistry::default();
    let parser = LanguagePackProvider::new("lists".into(), family.name.into()).unwrap();
    registry.register(Arc::new(parser)).unwrap();
    let context = ExecutionContext {
        cancelled: Arc::new(AtomicBool::new(false)),
        deadline: None,
        max_batch_items: 3,
        max_input_bytes: 1 << 20,
        max_nodes: 100_000,
        max_diagnostics: 100,
    };
    let request = request.validate(1 << 20, |_, _| unreachable!()).unwrap();
    native_operation::execute_native_operation(&request, &registry.snapshot().unwrap(), &context)
        .unwrap()
}

#[test]
fn every_family_adds_the_same_items_of_a_templates_list() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../fixtures/polyglot/ast-merge/two_way_list_items.json"
    );
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    let mut wrong = Vec::new();
    for case in cases {
        let list = |name: &str| {
            let items = case[name].as_array().unwrap();
            items.iter().map(|item| item.as_str().unwrap()).collect::<Vec<_>>()
        };
        for family in &FAMILIES {
            for lines in [false, true] {
                // An empty list has one form: `[]`, on one line.
                if lines && list("destination").is_empty() {
                    continue;
                }
                for preference in ["destination", "template"] {
                    if preference == "template" && !family.prefers {
                        continue;
                    }
                    let write = |name: &str| (family.write)(&list(name), lines);
                    let result =
                        merge(family, &write("template"), &write("destination"), preference);
                    let expected = write(&format!("{preference}_preferred"));
                    if !result.ok
                        || !result.diagnostics.is_empty()
                        || result.output.as_deref() != Some(expected.as_str())
                    {
                        wrong.push(format!(
                            "{} {} lines={lines} {preference}: {:?}, not {expected:?}",
                            case["id"], family.name, result.output
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_added_item_takes_the_layout_of_the_destinations_list() {
    for family in FAMILIES.iter().filter(|family| family.name != "yaml") {
        let write = |items: &[&str], lines: bool| (family.write)(items, lines);
        for lines in [false, true] {
            let result =
                merge(family, &write(&["a", "b"], !lines), &write(&["a"], lines), "destination");
            let mut expected = write(&["a", "b"], lines);
            if !lines {
                // The separator is the template's, which no space follows.
                expected = expected.replace(", ", ",");
            }
            assert_eq!(result.output.as_deref(), Some(expected.as_str()), "{}", family.name);
        }
    }
}
