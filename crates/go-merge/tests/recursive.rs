use ast_merge::recursive_merge::MergeMode;
use serde_json::Value;
use std::sync::{Arc, atomic::AtomicBool};
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*, source::*};

struct Parser {
    snapshot: ParserRegistrySnapshot,
    context: ExecutionContext,
    language: &'static str,
}

impl Parser {
    fn new(language: &'static str) -> Self {
        let registry = ParserRegistry::default();
        registry
            .register(Arc::new(
                LanguagePackProvider::new("go.test".into(), language.into()).unwrap(),
            ))
            .unwrap();
        Self {
            snapshot: registry.snapshot().unwrap(),
            language,
            context: ExecutionContext {
                cancelled: Arc::new(AtomicBool::new(false)),
                deadline: None,
                max_batch_items: 3,
                max_input_bytes: 100000,
                max_nodes: 10000,
                max_diagnostics: 100,
            },
        }
    }

    fn parse(&self, text: &str, role: SourceRole) -> ParsedResult {
        TreeHaverParseService::default()
            .parse_batch(
                vec![ParseRequest {
                    schema: PARSE_REQUEST_SCHEMA.into(),
                    request_id: format!("{role:?}"),
                    source: source_input(
                        format!("{role:?}"),
                        role,
                        SourceEncoding::Utf8,
                        text.as_bytes().to_vec(),
                    )
                    .unwrap(),
                    language: self.language.into(),
                    dialect: None,
                    selection: ParserSelection {
                        backend_id: Some("go.test".into()),
                        preference: vec![],
                        required_capabilities: vec![],
                    },
                    options: ParseOptions::default(),
                    metadata: Default::default(),
                    extra: Default::default(),
                }],
                &self.snapshot,
                &self.context,
            )
            .unwrap()
            .remove(0)
    }
}

fn cases() -> Vec<Value> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/go/slice-1056-recursive-merge/go-recursive-merge.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    fixture["cases"].as_array().unwrap().clone()
}

/// Replays the shared recursive-merge cases (spec slice 1056) for the Go profile.
#[test]
fn go_profile_conforms_to_the_recursive_merge_cases() {
    let parser = Parser::new("go");
    let cases = cases();
    assert_eq!(cases.len(), 9);
    for case in &cases {
        let name = case["case_id"].as_str().unwrap();
        let expected = &case["expected"];
        let text = |key: &str| case[key].as_str().unwrap();
        let reparses = |text: &str| Some(parser.parse(text, SourceRole::Output));
        let merged = if case["mode"] == "two_way" {
            let options = &case["options"];
            go_merge::recursive::merge(
                None,
                &parser.parse(text("destination_source"), SourceRole::Ours),
                &parser.parse(text("template_source"), SourceRole::Theirs),
                MergeMode::TwoWay {
                    prefer_template: options["preference"] == "template",
                    add_template_only: options["add_template_only_nodes"] == true,
                    add_items: true,
                },
                &reparses,
            )
        } else {
            go_merge::recursive::merge(
                Some(&parser.parse(text("base_source"), SourceRole::Base)),
                &parser.parse(text("ours_source"), SourceRole::Ours),
                &parser.parse(text("theirs_source"), SourceRole::Theirs),
                MergeMode::three_way(),
                &reparses,
            )
        }
        .unwrap();
        assert_eq!(merged.floor, None, "{name}");
        let (outcome, output) = (merged.outcome, merged.output);
        assert_eq!(outcome.is_clean(), expected["ok"] == true, "{name}: {:?}", outcome.conflicts);
        assert_eq!(
            outcome.conflicts.len() as u64,
            expected["conflict_count"].as_u64().unwrap(),
            "{name}: {:?}",
            outcome.conflicts
        );
        if let Some(source) = expected["expected_source"].as_str() {
            assert_eq!(output, source, "{name}");
        }
        for decision in expected["decisions"].as_array().into_iter().flatten() {
            assert!(
                outcome.decisions.iter().any(|made| {
                    made.level == decision["level"].as_str().unwrap()
                        && made.rule == decision["rule"].as_str().unwrap()
                        && decision["path"].as_str().is_none_or(|path| made.path == path)
                        && decision["child"].as_str().is_none_or(|child| made.child == child.trim())
                }),
                "{name}: missing {decision} in {:#?}",
                outcome.decisions
            );
        }
        let texts = |key: &str| case[key].as_str().unwrap_or("");
        let sources = ast_merge::recursive_merge::MergeSources {
            base: texts("base_source"),
            ours: texts("ours_source"),
            theirs: texts("theirs_source"),
        };
        for (conflict, made) in
            expected["conflicts"].as_array().into_iter().flatten().zip(&outcome.conflicts)
        {
            assert_eq!(made.path, conflict["path"].as_str().unwrap(), "{name}");
            assert_eq!(made.level, conflict["level"].as_str().unwrap(), "{name}");
            assert_eq!(made.kind.as_str(), conflict["kind"].as_str().unwrap(), "{name}");
            for (side, text, ranges) in [
                ("base", sources.base, &made.base),
                ("ours", sources.ours, &made.ours),
                ("theirs", sources.theirs, &made.theirs),
            ] {
                let held = ranges.iter().map(|range| &text[range.clone()]).collect::<String>();
                assert_eq!(held, conflict[side].as_str().unwrap_or(""), "{name}: {side}");
            }
        }
        if let Some(review) = expected["review"].as_str() {
            assert_eq!(outcome.render_review(&sources).0, review, "{name}");
        }
    }
}
