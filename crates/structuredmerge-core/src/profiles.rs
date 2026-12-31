//! Static operation profile and native entry-point scope, not registry negotiation.
use crate::OperationKind;
use serde::{Deserialize, Serialize};

pub(crate) const YAML_MAPPING: &str = "kernel.yaml.native_mapping.v1";
pub(crate) const PYTHON_DECLARATIONS: &str = "kernel.python.native_declarations.v1";
pub(crate) const JSON_NESTED: &str = "kernel.json.nested.v1";
pub(crate) const GIT_JSON: &str = "kernel.git.json.v1";
pub(crate) const BASH_OWNERS: &str = "kernel.bash.owners.v1";
pub(crate) const GO_OWNERS: &str = "kernel.go.owners.v1";
pub(crate) const RUST_OWNERS: &str = "kernel.rust.owners.v1";
pub(crate) const TYPESCRIPT_OWNERS: &str = "kernel.typescript.owners.v1";
pub(crate) const TOML_DOCUMENT: &str = "kernel.toml.document.v1";
pub(crate) const RBS_DECLARATIONS: &str = "kernel.rbs.declarations.v1";
pub(crate) const MARKDOWN_SECTIONS: &str = "kernel.markdown.sections.v1";
pub(crate) const RUBY_STATEMENTS: &str = "kernel.ruby.statements.v1";
pub(crate) const C_DECLARATIONS: &str = "kernel.c.declarations.v1";
pub(crate) const CPP_DECLARATIONS: &str = "kernel.cpp.declarations.v1";
pub(crate) const CSHARP_DECLARATIONS: &str = "kernel.csharp.declarations.v1";
pub(crate) const JAVA_DECLARATIONS: &str = "kernel.java.declarations.v1";
pub(crate) const JAVASCRIPT_DECLARATIONS: &str = "kernel.javascript.declarations.v1";
pub(crate) const TEXT_LINES: &str = "kernel.text.lines.v1";
pub(crate) const DOTENV_DOCUMENT: &str = "kernel.dotenv.document.v1";
pub(crate) const GITIGNORE_DOCUMENT: &str = "kernel.gitignore.document.v1";
pub(crate) const YAML_DOCUMENT: &str = "kernel.yaml.document.v1";

const ALL_OPERATIONS: &[OperationKind] =
    &[OperationKind::Analyze, OperationKind::Diff2, OperationKind::Merge2, OperationKind::Merge3];
const YAML_OPERATIONS: &[OperationKind] =
    &[OperationKind::Analyze, OperationKind::Diff2, OperationKind::Merge3];
const GIT_OPERATIONS: &[OperationKind] = &[OperationKind::Merge3];
/// A family with no owner model: merges only, by the recursive walk.
const MERGE_OPERATIONS: &[OperationKind] = &[OperationKind::Merge2, OperationKind::Merge3];

pub(crate) fn operation_parse_options(id: &str, operation: OperationKind) -> crate::ParseOptions {
    if matches!(id, JSON_NESTED | GIT_JSON) {
        if operation == OperationKind::Analyze {
            crate::ParseOptions {
                comments: true,
                tokens: false,
                diagnostics: true,
                native_extensions: true,
            }
        } else {
            crate::ParseOptions::default()
        }
    } else if profile_operations(id) == MERGE_OPERATIONS {
        // The walk reads the tree alone: no optional channel is required,
        // so a parser without an extension channel (Prism) is eligible.
        crate::ParseOptions {
            comments: false,
            tokens: false,
            diagnostics: false,
            native_extensions: false,
        }
    } else {
        // Native owner profiles retain layout as bytes; only the extension
        // channel is required, not optional comment/token/diagnostic channels.
        crate::ParseOptions {
            comments: false,
            tokens: false,
            diagnostics: false,
            native_extensions: true,
        }
    }
}

pub(crate) fn profile_operations(id: &str) -> &'static [OperationKind] {
    match id {
        YAML_MAPPING => YAML_OPERATIONS,
        GIT_JSON => GIT_OPERATIONS,
        MARKDOWN_SECTIONS
        | RBS_DECLARATIONS
        | RUBY_STATEMENTS
        | TOML_DOCUMENT
        | C_DECLARATIONS
        | CPP_DECLARATIONS
        | CSHARP_DECLARATIONS
        | JAVA_DECLARATIONS
        | JAVASCRIPT_DECLARATIONS
        | TEXT_LINES
        | DOTENV_DOCUMENT
        | GITIGNORE_DOCUMENT
        | YAML_DOCUMENT => MERGE_OPERATIONS,
        JSON_NESTED | PYTHON_DECLARATIONS | BASH_OWNERS | GO_OWNERS | RUST_OWNERS
        | TYPESCRIPT_OWNERS => ALL_OPERATIONS,
        _ => &[],
    }
}

