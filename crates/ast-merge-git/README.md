[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 ast-merge-git

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`ast-merge-git` adapts StructuredMerge to Git's three-way merge protocol. It
takes the three revisions Git hands a merge driver and returns either merged
text or a structured description of the conflicts, plus the evidence a caller
needs to decide whether to trust the result.

- `merge3` takes a `Merge3Request` (base, ours, theirs, path, optional
  language and policies) and returns a `Merge3Response`. When no language is
  given it is taken from a `.json`, `.jsonc` or `.json5` path extension.
- `merge_comment_delta` merges a change to a comment attached to a node.
- `conflict_review::review_conflicts` reads a file that already contains Git
  conflict markers and reports each region's byte ranges. It frames markers
  only; it does not parse the language or resolve anything.
- `typed::merge3` is the typed-kernel lane: it works on already-parsed inputs
  and re-parses its own output before reporting success.

Semantic `merge3` currently covers JSON, JSONC and JSON5. Any other language
returns `ok: false` with an `UnsupportedFeature` diagnostic, so a driver can
fall back to Git's own merge. Nothing is guessed.

The command-line driver built on this crate is
[`smorg merge-driver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#git-merge-driver).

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
cargo add ast-merge-git
```

## ⚙️ Configuration

Per-request fields on `Merge3Request`, all optional:

- `language`, `dialect`: override detection from `path_name`.
- `profile_id`: name the merge profile to record in the response.
- `fallback_policy`: what the caller will do if the merge is not clean.
- `conflict_marker_size`: marker width for rendered conflicts (Git's `%L`).
- `render_policy`: how conflicts are rendered.

`conflict_review` limits: 8 MiB input (`MAX_REVIEW_BYTES`) and 10,000 regions
(`MAX_REVIEW_REGIONS`).

## 🔧 Basic Usage

```rust
use ast_merge_git::{Merge3Request, merge3};

let response = merge3(&Merge3Request {
    base_source: "{\"a\":1,\"b\":2}\n".to_string(),
    ours_source: "{\"a\":10,\"b\":2}\n".to_string(),
    theirs_source: "{\"a\":1,\"b\":20}\n".to_string(),
    path_name: Some("config.json".to_string()),
    language: None,
    dialect: None,
    profile_id: None,
    fallback_policy: None,
    conflict_marker_size: None,
    render_policy: None,
});

assert!(response.ok);
assert_eq!(response.merged_source.as_deref(), Some("{\"a\":10,\"b\":20}\n"));
assert_eq!(response.render_report.strategy, "source_preserving_edits");
```

Inspect a file Git left conflicted:

```rust
use ast_merge_git::conflict_review::review_conflicts;

let file = b"a\n<<<<<<< ours\nx\n=======\ny\n>>>>>>> theirs\nb\n".to_vec();
let review = review_conflicts(file, 7).unwrap();

let region = &review.regions[0];
assert_eq!(region.id, "conflict.0");
assert_eq!((region.start_line, region.separator_line, region.end_line), (2, 4, 6));
assert_eq!((region.ours.start_byte, region.ours.end_byte), (15, 17));
assert!(!review.semantic_conflicts_verified);
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
