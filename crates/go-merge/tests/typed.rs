use ast_merge::recursive_merge::MergeMode;
use go_merge::typed;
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

fn walk(
    parser: &Parser,
    base: &ParsedResult,
    ours: &ParsedResult,
    theirs: &ParsedResult,
) -> ast_merge::recursive_merge::FlooredMerge {
    go_merge::recursive::merge(Some(base), ours, theirs, MergeMode::three_way(), &|text| {
        Some(parser.parse(text, SourceRole::Output))
    })
    .unwrap()
}

const BASE: &str =
    "package main\n\nfunc left() int { return 1 }\n\nfunc right() int { return 1 }\n";
const OURS: &str =
    "package main\n\nfunc left() int { return 2 }\n\nfunc right() int { return 1 }\n";
const THEIRS: &str =
    "package main\n\nfunc left() int { return 1 }\n\nfunc right() int { return 2 }\n";

#[test]
fn analysis_owns_imports_and_preserves_native_function_references() {
    let parser = Parser::new("go");
    let parsed = parser.parse(
        "package main\nimport \"fmt\"\n// é\nfunc f() { fmt.Println(\"雪\") }\n",
        SourceRole::Source,
    );
    let analysis = typed::analysis(&parsed).unwrap();
    analysis.validate(&parsed).unwrap();
    assert_eq!(analysis.document.owners.len(), 3);
    let package =
        analysis.document.owners.iter().find(|owner| owner.id == "/package:main").unwrap();
    assert_eq!(package.start_line, 1);
    let import =
        analysis.document.owners.iter().find(|owner| owner.id.starts_with("/import:")).unwrap();
    assert_eq!(import.start_line, 2);
    assert!(import.fingerprint.contains("import \"fmt\""));
    let owner = analysis.document.owners.iter().find(|owner| owner.id == "/function:f").unwrap();
    let ids = &analysis.owner_node_ids[&owner.id];
    assert_eq!(ids.len(), 2);
    let nodes = ids.iter().map(|id| parsed.document.node(id).unwrap()).collect::<Vec<_>>();
    assert!(nodes.iter().any(|node| node.native_type == "comment"));
    let function = nodes.iter().find(|node| node.native_type == "function_declaration").unwrap();
    assert!(owner.start_byte < function.span.range.start_byte);
    assert_eq!(function.span.range.end_byte, owner.end_byte);
    assert_eq!(
        owner.fingerprint.as_bytes(),
        &parsed.source.bytes()[owner.start_byte..owner.end_byte]
    );
    let gaps = analysis.layout_gaps().unwrap();
    assert!(gaps.iter().all(|gap| {
        !parsed.source.slice(gap.range.clone()).unwrap().windows(4).any(|window| window == b"fmt\"")
    }));
    let mut wrong = parsed.clone();
    wrong.source = parser.parse(BASE, SourceRole::Source).source;
    assert!(typed::analysis(&wrong).is_err());
}

#[test]
fn a_membership_change_merges_with_an_edit_elsewhere() {
    let parser = Parser::new("go");
    let added = format!("{OURS}\nfunc added() {{}}\n");
    for (name, texts, expected) in [
        (
            "theirs adds an owner",
            [BASE.to_string(), OURS.to_string(), format!("{BASE}\nfunc added() {{}}\n")],
            added.clone(),
        ),
        (
            "theirs deletes an owner",
            [
                BASE.to_string(),
                OURS.to_string(),
                "package main\n\nfunc left() int { return 1 }\n".into(),
            ],
            "package main\n\nfunc left() int { return 2 }\n".to_string(),
        ),
        (
            "ours adds an owner while theirs equals base",
            [BASE.to_string(), added.clone(), BASE.to_string()],
            added.clone(),
        ),
    ] {
        let [base, ours, theirs] = parser.inputs([&texts[0], &texts[1], &texts[2]]);
        let result = walk(&parser, &base, &ours, &theirs);
        assert!(result.outcome.is_clean(), "{name}: {:?}", result.outcome.conflicts);
        assert_eq!(result.output, expected, "{name}");
    }
}

