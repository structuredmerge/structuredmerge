<a href="https://github.com/structuredmerge"><img alt="structuredmerge Logo by Aboling0, CC BY-SA 4.0" src="https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg" width="14%" align="right"/></a>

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

The default build reads Ruby with Prism for `smorg impact`, which needs a C
compiler and libclang. Without them, `cargo install smorg --no-default-features`
builds a `smorg` that reads Ruby with a best-effort tree-sitter fallback.

`smorg impact` prefers Prism, then the tree-sitter fallback. Set
`TREE_HAVER_BACKEND` to `prism` or `kreuzberg-language-pack` to pick one, as
with the Ruby `tree_haver`; a backend this build does not have is ignored.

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
smorg impact --before old/lib --after new/lib --consumer app --lang ruby [--json] [--strict]
```

Each path is a source file or a directory. Directory scans skip symlinks, skip
`.git` and `node_modules` at any depth, and skip `target`, `vendor` and `tmp`
directly under the scanned root. Ruby scans read `.rb`, `.rake`, `.gemspec` and
`.ru` files plus `Rakefile` and `Gemfile`. Analyze one language per run; pass
`--lang ruby`, `--lang rust` or `--lang typescript` when a tree mixes them.

The report is a list of findings in four levels, most urgent first:

- 🛑 **BREAKS**: a reached symbol was removed, made less visible, or changed
  its signature in a way the call does not satisfy.
- ⚠️ **BEHAVIOR CHANGED**: a reached symbol, or a helper it calls, changed its
  body, or code that runs when the consumer loads the dependency changed.
- ❓ **COULD NOT CHECK**: something the model could not follow, such as a call
  on a receiver it cannot type that shares a name with a changed method, or
  load-time code in a file the consumer may or may not load. It proves nothing
  either way.
- ✅ **RULED OUT**: a danger the analysis looked for and did not find.

```text
⚠️ BEHAVIOR CHANGED, ❓ 1 not checked

🛑 BREAKS (0)

⚠️ BEHAVIOR CHANGED (3)
  - Rack::Response#finish: body_changed
      app.rb:12
  - Rack::Utils.escape_html: body_changed
      app.rb:10
  - load-time code of Rack::Utils changed (rack/utils.rb)

❓ COULD NOT CHECK (1)
  - a call to `call` on an unresolved receiver at rack/builder.rb:104 may reach changed code: called through Rack::Builder#to_app

✅ RULED OUT (7)
  - load-time code changed in 1 scope(s) of files the consumer does not load: Rack::MockResponse
  - No call on a receiver of unknown type could be a call to a changed method
  ...
