[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 structuredmerge-core

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`structuredmerge-core` is the typed facade over the StructuredMerge kernel. It
is the one Rust API the generated language bindings (Ruby, Python, C) are
built from, so everything in it is a plain typed record or function: no
whole-operation JSON strings, no callbacks into host merge logic.

Use a format crate such as
[`json-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/json-merge)
when you want to merge one format from Rust. Use this crate when you are
building a host integration, or want the kernel's operation, parser-selection
and evidence contracts.

What it exposes:

- **Sources and operations.** Validated immutable sources (bytes, digest,
  encoding, line endings) and `OperationInputs`, which checks the semantic
  roles of an analyze, diff2, merge2 or merge3 request before any provider
  runs. `execute_operation` runs one.
- **Parser hosts.** `register_parser_host`, `parse_sources` and
  `parser_selection_report`. A host supplies syntax facts; TreeHaver owns the
  registry, selection, dispatch and result validation. Built-in registrations
  cover the language pack, `syn` and Oxc.
- **Native merges.** `merge_yaml_mapping` and `merge_python_declarations`
  return a `NativeMergeResult` with conflicts, parse evidence for every input,
  and a `RetainedSourceSegment` for every output byte.
- **Diff and edits.** `diff_native_owners` and `apply_explicit_source_edits`.
- **Templates and structural edits.** Typed projections of
  [`ast-template`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-template)
  sessions and [`ast-crispr`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-crispr)
  reports.
- **Workflows.** `register_workflow_host` and `execute_workflow_batch` for
  merge-provider hosts.
- **Capabilities.** `capability_manifest`, `operation_profile_catalog` and
  `native_merge_profiles` say what this build can do, as data.
- **Errors.** `CoreError` with stable `code` values such as `request.invalid`,
  `source.invalid`, `selection.no_parser` and `resource.limit`.

The facade is implemented in slices and is not complete. Both native merge
profiles are experimental and not approved as defaults. What is done, what is
open, and the exact failure and evidence contracts are in
[STATUS.md](https://github.com/structuredmerge/structuredmerge/blob/main/crates/structuredmerge-core/STATUS.md).

This README also ships inside the generated Ruby gem. The Rust examples below
show the same functions the bindings expose.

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
[sm-family-rust]: https://github.com/structuredmerge/structuredmerge-rust
[sm-family-typescript]: https://github.com/structuredmerge/structuredmerge-typescript

## ✨ Installation

```console
cargo add structuredmerge-core
```

## ⚙️ Configuration

There is no global configuration. Parsers and merge providers are registered
at runtime (`register_parser_host`, `register_language_pack_parser`,
`register_workflow_host`), and each call carries its own `ParseLimits` and,
through the `*_controlled` variants, an `OperationControl` for cancellation and
deadlines.

The Ruby and Python bindings are generated from `alef.toml` with the Alef
release pinned in `workspace-scripts/alef-version`. `alef verify` must stay
clean.

## 🔧 Basic Usage

List the native merge profiles this build knows. This loads no parser and
selects nothing:

```rust
use structuredmerge_core::native_merge_profiles;

let profiles = native_merge_profiles();
let python = profiles.iter().find(|profile| profile.family == "python").unwrap();

assert_eq!(python.id, "kernel.python.native_declarations.v1");
assert_eq!(python.operation, "merge3");
assert_eq!(python.entry_point, "merge_python_declarations");
assert!(python.experimental);
assert!(!python.approved_as_default);
```

Run the boundary tests with:

```console
cargo test -p structuredmerge-core -p tree-haver --locked
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
