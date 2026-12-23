[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 structuredmerge-binary-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`structuredmerge-binary-merge` holds the planning and reporting vocabulary for
merging binary formats. The library name is `binary_merge`.

It does not parse or rewrite any binary format itself. A format crate such as
[`structuredmerge-zip-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/zip-merge)
decides what to do with each region of a file; this crate gives those decisions
a common shape:

- `render_policy` records the decision for one byte range (what operation, and
  whether the bytes are preserved or rewritten, and why).
- `unsafe_diagnostic` records a region that cannot be handled safely.
- `preservation_report` summarises which schema paths matched and which byte
  ranges were carried over untouched.
- `binary_feature_profile` reports what this build supports.

The types themselves come from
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
cargo add structuredmerge-binary-merge
```

## ⚙️ Configuration

There is nothing to configure. To keep the short import name, rename the
dependency:

```toml
[dependencies]
binary-merge = { package = "structuredmerge-binary-merge", version = "0.6" }
```

## 🔧 Basic Usage

```rust
use binary_merge::{preservation_report, render_policy};
use tree_haver::ByteRange;

let header = ByteRange { start_byte: 0, end_byte: 30 };

let policy = render_policy("/local_file_header[0]", header.clone(), "copy", "preserve", "unchanged");
assert_eq!(policy.schema_path, "/local_file_header[0]");

let report = preservation_report(
    "zip",
    "zip.v1",
    vec!["/local_file_header[0]".to_string()],
    vec![header],
);
assert_eq!(report.preserved_ranges.len(), 1);
assert!(report.diagnostics.is_empty());
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
