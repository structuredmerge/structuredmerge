[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 pest-toml-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`pest-toml-merge` is a TOML *provider*: it plugs a [Pest][pest] parser (using
[`pest_grammars`][pest-grammars]) into the TOML family defined by
[`structuredmerge-toml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/toml-merge).

Use it when you want TOML merging without tree-sitter grammars. Merge behaviour
is the family's; only the parser differs. The crate registers its backend with
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver)
on first use.

[pest]: https://pest.rs/
[pest-grammars]: https://docs.rs/pest_grammars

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
cargo add pest-toml-merge
```

## ⚙️ Configuration

The backend id is `pest` (`pest_toml_merge::BACKEND_ID`). The last argument of
`parse_toml` and `merge_toml` selects the backend: `None` means this crate's
Pest backend. Asking for a backend this crate does not provide returns an error
result instead of silently using another parser.

## 🔧 Basic Usage

```rust
use pest_toml_merge::{BACKEND_ID, merge_toml};
use toml_merge::TomlDialect;

assert_eq!(BACKEND_ID, "pest");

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
