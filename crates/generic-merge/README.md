[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 generic-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`generic-merge` is the explicitly limited StructuredMerge provider for
languages that have a TreeHaver-normalized parser but no dedicated language
crate.

It is not a claim that every tree-sitter grammar has correct merge semantics.
The provider supports only three-way merges where:

- every non-comment top-level node has exactly one direct `name` field,
- all names are unique,
- all three revisions keep the same owners in the same order, and
- source outside those owners is byte-identical.

Output is reparsed through the same TreeHaver language-pack provider. Anything
outside that contract fails closed.

Dedicated language crates supersede this provider because they can model
imports, declarations, comments, gaps, nesting and language-specific identity.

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
cargo add generic-merge
```

## ⚙️ Configuration

Pass the tree-sitter language name, and optionally a dialect, per call. The
provider id is `rust.generic.tslp` (`generic_merge::PROVIDER_ID`).
`generic_tslp_capability` returns the provider's status and constraints as
data:

```rust
use generic_merge::{PROVIDER_ID, generic_tslp_capability};

let capability = generic_tslp_capability("python", None);

assert_eq!(capability.provider_id, PROVIDER_ID);
assert_eq!(capability.operations, vec!["merge3"]);
```

## 🔧 Basic Usage

```rust
use ast_merge::ThreeWayMergeOutcome;
use generic_merge::merge_generic_tslp_three_way;

let base = "def a():\n    return 1\n\ndef b():\n    return 2\n";
let ours = "def a():\n    return 10\n\ndef b():\n    return 2\n";
let theirs = "def a():\n    return 1\n\ndef b():\n    return 20\n";

let result = merge_generic_tslp_three_way(base, ours, theirs, "python", None);

assert_eq!(result.outcome, ThreeWayMergeOutcome::Clean);
assert_eq!(
    result.output.as_deref(),
    Some("def a():\n    return 10\n\ndef b():\n    return 20\n")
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
