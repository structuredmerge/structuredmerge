//! Replays the shared recursive-merge cases (spec slice 1056) for the text profile.

use ast_merge::recursive_merge::{
    MergeMode, MergeNode, MergeSources, RecursiveMergeOutcome, merge_trees,
};
use serde_json::Value;
use std::path::PathBuf;

fn cases() -> Vec<Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/text/slice-1056-recursive-merge/text-recursive-merge.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    fixture["cases"].as_array().unwrap().clone()
}

fn merge(case: &Value) -> (RecursiveMergeOutcome, String) {
    let text = |key: &str| case[key].as_str().unwrap_or_default().to_string();
    let (base, ours, theirs, mode) = if case["mode"] == "two_way" {
        let options = &case["options"];
        (
            String::new(),
            text("destination_source"),
            text("template_source"),
            MergeMode::TwoWay {
                prefer_template: options["preference"] == "template",
                add_template_only: options["add_template_only_nodes"] == true,
                add_items: true,
            },
        )
    } else {
        (text("base_source"), text("ours_source"), text("theirs_source"), MergeMode::three_way())
    };
    let sources = MergeSources { base: &base, ours: &ours, theirs: &theirs };
    let outcome = merge_trees(
        sources,
        Some(&MergeNode::text(0..base.len())),
        &MergeNode::text(0..ours.len()),
        &MergeNode::text(0..theirs.len()),
        mode,
    );
    let output = outcome.render(&sources);
    (outcome, output)
}

#[test]
fn text_profile_conforms_to_the_recursive_merge_cases() {
    let cases = cases();
    assert_eq!(cases.len(), 8);
    for case in &cases {
        let name = case["case_id"].as_str().unwrap();
        let expected = &case["expected"];
        let (outcome, output) = merge(case);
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
                        && decision["child"].as_str().is_none_or(|child| made.child == child.trim())
                }),
                "{name}: missing {decision} in {:?}",
                outcome.decisions
            );
        }
        let texts = |key: &str| case[key].as_str().unwrap_or("");
        let sources = MergeSources {
            base: texts("base_source"),
            ours: texts("ours_source"),
            theirs: texts("theirs_source"),
        };
        for (conflict, made) in
            expected["conflicts"].as_array().into_iter().flatten().zip(&outcome.conflicts)
        {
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
