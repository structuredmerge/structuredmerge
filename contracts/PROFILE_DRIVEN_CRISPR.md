# Profile-driven CRISPR execution

**Status** The first slice implements atomic delete by profile key for
`kernel.gitignore.document.v1`. The same executor will support other document
profiles as their edit boundaries are verified.

## Ownership

- `ast-merge` supplies member identities and source coordinates from the
  existing `MergeProfile` walk. It also owns the explicit byte-edit renderer.
- `ast-crispr` selects members, evaluates the existing `Limit`, and plans
  edits over one input snapshot. It has no language registry or parser
  lifecycle of its own.
- `structuredmerge-core` resolves the explicit profile and dialect, negotiates
  the parser through TreeHaver, enforces execution limits, and verifies the
  result. The profile registration supplies the existing merge profile, its
  parse validation rules, and the enabled edit boundaries. The binding exposes
  the same typed operation and errors on each host.

The existing CRISPR report DTOs describe vocabulary and remain independent of
execution. Merge operations and CRISPR can expose different capabilities for
the same profile. Text-only profiles, git file-set orchestration, and merge
profiles with unverified edit boundaries are outside the first slice.

## Member projection

Add an opt-in member projection alongside the existing merge tree in
`ast_merge::merge_profile`. Reuse the walk's group traversal, key computation,
key/value pairing and contextual member layout. Record the member's effective
key, parent group, and original-source boundaries. Preserve source occurrence
order, including duplicate keys. An unsupported geometry must remain visible
to selection if it contains selectable keys. If projection cannot establish
complete coverage of the requested group, report an unsupported boundary
before returning a match count.

A `MergeNode.range` can include a comment, indentation, a line ending, or
several members coalesced on one line. A parser span can omit part of a paired
member or include trivia beyond it. Neither is a general-purpose edit range.
Carry the member body and any verified whole-line range explicitly. Never
infer a range from a key in `HELD_KEY`, a synthetic text child, or a merge gap.
Retain the existing merge tree and output as regression checks for the shared
projection work.

The first boundary policy is **whole member line**. It requires one structural
member to own the line and a tokenizer/parser-backed boundary that excludes
other syntax and comments. It removes that line and its LF or CRLF, or ends at
EOF when there is no newline. It preserves leading comments, adjacent blank
lines, and any source prefix such as a BOM. Unsupported cases fail before
rendering. Deleting comma-separated members, repairing an emptied indented
block, and removing attached comments each require a separately verified policy.

## Proposed typed call

```text
execute_structural_edits(
  request: { request_id, source: SourceInput, profile_id, dialect?,
             operations: [{ action: "delete", keys: [String], limit?: { constraints: [...] } }] },
  limits: { source_edits: SourceEditLimits, parse: ParseLimits,
            max_operations, max_selectors,
            max_selector_bytes }
) -> Result<{
  request_id, source: SourceDescriptor, profile_id, parser_identity,
  output: String, operations: [{ matched_count, original_ranges: [ByteRange] }]
}, CoreError>
```

- The first selector is an exact union of profile keys among document-group
  members. Keys are opaque, case-sensitive strings. A repeated requested key
  does not multiply matches. Each matching source occurrence counts once.
  Empty key lists are invalid. Nested selectors can later name a parent via
  a sequence of typed group/key steps. An ambiguous parent fails selection.
- An omitted limit means exactly one match. A supplied limit with an empty
  constraint list allows zero or more. Reuse
  `Limit::from_constraints` and evaluate each operation against all its matches
  on the original document. A permitted zero-match operation returns zero
  ranges. A batch with no matches returns the original source byte for byte.
- Ranges are half-open UTF-8 byte offsets into the verified input. Return ranges
  in source order and operation reports in request order. Overlapping edits,
  including the same target requested by two operations, reject the batch.
  Adjacent ranges can be deleted together without deleting the gap between
  nonadjacent ranges.
- The call reads and returns text in memory. A caller applying the output to a
  file should compare the original descriptor with the file's current revision
  before writing. Filesystem application belongs to the caller.

## Verification

1. Validate the UTF-8 source-role input and bound the count and size of
   operations and selector keys before parsing. Reuse the typed source-edit
   limits for source bytes, expanded edit count, and projected output bytes.
   Use the host parse service's resource and cancellation controls for both
   parses. Stop match expansion when a resource limit is exceeded.