#[test]
fn a_package_rename_merges_with_an_edit_on_the_other_side() {
    let parser = Parser::new("go");
    let renamed = BASE.replace("package main", "package changed");
    let [base, ours, theirs] = parser.inputs([BASE, OURS, &renamed]);
    let result = walk(&parser, &base, &ours, &theirs);
    assert!(result.outcome.is_clean(), "{:?}", result.outcome.conflicts);
    assert_eq!(result.output, OURS.replace("package main", "package changed"));
}

#[test]
fn analysis_preserves_parser_recovery_nodes_as_unowned_layout() {
    let parser = Parser::new("go");
    let source = "package main\nfunc f() { return }\nfunc () {}\n";
    let parsed = parser.parse(source, SourceRole::Source);
    let analysis = typed::analysis(&parsed).unwrap();

    assert_eq!(
        analysis.document.owners.iter().map(|owner| owner.id.as_str()).collect::<Vec<_>>(),
        vec!["/package:main", "/function:f"]
    );
    let unowned = analysis
        .layout_gaps()
        .unwrap()
        .iter()
        .flat_map(|gap| parsed.source.slice(gap.range.clone()).unwrap())
        .copied()
        .collect::<Vec<_>>();
    assert!(String::from_utf8(unowned).unwrap().contains("func () {}"));
}

#[test]
fn analysis_projects_go_types_constants_and_methods_with_native_identities() {
    let parser = Parser::new("go");
    let source = "package main\n\ntype Widget struct{}\n\nconst Version, Alias = 1, 2\n\nfunc (w Widget) Name() string { return \"old\" }\n";
    let parsed = parser.parse(source, SourceRole::Source);
    let analysis = typed::analysis(&parsed).unwrap();
    let ids = analysis.document.owners.iter().map(|owner| owner.id.as_str()).collect::<Vec<_>>();
    assert_eq!(
        ids,
        ["/package:main", "/type:Widget", "/const:Version,Alias", "/method:Widget.Name"]
    );

    let grouped = parser.parse(
        "package main\n\ntype (\n    Widget struct{}\n    Count int\n)\n\nconst (\n    First = 1\n    Second = 2\n)\n",
        SourceRole::Source,
    );
    let grouped_analysis = typed::analysis(&grouped).unwrap();
    let grouped_ids =
        grouped_analysis.document.owners.iter().map(|owner| owner.id.as_str()).collect::<Vec<_>>();
    assert_eq!(
        grouped_ids,
        ["/package:main", "/type_group:Widget;Count", "/const_group:First;Second"]
    );
}

#[test]
fn unsupported_syntax_fails_analysis() {
    let parser = Parser::new("go");
    for text in [
        "package main\nfunc f() {}\nfunc f() {}\n",
        "package main\nfunc f( {\n",
        "package main; func f() {}\n",
    ] {
        assert!(typed::analysis(&parser.parse(text, SourceRole::Source)).is_err(), "{text}");
    }
    assert!(
        typed::analysis(&Parser::new("bash").parse("f() { :; }\n", SourceRole::Source)).is_err()
    );
}

#[test]
fn analysis_projects_grouped_variables_as_stable_whole_declaration_owners() {
    let parser = Parser::new("go");
    let parsed = parser.parse(
        "package main\nvar (\n left = 1\n right = 2\n)\nfunc stable() {}\n",
        SourceRole::Source,
    );
    let analysis = typed::analysis(&parsed).unwrap();
    assert_eq!(analysis.document.owners.len(), 3);
    assert!(analysis.document.owners.iter().any(|owner| owner.id == "/package:main"));
    assert!(analysis.document.owners.iter().any(|owner| owner.id == "/var_group:left;right"));
}

