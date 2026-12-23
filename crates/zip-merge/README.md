[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 structuredmerge-zip-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`structuredmerge-zip-merge` plans merges of ZIP archives member by member. The
library name is `zip_merge`.

- `parse_zip_inventory` reads the central directory and lists every member with
  its byte ranges. Unsafe entries (path traversal, colliding names, encrypted
  or signature-bearing members) are reported, not followed.
- `plan_zip_merge` compares an ancestor, a current and an incoming inventory and
  decides per member what rendering the incoming archive requires: `preserve`
  (unchanged, copy the bytes), `add`, `delete`, `rewrite`, `delegate` (a
  structured member, such as a JSON file, that a nested format merge can
  handle first) or `reject` (unsafe entry).
- `render_with_raw_preservation` writes the planned archive. Members that did
  not change are copied byte for byte, compressed data included.
- `new_stored_zip` builds a small uncompressed archive, mainly for tests.

Reports use the shared types in
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver)
and [`structuredmerge-binary-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/binary-merge).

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
cargo add structuredmerge-zip-merge
```

## ⚙️ Configuration

There is nothing to configure. To keep the short import name, rename the
dependency:

```toml
[dependencies]
zip-merge = { package = "structuredmerge-zip-merge", version = "0.6" }
```

## 🔧 Basic Usage

```rust
use zip_merge::{new_stored_zip, parse_zip_inventory, plan_zip_merge};

let ancestor = new_stored_zip(&[("a.txt", "one")]);
let current = new_stored_zip(&[("a.txt", "one"), ("mine.txt", "local")]);
let incoming = new_stored_zip(&[("a.txt", "two")]);

let ancestor = parse_zip_inventory(&ancestor).unwrap();
let current = parse_zip_inventory(&current).unwrap();
let incoming = parse_zip_inventory(&incoming).unwrap();

assert_eq!(current.archive.entry_count, 2);
assert!(current.unsafe_entries.is_empty());

let plan = plan_zip_merge(&ancestor, &current, &incoming);
let decisions: Vec<(&str, &str)> = plan
    .member_decisions
    .iter()
    .map(|decision| (decision.normalized_path.as_str(), decision.operation.as_str()))
    .collect();

assert_eq!(decisions, vec![("a.txt", "rewrite"), ("mine.txt", "delete")]);
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
