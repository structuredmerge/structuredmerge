//! Thin CLI shell for `smorg impact`.
//!
//! All parsing, canonical AST fingerprinting, symbol extraction, diffing,
//! transitive callee propagation, and verdict classification live in the SM
//! toolkit (`tree-haver`, `ast-merge::impact`, `ruby-merge::impact`,
//! `rust-merge::impact`, `typescript-merge::impact`).

use ast_merge::impact::{FileFacts, ImpactReport, analyze_impact};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct ImpactOptions {
    pub before: PathBuf,
    pub after: PathBuf,
    pub consumer: PathBuf,
    pub format: String,
    pub lang: Option<String>,
}

pub fn run_impact(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i32 {
    let opts = match parse_args(args) {
        Ok(Some(opts)) => opts,
        Ok(None) => {
            let _ = writeln!(
                stdout,
                "Usage: smorg impact --before <path> --after <path> --consumer <path> [--format text|json] [--lang ruby|rust|typescript]"
            );
            return 0;
        }
        Err(msg) => {
            let _ = writeln!(stderr, "smorg impact: {msg}");
            return 4;
        }
    };

    let before_facts = match collect_facts(&opts.before, opts.lang.as_deref()) {
        Ok(f) => f,
        Err(err) => {
            let _ = writeln!(stderr, "smorg impact: failed reading --before: {err}");
            return 4;
        }
    };
    let after_facts = match collect_facts(&opts.after, opts.lang.as_deref()) {
        Ok(f) => f,
        Err(err) => {
            let _ = writeln!(stderr, "smorg impact: failed reading --after: {err}");
            return 4;
        }
    };
    let consumer_facts = match collect_facts(&opts.consumer, opts.lang.as_deref()) {
        Ok(f) => f,
        Err(err) => {
            let _ = writeln!(stderr, "smorg impact: failed reading --consumer: {err}");
            return 4;
        }
    };

    let report = analyze_impact(&before_facts, &after_facts, &consumer_facts);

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

    report.verdict.exit_code()
}

fn parse_args(args: &[String]) -> Result<Option<ImpactOptions>, String> {
    let mut before: Option<PathBuf> = None;
    let mut after: Option<PathBuf> = None;
    let mut consumer: Option<PathBuf> = None;
    let mut format = "text".to_string();
    let mut lang: Option<String> = None;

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
            "--json" => format = "json".into(),
            "--exit-code" => {}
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
    match lang.as_deref() {
        Some("auto") => lang = None,
        None | Some("ruby" | "rust" | "typescript" | "tsx") => {}
        _ => return Err("invalid language".into()),
    }
    Ok(Some(ImpactOptions {
        before: before.ok_or("missing required --before <path>")?,
        after: after.ok_or("missing required --after <path>")?,
        consumer: consumer.ok_or("missing required --consumer <path>")?,
        format,
        lang,
    }))
}

fn collect_facts(root: &Path, lang_override: Option<&str>) -> Result<Vec<FileFacts>, String> {
    let mut files = Vec::new();
    collect_files(root, &mut files)?;
    files.sort();

    let mut out = Vec::new();
    for path in files {
        let Some(lang) = detect_language(&path, lang_override.filter(|_| root.is_file())) else {
            continue;
        };
        if root.is_dir()
            && lang_override
                .is_some_and(|wanted| wanted != lang && !(wanted == "typescript" && lang == "tsx"))
        {
            continue;
        }
        let source =
            fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
        let display_name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().to_string();
        let display_name = if display_name.is_empty() {
            path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            display_name
        };

        let facts = match lang {
            "ruby" => ruby_merge::impact::extract_symbol_facts(&source, &display_name),
            "rust" => rust_merge::impact::extract_symbol_facts(&source, &display_name),
            "typescript" => {
                typescript_merge::impact::extract_symbol_facts(&source, &display_name, false)
            }
            "tsx" => typescript_merge::impact::extract_symbol_facts(&source, &display_name, true),
            _ => continue,
        };
        out.push(facts);
    }
    Ok(out)
}

fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if !path.is_dir() {
        return Err(format!("path does not exist: {}", path.display()));
    }
    let entries = fs::read_dir(path).map_err(|err| format!("{}: {err}", path.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let child = entry.path();
        if let Some(name) = child.file_name().and_then(|n| n.to_str()) {
            if matches!(name, ".git" | "node_modules" | "target" | "vendor" | "tmp") {
                continue;
            }
        }
        if child.is_symlink() {
            continue;
        }
        if child.is_dir() {
            collect_files(&child, out)?;
        } else if child.is_file() {
            out.push(child);
        }
    }
    Ok(())
}

fn detect_language<'a>(path: &Path, lang_override: Option<&'a str>) -> Option<&'a str> {
    if let Some(lang) = lang_override {
        return Some(match lang {
            "rb" | "ruby" => "ruby",
            "rs" | "rust" => "rust",
            "ts" | "js" | "typescript" | "javascript" => "typescript",
            "tsx" | "jsx" => "tsx",
            other => other,
        });
    }
    match path.extension().and_then(|e| e.to_str()) {
        Some("rb") => Some("ruby"),
        Some("rs") => Some("rust"),
        Some("ts" | "mts" | "cts" | "js" | "mjs" | "cjs") => Some("typescript"),
        Some("tsx" | "jsx") => Some("tsx"),
        _ => None,
    }
}

