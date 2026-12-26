# Typed Bash engine migration

`bash_merge::typed::owners` adapts validated TreeHaver parser results to the
Bash owner analyzer. It serves analyze and diff2 only, and keeps their scope:
top-level functions, variable assignments and literal `test_expect_success`
calls (including literal prerequisites). Duplicate identities, unsupported
top-level constructs and dynamic test titles fail closed there.

## Merge execution

Merge3 and merge2 are the recursive walk of the Recursive Merge Contract, read
through `bash_merge::profile::BASH_PROFILE`. There is no Bash merge code: the
profile is data and `bash_merge::recursive` hands it to
`ast_merge::merge_profile`.

- A script runs top to bottom, so the program and every function body are
  ordered groups of statements.
- A function and an assignment are keyed by name. A `test_expect_success` call
  with a literal title is keyed by its command, prerequisite and title. Every
  other statement is identified by its text, so any script merges: there is no
  unsupported top-level construct.
- A function body is merged statement by statement, not as one owner.
- The interpreter line (`#!`) documents the file and stays at its top.
- A comment directly above a statement, or beginning on its last line, is the
  statement's. Removing the statement removes the comment. A comment separated
  from it by a blank line belongs to no statement and stays.
- Statements that share a line (`x=1; y=2`) are one text child that still holds
  each statement's identity. The line is merged by word and never split.

The kernel executes it in `recursive_operation`, as it does for Go, Rust and
TypeScript: a clean result is reparsed, a conflict is the smallest node both
sides changed and never smaller than a line, the conflict is offered for
review as scoped marker text, and an input the parser rejects is merged as
text with a `parse_error` warning (merge3 only).

The owner merge, its unmanaged-source guard
(`bash.unmanaged_source_change`), its line-selection recovery and its insertion
planner are removed.

Known limits: a statement on a line it shares cannot be added or removed apart
from that line; an ordered group sees a moved statement as removed and added;
nothing checks that an added statement's names resolve.

TreeHaver's `ParsedResult::normalized_nodes` supplies a shared internal Rust view
for existing analyzers. It checks successful source-bound facts and derives each
fragment directly from validated native byte spans while preserving node IDs,
topology, field names, types and semantic roles. Native extensions remain in the
original parse document; the view does not replace or flatten that carrier.
Typed JSON now reuses this helper, removing duplicate conversion code.

Verification: eight existing Bash tests and five new typed tests pass, along with
JSON, TreeHaver, core and Git regressions and strict all-target Clippy. Typed cases
compare existing/typed Bash results, verify exact source-segment bytes/digests,
require fresh no-op verification, and reject unsupported syntax, wrong roles,
changed verification bytes/identity/backend and failed output parsing.
Logs: `tmp/bash-typed-{tests,regressions,clippy,generation,audits}.log`.

## Common operation profile

`kernel.bash.owners.v1`, provider `kernel.bash`, family/dialect `bash`, now executes
analyze, diff2, merge2 and merge3 through the existing common native-owner orchestration.
Explicit parser selection, cancellation and resource bounds remain TreeHaver's
responsibility. No extra registry or binding signature is added. Unsupported
dialects, enrichments, fallbacks and marker/label options fail closed.

Analysis captures native owner node IDs during the original family projection,
not by searching spans or text afterward. Portable analysis carries exact owner
spans/digests, embedded native facts, layout gaps, adjacency and controller records.
The default/exact-source-owners policy does not claim semantic comment attachment:
comments are retained in the embedded parse and source gaps, with comment analysis
declared not requested. Explicit comments/tokens enrichment is rejected. Embedded
analysis validation recomputes native owner/layout decisions and permits passive
compatible fields. Native comment records are validated according to the backend's
declared capability, not discarded because an optional enrichment wasn't requested.

Diff2 retains Rust owner classification/order/layout evidence and adds a complete
document-byte summary whenever sources differ. This summary overlaps owner changes
and is not an edit script or semantic-equivalence claim. Merge3 and merge2 are the
recursive walk (see Merge execution), with fresh output verification even for
unchanged sources.

Five common Bash tests pass, covering native references and tampering, passive
fields, comment/layout retention, trivia-only diffs, independent/no-op merge3,
conflicts, rejected syntax/policies/selection, exported execution and cancellation.
Broader Bash/core tests and strict Clippy pass. Logs:
`tmp/bash-common-{tests,regressions,clippy,generation,audits}.log` (the final fifth
exported-facade test is included in the regression run).