2. Resolve the declared profile, dialect and parser once. Bind the accepted
   parse to the input descriptor and retain the parser identity. Accept only
   a successful parse admitted by the profile. Honor the existing cached-only
   policy for language-pack grammars. Register a cached gitignore parser with
   `register_cached_language_pack_parser` before calling the operation.
3. Check cardinality and resolve every precise edit range. Share the validated
   edit rendering path with `apply_explicit_source_edits` and render against
   the original snapshot once. The renderer checks UTF-8 boundaries and
   overlapping ranges.
4. Reparse changed output with the same parser identity and registry snapshot.
   Reapply the profile's validation. For gitignore, also compare the ordered
   sequence of surviving pattern keys with the original sequence minus the
   selected occurrences. This catches a changed interpretation of a surviving
   rule even when the file parses. A permitted no-op needs only the input
   parse. Any failure returns a typed error without output.

Reuse established codes for unsupported profiles, rejected parses, resource
limits and rejected byte edits. Define typed codes for failed cardinality and
unsupported edit boundaries. A parser, profile, or projection failure must
never surface as a successful zero-match edit or a text fallback.

## Delivery and parity

1. **Core delete.** Add the projection, planner and typed core call with an
   explicit gitignore capability. Use the existing `GITIGNORE_PROFILE` and its
   `pattern` identities. Verify exact output for duplicates, zero matches,
   adjacent matches, comments, blank lines, UTF-8, LF, CRLF, and EOF with and
   without a final newline. Cover stale
   input descriptors, unsupported spans, failed cardinality, overlapping
   edits, unavailable grammars, output rejection, and resource limits. Run
   existing merge tests to check that projection does not change merging.
2. **Bindings and kettle-jem.** Generate and verify the typed call in the
   supported bindings using shared fixture expectations. Switch
   `strip_forbidden_gitignore_rules` when the Ruby artifact exposes the call.
   Retain line cleanup for older artifacts until a released minimum can
   require structural edits. Keep
   `Gemfile.lock`, `/Gemfile.lock`, and `**/Gemfile.lock` as kettle-jem
   policy. Read pattern bodies from the existing typed gitignore parse and
   apply kettle-jem's trailing-whitespace policy there. Submit exact profile
   keys against that parse's source descriptor with an explicit zero-or-more
   limit. Keep key identity shared with merge. Use parity fixtures
   for leading spaces, escaped spaces, comments, negation, and repeated runs.
   Exercise the installed Ruby artifact and apply the required TSLP skip on
   Ruby head.
3. **Replace, insert and profile expansion.** Add exact body replacement with
   explicit text, preserving bytes outside the body. Then add insertion before
   or after exactly one selected anchor, with the boundary policy supplying
   slot placement and separator handling. Both use the same original-source
   batch and output validation. Promote a second line-oriented profile and a
   separated JSON group to verify the abstraction across both geometries.
   Advertise each operation per profile after its parser, boundary and
   byte-preservation fixtures pass. Move, comment-owned edits, and adapter API
   migration can follow when their selection and rendering contracts are defined.

### Gitignore parser evidence

A direct probe of the tree-sitter-gitignore grammar from the core-pinned
language pack 2.2.0 accepted LF and CRLF. It excluded unescaped trailing
spaces from `pattern` spans, retained trailing tabs, and retained leading
spaces, escaped trailing spaces, and the leading `!` of a negation.
`GITIGNORE_PROFILE` keys include the exact span text, so the bare
`gitignore:Gemfile.lock` key misses the tab-suffixed pattern that kettle-jem
currently removes. The probe also reported a parse error for a final pattern
without a newline. Empty input parsed successfully.

TreeHaver supplies a temporary final LF to the pinned grammar for an
unterminated gitignore input. Both its typed and normalized parse projections
clamp coordinates to the original EOF. The verified source descriptor and
source fragments always describe caller-supplied bytes. A structural merge
can record a separate, written LF when it joins two otherwise unterminated
lines and neither input has a newline to copy. The parser workaround is
tracked upstream at [tree-sitter-gitignore#5](https://github.com/shunsambongi/tree-sitter-gitignore/issues/5).

Kettle-jem inspects the typed gitignore tree, applies its whitespace policy to
pattern nodes, and submits the corresponding exact keys to CRISPR. Older core
artifacts retain the previous cleanup path until a core release provides
structural edits.
