[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 ruby-merge

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`ruby-merge` merges Ruby source by declaration instead of by line. Classes,
modules and methods are matched by name, so the destination keeps its own
method bodies while methods that exist only in the template are added.

- `parse_ruby` returns the declaration analysis.
- `merge_ruby` is the two-way template merge.
- `ruby_discovered_surfaces` and the `*_nested_*` functions find and merge
  embedded documents such as heredocs.
- `ruby_merge::impact` extracts the symbol and call facts used by dependency
  impact analysis.

Parsing uses the tree-sitter Ruby grammar through
[`tree-haver`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/tree-haver).
The Ruby implementation,
[`prism-merge`](https://github.com/structuredmerge/structuredmerge-ruby), is the
behavioural reference; this crate follows it through shared fixtures.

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
cargo add ruby-merge
```

## ⚙️ Configuration

The only dialect is `RubyDialect::Ruby`. There is nothing else to configure.

## 🔧 Basic Usage

```rust
use ruby_merge::{RubyDialect, merge_ruby};

let template = "class A\n  def a\n    1\n  end\n\n  def b\n    2\n  end\nend\n";
let destination = "class A\n  def a\n    :mine\n  end\nend\n";

let result = merge_ruby(template, destination, RubyDialect::Ruby);

assert!(result.ok);
assert_eq!(
    result.output.as_deref(),
    Some("class A\n  def a\n    :mine\n  end\n\n  def b\n    2\n  end\nend\n")
);
```

### Impact facts

`extract_symbol_facts` reads one Ruby file and records what it defines and what
it calls. [`ast_merge::impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#impact-analysis)
turns those facts into a verdict.

```rust
use ast_merge::impact::{Verdict, analyze_impact};
use ruby_merge::impact::extract_symbol_facts;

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