fn print_text_report(report: &ImpactReport, stdout: &mut dyn Write) {
    let _ = writeln!(stdout, "Verdict: {}", report.verdict.as_str());
    let _ = writeln!(stdout, "{}", report.summary);
    for issue in &report.uncertainties {
        let _ = writeln!(stdout, "  - {issue}");
    }
    if !report.affected_calls.is_empty() {
        let _ = writeln!(stdout, "\nAffected call sites:");
        for a in &report.affected_calls {
            let via = a.change.via.as_deref().map(|v| format!(" (via {v})")).unwrap_or_default();
            let _ = writeln!(
                stdout,
                "  - {}:{} calls {} -> {:?} on {}{via} [{}]",
                a.call.file,
                a.call.line,
                a.call.name,
                a.change.kind,
                a.change.symbol_id,
                a.matched_by
            );
        }
    }
    if !report.dynamic_escapes.is_empty() {
        let _ = writeln!(stdout, "\nDynamic escapes:");
        for e in &report.dynamic_escapes {
            let _ = writeln!(stdout, "  - {}:{} [{}] {}", e.file, e.line, e.kind, e.snippet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ast_merge::impact::Verdict;

    #[test]
    fn ruby_impact_contract() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("ruby_cases.json")).unwrap();
        let mut failures = vec![];
        for case in cases {
            let facts = |key: &str| {
                [ruby_merge::impact::extract_symbol_facts(case[key].as_str().unwrap(), key)]
            };
            let report = analyze_impact(&facts("before"), &facts("after"), &facts("consumer"));
            if case["expected"] != report.verdict.as_str()
                || case["expected_count"]
                    .as_u64()
                    .is_some_and(|n| n as usize != report.affected_calls.len())
            {
                failures.push(format!("{}: {:?}", case["label"], report));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    #[test]
    fn ruby_comment_only_change_is_safe_via_tree_haver() {
        let before = vec![ruby_merge::impact::extract_symbol_facts(
            "class Calc\n  def add(a, b)\n    a + b\n  end\nend\n",
            "calc.rb",
        )];
        let after = vec![ruby_merge::impact::extract_symbol_facts(
            "# updated docs\nclass Calc\n  # comment\n  def add(a, b)\n    # inline\n    a + b\n  end\nend\n",
            "calc.rb",
        )];
        let consumer =
            vec![ruby_merge::impact::extract_symbol_facts("Calc.new.add(1, 2)\n", "app.rb")];
        let report = analyze_impact(&before, &after, &consumer);
        assert_eq!(report.verdict, Verdict::Safe);
    }

    #[test]
    fn rust_signature_change_is_breaking_via_tree_haver() {
        let before = vec![rust_merge::impact::extract_symbol_facts(
            "pub fn greet(name: &str) -> String { name.to_string() }\n",
            "lib.rs",
        )];
        let after = vec![rust_merge::impact::extract_symbol_facts(
            "pub fn greet(name: &str, loud: bool) -> String { name.to_string() }\n",
            "lib.rs",
        )];
        let consumer = vec![rust_merge::impact::extract_symbol_facts(
            "fn main() { greet(\"hi\"); }\n",
            "main.rs",
        )];
        let report = analyze_impact(&before, &after, &consumer);
        assert_eq!(report.verdict, Verdict::Breaking);
    }

    #[test]
    fn typescript_body_change_is_behavioral_via_tree_haver() {
        let before = vec![typescript_merge::impact::extract_symbol_facts(
            "export function calc(x: number): number { return x + 1; }\n",
            "index.ts",
            false,
        )];
        let after = vec![typescript_merge::impact::extract_symbol_facts(
            "export function calc(x: number): number { return x + 2; }\n",
            "index.ts",
            false,
        )];
        let consumer = vec![typescript_merge::impact::extract_symbol_facts(
            "const v = calc(5);\n",
            "app.ts",
            false,
        )];
        let report = analyze_impact(&before, &after, &consumer);
        assert_eq!(report.verdict, Verdict::Behavioral);
    }
}
