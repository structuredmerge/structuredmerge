//! Load one grammar through the normal language-pack loader, downloading it into the
//! configured cache when missing. CI runs this before suites that need grammars: a
//! failed download is retried here, and reported with the loader's own message, which
//! parser selection reduces to `selection.no_parser`.
//!
//! The language pack caches the whole platform bundle, so preparing one language also
//! spares later languages the download.
//!
//! Usage: `cargo run -p tree-haver --example prepare_grammar -- LANGUAGE`
use std::{process::ExitCode, thread, time::Duration};
use tree_haver::{
    language_pack_provider::LanguagePackProvider,
    service::{ParserProbeRequest, ParserProvider},
};

const RETRY_DELAYS_SECS: [u64; 3] = [5, 15, 30];

fn load(language: &str) -> Result<(), String> {
    let provider = LanguagePackProvider::new("ci.prepare".into(), language.into())
        .map_err(|fault| fault.message)?;
    provider
        .probe(&ParserProbeRequest { language: language.into(), dialect: None })
        .map(|_| ())
        .map_err(|fault| format!("{}: {}", fault.code, fault.message))
}

fn main() -> ExitCode {
    let Some(language) = std::env::args().nth(1) else {
        eprintln!("usage: prepare_grammar LANGUAGE");
        return ExitCode::from(2);
    };
    let attempts = RETRY_DELAYS_SECS.len() + 1;
    for attempt in 1..=attempts {
        match load(&language) {
            Ok(()) => {
                println!("{language} grammar ready (attempt {attempt} of {attempts})");
                return ExitCode::SUCCESS;
            }
            Err(error) => {
                eprintln!("{language} grammar attempt {attempt} of {attempts} failed: {error}");
            }
        }
        if let Some(delay) = RETRY_DELAYS_SECS.get(attempt - 1) {
            thread::sleep(Duration::from_secs(*delay));
        }
    }
    ExitCode::FAILURE
}
