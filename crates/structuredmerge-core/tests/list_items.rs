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
    let mut policy = json!({"directional_merge": "template-into-current"});
    if family.prefers {
        policy["preference"] = json!(preference);
    }
    execute(family, "merge2", &[("incoming", template), ("current", destination)], policy)
}

/// Merge what a template became since it was last applied (`base`) into a
/// destination that may have changed too.
fn apply(family: &Family, base: &str, destination: &str, template: &str) -> OperationResult {
    let policy = json!({"concurrent_additions": "keep_both", "conflict_resolution": "ours"});
    let sources = [("base", base), ("ours", destination), ("theirs", template)];
    execute(family, "merge3", &sources, policy)
}

fn execute(
    family: &Family,
    operation: &str,
    sources: &[(&str, &str)],
    mut policy: Value,
) -> OperationResult {
    let source = |role: &str, content: &str| {
        let role_value = serde_json::from_value(json!(role)).unwrap();
        let bytes = content.as_bytes().to_vec();
        let input = source_input(role.into(), role_value, SourceEncoding::Utf8, bytes).unwrap();
        json!({"source_id": role, "role": role, "content": content, "encoding": "utf-8",
            "byte_length": input.descriptor.byte_length, "sha256": input.descriptor.sha256})
    };
    policy["render_policy"] = json!("source-preserving");
    let sources = sources
        .iter()
        .map(|(role, content)| (role.to_string(), source(role, content)))
        .collect::<serde_json::Map<_, _>>();
    let request: OperationRequest = serde_json::from_value(json!({
        "schema": OPERATION_SCHEMA, "request_id": "list-items", "operation": operation,
        "sources": sources,
        "extensions": [], "metadata": {},
        "provider_selection": {"provider_id": family.provider, "family": family.name,
            "dialect": family.name, "profile_id": family.profile, "required_capabilities": [operation]},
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

#[test]
fn a_list_can_be_left_to_the_destination() {
    for family in &FAMILIES {
        for lines in [false, true] {
            let write = |items: &[&str]| (family.write)(items, lines);
            for (template, destination) in
                [(&["a", "b"][..], &["a"][..]), (&["b"], &["a"]), (&["a", "b", "c"], &["c", "d"])]
            {
                for preference in ["destination", "template"] {
                    let mut policy = json!({
                        "directional_merge": "template-into-current",
                        "add_template_only_items": false,
                    });
                    if family.prefers {
                        policy["preference"] = json!(preference);
                    }
                    let (template, destination) = (write(template), write(destination));
                    let sources =
                        [("incoming", template.as_str()), ("current", destination.as_str())];
                    let result = execute(family, "merge2", &sources, policy);
                    assert_eq!(
                        result.output.as_deref(),
                        Some(destination.as_str()),
                        "{} {:?}",
                        family.name,
                        result.diagnostics
                    );
                }
            }
        }
    }
}

#[test]
fn a_remembered_template_brings_only_what_is_new_in_it() {
    // base, destination, template, merged
    let cases: [[&[&str]; 4]; 13] = [
        [&["a", "b"], &["a"], &["a", "b"], &["a"]],
        [&["a", "b"], &["a"], &["a", "b", "c"], &["a", "c"]],
        [&["a", "b"], &["a", "b", "x"], &["a", "b", "c"], &["a", "b", "x", "c"]],
        [&["a", "b", "c"], &["a", "b", "c", "x"], &["a", "c"], &["a", "c", "x"]],
        [&["a"], &["x"], &["a"], &["x"]],
        [&["a"], &["x"], &["b"], &["x"]],
        [&["a"], &["b"], &["a", "b"], &["b"]],
        [&["a", "b", "c"], &["c", "a"], &["a", "b", "c"], &["c", "a"]],
        [&["a", "b", "c"], &["c"], &["a", "b", "c", "d"], &["c", "d"]],
        [&["a", "b"], &["a"], &["a", "c"], &["a", "c"]],
        [&["a", "b", "c"], &["x"], &["d"], &["x"]],
        [&["a", "b"], &["x", "b"], &["c", "a"], &["x", "c"]],
        [&[], &["x"], &["a"], &["x", "a"]],
    ];
    let mut wrong = Vec::new();
    for family in &FAMILIES {
        for lines in [false, true] {
            for case in &cases {
                if family.name == "yaml" && lines && case[0].is_empty() {
                    // `[]` and a block sequence share no line: ours stands.
                    continue;
                }
                let [base, destination, template, expected] =
                    case.map(|items| (family.write)(items, lines));
                let result = apply(family, &base, &destination, &template);
                let spaced = |text: &str| text.replace(", ", ",").replace(" ]", "]");
                if result.output.as_deref().map(spaced) != Some(spaced(&expected)) {
                    wrong.push(format!(
                        "{} lines={lines} {case:?}: {:?} {:?}",
                        family.name, result.output, result.diagnostics
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_destinations_own_change_stands_where_the_template_changed_too() {
    let yaml = &FAMILIES[0];
    let merged = |base: &str, destination: &str, template: &str| {
        let result = apply(yaml, base, destination, template);
        assert!(result.ok && result.conflicts.is_empty(), "{:?}", result.diagnostics);
        result.output.unwrap()
    };
    // A value both changed, beside one only the template did.
    assert_eq!(merged("a: 1\nb: 1\n", "a: 2\nb: 1\n", "a: 3\nb: 3\n"), "a: 2\nb: 3\n");
    // A key the destination deleted and the template edited.
    assert_eq!(merged("a: 1\nb: 1\n", "b: 1\n", "a: 3\nb: 1\nc: 1\n"), "b: 1\nc: 1\n");
    assert_eq!(merged("a:\n  x: 1\nb: 1\n", "b: 1\n", "a:\n  x: 2\nb: 1\n"), "b: 1\n");
    // A key the destination edited and the template deleted.
    assert_eq!(merged("a: 1\nb: 1\n", "a: 2\nb: 1\n", "b: 1\n"), "a: 2\nb: 1\n");
    // Text the parser rejects is merged by its lines, to the same rule.
    assert_eq!(merged("a: 1\n\nb: [\n", "a: 2\n\nb: [\n", "a: 3\n\nb: [\n"), "a: 2\n\nb: [\n");
}
