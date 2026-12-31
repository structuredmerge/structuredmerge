use bash_merge::typed;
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
                LanguagePackProvider::new("bash.test".into(), language.into()).unwrap(),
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
                        backend_id: Some("bash.test".into()),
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

    fn inputs(&self, sources: [&str; 3]) -> [ParsedResult; 3] {
        [SourceRole::Base, SourceRole::Ours, SourceRole::Theirs].map(|role| {
            let index = match role {
                SourceRole::Base => 0,
                SourceRole::Ours => 1,
                _ => 2,
            };
            self.parse(sources[index], role)
        })
    }
}

#[test]
fn normalized_view_preserves_native_identity_topology_and_exact_bytes() {
    let parser = Parser::new("bash");
    let parsed = parser.parse("# é\nx=1\nf() { echo '雪'; }\n", SourceRole::Source);
    let nodes = parsed.normalized_nodes().unwrap();
    for node in &nodes {
        let original = parsed.document.node(&node.id).unwrap();
        assert_eq!(node.span, original.span);
        assert_eq!(node.kind, original.native_type);
        assert_eq!(
            node.source_fragment.as_bytes(),
            parsed.source.slice(node.span.range.clone()).unwrap()
        );
        assert_eq!(
            node.child_ids,
            original.children.iter().map(|edge| edge.node_id.clone()).collect::<Vec<_>>()
        );
    }
    let owners = typed::owners(&parsed).unwrap();
    assert_eq!(
        owners.owners.iter().map(|owner| owner.path.as_str()).collect::<Vec<_>>(),
        ["/variable:x", "/function:f"]
    );
    let mut mismatched = parsed.clone();
    mismatched.source = parser.parse("other=2\n", SourceRole::Source).source;
    assert!(mismatched.normalized_nodes().is_err());
}

#[test]
fn source_line_analysis_composes_native_comments_layout_and_owner_identity() {
    let parser = Parser::new("bash");
    let source = "#!/usr/bin/env bash\n# docs\nx=1\nf() { :; }\n";
    let parsed = parser.parse(source, SourceRole::Source);
    let analysis = typed::source_line_analysis(&parsed).unwrap();
    assert!(analysis.comments.unclaimed_node_ids.is_empty());
    assert_eq!(analysis.dispositions.len(), 4);
    assert_eq!(analysis.dispositions[0].kind, "unmanaged");
    assert_eq!(analysis.dispositions[1].kind, "comment_owner");
    assert_eq!(analysis.dispositions[1].owner_id.as_deref(), Some("/variable:x"));
    assert_eq!(analysis.dispositions[1].selection_key, "comment:/variable:x:leading");
    assert_eq!(analysis.dispositions[2].kind, "structural_owner");
    assert_eq!(analysis.dispositions[2].owner_id.as_deref(), Some("/variable:x"));
    assert_eq!(analysis.dispositions[2].comment_kind, None);
    assert_eq!(analysis.dispositions[2].line, "x=1\n");
    assert!(analysis.inline_promotion_owner_ids.contains("/variable:x"));
    assert!(!analysis.inline_promotion_owner_ids.contains("/function:f"));
    assert_eq!(analysis.dispositions[3].owner_id.as_deref(), Some("/function:f"));

    let unsafe_inline = parser.parse("x=1 # inline docs\n", SourceRole::Source);
    assert!(
        typed::owners(&unsafe_inline)
            .unwrap_err()
            .contains("unsafe declaration range [:variable_assignment, \"x\"]")
    );

    let harness = parser.parse("test_expect_success 'title' 'echo one'\n", SourceRole::Source);
    let harness_analysis = typed::source_line_analysis(&harness).unwrap();
    let harness_owner = &harness_analysis.owners.document.owners[0].id;
    assert!(harness_owner.starts_with("/test_harness_call:"));
    assert!(harness_analysis.inline_promotion_owner_ids.contains(harness_owner));
}

