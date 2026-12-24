//! `TREE_HAVER_BACKEND` picks the backend that reads Ruby for `smorg impact`.
use std::{fs, process::Command};

const FALLBACK_NOTE: &str = "tree-sitter fallback";

fn impact_stderr(backend: Option<&str>) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp");
    fs::create_dir_all(&root).unwrap();
    let dir = tempfile::tempdir_in(root.canonicalize().unwrap()).unwrap();
    for name in ["before", "after", "consumer"] {
        fs::create_dir(dir.path().join(name)).unwrap();
        fs::write(dir.path().join(name).join("dep.rb"), "def greet = 1\n").unwrap();
    }
    let mut command = Command::new(env!("CARGO_BIN_EXE_smorg"));
    command.arg("impact").env_remove("TREE_HAVER_BACKEND");
    for name in ["before", "after", "consumer"] {
        command.arg(format!("--{name}")).arg(dir.path().join(name));
    }
    if let Some(backend) = backend {
        command.env("TREE_HAVER_BACKEND", backend);
    }
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn the_environment_selects_the_fallback() {
    assert!(impact_stderr(Some("kreuzberg-language-pack")).contains(FALLBACK_NOTE));
}

#[cfg(feature = "prism")]
#[test]
fn prism_reads_ruby_unless_a_known_backend_is_named() {
    for backend in [None, Some("prism"), Some("auto"), Some(""), Some("no-such-backend")] {
        assert_eq!(impact_stderr(backend), "", "{backend:?}");
    }
}
