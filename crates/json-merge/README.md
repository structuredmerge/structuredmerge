[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 json-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`json-merge` merges JSON, JSONC and JSON5 documents by structure instead of by
line. Objects are matched by key and arrays by position, so two edits to
different keys of one object never conflict.

- `merge_json` is a two-way template merge: the destination's values win, and
  keys that exist only in the template are added.
- `merge_json_source_preserving` does the same while keeping the destination's
  formatting and comments.
- `merge_json_three_way` is a Git-style merge of `base`, `ours` and `theirs`.
  Real conflicts are returned as data, never as markers in broken JSON.
- `json_semantically_equivalent` compares two documents ignoring key order and
  whitespace.
- `parse_json` and `match_json_owners` expose the analysis for callers that
  want to inspect structure.

Parsing goes through [`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).
JSONC is a dialect of this crate; there is no separate `jsonc-merge`.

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
cargo add json-merge
```

## ⚙️ Configuration

Choose the dialect per call:

- `JsonDialect::Json`: strict JSON. Comments are a parse error.
- `JsonDialect::Jsonc`: JSON with `//` and `/* */` comments.
- `JsonDialect::Json5`: JSON5.

```rust
use json_merge::{JsonDialect, parse_json};

let source = "{\"a\": 1 // why\n}";
assert!(parse_json(source, JsonDialect::Jsonc).ok);
assert!(!parse_json(source, JsonDialect::Json).ok);
```

## 🔧 Basic Usage

Two-way merge. The destination keeps its own values and gains what the template
adds:

```rust
use json_merge::{JsonDialect, merge_json};

let template = r#"{"name":"template","version":"1","scripts":{"test":"x"}}"#;
let destination = r#"{"name":"mine","private":true}"#;

let result = merge_json(template, destination, JsonDialect::Json);

assert!(result.ok);
assert_eq!(
    result.output.as_deref(),
    Some(r#"{"name":"mine","private":true,"version":"1","scripts":{"test":"x"}}"#)
);
```

Three-way merge. Edits to different keys combine; edits to the same key
conflict:

```rust
use ast_merge::ThreeWayMergeOutcome;
use json_merge::{JsonDialect, merge_json_three_way};

let clean = merge_json_three_way(
    "{\"a\":1,\"b\":2}\n",
    "{\"a\":10,\"b\":2}\n",
    "{\"a\":1,\"b\":20}\n",
    JsonDialect::Json,
);
assert_eq!(clean.outcome, ThreeWayMergeOutcome::Clean);
assert_eq!(clean.output.as_deref(), Some("{\"a\":10,\"b\":20}\n"));

let conflict =
    merge_json_three_way("{\"a\":1}\n", "{\"a\":2}\n", "{\"a\":3}\n", JsonDialect::Json);
assert_eq!(conflict.outcome, ThreeWayMergeOutcome::Conflict);
assert_eq!(conflict.conflicts[0].path, "/a");
assert!(conflict.output.is_none());
```

Compare meaning, not bytes:

```rust
use json_merge::{JsonDialect, json_semantically_equivalent};

let same = json_semantically_equivalent(
    r#"{"a":1,"b":2}"#,
    r#"{ "b": 2, "a": 1 }"#,
    JsonDialect::Json,
);
assert_eq!(same, Ok(true));
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
