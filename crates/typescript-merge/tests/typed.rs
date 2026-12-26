use std::sync::{Arc, atomic::AtomicBool};
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*, source::*};
use typescript_merge::{TypeScriptDialect, typed};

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
                LanguagePackProvider::new("typescript.test".into(), language.into()).unwrap(),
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
                        backend_id: Some("typescript.test".into()),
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

const BASE: &str =
    "import { x } from 'x';\n// é\nexport function f() { return 1; }\nfunction g() { return 1; }\n";
const OURS: &str =
    "import { x } from 'x';\n// é\nexport function f() { return 2; }\nfunction g() { return 1; }\n";
const THEIRS: &str =
    "import { x } from 'x';\n// é\nexport function f() { return 1; }\nfunction g() { return 2; }\n";

#[test]
fn analysis_retains_supported_owner_kinds_and_complete_wrapper_spans() {
    let source = "import { x } from 'x';\n// é\nexport class C {}\nenum E { A }\nexport function f() {}\ndeclare function signature(): void;\ninterface I {}\ndeclare namespace N {}\ntype T = string;\nconst v = 1;\n";
    for language in ["typescript", "tsx"] {
        let parser = Parser::new(language);
        let parsed = parser.parse(source, SourceRole::Source);
        let analysis = typed::analysis(&parsed).unwrap_or_else(|error| {
            let nodes = parsed.normalized_nodes().unwrap();
            let index = tree_haver::NormalizedTreeIndex::new(&nodes).unwrap();
            let root = index.root(parsed.document.output().root_id.as_deref().unwrap()).unwrap();
            panic!(
                "{language}: {error}: {:?}",
                index
                    .children(root)
                    .iter()
                    .map(|n| (&n.kind, &n.source_fragment))
                    .collect::<Vec<_>>()
            );
        });
        assert_eq!(
            analysis.document.owners.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(),
            [
                "/class:C",
                "/enum:E",
                "/function:f",
                "/function_signature:signature",
                "/interface:I",
                "/internal_module:N",
                "/type_alias:T",
                "/variables:v"
            ]
        );
        for owner in &analysis.document.owners {
            let ids = &analysis.owner_node_ids[&owner.id];
            assert_eq!(ids.len(), 1);
            let node = parsed.document.output().nodes.iter().find(|n| n.id == ids[0]).unwrap();
            assert!(node.span.range.start_byte >= owner.start_byte);
            assert!(node.span.range.end_byte <= owner.end_byte);
            assert_eq!(
                &parsed.source.bytes()[owner.start_byte..owner.end_byte],
                owner.fingerprint.as_bytes()
            );
            for comment_id in
                analysis.attached_comment_node_ids.get(&owner.id).into_iter().flatten()
            {
                assert_eq!(
                    parsed.document.node(comment_id).unwrap().role,
                    tree_haver::NodeRole::Comment
                );
            }
        }
        assert_eq!(analysis.document.owners[0].fingerprint, "export class C {}");
        assert!(!analysis.attached_comment_node_ids.contains_key("/class:C"));
        assert_eq!(analysis.document.owners[3].fingerprint, "declare function signature(): void;");
        // The retained policy uses the native name-field fragment even for a
        // binding pattern. This is opaque identity, not per-binding ownership.
        let pattern = parser.parse("const { a } = value;\n", SourceRole::Source);
        assert_eq!(typed::owners(&pattern).unwrap().owners[0].id, "/variables:{ a }");
        let mut wrong = parsed.clone();
        wrong.source = parser.parse(BASE, SourceRole::Source).source;
        assert!(typed::analysis(&wrong).is_err());
    }
}

#[test]
fn unsupported_wrappers_ambiguous_owners_and_wrong_parsers_fail_closed() {
    let parser = Parser::new("typescript");
    // Preserve the existing single-wrapper/single-owner boundary, rather than
    // interpreting nested exports or overload sets in host code.
    for source in [
        "import { x } from 'x';\n",
        "export const v = 1;\n",
        "const a = 1, b = 2;\n",
        "export default 1;\n",
        "namespace N {}\n",
        "function f() {}\nfunction f() {}\n",
        "function f( {",
        "function View() { return <div/>; }\n",
    ] {
        assert!(typed::analysis(&parser.parse(source, SourceRole::Source)).is_err(), "{source}");
    }
    assert!(
        typed::analysis(&Parser::new("rust").parse("fn f() {}\n", SourceRole::Source)).is_err()
    );
}

/// The walk merges parsed TypeScript sources: an edit on each side, edits to
/// separate declarators of one statement, and a member added to a class each
/// side also changed.
#[test]
fn the_walk_merges_parsed_typescript_sources() {
    use ast_merge::recursive_merge::MergeMode;
    for (language, texts, expected) in [
        (
            "typescript",
            [BASE, OURS, THEIRS],
            "import { x } from 'x';\n// é\nexport function f() { return 2; }\nfunction g() { return 2; }\n",
        ),
        (
            "typescript",
            [
                "const first = 1, second = 2;\n",
                "const first = 3, second = 2;\n",
                "const first = 1, second = 4;\n",
            ],
            "const first = 3, second = 4;\n",
        ),
        (
            "typescript",
            [
                "import { a } from 'm';\nclass C {\n  one() { return 1; }\n}\n",
                "import { a, b } from 'm';\nclass C {\n  one() { return 2; }\n}\n",
                "import { a } from 'm';\nclass C {\n  one() { return 1; }\n  two() {}\n}\n",
            ],
            "import { a, b } from 'm';\nclass C {\n  one() { return 2; }\n  two() {}\n}\n",
        ),
        (
            "tsx",
            [
                "function View() { return <div>one</div>; }\nfunction f() { return 1; }\n",
                "function View() { return <div>two</div>; }\nfunction f() { return 1; }\n",
                "function View() { return <div>one</div>; }\nfunction f() { return 2; }\n",
            ],
            "function View() { return <div>two</div>; }\nfunction f() { return 2; }\n",
        ),
    ] {
        let parser = Parser::new(language);
        let [base, ours, theirs] = parser.inputs(texts);
        let merged = typescript_merge::recursive::merge(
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

/// Each side imports one name from a different module: the walk would keep
/// both and bind the name twice, so the result is held to the text merge,
/// which leaves the conflict to the reader.
#[test]
fn two_imports_of_one_name_do_not_merge_cleanly() {
    let merged = typescript_merge::merge_typescript_three_way(
        "function f() {}\n",
        "import { x } from 'a';\nfunction f() {}\n",
        "import { x } from 'b';\nfunction f() {}\n",
        TypeScriptDialect::TypeScript,
    );
    assert_ne!(merged.outcome, ast_merge::ThreeWayMergeOutcome::Clean, "{:?}", merged.output);
}
