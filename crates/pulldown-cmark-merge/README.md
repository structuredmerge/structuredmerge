[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 pulldown-cmark-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`pulldown-cmark-merge` is a Markdown *provider*: it plugs
[pulldown-cmark][pulldown-cmark] into the Markdown family defined by
[`markdown-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/markdown-merge).

Use it when you want Markdown merging without tree-sitter grammars. Merge
behaviour is the family's; only the parser differs. The crate registers its
backend with
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver)
on first use.

[pulldown-cmark]: https://github.com/pulldown-cmark/pulldown-cmark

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
cargo add pulldown-cmark-merge
```

## ⚙️ Configuration

The backend id is `pulldown-cmark` (`pulldown_cmark_merge::BACKEND_ID`). The
last argument of each function selects the backend: `None` means this crate's
pulldown-cmark backend.

## 🔧 Basic Usage

```rust
use markdown_merge::MarkdownDialect;
use pulldown_cmark_merge::{BACKEND_ID, merge_markdown, parse_markdown};

assert_eq!(BACKEND_ID, "pulldown-cmark");

let template = "# Tool\n\n## Install\n\nnew text\n";
let destination = "# Tool\n\n## Install\n\nmy text\n\n## Mine\n\nnotes\n";

assert!(parse_markdown(destination, MarkdownDialect::Markdown, None).ok);

let result = merge_markdown(template, destination, MarkdownDialect::Markdown, None);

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