```

The verdict is the worst of the first two levels. What could not be checked is
listed and counted, and does not decide the verdict unless you pass `--strict`.

Exit status:

- **0 SAFE**: no call in the consumer reaches a changed dependency symbol. An
  unchanged dependency is always SAFE.
- **1 BEHAVIORAL**: a reached symbol, or a helper it calls, changed its body,
  or code that runs when the consumer loads the dependency changed.
- **2 BREAKING**: a reached symbol was removed, made less visible, or changed
  its signature in a way the call does not satisfy.
- **3 UNKNOWN**: the versions could not be compared: one side has no supported
  files, or the dependency does not parse. With `--strict`, also whenever
  anything could not be checked.
- **4**: usage, input or internal error.

SAFE does not mean nothing was missed. Read the ❓ findings on every result, or
gate on `--strict`.

The JSON report has `verdict`, `strict_verdict`, `summary`, `coverage`,
`findings`, `uncertainties`, `changed_symbols`, `affected_calls`,
`dynamic_escapes` and `parse_errors`. `strict_verdict` is UNKNOWN whenever
`uncertainties` is not empty, and `coverage` is `complete_within_model` only
when it is. Each finding has a `level` (`breaks`, `changed`, `unchecked` or
`ruled_out`), a `check`, the `subject` symbol when there is one, a `message`,
and the consumer `sites` (file, line). Each affected call names the call site,
the change it reaches, and `matched_by`, which says how the two were connected.

#### The Ruby model

The Ruby model follows lexical constant lookup, inheritance, `include`,
`extend`, `prepend`, `super`, aliases, visibility macros, `module_function`,
`attr_*`, `Struct.new`, `Data.define`, literal `define_method` and `send`,
delegators, constant references, and locals or instance variables assigned from
`Const.new`. Signatures are compared by arity and keywords, so adding an optional
parameter is not a break. It reports an unchecked finding, with the call sites,
when a changed method could be reached through a receiver it cannot type or
through non-literal `send`, `eval` or `method_missing`. Expect unchecked
findings on many real upgrades: duck-typed receivers are common and the tool
does not guess. It reads no type signatures and does not run code.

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
  `matched_by: "receiver"`. The load-time change itself is a change in
  behaviour when the consumer runs it: it reaches the class by naming it,
  inheriting from it, or through the code its calls run, or it loads the file.
- The files the consumer loads are those it requires by a literal path, those
  they require in turn, and those a literal `autoload` names for a constant
  that the consumer or a loaded file uses. A load-time change in any other
  file is ruled out when every load can be read. It stays unchecked when the
  consumer requires nothing of the dependency by name, calls
  `Bundler.require`, or loads a file that loads others by a computed name: a
  computed `require`, `load` or `autoload`, Zeitwerk, or `const_get` of a
  computed name beside an `autoload`. An eager loader run from outside, such
  as `Zeitwerk::Loader.eager_load_all`, is only seen through those.
- A dependency the consumer neither requires nor names can only reach it
  through another library, and what other libraries do with a dependency is
  not checked. Its load-time changes, changed requires, and name matches on
  untyped receivers are then ruled out, each with `the consumer neither
  requires nor names this dependency`. The doubt stays when the consumer calls
  `Bundler.require` or loads by a computed name, reads a global the dependency
  assigns, or when the dependency changed something the consumer could still
  meet: a method or constant at top level, in a class Ruby defines, or in a
  class the consumer declares, whose name the consumer writes, or computes
  (`send`), or that Ruby calls itself (an operator, `to_s`, `each`,
  `initialize`, `require` and the like). A path anchored at
  `__dir__` (`load "#{__dir__}/lib/version.rb"`) is read as a file beside the
  one that loads it, not as a computed name.
- A `method_missing` answers names no method has, and a `respond_to_missing?`
  answers for them. When one changed, was added or was removed, calls on
  receivers of unknown type stay unchecked, as one finding.
- A method, class or constant declared inside a conditional (`if RUBY_VERSION >= "3.4"`)
  is a declaration like any other. Only the condition, the other statements
  in its branches, and which branch declares what count as load-time code.
- Calls Ruby makes itself are call sites: string interpolation (`to_s`), `for`
  (`each`), `when` (`===`), `x += 1` (`+`), `!=` (`==`), splats, `&:name`, and
  the `inherited`, `included`, `extended` and `prepended` hooks.
- Mixins a hook applies to its argument (`base.extend(ClassMethods)`,
  `base.include(Mod)`, also through `send` or a `class_eval` block) reach
  whatever mixes the module in, as does the `ClassMethods` of an
  `ActiveSupport::Concern`. `Const.extend(Mod)` and
  `Const.class_eval { extend Mod }` count as mixins of `Const`.
- A receiver is typed through what methods return: a method whose body ends
  in `Const.new(...)`, also memoized as `@x ||= Const.new(...)`, returns a
  `Const`, so `client.auth_code.get_token` resolves when `client` and
  `auth_code` are such methods. An instance variable set from an
  `initialize` parameter holds the class every construction passes
  (`Strategy.new(self)`). An early `return`, a `rescue`, an attribute writer,
  a reassigned parameter, a subclass `initialize` or a construction with
  another argument leaves the receiver untyped.
- A bare call inside a block may run with another `self`, as the body of an
  RSpec example does. When exactly one dependency method has that name and
  the consumer defines none, the call is matched to it and reported with
  `matched_by: "name"` and the note `likely: matched by name only`. Such a
  match never reads as BREAKING. Methods every object has (`raise`, `format`,
  `puts` and the like) are not matched this way.
- A consumer `require` of a literal path loads that dependency file and the
  files it requires in turn (`require_relative` included). Changed load-time
  code in those files is reported once under `load_time_required`, apart from
  code the consumer does not load (`load_time_unreached`).
- Calls on a receiver of unknown type to operators and conversions (`==`,
  `<<`, `[]`, `to_s` and the like) share one unchecked finding. Other names
  keep one each.
- Where an object leaves the model (constructed and stored or passed on, or
  the receiver of a method the model does not know), a change to its
  conversion, comparison, hashing or iteration methods is reported with
  `matched_by: "protocol"`.
- A method moving between `private` and `protected` is a change.
- Adding or removing `# frozen_string_literal: true` changes every body that
  holds a plain string literal.
- Literal receivers have their core class, and every object inherits from
  `Object` and `Kernel`, so a changed core extension is found on `"x".blank?`.
- `using` a refinement of a changed dependency is an unchecked finding.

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

#### Public API changes between two versions

```console
smorg impact --api --before v1.4.0/lib --after HEAD/lib [--internal My::Internal]... [--json]
```

With `--api` there is no consumer. The command lists what changed in the
public API of a Ruby library, as neutral facts. It does not say which version
bump a change calls for: that is the caller's policy.

| Kind | Meaning |
| --- | --- |
| `removed`, `added` | a public method, constant, class or module went or came; what a removed or added class holds is not listed |
| `visibility_restricted`, `visibility_loosened` | it stopped or started being public |
| `kind_changed` | a class became a module or a constant, or the other way round; nothing else is said about it |
| `signature_narrowed` | some call the old signature accepted is refused |
| `signature_widened` | every old call is accepted, and more |
| `signature_changed` | the signature changed and neither can be shown, as when a method with positional arguments gains keywords |
| `default_changed` | a default the body uses changed |
| `value_changed` | a constant changed |
| `body_changed` | the body changed, or something it calls did |
| `load_time_changed` | a class body or top-level code changed |
| `ancestor_added`, `ancestor_removed` | a superclass or mixin came or went |
| `deprecated` | a `@deprecated` tag was added |
| `dynamic_definition_changed` | the class generates its methods differently |
| `file_added`, `file_removed` | a file a consumer could require |

A method or constant a class inherits counts as its own, so moving one to a
parent or a mixin is not a removal. `initialize` stands for `new`: a change to
its arguments is reported on `A#initialize`, and `private_class_method :new`
as `visibility_restricted`.

Public means visible in Ruby, and neither the symbol nor a scope around it is
hidden by `private_constant`, tagged `@api private`, `@private` or `:nodoc:`
in the comment above it or after it, or inside a namespace given with
`--internal`. The exit status is 0, or 3 when a version does not parse. The
tree-sitter fallback reads no comments, so tags are only seen with Prism.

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
