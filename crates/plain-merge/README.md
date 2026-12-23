[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 plain-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`plain-merge` is the fallback for text with no grammar. It splits text into
paragraph blocks, matches blocks between template and destination (exactly
first, then by similarity), and merges on that basis.

- `merge_text` is the two-way merge: matched blocks keep the destination's
  wording, and template-only blocks are added.
- `analyze_text` and `match_text_blocks` expose the block analysis.
- `similarity_score` and `is_similar` are the token-overlap measure used for
  fuzzy block matching.

It has no parser dependency.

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
cargo add plain-merge
```

## ⚙️ Configuration

`DEFAULT_TEXT_REFINEMENT_THRESHOLD` (`0.7`) is the similarity at which two
non-identical blocks are treated as the same block. `is_similar` takes the
threshold as an argument if you need a different one.

## 🔧 Basic Usage

```rust
use plain_merge::{is_similar, merge_text, similarity_score};

let template = "alpha\n\nbeta\n\ngamma\n";
let destination = "alpha\n\nmine\n";

let result = merge_text(template, destination);

assert!(result.ok);
assert_eq!(result.output.as_deref(), Some("alpha\n\nmine\n\nbeta\n\ngamma"));

let score = similarity_score("the quick brown fox", "the quick red fox");
assert_eq!(score, 0.6);
assert!(!is_similar("the quick brown fox", "the quick red fox", 0.7).matched);
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
