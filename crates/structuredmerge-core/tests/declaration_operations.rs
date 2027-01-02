//! The merge-only profiles read through a grammar's tree, and plain text.

use serde_json::json;
use std::sync::{Arc, atomic::AtomicBool};
use structuredmerge_core::*;
use tree_haver::{language_pack_provider::LanguagePackProvider, service::*};

fn run(
    provider: &str,
    profile: &str,
    family: &str,
    operation: &str,
    texts: &[&str],
) -> OperationResult {
    let roles: &[&str] = match operation {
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
    let policy = match operation {
        "merge2" => {
            json!({"directional_merge":"template-into-current","render_policy":"source-preserving"})
        }
        _ => json!({"render_policy":"source-preserving"}),
    };
    let request: OperationRequest = serde_json::from_value(json!({
        "schema":OPERATION_SCHEMA,"request_id":"declarations","operation":operation,
        "sources":sources,"extensions":[],"metadata":{},
        "provider_selection":{"provider_id":provider,"family":family,"dialect":family,
            "profile_id":profile,"required_capabilities":[operation]},
        "parser_selection":{"backend":"walk","preference":[],"required_capabilities":[]},
        "policy":policy,
    }))
    .unwrap();
    let registry = ParserRegistry::default();
    registry
        .register(Arc::new(LanguagePackProvider::new("walk".into(), family.into()).unwrap()))
        .unwrap();
    let context = ExecutionContext {
        cancelled: Arc::new(AtomicBool::new(false)),
        deadline: None,
        max_batch_items: 3,
        max_input_bytes: 100000,
        max_nodes: 10000,
        max_diagnostics: 100,
    };
    let request = request.validate(100000, |_, _| panic!()).unwrap();
    native_operation::execute_native_operation(&request, &registry.snapshot().unwrap(), &context)
        .unwrap()
}

#[test]
fn every_declaration_profile_merges_two_and_three_way() {
    for (provider, profile, family, base, mine, added, merged) in [
        (
            "kernel.c",
            "kernel.c.declarations.v1",
            "c",
            "int f(void);\n",
            "int f(void);\nint g(void);\n",
            "int f(void);\nint h(void);\n",
            "int f(void);\nint g(void);\nint h(void);\n",
        ),
        (
            "kernel.cpp",
            "kernel.cpp.declarations.v1",
            "cpp",
            "class A {\n  int f();\n};\n",
            "class A {\n  int f();\n  int g();\n};\n",
            "class A {\n  int f();\n  int f(int a);\n};\n",
            "class A {\n  int f();\n  int g();\n  int f(int a);\n};\n",
        ),
        (
            "kernel.csharp",
            "kernel.csharp.declarations.v1",
            "csharp",
            "class A {\n  int f;\n}\n",
            "class A {\n  int f;\n  int g;\n}\n",
            "class A {\n  int f;\n  int h;\n}\n",
            "class A {\n  int f;\n  int g;\n  int h;\n}\n",
        ),
        (
            "kernel.java",
            "kernel.java.declarations.v1",
            "java",
            "class A {\n  int f;\n}\n",
            "class A {\n  int f;\n  int g;\n}\n",
            "class A {\n  int f;\n  int h;\n}\n",
            "class A {\n  int f;\n  int g;\n  int h;\n}\n",
        ),
        (
            "kernel.javascript",
            "kernel.javascript.declarations.v1",
            "javascript",
            "class A {\n  f() {}\n}\n",
            "class A {\n  f() {}\n  get v() {}\n}\n",
            "class A {\n  f() {}\n  set v(a) {}\n}\n",
            "class A {\n  f() {}\n  get v() {}\n  set v(a) {}\n}\n",
        ),
    ] {
        let result = run(provider, profile, family, "merge3", &[base, mine, added]);
        assert!(result.ok, "{family}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(merged), "{family}");
        let result = run(provider, profile, family, "merge2", &[added, base]);
        assert!(result.ok, "{family}: {:?}", result.diagnostics);
        assert_eq!(result.output.as_deref(), Some(added), "{family}");
    }
}

#[test]
fn yaml_merges_by_the_grammar_tree() {
    let (provider, profile) = ("kernel.yaml.document", "kernel.yaml.document.v1");
    let result = run(
        provider,
        profile,
        "yaml",
        "merge3",
        &["a:\n  x: 1\n  y: 1\n", "a:\n  x: 2\n  y: 1\n", "a:\n  x: 1\n  y: 2\n"],
    );
    assert_eq!(result.output.as_deref(), Some("a:\n  x: 2\n  y: 2\n"), "{:?}", result.diagnostics);
    let result = run(provider, profile, "yaml", "merge2", &["a: 1\nb: 2\n", "a: 3 # mine\n"]);
    assert_eq!(result.output.as_deref(), Some("a: 3 # mine\nb: 2\n"), "{:?}", result.diagnostics);
}

#[test]
fn text_needs_no_grammar() {
    let (provider, profile) = ("kernel.text", "kernel.text.lines.v1");
    let result = run(
        provider,
        profile,
        "text",
        "merge3",
        &["one two\n\nthree\n", "one 2\n\nthree\n", "one two\n\n3\n"],
    );
    assert_eq!(result.output.as_deref(), Some("one 2\n\n3\n"), "{:?}", result.diagnostics);
    let result = run(provider, profile, "text", "merge3", &["a\n", "b\n", "c\n"]);
    assert!(!result.ok);
    assert_eq!(result.conflicts.len(), 1);
    let result = run(provider, profile, "text", "merge2", &["", ""]);
    assert_eq!(result.output.as_deref(), Some(""), "{:?}", result.diagnostics);
}

#[test]
fn dotenv_reads_unquoted_apostrophes_and_merges_by_key() {
    let (provider, profile) = ("kernel.dotenv", "kernel.dotenv.document.v1");
    // Unquoted values like `it's` are valid in .env (rejected by a bash grammar).
    let result = run(
        provider,
        profile,
        "dotenv",
        "merge2",
        &["# Greeting\nMSG=it's fine\nNEW_KEY=1\n", "MSG=it's custom\n"],
    );
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some("MSG=it's custom\nNEW_KEY=1\n"),
        "{:?}",
        result.diagnostics
    );

    // `export KEY=value` and `KEY=value` share the same key identity and never repeat.
    let result =
        run(provider, profile, "dotenv", "merge2", &["FOO=1\nBAR=2\n", "export FOO=custom\n"]);
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some("export FOO=custom\nBAR=2\n"),
        "{:?}",
        result.diagnostics
    );

    // Three-way merge keeps project removals and edits while adding new template keys.
    let result = run(
        provider,
        profile,
        "dotenv",
        "merge3",
        &["A=1\nB=1\nC=1\n", "A=mine\nC=1\n", "A=1\nB=1\nC=2\nD=it's new\n"],
    );
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some("A=mine\nC=2\nD=it's new\n"),
        "{:?}",
        result.diagnostics
    );

    // Multi-line quoted values and inline comments parse cleanly.
    let result = run(
        provider,
        profile,
        "dotenv",
        "merge2",
        &["CERT=\"line1\nline2\" # inline\nNEXT=2\n", "CERT=\"mine1\nmine2\"\n"],
    );
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(
        result.output.as_deref(),
        Some("CERT=\"mine1\nmine2\"\nNEXT=2\n"),
        "{:?}",
        result.diagnostics
    );

    // Duplicate variable names in one file are rejected rather than appended.
    let result =
        run(provider, profile, "dotenv", "merge2", &["FOO=1\nexport FOO=2\n", "FOO=custom\n"]);
    assert!(!result.ok);
    assert!(
        result.diagnostics.iter().any(|d| matches!(
            d,
            DiagnosticRecord::Canonical(c) if c.code == "dotenv.duplicate_key"
        )),
        "{:?}",
        result.diagnostics
    );

    // Unclosed quotes and invalid lines fail closed with a parse error.
    let result = run(provider, profile, "dotenv", "merge2", &["A=1\n", "BROKEN=\"unclosed\n"]);
    assert!(!result.ok);
    assert!(
        result.diagnostics.iter().any(|d| matches!(
            d,
            DiagnosticRecord::Canonical(c)
                if c.category == structuredmerge_core::PortableCategory::ParseError
        )),
        "{:?}",
        result.diagnostics
    );
}

