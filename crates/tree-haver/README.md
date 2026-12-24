<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

# 💎 tree-haver

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`tree-haver` is the parser substrate of StructuredMerge. It turns source text
into a normalized, backend-neutral tree and owns everything that must not vary
between parsers: byte ranges, source spans, backend identity and capability
reports, immutable source descriptors, and the binary/ZIP inventory types.

Format crates such as [`json-merge`][json-merge] and [`ruby-merge`][ruby-merge]
never talk to a parser library directly. They ask `tree-haver` for a normalized
tree and work on that.

- **Normalized parsing.** `parse_normalized_with_language_pack` parses with
  [tree-sitter-language-pack][tslp] and returns flat `NormalizedTreeNode`
  records (kind, role, span, field name, parent and child ids).
- **Backend registry.** `register_backend`, `registered_backends`,
  `with_backend` and `current_backend_id` let provider crates add a parser and
  let callers select one for a scope.
- **Ranges.** `ByteRange`, `SourceSpan`, `slice_byte_range` and
  `byte_offset_for_point` are the shared position vocabulary.
- **Sources and services.** The `source`, `parsed` and `service` modules hold
  validated source storage and the host parser service used by the generated
  Ruby and Python bindings.
- **Safety helpers.** `validate_library_path` and `safe_language_name` guard
  grammar loading.

[json-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/json-merge
[ruby-merge]: https://github.com/structuredmerge/structuredmerge/tree/main/crates/ruby-merge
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
cargo add tree-haver
```

## ⚙️ Configuration

The default backend id is `kreuzberg-language-pack`: the
[tree-sitter-language-pack][tslp] library. Grammars are fetched and cached by
that library on first use, so the first parse of a language needs either a
warm cache or network access.

Other backends are registered at runtime by the crate that provides them, for
example [`pest-toml-merge`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/pest-toml-merge).
Select one for a block of code with `with_backend`:

```rust
use tree_haver::{current_backend_id, with_backend};

let seen = with_backend("pest", || current_backend_id()).unwrap();
assert_eq!(seen.as_deref(), Some("pest"));
assert!(with_backend("no-such-backend", || ()).is_err());
assert_eq!(current_backend_id(), None);
```

Outside a `with_backend` block, the `TREE_HAVER_BACKEND` environment variable
names the backend, as in the Ruby `tree_haver`. `requested_backend_id` returns
the block's backend, or else the one the variable names. An empty value, `auto`
or an id that is not registered asks for nothing, and selection falls through
to the caller's ordered preference.

```rust
use tree_haver::{requested_backend_id, with_backend};

let seen = with_backend("pest", || requested_backend_id()).unwrap();
assert_eq!(seen.as_deref(), Some("pest"));
```

## 🔧 Basic Usage

Parse a source into the normalized tree:

```rust
use tree_haver::{ParserRequest, parse_normalized_with_language_pack};

let parsed = parse_normalized_with_language_pack(&ParserRequest {
    source: "{\"name\": \"demo\"}".to_string(),
    language: "json".to_string(),
    dialect: None,
});

assert!(parsed.ok);
assert_eq!(parsed.backend_capability.backend_ref.id, "kreuzberg-language-pack");

let pair = parsed.nodes.iter().find(|node| node.kind == "pair").expect("a pair node");
assert_eq!(pair.source_fragment, "\"name\": \"demo\"");
```

Slice text with a shared range type:

```rust
use tree_haver::{ByteRange, slice_byte_range};

let range = ByteRange { start_byte: 6, end_byte: 11 };
assert_eq!(slice_byte_range("hello world", &range).unwrap(), "world");
assert!(slice_byte_range("short", &range).is_err());
```

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
