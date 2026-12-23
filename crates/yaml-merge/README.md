[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 yaml-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`yaml-merge` merges YAML documents by structure. Mappings are matched by key,
so the destination keeps its own values while keys that exist only in the
template are added.

- `parse_yaml` returns the analysis (owners, diagnostics).
- `merge_yaml` is the two-way template merge.
- `merge_yaml_with_backend` does the same with an explicit backend.
- `available_yaml_backends` reports which backends this build can use.

This crate is the YAML *family*: it owns behaviour, not a parser. The default
parser path is [tree-sitter-language-pack][tslp] through
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).
[`yaml-serde-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/yaml-serde-merge)
adds a `serde_yaml` provider.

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
cargo add yaml-merge
```

## ⚙️ Configuration

- Dialect: `YamlDialect::Yaml`.
- Backends: `YamlBackend::KreuzbergLanguagePack` (default) and
  `YamlBackend::YamlSerde` (needs the provider crate).

```rust
use yaml_merge::{YamlBackend, available_yaml_backends};

assert!(available_yaml_backends().contains(&YamlBackend::KreuzbergLanguagePack));
```

## 🔧 Basic Usage

```rust
use yaml_merge::{YamlDialect, merge_yaml};

let template = "name: template\nversion: 1\n";
let destination = "name: mine\nextra: true\n";

let result = merge_yaml(template, destination, YamlDialect::Yaml);

assert!(result.ok);
assert_eq!(result.output.as_deref(), Some("name: mine\nversion: 1\nextra: true\n"));
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
