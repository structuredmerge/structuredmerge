//! `kernel.ruby.statements.v1`: Ruby merges by the recursive walk, over the
//! Prism tree and over the tree-sitter tree.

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
    serde_json::from_value(json!({"schema":OPERATION_SCHEMA,"request_id":"ruby-common",
        "operation":operation,"sources":sources,"extensions":[],"metadata":{},
        "provider_selection":{"provider_id":"kernel.ruby","family":"ruby","dialect":"ruby",
            "profile_id":"kernel.ruby.statements.v1","required_capabilities":[operation]},
        "parser_selection":{"backend":"ruby.common","preference":[],"required_capabilities":[]},
        "policy":match operation {"analyze" => json!({}), "diff2" => json!({}),
            "merge2" => json!({"directional_merge":"template-into-current","render_policy":"source-preserving"}), _ => json!({"render_policy":"source-preserving"})}
    })).unwrap()
}

fn run(input: OperationRequest) -> (OperationResult, ValidatedOperationRequest) {
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(LanguagePackProvider::new("ruby.common".into(), "ruby".into()).unwrap()))
        .unwrap();
    registry.register(Arc::new(prism_merge::PrismProvider::new())).unwrap();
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

/// The tree-sitter parser and Prism, by the ids they are registered under.
const BACKENDS: [&str; 2] = ["ruby.common", "prism"];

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

/// The assertions the bindings' generated tests make from the shared Ruby
/// fixtures hold in the kernel.
#[test]
fn ruby_shared_fixture_assertions_hold() {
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
            Some("ruby_common_merge2") => ("merge2", &["incoming", "current"]),
            Some("ruby_common_merge3" | "ruby_common_merge3_additions") => {
                ("merge3", &["base", "ours", "theirs"])
            }
            _ => continue,
        };
        let name = fixture["id"].as_str().unwrap().to_string();
        let texts: Vec<&str> =
            roles.iter().map(|role| fixture["input"][*role].as_str().unwrap()).collect();
        for backend in BACKENDS {
            let mut wire = request(operation, &texts);
            wire.parser_selection.backend = Some(backend.into());
            if let OperationPolicy::Merge3(policy) = &mut wire.operation {
                policy.concurrent_additions =
                    fixture["input"]["concurrent_additions"].as_str().map(str::to_owned);
            }
            let (result, _) = run(wire);
            let parses = result
                .extra
                .get("input_parses")
                .unwrap_or_else(|| panic!("{name} ({backend}): {:?}", result.diagnostics));
            assert_eq!(parses[0]["backend"]["id"], backend, "{name}");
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
                    failures.push(format!(
                        "{name} ({backend}): {field} is {actual}, expected {assertion}"
                    ));
                }
            }
            checked += 1;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(checked >= 20, "{checked} fixtures checked");
}

#[test]
fn ruby_declares_merges_only() {
    for (operation, texts) in
        [("analyze", vec!["class A\nend\n"]), ("diff2", vec!["class A\nend\n", "class B\nend\n"])]
    {
        let (result, _) = run(request(operation, &texts));
        assert!(!result.ok);
        assert_eq!(code(&result), "operation.unsupported_requirements");
    }
}

#[test]
fn the_caller_chooses_what_two_different_additions_at_one_place_are() {
    let texts = [
        "source \"https://gem.coop\"\n\ngem \"a\"\n",
        "source \"https://gem.coop\"\n\ngem \"a\"\ngem \"b\"\n",
        "source \"https://gem.coop\"\n\ngem \"a\"\ngem \"c\"\n",
    ];
    for backend in ["ruby.common", "prism"] {
        let with = |policy: Option<&str>| {
            let mut input = serde_json::to_value(request("merge3", &texts)).unwrap();
            input["parser_selection"]["backend"] = json!(backend);
            if let Some(policy) = policy {
                input["policy"]["concurrent_additions"] = json!(policy);
            }
            run(serde_json::from_value(input).unwrap())
        };
        // A file's statements are ordered: by default the two gems conflict.
        for policy in [None, Some("conflict")] {
            let (result, _) = with(policy);
            assert!(!result.ok && result.output.is_none(), "{backend}");
            assert_eq!(result.conflicts.len(), 1, "{backend}");
        }
        // A caller that knows the file is a list keeps both, ours first.
        let (result, _) = with(Some("keep_both"));
        assert!(result.ok, "{backend}: {:?}", result.diagnostics);
        assert_eq!(
            result.output.as_deref(),
            Some("source \"https://gem.coop\"\n\ngem \"a\"\ngem \"b\"\ngem \"c\"\n"),
            "{backend}"
        );
        // A policy the kernel does not know is not a merge.
        let (result, _) = with(Some("union"));
        assert!(!result.ok && result.output.is_none(), "{backend}");
        assert!(result.conflicts.is_empty(), "{backend}");
    }
    // Lines of a text are not a group: both sides changing a method body
    // at one place still conflict.
    let body = ["def a\n  1\nend\n", "def a\n  1\n  2\nend\n", "def a\n  1\n  3\nend\n"];
    let mut input = serde_json::to_value(request("merge3", &body)).unwrap();
    input["policy"]["concurrent_additions"] = json!("keep_both");
    let (result, _) = run(serde_json::from_value(input).unwrap());
    assert!(!result.ok && result.conflicts.len() == 1);
}

