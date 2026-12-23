[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 yaml-serde-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`yaml-serde-merge` is a YAML *provider*: it plugs [`serde_yaml`][serde-yaml]
into the YAML family defined by
[`yaml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/yaml-merge).

Use it when you want YAML merging without tree-sitter grammars. Merge behaviour
is the family's; only the parser differs. The crate registers its backend with
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver)
on first use.

[serde-yaml]: https://docs.rs/serde_yaml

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
cargo add yaml-serde-merge
```

## ⚙️ Configuration

The backend id is `yaml_serde` (`yaml_serde_merge::BACKEND_ID`). The last
argument of `parse_yaml` and `merge_yaml` selects the backend: `None` means this
crate's `serde_yaml` backend.

## 🔧 Basic Usage

```rust
use yaml_merge::YamlDialect;
use yaml_serde_merge::{BACKEND_ID, merge_yaml};

assert_eq!(BACKEND_ID, "yaml_serde");

let template = "name: template\nversion: 1\n";
let destination = "name: mine\nextra: true\n";

let result = merge_yaml(template, destination, YamlDialect::Yaml, None);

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
