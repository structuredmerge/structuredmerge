[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 typescript-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`typescript-merge` merges TypeScript and TSX source by declaration instead of
by line. Functions, classes, types and other top-level declarations are
matched by name, so two edits to different declarations never conflict.

- `parse_typescript` returns the declaration analysis.
- `merge_typescript` is the two-way template merge: the destination keeps its
  own declarations, and declarations that exist only in the template are added.
- `merge_typescript_three_way` is a Git-style merge of `base`, `ours`, `theirs`.
- `typescript_merge::impact` extracts symbol and call facts for dependency
  impact analysis.
- `typescript_merge::typed` and `typescript_merge::directional` hold the
  typed-kernel merge and diff lanes; `typescript_merge::oxc_provider` is the
  [Oxc](https://oxc.rs) parser provider for them.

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
cargo add typescript-merge
```

## ⚙️ Configuration

Dialects: `TypeScriptDialect::TypeScript` and `TypeScriptDialect::Tsx`.

## 🔧 Basic Usage

```rust
use typescript_merge::{TypeScriptDialect, merge_typescript};

let template = "export function a() { return 1 }\n\nexport function b() { return 2 }\n";
let destination = "export function a() { return 9 }\n";

let result = merge_typescript(template, destination, TypeScriptDialect::TypeScript);

assert!(result.ok);
assert_eq!(
    result.output.as_deref(),
    Some("export function a() { return 9 }\n\nexport function b() { return 2 }\n")
);
```

### Impact facts

`typescript_merge::impact::extract_symbol_facts(source, file, is_tsx)` feeds
[`ast_merge::impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#impact-analysis).
TypeScript support is syntactic: no type inference, no overload resolution and
no `import` resolution. Adding a trailing optional parameter is not a break;
other signature changes at a matched call are.

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
