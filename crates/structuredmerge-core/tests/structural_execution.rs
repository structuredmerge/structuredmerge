use std::sync::OnceLock;
use structuredmerge_core::*;

const PROFILE: &str = "kernel.gitignore.document.v1";
const BACKEND: &str = "crispr.test.gitignore";

fn request(text: &str, operations: Vec<StructuralEdit>) -> StructuralEditRequest {
    StructuralEditRequest {
        request_id: "test".into(),
        source: source_input(
            "ignore".into(),
            SourceRole::Source,
            SourceEncoding::Utf8,
            text.as_bytes().to_vec(),
        )
        .unwrap(),
        profile_id: PROFILE.into(),
        dialect: Some("gitignore".into()),
        operations,
    }
}

fn delete(keys: &[&str], constraints: Option<Vec<CrisprLimitConstraint>>) -> StructuralEdit {
    StructuralEdit {
        action: StructuralEditAction::Delete,
        keys: keys.iter().map(|key| format!("gitignore:{key}")).collect(),
        limit: constraints.map(|constraints| StructuralMatchLimit { constraints }),
    }
}

fn limits() -> StructuralEditLimits {
    StructuralEditLimits {
        source_edits: SourceEditLimits {
            max_input_bytes: 4096,
            max_output_bytes: 4096,
            max_edits: 20,
        },
        parse: ParseLimits {
            max_batch_items: 1,
            max_input_bytes: 4096,
            max_nodes: 1000,
            max_diagnostics: 20,
            timeout_millis: None,
        },
        max_operations: 10,
        max_selectors: 20,
        max_selector_bytes: 4096,
    }
}

fn run(
    request: StructuralEditRequest,
    limits: StructuralEditLimits,
) -> Result<StructuralEditResult, CoreError> {
    static REGISTERED: OnceLock<()> = OnceLock::new();
    REGISTERED.get_or_init(|| {
        // Seed the test grammar outside the cache-only execution path.
        let warm = tree_haver::parse_normalized_with_language_pack(&tree_haver::ParserRequest {
            source: "warm\n".into(),
            language: "gitignore".into(),
            dialect: None,
        });
        assert!(warm.ok, "{:?}", warm.diagnostics);
        register_cached_language_pack_parser(BACKEND.into(), "gitignore".into()).unwrap();
    });
    execute_structural_edits(request, limits)
}

#[test]
fn deletes_each_occurrence_without_owning_comments_indentation_or_gaps() {
    let prefix = "\u{feff}# Bundlér\r\n";
    let first = "Gemfile.lock  \r\n";
    let second = "Gemfile.lock\r\n";
    let third = "/Gemfile.lock\n";
    let retained = "\n Gemfile.lock\r\nGemfile.lock\\ \r\n!Gemfile.lock\r\n";
    let text = format!("{prefix}{first}{second}{retained}{third}/vendor/\n");
    let request = request(
        &text,
        vec![delete(&["Gemfile.lock", "/Gemfile.lock", "Gemfile.lock"], Some(vec![]))],
    );
    let descriptor = request.source.descriptor.clone();
    let result = run(request, limits()).unwrap();
    assert_eq!(result.request_id, "test");
    assert_eq!(result.profile_id, PROFILE);
    assert_eq!(result.parser_identity.id, BACKEND);
    assert_eq!(result.source, descriptor);
    assert_eq!(result.output, format!("{prefix}{retained}/vendor/\n"));
    let third_start = prefix.len() + first.len() + second.len() + retained.len();
    assert_eq!(
        result.operations,
        vec![StructuralEditOperationResult {
            matched_count: 3,
            original_ranges: vec![
                ByteRange { start_byte: prefix.len(), end_byte: prefix.len() + first.len() },
                ByteRange {
                    start_byte: prefix.len() + first.len(),
                    end_byte: prefix.len() + first.len() + second.len()
                },
                ByteRange { start_byte: third_start, end_byte: third_start + third.len() },
            ],
        }]
    );
}

