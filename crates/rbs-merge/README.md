[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 rbs-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`rbs-merge` works on [RBS](https://github.com/ruby/rbs) type signature files.
Declarations and members are matched by name.

- `parse_rbs` returns the declaration analysis.
- `match_rbs_owners` pairs the declarations of two files.
- `merge_rbs` is the two-way template merge. Declarations the destination
  already has keep the destination's text.

Parsing uses the tree-sitter RBS grammar through
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).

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
cargo add rbs-merge
```

## ⚙️ Configuration

The only dialect is `RbsDialect::Rbs`. There is nothing else to configure.

## 🔧 Basic Usage

```rust
use rbs_merge::{RbsDialect, merge_rbs, parse_rbs};

let template = "class A\n  def a: () -> Integer\nend\n";
let destination = "class A\n  def a: () -> Float\nend\n";

assert!(parse_rbs(template, RbsDialect::Rbs).ok);

let result = merge_rbs(template, destination, RbsDialect::Rbs);

assert!(result.ok);
assert_eq!(result.output.as_deref(), Some(destination));
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
