[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# 💎 ingest_observation

[![Source](https://img.shields.io/badge/source-github-238636.svg)](https://github.com/structuredmerge/structuredmerge) ![License](https://img.shields.io/badge/license-MIT-259D6C.svg)

## 🌻 Synopsis

`ingest_observation` verifies `structuredmerge.ingest-observation/v2`
envelopes: signed-off records that say "this producer observed these chunks of
this scope at this revision". It is validation only. The library does no I/O,
has no parser dependency and forbids `unsafe`.

`verify(&envelope, &context, &mut state)` checks an envelope against context
the caller already trusts, never against claims inside the envelope itself:

- the schema id and the payload digest,
- strict JSON: duplicate keys, non-finite numbers and unknown top-level fields
  are rejected, not dropped,
- the producer and scope match the trusted context,
- a retry with the same idempotency key must carry the same content,
- the expected prior revision matches the trusted head,
- the prior and current chunk inventories, revision ancestry, source time
  interval, lineage assertions and deletions are well formed and consistent.

On success it returns a `Decision` and records the observation in `state`. On
failure `state` is left untouched and the `Error` carries a stable `ErrorCode`.

The crate is internal to the workspace (`publish = false`).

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

This crate is not published. Inside this workspace, depend on it by path:

```toml
[dependencies]
ingest_observation = { path = "../ingest-observation" }
```

## ⚙️ Configuration

There is no configuration. Everything the verifier trusts is passed in a
`Context`: `scope`, `producer_id`, `head_revision_ref`,
`prior_inventory_digest`, `evidence_refs`, `authorities` and `resources`.

## 🔧 Basic Usage

An envelope whose digest does not match its payload is rejected before anything
else is looked at, and the state is not changed:

```rust
use ingest_observation::{Context, Envelope, State, verify};
use std::collections::{HashMap, HashSet};

let envelope = Envelope {
    schema: "structuredmerge.ingest-observation/v2".to_string(),
    payload_json: "{}".to_string(),
    payload_digest: "sha256:not-the-digest".to_string(),
};
let context = Context {
    scope: serde_json::Map::new(),
    producer_id: "producer-1".to_string(),
    head_revision_ref: String::new(),
    prior_inventory_digest: String::new(),
    evidence_refs: HashSet::new(),
    authorities: HashMap::new(),
    resources: HashMap::new(),
};
let mut state = State::default();

assert!(verify(&envelope, &context, &mut state).is_err());
assert!(state.accepted.is_empty());
assert!(state.head.is_none());
```

The `ingest-observation-verify` executable does one verification from files:

```console
cargo run -p ingest_observation -- envelope.json context.json
```

It prints the decision or the error as JSON. Exit status `0` means verified,
`1` means verification failed, and `2` means a usage or I/O error.

## 🤝 Contributing

Contributions are welcome. Missing optional service integrations are reported by the generator instead of rendered as broken badges.

## 📌 Versioning

This project follows semantic versioning for its public API where practical.

## 📄 License

This project is made available under the MIT License (MIT).

## 🤑 A request for help

Please support the project by using it, reporting issues, and contributing improvements.
