# Typed Go owner engine

`go_merge::typed` consumes validated TreeHaver `ParsedResult` values without
registering a separate parser or calling the prototype facade. The existing
named-owner projector now also returns native references captured while it
establishes each owner. Its original document-only API delegates to that result;
ownership policy is unchanged for other families using the shared projector.

## Supported boundary

The current source-preserving Go engine owns top-level function declarations.
Package/import declarations and comments remain unowned source layout; this is
not import reconciliation or semantic comment attachment. Other declarations,
duplicate function identities, invalid trees and documents without supported
owners reject analysis. This preserves the existing conservative engine boundary,
not full Go-language authority or a substitute for Go-native parser providers.

Typed analysis checks parser language support, successful source-bound normalized
facts, native owner references, exact spans and source bytes. Native node IDs are
recorded during projection, not recovered by source searches or guessed offsets.

## Three-way execution

Go `merge3` is the recursive walk of `RECURSIVE_MERGE_CONTRACT` (spec slices
1056 and 1057) read through `go_merge::profile::GO_PROFILE`. It is the only
engine on this path: the declaration-level owner merge, the membership guard
and the line-selection recovery are not run and no longer exist for Go.

- `go_merge::recursive::merge` merges three validated parses.
  `go_merge::merge_go_three_way` merges three texts and parses them itself.
  Both run the same walk.
- The profile is data: which node kinds hold children, how a child is
  identified, whether order matters. A node both sides changed is descended
  into; a function body is statements, a statement is lines, a line is words.
- A text with no package clause is refused as not a Go source file. Nothing
  else about an input is refused by the family.
- An input the parser rejects is not an error. The three files are merged as
  text (spec slice 1058). The result carries one non-blocking `parse_error`
  warning per rejected input, code `parse.rejected_merged_as_text`, and
  `verification.floor: input_has_no_structure`.
- A clean result must parse again with the selected backend and hold no keyed
  child that neither side has. A structured result that is not accepted, or
  that has more conflicts than the same inputs merged as text, is replaced by
  the text merge; `verification.floor` says so.

## Three-way report

Clean: `output`, `render_report.strategy: source-plan` with byte segments that
partition the output into input ranges, matching
`verification.retained_source_regions`, a fresh `output_parse`, and
`verification.merge_decisions`: one record per decision with `path`, `level`,
`child` (its first line) and `rule`.

Clean text merge of a rejected input: the same byte segments under
`render_report.strategy: text-source-plan`, `verification.output_reparsed:
false`, no `structural_equivalence` and no `output_parse`. The result contract
accepts this shape only when an input parse was rejected, and rejects a
`text-source-plan` result that claims a parsed output.

Conflict: no `output`. One canonical conflict per conflict of the walk:

- `code`: `merge.edit_edit`, `merge.delete_edit` or `merge.add_add`;
- `subject.structural_path`: the path of keyed ancestors (`/function:f`);
- `classification.level` and `classification.kind`;
- one alternative per role with exact regions and digests, or `absent`;
- `localization.status: exact`, with `review_range`, the conflict's block in
  the review. The whole-file conflict of the gate is `whole_document`.

`conflicted_output` is the review: the merged text with one marker block per
conflict in place. `render_report.strategy` is `scoped-conflict-review`,
`outside_conflicts` is `merged`, and `conflict_blocks` lists each block's
range. Marker labels and width are fixed; a request that sets them is
rejected as before.

`verification.owner_classification`, the `go.membership_with_owner_edit`
conflict and the `localized-conflict-review` strategy are not produced for Go.

The sections below that describe the owner engine, its guard and its
line-selection recovery for `merge3` are history. Analyze, diff2 and merge2
still use the owner model described there.

## Validation

Five typed tests cover actual native references and unowned headers, legacy
merge3 parity, fresh no-op output parsing, membership additions/deletions combined
with edits, rejected syntax/roles, wrong output identity/bytes/backend and parser
service failure. Shared projector regressions retain the document-only result and
check native reference identity. Test counts alone do not establish broad parity.

## Common operation profile

`kernel.go.owners.v1`, provider `kernel.go`, supports analyze, diff2, merge2 and merge3
through the existing typed facade, parser registry, limits and cancellation.
Selection permits an omitted dialect or explicit `go`. Unsupported constraints,
marker options reject; no directional base is fabricated.

Analysis projects native owner IDs/spans, embedded parse facts and exact layout.
Embedded validation reconstructs family ownership and rejects altered owner
references while preserving passive fields. Comments remain in native facts and
layout; requested semantic comment/token enrichment is not silently discarded.
Diff2 uses Rust owner decisions plus a whole-document byte summary so package,
import or comment-only changes remain visible. Summaries overlap owner changes
and are not edit scripts or import-merge semantics.

Shared native merge orchestration now accepts a Rust family engine alongside its
analyzer. Existing callers retain the generic default; Go selects its guarded
engine. This is not an FFI callback for host-owned merge decisions or a new registry.
The guard conflict projector checks source-bound parses, recomputes the family
predicate, and checks the actual conflict result before projecting canonical
`ownership` conflict code `go.membership_with_owner_edit`. All three alternatives
carry exact full-document ranges/digests. Localization is whole-document, not a
fabricated owner range. No owner decision IDs or render fragments are invented.
Common `classification_reached` is true for this family conflict decision;
`owner_classification` remains null, correctly distinguishing the generic classifier.

