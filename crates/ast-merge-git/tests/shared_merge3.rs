//! Every shared three-way fixture holds one expected result, whichever parser
//! or host runs it.

use ast_merge_git::{Merge3Request, merge3};

#[test]
fn conforms_to_every_shared_three_way_fixture() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/polyglot/typed-core");
    let mut cases = 0;
    let mut differences = Vec::new();
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let Some((language, _)) = name.split_once("_merge3_") else { continue };
        if !matches!(language, "bash" | "go" | "rust" | "typescript") {
            continue;
        }
        let fixture: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let text = |role: &str| fixture["input"][role].as_str().map(str::to_owned);
        let (Some(base), Some(ours), Some(theirs)) = (text("base"), text("ours"), text("theirs"))
        else {
            continue;
        };
        let expected = &fixture["expected"];
        let review = fixture["expected_conflicted_output"].as_str();
        let output = expected["output"].as_str();
        if output.is_none() && review.is_none() {
            continue;
        }
        let result = merge3(&Merge3Request {
            base_source: base,
            ours_source: ours,
            theirs_source: theirs,
            language: Some(language.into()),
            path_name: None,
            dialect: None,
            profile_id: None,
            fallback_policy: None,
            conflict_marker_size: None,
            render_policy: None,
        });
        cases += 1;
        if result.merged_source.as_deref() != output
            || review.is_some() && result.conflicted_source.as_deref() != review
        {
            differences.push(format!(
                "{name}\n  expected {:?}\n  actual   {:?}",
                output.or(review),
                result.merged_source.or(result.conflicted_source)
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
    assert!(cases >= 25, "{cases}");
}
