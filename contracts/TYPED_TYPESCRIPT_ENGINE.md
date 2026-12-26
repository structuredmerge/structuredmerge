# Typed TypeScript/TSX declaration engine

`typescript_merge::typed` consumes validated TreeHaver results and reuses the
existing family owner policy. Native node identities and complete wrapper spans
are retained during projection; no host source searches, new parser registry,
prototype adapter or host merge decisions are introduced.

The existing kinds are class, enum, function, function signature, interface,
internal module, type alias and variable declarator. Supported single-owner
export/ambient/lexical wrappers retain their entire source range. Imports and
comments remain unowned layout; declaration bodies, including JSX in TSX, are
opaque. Native name-field fragments provide identities; a destructuring pattern
such as `{ a }` is one opaque variable identity, not separate binding ownership.

The owner projection above serves analyze and diff2 only. It still rejects
multi-declarator statements, export/ambient lexical wrappers, duplicate
identities/overload sets, unsupported top-level expressions and ownerless
documents. `declare namespace` works through its ambient wrapper; plain
`namespace` is an unsupported expression wrapper with the current
grammar/projector. This is not full TypeScript semantic analysis, import
resolution, overload merging or compiler-provider promotion.

## Merge execution

Merge3 and merge2 are the recursive walk of the Recursive Merge Contract, read
through `typescript_merge::profile::TYPESCRIPT_PROFILE`. There is no TypeScript
merge code: the profile is data and `typescript_merge::recursive` hands it to
`ast_merge::merge_profile`.

- The program is an unordered group of keyed items. An import is keyed by the
  module it reads; an export or ambient declaration by the declaration it
  wraps; a lexical statement by its first declarator.
- Imports rank before every other item.
- A function body is an ordered group of statements. A class or interface body
  is an unordered group of members keyed by name. A namespace body is a group
  of items.
- An import declares the local names it binds. A merge never brings together
  two imports that bind one name: without a base the incoming import is not
  added, and with a base the result is the text merge's.
- A file directive (`#!`, `/// <reference`, `// @ts-check`, `// @ts-nocheck`,
  `/* eslint-`, `// eslint-disable `) documents the file and stays at its top.
- What the profile does not describe is text, merged by line and then by word.
  Edits to separate declarators of one statement merge.

The kernel executes it in `recursive_operation`, as it does for Go and Rust: a
clean result is reparsed with the selected grammar, a conflict is the smallest
node both sides changed and never smaller than a line, and an input the parser
rejects is merged as text with a `parse_error` warning (merge3 only). The OXC
backend emits a shallower tree (no class members or statements), so it
descends less far and falls to text sooner.

Known limits: two declarations on one line make the file one text node; a
template that declares one item twice adds it twice; overload signatures share
one key and pair by occurrence; nothing checks that an added declaration's
names resolve.

## Common operations and dialect selection

`kernel.typescript.owners.v1` selects `kernel.typescript` for analyze, diff2, merge2
and merge3. Family identity stays `typescript`; omitted/`typescript` dialect selects
the TypeScript grammar and `tsx` selects the TSX grammar. Parser selection,
execution and output verification use that requested grammar. An explicitly
selected TypeScript-only backend cannot satisfy TSX. Embedded analysis validation
checks the requested grammar against parser evidence and reruns owner projection.
Unknown dialects and a `tsx` family alias are rejected, not silently normalized.

Diff2 includes exact whole-owner changes and a complete-source summary for changed
import/comment/layout bytes; overlapping summaries are not edit instructions.
Merge3 and merge2 are the recursive walk (see Merge execution). Clean results
require a fresh matching output parse, including no-ops. Custom marker policies
fail closed.

Eight common tests cover both dialects, native merge3 parity and canonical conflicts,
native identity/dialect tampering, owner/import/comment diffs, JSX analysis/diff/
merge and output reparsing, wrong/missing backend selection, cancellation, default
dialect selection, unsupported policies and directional merges. These are source-level common
API tests, not installed package or foreign-parser authentication gates.

## Directional merge2

Merge2 is the walk without a base: the current source is preferred and every
current byte is kept in order. What only the incoming source has is added after
the incoming sibling before it, imports before other items. A comment directly
above an incoming item travels with it; a comment separated from it by a blank
line does not. A comment the current source opens with, which belongs to no
item, stays at the head. An incoming import of a name the current source binds
is not added. Merge2 still rejects an input the parser rejects.

## Shared fixtures and installed bindings

Twenty-eight canonical TypeScript/TSX fixtures now exercise all four operations
through Alef-generated Ruby/Python tests. Each grammar runs native analysis,
unsupported-wrapper rejection, owner/import diff, directional current preference,
document headers, comments, interleaved imports, an import of a bound name and
independent/conflicting/unchanged merge3. Additional JSX cases verify TSX analysis
and merges and TypeScript rejection. Helpers select the requested grammar and
transport typed requests; they contain no ownership or merge decisions.

Rebuilt isolated Linux x86_64 packages pass: Python 3.14.2 / LibCST 1.9.0 runs 35
runtime tests and 101 generated cases; Ruby 4.0.6 / ABI 4.0.0 runs 31 runtime tests
and 98 generated cases. Package contents, reviewed API surfaces, Ruby linkage and
RBS validation pass. Eight new test files were generated with the local Alef
bridge; optional `poly fmt` was unavailable, so that formatting gate is not claimed.

## Ruby consumer migration

Ruby main `1db86895d` migrates opt-in `rust.typescript` to the existing
`Ast::Merge::TypedCoreProvider`. The compatibility name remains, but the adapter
no longer inherits or loads the prototype. Both TypeScript and TSX are explicit
dialects; all four operations use the typed kernel and existing TreeHaver registry.
Native IDs/byte spans, canonical conflicts and actual verification are transported,
not recomputed as host merge semantics. Neutral Git framing is accepted; custom
labels/widths fail closed. Native defaults remain unchanged.

All 55 TypeScript examples, including 18 focused provider cases, pass against the
installed core without skips. Native merge3 comparisons cover functions, variables,
comments, imports and JSX. Native incoming-preferred merge2 intentionally differs
from typed current preference; both results are asserted and documented. Additional
tests cover all four TSX operations and TypeScript JSX rejection, native wrapper
spans after UTF-8, headers/imports/comments, deterministic no-op reparsing, import
diffs and unsupported selectors/encoding. No prototype gem is loaded.

Rust/Go/JSON/Bash regressions pass against the same installed artifact.
Real Git integration also passes all 98 examples without pending cases, including
the actual TypeScript clean and conflict paths.
These local consumer tests do not establish source-gem distribution, the full platform matrix
or publication readiness. No Alef changes were pushed.
Full-language/golden-master/downstream, native compiler provider, platform/ABI,
publication and default-authority gates remain separate.
