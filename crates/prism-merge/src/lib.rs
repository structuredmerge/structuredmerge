#![doc = include_str!("../README.md")]
use std::sync::Once;

use tree_haver::{BackendReference, register_backend};

pub mod impact;
pub mod merge;
mod prism_tree;
mod provider;

pub use provider::PrismProvider;

pub const PACKAGE_NAME: &str = "prism-merge";
pub const BACKEND_ID: &str = "prism";

pub(crate) fn ensure_backend_registered() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_backend(BackendReference {
            id: BACKEND_ID.to_string(),
            family: "native".to_string(),
        });
    });
}

/// The Ruby backends this crate provides.
pub fn available_ruby_backends() -> Vec<String> {
    ensure_backend_registered();
    vec![BACKEND_ID.to_string()]
}