Seven common-profile tests exercise analysis validation, owner/document diffs,
clean/no-op/ordinary-conflict merge3, the family guard including a base-equals-side
shortcut hazard, forged guard messages/sources/provider identity, unsupported
requests, cancellation and exported facade selection. Broader data-only semantic
result verification, complete Go conformance and installed Ruby/Python evidence
remain separate gates; executor projection checks are not foreign-result authentication.

## Directional merge2

The shared directional classifier, source renderer and verifier now execute a
Go-owned function insertion planner. Current owners and every current byte are
retained; only incoming-only functions are inserted at ordered shared anchors or
before the current footer. Unlike legacy `merge_go`, output is not reconstructed
by trimming and joining declarations/imports. Formatting/source retention is proved
by source segments, with a fresh parse verifying owner order and fingerprints.

Before insertion, both inputs must have identical native package/import declaration
fragments in the same order. Different imports—including import formatting—reject
additions rather than silently importing functions with unavailable dependencies.
This is not import reconciliation, name resolution, type checking or a proof of
whole-program validity. With no additions, current wins unchanged even if incoming
headers differ; nothing from incoming is transferred in that case.

Native root children recognize package/import-only directional endpoints. A missing
package or unsupported declaration rejects. This does not widen analyze/merge3's
existing owner requirements. Comments before the package remain module context;
comments after the final package/import declaration travel with the first incoming
function. Later gaps start after the preceding owner's full trailing line, keeping
inline comments attached there. Current header/footer bytes are never replaced.

Byte scans locate newline framing only; syntax, declaration identity and comment
ranges come from native tree nodes. Reordered anchors with additions, overlapping
or same-line placement, unowned code and absent newline boundaries reject without
output. No separator, base revision or retention evidence is fabricated.

All nine common Go tests pass, with directional cases covering current preference,
Unicode comments, first-function comments, module/footer retention, package-only
targets, matching imports, no-final-newline no-op, and rejected imports/package,
syntax, anchors and framing. Each successful case checks exact source-segment bytes
and complete ordered retention of current. A separate engine test rejects forged
owner documents even on the no-additions fast path. Installed binding fixtures and
actual Ruby migration are still required before marking this consumer migrated.

## Shared installed binding verification (2026-09-17)

Fixtures `15a154a` adds twelve shared cases for all four common operations:
native owner analysis and rejection, owner/header diffs, current preference,
comment/package-only insertion, rejected imports, independent/conflicting/no-op
merge3 and the Go-specific ownership guard. The guard asserts its canonical code,
whole-document scope, base participation and absence of invented owner decisions.
Alef generates four files per language. Test helpers select the Go profile and
register parsers but contain no merge or ownership decisions.

Fresh isolated Linux artifacts pass: Python 35 runtime plus 58 generated cases;
Ruby 31 runtime plus 55 generated cases. Each executes the same twelve Go cases.
Ruby linkage, RBS validation, reviewed API baselines and all 14 audits pass.
Wheel SHA-256: `dd4184dfd9004d92726fb51e2694409c10d3879af065a0f35704f73873b57676`.
Platform gem SHA-256: `0dab85ad633170fabe61688efbc8837c8ca97ff134a6da56c9f7483b41176c43`.
Logs: `tmp/go-shared-{generation,python-build,ruby-build,python-artifact,ruby-artifact,audits}.log`.
Optional poly formatting is unavailable; no formatter gate is claimed.

Actual Ruby Go consumer migration remains next. These checks do not prove source-
gem, multiplatform, hosted/downstream or full-language authority. No default,
publication or Alef-upstream gate is changed by local installed-artifact success.

## Local Ruby consumer migration (2026-09-17)

Ruby `5044107bd` migrates opt-in `rust.go` to the shared typed transport, selecting
this profile with family-specific parser/identity hooks. It no longer inherits the
prototype adapter or computes diff decisions in Ruby. Full canonical conflicts,
native spans and verification remain portable values. Current-preferred merge2
intentionally differs from the native Ruby incoming-preferred operation; tests
assert both outcomes rather than claim equivalence. The native default is unchanged.
Neutral Git framing is accepted; custom markers/labels remain unsupported.

Against the installed gem above, all 57 Go examples pass, including 16 focused
provider cases. A reorder test previously used literal single-quoted newline
escapes, leaving its inputs unchanged; it now actually reorders functions and
passes native/typed comparison. Tests cover directional comments/import rejection,
UTF-8 byte spans, whole-document guard evidence, trivia diffs, deterministic no-op
output and unsupported selectors. No prototype gem is loaded.

Bash regression: 463 examples, no failures, two existing removal-mode pending
cases. JSON: 93 examples, no failures. Git: 98 examples, no failures, four pending
Rust/TypeScript cases. Real Go clean/conflict driver paths execute; provider conflict
evidence is checked before interpreting Git exit status. API baselines and 14 audits
pass. Logs: `tmp/go-ruby-{full,focused-final}.log`,
`tmp/go-{bash-merge,json-merge}-regression.log`, `tmp/go-git-regression.log` and
`tmp/go-consumer-audits.log`. Full-language/golden-master authority, downstream,
hosted/released-package and full lint/coverage gates remain open.