#[test]
fn keep_both_does_not_duplicate_a_gem_with_different_quotes() {
    let texts = [
        "source \"https://gem.coop\"\n",
        "source \"https://gem.coop\"\ngem 'rake', '~> 12'\n",
        "source \"https://gem.coop\"\ngem \"rake\", \"~> 13\"\n",
    ];
    for backend in BACKENDS {
        let mut input = serde_json::to_value(request("merge3", &texts)).unwrap();
        input["parser_selection"]["backend"] = json!(backend);
        input["policy"]["concurrent_additions"] = json!("keep_both");
        let (result, _) = run(serde_json::from_value(input).unwrap());
        assert!(!result.ok && result.output.is_none(), "{backend}: {:?}", result.output);
        assert_eq!(result.conflicts.len(), 1, "{backend}: {:?}", result.diagnostics);
    }
}

#[test]
fn ruby_two_way_merge_only_replaces_matching_members_when_template_is_preferred() {
    let texts = [
        "group :test do\n  gem 'rake', '2'\n  gem 'rspec'\nend\n",
        "group :test do\n  gem 'rake', '1'\n  gem 'minitest'\nend\n",
    ];
    for backend in BACKENDS {
        let with = |preference: &str, add: bool| {
            let mut input = serde_json::to_value(request("merge2", &texts)).unwrap();
            input["parser_selection"]["backend"] = json!(backend);
            input["policy"]["preference"] = json!(preference);
            input["policy"]["add_template_only_nodes"] = json!(add);
            run(serde_json::from_value(input).unwrap())
        };
        let (preferred, _) = with("template", false);
        assert!(preferred.ok, "{backend}: {:?}", preferred.diagnostics);
        assert_eq!(
            preferred.output.as_deref(),
            Some("group :test do\n  gem 'rake', '2'\n  gem 'minitest'\nend\n"),
            "{backend}"
        );
        assert_eq!(preferred.render_report["strategy"], "directional-template-preferred");
        let (preserving, preserving_request) = with("destination", false);
        assert!(preserving.ok, "{backend}: {:?}", preserving.diagnostics);
        assert_eq!(preserving.output.as_deref(), Some(texts[1]));
        assert_eq!(preserving.render_report["strategy"], "directional-source-plan");
        assert!(preferred.validate_against(&preserving_request).is_err(), "{backend}");
        let (unsupported, _) = with("unknown", true);
        assert!(!unsupported.ok, "{backend}");
        assert!(unsupported.output.is_none(), "{backend}");
    }
}

#[test]
fn the_gemfile_dialect_merges_the_global_source_and_gemspec_once() {
    let texts = [
        "source 'https://gem.coop'\ngemspec\nsource 'https://example.org' do\n  gem 'a'\nend\n",
        "source 'https://rubygems.org'\ngemspec path: 'old'\ngem 'local'\n",
    ];
    let expected = "source 'https://gem.coop'\ngemspec\nsource 'https://example.org' do\n  gem 'a'\nend\ngem 'local'\n";
    for backend in BACKENDS {
        let mut input = serde_json::to_value(request("merge2", &texts)).unwrap();
        input["provider_selection"]["dialect"] = json!("gemfile");
        input["parser_selection"]["backend"] = json!(backend);
        input["policy"]["preference"] = json!("template");
        let (result, _) = run(serde_json::from_value(input).unwrap());
        assert!(result.ok, "{backend}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(expected), "{backend}");
    }
}

#[test]
fn keeping_both_ruby_array_additions_writes_the_missing_comma() {
    for backend in ["ruby.common", "prism"] {
        let texts = ["items = []\n", "items = [1]\n", "items = [2]\n"];
        let mut input = serde_json::to_value(request("merge3", &texts)).unwrap();
        input["parser_selection"]["backend"] = json!(backend);
        input["policy"]["concurrent_additions"] = json!("keep_both");
        let (result, _) = run(serde_json::from_value(input).unwrap());

        assert!(result.ok, "{backend}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some("items = [1,2]\n"), "{backend}");
        let segments = result.render_report["source_segments"].as_array().unwrap();
        let written: Vec<_> =
            segments.iter().filter_map(|segment| segment.get("written")).collect();
        assert_eq!(written, vec![&json!(",")], "{backend}");
    }
}

#[test]
fn a_gemfile_pairs_a_guarded_gem_with_an_unguarded_declaration() {
    for backend in ["ruby.common", "prism"] {
        for current in [
            "gem 'rake', '~> 12' if Gem.win_platform?\n",
            "gem 'rake', '~> 12' unless Gem.win_platform?\n",
        ] {
            for preference in ["destination", "template"] {
                let template = "gem \"rake\", '~> 13'\n";
                let mut input =
                    serde_json::to_value(request("merge2", &[template, current])).unwrap();
                input["parser_selection"]["backend"] = json!(backend);
                input["provider_selection"]["dialect"] = json!("gemfile");
                input["policy"]["preference"] = json!(preference);
                let (result, _) = run(serde_json::from_value(input).unwrap());

                assert!(result.ok, "{backend}: {:?}", result.diagnostics);
                let expected = if preference == "template" { template } else { current };
                assert_eq!(result.output.as_deref(), Some(expected), "{backend}");
            }
        }
    }
}
