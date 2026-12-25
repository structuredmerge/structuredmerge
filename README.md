<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

# StructuredMerge Kernel

StructuredMerge provides a Rust kernel and generated bindings for tools that need portable
structured-merge contracts, fixture-backed behavior, and embeddable merge
components.

The workspace includes the core AST/review contracts, parser substrate support,
format-specific merge crates, binary/ZIP planning helpers, provider adapters,
generated host bindings, and the Rust project tooling crate
[`kettle-rusty`][rust-kettle-rusty].

Project links:

- Website: <https://structuredmerge.org>
- Implementations: <https://structuredmerge.org/implementations.html>
- Specification: <https://github.com/structuredmerge/structuredmerge-spec>
- Shared fixtures: <https://github.com/structuredmerge/structuredmerge-fixtures>

The [distribution architecture](docs/distribution.md) defines how the Rust
kernel, parser providers, application bundles, and Alef-generated host adapters
fit together.

## Behavioral Authority

The mature Ruby implementation is the StructuredMerge behavioral golden
master. This Rust implementation is a conformance consumer and currently lags
Ruby in behavior and defect fixes. Shared specifications and fixtures are
portable evidence admitted from reviewed Ruby behavior; historical Rust
behavior does not override Ruby when they disagree.

Names containing `parity` describe only the dimensions asserted by their cited
fixtures. They do not claim complete behavioral equivalence with Ruby unless a
versioned conformance profile explicitly says so.

## Package Family

StructuredMerge Rust is a layered crate family. The lower layers provide parser,
range, AST, merge, and template contracts; format crates apply those contracts to
specific languages and data formats; provider crates bind a format family to a
parser or serializer; workflow crates package Rust project maintenance and
Git-driver behavior.

Every crate has its own README with a synopsis, configuration notes and a
checked usage example. This root guide is only the inventory: use it to pick a
crate, then follow the link.

The family is intentionally layered:

- [`tree-haver`][rust-tree-haver] provides parser portability, backend discovery, byte ranges, and runtime capability reporting.
- [`ast-merge`][rust-ast-merge] provides the cross-format merge substrate: shared contracts, diagnostics, review state, and execution reports.
- Family crates such as [`markdown-merge`][rust-markdown-merge], [`yaml-merge`][rust-yaml-merge], and [`toml-merge`][rust-toml-merge] own parser-neutral behavior for one format family.
- Provider crates such as [`pulldown-cmark-merge`][rust-pulldown-cmark-merge], [`yaml-serde-merge`][rust-yaml-serde-merge], and [`pest-toml-merge`][rust-pest-toml-merge] bind those families to concrete Rust parser libraries.
- [`structuredmerge-core`][rust-core] is the typed facade the generated host bindings are built from, and [`smorg`][rust-smorg] is the command line.