Next: broader analysis-policy and result-verifier
conformance, shared generated fixtures, rebuilt installed artifacts and actual
Ruby consumer migration. No Bash legacy export is marked migrated by this Rust
work. Broader authority, hosted, platform and publication gates remain open.
No parser-default switch, prototype expansion or Alef push.

## Directional merge2

Merge2 is the walk without a base: the current source is preferred and every
current byte is kept in order. A statement only the incoming source has is
added after the incoming statement before it, once the current source has
reached that statement. A comment directly above an incoming statement travels
with it. An incoming statement whose identity is on a line the current source
shares between statements is not added. Merge2 still rejects an input the
parser rejects.

## Shared installed binding verification (2026-09-17)

Fixtures revision `8b52ce8` adds eleven shared cases across analyze, diff2, merge2
and merge3. Test-only adapters register explicit Bash parsers and construct typed
requests; no matching/rendering or expected-output logic is embedded in adapters.
Alef generates four test files per language. Cases assert native owner references,
rejected unsupported syntax, owner/trivia-only diff, current preference, comments,
empty-current insertion, rejected anchor order, independent merges, canonical
conflict presence and fresh no-op verification with exact Unicode bytes.

Rebuilt isolated artifacts pass Python **35 runtime + 46 generated** tests and
Ruby **31 runtime + 43 generated** tests. Both execute the same eleven Bash cases.
Wheel SHA-256: `0a345cc06b2dcd65954da6fbeabab739be5c3604e85a6fca09d05b8a79731629`.
Gem SHA-256: `fda56ed1711ca7c70521ae4da2ffc807e39e70d7474418ffc6b93f52a7fcc976`.
Logs: `tmp/bash-shared-{generation,bindings,python-build,ruby-build,python-artifact,ruby-artifact,audits}.log`.
Reviewed API baselines and all 14 audits pass. Optional `poly fmt` is unavailable;
generation does not prove the formatter gate or independent clean reproducibility.

Next: actual Ruby Bash consumer migration and broader analysis/result-verifier
conformance. These local Linux artifact checks do not approve broad family parity,
source-gem, multi-platform, hosted/downstream or publication gates. The Bash legacy
exports remain unmigrated; no default switch, package publication or Alef push.

## Local Ruby consumer migration (2026-09-17)

Ruby commit `e326d7a0e` replaces the opt-in Bash prototype adapter with the shared
typed core transport. Family-specific dialect, parser and owner identity hooks
preserve JSON/Git behavior. Native-owner diff revisions use typed kernel spans,
not host source scans or host classifications. Full typed records, canonical
conflicts and actual verification remain portable Ruby values. Legacy analysis
shapes are intentionally replaced by kernel owner identities and native spans;
merge2 is current-preferred, not the old fake-base template selection.

The adapter accepts Git path context, empty labels and default width 7, but never
renders markers; custom marker requests fail. Native Ruby defaults are unchanged.
The artifact bundle has no prototype dependency, while released-package CI still
requires the real core package and remains a separate gate.

Against the installed gem above, all 13 provider examples pass, including native
merge3 comparisons, byte/line spans after Unicode, added/deleted owners, trivia,
canonical conflicts, invalid syntax/selectors and directional comment retention.
Full Bash: 463 examples, zero failures, two existing removal-mode pending cases.
JSON regression: 93 examples, zero failures. Git regression: 98 examples, zero
failures, three unavailable-family pending cases before strengthening its conflict
tests. The updated real-Git suite then passes 30 examples with six pending cases:
Go/Rust/TypeScript clean and conflict tests now require their actual providers.
Git status 1 alone is not conflict evidence, since a failed driver produces it too.
The available Bash path proves actual conflict classification before checking Git.

Logs: `tmp/bash-ruby-{final,focused-final}.log`,
`tmp/bash-json-merge-regression.log`, `tmp/bash-git-{final,real-final}.log`.
The migration inventory now marks the Bash consumer migrated locally. Broad
golden-master/full-language authority, hosted/released-package, full lint/coverage
and downstream gates remain open. No prototype publication or Alef push occurred.
