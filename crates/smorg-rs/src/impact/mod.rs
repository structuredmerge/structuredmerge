//! Thin CLI shell for `smorg impact`.
//!
//! All parsing, canonical AST fingerprinting, symbol extraction, diffing,
//! transitive callee propagation, and verdict classification live in the SM
//! toolkit (`tree-haver`, `ast-merge::impact`, `prism-merge::impact`,
//! `rust-merge::impact`, `typescript-merge::impact`).

use ast_merge::impact::{
    ApiReport, FileFacts, ImpactReport, Level, Verdict, analyze_api, analyze_impact,
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct ImpactOptions {
    pub before: PathBuf,
    pub after: PathBuf,
    /// Absent with `api`.
    pub consumer: Option<PathBuf>,
    /// Report public API changes between `before` and `after`, with no consumer.
    pub api: bool,
    /// With `api`: namespaces that are not public API.
    pub internal: Vec<String>,
    pub format: String,
    pub lang: Option<String>,
    /// Exit 3 (`UNKNOWN`) when anything could not be checked.
    pub strict: bool,
}

pub fn run_impact(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let opts = match parse_args(args) {
        Ok(Some(opts)) => opts,
        Ok(None) => {
            let _ = writeln!(
                stdout,
                "Usage: smorg impact --before PATH --after PATH --consumer PATH [--lang ruby|rust|typescript] [--json] [--strict]\n       smorg impact --api --before PATH --after PATH [--internal NAMESPACE]... [--json]"
            );
            return 0;
        }
        Err(msg) => {
            let _ = writeln!(stderr, "smorg impact: {msg}");
            return 4;
        }
    };

    let ruby_backend = ruby_backend();
    let before_facts = match collect_facts(&opts.before, opts.lang.as_deref(), &ruby_backend) {
        Ok(f) => f,
        Err(err) => {
            let _ = writeln!(stderr, "smorg impact: failed reading --before: {err}");
            return 4;
        }
    };
    let after_facts = match collect_facts(&opts.after, opts.lang.as_deref(), &ruby_backend) {
        Ok(f) => f,
        Err(err) => {
            let _ = writeln!(stderr, "smorg impact: failed reading --after: {err}");
            return 4;
        }
    };
    if opts.api {
        if before_facts.iter().chain(&after_facts).any(|file| file.language == "ruby")
            && ruby_backend == FALLBACK_RUBY_BACKEND
        {
            let _ = writeln!(stderr, "{FALLBACK_RUBY_NOTE}");
        }
        return print_api(
            &analyze_api(&before_facts, &after_facts, &opts.internal),
            &opts,
            stdout,
            stderr,
        );
    }
    let consumer = opts.consumer.clone().unwrap_or_default();
    let consumer_facts = match collect_facts(&consumer, opts.lang.as_deref(), &ruby_backend) {
        Ok(f) => f,
        Err(err) => {
            let _ = writeln!(stderr, "smorg impact: failed reading --consumer: {err}");
            return 4;
        }
    };

    let report = analyze_impact(&before_facts, &after_facts, &consumer_facts);
    let read_ruby = [&before_facts, &after_facts, &consumer_facts]
        .iter()
        .any(|facts| facts.iter().any(|file| file.language == "ruby"));
    if read_ruby && ruby_backend == FALLBACK_RUBY_BACKEND {
        let _ = writeln!(stderr, "{FALLBACK_RUBY_NOTE}");
    }

    if opts.format == "json" {
        match serde_json::to_string_pretty(&report) {
            Ok(json) => {
                let _ = writeln!(stdout, "{json}");
            }
            Err(err) => {
                let _ = writeln!(stderr, "smorg impact: failed serializing JSON: {err}");
                return 4;
            }
        }
    } else {
        print_text_report(&report, stdout);
    }

    if opts.strict { report.strict_verdict.exit_code() } else { report.verdict.exit_code() }
}

/// Print what changed in the public API. Exit 0, or 3 when a file could not
/// be parsed.
fn print_api(
    report: &ApiReport,
    opts: &ImpactOptions,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    if opts.format == "json" {
        match serde_json::to_string_pretty(report) {
            Ok(json) => {
                let _ = writeln!(stdout, "{json}");
            }
            Err(err) => {
                let _ = writeln!(stderr, "smorg impact: failed serializing JSON: {err}");
                return 4;
            }
        }
    } else {
        let _ = writeln!(stdout, "{}", report.summary);
        for error in &report.parse_errors {
            let _ = writeln!(stdout, "  {error}");
        }
        for fact in &report.facts {
            let place = match fact.line {
                Some(line) => format!(" ({}:{line})", fact.file),
                None => format!(" ({})", fact.file),
            };
            let moved = if fact.before.is_some() || fact.after.is_some() {
                format!(
                    "  {} -> {}",
                    fact.before.as_deref().unwrap_or("-"),
                    fact.after.as_deref().unwrap_or("-")
                )
            } else {
                String::new()
            };
            let detail =
                fact.detail.as_ref().map(|detail| format!("  [{detail}]")).unwrap_or_default();
            let _ = writeln!(stdout, "  {:<26} {}{place}{moved}{detail}", fact.kind, fact.symbol);
        }
    }
    if report.parse_errors.is_empty() { 0 } else { 3 }
}

fn parse_args(args: &[String]) -> Result<Option<ImpactOptions>, String> {
    let mut api = false;
    let mut internal: Vec<String> = Vec::new();
    let mut before: Option<PathBuf> = None;
    let mut after: Option<PathBuf> = None;
    let mut consumer: Option<PathBuf> = None;
    let mut format = "text".to_string();
    let mut lang: Option<String> = None;
    let mut strict = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(None),
            "--before" | "--from" => {
                i += 1;
                before = Some(PathBuf::from(args.get(i).ok_or("--before requires a path")?));
            }
            "--after" | "--to" => {
                i += 1;
                after = Some(PathBuf::from(args.get(i).ok_or("--after requires a path")?));
            }
            "--consumer" => {
                i += 1;
                consumer = Some(PathBuf::from(args.get(i).ok_or("--consumer requires a path")?));
            }
            "--api" => api = true,
            "--internal" => {
                i += 1;
                internal.push(args.get(i).ok_or("--internal requires a namespace")?.clone());
            }
            "--json" => format = "json".into(),
            "--strict" => strict = true,
            "--format" => {
                i += 1;
                format = args.get(i).ok_or("--format requires text|json")?.clone();
            }
            "--lang" => {
                i += 1;
                lang = Some(args.get(i).ok_or("--lang requires ruby|rust|typescript")?.clone());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }

    if !matches!(format.as_str(), "text" | "json") {
        return Err("invalid format".into());
    }
    lang = match lang.as_deref() {
        None | Some("auto") => None,
        Some("ruby" | "rb") => Some("ruby".into()),
        Some("rust" | "rs") => Some("rust".into()),
        Some("typescript" | "ts" | "tsx" | "javascript" | "js" | "jsx") => {
            Some("typescript".into())
        }
        Some(other) => return Err(format!("invalid language: {other}")),
    };
    if api && consumer.is_some() {
        return Err("--api takes no --consumer".into());
    }
    if !api && !internal.is_empty() {
        return Err("--internal requires --api".into());
    }
    Ok(Some(ImpactOptions {
        before: before.ok_or("missing required --before <path>")?,
        after: after.ok_or("missing required --after <path>")?,
        consumer: if api {
            None
        } else {
            Some(consumer.ok_or("missing required --consumer <path>")?)
        },
        api,
        internal,
        format,
        lang,
        strict,
    }))
}

/// Ruby backends, best first. Prism is the reference; the tree-sitter
/// extractor is a best-effort fallback for a build without Prism.
const RUBY_BACKENDS: &[&str] = &["prism", FALLBACK_RUBY_BACKEND];
const FALLBACK_RUBY_BACKEND: &str = "kreuzberg-language-pack";
const FALLBACK_RUBY_NOTE: &str = "smorg impact: Ruby was read with the tree-sitter fallback, not Prism; the analysis is best-effort";

/// The backend that reads Ruby for this run, chosen by TreeHaver's parser
/// service: the backend selected with `tree_haver::with_backend` or named by
/// `TREE_HAVER_BACKEND`, or else the
/// first of `RUBY_BACKENDS` that is registered and loads. One backend reads
/// every file of a run, because fingerprints from different backends do not
/// compare.
fn ruby_backend() -> String {
    select_ruby_backend().unwrap_or_else(|| FALLBACK_RUBY_BACKEND.to_string())
}

fn select_ruby_backend() -> Option<String> {
    use tree_haver::{
        language_pack_provider::LanguagePackProvider,
        service::{
            ExecutionContext, ParseOptions, ParserRegistry, ParserSelection,
            ParserSelectionRequest, TreeHaverParseService,
        },
    };

    let registry = ParserRegistry::default();
    // Prism registers its backend id on construction, so it comes first: an
    // id that is not registered cannot be requested.
    #[cfg(feature = "prism")]
    registry.register(std::sync::Arc::new(prism_merge::PrismProvider::new())).ok()?;
    let requested =
        tree_haver::requested_backend_id().filter(|id| RUBY_BACKENDS.contains(&id.as_str()));
    // Selection probes every candidate. With Prism built in, the fallback may
    // only answer from a grammar already on this machine, unless it was asked
    // for by name: ranking it must not download a grammar nobody will use.
    let fallback = if cfg!(feature = "prism") && requested.as_deref() != Some(FALLBACK_RUBY_BACKEND)
    {
        LanguagePackProvider::new_cached_only
    } else {
        LanguagePackProvider::new
    };
    registry
        .register(std::sync::Arc::new(fallback(FALLBACK_RUBY_BACKEND.into(), "ruby".into()).ok()?))
        .ok()?;
    let service = TreeHaverParseService::with_profile_preferences(
        [("ruby".to_string(), RUBY_BACKENDS.iter().map(|id| id.to_string()).collect())].into(),
    )
    .ok()?;
    let request = ParserSelectionRequest {
        language: "ruby".into(),
        dialect: None,
        selection: ParserSelection {
            backend_id: requested,
            preference: vec![],
            required_capabilities: vec![],
        },
        options: ParseOptions {
            comments: false,
            tokens: false,
            diagnostics: true,
            native_extensions: false,
        },
    };
    let context = ExecutionContext {
        cancelled: Default::default(),
        deadline: None,
        max_batch_items: 1,
        max_input_bytes: u64::MAX,
        max_nodes: usize::MAX,
        max_diagnostics: usize::MAX,
    };
    service.selection_report(&request, &registry.snapshot().ok()?, &context).ok()?.selected_backend
}

fn ruby_facts(backend: &str, source: &str, file: &str) -> FileFacts {
    #[cfg(feature = "prism")]
    if backend == prism_merge::BACKEND_ID {
        return prism_merge::impact::extract_symbol_facts(source, file);
    }
    let _ = backend;
    ruby_merge::impact::extract_symbol_facts(source, file)
}

fn collect_facts(
    root: &Path,
    lang: Option<&str>,
    ruby_backend: &str,
) -> Result<Vec<FileFacts>, String> {
    let mut files = Vec::new();
    collect_files(root, true, &mut files)?;
    files.sort();

    let mut out = Vec::new();
    for path in files {
        // An explicitly named file is analyzed in the requested language whatever it is called.
        let detected = detect_language(&path).or(lang.filter(|_| root.is_file()));
        let Some(detected) = detected else { continue };
        let family = if detected == "tsx" { "typescript" } else { detected };
        if lang.is_some_and(|wanted| wanted != family) {
            continue;
        }
        let bytes = fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?;
        let source = String::from_utf8_lossy(&bytes);
        let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().to_string();
        let display_name = if relative.is_empty() {
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            relative
        };

        out.push(match detected {
            "ruby" => ruby_facts(ruby_backend, &source, &display_name),
            "rust" => rust_merge::impact::extract_symbol_facts(&source, &display_name),
            "tsx" => typescript_merge::impact::extract_symbol_facts(&source, &display_name, true),
            _ => typescript_merge::impact::extract_symbol_facts(&source, &display_name, false),
        });
    }
    Ok(out)
}

/// Skipped at any depth.
const IGNORED_DIRS: &[&str] = &[".git", "node_modules"];
/// Skipped only directly under a scanned root, where they hold build output or
/// third-party code rather than the project's own sources.
const IGNORED_ROOT_DIRS: &[&str] = &["target", "vendor", "tmp"];

fn collect_files(path: &Path, root: bool, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if !path.is_dir() {
        return Err(format!("path does not exist: {}", path.display()));
    }
    let entries = fs::read_dir(path).map_err(|err| format!("{}: {err}", path.display()))?;
    for entry in entries {
        let child = entry.map_err(|err| err.to_string())?.path();
        if child.is_symlink() {
            continue;
        }
        if child.is_dir() {
            let name = child.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if IGNORED_DIRS.contains(&name) || (root && IGNORED_ROOT_DIRS.contains(&name)) {
                continue;
            }
            collect_files(&child, false, out)?;
        } else if child.is_file() {
            out.push(child);
        }
    }
    Ok(())
}

fn detect_language(path: &Path) -> Option<&'static str> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rb" | "rake" | "gemspec" | "ru") => Some("ruby"),
        Some("rs") => Some("rust"),
        Some("ts" | "mts" | "cts" | "js" | "mjs" | "cjs") => Some("typescript"),
        Some("tsx" | "jsx") => Some("tsx"),
        _ => match path.file_name().and_then(|n| n.to_str()) {
            Some("Rakefile" | "Gemfile") => Some("ruby"),
            _ => None,
        },
    }
}

