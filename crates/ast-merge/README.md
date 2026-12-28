<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

# 💎 ast-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`ast-merge` is the format-neutral core of StructuredMerge. It defines the
result, diagnostic and conflict types every format crate returns, and it holds
the merge machinery those crates share. You rarely call it for a merge
yourself: pick a format crate, and read its results with the types defined here.

What lives here:

- **Result contracts.** `ParseResult<T>`, `MergeResult<T>`,
  `ThreeWayMergeResult<T>`, `Diagnostic`, `MergeConflict` and
  `ThreeWayMergeOutcome` (`Clean`, `Conflict`, `Error`).
- **The merge engine.** `recursive_merge` is the one walk every family merges
  with, two-way and three-way. A family only describes its tree, with a
  `merge_profile::MergeProfile`.
- **Diffs.** `owner_diff` and `typed_diff` compare the owners a family finds.
- **Layout and comments.** `layout`, `comment`, `line_selection` and
  `source_render` keep bytes outside the changed owners untouched.
- **Providers.** `provider_registry` and `provider_selection` describe merge
  providers and record why one was chosen.
- **Templates and review.** Template tree planning and execution
  (`plan_template_tree_execution`, `run_template_tree_execution`), token
  resolution, review state and replay.
- **Structural edits.** `structural_edit` backs
  [`ast-crispr`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-crispr).
- **Byte evidence.** `byte_evidence` proves which input bytes each output byte
  came from. See [BYTE_EVIDENCE.md](https://github.com/structuredmerge/structuredmerge/blob/main/crates/ast-merge/BYTE_EVIDENCE.md).
- **Impact analysis.** `impact` compares two versions of a dependency against a
  consumer. It is the engine behind `smorg impact`; see below.

## 💡 Info you can shake a stick at

Built and tested with the stable Rust toolchain. No minimum supported Rust version is declared.

<details markdown="1">
<summary>StructuredMerge package family</summary>

This crate is part of the StructuredMerge Rust package family. The implementation inventory, layering model, and backend notes live in the [root package-family guide][sm-family-guide]. Shared behavior is defined by the [StructuredMerge fixtures][sm-family-fixtures] and implemented by the [Go][sm-family-go], [Ruby][sm-family-ruby], [Rust][sm-family-rust], and [TypeScript][sm-family-typescript] repositories.

</details>

[sm-family-guide]: https://github.com/structuredmerge/structuredmerge#package-family
[sm-family-fixtures]: https://github.com/structuredmerge/structuredmerge-fixtures
[sm-family-go]: https://github.com/structuredmerge/structuredmerge-go
[sm-family-ruby]: https://github.com/structuredmerge/structuredmerge-ruby
[sm-family-rust]: https://github.com/structuredmerge/structuredmerge
[sm-family-typescript]: https://github.com/structuredmerge/structuredmerge-typescript

## ✨ Installation

```console
cargo add ast-merge
```

## ⚙️ Configuration

There is no global configuration. Behaviour is chosen per call through the
format crate's dialect and backend arguments and, for template runs, a
`TemplateTokenConfig` (`default_template_token_config()` gives the standard
token delimiters).

## 🔧 Basic Usage

Read a result from any format crate. This example uses
[`json-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/json-merge),
which is a separate crate:

```rust,ignore
use ast_merge::ThreeWayMergeOutcome;
use json_merge::{JsonDialect, merge_json_three_way};

let result = merge_json_three_way("{\"a\":1}\n", "{\"a\":2}\n", "{\"a\":3}\n", JsonDialect::Json);

assert_eq!(result.outcome, ThreeWayMergeOutcome::Conflict);
assert_eq!(result.conflicts[0].category, "modify_modify");
assert_eq!(result.conflicts[0].path, "/a");
```

### Impact analysis

`ast_merge::impact` answers one question without running any code: does this
dependency upgrade change something my code calls?

Language crates extract `FileFacts` (symbols, calls, scopes); this crate diffs
them and classifies each call site. The report lists findings in four levels
(`breaks`, `changed`, `unchecked`, `ruled_out`). The `verdict` is `SAFE`,
`BEHAVIORAL` or `BREAKING` from the first two, or `UNKNOWN` when the versions
could not be compared; `strict_verdict` is `UNKNOWN` whenever anything could not
be checked.

```rust,ignore
use ast_merge::impact::{Verdict, analyze_impact};
use prism_merge::impact::extract_symbol_facts;

let before = extract_symbol_facts(
    "class Greeter\n  def greet(name)\n    \"hi #{name}\"\n  end\nend\n",
    "lib/greeter.rb",
);
let after = extract_symbol_facts(
    "class Greeter\n  def greet(name, mark)\n    \"hi #{name}#{mark}\"\n  end\nend\n",
    "lib/greeter.rb",
);
let consumer = extract_symbol_facts("Greeter.new.greet(\"sam\")\n", "app.rb");

let report = analyze_impact(&[before], &[after], &[consumer]);
assert_eq!(report.verdict, Verdict::Breaking);
```

Each verdict maps to the exit status `smorg impact` uses:

```rust
use ast_merge::impact::Verdict;

assert_eq!(Verdict::Safe.exit_code(), 0);
assert_eq!(Verdict::Behavioral.exit_code(), 1);
assert_eq!(Verdict::Breaking.exit_code(), 2);
assert_eq!(Verdict::Unknown.exit_code(), 3);
assert_eq!(Verdict::Breaking.as_str(), "BREAKING");
```

Extractors live in the language crates:
[`prism-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/prism-merge#impact-facts) for Ruby,
[`rust-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/rust-merge) and
[`typescript-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/typescript-merge).
The command-line entry point and the full description of the model are in the
[`smorg` README](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#dependency-impact-analysis).

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