| Crate | Layer | What it provides |
| --- | --- | --- |
| [`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver#readme) | Parser substrate | Normalized parse trees, backend registry, byte ranges, source descriptors, and binary/ZIP inventory types. |
| [`ast-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#readme) | Merge substrate | Result, diagnostic and conflict types; shared merge engines; template planning; byte evidence; impact analysis. |
| [`structuredmerge-core`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core#readme) | Typed facade | The typed kernel API the Ruby, Python and C bindings are generated from. |
| [`ast-template`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-template#readme) | Templates | Apply a template directory to a destination: plan, apply, converge, and report. |
| [`ast-crispr`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-crispr#readme) | Structural edits | Selector, limit and operation contracts for replace, delete, insert and move edits. |
| [`ast-merge-git`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge-git#readme) | Git integration | Three-way merge requests and responses for Git drivers, and conflict-marker review. |
| [`plain-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/plain-merge#readme) | Text | Paragraph-block merge for text with no grammar. |
| [`json-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/json-merge#readme) | JSON, JSONC, JSON5 | Key-aware two-way and three-way merge, and semantic equality. |
| [`yaml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/yaml-merge#readme) | YAML | Key-aware YAML template merge. |
| [`structuredmerge-toml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/toml-merge#readme) | TOML | Table- and key-aware TOML template merge. |
| [`markdown-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/markdown-merge#readme) | Markdown | Heading-section merge, with nested merges for fenced code. |
| [`ruby-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ruby-merge#readme) | Ruby source | Tree-sitter-backed declaration merge, to be replaced by `prism-merge`, and the fallback Ruby extractor for impact analysis. |
| [`rust-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/rust-merge#readme) | Rust source | Item-aware two-way and three-way merge; tree-sitter and `syn` backends. |
| [`go-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/go-merge#readme) | Go source | Declaration-aware two-way and three-way merge. |
| [`typescript-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/typescript-merge#readme) | TypeScript, TSX | Declaration-aware two-way and three-way merge; Oxc provider. |
| [`bash-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/bash-merge#readme) | Bash | Function-aware three-way merge. |
| [`rbs-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/rbs-merge#readme) | RBS signatures | Declaration matching and template merge for RBS files. |
| [`python-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/python-merge#readme) | Python | Top-level declaration owners derived from LibCST facts supplied by a host. |
| [`generic-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/generic-merge#readme) | Any named top-level grammar | Deliberately limited three-way merge for languages without a dedicated crate. |
| [`structuredmerge-binary-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/binary-merge#readme) | Binary | Preservation planning and reporting vocabulary for binary formats. |
| [`structuredmerge-zip-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/zip-merge#readme) | ZIP archives | Member inventory, merge planning, and raw-preserving rendering. |
| [`yaml-serde-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/yaml-serde-merge#readme) | YAML provider | [`serde_yaml`][serde-yaml] as the YAML parser. |
| [`pest-toml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/pest-toml-merge#readme) | TOML provider | [Pest][pest] with [`pest_grammars`][pest-grammars] as the TOML parser. |
| [`prism-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/prism-merge#readme) | Ruby provider | [Prism][prism] through [`ruby-prism`][ruby-prism]: the Ruby extractor for impact analysis, and the port in progress of the `prism-merge` gem's merge. |
| [`pulldown-cmark-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/pulldown-cmark-merge#readme) | Markdown provider | [pulldown-cmark][pulldown-cmark] as the Markdown parser. |
| [`smorg`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#readme) | Command line | The `smorg` executable: Git merge and diff drivers, conflict inspection, impact analysis, Git setup. |
| [`kettle-rusty`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/kettle-rusty#readme) | Project tooling | Keep a crate's README, changelog and project files in step with a shared template. |
| [`structuredmerge-core-ffi`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core-ffi#readme) | C bindings | Generated C/C++ bindings for the typed facade. Not published to crates.io. |
| [`structuredmerge-core-py`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core-py#readme) | Python bindings | Generated PyO3 extension behind the Python package. Not published to crates.io. |
| [`ingest_observation`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ingest-observation#readme) | Internal | Verifier for ingest-observation envelopes. Not published. |

[rust-tree-haver]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver#readme
[rust-ast-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#readme
[rust-markdown-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/markdown-merge#readme
[rust-yaml-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/yaml-merge#readme
[rust-toml-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/toml-merge#readme
[rust-yaml-serde-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/yaml-serde-merge#readme
[rust-pest-toml-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/pest-toml-merge#readme
[rust-pulldown-cmark-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/pulldown-cmark-merge#readme
[rust-kettle-rusty]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/kettle-rusty#readme
[rust-core]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core#readme
[rust-smorg]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#readme
[serde-yaml]: https://docs.rs/serde_yaml
[pest]: https://pest.rs/
[prism]: https://github.com/ruby/prism
[ruby-prism]: https://crates.io/crates/ruby-prism
[pest-grammars]: https://docs.rs/pest_grammars
[pulldown-cmark]: https://github.com/pulldown-cmark/pulldown-cmark

## Install

Add the crates your tool needs:

```sh
cargo add json-merge ast-merge
```

TOML, binary and ZIP use StructuredMerge-prefixed package names on crates.io.
Their library names are still `toml_merge`, `binary_merge` and `zip_merge`:

```sh
cargo add structuredmerge-toml-merge structuredmerge-binary-merge structuredmerge-zip-merge
```

Install the command line with:

```sh
cargo install smorg
```

## Features

Short pointers only. Each feature is documented where it lives.

- **Structure-aware merging.** Two-way template merges and Git-style three-way
  merges that match by key, heading or declaration instead of by line. Start
  with [`json-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/json-merge#readme) or the crate for your format
  in the table above.
- **Command line.** [`smorg`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#readme) ships the kernel executable
  `smorg` and the compatibility alias `smorg-rs`.
- **Git integration.** [`smorg merge-driver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#git-merge-driver),
  [`smorg diff-driver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#git-diff-driver),
  [`smorg conflicts diff`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#conflict-inspection) and
  [`smorg git install`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#readme). Opt-in only;
  semantic merge-driver coverage is fixture-backed for JSON. The library side
  is [`ast-merge-git`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge-git#readme).
- **Dependency impact analysis (experimental).**
  [`smorg impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#dependency-impact-analysis) compares two versions
  of a dependency against the code that uses it, without running either, and
  reports SAFE, BEHAVIORAL, BREAKING or UNKNOWN. The engine is
  [`ast_merge::impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#impact-analysis); the Ruby extractor is in
  [`prism-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/prism-merge#impact-facts), with a best-effort tree-sitter fallback in `ruby-merge`.
- **Templates.** [`ast-template`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-template#readme) applies a template
  directory to a project and converges;
  [`kettle-rusty`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/kettle-rusty#readme) keeps a Rust crate's
  README, changelog and project files in step with a shared template.
- **Structural edits.** [`ast-crispr`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-crispr#readme) defines
  selector-driven replace, delete, insert and move.
- **Archives and binaries.** [`structuredmerge-zip-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/zip-merge#readme)
  plans ZIP merges member by member and preserves untouched bytes.
- **Host bindings.** [`structuredmerge-core`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core#readme)
  is the typed facade behind the generated Ruby, Python and C packages.

## Portability

The Rust crates are developed against the shared StructuredMerge fixtures.
Those fixtures encode portable behavior derived from the Ruby golden master and
reviewed for cross-runtime use. Conformance checks live in crate tests and in
the shared spec/fixture tooling rather than in a static status document.

## Development

Common checks:

- `mise run check`
- `cargo test`
