# Merge byte evidence

The recursive walk copies its output from the sources. Every piece of output
records the revision and byte range it was copied from, so there is no post-hoc
search for matching text. The one exception is a separator a group needs and no
source has; its piece says what was written.

`byte_evidence` checks a three-way result and `directional_render` a two-way
one. They reject gaps, overlaps, incomplete coverage, duplicate or empty IDs,
missing revisions, invalid ranges, unequal bytes and incorrect digests.
A result that fails the check has no output.

The common operation's render report lists a source segment for every output
byte: the revision, its byte range there, the range in the output and the
SHA-256 of the bytes. Installed-artifact tests independently verify the partition and
digests using each runtime's own byte slicing and SHA-256 implementation.

This is the exact output-partition component of Slice 1027, **not** the complete
`structuredmerge.preservation-evidence/v1` envelope. It does not yet prove
policy-specific comment/unknown-syntax claims, dispositions for unselected or
deleted protected regions, or all per-property required/passed states. A clean
merge is not a claim that every public preservation policy is supported.
