# Parser promotion evidence matrix

This is a Phase 7 evidence register, not an authority or default-promotion
decision. A parser crate supplies syntax; it does not by itself reproduce
StructuredMerge merge semantics. Every candidate must pass the retained Ruby
golden-master and bounded `micro`/affected-`dev` benchmark gates before kernel
promotion.

| Candidate | Existing authority/baseline | Current kernel integration | Decision state | Next evidence required |
| --- | --- | --- | --- | --- |
| `ruby-prism` | Ruby Prism provider (the `prism-merge` gem), the shared `impact-v1` fixture contract and retained Slice 1021–1023 reports | The `prism-merge` provider crate, which registers the `prism` backend with `tree-haver`; `smorg impact` prefers it and falls back to tree-sitter only when it is not built in | Promoted as the Ruby provider (see below) | Port Ruby merging from `ruby-merge` to `prism-merge`, run Ruby golden-master and micro/dev with source-preservation and reliability gates, then retire the tree-sitter Ruby path |
| `oxc_parser` | TypeScript compiler provider and TS/TSX installed-artifact fixtures | Not present in `Cargo.lock` or workspace manifests | Deferred; no promotion | Compare TS/TSX ownership, diagnostics and source bytes against the installed provider and golden corpus |
| `swc_ecma_parser` | TypeScript compiler provider and TS/TSX installed-artifact fixtures | Not present in `Cargo.lock` or workspace manifests | Deferred; no promotion | Run the same TS/TSX comparison as `oxc_parser`; retain whichever evidence actually passes |
| `saphyr` | Ruby Psych/YAML provider and typed YAML fixtures | Not present in `Cargo.lock` or workspace manifests | Deferred; no promotion | Compare YAML comments, anchors, diagnostics, ownership and source preservation against Psych |
| `taplo` | Ruby TOML provider and TOML fixture corpus | Not present in `Cargo.lock` or workspace manifests | Deferred; no promotion | Compare TOML formatting, comments, diagnostics and merge outcomes against the current authority |
| `comrak` | Ruby Markly/Markdown provider and Markdown fixture corpus | Not present in `Cargo.lock` or workspace manifests | Deferred; no promotion | Compare Markdown node ownership, source preservation and conflict rendering against the current authority |

## Evidence already available

- The retained benchmark harness and its safety rules are documented in
  `workspace-scripts/BENCHMARK_RUNTIME.md`; existing raw reports under
  `tmp/benchmark-runtime/` are baseline evidence for current providers, not
  candidate-promotion evidence.
- The installed Python typed-core gate and benchmark protocol pass against the
  checked-in generated artifact, but they exercise current typed providers and
  do not claim any candidate parser promotion.
- Absence of the five deferred candidates from the workspace dependency graph
  is verified by the current `Cargo.lock` and manifests. That is a reproducible integration-state fact,
  not a quality or rejection judgment about any upstream parser crate.

## Recorded decisions

- **`ruby-prism`, 2026-12-24: promoted as the Ruby provider.** Decided by the
  project owner. Prism is the parser Ruby itself ships and the one the Ruby
  implementation is built on; the tree-sitter Ruby grammar rejects files Ruby
  accepts. The first port is Ruby fact extraction for `smorg impact`, in the
  `prism-merge` crate. Evidence: all 499 cases of the shared `impact-v1`
  contract pass, and the Rust and Ruby analyzers agree on 86 of 86 real
  dependency upgrades swept across three gems, where the tree-sitter
  extractor agreed on 79. The tree-sitter extractor stays in `ruby-merge` as a
  best-effort fallback, not held to the contract. Ruby merging still runs on tree-sitter in
  `ruby-merge`. That is a known gap, not the design: the Ruby gem's merge is
  being ported to `prism_merge::merge`, held to the shared `prism-merge-v1`
  corpus, and takes over once it passes the gates in the matrix. `ruby-merge`
  is not being brought to parity.
  `structuredmerge-core` does not depend on `ruby-prism` yet.

- **`ruby-merge`, 2026-12-28: merges Ruby with the recursive walk over Prism's
  tree.** This replaces the merging part of the 2026-12-24 decision. The port,
  `prism_merge::merge`, was a second merge engine and is removed.
  [`RECURSIVE_MERGE_CONTRACT.md`](https://github.com/structuredmerge/structuredmerge-spec/blob/main/RECURSIVE_MERGE_CONTRACT.md)
  defines the output, not the `prism-merge-v1` corpus. Prism stays the promoted
  Ruby provider.

## Promotion guard

Until each remaining candidate has a recorded comparison report, raw benchmark result,
provenance and explicit authority decision, it must remain out of the kernel
defaults and provider registry. The optional foreign-runtime sidecar remains
deferred and does not block binding or release work.