#[test]
fn gitignore_merges_patterns_preserving_leading_and_escaped_spaces() {
    let (provider, profile) = ("kernel.gitignore", "kernel.gitignore.document.v1");
    // Two-way merge appends missing template rules and preserves leading/escaped spaces.
    let result = run(
        provider,
        profile,
        "gitignore",
        "merge2",
        &["# Build\n*.log\n/pkg/\n", "*.log\n Gemfile.lock\nfoo\\ \n"],
    );
    assert!(result.ok, "{:?}", result.diagnostics);
    let out = result.output.as_deref().unwrap();
    assert!(out.contains("*.log\n"), "{out:?}");
    assert!(out.contains(" Gemfile.lock\n"), "{out:?}");
    assert!(out.contains("foo\\ \n"), "{out:?}");
    assert!(out.contains("/pkg/\n"), "{out:?}");

    // Three-way merge keeps project removals out and drops retired template rules.
    let result = run(
        provider,
        profile,
        "gitignore",
        "merge3",
        &["*.log\n.env\n/pkg/\n", "*.log\n/pkg/\ncustom/\n", "*.log\n.env\n/tmp/\n"],
    );
    assert!(result.ok, "{:?}", result.diagnostics);
    let out = result.output.as_deref().unwrap();
    assert!(out.contains("*.log\n"), "{out:?}");
    assert!(out.contains("custom/\n"), "{out:?}");
    assert!(out.contains("/tmp/\n"), "{out:?}");
    assert!(!out.contains(".env"), "{out:?}");
    assert!(!out.contains("/pkg/"), "{out:?}");
}

