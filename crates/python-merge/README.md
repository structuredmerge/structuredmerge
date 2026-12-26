<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

# 💎 python-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`python-merge` holds the Python merge profile for the recursive walk, and
derives whole top-level Python declaration owners in Rust from facts supplied
by a native Python parser ([LibCST](https://libcst.readthedocs.io)). The owners
serve analysis, diff and the `merge_python_declarations` operation exposed by
[`structuredmerge-core`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core).

This crate does not parse Python. A host (the generated Python package) parses
with LibCST and passes validated nodes, field edges, names and byte spans
through
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).
From those facts:

- `declaration_owners` builds the source-preserving owner document.
- `declaration_analysis` builds the native owner analysis the shared merge
  engine consumes.
- `python_merge::profile::PYTHON_PROFILE` tells the recursive walk what a
  Python tree means, for the LibCST projection and for the tree-sitter tree.
  `python_merge::recursive::merge` runs the walk; the `kernel.python` common
  `merge3` and `merge2` operations use it.

### Scope

The scope below is the owner model's (analysis, diff and
`merge_python_declarations`). The walk merges any module: a function, a class
and a single-name assignment are recognised by name, every other statement by
its text, and with the tree-sitter tree function and class bodies are merged
statement by statement.

Supported: simple single-name assignments and undecorated function and class
definitions. Nested bodies stay whole exact-source owners; this is not
recursive Python merging.

Fails closed: duplicate names (including NFKC-equivalent spellings), imports,
decorated declarations, chained or destructuring assignments, and other
unsupported top-level forms.

This is not an authority claim for all Python program semantics or a Ruby
golden-master parity claim.

### How it fits together

TreeHaver selects and calls the native parser; `ast_merge::typed_merge` shares
input and verification orchestration with YAML. The shared owner engine does
matching, conflict classification, layout checks and rendering. Python supplies
no merge decisions. Exact source, not LibCST code generation, supplies output
bytes.

The test-only provider in `packages/python/tests/libcst_facts.py` projects
native nodes and uses [LibCST byte-span metadata](https://libcst.readthedocs.io/en/latest/metadata.html).
It corrects UTF-8 BOM offsets and rejects non-UTF-8 encodings and bare CR
rather than inventing coordinates. Rust uses NFKC for owner identity,
consistent with [Python's identifier rules](https://docs.python.org/3.14/reference/lexical_analysis.html#names),
while preserving the original spelling.

### Open gates

The full portable operation and preservation envelopes, public Python DTO
ergonomics, lifecycle stress, generated e2e/CI coverage, reviewed capability
evidence, native-layer packaging, registry name and dependency-closure checks,
and upstream-only reproducible generation are still open. Alef currently
represents Python `serde_json::Value` extension fields as JSON strings and
silently maps invalid JSON to null; that conversion must be fixed or rejected
at the boundary before claiming forward-compatible extension transport. No
default-provider authority is granted by the tests.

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
[sm-family-rust]: https://github.com/structuredmerge/structuredmerge
[sm-family-typescript]: https://github.com/structuredmerge/structuredmerge-typescript

## ✨ Installation

```console
cargo add python-merge
```

## ⚙️ Configuration

There is nothing to configure in this crate. Parser selection belongs to the
host that registers a LibCST parser with TreeHaver.

## 🔧 Basic Usage

Both entry points take a `tree_haver::parsed::ParsedResult` that a host parser
produced, so there is no standalone Rust example. Call the operation through
the Python package instead, and run its installed-wheel tests (with LibCST
installed in that environment):

```sh
python -m unittest discover -s packages/python/tests -v
```

The tests reject loading the package from the source checkout. They cover
independent assignments, whole function and class bodies, structured
conflicts, malformed revisions, exact bytes, changed-layout rejection and
unsupported profiles.

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
