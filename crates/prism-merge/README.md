<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

# 💎 prism-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`prism-merge` is a Ruby *provider*: it plugs [Prism][prism], the parser Ruby
itself ships, into the Ruby family through the [`ruby-prism`][ruby-prism] crate.
It is the Rust counterpart of the [`prism-merge`][prism-merge-gem] gem.

It provides the Ruby fact extraction behind `smorg impact`: declared scopes and
symbols, call sites with what is statically known about their receiver, and the
constructs a static model cannot follow. Because the tree is Prism's, a file
that Ruby parses is a file this crate parses, and formatting-only differences
(quote style, guard style, endless methods, `and`/`&&`) leave fingerprints
unchanged without per-pattern normalization.

`smorg impact` prefers this backend and falls back to the tree-sitter extractor
in `ruby-merge` only when this crate is not built in.

`prism_merge::merge` is a port, in progress, of the gem's two-way structural
merge. The gem defines the behavior: every result is held to
[merges recorded from it][prism-merge-corpus]. What the port does not cover yet
fails with `MergeError::Unsupported`; it never drops the construct and reports
success. Not covered: freeze and `:nocov:` directives, `begin`/`rescue` merged
clause by clause, files or bodies with only comments, `=begin` comments,
`__END__` data, block bodies that do not parse on their own (`next`, `yield`),
most YARD `@example` blocks that differ between the sides, and three-way merge.
Nothing else in the workspace calls it yet: `ast-template` and the `smorg` benchmark
commands still merge Ruby through the tree-sitter-backed `ruby-merge`, which
this port is meant to replace there.

```rust
use prism_merge::merge::{MergeOptions, merge_ruby};

let template = "class A\n  attr_reader :a\n\n  def run = 1\nend\n";
let destination = "class A\n  def run = 2\nend\n";
let options = MergeOptions { add_template_only_nodes: true, ..MergeOptions::default() };

let merged = merge_ruby(template, destination, &options)?;
assert!(merged.contains("attr_reader :a"));
assert!(merged.contains("def run = 2"));
# Ok::<(), prism_merge::merge::MergeError>(())
```

`PrismProvider` is this crate's
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver)
parser provider. Register it in a `ParserRegistry` and TreeHaver's parse
service probes it, ranks it by the caller's ordered preference and parses with
it, as with any other backend. Node kinds are Prism's in snake case
(`class_node`), as the Ruby Prism backend reports them.

[prism]: https://github.com/ruby/prism
[ruby-prism]: https://crates.io/crates/ruby-prism
[prism-merge-corpus]: https://github.com/structuredmerge/structuredmerge-fixtures/tree/main/conformance/prism-merge-v1
[prism-merge-gem]: https://github.com/structuredmerge/structuredmerge-ruby/tree/main/gems/prism-merge#readme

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
cargo add prism-merge
```

Building needs a C compiler and libclang: `ruby-prism` compiles Prism from
source and generates its bindings at build time.

## ⚙️ Configuration

The backend id is `prism` (`prism_merge::BACKEND_ID`). There is nothing to
configure in this crate: which backend reads Ruby is the caller's ordered
preference, given to TreeHaver's parse service.

```rust
use std::sync::Arc;
use tree_haver::service::{ParserProvider, ParserRegistry};

let registry = ParserRegistry::default();
registry.register(Arc::new(prism_merge::PrismProvider::new())).unwrap();
let snapshot = registry.snapshot().unwrap();
assert_eq!(snapshot.inventory().providers[0].id, "prism");
assert_eq!(prism_merge::PrismProvider::new().descriptor().languages, ["ruby"]);
```

## 🔧 Basic Usage

```rust
use prism_merge::{BACKEND_ID, impact::extract_symbol_facts};

assert_eq!(BACKEND_ID, "prism");

let facts = extract_symbol_facts("class Greeter\n  def hello(name) = \"hi #{name}\"\nend\n", "greeter.rb");

assert!(facts.parse_errors.is_empty());
assert_eq!(facts.symbols[0].id, "Greeter#hello");
assert_eq!(facts.symbols[0].signature, "(_)");
```

### Impact facts

`extract_symbol_facts` reads one Ruby file and records what it defines and what
it calls. [`ast_merge::impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#impact-analysis)
turns those facts into a verdict.

```rust
use ast_merge::impact::{Verdict, analyze_impact};
use prism_merge::impact::extract_symbol_facts;

let before = extract_symbol_facts(
    "class Greeter\n  def greet(name)\n    \"hi #{name}\"\n  end\nend\n",
    "lib/greeter.rb",
);
let after = extract_symbol_facts(
    "class Greeter\n  def greet(name, mark)\n    \"hi #{name}#{mark}\"\n  end\nend\n",
    "lib/greeter.rb",
);
let consumer = extract_symbol_facts("Greeter.new.greet(\"sam\")\n", "app.rb");

let report = analyze_impact(&[before], &[after], &[consumer]);

assert_eq!(report.verdict, Verdict::Breaking);
assert_eq!(report.changed_symbols[0].symbol_id, "Greeter#greet");
assert_eq!(report.affected_calls[0].call.line, 1);
```

The extractor follows what Ruby actually does, not only what is written:
lexical constant lookup, inheritance and mixins, `super`, aliases, visibility,
`attr_*`, `Struct.new`, `Data.define`, literal `define_method` and `send`,
delegators, load-time class bodies, and the calls Ruby makes itself (string
interpolation, `for`, `when`, operator assignment, splats, `&:name`, and the
`inherited`/`included`/`extended`/`prepended` hooks). What it cannot resolve is
reported as uncertainty, never guessed. The full model is described in the
[`smorg` README](https://github.com/structuredmerge/structuredmerge/tree/main/crates/smorg-rs#dependency-impact-analysis).

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
