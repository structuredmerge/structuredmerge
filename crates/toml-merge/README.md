[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 structuredmerge-toml-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`structuredmerge-toml-merge` merges TOML documents by structure. The library
name is `toml_merge`. Tables and keys are matched by path, so the destination
keeps its own values while tables and keys that exist only in the template are
added.

- `parse_toml` returns the analysis (owners, diagnostics).
- `merge_toml` is the two-way template merge.
- `analyze_toml_source` exposes the lower-level source analysis.

This crate is the TOML *family*: it owns behaviour, not a parser. The default
parser path is [tree-sitter-language-pack][tslp] through
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).
[`pest-toml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/pest-toml-merge)
adds a Pest provider.

The package is named `structuredmerge-toml-merge` because `toml-merge` was
taken on crates.io.

[tslp]: https://github.com/kreuzberg-dev/tree-sitter-language-pack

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
cargo add structuredmerge-toml-merge
```

## ⚙️ Configuration

- Dialect: `TomlDialect::Toml`.
- Backend: pass `None` for the default, or `Some(TomlBackend::TreeSitter)` to
  ask for it by name.

To keep the short import name, rename the dependency:

```toml
[dependencies]
toml-merge = { package = "structuredmerge-toml-merge", version = "0.6" }
```

## 🔧 Basic Usage

```rust
use toml_merge::{TomlDialect, merge_toml};

let template = "[package]\nname = \"template\"\nedition = \"2024\"\n";
let destination = "[package]\nname = \"mine\"\n";

let result = merge_toml(template, destination, TomlDialect::Toml, None);

assert!(result.ok);
assert_eq!(
    result.output.as_deref(),
    Some("[package]\nname = \"mine\"\nedition = \"2024\"\n")
);
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
