[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 rust-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`rust-merge` merges Rust source by item instead of by line. Functions, types,
impls and other top-level items are matched by identity, so two edits to
different items never conflict.

- `parse_rust` returns the item analysis.
- `merge_rust` is the two-way template merge: the destination keeps its own
  items, and items that exist only in the template are added.
- `merge_rust_three_way` is a Git-style merge of `base`, `ours` and `theirs`.
- `*_with_backend` variants select the parser.
- `rust_merge::impact` extracts symbol and call facts for dependency impact
  analysis.
- `rust_merge::typed` and `rust_merge::directional` hold the typed-kernel merge
  and diff lanes used by [`smorg`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs).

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
cargo add rust-merge
```

## ⚙️ Configuration

- Dialect: `RustDialect::Rust`.
- Backends: `RustBackend::TreeSitter` (default, through
  [`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver))
  and `RustBackend::Native` (the [`syn`](https://docs.rs/syn) parser in
  `rust_merge::syn_parser`).

## 🔧 Basic Usage

```rust
use ast_merge::ThreeWayMergeOutcome;
use rust_merge::{RustDialect, merge_rust, merge_rust_three_way};

let template = "fn a() -> u8 { 1 }\n\nfn b() -> u8 { 2 }\n";
let destination = "fn a() -> u8 { 9 }\n";

let result = merge_rust(template, destination, RustDialect::Rust);
assert_eq!(result.output.as_deref(), Some("fn a() -> u8 { 9 }\n\nfn b() -> u8 { 2 }\n"));

let merged = merge_rust_three_way(
    "fn a() -> u8 { 1 }\n\nfn b() -> u8 { 2 }\n",
    "fn a() -> u8 { 10 }\n\nfn b() -> u8 { 2 }\n",
    "fn a() -> u8 { 1 }\n\nfn b() -> u8 { 20 }\n",
    RustDialect::Rust,
);
assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean);
assert_eq!(merged.output.as_deref(), Some("fn a() -> u8 { 10 }\n\nfn b() -> u8 { 20 }\n"));
```

### Impact facts

`rust_merge::impact::extract_symbol_facts(source, file)` feeds
[`ast_merge::impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#impact-analysis).
Rust support is syntactic: no type inference, no trait resolution, no `use`
resolution and no macro expansion. Calls match by path and name. Treat a `SAFE`
verdict as weaker than a Ruby one.

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