/// Static implemented profile scope, not a successful parser/merge observation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OperationProfileDeclaration {
    pub id: String,
    pub provider_id: String,
    pub family: String,
    /// Explicit dialect selectors accepted in addition to an absent selector.
    pub explicit_dialects: Vec<String>,
    pub operations: Vec<OperationKind>,
    pub semantic_runtime: String,
    pub parser_contract: String,
    pub required_native_extension: Option<String>,
    /// None means not probed; listing a declaration never loads a parser.
    pub parser_available: Option<bool>,
    pub syntax_scope: Vec<String>,
    pub limitations: Vec<String>,
    pub experimental: bool,
    pub approved_as_default: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OperationProfileCatalog {
    pub schema: String,
    pub profiles: Vec<OperationProfileDeclaration>,
}

/// Declarations for execute_operation, distinct from the two existing explicit
/// native entry points. All requests still undergo syntax/policy/parse checks.
pub fn operation_profile_catalog() -> OperationProfileCatalog {
    let native = native_merge_profiles();
    let mut profiles = vec![];
    for (id, provider, family, dialects, scope, limits) in [
        (
            BASH_OWNERS,
            "kernel.bash",
            "bash",
            vec!["bash"],
            "top-level functions, variable assignments and literal test_expect_success calls",
            "whole owners only; dynamic titles, duplicate identities and unsupported top-level constructs fail closed",
        ),
        (
            GIT_JSON,
            "kernel.git.json",
            "json",
            vec!["json", "jsonc", "json5"],
            "JSON-family three-way merges by the recursive walk, with the caller's conflict marker width and labels",
            "merge3 only; a conflict review merges everything outside its conflict blocks and is not a resolved merge",
        ),
        (
            GO_OWNERS,
            "kernel.go",
            "go",
            vec!["go"],
            "top-level package, import, function, method, type, const, and variable declarations as whole owners",
            "imports are whole owners without semantic reconciliation; no nested-body merge; grouped member identity changes and unsupported top-level constructs fail closed",
        ),
        (
            JSON_NESTED,
            "kernel.json",
            "json",
            vec!["json", "jsonc", "json5"],
            "merges by the recursive walk: object members by name and array elements by text, at every depth, on one line or many; analyze and diff2 over nested object members with arrays and scalars whole",
            "analyze and diff2 fail closed on duplicate identities; a merge copies input bytes only, so a comma neither side has cannot be added; comma-first layout is merged as text",
        ),
        (
            MARKDOWN_SECTIONS,
            "kernel.markdown",
            "markdown",
            vec!["markdown"],
            "merges by the recursive walk: sections by the text of their ATX heading, nested to any depth, and link reference definitions by label; every other block in order, identified by its text",
            "merge2 and merge3 only; order carries meaning, so different blocks added at one place conflict; lists, tables, quotes and code blocks merge as lines; a setext heading does not open a section; a renamed heading is a removed and an added section",
        ),
        (PYTHON_DECLARATIONS, "kernel.python", "python", vec![], "", ""),
        (
            RBS_DECLARATIONS,
            "kernel.rbs",
            "rbs",
            vec!["rbs"],
            "merges by the recursive walk: declarations by kind and name; the members of classes, modules and interfaces at every depth, methods by name and singleton, attributes by kind and name",
            "merge2 and merge3 only; the overloads of one method are one text; a member under a changed visibility marker is not re-checked",
        ),
        (
            RUBY_STATEMENTS,
            "kernel.ruby",
            "ruby",
            vec!["ruby", "gemfile"],
            "merges by the recursive walk over a Prism or tree-sitter tree: classes, modules and singleton classes by name with their members at every depth; methods by name and receiver; assignments by what they assign; calls by method and first argument, or by receiver when they assign, descending into a block",
            "merge2 and merge3 only; a file's and a block's statements are ordered, so different statements added at one place conflict; a method body is merged as lines; a method whose parameters change is the same method; no Ruby semantic equivalence claim",
        ),
        (
            RUST_OWNERS,
            "kernel.rust",
            "rust",
            vec!["rust"],
            "top-level const, enum, function, module, static, struct, trait, type and union declarations",
            "no impl blocks, macro semantics or nested-body merge; membership plus existing-owner edits conflict",
        ),
        (
            TOML_DOCUMENT,
            "kernel.toml",
            "toml",
            vec!["toml"],
            "merges by the recursive walk: a document's pairs and tables by key, a table's pairs by key, inline tables and arrays member by member on one line or many, arrays of tables by occurrence",
            "merge2 and merge3 only; a table and the dotted keys that name the same value are different keys, as are a key written quoted and bare; a merge copies input bytes only, so a comma neither side has cannot be added",
        ),
        (
            TYPESCRIPT_OWNERS,
            "kernel.typescript",
            "typescript",
            vec!["typescript", "tsx"],
            "named top-level declarations and supported single-owner wrappers; TSX uses its own grammar",
            "no nested-body merge or compiler semantics; duplicate, multi-owner and unsupported nested wrappers fail closed",
        ),
        (
            C_DECLARATIONS,
            "kernel.c",
            "c",
            vec!["c"],
            "merges by the recursive walk: functions, prototypes, variables, types, macros and includes by name, inside include guards and preprocessor branches; struct and union fields in order",
            "merge2 and merge3 only; function bodies and enums merge as lines; a header whose braces are split across preprocessor branches does not parse",
        ),
        (
            CPP_DECLARATIONS,
            "kernel.cpp",
            "cpp",
            vec!["cpp"],
            "merges by the recursive walk: the C declarations, with functions by name and parameter types; namespaces, linkage blocks, classes and class templates by name with their members at every depth, each in its access section",
            "merge2 and merge3 only; function bodies and enums merge as lines; a header whose braces are split across preprocessor branches does not parse; overload identity is textual",
        ),
        (
            CSHARP_DECLARATIONS,
            "kernel.csharp",
            "csharp",
            vec!["csharp"],
            "merges by the recursive walk: usings, namespaces and types by name with their members at every depth; methods, constructors, indexers and operators by parameter types",
            "merge2 and merge3 only; member bodies, accessors and enums merge as lines; overload identity is textual",
        ),
        (
            JAVA_DECLARATIONS,
            "kernel.java",
            "java",
            vec!["java"],
            "merges by the recursive walk: the package, imports and types by name with their members at every depth; methods and constructors by parameter types",
            "merge2 and merge3 only; member bodies and enums merge as lines; overload identity is textual",
        ),
        (
            JAVASCRIPT_DECLARATIONS,
            "kernel.javascript",
            "javascript",
            vec!["javascript"],
            "merges by the recursive walk: imports by module, exports and declarations by name, class members by name, and function statements in order",
            "merge2 and merge3 only; statements that declare nothing are identified by their text; no module resolution",
        ),
        (
            TEXT_LINES,
            "kernel.text",
            "text",
            vec!["text"],
            "merges by the recursive walk: any text: its lines, then the words of a line",
            "merge2 and merge3 only; no structure is read; the parser is TreeHaver's own and accepts every text",
        ),
        (
            DOTENV_DOCUMENT,
            "kernel.dotenv",
            "dotenv",
            vec!["dotenv"],
            "merges by the recursive walk: .env assignments (KEY=value and export KEY=value) by variable name, with comments preserved",
            "merge2 and merge3 only; parsed by TreeHaver's built-in .env reader without a shell grammar; unclosed quotes and lines without KEY=value fail closed",
        ),
        (
            GITIGNORE_DOCUMENT,
            "kernel.gitignore",
            "gitignore",
            vec!["gitignore"],
            "merges by the recursive walk: .gitignore pattern rules by exact pattern text (preserving leading spaces and escaped trailing spaces), with comments preserved",
            "merge2 and merge3 only; parsed by tree-sitter-gitignore via TreeHaver; rule order is preserved for surviving rules and new rules are appended",
        ),
        (
            YAML_DOCUMENT,
            "kernel.yaml.document",
            "yaml",
            vec!["yaml"],
            "merges by the recursive walk: block mappings at every depth, entries by the text of their keys, over the tree-sitter tree",
            "merge2 and merge3 only; sequence items have no identity; a sequence, a scalar and a flow collection merge as lines",
        ),
        (YAML_MAPPING, "kernel.yaml", "yaml", vec![], "", ""),
    ] {
        let native_profile = native.iter().find(|profile| profile.id == id);
        let mut limitations = native_profile
            .map_or_else(|| vec![limits.into()], |profile| profile.limitations.clone());
        limitations.push("declared operations still require supported policies, valid source-bound parser facts and operation-specific syntax".into());
        if profile_operations(id).contains(&OperationKind::Merge2) {
            if family == "go" {
                limitations.push("merge2 supports current-preferred template-into-current and the Ruby-compatible exact incoming selection policy".into());
            } else {
                limitations.push("merge2 is current-preferred template-into-current; unsupported ownership/layout plans fail closed".into());
            }
        }
        profiles.push(OperationProfileDeclaration {
            id: id.into(),
            provider_id: provider.into(),
            family: family.into(),
            explicit_dialects: dialects.into_iter().map(str::to_string).collect(),
            operations: profile_operations(id).to_vec(),
            semantic_runtime: "rust".into(),
            parser_contract: crate::service::PARSE_RESULT_SCHEMA.into(),
            required_native_extension: native_profile
                .map(|profile| profile.native_extension.clone()),
            parser_available: None,
            syntax_scope: native_profile
                .map_or_else(|| vec![scope.into()], |profile| profile.syntax_scope.clone()),
            limitations,
            experimental: true,
            approved_as_default: false,
        });
    }
    profiles.sort_by(|left, right| left.id.cmp(&right.id));
    OperationProfileCatalog {
        schema: "structuredmerge.operation-profile-catalog/v1".into(),
        profiles,
    }
}

