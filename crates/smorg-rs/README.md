[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 smorg

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`smorg` is the StructuredMerge command line. It puts the kernel's
structure-aware merge, diff and analysis behind commands that Git, CI and
people can call.

- **Git merge driver.** Merge the three versions Git hands a driver by
  structure, and fall back explicitly when a file is outside the model.
- **Git diff driver.** Show a structural diff for supported files.
- **Conflict inspection.** List the conflict regions in a file Git left
  conflicted.
- **Dependency impact analysis.** Compare two versions of a dependency against
  the code that uses it, without running either. Experimental.
- **Git setup.** Install, check and undo the Git attributes and driver
  configuration.
- **External commands.** `smorg NAME` runs `smorg-NAME` from `PATH`, so other
  StructuredMerge tools share one entry point.

The crate ships two executables, `smorg` and the compatibility alias
`smorg-rs`. Both accept the same commands; no symlink is needed. The Ruby
counterpart is `smorg-rb` in
[structuredmerge-ruby](https://github.com/structuredmerge/structuredmerge-ruby).

The source directory is still `crates/smorg-rs` while path-based benchmark
mappings and consumers migrate.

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
cargo install smorg
```

This installs both `smorg` and `smorg-rs`.

## ⚙️ Configuration

`smorg` reads no configuration file. Git integration is configured in Git.

Let `smorg` write the attributes and driver settings:

```console
smorg git install --dry-run          # show the plan
smorg git install                    # this repository
smorg git install --scope global     # your global Git config
smorg git install --check            # verify an existing install
smorg git install --undo             # remove what it added
```

`--scope` is `local`, `global` or `include-file`. `--profile` is
`semantic-diff` or `builtin-diff`. `--json` prints the report as JSON. Only the
managed block is touched; configuration `smorg` did not write is left alone.

Or wire it by hand. Existing opt-in configurations may keep using the alias:

```console
git config merge.smorg-rs.driver 'smorg-rs merge-driver %O %A %B %P'
git config diff.smorg-rs.command 'smorg-rs diff-driver'
smorg languages --gitattributes >> .gitattributes
```

`smorg languages --gitattributes` prints one line per supported pattern:

```text
*.go merge=smorg-rs diff=smorg-rs smorg.language=go
*.json merge=smorg-rs diff=smorg-rs smorg.language=json
*.jsonc merge=smorg-rs diff=smorg-rs smorg.language=jsonc
```

Shipping these commands does not make `smorg` Git's default driver anywhere.
You opt in per repository or per user.

## 🔧 Basic Usage

```console
smorg --help
smorg --version          # smorg 0.6.0 (kernel 0.6.0)
smorg --version --json
```

For a development build from this repository:

```console
cargo build -p smorg --locked
target/debug/smorg --help
```

### Git merge driver

```text
smorg merge-driver [--path-name PATH] [--output PATH] [--report PATH] [--strict]
                   [--fallback=none|line|local|full-file] %O %A %B [%P]
smorg merge-driver --ancestor %O --current %A --other %B --path-name %P
```

`merge-driver` updates Git's `%A` file by default, or writes to `--output` when
used outside Git. `--report` writes the structured merge report to a file.
`--fallback` chooses what happens when the structural merge is not clean, and
`--strict` turns fallback off.

Semantic merge-driver coverage is fixture-backed for JSON. Other languages and
formats are Git-compatible command surfaces without semantic driver coverage
yet.

A typed merge lane is selected with explicit provider flags:

```text
--provider ID --backend kernel.tslp.LANGUAGE --profile ID
[--family FAMILY] [--dialect DIALECT] [--require-capability NAME]...
[--conflict-policy leave-ours|write] [--check-only [--exit-code]]
```

It uses cached grammars only, never falls back, and limits the three inputs to
8 MiB in total. There is no typed default selection yet.

### Git diff driver

```text
smorg diff-driver [--path-name PATH] OLD NEW
smorg diff-driver PATH OLD-FILE OLD-HEX OLD-MODE NEW-FILE NEW-HEX NEW-MODE [OLD-PREFIX NEW-PREFIX]
```

`diff-driver` accepts the two-argument local form and the seven- or
nine-argument forms Git passes to an external diff command. The typed diff
takes `--provider ID --backend kernel.tslp.LANGUAGE --profile ID` and
optionally `--json`, `--report FILE` and `--exit-code`.

### Conflict inspection

```console
smorg conflicts diff [--path-name PATH] [--exit-code] [--json] path/to/conflicted-file.go
```

Reports the conflict-marker regions in a file that already contains Git
conflict markers. It frames the markers; it does not resolve them.

### Dependency impact analysis

Experimental. Compare two versions of a dependency against a consumer without
executing their code.

```console
smorg impact --before old/lib --after new/lib --consumer app --lang ruby --json
```

Each path is a source file or a directory. Directory scans skip symlinks, skip
`.git` and `node_modules` at any depth, and skip `target`, `vendor` and `tmp`
directly under the scanned root. Ruby scans read `.rb`, `.rake`, `.gemspec` and
`.ru` files plus `Rakefile` and `Gemfile`. Analyze one language per run; pass
`--lang ruby`, `--lang rust` or `--lang typescript` when a tree mixes them.

Exit status:

- **0 SAFE**: no call in the consumer reaches a changed dependency symbol. An
  unchanged dependency is always SAFE.
- **1 BEHAVIORAL**: a reached symbol, or a helper it calls, changed its body.
- **2 BREAKING**: a reached symbol was removed, made less visible, or changed
  its signature in a way the call does not satisfy.
- **3 UNKNOWN**: the evidence is incomplete. `uncertainties` says why.
- **4**: usage, input or internal error.

A confirmed break outranks uncertainty, so read `coverage` and `uncertainties`
on every result. `coverage` is `complete_within_model` only when there are none.

The JSON report has `verdict`, `summary`, `coverage`, `uncertainties`,
`changed_symbols`, `affected_calls`, `dynamic_escapes` and `parse_errors`. Each
affected call names the call site (file, line), the change it reaches, and
`matched_by`, which says how the two were connected.

#### The Ruby model

The Ruby model follows lexical constant lookup, inheritance, `include`,
`extend`, `prepend`, `super`, aliases, visibility macros, `module_function`,
`attr_*`, `Struct.new`, `Data.define`, literal `define_method` and `send`,
delegators, constant references, and locals or instance variables assigned from
`Const.new`. Signatures are compared by arity and keywords, so adding an optional
parameter is not a break. It reports UNKNOWN, with the call sites, when a changed
method could be reached through a receiver it cannot type, through
non-literal `send`, `eval` or `method_missing`, or when the dependency does not
parse. Expect UNKNOWN on many real upgrades: duck-typed receivers are common and
the tool does not guess. It reads no type signatures and does not run code.

A call that resolves to a different symbol after the upgrade (an added
override, mixin or shadowing constant) is reported with `matched_by: "dispatch"`
and the symbol it `replaces`. The analyzer compares defaults for omitted
arguments, tracks keywords captured by `**options` and distinguishes literal
`send` from `public_send` when visibility changes.

Reparenting is tracked separately from method changes. When a class gains or
loses an ancestor, references to that ancestor (`rescue P`, `when P`,
`P === x`, `x.is_a?(P)`) and ancestry or member queries on the class
(`ancestors`, `<`, `respond_to?`, `instance_methods`, `const_defined?`) are
reported with `matched_by: "ancestry"`. Constants are looked up lexically and
then through ancestors, so an inherited constant that changes or disappears is
followed.

Ruby also runs code that nobody calls by name, and the analyzer follows it:

- Class bodies and top-level statements run when a file loads. When they
  change, or call something that changed, calls on that class are reported with
  `matched_by: "receiver"` and the verdict is UNKNOWN, because load-time code
  can change state any consumer reads.
- Calls Ruby makes itself are call sites: string interpolation (`to_s`), `for`
  (`each`), `when` (`===`), `x += 1` (`+`), `!=` (`==`), splats, `&:name`, and
  the `inherited`, `included`, `extended` and `prepended` hooks.
- Where an object leaves the model (constructed and stored or passed on, or
  the receiver of a method the model does not know), a change to its
  conversion, comparison, hashing or iteration methods is reported with
  `matched_by: "protocol"`.
- A method moving between `private` and `protected` is a change.
- Adding or removing `# frozen_string_literal: true` changes every body that
  holds a plain string literal.
- Literal receivers have their core class, and every object inherits from
  `Object` and `Kernel`, so a changed core extension is found on `"x".blank?`.
- `using` a refinement of a changed dependency is UNKNOWN.

#### Rust and TypeScript

Rust and TypeScript support is syntactic. It has no type inference, no trait or
overload resolution, no `use`/`import` resolution, and no macro expansion. Calls
match by path and name, receivers are typed only from an obvious constructor on
the same local. TypeScript allows trailing optional parameters to be added.
Other signature changes at matched calls are classified as BREAKING. Treat a
SAFE result there as weaker than a Ruby one.

#### Contract cases

`smorg impact` and `smorg-rb impact` share one report format and one set of
contract cases: `conformance/impact-v1/ruby_cases.json` in
[structuredmerge-fixtures](https://github.com/structuredmerge/structuredmerge-fixtures).
The test suites read it from a sibling `../fixtures` checkout. The command
itself does not need that checkout.

The analysis lives in
[`ast_merge::impact`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/ast-merge#impact-analysis);
the extractors live in `ruby-merge`, `rust-merge` and `typescript-merge`.

Run the consumer's tests before upgrading. This tool narrows where to look; it
does not replace them.

### External commands

`smorg NAME ARGS...` runs `smorg-NAME` from `PATH`, passing arguments and
standard streams through without a shell. Built-in commands take precedence,
and a missing executable fails explicitly. Language suffixes (`rb`, `go`,
`ts`, `py`) select native-layer CLIs, and `cloud` names the SaaS client. Those
commands are not bundled just because dispatch knows their names. Routing and
exit rules are in `CLI_DISPATCH_CONTRACT.md` in the
[specification](https://github.com/structuredmerge/structuredmerge-spec).

### Benchmark adapter

`smorg benchmark-provider-session`, `benchmark-provider-merge2 INCOMING CURRENT
PATH`, `benchmark-provider-diff BEFORE AFTER PATH` and
`benchmark-provider-merge3 BASE OURS THEIRS PATH` are the entry points merge
benchmarks call. The old unlabelled positional form is still accepted by
`smorg-rs` only.

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