#[test]
fn a_merged_text_that_cannot_be_parsed_again_is_not_a_clean_result() {
    let parser = Parser::new("go");
    let [base, ours, theirs] = parser.inputs([BASE, OURS, THEIRS]);
    let unparsed =
        go_merge::recursive::merge(Some(&base), &ours, &theirs, MergeMode::three_way(), &|_| None)
            .unwrap();
    assert!(!unparsed.outcome.is_clean());
    assert_eq!(unparsed.outcome.conflicts[0].level, "root");

    let rejected =
        go_merge::recursive::merge(Some(&base), &ours, &theirs, MergeMode::three_way(), &|_| {
            Some(parser.parse("package main\nfunc f( {\n", SourceRole::Output))
        })
        .unwrap();
    assert!(!rejected.outcome.is_clean());
}

/// An interstitial blank-line gap is controlled by the owner that follows it, so an owner
/// appended from theirs arrives with the gap that preceded it there.
#[test]
fn owners_added_on_both_sides_keep_the_blank_line_each_one_controls() {
    let parser = Parser::new("go");
    let base = "package main\n\nfunc main() {}\n";
    let ours = "package main\n\nfunc main() {}\n\nfunc ours() string {\n\treturn \"ours\"\n}\n";
    let merged = "package main\n\nfunc main() {}\n\nfunc ours() string {\n\treturn \"ours\"\n}\n";
    for (name, theirs, expected) in [
        (
            "one blank line",
            "package main\n\nfunc main() {}\n\nfunc theirs() string {\n\treturn \"theirs\"\n}\n",
            format!("{merged}\nfunc theirs() string {{\n\treturn \"theirs\"\n}}\n"),
        ),
        (
            "two blank lines",
            "package main\n\nfunc main() {}\n\n\nfunc theirs() {}\n",
            format!("{merged}\n\nfunc theirs() {{}}\n"),
        ),
        (
            "no blank line",
            "package main\n\nfunc main() {}\nfunc theirs() {}\n",
            format!("{merged}func theirs() {{}}\n"),
        ),
        (
            "two owners, each with its own gap",
            "package main\n\nfunc main() {}\n\nfunc theirs() {}\n\n\nfunc more() {}\n",
            format!("{merged}\nfunc theirs() {{}}\n\n\nfunc more() {{}}\n"),
        ),
        // A Go owner starts at its doc comment, so the gap before that comment is the gap
        // before the owner.
        (
            "a gap before the appended owner's doc comment",
            "package main\n\nfunc main() {}\n\n// theirs is documented.\nfunc theirs() {}\n",
            format!("{merged}\n// theirs is documented.\nfunc theirs() {{}}\n"),
        ),
    ] {
        let [base, ours, theirs] = parser.inputs([base, ours, theirs]);
        let result = walk(&parser, &base, &ours, &theirs);
        assert!(result.outcome.is_clean(), "{name}: {:?}", result.outcome.conflicts);
        assert_eq!(result.output, expected, "{name}");
    }
}

