# Typed native-parser integration

Three-way merge of YAML is the shared recursive walk read through
`profile::YAML_PROFILE` (`recursive::merge`). A block mapping is a group of
entries keyed by the text of their keys, at every depth; Psych lists keys and
values as alternating children, which the profile's `pair_fields` joins into
one entry. Sequences, scalars and flow collections are text. What the profile
does not describe (a complex key, for one) is merged as text, never refused.

`typed::mapping_owners` and `typed::mapping_analysis` remain for `analyze`,
`diff2` and the older `merge_yaml_mapping` entry point. They consume
`structuredmerge.extension/ruby-psych/v1` syntax facts and accept only a
single block mapping with unique, unambiguous string keys; nested values are
whole owners there.

Run the real native-parser gate with Ruby/Psych installed:

```sh
cargo test -p yaml-merge --test typed_psych_merge --locked -- --ignored
```

The test-only `tests/support/psych_facts.rb` process harness implements parsing
only, registered behind TreeHaver's provider trait. It never receives a merge
operation or executes merge logic. It handles Psych's character columns,
implicit EOF row, and BOM offsets while retaining exact UTF-8 bytes; bare-CR
coordinates are explicitly unsupported in this harness. The integration tests
exercise independent edits, conflicts, malformed input, explicit selection,
role ordering, nested values, and preservation of comments, CRLF, BOM,
non-ASCII bytes, and missing final newlines. Current CI invokes this gate
explicitly; normal workspace tests mark it ignored because Ruby is optional
for Rust-only development.

This harness is not a production process protocol, generated binding, or
installed-package gate. The generated Ruby `ParserHost`, full diagnostics and
preservation envelopes, wider YAML golden-master coverage, comment ownership,
and Python LibCST integration remain required by the active plan. No prototype
package is used or published by this path.