#[test]
fn preserves_a_byte_order_mark_before_the_deleted_first_rule() {
    let text = "\u{feff}Gemfile.lock\n";
    let result = run(request(text, vec![delete(&["Gemfile.lock"], None)]), limits()).unwrap();
    assert_eq!(result.output, "\u{feff}");
    assert_eq!(
        result.operations[0].original_ranges[0],
        ByteRange { start_byte: 3, end_byte: text.len() }
    );
}

#[test]
fn zero_matches_is_explicit_and_tab_suffixes_are_part_of_the_key() {
    let text = "Gemfile.lock\t\r\n";
    let allowed =
        run(request(text, vec![delete(&["Gemfile.lock"], Some(vec![]))]), limits()).unwrap();
    assert_eq!(allowed.output, text);
    assert_eq!(allowed.operations[0].matched_count, 0);
    assert_eq!(
        run(request(text, vec![delete(&["Gemfile.lock"], None)]), limits()).unwrap_err().code,
        "selection.cardinality"
    );
    assert_eq!(
        run(request(text, vec![delete(&["Gemfile.lock\t"], None)]), limits()).unwrap().output,
        ""
    );
}

#[test]
fn cardinality_conflicts_and_invalid_input_reject_the_batch() {
    let text = "a\nGemfile.lock\nGemfile.lock\n";
    assert_eq!(
        run(request(text, vec![delete(&["Gemfile.lock"], None)]), limits()).unwrap_err().code,
        "selection.cardinality"
    );
    assert_eq!(
        run(request(text, vec![delete(&["a"], None), delete(&["a"], None)]), limits())
            .unwrap_err()
            .code,
        "source_edit.rejected"
    );
    assert_eq!(
        run(
            request(
                "!/
foo//bar",
                vec![delete(&["Gemfile.lock"], Some(vec![]))]
            ),
            limits()
        )
        .unwrap_err()
        .code,
        "parse.rejected"
    );
    let mut stale = request(text, vec![]);
    stale.source.bytes[0] = b'b';
    assert_eq!(run(stale, limits()).unwrap_err().code, "source.invalid");
    let invalid = request(text, vec![delete(&[], None)]);
    assert_eq!(run(invalid, limits()).unwrap_err().code, "request.invalid");
    let mut unsupported = request(text, vec![]);
    unsupported.profile_id = "kernel.text.lines.v1".into();
    assert_eq!(run(unsupported, limits()).unwrap_err().code, "selection.unsupported_profile");
}

#[test]
fn deletes_final_pattern_without_exposing_a_synthetic_newline() {
    let prefix = "# café\r\n";
    let text = format!("{prefix}Gemfile.lock\t  ");
    let result = run(request(&text, vec![delete(&["Gemfile.lock\t"], None)]), limits()).unwrap();
    assert_eq!(result.output, prefix);
    assert!(!result.source.final_newline);
    assert_eq!(
        result.operations[0].original_ranges,
        vec![ByteRange { start_byte: prefix.len(), end_byte: text.len() }]
    );

    let result =
        run(request("Gemfile.lock\n# café", vec![delete(&["Gemfile.lock"], None)]), limits())
            .unwrap();
    assert_eq!(result.output, "# café");
}

#[test]
fn bounds_expansion_and_observes_execution_control() {
    let input = request("a\na\n", vec![delete(&["a"], Some(vec![]))]);
    let mut limited = limits();
    limited.source_edits.max_edits = 1;
    assert_eq!(run(input.clone(), limited).unwrap_err().code, "resource.limit");

    let mut limited = limits();
    limited.max_selector_bytes = 1;
    assert_eq!(run(input.clone(), limited).unwrap_err().code, "resource.limit");

    let mut limited = limits();
    limited.parse.max_nodes = 1;
    assert_eq!(run(input.clone(), limited).unwrap_err().code, "resource.limit");

    let control = OperationControl::new();
    control.cancel();
    assert_eq!(
        execute_structural_edits_controlled(input, limits(), &control).unwrap_err().code,
        "execution.cancelled"
    );
}
