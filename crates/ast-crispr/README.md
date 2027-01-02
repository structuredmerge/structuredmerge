<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

# 💎 ast-crispr

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`ast-crispr` is the contract layer for selector-driven structural edits: find
one region of a document by structure, then replace, delete, insert or move it,
and leave every other byte alone.

`plan_line_edits` selects keyed document members and plans deletion ranges
using the existing cardinality constraints. `structuredmerge-core` supplies
verified parser output and renders and verifies those edits through the shared
source-edit pipeline. The first core execution profile is gitignore.

The crate also provides the shared, serializable vocabulary used across
StructuredMerge implementations:

- `MatchProfile`: how a region is bounded (start boundary, end boundary,
  payload kind).
- `SelectionProfile`: which owner is selected and why, including whether an
  attached comment and the trailing gap travel with it.
- `DestinationProfile`: where an inserted or moved region lands.
- `OperationProfile`: `replace_operation`, `delete_operation`,
  `insert_operation` and `move_operation`, each stating what it needs (a
  source match, a destination, replacement text).
- `Limit`: how many matches an edit accepts. The default is exactly one, so an
  ambiguous selector fails instead of editing the wrong place.
- `typed_boundary_report` and the `*_report` functions emit the same facts as
  typed records or JSON for conformance fixtures.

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
cargo add ast-crispr
```

## ⚙️ Configuration

There is nothing global to configure. Each edit carries its own limit. Build
one from typed constraints, or from the portable JSON form with `Limit::new`:

```rust
use ast_crispr::{CrisprLimitConstraint, CrisprLimitOperator, Limit};

let at_least_one = Limit::from_constraints(Some(vec![CrisprLimitConstraint {
    operator: CrisprLimitOperator::AtLeast,
    value: 1,
}]));

assert!(at_least_one.allows(3));
assert!(!at_least_one.allows(0));
assert_eq!(at_least_one.describe(), ">= 1");
```

## 🔧 Basic Usage

```rust
use ast_crispr::{Limit, move_operation, replace_operation, typed_batch_operation_report};

// The default limit accepts exactly one match.
let limit = Limit::from_constraints(None);
assert!(limit.allows(1));
assert!(!limit.allows(2));

let replace = replace_operation().typed_report();
assert!(replace.requires_source);
assert!(replace.explicit_replacement);
assert!(!replace.supports_destination);

let batch = typed_batch_operation_report(&[replace_operation(), move_operation()]);
assert_eq!(batch.operation_kinds, vec!["replace", "move"]);
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
