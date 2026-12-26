# Typed Rust declaration engine

`rust_merge::typed` consumes validated TreeHaver results. It reuses the existing
Rust family owner policy and shared named-owner projector, recording native IDs
during ownership derivation rather than recovering them from source searches.
No prototype facade, new parser registry or host merge logic is involved.

The existing supported owners are const, enum, function, module, static, struct,
trait, type and union declarations, each merged as a whole owner. Use declarations
and comments remain unowned layout. Impl blocks, standalone macros/attributes,
duplicate identities, unsupported syntax and documents without supported owners
fail closed. This is not full Rust language support, import reconciliation,
attribute/macro semantics or nested-body merge authority. The existing syn backend
is not silently promoted into a source-preserving provider without native spans.

## Three-way execution

Rust `merge3` is the recursive walk of `RECURSIVE_MERGE_CONTRACT` (spec slices
1056 to 1061) read through `rust_merge::profile::RUST_PROFILE`. It is the only
engine on this path: the declaration-level owner merge, the membership guard,
the owner-order conflict and the line-selection recovery are not run and no
longer exist for Rust.

- `rust_merge::recursive::merge` merges three validated parses.
  `rust_merge::merge_rust_three_way` and `merge_rust_three_way_with_backend`
  merge three texts and parse them themselves. All run the same walk, with the
  tree-sitter or the syn backend.
- The profile is data. Items are keyed by kind and name (`impl` by its trait and
  type, `use` by its path, an item macro by its name) and their order carries
  no meaning. A function body is statements; struct fields and enum variants
  are ordered children.
- Inner documentation (`//!`, `/*!`) is the container's, never the first
  item's: it is a child of its own whose lines are kept from both sides. Two
  sides that change the same line of it conflict.
- A membership change merges with an edit elsewhere. Both sides may reorder:
  where their reorders do not meet both are kept, and where they do ours'
  order is kept. There is no order conflict.
- The blank lines above an item are a gap merged apart from it; a comment
  separated from an item by a blank line belongs to no item; a comment that
  begins on an item's last line is the item's to its end.
- An input the parser rejects is merged as text (spec slice 1058), with one
  non-blocking `parse_error` warning per rejected input.
- A clean result must parse again with the selected backend and hold no keyed
  item that neither side has, or it is replaced by the text merge.
- A conflict is scoped to the smallest node both sides changed and is never
  smaller than a line. `render_report.strategy` is `scoped-conflict-review`.

## Common operations

`kernel.rust.owners.v1` selects `kernel.rust` for analyze, diff2, merge2 and merge3.
Selection accepts only the Rust family and absent/Rust dialect. Unsupported
selectors, policies and marker options fail closed. Parsing uses the
existing TreeHaver registry; no alternate registry is involved.

Analysis retains native references and revalidates embedded owner claims. Diff2
reports exact whole-owner changes plus a complete-source summary when bytes
change. `analyze` and `diff2` still read the owner model, not the walk.

## Directional merge2

Rust `merge2` with `directional_merge: template-into-current` is the same walk
without a base: the current source is the destination and the incoming source
the template, with the destination preferred and template-only items added.
The owner insertion planner is not run and no longer exists for Rust.

- Every current byte is kept, in its order (`directional-source-plan`).
- An item only the incoming source has follows the paired incoming sibling
  before it. With none before it, it goes first, after the container's inner
  documentation.
- A `use` only the incoming source has is added like any other item. Imports
  no longer have to agree, and nothing is refused for an unproven dependency.
- An item both hold and that differs is walked; a line that differs is the
  current source's line, whole.
- Two items on one line are one line of text; the current line is kept.
- An input the parser rejects is refused. The text floor is not applied to
  `merge2` yet.
- This is not name resolution: an added item may use a name the current source
  lacks, and a template that defines an item twice adds it twice.

## Shared fixtures and installed bindings

Fifteen canonical `polyglot/typed-core/rust_*.json` fixtures exercise all four
operations through Alef-generated Ruby/Python suites. They cover native analysis,
rejected attributes, owner/use diff, current-preferred insertion, module/owner docs,
empty/use-only endpoints, interleaved imports, mismatched-use rejection, independent
merge3, ordinary conflicts, unchanged output and membership guards including a
base-equals-side shortcut. Helpers only construct typed requests and manage the
existing parser registry; host code makes no merge decisions.

Rebuilt isolated development packages pass on Linux x86_64: Python 3.14.2 (35
runtime tests and 73 generated cases, LibCST 1.9.0), Ruby 4.0.6 / ABI 4.0.0 (31
runtime tests and 70 generated cases). Package contents, reviewed API surfaces,
Ruby linkage and RBS validation pass. The local Alef bridge generated eight new
test files; optional `poly fmt` was unavailable, so that formatting gate is not
claimed. No Alef changes were pushed and no core package was published.

## Ruby consumer migration

Ruby main `45cc6000d` migrates the opt-in `rust.rust` provider to the shared
`Ast::Merge::TypedCoreProvider`. Its `RustHostProvider` name remains for call-site
compatibility, but it no longer inherits or loads legacy host glue. All four
operations execute typed Rust decisions; the adapter transports native owner
identities/byte spans, actual verification and complete canonical conflict records.
Neutral Git framing is accepted; custom labels/marker widths fail closed.

The installed-core bundle passes all 47 Rust examples, including 18 focused
provider cases. Native merge3 comparisons cover functions, named items, comments,
membership conflicts and actual reordered declarations (the old test's quoted
newline substitutions were inert). Native merge2 prefers incoming while typed
merge2 retains current: both outcomes are explicitly asserted, not labeled parity.
Tests additionally cover UTF-8 spans, docs/import/empty-file insertion, full-document
guard evidence before shortcuts, deterministic no-op reparsing, layout diffs and
unsupported inputs. No prototype gem is loaded. Go/JSON/Bash regressions pass.
Real Git integration passes 98 examples with two TypeScript-only pending cases;
both Rust clean and conflicting driver paths now run against the installed core.

Native defaults remain unchanged. Installed development artifacts and local
consumer tests do not establish source-gem distribution or the complete platform/ABI matrix.
Full language/golden-master/downstream authority, native parser promotion,
publication and default approval remain separate gates.
