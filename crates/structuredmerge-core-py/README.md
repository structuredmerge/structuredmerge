[![structuredmerge Logo by Aboling0, CC BY-SA 4.0][🖼️structuredmerge-i]][🖼️structuredmerge]

[🖼️structuredmerge-i]: https://logos.galtzo.com/assets/images/structuredmerge/avatar-192px.svg
[🖼️structuredmerge]: https://github.com/structuredmerge

# structuredmerge-core-py

The PyO3 extension crate behind the `structuredmerge-core` Python package. It
exposes the typed kernel facade,
[`structuredmerge-core`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core),
to Python.

The source in `src/` is generated from the repository's binding configuration.
Do not edit it by hand; regenerate it instead.

This crate is not published to crates.io and is not meant to be used from
Rust. Python users install the wheel built from
[`packages/python`](https://github.com/structuredmerge/structuredmerge/tree/main/packages/python):

```console
pip install structuredmerge-core
```

The C bindings are the sibling crate
[`structuredmerge-core-ffi`](https://github.com/structuredmerge/structuredmerge/tree/main/crates/structuredmerge-core-ffi).
