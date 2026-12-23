[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 bash-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`bash-merge` merges Bash scripts by function. It offers a three-way merge only:
there is no template merge for shell scripts.

- `parse_bash` returns the analysis.
- `merge_bash_three_way` is a Git-style merge of `base`, `ours` and `theirs`.
  Edits to different functions combine; anything the model does not cover fails
  closed instead of producing a guess.
- `bash_feature_profile` and `bash_backends` report what this build supports.
- `bash_merge::typed` holds the typed-kernel lane used by
  [`smorg`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs).

Parsing uses the tree-sitter Bash grammar through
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
cargo add bash-merge
```

## ⚙️ Configuration

The only dialect is `BashDialect::Bash`. There is nothing else to configure.

## 🔧 Basic Usage

```rust
use ast_merge::ThreeWayMergeOutcome;
use bash_merge::{BashDialect, merge_bash_three_way};

let base = "a() {\n  echo 1\n}\n\nb() {\n  echo 2\n}\n";
let ours = "a() {\n  echo 10\n}\n\nb() {\n  echo 2\n}\n";
let theirs = "a() {\n  echo 1\n}\n\nb() {\n  echo 20\n}\n";

let result = merge_bash_three_way(base, ours, theirs, BashDialect::Bash);

assert_eq!(result.outcome, ThreeWayMergeOutcome::Clean);
assert_eq!(result.output.as_deref(), Some("a() {\n  echo 10\n}\n\nb() {\n  echo 20\n}\n"));
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