pub(crate) fn native_language<'a>(family: &'a str, dialect: Option<&str>) -> Option<&'a str> {
    match (family, dialect) {
        ("typescript", None | Some("typescript")) => Some("typescript"),
        ("typescript", Some("tsx")) => Some("tsx"),
        ("ruby", Some("gemfile")) => Some("ruby"),
        (_, None) => Some(family),
        (_, Some(dialect)) if dialect == family => Some(family),
        _ => None,
    }
}

pub(crate) fn profile_parser_language<'a>(
    family: &'a str,
    dialect: Option<&str>,
) -> Option<&'a str> {
    if family == "json" {
        match dialect {
            None | Some("json") => Some("json"),
            Some("jsonc" | "json5") => Some("json5"),
            _ => None,
        }
    } else {
        native_language(family, dialect)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NativeMergeProfile {
    pub id: String,
    pub family: String,
    pub operation: String,
    pub entry_point: String,
    pub analysis_crate: String,
    pub merge_crate: String,
    pub semantic_runtime: String,
    pub parse_contract: String,
    pub native_extension: String,
    pub syntax_scope: Vec<String>,
    pub limitations: Vec<String>,
    pub experimental: bool,
    pub approved_as_default: bool,
}

/// Does not load or probe parsers. A declared profile may be unavailable in a
/// host until a compatible parser is registered and successfully negotiated.
pub fn native_merge_profiles() -> Vec<NativeMergeProfile> {
    vec![
        NativeMergeProfile {
            id: PYTHON_DECLARATIONS.into(),
            family: "python".into(),
            operation: "merge3".into(),
            entry_point: "execute_operation".into(),
            analysis_crate: "python-merge".into(),
            merge_crate: "ast-merge".into(),
            semantic_runtime: "rust".into(),
            parse_contract: crate::service::PARSE_RESULT_SCHEMA.into(),
            native_extension: "structuredmerge.extension/python-libcst/v1".into(),
            syntax_scope: vec![
                "any module: statements in order, identified by their text".into(),
                "functions, classes and single-name assignments keyed by name".into(),
            ],
            limitations: vec![
                "the LibCST projection stops at the module's statements".into(),
                "no Python semantic equivalence claim".into(),
            ],
            experimental: true,
            approved_as_default: false,
        },
        NativeMergeProfile {
            id: YAML_MAPPING.into(),
            family: "yaml".into(),
            operation: "merge3".into(),
            entry_point: "execute_operation".into(),
            analysis_crate: "yaml-merge".into(),
            merge_crate: "ast-merge".into(),
            semantic_runtime: "rust".into(),
            parse_contract: crate::service::PARSE_RESULT_SCHEMA.into(),
            native_extension: yaml_merge::typed::PSYCH_EXTENSION.into(),
            syntax_scope: vec![
                "block mappings at every depth, entries keyed by the text of their keys".into(),
                "sequences, scalars and flow collections as text".into(),
            ],
            limitations: vec![
                "sequence items have no identity; a sequence merges by line".into(),
                "no YAML semantic equivalence claim".into(),
            ],
            experimental: true,
            approved_as_default: false,
        },
    ]
}