/// The blank lines above a declaration are a unit of their own: they are merged apart from the
/// declaration below them.
#[test]
fn the_gap_above_a_declaration_is_merged_apart_from_it() {
    let parser = Parser::new("go");
    for (name, base, ours, theirs, expected) in [
        (
            "one side adds the gap, the other edits the declaration below it",
            "package main\n\nfunc a() {}\nfunc b() {}\n",
            "package main\n\nfunc a() {}\n\nfunc b() {}\n",
            "package main\n\nfunc a() {}\nfunc b() { println() }\n",
            "package main\n\nfunc a() {}\n\nfunc b() { println() }\n",
        ),
        (
            "an added declaration keeps the gap that followed it",
            "package main\n\nfunc z() {}\n",
            "package main\n\nfunc o() {}\n\nfunc z() {}\n",
            "package main\n\nfunc t() {}\n\nfunc z() {}\n",
            "package main\n\nfunc o() {}\n\nfunc t() {}\n\nfunc z() {}\n",
        ),
        (
            "a gap above a removed declaration's comment stays below the one before it",
            "package main\n\nfunc a() {}\n// c\nfunc c() {}\nfunc d() {}\n",
            "package main\n\nfunc a() {}\n\n// c\nfunc c() {}\nfunc d() {}\n",
            "package main\n\nfunc a() {}\nfunc d() {}\n",
            "package main\n\nfunc a() {}\n\nfunc d() {}\n",
        ),
        (
            "a removed declaration takes its own gap with it",
            "package main\n\nfunc a() {}\n\nfunc c() {}\nfunc d() {}\n",
            "package main\n\nfunc a() { println() }\n\nfunc c() {}\nfunc d() {}\n",
            "package main\n\nfunc a() {}\nfunc d() {}\n",
            "package main\n\nfunc a() { println() }\nfunc d() {}\n",
        ),
    ] {
        let [base, ours, theirs] = parser.inputs([base, ours, theirs]);
        let result = walk(&parser, &base, &ours, &theirs);
        assert!(result.outcome.is_clean(), "{name}: {:?}", result.outcome.conflicts);
        assert_eq!(result.output, expected, "{name}");
    }
}

/// Each spec of a grouped import is an owner of its own, so import changes on both sides
/// merge to the union of the two sets instead of replacing one whole group with another.
#[test]
fn grouped_import_specs_merge_one_by_one() {
    let parser = Parser::new("go");
    let body = "\nfunc main() {\n\tfmt.Println(\"demo\")\n}\n";
    let group = |specs: &[&str]| {
        let lines = specs.iter().map(|spec| format!("\t{spec}\n")).collect::<String>();
        format!("package main\n\nimport (\n{lines})\n{body}")
    };
    for (name, base, ours, theirs, expected) in [
        (
            "both sides add an import to a group",
            group(&["\"fmt\""]),
            group(&["\"fmt\"", "\"os\""]),
            group(&["\"fmt\"", "\"strings\""]),
            group(&["\"fmt\"", "\"os\"", "\"strings\""]),
        ),
        (
            "both sides turn a single import into a group and add to it",
            format!("package main\n\nimport \"fmt\"\n{body}"),
            group(&["\"fmt\"", "\"os\""]),
            group(&["\"fmt\"", "\"strings\""]),
            group(&["\"fmt\"", "\"os\"", "\"strings\""]),
        ),
        (
            "one side adds an import, the other edits a function",
            group(&["\"fmt\""]),
            group(&["\"fmt\"", "\"os\""]),
            group(&["\"fmt\""]).replace("demo", "edited"),
            group(&["\"fmt\"", "\"os\""]).replace("demo", "edited"),
        ),
        (
            "one side edits the comment above a spec, the other adds an import",
            group(&["\"fmt\"", "// used by main\n\t\"os\""]),
            group(&["\"fmt\"", "// used by main\n\t\"os\"", "\"strings\""]),
            group(&["\"fmt\"", "// shared by main\n\t\"os\""]),
            group(&["\"fmt\"", "// shared by main\n\t\"os\"", "\"strings\""]),
        ),
        (
            "one side removes an import, the other adds one",
            group(&["\"fmt\"", "\"os\""]),
            group(&["\"fmt\""]),
            group(&["\"fmt\"", "\"os\"", "\"strings\""]),
            group(&["\"fmt\"", "\"strings\""]),
        ),
    ] {
        let [base, ours, theirs] = parser.inputs([base.as_str(), ours.as_str(), theirs.as_str()]);
        let result = walk(&parser, &base, &ours, &theirs);
        assert!(result.outcome.is_clean(), "{name}: {:?}", result.outcome.conflicts);
        assert_eq!(result.output, expected, "{name}");
    }
}
