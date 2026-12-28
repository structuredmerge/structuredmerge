use ast_merge::ThreeWayMergeOutcome;
use rust_merge::{RustDialect, typed};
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
                LanguagePackProvider::new("rust.test".into(), language.into()).unwrap(),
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
                        backend_id: Some("rust.test".into()),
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

    fn inputs(&self, texts: [&str; 3]) -> [ParsedResult; 3] {
        [SourceRole::Base, SourceRole::Ours, SourceRole::Theirs].map(|role| {
            let index = match role {
                SourceRole::Base => 0,
                SourceRole::Ours => 1,
                _ => 2,
            };
            self.parse(texts[index], role)
        })
    }
}

const BASE: &str = "use std::fmt;\n\nfn left() -> i32 { 1 }\n\nfn right() -> i32 { 1 }\n";
const OURS: &str = "use std::fmt;\n\nfn left() -> i32 { 2 }\n\nfn right() -> i32 { 1 }\n";
const THEIRS: &str = "use std::fmt;\n\nfn left() -> i32 { 1 }\n\nfn right() -> i32 { 2 }\n";

/// The walk merges parsed Rust sources: an edit on each side, and the crate documentation
/// is the file's, not the first item's.
#[test]
fn the_walk_merges_parsed_rust_sources() {
    use ast_merge::recursive_merge::MergeMode;
    let parser = Parser::new("rust");
    for (texts, expected) in [
        (
            [BASE, OURS, THEIRS],
            "use std::fmt;\n\nfn left() -> i32 { 2 }\n\nfn right() -> i32 { 2 }\n",
        ),
        (
            [
                "//! docs\nfn a() {}\n",
                "//! ours docs\nfn a() {}\n",
                "//! docs\nfn new() {}\nfn a() {}\n",
            ],
            "//! ours docs\nfn new() {}\nfn a() {}\n",
        ),
        (
            [
                "fn a() {}\nfn b() {}\nfn c() {}\n",
                "fn b() {}\nfn a() {}\nfn c() {}\n",
                "fn a() {}\nfn c() {}\nfn b() {}\n",
            ],
            "fn b() {}\nfn a() {}\nfn c() {}\n",
        ),
    ] {
        let [base, ours, theirs] = parser.inputs(texts);
        let merged = rust_merge::recursive::merge(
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
fn rust_source_line_analysis_uses_shared_dispositions_and_following_owner_policy() {
    let parser = Parser::new("rust");
    let parsed = parser
        .parse("//! module docs\n/// function docs\nfn f() {}\n\nfn g() {}\n", SourceRole::Current);
    let analysis = typed::source_line_analysis(&parsed).unwrap();

    let module_docs = analysis.dispositions.iter().find(|line| line.line_number == 1).unwrap();
    assert_eq!(module_docs.kind, "root_region");
    assert_eq!(module_docs.root_region_kind.as_deref(), Some("preamble"));
    assert_eq!(module_docs.owner_id, None);
    let function_docs = analysis.dispositions.iter().find(|line| line.line_number == 2).unwrap();
    assert_eq!(function_docs.kind, "comment_owner");
    assert_eq!(function_docs.comment_kind.as_deref(), Some("leading"));
    assert_eq!(
        function_docs.owner_id.as_deref(),
        Some(analysis.owners.document.owners[0].id.as_str())
    );
    assert_eq!(analysis.dispositions.len(), 5);
    assert!(analysis.dispositions.iter().all(|line| line.kind != "unmanaged"));
}

#[test]
fn native_analysis_retains_all_supported_declaration_kinds_and_exact_references() {
    let parser = Parser::new("rust");
    let source = "use std::fmt;\n// é\nconst C: i32 = 1;\nenum E { A }\nfn f() {}\nmod m {}\nstatic S: i32 = 1;\nstruct T;\ntrait Q {}\ntype A = i32;\nunion U { x: i32 }\n";
    let parsed = parser.parse(source, SourceRole::Source);
    let analysis = typed::analysis(&parsed).unwrap();
    assert_eq!(
        analysis.document.owners.iter().map(|owner| owner.id.as_str()).collect::<Vec<_>>(),
        [
            "/use:std::fmt",
            "/const:C",
            "/enum:E",
            "/function:f",
            "/mod:m",
            "/static:S",
            "/struct:T",
            "/trait:Q",
            "/type:A",
            "/union:U"
        ]
    );
    analysis.validate(&parsed).unwrap();
    for owner in &analysis.document.owners {
        let ids = &analysis.owner_node_ids[&owner.id];
        assert_eq!(ids.len(), 1);
        let native = parsed.document.node(&ids[0]).unwrap();
        assert!(native.span.range.start_byte >= owner.start_byte);
        assert!(native.span.range.end_byte <= owner.end_byte);
        assert_eq!(
            &parsed.source.bytes()[owner.start_byte..owner.end_byte],
            owner.fingerprint.as_bytes()
        );
    }
    let attached = &analysis.attached_comment_node_ids["/const:C"];
    assert_eq!(attached.len(), 1);
    assert_eq!(parsed.document.node(&attached[0]).unwrap().role, tree_haver::NodeRole::Comment);
    let gaps = analysis.layout_gaps().unwrap();
    assert_eq!(parsed.source.slice(gaps[0].range.clone()).unwrap(), b"");
    assert_eq!(parsed.source.slice(gaps[1].range.clone()).unwrap(), "\n".as_bytes());
    let mut wrong = parsed.clone();
    wrong.source = parser.parse(BASE, SourceRole::Source).source;
    assert!(typed::analysis(&wrong).is_err());
}

#[test]
fn native_owner_prefix_projection_matches_shared_fixture() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/ast-merge/native_owner_prefix_ownership.json"
    ))
    .unwrap();
    let parser = Parser::new("rust");
    for case in fixture["cases"].as_array().unwrap() {
        let source = case["source"].as_str().unwrap();
        let parsed = parser.parse(source, SourceRole::Source);
        let analysis = typed::analysis(&parsed).unwrap();
        let owner_path = case["owner_path"].as_str().unwrap();
        let owner = analysis.document.owners.iter().find(|owner| owner.id == owner_path).unwrap();
        assert_eq!(
            [owner.start_line, owner.end_line],
            case["owner_line_range"]
                .as_array()
                .unwrap()
                .iter()
                .map(|line| line.as_u64().unwrap() as usize)
                .collect::<Vec<_>>()
                .as_slice(),
            "{}",
            case["name"].as_str().unwrap()
        );
        assert_eq!(
            &source[owner.start_byte..owner.end_byte],
            case["owner_source"].as_str().unwrap(),
            "{}",
            case["name"].as_str().unwrap()
        );
        let owner_node_kinds = analysis.owner_node_ids[owner_path]
            .iter()
            .map(|id| parsed.document.node(id).unwrap().kind.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            owner_node_kinds,
            case["owner_node_kinds"]
                .as_array()
                .unwrap()
                .iter()
                .map(|kind| kind.as_str().unwrap())
                .collect::<Vec<_>>()
        );
        let comment_texts = analysis
            .attached_comment_node_ids
            .get(owner_path)
            .into_iter()
            .flatten()
            .map(|id| {
                let node = parsed.document.node(id).unwrap();
                std::str::from_utf8(parsed.source.slice(node.span.range.clone()).unwrap())
                    .unwrap()
                    .trim_end_matches('\n')
                    .to_string()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            comment_texts,
            case["attached_comment_texts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|text| text.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        );
        analysis.validate(&parsed).unwrap();
    }
}

#[test]
fn deleted_rust_owner_takes_its_inline_trailing_comment_with_it() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_delete_owner_trailing_comment_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let result = rust_merge::merge_rust_three_way_with_backend(
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
        RustDialect::Rust,
        rust_merge::RustBackend::Native,
    );

    assert_eq!(result.outcome, ThreeWayMergeOutcome::Clean, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn deleted_rust_owner_takes_its_trailing_block_comment_with_it() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_delete_owner_trailing_block_comment_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let result = rust_merge::merge_rust_three_way_with_backend(
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
        RustDialect::Rust,
        rust_merge::RustBackend::Native,
    );

    assert_eq!(result.outcome, ThreeWayMergeOutcome::Clean, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn deleted_rust_owner_takes_its_multiline_trailing_block_comment_with_it() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../fixtures/polyglot/typed-core/rust_merge3_delete_owner_multiline_trailing_block_comment_with_independent_edit.json"
    ))
    .unwrap();
    let input = &fixture["input"];
    let result = rust_merge::merge_rust_three_way_with_backend(
        input["base"].as_str().unwrap(),
        input["ours"].as_str().unwrap(),
        input["theirs"].as_str().unwrap(),
        RustDialect::Rust,
        rust_merge::RustBackend::Native,
    );

    assert_eq!(result.outcome, ThreeWayMergeOutcome::Clean, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), fixture["expected"]["output"].as_str());
}

#[test]
fn edge_addition_composes_with_one_sided_reorder() {
    let result = rust_merge::merge_rust_three_way_with_backend(
        "fn a() {}\nfn b() {}\n",
        "/// ours docs\nfn ours() {}\nfn a() {}\nfn b() {}\n",
        "fn b() {}\nfn a() {}\n",
        rust_merge::RustDialect::Rust,
        rust_merge::RustBackend::Native,
    );
    assert_eq!(result.outcome, ast_merge::ThreeWayMergeOutcome::Clean, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some("/// ours docs\nfn ours() {}\nfn b() {}\nfn a() {}\n")
    );
}

#[test]
fn conflicting_rust_imports_and_type_names_do_not_double_declare() {
    for backend in [rust_merge::RustBackend::Native, rust_merge::RustBackend::TreeSitter] {
        let group = rust_merge::merge_rust_three_way_with_backend(
            "use crate::{alpha, beta};\nfn stable() {}\n",
            "use crate::{alpha, ours};\nfn stable() {}\n",
            "use crate::{alpha, theirs};\nfn stable() {}\n",
            RustDialect::Rust,
            backend,
        );
        assert_eq!(
            group.outcome,
            ThreeWayMergeOutcome::Conflict,
            "{backend:?}: {:?}",
            group.output
        );

        let same_name = rust_merge::merge_rust_three_way_with_backend(
            "fn stable() {}\n",
            "use std::io::Result;\nfn stable() {}\n",
            "use std::fmt::Result;\nfn stable() {}\n",
            RustDialect::Rust,
            backend,
        );
        assert_eq!(
            same_name.outcome,
            ThreeWayMergeOutcome::Conflict,
            "{backend:?}: {:?}",
            same_name.output
        );

        let type_clash = rust_merge::merge_rust_three_way_with_backend(
            "fn stable() {}\n",
            "struct Item;\nfn stable() {}\n",
            "enum Item {}\nfn stable() {}\n",
            RustDialect::Rust,
            backend,
        );
        assert_eq!(
            type_clash.outcome,
            ThreeWayMergeOutcome::Conflict,
            "{backend:?}: {:?}",
            type_clash.output
        );
    }
}