#[test]
fn gitignore_walk_accepts_unterminated_rules_and_comments() {
    let provider = "kernel.gitignore";
    let profile = "kernel.gitignore.document.v1";
    let current = "# preserved café\n/vendor/";
    let result = run(provider, profile, "gitignore", "merge2", &[current, current]);
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some(current));

    let result =
        run(provider, profile, "gitignore", "merge2", &["/vendor/\n*.log", "# preserved café"]);
    assert!(result.ok, "{:?}", result.diagnostics);
    assert!(result.output.unwrap().contains("# preserved café\n"));

    let result = run(provider, profile, "gitignore", "merge2", &["/vendor/", "# preserved café"]);
    assert!(result.ok, "{:?}", result.diagnostics);
    assert_eq!(result.output.as_deref(), Some("# preserved café\n/vendor/"));
}

#[test]
fn a_two_way_merge_that_falls_back_to_text_says_so() {
    // The template's key cannot stand beside an indented mapping.
    let texts = ["b: 1\n", "  a: 1\n"];
    let result = run("kernel.yaml.document", "kernel.yaml.document.v1", "yaml", "merge2", &texts);
    assert!(result.ok);
    assert_eq!(result.output.as_deref(), Some(texts[1]));
    let [DiagnosticRecord::Canonical(diagnostic)] = result.diagnostics.as_slice() else {
        panic!("{:?}", result.diagnostics)
    };
    assert_eq!(diagnostic.code, "merge2.merged_as_text");
    assert_eq!(diagnostic.severity, DiagnosticSeverity::Warning);
    assert!(!diagnostic.blocking);
}