#[test]
fn unsupported_or_ambiguous_bash_remains_rejected() {
    let parser = Parser::new("bash");
    for source in [
        "echo arbitrary\n",
        "f() { :; }\nf() { :; }\n",
        "test_expect_success \"dynamic $title\" 'echo one'\n",
        "f() {",
    ] {
        let parsed = parser.parse(source, SourceRole::Source);
        assert!(typed::owners(&parsed).is_err(), "{source}");
    }
    let json = Parser::new("json").parse("{}", SourceRole::Source);
    assert!(typed::owners(&json).is_err());
}

/// The walk merges parsed Bash sources: an edit on each side, a statement
/// inside a function body beside another, and a line two assignments share.
#[test]
fn the_walk_merges_parsed_bash_sources() {
    use ast_merge::recursive_merge::MergeMode;
    let parser = Parser::new("bash");
    for (texts, expected) in [
        (["x=1\ny=1\n", "x=2\ny=1\n", "x=1\ny=2\n"], "x=2\ny=2\n"),
        (
            [
                "f() {\n  echo one\n  echo two\n}\n",
                "f() {\n  echo ONE\n  echo two\n}\n",
                "f() {\n  echo one\n  echo two\n  echo three\n}\n",
            ],
            "f() {\n  echo ONE\n  echo two\n  echo three\n}\n",
        ),
        (["a=1; b=2\nc=3\n", "a=1; b=9\nc=3\n", "a=1; b=2\nc=4\n"], "a=1; b=9\nc=4\n"),
    ] {
        let [base, ours, theirs] = parser.inputs(texts);
        let merged = bash_merge::recursive::merge(
            Some(&base),
            &ours,
            &theirs,
            MergeMode::three_way(),
            &|text| Some(parser.parse(text, SourceRole::Output)),
        )
        .unwrap();
        assert!(merged.outcome.is_clean(), "{:?}", merged.outcome.conflicts);
        assert_eq!(merged.output, expected);
    }
}

#[test]
fn two_way_addition_stays_below_the_shebang() {
    use ast_merge::recursive_merge::MergeMode;
    let parser = Parser::new("bash");
    let template = parser.parse("set -e\n\na=1\n", SourceRole::Theirs);
    let destination = parser.parse("#!/bin/bash\n\na=1\n", SourceRole::Ours);
    let merged = bash_merge::recursive::merge(
        None,
        &destination,
        &template,
        MergeMode::TwoWay { prefer_template: false, add_template_only: true, add_items: true },
        &|text| Some(parser.parse(text, SourceRole::Output)),
    )
    .unwrap();
    assert!(merged.outcome.is_clean(), "{:?}", merged.outcome.conflicts);
    assert!(merged.output.starts_with("#!/bin/bash\n"), "{}", merged.output);
    assert!(merged.output.contains("set -e\n"), "{}", merged.output);
}

/// With ours standing, a statement ours removed stays out, and what theirs
/// adds beside it still comes in.
#[test]
fn a_removed_statement_does_not_hold_back_an_added_one() {
    use ast_merge::recursive_merge::{Additions, MergeMode};
    let parser = Parser::new("bash");
    let mode = MergeMode::ThreeWay { additions: Additions::KeepBoth, keep_ours: true };
    for (texts, expected) in [
        (["a=1\necho one\n", "a=2\n", "a=1\necho one\n# New.\nb=1\n"], "a=2\n# New.\nb=1\n"),
        (["a=1\necho one\n", "a=2\n", "a=1\necho one\necho two\n"], "a=2\necho two\n"),
        (["a=1\necho one\nb=1\n", "a=1\nb=1\n", "a=1\necho 1\nb=2\n"], "a=1\nb=2\n"),
        (["a=1\necho one\nb=1\n", "a=1\nb=1\n", "c=1\necho one\nb=1\n"], "c=1\nb=1\n"),
        (["a=1\necho one\nb=1\n", "a=1\necho two\necho one\nb=1\n", "b=1\n"], "echo two\nb=1\n"),
    ] {
        let [base, ours, theirs] = parser.inputs(texts);
        let merged = bash_merge::recursive::merge(Some(&base), &ours, &theirs, mode, &|text| {
            Some(parser.parse(text, SourceRole::Output))
        })
        .unwrap();
        assert!(merged.outcome.is_clean(), "{:?}", merged.outcome.conflicts);
        assert_eq!(merged.output, expected);
    }
}
