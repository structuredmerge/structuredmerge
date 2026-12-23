[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 markdown-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`markdown-merge` merges Markdown documents by heading section instead of by
line. Sections are matched by their heading, so a destination keeps its own
wording under a heading it shares with the template.

- `parse_markdown` returns the section analysis.
- `merge_markdown` is the two-way template merge.
- `merge_markdown_source_preserving` keeps the current document's exact bytes
  for everything it does not change.
- `merge_markdown_three_way` is a Git-style merge of `base`, `ours`, `theirs`.
- `markdown_embedded_families` lists the languages of fenced code blocks, so a
  caller can merge those blocks with the matching format crate. The
  `*_reviewed_nested_*` functions apply such nested results.

This crate is the Markdown *family*: it owns behaviour, not a parser. The
default parser path is [tree-sitter-language-pack][tslp] through
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).
[`pulldown-cmark-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/pulldown-cmark-merge)
adds a pulldown-cmark provider.

The three-way merge is deliberately narrow: it rejects documents with a nested
heading hierarchy rather than guess.

[tslp]: https://github.com/kreuzberg-dev/tree-sitter-language-pack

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
cargo add markdown-merge
```

## ⚙️ Configuration

- Dialect: `MarkdownDialect::Markdown`.
- Backend: `MarkdownBackend::KreuzbergLanguagePack` is the default. The
  `*_with_backend` and `*_with_parser` variants take an explicit one.

## 🔧 Basic Usage

```rust
use markdown_merge::{MarkdownDialect, merge_markdown, parse_markdown};

let template = "# Tool\n\n## Install\n\nnew text\n";
let destination = "# Tool\n\n## Install\n\nmy text\n\n## Mine\n\nnotes\n";

assert!(parse_markdown(destination, MarkdownDialect::Markdown).ok);

let result = merge_markdown(template, destination, MarkdownDialect::Markdown);

assert!(result.ok);
// Shared sections keep the destination's wording.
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
