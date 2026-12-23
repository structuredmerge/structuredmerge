[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 kettle-rusty

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`kettle-rusty` keeps the boilerplate of a Rust crate in step with a shared
template: README layout, the `Unreleased` section of the changelog, generated
source blocks, and common project files. It is the Rust counterpart of the Ruby
[`kettle-jem`](https://github.com/structuredmerge/structuredmerge-ruby). Its
recipes run on the content-recipe engine in
[`ast-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge).

Every action has a `plan` form that reports what would change and an `apply`
form that writes. Files are merged, not overwritten: content you wrote stays.

It ships as a library and as the `kettle-rusty` executable.

- `plan` / `apply`: run the core recipes against `README.md`, `CHANGELOG.md`
  and `src/generated_package_info.rs`.
- `template-plan` / `template-apply`: add the packaged project files
  (`.cargo/config.toml`, `.editorconfig`, `.github/workflows/ci.yml`,
  `.gitignore`, `README.md`, `rustfmt.toml`). An existing file that differs is
  kept and reported.
- `readme-plan` / `readme-apply`: render the README in the house layout. The
  `Synopsis`, `Configuration` and `Basic Usage` sections are yours and are
  carried over unchanged; the rest is regenerated from `Cargo.toml`.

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

As a command:

```console
cargo install kettle-rusty
```

As a library:

```console
cargo add kettle-rusty
```

## ⚙️ Configuration

Facts come from `Cargo.toml` (package name, version, edition, `rust-version`,
license, repository). Optional settings live in `kettle.yml` at the project
root:

```yaml
readme:
  project_emoji: "💎"
  preserve_sections:
    - Synopsis
    - Configuration
    - Basic Usage
  section_aliases:
    usage: basic usage
```

Without `kettle.yml` the defaults above apply.

## 🔧 Basic Usage

From the command line:

```console
cargo install kettle-rusty

kettle-rusty plan .                 # what would change
kettle-rusty apply .                # write it
kettle-rusty readme-plan --json .   # README report as JSON
```

The usage line is:

```text
kettle-rusty <plan|apply|template-plan|template-apply|readme-plan|readme-apply> [--json] [PROJECT_ROOT]
```

As a library:

```rust,no_run
use kettle_rusty::plan_project;
use std::path::Path;

let report = plan_project(Path::new(".")).expect("a Cargo project");

println!("ready: {}", report.ready);
for file in &report.changed_files {
    println!("would change {file}");
}
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
