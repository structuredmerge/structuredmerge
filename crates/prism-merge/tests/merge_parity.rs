//! Replays the merges recorded from the Ruby `prism-merge` gem.

use std::{collections::BTreeMap, fs, path::Path};

use prism_merge::merge::{
    MergeError, MergeOptions, Preference, Signatures, TemplateOnlyPlacement, merge_ruby,
};
use serde_json::Value;

/// Corpus features this crate must reproduce exactly. For the others it may
/// refuse the merge, but it must never return something else than the gem does.
const PORTED: [&str; 1] = ["core"];

fn options(set: &Value, case: &Value) -> MergeOptions {
    let flag = |name: &str| set[name].as_bool().unwrap_or(false);
    MergeOptions {
        preference: match set["preference"].as_str() {
            Some("template") => Preference::Template,
            Some("destination") => Preference::Destination,
            other => panic!("unknown preference {other:?}"),
        },
        add_template_only_nodes: flag("add_template_only_nodes"),
        remove_template_missing_nodes: flag("remove_template_missing_nodes"),
        merge_template_requires: flag("merge_template_requires"),
        template_only_placement: match set["template_only_placement"].as_str() {
            Some("destination_tail") => TemplateOnlyPlacement::DestinationTail,
            None => TemplateOnlyPlacement::AfterAnchor,
            other => panic!("unknown placement {other:?}"),
        },
        signatures: match case["signature_generator"].as_str() {
            Some("ruby_dsl") => Signatures::RubyDsl,
            None => Signatures::Structural,
            other => panic!("unknown signature generator {other:?}"),
        },
        ..MergeOptions::default()
    }
}

#[test]
fn matches_the_ruby_gem() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/conformance/prism-merge-v1/cases.json");
    let corpus: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let mut failures = vec![];
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    let mut matched = 0;
    for case in corpus["cases"].as_array().unwrap() {
        let feature = case["feature"].as_str().unwrap();
        for (name, expected) in case["expected"].as_object().unwrap() {
            let options = options(&corpus["option_sets"][name], case);
            let actual = merge_ruby(
                case["template"].as_str().unwrap(),
                case["destination"].as_str().unwrap(),
                &options,
            );
            let same = match &actual {
                Ok(output) => expected["output"] == output.as_str(),
                Err(MergeError::TemplateParse(_)) => expected["error"] == "template_parse_error",
                Err(MergeError::DestinationParse(_)) => {
                    expected["error"] == "destination_parse_error"
                }
                Err(MergeError::Unsupported { .. }) if !PORTED.contains(&feature) => {
                    *refused.entry(feature.to_string()).or_default() += 1;
                    continue;
                }
                Err(_) => false,
            };
            if same {
                matched += 1;
            } else {
                failures.push(format!(
                    "{} [{name}]\n--- gem\n{expected:#}\n--- rust\n{actual:#?}",
                    case["id"]
                ));
            }
        }
    }
    println!("{matched} merges match; refused, not ported yet: {refused:?}");
    assert!(failures.is_empty(), "{} merges differ\n\n{}", failures.len(), failures.join("\n\n"));
}
