[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 ast-template

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`ast-template` applies a directory of template files to a destination
directory. Each file is planned first (merge, accept the template, keep the
destination, or raw copy), tokens are substituted, and files that need a real
merge are handed to the matching format crate. Running it twice converges: a
second run over an up-to-date destination changes nothing.

It builds on the template planning in
[`ast-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge)
and adds what a tool needs around it:

- **Directory sessions.** `plan_template_directory_session_from_directories`
  is a dry run. `apply_template_directory_session_with_default_registry_to_directory`
  writes. `reapply_*` runs again over its own output to prove convergence.
- **Family adapters.** A `FamilyMergeAdapterRegistry` maps a format family
  (`markdown`, `toml`, `ruby`, ...) to the function that merges it.
  `report_adapter_capabilities` says which families a plan needs and which are
  missing, before anything is written.
- **Reports and transport.** Status, diagnostics and outcome reports, each with
  a versioned envelope (`session_*_envelope` / `import_session_*_envelope`) so
  another process or language can drive a session.
- **README family sections.** `render_readme_family_section` and
  `apply_readme_family_sections_to_package_directories` keep the shared
  "package family" block in many package READMEs in step.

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
cargo add ast-template
```

## ⚙️ Configuration

A session is configured by its arguments:

- `TemplateStrategy`: the default per-file strategy (`Merge`,
  `AcceptTemplate`, `KeepDestination`, `RawCopy`).
- `TemplateStrategyOverride`: a different strategy for chosen paths.
- `replacements`: token name to value.
- `TemplateTokenConfig`: the token delimiters
  (`ast_merge::default_template_token_config()`).
- `DirectorySessionOptions` and `DirectorySessionProfile` bundle these for the
  `run_template_directory_session_with_options` / `_with_profile` entry points.

## 🔧 Basic Usage

Plan a session without writing anything:

```rust
use ast_merge::{TemplateDestinationContext, TemplateStrategy, default_template_token_config};
use ast_template::{DirectorySessionMode, plan_template_directory_session_from_directories};
use std::{collections::HashMap, fs};

let root = std::env::temp_dir().join(format!("ast-template-readme-{}", std::process::id()));
let template = root.join("template");
let destination = root.join("destination");
fs::create_dir_all(&template).unwrap();
fs::create_dir_all(&destination).unwrap();
fs::write(template.join("NOTES.md"), "# Notes\n").unwrap();

let report = plan_template_directory_session_from_directories(
    &template,
    &destination,
    &TemplateDestinationContext { project_name: Some("demo".to_string()) },
    TemplateStrategy::Merge,
    &[],
    &HashMap::new(),
    &default_template_token_config(),
)
.unwrap();

assert_eq!(report.mode, DirectorySessionMode::Plan);
// A plan never writes.
assert!(!destination.join("NOTES.md").exists());

fs::remove_dir_all(&root).unwrap();
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
