#![doc = include_str!("../README.md")]
#![allow(clippy::too_many_arguments, clippy::iter_cloned_collect)]

use ast_merge::merge_profile::{MergeProfile, merge_language_pack_two_way};
use ast_merge::{
    TemplateDestinationContext, TemplateExecutionPlanEntry, TemplateStrategy,
    TemplateStrategyOverride, TemplateTokenConfig, TemplateTreeRunResult,
    apply_template_tree_execution_to_directory, default_template_token_config,
    plan_template_tree_execution_from_directories, report_template_directory_runner,
    resolve_template_tokens,
};
use markdown_merge::profile::MARKDOWN_PROFILE;
use ruby_merge::profile::{GEMFILE_PROFILE, RUBY_PROFILE};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};
use toml_merge::profile::TOML_PROFILE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectorySessionMode {
    Plan,
    Apply,
    Reapply,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDirectorySessionReport {
    pub mode: DirectorySessionMode,
    pub runner_report: ast_merge::TemplateDirectoryRunnerReport,
}

pub type FamilyMergeAdapter = fn(&TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String>;
pub type FamilyMergeAdapterRegistry = HashMap<String, FamilyMergeAdapter>;

pub const README_FAMILY_LANGUAGE_ORDER: [&str; 4] = ["go", "ruby", "rust", "typescript"];

fn readme_family_label(language: &str) -> &str {
    match language {
        "go" => "Go",
        "ruby" => "Ruby",
        "rust" => "Rust",
        "typescript" => "TypeScript",
        _ => language,
    }
}

fn value_string(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or_default().to_string()
}

fn value_object(value: Option<&Value>) -> &Map<String, Value> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
    value.and_then(Value::as_object).unwrap_or(&EMPTY)
}

pub fn readme_family_language_aliases(
    self_language: &str,
    language_order: &[String],
) -> HashMap<String, String> {
    let order = if language_order.is_empty() {
        README_FAMILY_LANGUAGE_ORDER.iter().map(|language| language.to_string()).collect::<Vec<_>>()
    } else {
        language_order.to_vec()
    };
    let mut aliases = HashMap::from([
        ("SELF_LANG".to_string(), readme_family_label(self_language).to_string()),
        ("SELF_LANG_ID".to_string(), self_language.to_string()),
    ]);
    let mut alias_index = 1;
    for language in order {
        if language == self_language {
            continue;
        }
        let prefix = format!("IMP_LANG{alias_index}");
        aliases.insert(prefix.clone(), readme_family_label(&language).to_string());
        aliases.insert(format!("{prefix}_ID"), language);
        alias_index += 1;
    }
    aliases
}

pub fn readme_family_token_values(family: &Map<String, Value>) -> HashMap<String, String> {
    let self_entry = value_object(family.get("self"));
    let self_id = value_string(self_entry.get("id"));
    let implementations = family
        .get("implementations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .map(|entry| (value_string(entry.get("id")), entry))
        .collect::<HashMap<_, _>>();

    let language_order = README_FAMILY_LANGUAGE_ORDER
        .iter()
        .map(|language| language.to_string())
        .collect::<Vec<_>>();
    let mut tokens = readme_family_language_aliases(&self_id, &language_order);
    tokens
        .insert("FAMILY_SECTION_HEADING".to_string(), value_string(family.get("section_heading")));
    tokens.insert("FAMILY_DESCRIPTION".to_string(), value_string(family.get("description")));
    tokens.insert("SELF_PACKAGE_ROOT".to_string(), value_string(self_entry.get("package_root")));
    tokens.insert(
        "SELF_PACKAGE_MANAGER".to_string(),
        value_string(self_entry.get("package_manager")),
    );

    let mut alias_index = 1;
    for language in README_FAMILY_LANGUAGE_ORDER {
        if language == self_id {
            continue;
        }
        let implementation =
            implementations.get(language).copied().unwrap_or_else(|| value_object(None));
        let prefix = format!("IMP_LANG{alias_index}");
        tokens.insert(
            format!("{prefix}_PACKAGE_ROOT"),
            value_string(implementation.get("package_root")),
        );
        tokens.insert(
            format!("{prefix}_PACKAGE_MANAGER"),
            value_string(implementation.get("package_manager")),
        );
        alias_index += 1;
    }

    tokens
}

pub fn render_readme_family_section(
    template_partial: &str,
    family: &Map<String, Value>,
    config: &TemplateTokenConfig,
) -> String {
    let replacements = readme_family_token_values(family)
        .into_iter()
        .map(|(key, value)| (format!("SM|{key}"), value))
        .collect::<HashMap<_, _>>();
    resolve_template_tokens(template_partial, &replacements, config)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadmeFamilySectionApplication {
    pub content: String,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadmeFamilyPackage {
    pub id: String,
    pub readme_path: String,
    pub package: Map<String, Value>,
    pub family: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadmeFamilyPackageReportEntry {
    pub id: String,
    pub readme_path: String,
    pub changed: bool,
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadmeFamilyPackageReport {
    pub package_count: usize,
    pub changed_count: usize,
    pub created_count: usize,
    pub entries: Vec<ReadmeFamilyPackageReportEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadmeFamilySectionCommand {
    pub profile_name: String,
    pub mode: DirectorySessionMode,
    pub root: PathBuf,
    pub template_partial: String,
    pub packages: Vec<ReadmeFamilyPackage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadmeFamilySectionCommandReport {
    pub profile_name: String,
    pub mode: DirectorySessionMode,
    pub runner: ReadmeFamilyPackageReport,
}

pub fn apply_readme_family_section(
    template_partial: &str,
    package_metadata: &Map<String, Value>,
    family: &Map<String, Value>,
    destination_content: Option<&str>,
    config: &TemplateTokenConfig,
) -> ReadmeFamilySectionApplication {
    let rendered_section =
        render_readme_family_section(template_partial, family, config).trim_end().to_string();
    let base_content = destination_content.map_or_else(
        || {
            format!(
                "# {}\n\n{}\n",
                value_string(package_metadata.get("name")),
                value_string(package_metadata.get("summary"))
            )
        },
        ToString::to_string,
    );
    let content = replace_or_insert_markdown_heading_section(
        &base_content,
        &value_string(family.get("section_heading")),
        2,
        &rendered_section,
    );
    ReadmeFamilySectionApplication { changed: content != base_content, content }
}

pub fn apply_readme_family_sections_to_package_directories(
    root: &Path,
    template_partial: &str,
    packages: &[ReadmeFamilyPackage],
    config: &TemplateTokenConfig,
) -> io::Result<ReadmeFamilyPackageReport> {
    run_readme_family_sections_for_package_directories(
        root,
        template_partial,
        packages,
        true,
        config,
    )
}

pub fn plan_readme_family_sections_for_package_directories(
    root: &Path,
    template_partial: &str,
    packages: &[ReadmeFamilyPackage],
    config: &TemplateTokenConfig,
) -> io::Result<ReadmeFamilyPackageReport> {
    run_readme_family_sections_for_package_directories(
        root,
        template_partial,
        packages,
        false,
        config,
    )
}

pub fn run_readme_family_section_command(
    command: &ReadmeFamilySectionCommand,
    config: &TemplateTokenConfig,
) -> io::Result<ReadmeFamilySectionCommandReport> {
    let write_changes =
        matches!(command.mode, DirectorySessionMode::Apply | DirectorySessionMode::Reapply);
    let runner = run_readme_family_sections_for_package_directories(
        &command.root,
        &command.template_partial,
        &command.packages,
        write_changes,
        config,
    )?;
    Ok(ReadmeFamilySectionCommandReport {
        profile_name: command.profile_name.clone(),
        mode: command.mode,
        runner,
    })
}

fn run_readme_family_sections_for_package_directories(
    root: &Path,
    template_partial: &str,
    packages: &[ReadmeFamilyPackage],
    write_changes: bool,
    config: &TemplateTokenConfig,
) -> io::Result<ReadmeFamilyPackageReport> {
    let mut report = ReadmeFamilyPackageReport {
        package_count: packages.len(),
        changed_count: 0,
        created_count: 0,
        entries: Vec::with_capacity(packages.len()),
    };
    for package_entry in packages {
        let readme_path = package_entry
            .readme_path
            .split('/')
            .fold(root.to_path_buf(), |path, segment| path.join(segment));
        let (destination_content, created) = match fs::read_to_string(&readme_path) {
            Ok(content) => (Some(content), false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (None, true),
            Err(error) => return Err(error),
        };
        let application = apply_readme_family_section(
            template_partial,
            &package_entry.package,
            &package_entry.family,
            destination_content.as_deref(),
            config,
        );
        if application.changed {
            if write_changes {
                if let Some(parent) = readme_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&readme_path, &application.content)?;
            }
            report.changed_count += 1;
            if created {
                report.created_count += 1;
            }
        }
        report.entries.push(ReadmeFamilyPackageReportEntry {
            id: package_entry.id.clone(),
            readme_path: package_entry.readme_path.clone(),
            changed: application.changed,
            created: created && application.changed,
        });
    }
    Ok(report)
}

fn replace_or_insert_markdown_heading_section(
    content: &str,
    heading_text: &str,
    heading_level: usize,
    replacement: &str,
) -> String {
    let normalized = content.trim_end();
    if normalized.is_empty() {
        return format!("{replacement}\n");
    }

    let lines = normalized.split('\n').collect::<Vec<_>>();
    let heading = format!("{} {heading_text}", "#".repeat(heading_level));
    if let Some(heading_index) = lines.iter().position(|line| line.trim() == heading) {
        let mut section_end = lines.len();
        for (index, line) in lines.iter().enumerate().skip(heading_index + 1) {
            let level = markdown_heading_level(line);
            if level > 0 && level <= heading_level {
                section_end = index;
                break;
            }
        }
        let mut output_lines = lines[..heading_index].to_vec();
        output_lines.extend(replacement.split('\n'));
        if section_end < lines.len() && !lines[section_end].is_empty() {
            output_lines.push("");
        }
        output_lines.extend(&lines[section_end..]);
        return format!("{}\n", output_lines.join("\n"));
    }

    let insert_at = readme_family_section_insert_index(&lines);
    let mut output_lines = lines[..insert_at].to_vec();
    if !output_lines.is_empty() && output_lines.last() != Some(&"") {
        output_lines.push("");
    }
    output_lines.extend(replacement.split('\n'));
    if insert_at < lines.len() && !lines[insert_at].is_empty() {
        output_lines.push("");
    }
    output_lines.extend(&lines[insert_at..]);
    format!("{}\n", output_lines.join("\n"))
}

fn markdown_heading_level(line: &str) -> usize {
    let trimmed = line.trim();
    let level = trimmed.chars().take_while(|character| *character == '#').count();
    if level == 0 || level > 6 || trimmed.as_bytes().get(level).copied() != Some(b' ') {
        0
    } else {
        level
    }
}

fn readme_family_section_insert_index(lines: &[&str]) -> usize {
    let mut index = 0;
    if lines.first().map_or(0, |line| markdown_heading_level(line)) == 1 {
        index = 1;
        while index < lines.len() && lines[index].is_empty() {
            index += 1;
        }
    }
    while index < lines.len() {
        if lines[index].is_empty() {
            while index < lines.len() && lines[index].is_empty() {
                index += 1;
            }
            return index;
        }
        index += 1;
    }
    lines.len()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDirectoryRegistrySessionReport {
    pub mode: DirectorySessionMode,
    pub adapter_families: Vec<String>,
    pub diagnostics: Vec<TemplateDirectoryRegistryDiagnostic>,
    pub runner_report: ast_merge::TemplateDirectoryRunnerReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdapterCapabilityReport {
    pub required_families: Vec<String>,
    pub adapter_families: Vec<String>,
    pub missing_families: Vec<String>,
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEnvelopeReport<T> {
    pub session_report: T,
    pub adapter_capabilities: AdapterCapabilityReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionStatusReport {
    pub mode: DirectorySessionMode,
    pub ready: bool,
    pub missing_families: Vec<String>,
    pub blocked_paths: Vec<String>,
    pub planned_write_count: usize,
    pub written_count: usize,
}

pub const SESSION_STATUS_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatusTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStatusTransportImportError {
    pub category: SessionStatusTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionStatusEnvelope {
    pub kind: String,
    pub version: u32,
    pub status: SessionStatusReport,
}

pub fn session_status_envelope(status: &SessionStatusReport) -> SessionStatusEnvelope {
    SessionStatusEnvelope {
        kind: "template_directory_session_status".to_string(),
        version: SESSION_STATUS_TRANSPORT_VERSION,
        status: status.clone(),
    }
}

pub fn import_session_status_envelope(
    envelope: &SessionStatusEnvelope,
) -> Result<SessionStatusReport, SessionStatusTransportImportError> {
    if envelope.kind != "template_directory_session_status" {
        return Err(SessionStatusTransportImportError {
            category: SessionStatusTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_status envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_STATUS_TRANSPORT_VERSION {
        return Err(SessionStatusTransportImportError {
            category: SessionStatusTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_status envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.status.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDiagnostic {
    pub severity: ast_merge::DiagnosticSeverity,
    pub category: ast_merge::DiagnosticCategory,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDiagnosticsReport {
    pub mode: DirectorySessionMode,
    pub ready: bool,
    pub diagnostics: Vec<SessionDiagnostic>,
}

pub const SESSION_DIAGNOSTICS_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionDiagnosticsTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionDiagnosticsTransportImportError {
    pub category: SessionDiagnosticsTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDiagnosticsEnvelope {
    pub kind: String,
    pub version: u32,
    pub diagnostics: SessionDiagnosticsReport,
}

pub fn session_diagnostics_envelope(
    diagnostics: &SessionDiagnosticsReport,
) -> SessionDiagnosticsEnvelope {
    SessionDiagnosticsEnvelope {
        kind: "template_directory_session_diagnostics".to_string(),
        version: SESSION_DIAGNOSTICS_TRANSPORT_VERSION,
        diagnostics: diagnostics.clone(),
    }
}

pub fn import_session_diagnostics_envelope(
    envelope: &SessionDiagnosticsEnvelope,
) -> Result<SessionDiagnosticsReport, SessionDiagnosticsTransportImportError> {
    if envelope.kind != "template_directory_session_diagnostics" {
        return Err(SessionDiagnosticsTransportImportError {
            category: SessionDiagnosticsTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_diagnostics envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_DIAGNOSTICS_TRANSPORT_VERSION {
        return Err(SessionDiagnosticsTransportImportError {
            category: SessionDiagnosticsTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_diagnostics envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.diagnostics.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionOutcomeReport<T> {
    pub session_report: T,
    pub status: SessionStatusReport,
    pub diagnostics: SessionDiagnosticsReport,
}

pub const SESSION_OUTCOME_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionOutcomeTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOutcomeTransportImportError {
    pub category: SessionOutcomeTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionOutcomeEnvelope {
    pub kind: String,
    pub version: u32,
    pub outcome: AnySessionOutcomeReport,
}

pub fn session_outcome_envelope(outcome: &AnySessionOutcomeReport) -> SessionOutcomeEnvelope {
    SessionOutcomeEnvelope {
        kind: "template_directory_session_outcome".to_string(),
        version: SESSION_OUTCOME_TRANSPORT_VERSION,
        outcome: outcome.clone(),
    }
}

pub fn import_session_outcome_envelope(
    envelope: &SessionOutcomeEnvelope,
) -> Result<AnySessionOutcomeReport, SessionOutcomeTransportImportError> {
    if envelope.kind != "template_directory_session_outcome" {
        return Err(SessionOutcomeTransportImportError {
            category: SessionOutcomeTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_outcome envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_OUTCOME_TRANSPORT_VERSION {
        return Err(SessionOutcomeTransportImportError {
            category: SessionOutcomeTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_outcome envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.outcome.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRequestReport {
    pub request_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    pub mode: DirectorySessionMode,
    pub ready: bool,
    pub diagnostics: Vec<SessionDiagnostic>,
    pub resolved_options: Option<DirectorySessionOptions>,
}

pub const SESSION_REQUEST_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionRequestTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRequestTransportImportError {
    pub category: SessionRequestTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRequestEnvelope {
    pub kind: String,
    pub version: u32,
    pub request: SessionRequestReport,
}

pub fn session_request_envelope(request: &SessionRequestReport) -> SessionRequestEnvelope {
    SessionRequestEnvelope {
        kind: "template_directory_session_request".to_string(),
        version: SESSION_REQUEST_TRANSPORT_VERSION,
        request: request.clone(),
    }
}

pub fn import_session_request_envelope(
    envelope: &SessionRequestEnvelope,
) -> Result<SessionRequestReport, SessionRequestTransportImportError> {
    if envelope.kind != "template_directory_session_request" {
        return Err(SessionRequestTransportImportError {
            category: SessionRequestTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_request envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_REQUEST_TRANSPORT_VERSION {
        return Err(SessionRequestTransportImportError {
            category: SessionRequestTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_request envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.request.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRunnerRequest {
    pub request_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overrides: Option<Value>,
}

pub const SESSION_RUNNER_REQUEST_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionRunnerRequestTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRunnerRequestTransportImportError {
    pub category: SessionRunnerRequestTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRunnerRequestEnvelope {
    pub kind: String,
    pub version: u32,
    pub request: SessionRunnerRequest,
}

pub fn session_runner_request_envelope(
    request: &SessionRunnerRequest,
) -> SessionRunnerRequestEnvelope {
    SessionRunnerRequestEnvelope {
        kind: "template_directory_session_runner_request".to_string(),
        version: SESSION_RUNNER_REQUEST_TRANSPORT_VERSION,
        request: request.clone(),
    }
}

pub fn import_session_runner_request_envelope(
    envelope: &SessionRunnerRequestEnvelope,
) -> Result<SessionRunnerRequest, SessionRunnerRequestTransportImportError> {
    if envelope.kind != "template_directory_session_runner_request" {
        return Err(SessionRunnerRequestTransportImportError {
            category: SessionRunnerRequestTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_runner_request envelope kind."
                .to_string(),
        });
    }

    if envelope.version != SESSION_RUNNER_REQUEST_TRANSPORT_VERSION {
        return Err(SessionRunnerRequestTransportImportError {
            category: SessionRunnerRequestTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_runner_request envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.request.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRunnerInput {
    pub request_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    pub profile_name: Option<String>,
    pub mode: DirectorySessionMode,
    pub template_root: String,
    pub destination_root: String,
    #[serde(default)]
    pub context: TemplateDestinationContext,
    #[serde(default = "default_template_strategy")]
    pub default_strategy: TemplateStrategy,
    #[serde(default)]
    pub overrides: Vec<TemplateStrategyOverride>,
    #[serde(default)]
    pub replacements: HashMap<String, String>,
    #[serde(default)]
    pub allowed_families: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRunnerPayload {
    #[serde(default)]
    pub request_kind: String,
    #[serde(default)]
    pub default_profile_name: Option<String>,
    #[serde(default)]
    pub profile_name: Option<String>,
    pub mode: DirectorySessionMode,
    pub template_root: String,
    pub destination_root: String,
    #[serde(default)]
    pub context: TemplateDestinationContext,
    #[serde(default = "default_template_strategy")]
    pub default_strategy: TemplateStrategy,
    #[serde(default)]
    pub overrides: Vec<TemplateStrategyOverride>,
    #[serde(default)]
    pub replacements: HashMap<String, String>,
    #[serde(default)]
    pub allowed_families: Option<Vec<String>>,
}

pub const SESSION_RUNNER_PAYLOAD_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionRunnerPayloadTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRunnerPayloadTransportImportError {
    pub category: SessionRunnerPayloadTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRunnerPayloadEnvelope {
    pub kind: String,
    pub version: u32,
    pub payload: SessionRunnerPayload,
}

pub fn session_runner_payload_envelope(
    payload: &SessionRunnerPayload,
) -> SessionRunnerPayloadEnvelope {
    SessionRunnerPayloadEnvelope {
        kind: "template_directory_session_runner_payload".to_string(),
        version: SESSION_RUNNER_PAYLOAD_TRANSPORT_VERSION,
        payload: payload.clone(),
    }
}

pub fn import_session_runner_payload_envelope(
    envelope: &SessionRunnerPayloadEnvelope,
) -> Result<SessionRunnerPayload, SessionRunnerPayloadTransportImportError> {
    if envelope.kind != "template_directory_session_runner_payload" {
        return Err(SessionRunnerPayloadTransportImportError {
            category: SessionRunnerPayloadTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_runner_payload envelope kind."
                .to_string(),
        });
    }

    if envelope.version != SESSION_RUNNER_PAYLOAD_TRANSPORT_VERSION {
        return Err(SessionRunnerPayloadTransportImportError {
            category: SessionRunnerPayloadTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_runner_payload envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.payload.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEntrypoint {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<SessionRunnerPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<SessionRunnerRequest>,
}

pub const SESSION_ENTRYPOINT_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionEntrypointTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionEntrypointTransportImportError {
    pub category: SessionEntrypointTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEntrypointEnvelope {
    pub kind: String,
    pub version: u32,
    pub entrypoint: SessionEntrypoint,
}

pub fn session_entrypoint_envelope(entrypoint: &SessionEntrypoint) -> SessionEntrypointEnvelope {
    SessionEntrypointEnvelope {
        kind: "template_directory_session_entrypoint".to_string(),
        version: SESSION_ENTRYPOINT_TRANSPORT_VERSION,
        entrypoint: entrypoint.clone(),
    }
}

pub fn import_session_entrypoint_envelope(
    envelope: &SessionEntrypointEnvelope,
) -> Result<SessionEntrypoint, SessionEntrypointTransportImportError> {
    if envelope.kind != "template_directory_session_entrypoint" {
        return Err(SessionEntrypointTransportImportError {
            category: SessionEntrypointTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_entrypoint envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_ENTRYPOINT_TRANSPORT_VERSION {
        return Err(SessionEntrypointTransportImportError {
            category: SessionEntrypointTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_entrypoint envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.entrypoint.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionEntrypointReport {
    pub source_kind: String,
    pub runner_request: SessionRunnerRequest,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionResolutionReport {
    pub source_kind: String,
    pub runner_request: SessionRunnerRequest,
    pub session_request: SessionRequestReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInspectionReport {
    pub entrypoint_report: SessionEntrypointReport,
    pub session_resolution: SessionResolutionReport,
    pub adapter_capabilities: AdapterCapabilityReport,
    pub status: SessionStatusReport,
    pub diagnostics: SessionDiagnosticsReport,
}

pub const SESSION_INSPECTION_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionInspectionTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInspectionTransportImportError {
    pub category: SessionInspectionTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInspectionEnvelope {
    pub kind: String,
    pub version: u32,
    pub inspection: SessionInspectionReport,
}

pub fn session_inspection_envelope(
    inspection: &SessionInspectionReport,
) -> SessionInspectionEnvelope {
    SessionInspectionEnvelope {
        kind: "template_directory_session_inspection".to_string(),
        version: SESSION_INSPECTION_TRANSPORT_VERSION,
        inspection: inspection.clone(),
    }
}

pub fn import_session_inspection_envelope(
    envelope: &SessionInspectionEnvelope,
) -> Result<SessionInspectionReport, SessionInspectionTransportImportError> {
    if envelope.kind != "template_directory_session_inspection" {
        return Err(SessionInspectionTransportImportError {
            category: SessionInspectionTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_inspection envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_INSPECTION_TRANSPORT_VERSION {
        return Err(SessionInspectionTransportImportError {
            category: SessionInspectionTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_inspection envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.inspection.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDispatchReport {
    pub operation: String,
    pub inspection: Option<SessionInspectionReport>,
    pub outcome: Option<AnySessionOutcomeReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionCommand {
    pub operation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<SessionRunnerPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<SessionRunnerRequest>,
}

pub const SESSION_COMMAND_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionCommandTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCommandTransportImportError {
    pub category: SessionCommandTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionCommandEnvelope {
    pub kind: String,
    pub version: u32,
    pub command: SessionCommand,
}

pub fn session_command_envelope(command: &SessionCommand) -> SessionCommandEnvelope {
    SessionCommandEnvelope {
        kind: "template_directory_session_command".to_string(),
        version: SESSION_COMMAND_TRANSPORT_VERSION,
        command: command.clone(),
    }
}

pub fn import_session_command_envelope(
    envelope: &SessionCommandEnvelope,
) -> Result<SessionCommand, SessionCommandTransportImportError> {
    if envelope.kind != "template_directory_session_command" {
        return Err(SessionCommandTransportImportError {
            category: SessionCommandTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_command envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_COMMAND_TRANSPORT_VERSION {
        return Err(SessionCommandTransportImportError {
            category: SessionCommandTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_command envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.command.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionCommandPayload {
    pub operation: String,
    #[serde(default)]
    pub request_kind: String,
    #[serde(default)]
    pub default_profile_name: Option<String>,
    #[serde(default)]
    pub profile_name: Option<String>,
    pub mode: DirectorySessionMode,
    pub template_root: String,
    pub destination_root: String,
    #[serde(default)]
    pub context: TemplateDestinationContext,
    #[serde(default = "default_template_strategy")]
    pub default_strategy: TemplateStrategy,
    #[serde(default)]
    pub overrides: Vec<TemplateStrategyOverride>,
    #[serde(default)]
    pub replacements: HashMap<String, String>,
    #[serde(default)]
    pub allowed_families: Option<Vec<String>>,
}

pub const SESSION_COMMAND_PAYLOAD_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionCommandPayloadTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCommandPayloadTransportImportError {
    pub category: SessionCommandPayloadTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionCommandPayloadEnvelope {
    pub kind: String,
    pub version: u32,
    pub payload: SessionCommandPayload,
}

pub fn session_command_payload_envelope(
    payload: &SessionCommandPayload,
) -> SessionCommandPayloadEnvelope {
    SessionCommandPayloadEnvelope {
        kind: "template_directory_session_command_payload".to_string(),
        version: SESSION_COMMAND_PAYLOAD_TRANSPORT_VERSION,
        payload: payload.clone(),
    }
}

pub fn import_session_command_payload_envelope(
    envelope: &SessionCommandPayloadEnvelope,
) -> Result<SessionCommandPayload, SessionCommandPayloadTransportImportError> {
    if envelope.kind != "template_directory_session_command_payload" {
        return Err(SessionCommandPayloadTransportImportError {
            category: SessionCommandPayloadTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_command_payload envelope kind."
                .to_string(),
        });
    }

    if envelope.version != SESSION_COMMAND_PAYLOAD_TRANSPORT_VERSION {
        return Err(SessionCommandPayloadTransportImportError {
            category: SessionCommandPayloadTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_command_payload envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.payload.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInvocation {
    pub operation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<SessionRunnerPayload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<SessionRunnerRequest>,
    #[serde(default)]
    pub request_kind: String,
    #[serde(default)]
    pub default_profile_name: Option<String>,
    #[serde(default)]
    pub profile_name: Option<String>,
    #[serde(default)]
    pub mode: Option<DirectorySessionMode>,
    #[serde(default)]
    pub template_root: String,
    #[serde(default)]
    pub destination_root: String,
    #[serde(default)]
    pub context: TemplateDestinationContext,
    #[serde(default = "default_template_strategy")]
    pub default_strategy: TemplateStrategy,
    #[serde(default)]
    pub overrides: Vec<TemplateStrategyOverride>,
    #[serde(default)]
    pub replacements: HashMap<String, String>,
    #[serde(default)]
    pub allowed_families: Option<Vec<String>>,
}

pub const SESSION_INVOCATION_TRANSPORT_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionInvocationTransportImportErrorCategory {
    KindMismatch,
    UnsupportedVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInvocationTransportImportError {
    pub category: SessionInvocationTransportImportErrorCategory,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInvocationEnvelope {
    pub kind: String,
    pub version: u32,
    pub invocation: SessionInvocation,
}

pub fn session_invocation_envelope(invocation: &SessionInvocation) -> SessionInvocationEnvelope {
    SessionInvocationEnvelope {
        kind: "template_directory_session_invocation".to_string(),
        version: SESSION_INVOCATION_TRANSPORT_VERSION,
        invocation: invocation.clone(),
    }
}

pub fn import_session_invocation_envelope(
    envelope: &SessionInvocationEnvelope,
) -> Result<SessionInvocation, SessionInvocationTransportImportError> {
    if envelope.kind != "template_directory_session_invocation" {
        return Err(SessionInvocationTransportImportError {
            category: SessionInvocationTransportImportErrorCategory::KindMismatch,
            message: "expected template_directory_session_invocation envelope kind.".to_string(),
        });
    }

    if envelope.version != SESSION_INVOCATION_TRANSPORT_VERSION {
        return Err(SessionInvocationTransportImportError {
            category: SessionInvocationTransportImportErrorCategory::UnsupportedVersion,
            message: format!(
                "unsupported template_directory_session_invocation envelope version {}.",
                envelope.version
            ),
        });
    }

    Ok(envelope.invocation.clone())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AnySessionOutcomeReport {
    Plan(SessionOutcomeReport<TemplateDirectorySessionReport>),
    Registry(SessionOutcomeReport<TemplateDirectoryRegistrySessionReport>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectorySessionOptions {
    pub mode: DirectorySessionMode,
    pub template_root: PathBuf,
    pub destination_root: PathBuf,
    pub context: TemplateDestinationContext,
    pub default_strategy: TemplateStrategy,
    pub overrides: Vec<TemplateStrategyOverride>,
    pub replacements: HashMap<String, String>,
    pub allowed_families: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<TemplateTokenConfig>,
}

impl Default for DirectorySessionOptions {
    fn default() -> Self {
        Self {
            mode: DirectorySessionMode::Plan,
            template_root: PathBuf::new(),
            destination_root: PathBuf::new(),
            context: TemplateDestinationContext::default(),
            default_strategy: TemplateStrategy::Merge,
            overrides: Vec::new(),
            replacements: HashMap::new(),
            allowed_families: None,
            config: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectorySessionProfile {
    pub mode: DirectorySessionMode,
    pub context: TemplateDestinationContext,
    pub default_strategy: TemplateStrategy,
    pub overrides: Vec<TemplateStrategyOverride>,
    pub replacements: HashMap<String, String>,
    pub allowed_families: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<TemplateTokenConfig>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDirectoryRegistryDiagnostic {
    pub severity: ast_merge::DiagnosticSeverity,
    pub category: ast_merge::DiagnosticCategory,
    pub message: String,
}

pub fn report_template_directory_session(
    mode: DirectorySessionMode,
    entries: &[TemplateExecutionPlanEntry],
    result: Option<&TemplateTreeRunResult>,
) -> TemplateDirectorySessionReport {
    TemplateDirectorySessionReport {
        mode,
        runner_report: report_template_directory_runner(entries, result),
    }
}

pub fn plan_template_directory_session_from_directories(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &std::collections::HashMap<String, String>,
    config: &TemplateTokenConfig,
) -> std::io::Result<TemplateDirectorySessionReport> {
    let plan = plan_template_tree_execution_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        config,
    )?;
    Ok(report_template_directory_session(DirectorySessionMode::Plan, &plan, None))
}

pub fn apply_template_directory_session_to_directory<F>(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &std::collections::HashMap<String, String>,
    merge_prepared_content: F,
    config: &TemplateTokenConfig,
) -> std::io::Result<TemplateDirectorySessionReport>
where
    F: Fn(&TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String>,
{
    let result = apply_template_tree_execution_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        merge_prepared_content,
        config,
    )?;
    Ok(report_template_directory_session(
        DirectorySessionMode::Apply,
        &result.execution_plan,
        Some(&result),
    ))
}

pub fn reapply_template_directory_session_to_directory<F>(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &std::collections::HashMap<String, String>,
    merge_prepared_content: F,
    config: &TemplateTokenConfig,
) -> std::io::Result<TemplateDirectorySessionReport>
where
    F: Fn(&TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String>,
{
    let result = apply_template_tree_execution_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        merge_prepared_content,
        config,
    )?;
    Ok(report_template_directory_session(
        DirectorySessionMode::Reapply,
        &result.execution_plan,
        Some(&result),
    ))
}

pub fn merge_prepared_content_from_registry(
    registry: &FamilyMergeAdapterRegistry,
    entry: &TemplateExecutionPlanEntry,
) -> ast_merge::MergeResult<String> {
    let family = entry.classification.family.clone();
    match registry.get(&family) {
        Some(adapter) => adapter(entry),
        None => ast_merge::MergeResult {
            ok: false,
            diagnostics: vec![ast_merge::Diagnostic {
                severity: ast_merge::DiagnosticSeverity::Error,
                category: ast_merge::DiagnosticCategory::ConfigurationError,
                message: format!("missing family adapter for {family}"),
                path: None,
                review: None,
            }],
            output: None,
            policies: vec![],
        },
    }
}

pub fn registered_adapter_families(registry: &FamilyMergeAdapterRegistry) -> Vec<String> {
    let mut families = registry.keys().cloned().collect::<Vec<_>>();
    families.sort();
    families
}

pub fn report_template_directory_registry_session(
    mode: DirectorySessionMode,
    entries: &[TemplateExecutionPlanEntry],
    result: Option<&TemplateTreeRunResult>,
    registry: &FamilyMergeAdapterRegistry,
) -> TemplateDirectoryRegistrySessionReport {
    TemplateDirectoryRegistrySessionReport {
        mode,
        adapter_families: registered_adapter_families(registry),
        diagnostics: result
            .map(|value| {
                value
                    .apply_result
                    .diagnostics
                    .iter()
                    .map(|diagnostic| TemplateDirectoryRegistryDiagnostic {
                        severity: diagnostic.severity,
                        category: diagnostic.category,
                        message: diagnostic.message.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        runner_report: report_template_directory_runner(entries, result),
    }
}

pub fn apply_template_directory_session_with_registry_to_directory(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    registry: &FamilyMergeAdapterRegistry,
    config: &TemplateTokenConfig,
) -> std::io::Result<TemplateDirectoryRegistrySessionReport> {
    let result = apply_template_tree_execution_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        |entry| merge_prepared_content_from_registry(registry, entry),
        config,
    )?;
    Ok(report_template_directory_registry_session(
        DirectorySessionMode::Apply,
        &result.execution_plan,
        Some(&result),
        registry,
    ))
}

pub fn default_family_merge_adapter_registry(
    allowed_families: Option<&[&str]>,
) -> FamilyMergeAdapterRegistry {
    let include =
        |family: &str| allowed_families.map(|families| families.contains(&family)).unwrap_or(true);

    let mut registry = FamilyMergeAdapterRegistry::new();
    if include("markdown") {
        registry.insert("markdown".to_string(), markdown_family_adapter);
    }
    if include("toml") {
        registry.insert("toml".to_string(), toml_family_adapter);
    }
    if include("ruby") {
        registry.insert("ruby".to_string(), ruby_family_adapter);
    }
    registry
}

pub fn apply_template_directory_session_with_default_registry_to_directory(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<TemplateDirectoryRegistrySessionReport> {
    let registry = default_family_merge_adapter_registry(allowed_families);
    apply_template_directory_session_with_registry_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        &registry,
        config,
    )
}

fn markdown_family_adapter(entry: &TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String> {
    merge_entry_with_profile(entry, "markdown", &MARKDOWN_PROFILE)
}

fn toml_family_adapter(entry: &TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String> {
    merge_entry_with_profile(entry, "toml", &TOML_PROFILE)
}

fn ruby_family_adapter(entry: &TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String> {
    let profile =
        if entry.classification.file_type == "gemfile" { &GEMFILE_PROFILE } else { &RUBY_PROFILE };
    merge_entry_with_profile(entry, "ruby", profile)
}

fn merge_entry_with_profile(
    entry: &TemplateExecutionPlanEntry,
    language: &str,
    profile: &MergeProfile,
) -> ast_merge::MergeResult<String> {
    merge_language_pack_two_way(
        language,
        profile,
        entry.prepared_template_content.as_deref().unwrap_or_default(),
        entry.destination_content.as_deref().unwrap_or_default(),
    )
}

pub fn required_families(entries: &[TemplateExecutionPlanEntry]) -> Vec<String> {
    let mut families = entries
        .iter()
        .filter(|entry| {
            entry.execution_action == ast_merge::TemplateExecutionAction::MergePreparedContent
        })
        .map(|entry| entry.classification.family.clone())
        .collect::<Vec<_>>();
    families.sort();
    families.dedup();
    families
}

pub fn report_adapter_capabilities(
    entries: &[TemplateExecutionPlanEntry],
    registry: &FamilyMergeAdapterRegistry,
) -> AdapterCapabilityReport {
    let required = required_families(entries);
    let available = registered_adapter_families(registry);
    let missing =
        required.iter().filter(|family| !available.contains(family)).cloned().collect::<Vec<_>>();
    AdapterCapabilityReport {
        required_families: required,
        adapter_families: available,
        missing_families: missing.clone(),
        ready: missing.is_empty(),
    }
}

pub fn report_adapter_capabilities_from_directories(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    registry: &FamilyMergeAdapterRegistry,
    config: &TemplateTokenConfig,
) -> std::io::Result<AdapterCapabilityReport> {
    let plan = plan_template_tree_execution_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        config,
    )?;
    Ok(report_adapter_capabilities(&plan, registry))
}

pub fn report_default_adapter_capabilities_from_directories(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<AdapterCapabilityReport> {
    let registry = default_family_merge_adapter_registry(allowed_families);
    report_adapter_capabilities_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        &registry,
        config,
    )
}

pub fn report_template_directory_session_envelope<T>(
    session_report: T,
    adapter_capabilities: AdapterCapabilityReport,
) -> SessionEnvelopeReport<T> {
    SessionEnvelopeReport { session_report, adapter_capabilities }
}

pub fn plan_template_directory_session_envelope_from_directories(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionEnvelopeReport<TemplateDirectorySessionReport>> {
    let session_report = plan_template_directory_session_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        config,
    )?;
    let adapter_capabilities = report_default_adapter_capabilities_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        allowed_families,
        config,
    )?;
    Ok(report_template_directory_session_envelope(session_report, adapter_capabilities))
}

pub fn apply_template_directory_session_envelope_with_default_registry_to_directory(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionEnvelopeReport<TemplateDirectoryRegistrySessionReport>> {
    let session_report = apply_template_directory_session_with_default_registry_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        allowed_families,
        config,
    )?;
    let adapter_capabilities = report_default_adapter_capabilities_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        allowed_families,
        config,
    )?;
    Ok(report_template_directory_session_envelope(session_report, adapter_capabilities))
}

pub fn report_template_directory_session_status<T>(
    envelope: &SessionEnvelopeReport<T>,
) -> SessionStatusReport
where
    T: SessionReportView,
{
    let session_report = envelope.session_report.runner_report();
    let mut blocked_paths = session_report
        .plan_report
        .entries
        .iter()
        .filter(|entry| entry.status == ast_merge::TemplateDirectoryPlanStatus::Blocked)
        .filter_map(|entry| entry.destination_path.clone())
        .collect::<Vec<_>>();
    if let Some(apply_report) = &session_report.apply_report {
        blocked_paths.extend(
            apply_report
                .entries
                .iter()
                .filter(|entry| entry.status == ast_merge::TemplateTreeRunStatus::Blocked)
                .filter_map(|entry| entry.destination_path.clone()),
        );
    }
    blocked_paths.sort();
    blocked_paths.dedup();
    let mut missing_families = envelope.adapter_capabilities.missing_families.clone();
    missing_families.sort();
    SessionStatusReport {
        mode: envelope.session_report.mode(),
        ready: envelope.adapter_capabilities.ready && blocked_paths.is_empty(),
        missing_families,
        blocked_paths,
        planned_write_count: session_report.plan_report.summary.create
            + session_report.plan_report.summary.update,
        written_count: session_report
            .apply_report
            .as_ref()
            .map(|report| report.summary.written)
            .unwrap_or(0),
    }
}

pub trait SessionReportView {
    fn mode(&self) -> DirectorySessionMode;
    fn runner_report(&self) -> &ast_merge::TemplateDirectoryRunnerReport;
}

impl SessionReportView for TemplateDirectorySessionReport {
    fn mode(&self) -> DirectorySessionMode {
        self.mode
    }

    fn runner_report(&self) -> &ast_merge::TemplateDirectoryRunnerReport {
        &self.runner_report
    }
}

impl SessionReportView for TemplateDirectoryRegistrySessionReport {
    fn mode(&self) -> DirectorySessionMode {
        self.mode
    }

    fn runner_report(&self) -> &ast_merge::TemplateDirectoryRunnerReport {
        &self.runner_report
    }
}

pub fn report_template_directory_session_diagnostics(
    mode: DirectorySessionMode,
    entries: &[TemplateExecutionPlanEntry],
    capabilities: &AdapterCapabilityReport,
    result: Option<&TemplateTreeRunResult>,
) -> SessionDiagnosticsReport {
    let missing_families = capabilities.missing_families.iter().cloned().collect::<Vec<_>>();
    let blocked_apply_paths =
        result.map(|value| value.apply_result.blocked_paths.clone()).unwrap_or_default();
    let mut diagnostics = entries
        .iter()
        .flat_map(|entry| {
            let path = entry
                .destination_path
                .clone()
                .unwrap_or_else(|| entry.logical_destination_path.clone());
            let mut output = Vec::new();
            if entry.blocked
                && entry.block_reason == Some(ast_merge::TemplatePlanBlockReason::UnresolvedTokens)
            {
                output.push(SessionDiagnostic {
                    severity: ast_merge::DiagnosticSeverity::Error,
                    category: ast_merge::DiagnosticCategory::ConfigurationError,
                    reason: "unresolved_tokens".to_string(),
                    path: Some(path.clone()),
                    family: None,
                    message: format!("unresolved template tokens block {path}"),
                });
            }
            if entry.execution_action == ast_merge::TemplateExecutionAction::MergePreparedContent
                && missing_families.contains(&entry.classification.family)
                && (result.is_none()
                    || blocked_apply_paths.is_empty()
                    || blocked_apply_paths.contains(&path))
            {
                output.push(SessionDiagnostic {
                    severity: ast_merge::DiagnosticSeverity::Error,
                    category: ast_merge::DiagnosticCategory::ConfigurationError,
                    reason: "missing_family_adapter".to_string(),
                    path: Some(path.clone()),
                    family: Some(entry.classification.family.clone()),
                    message: format!(
                        "missing family adapter for {} blocks {path}",
                        entry.classification.family
                    ),
                });
            }
            output
        })
        .collect::<Vec<_>>();
    diagnostics.sort_by(|a, b| {
        a.path.cmp(&b.path).then(a.reason.cmp(&b.reason)).then(a.family.cmp(&b.family))
    });
    SessionDiagnosticsReport { mode, ready: diagnostics.is_empty(), diagnostics }
}

pub fn plan_template_directory_session_diagnostics_from_directories(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionDiagnosticsReport> {
    let entries = plan_template_tree_execution_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        config,
    )?;
    let registry = default_family_merge_adapter_registry(allowed_families);
    let capabilities = report_adapter_capabilities(&entries, &registry);
    Ok(report_template_directory_session_diagnostics(
        DirectorySessionMode::Plan,
        &entries,
        &capabilities,
        None,
    ))
}

pub fn apply_template_directory_session_diagnostics_with_default_registry_to_directory(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionDiagnosticsReport> {
    let registry = default_family_merge_adapter_registry(allowed_families);
    let result = apply_template_tree_execution_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        |entry| merge_prepared_content_from_registry(&registry, entry),
        config,
    )?;
    let capabilities = report_adapter_capabilities(&result.execution_plan, &registry);
    Ok(report_template_directory_session_diagnostics(
        DirectorySessionMode::Apply,
        &result.execution_plan,
        &capabilities,
        Some(&result),
    ))
}

pub fn report_template_directory_session_outcome<T>(
    session_report: T,
    status: SessionStatusReport,
    diagnostics: SessionDiagnosticsReport,
) -> SessionOutcomeReport<T> {
    SessionOutcomeReport { session_report, status, diagnostics }
}

pub fn plan_template_directory_session_outcome_from_directories(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionOutcomeReport<TemplateDirectorySessionReport>> {
    let session_report = plan_template_directory_session_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        config,
    )?;
    let envelope = plan_template_directory_session_envelope_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        allowed_families,
        config,
    )?;
    let diagnostics = plan_template_directory_session_diagnostics_from_directories(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        allowed_families,
        config,
    )?;
    Ok(report_template_directory_session_outcome(
        session_report,
        report_template_directory_session_status(&envelope),
        diagnostics,
    ))
}

pub fn apply_template_directory_session_outcome_with_default_registry_to_directory(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionOutcomeReport<TemplateDirectoryRegistrySessionReport>> {
    let registry = default_family_merge_adapter_registry(allowed_families);
    let result = apply_template_tree_execution_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        |entry| merge_prepared_content_from_registry(&registry, entry),
        config,
    )?;
    let session_report = report_template_directory_registry_session(
        DirectorySessionMode::Apply,
        &result.execution_plan,
        Some(&result),
        &registry,
    );
    let capabilities = report_adapter_capabilities(&result.execution_plan, &registry);
    let status = report_template_directory_session_status(
        &report_template_directory_session_envelope(session_report.clone(), capabilities.clone()),
    );
    let diagnostics = report_template_directory_session_diagnostics(
        DirectorySessionMode::Apply,
        &result.execution_plan,
        &capabilities,
        Some(&result),
    );
    Ok(report_template_directory_session_outcome(session_report, status, diagnostics))
}

pub fn reapply_template_directory_session_outcome_with_default_registry_to_directory(
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<SessionOutcomeReport<TemplateDirectoryRegistrySessionReport>> {
    let registry = default_family_merge_adapter_registry(allowed_families);
    let result = apply_template_tree_execution_to_directory(
        template_root,
        destination_root,
        context,
        default_strategy,
        overrides,
        replacements,
        |entry| merge_prepared_content_from_registry(&registry, entry),
        config,
    )?;
    let session_report = report_template_directory_registry_session(
        DirectorySessionMode::Reapply,
        &result.execution_plan,
        Some(&result),
        &registry,
    );
    let capabilities = report_adapter_capabilities(&result.execution_plan, &registry);
    let status = report_template_directory_session_status(
        &report_template_directory_session_envelope(session_report.clone(), capabilities.clone()),
    );
    let diagnostics = report_template_directory_session_diagnostics(
        DirectorySessionMode::Reapply,
        &result.execution_plan,
        &capabilities,
        Some(&result),
    );
    Ok(report_template_directory_session_outcome(session_report, status, diagnostics))
}

pub fn run_template_directory_session_with_default_registry_to_directory(
    mode: DirectorySessionMode,
    template_root: &Path,
    destination_root: &Path,
    context: &TemplateDestinationContext,
    default_strategy: TemplateStrategy,
    overrides: &[TemplateStrategyOverride],
    replacements: &HashMap<String, String>,
    allowed_families: Option<&[&str]>,
    config: &TemplateTokenConfig,
) -> std::io::Result<AnySessionOutcomeReport> {
    match mode {
        DirectorySessionMode::Plan => Ok(AnySessionOutcomeReport::Plan(
            plan_template_directory_session_outcome_from_directories(
                template_root,
                destination_root,
                context,
                default_strategy,
                overrides,
                replacements,
                allowed_families,
                config,
            )?,
        )),
        DirectorySessionMode::Apply => Ok(AnySessionOutcomeReport::Registry(
            apply_template_directory_session_outcome_with_default_registry_to_directory(
                template_root,
                destination_root,
                context,
                default_strategy,
                overrides,
                replacements,
                allowed_families,
                config,
            )?,
        )),
        DirectorySessionMode::Reapply => Ok(AnySessionOutcomeReport::Registry(
            reapply_template_directory_session_outcome_with_default_registry_to_directory(
                template_root,
                destination_root,
                context,
                default_strategy,
                overrides,
                replacements,
                allowed_families,
                config,
            )?,
        )),
    }
}

pub fn run_template_directory_session_with_options(
    options: &DirectorySessionOptions,
) -> std::io::Result<AnySessionOutcomeReport> {
    let request = report_template_directory_session_options_request(options);
    if !request.ready {
        return Ok(report_template_directory_session_configuration_outcome(
            request.mode,
            SessionDiagnosticsReport {
                mode: request.mode,
                ready: request.ready,
                diagnostics: request.diagnostics,
            },
        ));
    }
    let resolved = request.resolved_options.expect("ready options request should resolve options");
    let allowed = resolved
        .allowed_families
        .as_ref()
        .map(|families| families.iter().map(|family| family.as_str()).collect::<Vec<_>>());
    let default_config = default_template_token_config();
    run_template_directory_session_with_default_registry_to_directory(
        resolved.mode,
        &resolved.template_root,
        &resolved.destination_root,
        &resolved.context,
        resolved.default_strategy,
        &resolved.overrides,
        &resolved.replacements,
        allowed.as_deref(),
        resolved.config.as_ref().unwrap_or(&default_config),
    )
}

fn normalize_session_mode(mode: DirectorySessionMode) -> DirectorySessionMode {
    match mode {
        DirectorySessionMode::Apply | DirectorySessionMode::Reapply => mode,
        DirectorySessionMode::Plan => DirectorySessionMode::Plan,
    }
}

pub fn report_template_directory_session_options_configuration(
    options: &DirectorySessionOptions,
) -> SessionDiagnosticsReport {
    let mut diagnostics = Vec::new();
    if options.destination_root.as_os_str().is_empty() {
        diagnostics.push(SessionDiagnostic {
            severity: ast_merge::DiagnosticSeverity::Error,
            category: ast_merge::DiagnosticCategory::ConfigurationError,
            reason: "missing_destination_root".to_string(),
            path: None,
            family: None,
            message: "missing destination_root for template session".to_string(),
        });
    }
    if options.template_root.as_os_str().is_empty() {
        diagnostics.push(SessionDiagnostic {
            severity: ast_merge::DiagnosticSeverity::Error,
            category: ast_merge::DiagnosticCategory::ConfigurationError,
            reason: "missing_template_root".to_string(),
            path: None,
            family: None,
            message: "missing template_root for template session".to_string(),
        });
    }
    diagnostics.sort_by(|a, b| a.reason.cmp(&b.reason));
    SessionDiagnosticsReport {
        mode: normalize_session_mode(options.mode),
        ready: diagnostics.is_empty(),
        diagnostics,
    }
}

pub fn report_template_directory_session_profile_configuration(
    profiles: &HashMap<String, DirectorySessionProfile>,
    profile_name: &str,
    overrides: &DirectorySessionOptions,
) -> SessionDiagnosticsReport {
    let mut report = report_template_directory_session_options_configuration(overrides);
    if let Some(profile) = profiles.get(profile_name) {
        report.mode = normalize_session_mode(match overrides.mode {
            DirectorySessionMode::Plan if !matches!(profile.mode, DirectorySessionMode::Plan) => {
                profile.mode
            }
            _ => overrides.mode,
        });
    } else {
        report.diagnostics.push(SessionDiagnostic {
            severity: ast_merge::DiagnosticSeverity::Error,
            category: ast_merge::DiagnosticCategory::ConfigurationError,
            reason: "missing_profile".to_string(),
            path: None,
            family: None,
            message: format!("unknown template session profile: {profile_name}"),
        });
    }
    report.diagnostics.sort_by(|a, b| a.reason.cmp(&b.reason));
    report.ready = report.diagnostics.is_empty();
    report
}

pub fn report_template_directory_session_options_request(
    options: &DirectorySessionOptions,
) -> SessionRequestReport {
    let configuration = report_template_directory_session_options_configuration(options);
    SessionRequestReport {
        request_kind: "options".to_string(),
        profile_name: None,
        mode: configuration.mode,
        ready: configuration.ready,
        diagnostics: configuration.diagnostics,
        resolved_options: configuration.ready.then(|| options.clone()),
    }
}

pub fn report_template_directory_session_profile_request(
    profiles: &HashMap<String, DirectorySessionProfile>,
    profile_name: &str,
    overrides: &DirectorySessionOptions,
) -> SessionRequestReport {
    let configuration =
        report_template_directory_session_profile_configuration(profiles, profile_name, overrides);
    let resolved_options = if configuration.ready {
        resolve_template_directory_session_options(profiles, profile_name, overrides)
    } else {
        None
    };
    SessionRequestReport {
        request_kind: "profile".to_string(),
        profile_name: Some(profile_name.to_string()),
        mode: configuration.mode,
        ready: configuration.ready,
        diagnostics: configuration.diagnostics,
        resolved_options,
    }
}

fn report_template_directory_session_configuration_outcome(
    mode: DirectorySessionMode,
    diagnostics: SessionDiagnosticsReport,
) -> AnySessionOutcomeReport {
    AnySessionOutcomeReport::Plan(report_template_directory_session_outcome(
        report_template_directory_session(mode, &[], None),
        SessionStatusReport {
            mode,
            ready: false,
            missing_families: Vec::new(),
            blocked_paths: Vec::new(),
            planned_write_count: 0,
            written_count: 0,
        },
        diagnostics,
    ))
}

pub fn run_template_directory_session_request(
    request: &SessionRequestReport,
) -> std::io::Result<AnySessionOutcomeReport> {
    if !request.ready {
        return Ok(report_template_directory_session_configuration_outcome(
            request.mode,
            SessionDiagnosticsReport {
                mode: request.mode,
                ready: request.ready,
                diagnostics: request.diagnostics.clone(),
            },
        ));
    }
    let options = request
        .resolved_options
        .clone()
        .expect("ready session request should include resolved options");
    run_template_directory_session_with_options(&options)
}

pub fn run_template_directory_session_runner_request(
    request: &SessionRunnerRequest,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<AnySessionOutcomeReport> {
    if request.request_kind == "profile" {
        let report = report_template_directory_session_profile_request(
            profiles,
            request.profile_name.as_deref().unwrap_or(""),
            &decode_session_runner_options(request.overrides.as_ref()),
        );
        return run_template_directory_session_request(&report);
    }
    let report = report_template_directory_session_options_request(&decode_session_runner_options(
        request.options.as_ref(),
    ));
    run_template_directory_session_request(&report)
}

pub fn report_template_directory_session_runner_input(
    input: &SessionRunnerInput,
) -> SessionRunnerRequest {
    if input.request_kind == "profile" {
        SessionRunnerRequest {
            request_kind: input.request_kind.clone(),
            profile_name: input.profile_name.clone(),
            options: None,
            overrides: Some(session_runner_input_overrides_value(input)),
        }
    } else {
        SessionRunnerRequest {
            request_kind: input.request_kind.clone(),
            profile_name: None,
            options: Some(session_runner_input_options_value(input)),
            overrides: None,
        }
    }
}

pub fn report_template_directory_session_runner_payload(
    payload: &SessionRunnerPayload,
) -> SessionRunnerInput {
    let request_kind = if payload.request_kind.is_empty() {
        if payload.profile_name.is_some() || payload.default_profile_name.is_some() {
            "profile".to_string()
        } else {
            "options".to_string()
        }
    } else {
        payload.request_kind.clone()
    };
    SessionRunnerInput {
        request_kind,
        profile_name: payload.profile_name.clone().or_else(|| payload.default_profile_name.clone()),
        mode: payload.mode,
        template_root: payload.template_root.clone(),
        destination_root: payload.destination_root.clone(),
        context: payload.context.clone(),
        default_strategy: if payload.default_strategy == default_template_strategy() {
            default_template_strategy()
        } else {
            payload.default_strategy
        },
        overrides: payload.overrides.clone(),
        replacements: payload.replacements.clone(),
        allowed_families: payload.allowed_families.clone(),
    }
}

pub fn run_template_directory_session_runner_payload(
    payload: &SessionRunnerPayload,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<AnySessionOutcomeReport> {
    let input = report_template_directory_session_runner_payload(payload);
    let request = report_template_directory_session_runner_input(&input);
    run_template_directory_session_runner_request(&request, profiles)
}

pub fn run_template_directory_session_entrypoint(
    entrypoint: &SessionEntrypoint,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<AnySessionOutcomeReport> {
    if let Some(payload) = &entrypoint.payload {
        return run_template_directory_session_runner_payload(payload, profiles);
    }
    if let Some(request) = &entrypoint.request {
        return run_template_directory_session_runner_request(request, profiles);
    }
    Ok(report_template_directory_session_configuration_outcome(
        DirectorySessionMode::Plan,
        SessionDiagnosticsReport {
            mode: DirectorySessionMode::Plan,
            ready: false,
            diagnostics: Vec::new(),
        },
    ))
}

pub fn report_template_directory_session_entrypoint(
    entrypoint: &SessionEntrypoint,
) -> SessionEntrypointReport {
    if let Some(payload) = &entrypoint.payload {
        return SessionEntrypointReport {
            source_kind: "payload".to_string(),
            runner_request: report_template_directory_session_runner_input(
                &report_template_directory_session_runner_payload(payload),
            ),
        };
    }
    if let Some(request) = &entrypoint.request {
        return SessionEntrypointReport {
            source_kind: "request".to_string(),
            runner_request: request.clone(),
        };
    }
    SessionEntrypointReport {
        source_kind: String::new(),
        runner_request: SessionRunnerRequest {
            request_kind: String::new(),
            profile_name: None,
            options: None,
            overrides: None,
        },
    }
}

pub fn report_template_directory_session_resolution(
    entrypoint: &SessionEntrypoint,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> SessionResolutionReport {
    let entrypoint_report = report_template_directory_session_entrypoint(entrypoint);
    SessionResolutionReport {
        source_kind: entrypoint_report.source_kind.clone(),
        session_request: report_session_request_from_runner_request(
            &entrypoint_report.runner_request,
            profiles,
        ),
        runner_request: entrypoint_report.runner_request,
    }
}

fn report_session_request_from_runner_request(
    request: &SessionRunnerRequest,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> SessionRequestReport {
    if request.request_kind == "profile" {
        return report_template_directory_session_profile_request(
            profiles,
            request.profile_name.as_deref().unwrap_or(""),
            &decode_session_runner_options(request.overrides.as_ref()),
        );
    }
    report_template_directory_session_options_request(&decode_session_runner_options(
        request.options.as_ref(),
    ))
}

pub fn report_template_directory_session_inspection(
    entrypoint: &SessionEntrypoint,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<SessionInspectionReport> {
    let entrypoint_report = report_template_directory_session_entrypoint(entrypoint);
    let session_resolution = report_template_directory_session_resolution(entrypoint, profiles);
    if !session_resolution.session_request.ready
        || session_resolution.session_request.resolved_options.is_none()
    {
        let blocked_mode = session_resolution.session_request.mode;
        let blocked_diagnostics = session_resolution.session_request.diagnostics.clone();
        return Ok(SessionInspectionReport {
            entrypoint_report,
            session_resolution,
            adapter_capabilities: AdapterCapabilityReport {
                required_families: Vec::new(),
                adapter_families: Vec::new(),
                missing_families: Vec::new(),
                ready: false,
            },
            status: SessionStatusReport {
                mode: blocked_mode,
                ready: false,
                missing_families: Vec::new(),
                blocked_paths: Vec::new(),
                planned_write_count: 0,
                written_count: 0,
            },
            diagnostics: SessionDiagnosticsReport {
                mode: blocked_mode,
                ready: false,
                diagnostics: blocked_diagnostics,
            },
        });
    }

    let resolved = session_resolution
        .session_request
        .resolved_options
        .clone()
        .expect("ready session request should include resolved options");
    let config = resolved.config.clone().unwrap_or_else(default_template_token_config);
    let allowed_family_refs = resolved
        .allowed_families
        .as_ref()
        .map(|families| families.iter().map(String::as_str).collect::<Vec<_>>());
    let adapter_capabilities = report_default_adapter_capabilities_from_directories(
        resolved.template_root.as_path(),
        resolved.destination_root.as_path(),
        &resolved.context,
        resolved.default_strategy,
        &resolved.overrides,
        &resolved.replacements,
        allowed_family_refs.as_deref(),
        &config,
    )?;
    let session_report = plan_template_directory_session_from_directories(
        resolved.template_root.as_path(),
        resolved.destination_root.as_path(),
        &resolved.context,
        resolved.default_strategy,
        &resolved.overrides,
        &resolved.replacements,
        &config,
    )?;
    let status =
        report_template_directory_session_status(&report_template_directory_session_envelope(
            session_report.clone(),
            adapter_capabilities.clone(),
        ));
    let diagnostics = plan_template_directory_session_diagnostics_from_directories(
        resolved.template_root.as_path(),
        resolved.destination_root.as_path(),
        &resolved.context,
        resolved.default_strategy,
        &resolved.overrides,
        &resolved.replacements,
        allowed_family_refs.as_deref(),
        &config,
    )?;

    Ok(SessionInspectionReport {
        entrypoint_report,
        session_resolution,
        adapter_capabilities,
        status,
        diagnostics,
    })
}

pub fn run_template_directory_session_dispatch(
    operation: &str,
    entrypoint: &SessionEntrypoint,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<SessionDispatchReport> {
    match operation {
        "inspect" => Ok(SessionDispatchReport {
            operation: operation.to_string(),
            inspection: Some(report_template_directory_session_inspection(entrypoint, profiles)?),
            outcome: None,
        }),
        "run" => Ok(SessionDispatchReport {
            operation: operation.to_string(),
            inspection: None,
            outcome: Some(run_template_directory_session_entrypoint(entrypoint, profiles)?),
        }),
        _ => Err(std::io::Error::other(format!(
            "unsupported template directory session operation: {operation}"
        ))),
    }
}

pub fn run_template_directory_session_command(
    command: &SessionCommand,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<SessionDispatchReport> {
    run_template_directory_session_dispatch(
        &command.operation,
        &SessionEntrypoint { payload: command.payload.clone(), request: command.request.clone() },
        profiles,
    )
}

pub fn run_template_directory_session_command_payload(
    command: &SessionCommandPayload,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<SessionDispatchReport> {
    run_template_directory_session_command(
        &SessionCommand {
            operation: command.operation.clone(),
            payload: Some(SessionRunnerPayload {
                request_kind: command.request_kind.clone(),
                default_profile_name: command.default_profile_name.clone(),
                profile_name: command.profile_name.clone(),
                mode: command.mode,
                template_root: command.template_root.clone(),
                destination_root: command.destination_root.clone(),
                context: command.context.clone(),
                default_strategy: command.default_strategy,
                overrides: command.overrides.clone(),
                replacements: command.replacements.clone(),
                allowed_families: command.allowed_families.clone(),
            }),
            request: None,
        },
        profiles,
    )
}

pub fn run_template_directory_session(
    invocation: &SessionInvocation,
    profiles: &HashMap<String, DirectorySessionProfile>,
) -> std::io::Result<SessionDispatchReport> {
    if invocation.payload.is_some() || invocation.request.is_some() {
        return run_template_directory_session_command(
            &SessionCommand {
                operation: invocation.operation.clone(),
                payload: invocation.payload.clone(),
                request: invocation.request.clone(),
            },
            profiles,
        );
    }

    run_template_directory_session_command_payload(
        &SessionCommandPayload {
            operation: invocation.operation.clone(),
            request_kind: invocation.request_kind.clone(),
            default_profile_name: invocation.default_profile_name.clone(),
            profile_name: invocation.profile_name.clone(),
            mode: invocation.mode.unwrap_or(DirectorySessionMode::Plan),
            template_root: invocation.template_root.clone(),
            destination_root: invocation.destination_root.clone(),
            context: invocation.context.clone(),
            default_strategy: invocation.default_strategy,
            overrides: invocation.overrides.clone(),
            replacements: invocation.replacements.clone(),
            allowed_families: invocation.allowed_families.clone(),
        },
        profiles,
    )
}

fn session_runner_input_options_value(input: &SessionRunnerInput) -> Value {
    let mut options = Map::new();
    options.insert(
        "mode".to_string(),
        serde_json::to_value(input.mode).expect("mode should serialize"),
    );
    options.insert("template_root".to_string(), Value::String(input.template_root.clone()));
    options.insert("destination_root".to_string(), Value::String(input.destination_root.clone()));
    options.insert(
        "context".to_string(),
        serde_json::to_value(&input.context).expect("context should serialize"),
    );
    options.insert(
        "default_strategy".to_string(),
        serde_json::to_value(if input.default_strategy == default_template_strategy() {
            TemplateStrategy::Merge
        } else {
            input.default_strategy
        })
        .expect("strategy should serialize"),
    );
    options.insert(
        "overrides".to_string(),
        serde_json::to_value(&input.overrides).expect("overrides should serialize"),
    );
    options.insert(
        "replacements".to_string(),
        serde_json::to_value(&input.replacements).expect("replacements should serialize"),
    );
    options.insert(
        "allowed_families".to_string(),
        serde_json::to_value(&input.allowed_families).expect("families should serialize"),
    );
    Value::Object(options)
}

fn session_runner_input_overrides_value(input: &SessionRunnerInput) -> Value {
    let mut overrides = Map::new();
    overrides.insert(
        "mode".to_string(),
        serde_json::to_value(input.mode).expect("mode should serialize"),
    );
    overrides.insert("template_root".to_string(), Value::String(input.template_root.clone()));
    overrides.insert("destination_root".to_string(), Value::String(input.destination_root.clone()));
    if input.context != TemplateDestinationContext::default() {
        overrides.insert(
            "context".to_string(),
            serde_json::to_value(&input.context).expect("context should serialize"),
        );
    }
    if input.default_strategy != default_template_strategy() {
        overrides.insert(
            "default_strategy".to_string(),
            serde_json::to_value(input.default_strategy).expect("strategy should serialize"),
        );
    }
    if !input.overrides.is_empty() {
        overrides.insert(
            "overrides".to_string(),
            serde_json::to_value(&input.overrides).expect("overrides should serialize"),
        );
    }
    if !input.replacements.is_empty() {
        overrides.insert(
            "replacements".to_string(),
            serde_json::to_value(&input.replacements).expect("replacements should serialize"),
        );
    }
    if let Some(allowed_families) = &input.allowed_families {
        overrides.insert(
            "allowed_families".to_string(),
            serde_json::to_value(allowed_families).expect("families should serialize"),
        );
    }
    Value::Object(overrides)
}

fn decode_session_runner_options(value: Option<&Value>) -> DirectorySessionOptions {
    let mut options = DirectorySessionOptions::default();
    if let Some(Value::Object(section)) = value {
        if let Some(mode) = section.get("mode") {
            options.mode = serde_json::from_value(mode.clone()).expect("mode should deserialize");
        }
        if let Some(template_root) = section.get("template_root").and_then(Value::as_str) {
            options.template_root = PathBuf::from(template_root);
        }
        if let Some(destination_root) = section.get("destination_root").and_then(Value::as_str) {
            options.destination_root = PathBuf::from(destination_root);
        }
        if let Some(context) = section.get("context") {
            options.context =
                serde_json::from_value(context.clone()).expect("context should deserialize");
        }
        if let Some(default_strategy) = section.get("default_strategy") {
            options.default_strategy = serde_json::from_value(default_strategy.clone())
                .expect("strategy should deserialize");
        }
        if let Some(overrides) = section.get("overrides") {
            options.overrides =
                serde_json::from_value(overrides.clone()).expect("overrides should deserialize");
        }
        if let Some(replacements) = section.get("replacements") {
            options.replacements = serde_json::from_value(replacements.clone())
                .expect("replacements should deserialize");
        }
        if let Some(allowed_families) = section.get("allowed_families") {
            options.allowed_families = serde_json::from_value(allowed_families.clone())
                .expect("families should deserialize");
        }
    }
    options
}

fn default_template_strategy() -> TemplateStrategy {
    TemplateStrategy::Merge
}

pub fn resolve_template_directory_session_options(
    profiles: &HashMap<String, DirectorySessionProfile>,
    profile_name: &str,
    overrides: &DirectorySessionOptions,
) -> Option<DirectorySessionOptions> {
    let profile = profiles.get(profile_name)?;
    Some(DirectorySessionOptions {
        mode: if matches!(overrides.mode, DirectorySessionMode::Plan)
            && !matches!(profile.mode, DirectorySessionMode::Plan)
        {
            profile.mode
        } else {
            overrides.mode
        },
        template_root: overrides.template_root.clone(),
        destination_root: overrides.destination_root.clone(),
        context: if overrides.context == TemplateDestinationContext::default() {
            profile.context.clone()
        } else {
            overrides.context.clone()
        },
        default_strategy: if overrides.default_strategy == TemplateStrategy::Merge
            && profile.default_strategy != TemplateStrategy::Merge
        {
            profile.default_strategy
        } else {
            overrides.default_strategy
        },
        overrides: if overrides.overrides.is_empty() {
            profile.overrides.clone()
        } else {
            overrides.overrides.clone()
        },
        replacements: if overrides.replacements.is_empty() {
            profile.replacements.clone()
        } else {
            overrides.replacements.clone()
        },
        allowed_families: overrides
            .allowed_families
            .clone()
            .or_else(|| profile.allowed_families.clone()),
        config: overrides.config.clone().or_else(|| profile.config.clone()),
    })
}

pub fn run_template_directory_session_with_profile(
    profiles: &HashMap<String, DirectorySessionProfile>,
    profile_name: &str,
    overrides: &DirectorySessionOptions,
) -> std::io::Result<AnySessionOutcomeReport> {
    let request =
        report_template_directory_session_profile_request(profiles, profile_name, overrides);
    if !request.ready {
        return Ok(report_template_directory_session_configuration_outcome(
            request.mode,
            SessionDiagnosticsReport {
                mode: request.mode,
                ready: request.ready,
                diagnostics: request.diagnostics,
            },
        ));
    }
    let options = request.resolved_options.expect("ready profile request should resolve options");
    run_template_directory_session_with_options(&options)
}