/// Call sites listed under one finding before the rest are counted.
const SITES_SHOWN: usize = 5;

fn headline(report: &ImpactReport) -> String {
    let unchecked =
        report.findings.iter().filter(|finding| finding.level == Level::Unchecked).count();
    let found = match report.verdict {
        Verdict::Breaking => "🛑 BREAKS",
        Verdict::Behavioral => "⚠️ BEHAVIOR CHANGED",
        Verdict::Safe => "✅ NO CHANGES FOUND",
        Verdict::Unknown => return "❓ COULD NOT COMPARE".into(),
    };
    if unchecked == 0 { found.into() } else { format!("{found}, ❓ {unchecked} not checked") }
}

fn print_text_report(report: &ImpactReport, stdout: &mut dyn Write) {
    let _ = writeln!(stdout, "Verdict: {}", report.verdict.as_str());
    let _ = writeln!(stdout, "{}", report.summary);
    let _ = writeln!(stdout, "{}", headline(report));
    let sections = [
        (Level::Breaks, "🛑 BREAKS"),
        (Level::Changed, "⚠️ BEHAVIOR CHANGED"),
        (Level::Unchecked, "❓ COULD NOT CHECK"),
        (Level::RuledOut, "✅ RULED OUT"),
    ];
    for (level, title) in sections {
        let found: Vec<_> =
            report.findings.iter().filter(|finding| finding.level == level).collect();
        let _ = writeln!(stdout, "\n{title} ({})", found.len());
        for finding in found {
            let _ = writeln!(stdout, "  - {}", finding.message);
            for site in finding.sites.iter().take(SITES_SHOWN) {
                let _ = writeln!(stdout, "      {}:{}", site.file, site.line);
            }
            if finding.sites.len() > SITES_SHOWN {
                let _ = writeln!(stdout, "      and {} more", finding.sites.len() - SITES_SHOWN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A scratch directory holding `before/`, `after/` and `consumer/` trees.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(files: &[(&str, &str)]) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "smorg-impact-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            for (path, content) in files {
                let path = root.join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            Self(root)
        }

        /// Run `--api` on the two versions.
        fn run_api(&self, extra: &[&str]) -> (i32, String, String) {
            let mut args: Vec<String> = vec!["--api".to_string()];
            for role in ["before", "after"] {
                args.push(format!("--{role}"));
                args.push(self.0.join(role).to_string_lossy().to_string());
            }
            args.extend(extra.iter().map(|arg| arg.to_string()));
            let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
            let status = run_impact(&args, &mut stdout, &mut stderr);
            (status, String::from_utf8(stdout).unwrap(), String::from_utf8(stderr).unwrap())
        }

        /// Run the command and return its exit status, stdout and stderr.
        fn run(&self, extra: &[&str]) -> (i32, String, String) {
            let mut args: Vec<String> = ["before", "after", "consumer"]
                .iter()
                .flat_map(|role| {
                    [format!("--{role}"), self.0.join(role).to_string_lossy().to_string()]
                })
                .collect();
            args.extend(extra.iter().map(|arg| arg.to_string()));
            let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
            let status = run_impact(&args, &mut stdout, &mut stderr);
            (status, String::from_utf8(stdout).unwrap(), String::from_utf8(stderr).unwrap())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn analyze(language: &str, before: &str, after: &str, consumer: &str) -> ImpactReport {
        let facts = |source: &str, file: &str| match language {
            "rust" => [rust_merge::impact::extract_symbol_facts(source, file)],
            "ruby" => [ruby_facts(&ruby_backend(), source, file)],
            _ => [typescript_merge::impact::extract_symbol_facts(source, file, language == "tsx")],
        };
        // The names matter: a consumer `require "dep"` loads `dep.rb`.
        analyze_impact(
            &facts(before, "dep.rb"),
            &facts(after, "dep.rb"),
            &facts(consumer, "consumer.rb"),
        )
    }

    #[cfg(feature = "prism")]
    fn kinds(report: &ImpactReport) -> Vec<&'static str> {
        let mut kinds: Vec<_> =
            report.affected_calls.iter().map(|hit| hit.change.kind.as_str()).collect();
        kinds.sort_unstable();
        kinds
    }

    /// What a run that reads Ruby prints to stderr.
    fn ruby_note() -> String {
        if cfg!(feature = "prism") { String::new() } else { format!("{FALLBACK_RUBY_NOTE}\n") }
    }

    #[test]
    #[cfg(feature = "prism")]
    fn prism_is_the_preferred_ruby_backend() {
        assert_eq!(ruby_backend(), "prism");
    }

    #[test]
    fn the_tree_sitter_fallback_reads_ruby_when_selected() {
        let (backend, report) = tree_haver::with_backend(FALLBACK_RUBY_BACKEND, || {
            let report = analyze(
                "ruby",
                "class Dep\n  def run(a)\n  end\nend\n",
                "class Dep\n  def run(a, b)\n  end\nend\n",
                "require \"dep\"\nDep.new.run(1)\n",
            );
            (ruby_backend(), report)
        })
        .unwrap();
        assert_eq!(backend, FALLBACK_RUBY_BACKEND);
        assert_eq!(report.verdict.as_str(), "BREAKING");
    }

    #[test]
    #[cfg(feature = "prism")]
    fn ruby_api_contract() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures/conformance/impact-v1/api_cases.json");
        let source = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "checkout structuredmerge-fixtures beside this repository: {}: {e}",
                path.display()
            )
        });
        let cases: Vec<serde_json::Value> = serde_json::from_str(&source).unwrap();
        let mut failures = vec![];
        for case in &cases {
            let text = |key: &str| case[key].as_str().unwrap();
            let scratch =
                Scratch::new(&[("before/dep.rb", text("before")), ("after/dep.rb", text("after"))]);
            let mut extra = vec!["--json"];
            for name in case["internal"].as_array().into_iter().flatten() {
                extra.extend(["--internal", name.as_str().unwrap()]);
            }
            let (status, stdout, stderr) = scratch.run_api(&extra);
            let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_default();
            let found: Vec<serde_json::Value> = report["facts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|fact| serde_json::json!([fact["kind"], fact["symbol"]]))
                .collect();
            if status != 0
                || report["mode"] != "api"
                || serde_json::Value::Array(found.clone()) != case["expected"]
            {
                failures.push(format!("{}: {status} {found:?} {stderr}", text("label")));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        assert!(cases.len() > 30);
    }

    #[test]
    #[cfg(feature = "prism")]
    fn api_reports_files_signatures_and_parse_errors() {
        let scratch = Scratch::new(&[
            ("before/lib/dep.rb", "class Dep\nend\n"),
            ("before/lib/dep/old.rb", "class Dep\n  OLD = 1\nend\n"),
            ("after/lib/dep.rb", "class Dep\nend\n"),
            ("after/lib/dep/new.rb", "class Dep\n  NEW = 1\nend\n"),
        ]);
        let (status, stdout, _) = scratch.run_api(&[]);
        assert_eq!(status, 0);
        assert!(
            stdout.starts_with(
                "4 public API change(s): 1 added, 1 file_added, 1 file_removed, 1 removed.\n"
            ),
            "{stdout}"
        );
        assert!(stdout.contains("  file_added                 lib/dep/new.rb (lib/dep/new.rb)\n"));
        assert!(stdout.contains("  file_removed               lib/dep/old.rb (lib/dep/old.rb)\n"));
        assert!(stdout.contains("  removed                    Dep::OLD (lib/dep/old.rb:2)"));

        let scratch = Scratch::new(&[
            ("before/dep.rb", "class Dep\n  def size(a)\n    a\n  end\nend\n"),
            ("after/dep.rb", "class Dep\n  def size(a, b)\n    [a, b]\n  end\nend\n"),
        ]);
        let (_, stdout, _) = scratch.run_api(&[]);
        assert_eq!(
            stdout,
            "1 public API change(s): 1 signature_narrowed.\n  signature_narrowed         Dep#size (dep.rb:2)  (_) -> (_, _)\n"
        );

        let scratch =
            Scratch::new(&[("before/dep.rb", "class Dep\n"), ("after/dep.rb", "class Dep\nend\n")]);
        let (status, stdout, _) = scratch.run_api(&["--json"]);
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(status, 3);
        assert!(report["facts"].as_array().unwrap().is_empty());
        assert!(!report["parse_errors"].as_array().unwrap().is_empty());
        assert!(report["summary"].as_str().unwrap().starts_with("Not analyzed: "));
    }

    #[test]
    fn api_rejects_options_that_do_not_go_with_it() {
        let scratch =
            Scratch::new(&[("before/a.rb", "1"), ("after/a.rb", "1"), ("consumer/a.rb", "1")]);
        let consumer = scratch.0.join("consumer").to_string_lossy().to_string();
        let (status, _, stderr) = scratch.run_api(&["--consumer", &consumer]);
        assert_eq!(status, 4);
        assert!(stderr.contains("--api takes no --consumer"), "{stderr}");
        let (status, _, stderr) = scratch.run(&["--internal", "Dep"]);
        assert_eq!(status, 4);
        assert!(stderr.contains("--internal requires --api"), "{stderr}");
    }

    // The contract is Prism's. The fallback is best-effort and not held to it.
    #[test]
    #[cfg(feature = "prism")]
    fn ruby_impact_contract() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures/conformance/impact-v1/ruby_cases.json");
        let source = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "checkout structuredmerge-fixtures beside this repository: {}: {e}",
                path.display()
            )
        });
        let cases: Vec<serde_json::Value> = serde_json::from_str(&source).unwrap();
        let mut failures = vec![];
        for case in &cases {
            let text = |key: &str| case[key].as_str().unwrap();
            let report = analyze("ruby", text("before"), text("after"), text("consumer"));
            let expected_kinds: Option<Vec<&str>> = case["expected_kinds"]
                .as_array()
                .map(|kinds| kinds.iter().filter_map(|kind| kind.as_str()).collect());
            let expected_unchecked: Option<Vec<&str>> = case["expected_unchecked"]
                .as_array()
                .map(|checks| checks.iter().filter_map(|check| check.as_str()).collect());
            let mut unchecked_checks: Vec<&str> = report
                .findings
                .iter()
                .filter(|finding| finding.level == Level::Unchecked)
                .map(|finding| finding.check.as_str())
                .collect();
            unchecked_checks.sort_unstable();
            let coverage =
                if report.uncertainties.is_empty() { "complete_within_model" } else { "partial" };
            // The contract is the strict verdict: UNKNOWN whenever anything could not be checked.
            let unchecked = report.findings.iter().any(|finding| finding.level == Level::Unchecked);
            let relaxed_agrees = if report.verdict == report.strict_verdict {
                !unchecked || matches!(report.verdict, Verdict::Breaking | Verdict::Unknown)
            } else {
                let changed = report.findings.iter().any(|finding| finding.level == Level::Changed);
                let expected = if changed { Verdict::Behavioral } else { Verdict::Safe };
                unchecked && report.verdict == expected
            };
            // Load-time code the consumer runs is a change in behaviour, not something unchecked.
            let mut loads: Vec<&str> = report
                .findings
                .iter()
                .filter(|finding| finding.level == Level::Changed && finding.sites.is_empty())
                .map(|finding| finding.check.as_str())
                .collect();
            loads.sort_unstable();
            let expected_loads: Vec<&str> = case["expected_load_time"]
                .as_array()
                .map(|checks| checks.iter().filter_map(|check| check.as_str()).collect())
                .unwrap_or_default();
            if case["expected"] != report.strict_verdict.as_str()
                || !relaxed_agrees
                || loads != expected_loads
                || !report.findings.is_sorted_by_key(|finding| finding.level)
                || case["expected_count"]
                    .as_u64()
                    .is_some_and(|n| n as usize != report.affected_calls.len())
                || expected_kinds.is_some_and(|expected| expected != kinds(&report))
                || expected_unchecked.is_some_and(|expected| expected != unchecked_checks)
                || report.coverage != coverage
            {
                failures.push(format!(
                    "{}: got {} {:?}, uncertainties {:?}",
                    case["label"],
                    report.strict_verdict.as_str(),
                    kinds(&report),
                    report.uncertainties
                ));
            }
        }
        assert!(failures.is_empty(), "{} of {} failed: {failures:#?}", failures.len(), cases.len());
    }

    /// What the load-time checks found: the strict verdict, then
    /// `level:check` for each finding that is not just "nothing of the kind".
    fn load_findings(
        before: &[(&str, &str)],
        after: &[(&str, &str)],
        consumer: &str,
    ) -> Vec<String> {
        let mut files: Vec<(String, &str)> = Vec::new();
        files.extend(before.iter().map(|(name, source)| (format!("before/{name}"), *source)));
        files.extend(after.iter().map(|(name, source)| (format!("after/{name}"), *source)));
        files.push(("consumer/app.rb".to_string(), consumer));
        let files: Vec<(&str, &str)> =
            files.iter().map(|(name, source)| (name.as_str(), *source)).collect();
        let scratch = Scratch::new(&files);
        let (_status, stdout, stderr) = scratch.run(&["--json"]);
        assert_eq!(stderr, ruby_note());
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let mut found = vec![report["strict_verdict"].as_str().unwrap().to_string()];
        for finding in report["findings"].as_array().unwrap() {
            let check = finding["check"].as_str().unwrap();
            let named = check.starts_with("load_time") || check.starts_with("requires_changed");
            if named && !finding["message"].as_str().unwrap().starts_with("No ") {
                found.push(format!("{}:{check}", finding["level"].as_str().unwrap()));
            }
        }
        found
    }

    #[cfg(feature = "prism")]
    fn extra(n: u8) -> String {
        format!("$dep_extra = {n}\nmodule Dep\n  module Extra\n  end\nend\n")
    }

    #[cfg(feature = "prism")]
    fn untouched_report(consumer: &str) -> serde_json::Value {
        let dep = |n: u8| {
            let needs = if n > 1 { "require \"set\"\n" } else { "" };
            format!(
                "{needs}$dep_loaded = {n}\nmodule Dep\n  class Widget\n    def size = {n}\n  end\nend\n"
            )
        };
        let uses = "def measure(thing)\n  thing.size\nend\nmeasure([]).send(name)\n";
        let consumer = format!("{consumer}{uses}");
        let scratch = Scratch::new(&[
            ("before/dep.rb", &dep(1)),
            ("after/dep.rb", &dep(2)),
            ("consumer/app.rb", &consumer),
        ]);
        let (_status, stdout, stderr) = scratch.run(&["--json"]);
        assert_eq!(stderr, ruby_note());
        serde_json::from_str(&stdout).unwrap()
    }

    // The fallback parser does not read computed loads or globals.
    #[cfg(feature = "prism")]
    #[test]
    fn a_dependency_the_consumer_neither_requires_nor_names_is_ruled_out() {
        let report = untouched_report("");
        assert_eq!(report["strict_verdict"], "SAFE");
        let mut ruled: Vec<(&str, &str)> = report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| {
                finding["message"]
                    .as_str()
                    .unwrap()
                    .ends_with("; the consumer neither requires nor names this dependency")
            })
            .map(|finding| (finding["level"].as_str().unwrap(), finding["check"].as_str().unwrap()))
            .collect();
        ruled.sort_unstable();
        assert_eq!(
            ruled,
            [
                ("ruled_out", "dynamic_dispatch"),
                ("ruled_out", "load_time_unreached"),
                ("ruled_out", "requires_changed"),
                ("ruled_out", "unresolved_receiver")
            ]
        );
    }

    #[cfg(feature = "prism")]
    #[test]
    fn a_consumer_that_may_load_or_name_the_dependency_keeps_the_doubt() {
        for contact in ["Bundler.require\n", "require name\n", "Dep::Widget\n", "$dep_loaded\n"] {
            assert_eq!(untouched_report(contact)["strict_verdict"], "UNKNOWN", "{contact}");
        }
    }

    #[test]
    fn a_required_file_loads_the_files_it_requires() {
        let inner = |n: u8| {
            format!("module Dep\n  class Inner\n    LIST = []\n    LIST << {n}\n  end\nend\n")
        };
        let (was, now) = (inner(1), inner(2));
        let dep = |inner: &'static str| -> [(&str, &str); 2] {
            [("dep.rb", "require \"dep/outer\"\n"), ("dep/outer.rb", inner)]
        };
        let outer = dep("require_relative \"inner\"\n");
        let found = load_findings(
            &[outer[0], outer[1], ("dep/inner.rb", &was)],
            &[outer[0], outer[1], ("dep/inner.rb", &now)],
            "require \"dep\"\n",
        );
        assert_eq!(found, ["BEHAVIORAL", "changed:load_time_required"]);
    }

    // The fallback parser does not read `autoload` or computed loads.
    #[cfg(feature = "prism")]
    #[test]
    fn load_time_code_in_an_unloaded_file_is_ruled_out_when_every_load_can_be_read() {
        let root = "module Dep\n  def self.hi = 1\nend\n";
        let found = |consumer: &str| {
            load_findings(
                &[("dep.rb", root), ("dep/extra.rb", &extra(1))],
                &[("dep.rb", root), ("dep/extra.rb", &extra(2))],
                consumer,
            )
        };
        assert_eq!(found("require \"dep\"\nDep.hi\n"), ["SAFE", "ruled_out:load_time_unreached"]);
        // Naming what only the unloaded file declares means it was loaded somehow.
        assert_eq!(
            found("require \"dep\"\nDep::Extra\n"),
            ["BEHAVIORAL", "changed:load_time_reached"]
        );
        // With no require to go by, declaring the namespace is all there is.
        assert_eq!(found("Dep.hi\n"), ["BEHAVIORAL", "changed:load_time_reached"]);
        // Bundler requires gems by a name the model does not know.
        assert_eq!(
            found("Bundler.require\nrequire \"dep\"\nDep.hi\n"),
            ["UNKNOWN", "unchecked:load_time_unreached"]
        );
    }

    // The fallback parser does not read `autoload` or computed loads.
    #[cfg(feature = "prism")]
    #[test]
    fn load_time_code_is_not_ruled_out_when_a_loaded_file_loads_by_a_computed_path() {
        let root = "Dir[\"#{__dir__}/dep/*.rb\"].each { |file| require file }\nmodule Dep\n  def self.hi = 1\nend\n";
        let scratch = Scratch::new(&[
            ("before/dep.rb", root),
            ("before/dep/extra.rb", &extra(1)),
            ("after/dep.rb", root),
            ("after/dep/extra.rb", &extra(2)),
            ("consumer/app.rb", "require \"dep\"\nDep.hi\n"),
        ]);
        let (_status, stdout, _stderr) = scratch.run(&["--json"]);
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(report["strict_verdict"], "UNKNOWN");
        assert_eq!(
            report["uncertainties"],
            serde_json::json!([
                "load-time code changed in 1 scope(s) the consumer does not reach: <main> (dep/extra.rb) (may be loaded by a computed path: require at dep.rb:1)"
            ])
        );
    }

    // The fallback parser does not read `autoload` or computed loads.
    #[cfg(feature = "prism")]
    #[test]
    fn an_autoload_is_followed_to_its_file_when_the_constant_is_used() {
        let root = |body: &str| {
            format!(
                "module Dep\n  autoload :Extra, \"dep/extra\"\n  def self.hi = 1\n  def self.other = {body}\nend\n"
            )
        };
        let found = |body: &str, consumer: &str| {
            load_findings(
                &[("dep.rb", &root(body)), ("dep/extra.rb", &extra(1))],
                &[("dep.rb", &root(body)), ("dep/extra.rb", &extra(2))],
                consumer,
            )
        };
        assert_eq!(
            found("1", "require \"dep\"\nDep.hi\n"),
            ["SAFE", "ruled_out:load_time_unreached"]
        );
        assert_eq!(
            found("1", "require \"dep\"\nDep::Extra\n"),
            ["BEHAVIORAL", "changed:load_time_reached"]
        );
        // A loaded file that writes the constant's name may load it.
        assert_eq!(
            found("Extra", "require \"dep\"\nDep.hi\n"),
            ["BEHAVIORAL", "changed:load_time_reached"]
        );
        // A constant looked up by a computed name may be any autoloaded one.
        assert_eq!(
            found("const_get(name)", "require \"dep\"\nDep.hi\n"),
            ["UNKNOWN", "unchecked:load_time_unreached"]
        );
    }

    // The fallback parser does not read `autoload` or computed loads.
    #[cfg(feature = "prism")]
    #[test]
    fn a_changed_outside_require_follows_the_file_that_makes_it() {
        let root = "module Dep\n  def self.hi = 1\nend\n";
        let needs =
            |lib: &str| format!("require \"{lib}\"\nmodule Dep\n  module Extra\n  end\nend\n");
        let found = |consumer: &str| {
            load_findings(
                &[("dep.rb", root), ("dep/extra.rb", &needs("set"))],
                &[("dep.rb", root), ("dep/extra.rb", &needs("json"))],
                consumer,
            )
        };
        assert_eq!(found("require \"dep\"\nDep.hi\n"), ["SAFE", "ruled_out:requires_changed"]);
        assert_eq!(found("require \"dep/extra\"\n"), ["BEHAVIORAL", "changed:requires_changed"]);
    }

    #[test]
    fn json_report_has_the_shared_shape() {
        let scratch = Scratch::new(&[
            ("before/dep.rb", "class A; def self.f(a, b = 1, *r, k:, o: 2, **z); 1; end; end"),
            ("after/dep.rb", "class A; def self.f(a, b = 1, *r, k:, o: 2, **z); 2; end; end"),
            ("consumer/app.rb", "A.f(1, k: 2)\n"),
        ]);
        let (status, stdout, stderr) = scratch.run(&["--json"]);
        assert_eq!((status, stderr.as_str()), (1, ruby_note().as_str()));
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let hit = &report["affected_calls"][0];
        assert_eq!(report["verdict"], "BEHAVIORAL");
        assert_eq!(report["coverage"], "complete_within_model");
        assert_eq!(hit["matched_by"], "direct");
        assert_eq!(
            hit["call"],
            serde_json::json!({
                "name": "f", "qualifier": "A", "file": "app.rb", "line": 1, "offset": 0,
                "target": "A.f", "arguments": {"positional": 1, "keywords": ["k"]}
            })
        );
        assert_eq!(
            hit["change"],
            serde_json::json!({
                "symbol_id": "A.f", "name": "f", "kind": "body_changed", "file": "dep.rb",
                "before_signature": "(_, _=?, *, k:, o:?, **)",
                "after_signature": "(_, _=?, *, k:, o:?, **)", "via": null,
                "replaces": null
            })
        );
        // The top-level keys are emitted in the order `smorg-rb` uses.
        let order = [
            "verdict",
            "strict_verdict",
            "summary",
            "coverage",
            "findings",
            "uncertainties",
            "changed_symbols",
            "affected_calls",
            "dynamic_escapes",
            "parse_errors",
        ];
        let positions: Vec<usize> = order
            .iter()
            .map(|key| stdout.find(&format!("\n  \"{key}\":")).unwrap_or_else(|| panic!("{key}")))
            .collect();
        assert!(positions.is_sorted(), "{stdout}");
        assert_eq!(report.as_object().unwrap().len(), order.len());
    }

    #[test]
    fn text_report_names_change_kinds_in_snake_case() {
        let scratch = Scratch::new(&[
            ("before/dep.rb", "class A; def self.f; 1; end; end"),
            ("after/dep.rb", "class A; def self.f; 2; end; end"),
            ("consumer/app.rb", "A.f\n"),
        ]);
        let (status, stdout, _) = scratch.run(&[]);
        assert_eq!(status, 1);
        assert!(
            stdout.contains("⚠️ BEHAVIOR CHANGED (1)\n  - A.f: body_changed\n      app.rb:1\n"),
            "{stdout}"
        );
    }

    #[test]
    fn scans_nested_vendor_and_non_rb_ruby_files_but_not_a_root_vendor() {
        let scratch = Scratch::new(&[
            ("before/lib/dep/vendor/x.rb", "class A; def self.f; 1; end; end"),
            ("before/vendor/y.rb", "class B; def self.g; 1; end; end"),
            ("after/lib/dep/vendor/x.rb", "class A; def self.f; 2; end; end"),
            ("after/vendor/y.rb", "class B; end"),
            ("consumer/Rakefile", "A.f\n"),
            ("consumer/tasks/x.rake", "B.g\n"),
        ]);
        let (status, stdout, _) = scratch.run(&["--json"]);
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(status, 1);
        assert_eq!(report["affected_calls"].as_array().unwrap().len(), 1);
        assert_eq!(report["affected_calls"][0]["call"]["file"], "Rakefile");
    }

    #[test]
    fn selects_one_language_from_a_mixed_tree() {
        let files = [
            ("before/dep.rb", "class A; def self.f; 1; end; end"),
            ("before/dep.ts", "export function f(): number { return 1; }"),
            ("after/dep.rb", "class A; def self.f; 1; end; end"),
            ("after/dep.ts", "export function f(): number { return 2; }"),
            ("consumer/app.rb", "A.f\n"),
            ("consumer/app.ts", "f();\n"),
        ];
        assert_eq!(Scratch::new(&files).run(&["--lang", "ruby"]).0, 0);
        assert_eq!(Scratch::new(&files).run(&["--lang", "ts"]).0, 1);
        let (status, stdout, _) = Scratch::new(&files).run(&[]);
        assert_eq!(status, 3);
        assert!(stdout.contains("mixed languages"), "{stdout}");
    }

    #[test]
    fn usage_and_input_errors_exit_4() {
        let scratch = Scratch::new(&[("before/a.rb", "1"), ("after/a.rb", "1")]);
        let (status, _, stderr) = scratch.run(&[]);
        assert_eq!(status, 4);
        assert!(stderr.contains("failed reading --consumer"), "{stderr}");
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        assert_eq!(run_impact(&["--bogus".into()], &mut stdout, &mut stderr), 4);
        assert_eq!(run_impact(&["--help".into()], &mut stdout, &mut stderr), 0);
        assert!(String::from_utf8(stdout).unwrap().starts_with("Usage: smorg impact"));
    }

    #[cfg(feature = "prism")]
    #[test]
    fn one_hidden_reach_is_one_note_however_many_calls_lead_to_it() {
        let report = analyze(
            "ruby",
            "module Dep\n  def self.run(name) = send(name)\n  def self.a = 1\n  def self.one = run(:a)\n  def self.two = run(:a)\n  def self.three = run(:a)\n  def self.four = run(:a)\nend\n",
            "module Dep\n  def self.run(name) = send(name)\n  def self.a = 2\n  def self.one = run(:a)\n  def self.two = run(:a)\n  def self.three = run(:a)\n  def self.four = run(:a)\nend\n",
            "Dep.one\nDep.two\nDep.three\nDep.four\n",
        );
        assert_eq!(
            report.uncertainties,
            [
                "dynamic dispatch (send) at dep.rb:2 may reach changed code: called through Dep.one, Dep.two, Dep.three and 1 more"
            ]
        );
    }

    #[test]
    fn unchanged_dependency_is_safe() {
        let dep = "module Dep\n  def self.foo(m) = send(m)\nend\n";
        let report = analyze("ruby", dep, dep, "Dep.foo(:x)\n");
        assert_eq!(report.verdict, Verdict::Safe);
        assert!(report.uncertainties.is_empty());
    }

    #[test]
    fn modifiers_and_binding_positions() {
        assert_eq!(
            analyze(
                "rust",
                "pub fn f<T>(x:T) {}",
                "pub fn f<T>(x:T) where T: Copy {}",
                "fn main(){dep::f(String::new());}"
            )
            .verdict,
            Verdict::Breaking
        );
        for modifier in ["pub(crate) fn", "pub async fn", "pub unsafe fn", "fn"] {
            let after = format!("{modifier} f()->i32{{1}}");
            assert_eq!(
                analyze("rust", "pub fn f()->i32{1}", &after, "fn main(){let x:i32=dep::f();}")
                    .verdict,
                Verdict::Breaking,
                "{modifier}"
            );
        }
        for modifier in ["static", "async", "private"] {
            let after = format!("export class A {{{modifier} f(){{return 1}}}}");
            assert_eq!(
                analyze(
                    "typescript",
                    "export class A {f(){return 1}}",
                    &after,
                    "const x:number=new A().f();"
                )
                .verdict,
                Verdict::Breaking,
                "{modifier}"
            );
        }
        assert_eq!(
            analyze(
                "rust",
                "pub fn f(x:i32,y:i32)->i32{x}",
                "pub fn f(y:i32,x:i32)->i32{x}",
                "fn main(){f(1,2);}"
            )
            .verdict,
            Verdict::Behavioral
        );
        assert_eq!(
            analyze(
                "typescript",
                "export function f(x:number,y:number){return x}",
                "export function f(y:number,x:number){return x}",
                "f(1,2);"
            )
            .verdict,
            Verdict::Behavioral
        );
    }

    #[test]
    fn defaults_accessors_generators_and_trait_impls() {
        let ts = |before: &str, after: &str, consumer: &str| {
            analyze("typescript", before, after, consumer).verdict
        };
        assert_eq!(
            ts(
                "export function f(x = 1) { return x; }",
                "export function f(x = 2) { return x; }",
                "f();"
            ),
            Verdict::Behavioral
        );
        assert_eq!(
            ts("export const f = (x = 1) => x;", "export const f = (x = 2) => x;", "f();"),
            Verdict::Behavioral
        );
        assert_eq!(
            ts("export function f() { return 1; }", "export function* f() { return 1; }", "f();"),
            Verdict::Breaking
        );
        let base = "export function f(x:number){return x}";
        let extended = "export function f(x:number,y?:number){return x}";
        assert_eq!(ts(base, extended, "f(1);"), Verdict::Safe);
        assert_eq!(ts(extended, base, "f(1,2);"), Verdict::Breaking);
        assert_eq!(
            ts(base, "export function f(x:number,y=sideEffect()){return x}", "f(1);"),
            Verdict::Behavioral
        );
        for member in ["get f() { return 1; }", "*f() { return 1; }"] {
            let after = format!("export class A {{ {member} }}");
            assert_eq!(
                ts("export class A { f() { return 1; } }", &after, "new A().f();"),
                Verdict::Breaking,
                "{member}"
            );
        }
        // An override added in `impl Trait for T` is as visible as the trait.
        let dep = |body: &str| {
            format!(
                "pub trait T {{ fn d(&self) -> u8 {{ 1 }} }} pub struct A; impl T for A {{{body}}} \
                 impl A {{ pub fn new() -> Self {{ A }} }}"
            )
        };
        let report = analyze(
            "rust",
            &dep(""),
            &dep(" fn d(&self) -> u8 { 2 } "),
            "fn main() { let a = A::new(); a.d(); }",
        );
        assert_eq!(report.verdict, Verdict::Behavioral);
        assert_eq!(report.affected_calls[0].matched_by, "dispatch");
    }

    #[test]
    fn rust_cases() {
        let greet =
            |params: &str, body: &str| format!("pub fn greet({params}) -> String {{ {body} }}");
        let old = greet("name: &str", "name.to_string()");
        // (label, before, after, consumer, verdict)
        let cases = [
            ("signature", old.clone(), greet("name: &str, loud: bool", "name.to_string()"),
                "fn main() { greet(\"hi\"); }", Verdict::Breaking),
            ("parameter rename", old.clone(), greet("n: &str", "n.to_string()"),
                "fn main() { greet(\"hi\"); }", Verdict::Behavioral),
            ("module-qualified call", old.clone(), greet("name: &str", "name.to_uppercase()"),
                "fn main() { dep::greet(\"hi\"); }", Verdict::Behavioral),
            ("call inside a macro", old.clone(), greet("name: &str", "name.to_uppercase()"),
                "fn main() { assert_eq!(dep::greet(\"hi\"), \"HI\"); }", Verdict::Behavioral),
            ("consumer's own function", old.clone(), greet("name: &str", "name.to_uppercase()"),
                "fn greet() {} fn main() { greet(); }", Verdict::Safe),
            ("unknown receiver", "pub struct W; impl W { pub fn go(&self) -> u8 { 1 } }".into(),
                "pub struct W; impl W { pub fn go(&self) -> u8 { 2 } }".into(),
                "fn main() { thing.go(); }", Verdict::Unknown),
            ("typed local", "pub struct W; impl W { pub fn new() -> Self { W } pub fn go(&self) -> u8 { 1 } }".into(),
                "pub struct W; impl W { pub fn new() -> Self { W } pub fn go(&self) -> u8 { 2 } }".into(),
                "fn main() { let w = W::new(); w.go(); }", Verdict::Behavioral),
            ("struct field", "pub struct P { pub a: u8 }".into(), "pub struct P { pub a: u16 }".into(),
                "fn f(p: P) {}", Verdict::Behavioral),
            ("type removed", "pub struct P;".into(), "pub struct Q;".into(),
                "fn f(p: P) {}", Verdict::Breaking),
            ("two trait impls", "pub struct A; impl Display for A { fn fmt(&self) {} } impl Debug for A { fn fmt(&self) {} } pub fn f() -> u8 { 1 }".into(),
                "pub struct A; impl Display for A { fn fmt(&self) {} } impl Debug for A { fn fmt(&self) {} } pub fn f() -> u8 { 2 }".into(),
                "fn main() { f(); }", Verdict::Behavioral),
            ("trait default method", "pub trait T { fn d(&self) -> u8 { 1 } } pub struct A; impl T for A {} impl A { pub fn new() -> Self { A } }".into(),
                "pub trait T { fn d(&self) -> u8 { 2 } } pub struct A; impl T for A {} impl A { pub fn new() -> Self { A } }".into(),
                "fn main() { let a = A::new(); a.d(); }", Verdict::Behavioral),
            (
                "trailing semicolon",
                "pub fn f() -> u8 { g() }".into(),
                "pub fn f() -> u8 { g(); 0 }".into(),
                "fn main() { f(); }",
                Verdict::Behavioral,
            ),
            (
                "comments and layout only",
                "pub fn f() -> u8 { g() }".into(),
                "pub fn f() -> u8 {\n    // why\n    g()\n}".into(),
                "fn main() { f(); }",
                Verdict::Safe,
            ),
            ("transitive helper", "pub fn f() -> u8 { helper() } fn helper() -> u8 { 1 }".into(),
                "pub fn f() -> u8 { helper() } fn helper() -> u8 { 2 }".into(),
                "fn main() { f(); }", Verdict::Behavioral),
        ];
        let failures: Vec<String> = cases
            .iter()
            .filter_map(|(label, before, after, consumer, expected)| {
                let report = analyze("rust", before, after, consumer);
                (report.strict_verdict != *expected).then(|| {
                    format!(
                        "{label}: got {} {:?}",
                        report.strict_verdict.as_str(),
                        report.uncertainties
                    )
                })
            })
            .collect();
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn typescript_cases() {
        let calc = |params: &str, body: &str| {
            format!("export function calc({params}): number {{ return {body}; }}")
        };
        let old = calc("x: number", "x + 1");
        let class = |body: &str| {
            format!(
                "export class A {{ constructor(x: number) {{}} get(): number {{ return {body}; }} }}"
            )
        };
        // (label, language, before, after, consumer, verdict)
        let cases = [
            ("body", "typescript", old.clone(), calc("x: number", "x + 2"), "const v = calc(5);".to_string(), Verdict::Behavioral),
            ("parameter rename", "typescript", old.clone(), calc("y: number", "y + 1"), "calc(5);".into(), Verdict::Behavioral),
            ("parameter type", "typescript", old.clone(), calc("x: string", "1"), "calc(5);".into(), Verdict::Breaking),
            ("consumer's own function", "typescript", old.clone(), calc("x: number", "x + 2"),
                "function calc() {} calc();".into(), Verdict::Safe),
            ("constructor signature", "typescript", class("1"),
                "export class A { constructor(x: number, y: number) {} get(): number { return 1; } }".into(),
                "const a = new A(1);".into(), Verdict::Breaking),
            ("method on a typed local", "typescript", class("1"), class("2"),
                "const a = new A(1); a.get();".into(), Verdict::Behavioral),
            ("inherited method", "typescript", class("1"), class("2"),
                "class B extends A {} const b = new B(1); b.get();".into(), Verdict::Behavioral),
            ("unknown receiver", "typescript", class("1"), class("2"), "thing.get();".into(), Verdict::Unknown),
            ("class removed", "typescript", class("1"), "export class Z {}".into(), "const a = new A(1);".into(), Verdict::Breaking),
            ("interface changed", "typescript", "export interface I { a: number }".into(),
                "export interface I { a: string }".into(), "let t: I;".into(), Verdict::Behavioral),
            ("interface removed", "typescript", "export interface I { a: number }".into(),
                "export interface J { a: number }".into(), "let t: I;".into(), Verdict::Breaking),
            ("jsx component", "tsx", "export function Foo() { return 1; }".into(),
                "export function Foo() { return 2; }".into(), "const el = <Foo />;".into(), Verdict::Behavioral),
            ("dynamic call", "typescript", old.clone(), calc("x: number", "x + 2"), "obj[k]();".into(), Verdict::Unknown),
        ];
        let failures: Vec<String> = cases
            .iter()
            .filter_map(|(label, language, before, after, consumer, expected)| {
                let report = analyze(language, before, after, consumer);
                (report.strict_verdict != *expected).then(|| {
                    format!(
                        "{label}: got {} {:?}",
                        report.strict_verdict.as_str(),
                        report.uncertainties
                    )
                })
            })
            .collect();
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
