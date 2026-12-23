[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 go-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`go-merge` merges Go source by declaration instead of by line. Functions,
types and other top-level declarations are matched by name, so two edits to
different declarations never conflict.

- `parse_go` returns the declaration analysis.
- `merge_go` is the two-way template merge: the destination keeps its own
  declarations, and declarations that exist only in the template are added.
- `merge_go_three_way` is a Git-style merge of `base`, `ours` and `theirs`.
- `go_merge::typed` holds the typed-kernel lane used by
  [`smorg`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs).

Parsing uses the tree-sitter Go grammar through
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
cargo add go-merge
```

## ⚙️ Configuration

The only dialect is `GoDialect::Go`. There is nothing else to configure.

## 🔧 Basic Usage

```rust
use go_merge::{GoDialect, merge_go};

let template = "package main\n\nfunc a() int { return 1 }\n\nfunc b() int { return 2 }\n";
let destination = "package main\n\nfunc a() int { return 9 }\n";

let result = merge_go(template, destination, GoDialect::Go);

assert!(result.ok);
assert_eq!(
    result.output.as_deref(),
    Some("package main\n\nfunc a() int { return 9 }\n\nfunc b() int { return 2 }\n")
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
