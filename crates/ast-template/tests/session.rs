use ast_merge::{
    TemplateDestinationContext, TemplateExecutionPlanEntry, TemplateStrategy,
    TemplateStrategyOverride, TemplateTreeRunReport, TemplateTreeRunResult,
    apply_template_tree_execution_to_directory, default_template_token_config,
    read_relative_file_tree, report_template_tree_run, run_template_tree_execution,
    write_relative_file_tree,
};
use ast_template::{
    DirectorySessionOptions, DirectorySessionProfile, FamilyMergeAdapter,
    FamilyMergeAdapterRegistry, ReadmeFamilyPackage, ReadmeFamilySectionCommand,
    apply_readme_family_section, apply_readme_family_sections_to_package_directories,
    apply_template_directory_session_diagnostics_with_default_registry_to_directory,
    apply_template_directory_session_envelope_with_default_registry_to_directory,
    apply_template_directory_session_outcome_with_default_registry_to_directory,
    apply_template_directory_session_to_directory,
    apply_template_directory_session_with_default_registry_to_directory,
    apply_template_directory_session_with_registry_to_directory, import_session_command_envelope,
    import_session_command_payload_envelope, import_session_diagnostics_envelope,
    import_session_entrypoint_envelope, import_session_inspection_envelope,
    import_session_invocation_envelope, import_session_outcome_envelope,
    import_session_request_envelope, import_session_runner_payload_envelope,
    import_session_runner_request_envelope, import_session_status_envelope,
    plan_template_directory_session_diagnostics_from_directories,
    plan_template_directory_session_envelope_from_directories,
    plan_template_directory_session_from_directories,
    plan_template_directory_session_outcome_from_directories, readme_family_language_aliases,
    readme_family_token_values, reapply_template_directory_session_to_directory,
    render_readme_family_section, report_adapter_capabilities_from_directories,
    report_default_adapter_capabilities_from_directories,
    report_template_directory_session_entrypoint, report_template_directory_session_inspection,
    report_template_directory_session_options_configuration,
    report_template_directory_session_options_request,
    report_template_directory_session_profile_configuration,
    report_template_directory_session_profile_request,
    report_template_directory_session_resolution, report_template_directory_session_runner_input,
    report_template_directory_session_runner_payload, report_template_directory_session_status,
    run_readme_family_section_command, run_template_directory_session,
    run_template_directory_session_command, run_template_directory_session_command_payload,
    run_template_directory_session_dispatch, run_template_directory_session_entrypoint,
    run_template_directory_session_request, run_template_directory_session_runner_payload,
    run_template_directory_session_runner_request,
    run_template_directory_session_with_default_registry_to_directory,
    run_template_directory_session_with_options, run_template_directory_session_with_profile,
    session_command_envelope, session_command_payload_envelope, session_diagnostics_envelope,
    session_entrypoint_envelope, session_inspection_envelope, session_invocation_envelope,
    session_outcome_envelope, session_request_envelope, session_runner_payload_envelope,
    session_runner_request_envelope, session_status_envelope,
};
use markdown_merge::{MarkdownDialect, merge_markdown};
use ruby_merge::{RubyDialect, merge_ruby};
use serde_json::Value;
use std::{collections::HashMap, fs, path::PathBuf};
use toml_merge::{TomlDialect, merge_toml};

#[test]
fn conforms_to_readme_family_section_template_contract_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-738-readme-family-section-template-contract/readme-family-section-template-contract.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let language_order =
        serde_json::from_value::<Vec<String>>(fixture["canonical_language_order"].clone())
            .expect("language order should deserialize");

    for test_case in fixture["alias_derivation_cases"].as_array().expect("cases should be an array")
    {
        let aliases = readme_family_language_aliases(
            test_case["self"].as_str().expect("self should be a string"),
            &language_order,
        );
        let expected_aliases = serde_json::from_value::<HashMap<String, String>>(
            test_case["expected_aliases"].clone(),
        )
        .expect("expected aliases should deserialize");
        for (key, expected) in expected_aliases {
            assert_eq!(aliases.get(&key), Some(&expected), "unexpected alias {key}");
        }
        let expected_alternative_ids =
            serde_json::from_value::<Vec<String>>(test_case["expected_alternative_ids"].clone())
                .expect("expected alternatives should deserialize");
        let actual_alternative_ids = vec![
            aliases["IMP_LANG1_ID"].clone(),
            aliases["IMP_LANG2_ID"].clone(),
            aliases["IMP_LANG3_ID"].clone(),
        ];
        assert_eq!(actual_alternative_ids, expected_alternative_ids);
    }

    let metadata_case =
        fixture["metadata_case"].as_object().expect("metadata case should be an object");
    let family = metadata_case["family"].as_object().expect("family should be an object");
    let token_values = readme_family_token_values(family);
    let expected_token_values = serde_json::from_value::<HashMap<String, String>>(
        metadata_case["expected_token_values"].clone(),
    )
    .expect("expected token values should deserialize");
    for (key, expected) in expected_token_values {
        assert_eq!(token_values.get(&key), Some(&expected), "unexpected token {key}");
    }
    let actual_rendered = render_readme_family_section(
        fixture["template_partial"].as_str().expect("template partial should be a string"),
        family,
        &default_template_token_config(),
    );
    assert_eq!(
        actual_rendered,
        fixture["expected_rendered_partial"]
            .as_str()
            .expect("expected rendered partial should be a string")
    );

    let package_metadata =
        metadata_case["package"].as_object().expect("package should be an object");
    for test_case in fixture["readme_application_cases"]
        .as_array()
        .expect("application cases should be an array")
    {
        let actual = apply_readme_family_section(
            fixture["template_partial"].as_str().expect("template partial should be a string"),
            package_metadata,
            family,
            test_case["destination_content"].as_str(),
            &default_template_token_config(),
        );
        assert_eq!(
            actual.content,
            test_case["expected_content"].as_str().expect("expected content should be a string"),
            "unexpected content for {}",
            test_case["label"].as_str().unwrap_or_default()
        );
        assert_eq!(
            actual.changed,
            test_case["changed"].as_bool().expect("changed should be a bool"),
            "unexpected changed flag for {}",
            test_case["label"].as_str().unwrap_or_default()
        );
    }

    let package_directory_case = fixture["package_directory_case"]
        .as_object()
        .expect("package directory case should be an object");
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/readme-family-packages");
    let _ = fs::remove_dir_all(&temp_root);
    let packages = package_directory_case["packages"]
        .as_array()
        .expect("packages should be an array")
        .iter()
        .map(|package_case| {
            let readme_path =
                package_case["readme_path"].as_str().expect("readme path should be a string");
            if let Some(initial_content) = package_case["initial_content"].as_str() {
                let full_path = readme_path
                    .split('/')
                    .fold(temp_root.clone(), |path, segment| path.join(segment));
                fs::create_dir_all(full_path.parent().expect("README should have parent"))
                    .expect("README parent should be created");
                fs::write(&full_path, initial_content).expect("initial README should be written");
            }
            ReadmeFamilyPackage {
                id: package_case["id"].as_str().expect("id should be a string").to_string(),
                readme_path: readme_path.to_string(),
                package: package_case["package"]
                    .as_object()
                    .expect("package should be an object")
                    .clone(),
                family: package_case["family"]
                    .as_object()
                    .expect("family should be an object")
                    .clone(),
            }
        })
        .collect::<Vec<_>>();
    let report = apply_readme_family_sections_to_package_directories(
        &temp_root,
        fixture["template_partial"].as_str().expect("template partial should be a string"),
        &packages,
        &default_template_token_config(),
    )
    .expect("package directory sync should succeed");
    assert_eq!(
        serde_json::to_value(report).expect("report should serialize"),
        package_directory_case["expected_report"]
    );
    let command_report = run_readme_family_section_command(
        &ReadmeFamilySectionCommand {
            profile_name: "update-readme-family-section".to_string(),
            mode: ast_template::DirectorySessionMode::Plan,
            root: temp_root.clone(),
            template_partial: fixture["template_partial"]
                .as_str()
                .expect("template partial should be a string")
                .to_string(),
            packages: packages.clone(),
        },
        &default_template_token_config(),
    )
    .expect("README family section command should plan");
    assert_eq!(command_report.profile_name, "update-readme-family-section");
    assert_eq!(command_report.mode, ast_template::DirectorySessionMode::Plan);
    assert_eq!(command_report.runner.changed_count, 0);
    for package_case in
        package_directory_case["packages"].as_array().expect("packages should be an array")
    {
        let readme_path = package_case["readme_path"]
            .as_str()
            .expect("readme path should be a string")
            .split('/')
            .fold(temp_root.clone(), |path, segment| path.join(segment));
        let actual = fs::read_to_string(readme_path).expect("synced README should be readable");
        assert_eq!(
            actual,
            package_case["expected_content"].as_str().expect("expected content should be a string")
        );
    }
    let _ = fs::remove_dir_all(&temp_root);
}

#[test]
fn conforms_to_mini_template_tree_family_merge_callback_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-345-mini-template-tree-family-merge-callback/mini-template-tree-family-merge-callback.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let template_contents = read_relative_file_tree(&fixture_root.join("template"))
        .expect("template tree should be readable");
    let destination_contents = read_relative_file_tree(&fixture_root.join("destination"))
        .expect("destination tree should be readable");
    let mut template_source_paths = template_contents.keys().cloned().collect::<Vec<_>>();
    template_source_paths.sort();

    let actual = run_template_tree_execution(
        &template_source_paths,
        &template_contents,
        &destination_contents,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        multi_family_merge_callback,
        &default_template_token_config(),
    );
    let expected = serde_json::from_value::<TemplateTreeRunResult>(fixture["expected"].clone())
        .expect("expected should deserialize");

    assert_eq!(actual, expected);
}

#[test]
fn conforms_to_mini_template_tree_multi_family_merge_callback_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-346-mini-template-tree-multi-family-merge-callback/mini-template-tree-multi-family-merge-callback.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let template_contents = read_relative_file_tree(&fixture_root.join("template"))
        .expect("template tree should be readable");
    let destination_contents = read_relative_file_tree(&fixture_root.join("destination"))
        .expect("destination tree should be readable");
    let mut template_source_paths = template_contents.keys().cloned().collect::<Vec<_>>();
    template_source_paths.sort();

    let actual = run_template_tree_execution(
        &template_source_paths,
        &template_contents,
        &destination_contents,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        multi_family_merge_callback,
        &default_template_token_config(),
    );
    let mut expected = serde_json::from_value::<TemplateTreeRunResult>(fixture["expected"].clone())
        .expect("expected should deserialize");

    expected.apply_result.result_files.insert(
        "lib/greeter.rb".to_owned(),
        fixture["recursive_ruby_output"].as_str().unwrap().to_owned(),
    );
    assert_eq!(actual, expected);
}

#[test]
fn conforms_to_mini_template_tree_directory_apply_convergence_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-349-mini-template-tree-directory-apply-convergence/mini-template-tree-directory-apply-convergence.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/directory-apply-convergence");
    let destination_root = temp_root.join("destination");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &destination_root,
        &read_relative_file_tree(&fixture_root.join("destination"))
            .expect("destination tree should be readable"),
    )
    .expect("destination tree should be writable");

    let context = serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
        .expect("context should deserialize");
    let default_strategy =
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize");
    let overrides =
        serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize");
    let replacements =
        serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize");

    let first_run = apply_template_tree_execution_to_directory(
        &fixture_root.join("template"),
        &destination_root,
        &context,
        default_strategy,
        &overrides,
        &replacements,
        multi_family_merge_callback,
        &default_template_token_config(),
    )
    .expect("first directory apply should succeed");
    let first_actual = report_template_tree_run(&first_run);
    let first_expected =
        serde_json::from_value::<TemplateTreeRunReport>(fixture["expected_first_report"].clone())
            .expect("expected_first_report should deserialize");
    assert_eq!(first_actual, first_expected);

    let actual_files =
        read_relative_file_tree(&destination_root).expect("applied destination should be readable");
    let mut expected_files = serde_json::from_value::<HashMap<String, String>>(
        fixture["expected_destination_files"].clone(),
    )
    .expect("expected_destination_files should deserialize");
    expected_files.insert(
        "lib/greeter.rb".to_owned(),
        fixture["recursive_ruby_output"].as_str().unwrap().to_owned(),
    );
    assert_eq!(actual_files, expected_files);

    let second_run = apply_template_tree_execution_to_directory(
        &fixture_root.join("template"),
        &destination_root,
        &context,
        default_strategy,
        &overrides,
        &replacements,
        multi_family_merge_callback,
        &default_template_token_config(),
    )
    .expect("second directory apply should succeed");
    let second_actual = report_template_tree_run(&second_run);
    let second_expected =
        serde_json::from_value::<TemplateTreeRunReport>(fixture["expected_second_report"].clone())
            .expect("expected_second_report should deserialize");
    assert_eq!(second_actual, second_expected);

    fs::remove_dir_all(temp_root).expect("temp dir should be removable");
}

#[test]
fn conforms_to_template_directory_session_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-353-template-directory-session-report/template-directory-session-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let dry_run = fixture["dry_run"].clone();
    let dry_run_report = plan_template_directory_session_from_directories(
        &fixture_root.join("dry-run/template"),
        &fixture_root.join("dry-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(dry_run["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(dry_run["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(dry_run["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(dry_run["replacements"].clone())
            .expect("replacements should deserialize"),
        &default_template_token_config(),
    )
    .expect("dry-run session should succeed");
    assert_eq!(
        serde_json::to_value(dry_run_report).expect("report should serialize"),
        dry_run["expected"]
    );

    let temp_root = repo_root().join("rust/crates/ast-template/tmp/session");
    let _ = fs::remove_dir_all(&temp_root);
    let apply_source_root = fixture_root.join("apply-run/destination");
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&apply_source_root).expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let apply_run = fixture["apply_run"].clone();
    let apply_report = apply_template_directory_session_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(apply_run["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(apply_run["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(apply_run["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(apply_run["replacements"].clone())
            .expect("replacements should deserialize"),
        multi_family_merge_callback,
        &default_template_token_config(),
    )
    .expect("apply session should succeed");
    assert_eq!(
        serde_json::to_value(apply_report).expect("report should serialize"),
        apply_run["expected"]
    );

    let reapply_run = fixture["reapply_run"].clone();
    let reapply_report = reapply_template_directory_session_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(reapply_run["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(reapply_run["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(reapply_run["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(reapply_run["replacements"].clone())
            .expect("replacements should deserialize"),
        multi_family_merge_callback,
        &default_template_token_config(),
    )
    .expect("reapply session should succeed");
    assert_eq!(
        serde_json::to_value(reapply_report).expect("report should serialize"),
        reapply_run["expected"]
    );

    fs::remove_dir_all(temp_root).expect("temp dir should be removable");
}

#[test]
fn conforms_to_template_directory_adapter_registry_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-354-template-directory-adapter-registry-report/template-directory-adapter-registry-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let full_registry = HashMap::from([
        ("markdown".to_string(), markdown_adapter as FamilyMergeAdapter),
        ("ruby".to_string(), ruby_adapter as FamilyMergeAdapter),
        ("toml".to_string(), toml_adapter as FamilyMergeAdapter),
    ]);
    let partial_registry = HashMap::from([
        ("markdown".to_string(), markdown_adapter as FamilyMergeAdapter),
        ("toml".to_string(), toml_adapter as FamilyMergeAdapter),
    ]);

    assert_registry_fixture_case(&fixture["full_registry"], fixture_root, &full_registry);
    assert_registry_fixture_case(&fixture["partial_registry"], fixture_root, &partial_registry);
}

#[test]
fn conforms_to_template_directory_default_adapter_discovery_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-355-template-directory-default-adapter-discovery-report/template-directory-default-adapter-discovery-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    assert_default_discovery_fixture_case(&fixture["default_discovery"], fixture_root);
    assert_default_discovery_fixture_case(&fixture["filtered_discovery"], fixture_root);
}

#[test]
fn conforms_to_template_directory_adapter_capability_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-356-template-directory-adapter-capability-report/template-directory-adapter-capability-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let full_registry = HashMap::from([
        ("markdown".to_string(), markdown_adapter as FamilyMergeAdapter),
        ("ruby".to_string(), ruby_adapter as FamilyMergeAdapter),
        ("toml".to_string(), toml_adapter as FamilyMergeAdapter),
    ]);
    let partial_registry = HashMap::from([
        ("markdown".to_string(), markdown_adapter as FamilyMergeAdapter),
        ("toml".to_string(), toml_adapter as FamilyMergeAdapter),
    ]);

    assert_capability_fixture_case(&fixture["full_registry"], fixture_root, &full_registry);
    assert_capability_fixture_case(&fixture["partial_registry"], fixture_root, &partial_registry);
    assert_default_capability_fixture_case(&fixture["filtered_discovery"], fixture_root);
}

#[test]
fn conforms_to_template_directory_session_envelope_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-357-template-directory-session-envelope-report/template-directory-session-envelope-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let dry_run_actual = plan_template_directory_session_envelope_from_directories(
        &fixture_root.join("dry-run/template"),
        &fixture_root.join("dry-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(
            fixture["dry_run"]["context"].clone(),
        )
        .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["dry_run"]["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(
            fixture["dry_run"]["overrides"].clone(),
        )
        .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(
            fixture["dry_run"]["replacements"].clone(),
        )
        .expect("replacements should deserialize"),
        None,
        &default_template_token_config(),
    )
    .expect("dry-run envelope should succeed");
    assert_eq!(
        serde_json::to_value(dry_run_actual).expect("report should serialize"),
        fixture["dry_run"]["expected"]
    );

    assert_session_envelope_apply_case(&fixture["apply_run"], fixture_root);
    assert_session_envelope_apply_case(&fixture["filtered_discovery"], fixture_root);
}

#[test]
fn conforms_to_template_directory_session_status_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-358-template-directory-session-status-report/template-directory-session-status-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let dry_run_actual = plan_template_directory_session_envelope_from_directories(
        &fixture_root.join("dry-run/template"),
        &fixture_root.join("dry-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(
            fixture["dry_run"]["context"].clone(),
        )
        .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["dry_run"]["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(
            fixture["dry_run"]["overrides"].clone(),
        )
        .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(
            fixture["dry_run"]["replacements"].clone(),
        )
        .expect("replacements should deserialize"),
        None,
        &default_template_token_config(),
    )
    .expect("dry-run status should succeed");
    assert_eq!(
        serde_json::to_value(report_template_directory_session_status(&dry_run_actual))
            .expect("status should serialize"),
        fixture["dry_run"]["expected"]
    );

    assert_session_status_apply_case(&fixture["apply_run"], fixture_root);
    assert_session_status_apply_case(&fixture["filtered_discovery"], fixture_root);
}

#[test]
fn conforms_to_template_directory_session_diagnostics_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-359-template-directory-session-diagnostics-report/template-directory-session-diagnostics-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let dry_run_actual = plan_template_directory_session_diagnostics_from_directories(
        &fixture_root.join("dry-run/template"),
        &fixture_root.join("dry-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(
            fixture["dry_run"]["context"].clone(),
        )
        .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["dry_run"]["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(
            fixture["dry_run"]["overrides"].clone(),
        )
        .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(
            fixture["dry_run"]["replacements"].clone(),
        )
        .expect("replacements should deserialize"),
        None,
        &default_template_token_config(),
    )
    .expect("dry-run diagnostics should succeed");
    assert_eq!(
        serde_json::to_value(dry_run_actual).expect("report should serialize"),
        fixture["dry_run"]["expected"]
    );

    assert_session_diagnostics_apply_case(&fixture["apply_run"], fixture_root);
    assert_session_diagnostics_apply_case(&fixture["filtered_discovery"], fixture_root);
}

#[test]
fn conforms_to_template_directory_session_status_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-413-template-directory-session-status-transport-envelope/template-directory-session-status-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let status: ast_template::SessionStatusReport =
            serde_json::from_value(test_case["input"].clone()).expect("status should deserialize");
        let expected: ast_template::SessionStatusEnvelope =
            serde_json::from_value(test_case["expected_envelope"].clone())
                .expect("expected envelope should deserialize");

        assert_eq!(session_status_envelope(&status), expected);
        assert_eq!(import_session_status_envelope(&expected), Ok(status));
    }
}

#[test]
fn conforms_to_template_directory_session_diagnostics_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-416-template-directory-session-diagnostics-transport-envelope/template-directory-session-diagnostics-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let diagnostics: ast_template::SessionDiagnosticsReport =
            serde_json::from_value(test_case["input"].clone())
                .expect("diagnostics should deserialize");
        let expected: ast_template::SessionDiagnosticsEnvelope =
            serde_json::from_value(test_case["expected_envelope"].clone())
                .expect("expected envelope should deserialize");

        assert_eq!(session_diagnostics_envelope(&diagnostics), expected);
        assert_eq!(import_session_diagnostics_envelope(&expected), Ok(diagnostics));
    }
}

#[test]
fn conforms_to_template_directory_session_status_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-414-template-directory-session-status-transport-rejection/template-directory-session-status-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionStatusEnvelope =
            serde_json::from_value(test_case["envelope"].clone())
                .expect("envelope should deserialize");
        let expected: ast_template::SessionStatusTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_status_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_status_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-415-template-directory-session-status-envelope-application/template-directory-session-status-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionStatusEnvelope =
            serde_json::from_value(test_case["envelope"].clone())
                .expect("envelope should deserialize");
        let actual =
            import_session_status_envelope(&envelope).expect("envelope import should succeed");
        let expected: ast_template::SessionStatusReport =
            serde_json::from_value(test_case["expected"].clone())
                .expect("expected status should deserialize");
        assert_eq!(actual, expected);
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionStatusEnvelope =
            serde_json::from_value(test_case["envelope"].clone())
                .expect("envelope should deserialize");
        let expected: ast_template::SessionStatusTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_status_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_outcome_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-360-template-directory-session-outcome-report/template-directory-session-outcome-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let dry_run_actual = plan_template_directory_session_outcome_from_directories(
        &fixture_root.join("dry-run/template"),
        &fixture_root.join("dry-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(
            fixture["dry_run"]["context"].clone(),
        )
        .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["dry_run"]["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(
            fixture["dry_run"]["overrides"].clone(),
        )
        .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(
            fixture["dry_run"]["replacements"].clone(),
        )
        .expect("replacements should deserialize"),
        None,
        &default_template_token_config(),
    )
    .expect("dry-run outcome should succeed");
    assert_eq!(
        serde_json::to_value(dry_run_actual).expect("report should serialize"),
        fixture["dry_run"]["expected"]
    );

    assert_session_outcome_apply_case(&fixture["apply_run"], fixture_root);
    assert_session_outcome_apply_case(&fixture["filtered_discovery"], fixture_root);
}

#[test]
fn conforms_to_template_directory_session_outcome_transport_envelope_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-407-template-directory-session-outcome-transport-envelope/template-directory-session-outcome-envelope.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let outcome = decode_session_outcome_report(&test_case["input"]);
        let expected: ast_template::SessionOutcomeEnvelope =
            serde_json::from_value(test_case["expected_envelope"].clone())
                .expect("expected envelope should deserialize");

        assert_eq!(session_outcome_envelope(&outcome), expected);
        assert_eq!(import_session_outcome_envelope(&expected), Ok(outcome));
    }
}

#[test]
fn conforms_to_template_directory_session_outcome_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-408-template-directory-session-outcome-transport-rejection/template-directory-session-outcome-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionOutcomeEnvelope =
            serde_json::from_value(test_case["envelope"].clone())
                .expect("envelope should deserialize");
        let expected: ast_template::SessionOutcomeTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_outcome_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_outcome_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-409-template-directory-session-outcome-envelope-application/template-directory-session-outcome-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionOutcomeEnvelope =
            serde_json::from_value(test_case["envelope"].clone())
                .expect("envelope should deserialize");
        let outcome =
            import_session_outcome_envelope(&envelope).expect("envelope import should succeed");
        let expected = decode_session_outcome_report(&test_case["expected"]);
        assert_eq!(
            serde_json::to_value(outcome).expect("outcome should serialize"),
            serde_json::to_value(expected).expect("expected outcome should serialize")
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionOutcomeEnvelope =
            serde_json::from_value(test_case["envelope"].clone())
                .expect("envelope should deserialize");
        let expected: ast_template::SessionOutcomeTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_outcome_envelope(&envelope), Err(expected));
    }
}

fn decode_session_outcome_report(fixture: &Value) -> ast_template::AnySessionOutcomeReport {
    serde_json::from_value(fixture.clone()).expect("outcome should deserialize")
}

#[test]
fn conforms_to_template_directory_session_runner_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-361-template-directory-session-runner-report/template-directory-session-runner-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let plan_actual = run_template_directory_session_with_default_registry_to_directory(
        ast_template::DirectorySessionMode::Plan,
        &fixture_root.join("dry-run/template"),
        &fixture_root.join("dry-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(
            fixture["plan_run"]["context"].clone(),
        )
        .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["plan_run"]["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(
            fixture["plan_run"]["overrides"].clone(),
        )
        .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(
            fixture["plan_run"]["replacements"].clone(),
        )
        .expect("replacements should deserialize"),
        None,
        &default_template_token_config(),
    )
    .expect("plan runner should succeed");
    assert_eq!(
        serde_json::to_value(plan_actual).expect("report should serialize"),
        fixture["plan_run"]["expected"]
    );

    assert_session_runner_apply_case(
        &fixture["apply_run"],
        fixture_root,
        ast_template::DirectorySessionMode::Apply,
    );
    assert_session_runner_apply_case(
        &fixture["reapply_run"],
        fixture_root,
        ast_template::DirectorySessionMode::Reapply,
    );
}

#[test]
fn conforms_to_template_directory_session_options_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-362-template-directory-session-options-report/template-directory-session-options-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let plan_options = decode_session_options(
        &fixture["plan_run"]["options"],
        fixture_root.join("dry-run/template"),
        fixture_root.join("dry-run/destination"),
    );
    let plan_actual = run_template_directory_session_with_options(&plan_options)
        .expect("plan options should succeed");
    assert_eq!(
        serde_json::to_value(plan_actual).expect("report should serialize"),
        fixture["plan_run"]["expected"]
    );

    assert_session_options_apply_case(&fixture["apply_run"], fixture_root);
    assert_session_options_reapply_case(&fixture["reapply_run"], fixture_root);
}

#[test]
fn conforms_to_template_directory_session_profile_report_fixture() {
    let fixture_path = repo_root()
        .join("fixtures/diagnostics/slice-363-template-directory-session-profile-report/template-directory-session-profile-report.json");
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let plan_overrides = DirectorySessionOptions {
        mode: ast_template::DirectorySessionMode::Plan,
        template_root: fixture_root.join("dry-run/template"),
        destination_root: fixture_root.join("dry-run/destination"),
        context: serde_json::from_value(serde_json::json!({})).expect("context should deserialize"),
        default_strategy: TemplateStrategy::Merge,
        overrides: vec![],
        replacements: HashMap::new(),
        allowed_families: None,
        config: None,
    };
    let plan_actual = run_template_directory_session_with_profile(
        &profiles,
        fixture["plan_run"]["profile"].as_str().expect("profile should be string"),
        &plan_overrides,
    )
    .expect("plan profile should succeed");
    assert_eq!(
        serde_json::to_value(plan_actual).expect("report should serialize"),
        fixture["plan_run"]["expected"]
    );

    assert_session_profile_apply_case(&fixture["apply_run"], fixture_root, &profiles);
    assert_session_profile_reapply_case(&fixture["reapply_run"], fixture_root, &profiles);
}

#[test]
fn conforms_to_template_directory_session_configuration_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-364-template-directory-session-configuration-report/template-directory-session-configuration-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let options_valid = decode_session_options_direct(&fixture["options_valid"]["options"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_options_configuration(
            &options_valid
        ))
        .expect("report should serialize"),
        fixture["options_valid"]["expected"]
    );

    let options_missing_roots =
        decode_session_options_direct(&fixture["options_missing_roots"]["options"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_options_configuration(
            &options_missing_roots
        ))
        .expect("report should serialize"),
        fixture["options_missing_roots"]["expected"]
    );

    let profile_valid = decode_session_options_direct(&fixture["profile_valid"]["overrides"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_profile_configuration(
            &profiles,
            fixture["profile_valid"]["profile"].as_str().expect("profile should be string"),
            &profile_valid,
        ))
        .expect("report should serialize"),
        fixture["profile_valid"]["expected"]
    );

    let profile_missing_profile =
        decode_session_options_direct(&fixture["profile_missing_profile"]["overrides"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_profile_configuration(
            &profiles,
            fixture["profile_missing_profile"]["profile"]
                .as_str()
                .expect("profile should be string"),
            &profile_missing_profile,
        ))
        .expect("report should serialize"),
        fixture["profile_missing_profile"]["expected"]
    );

    let profile_missing_roots =
        decode_session_options_direct(&fixture["profile_missing_roots"]["overrides"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_profile_configuration(
            &profiles,
            fixture["profile_missing_roots"]["profile"].as_str().expect("profile should be string"),
            &profile_missing_roots,
        ))
        .expect("report should serialize"),
        fixture["profile_missing_roots"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_profile_configuration_outcome_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-365-template-directory-session-profile-configuration-outcome-report/template-directory-session-profile-configuration-outcome-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let missing_profile = decode_session_options_direct(&fixture["missing_profile"]["overrides"]);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_with_profile(
                &profiles,
                fixture["missing_profile"]["profile"].as_str().expect("profile should be string"),
                &missing_profile,
            )
            .expect("missing profile outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["missing_profile"]["expected"]
    );

    let missing_roots = decode_session_options_direct(&fixture["missing_roots"]["overrides"]);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_with_profile(
                &profiles,
                fixture["missing_roots"]["profile"].as_str().expect("profile should be string"),
                &missing_roots,
            )
            .expect("missing roots outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["missing_roots"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_options_configuration_outcome_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-366-template-directory-session-options-configuration-outcome-report/template-directory-session-options-configuration-outcome-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    let missing_both_roots =
        decode_session_options_direct(&fixture["missing_both_roots"]["options"]);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_with_options(&missing_both_roots)
                .expect("missing both roots outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["missing_both_roots"]["expected"]
    );

    let missing_destination_root =
        decode_session_options_direct(&fixture["missing_destination_root"]["options"]);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_with_options(&missing_destination_root)
                .expect("missing destination root outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["missing_destination_root"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_request_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-367-template-directory-session-request-report/template-directory-session-request-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let options_valid = decode_session_options_direct(&fixture["options_valid"]["options"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_options_request(&options_valid))
            .expect("report should serialize"),
        fixture["options_valid"]["expected"]
    );

    let options_invalid = decode_session_options_direct(&fixture["options_invalid"]["options"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_options_request(&options_invalid))
            .expect("report should serialize"),
        fixture["options_invalid"]["expected"]
    );

    let profile_valid = decode_session_options_direct(&fixture["profile_valid"]["overrides"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_profile_request(
            &profiles,
            fixture["profile_valid"]["profile"].as_str().expect("profile should be string"),
            &profile_valid,
        ))
        .expect("report should serialize"),
        fixture["profile_valid"]["expected"]
    );

    let profile_invalid = decode_session_options_direct(&fixture["profile_invalid"]["overrides"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_profile_request(
            &profiles,
            fixture["profile_invalid"]["profile"].as_str().expect("profile should be string"),
            &profile_invalid,
        ))
        .expect("report should serialize"),
        fixture["profile_invalid"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_request_outcome_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-368-template-directory-session-request-outcome-report/template-directory-session-request-outcome-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let options_ready = decode_session_request_report_from_fixture(
        &fixture["options_ready"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_request(&options_ready)
                .expect("options ready outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["options_ready"]["expected"]
    );

    let options_blocked = decode_session_request_report_from_fixture(
        &fixture["options_blocked"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_request(&options_blocked)
                .expect("options blocked outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["options_blocked"]["expected"]
    );

    let profile_ready = decode_session_request_report_from_fixture(
        &fixture["profile_ready"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_request(&profile_ready)
                .expect("profile ready outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["profile_ready"]["expected"]
    );

    let profile_blocked = decode_session_request_report_from_fixture(
        &fixture["profile_blocked"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_request(&profile_blocked)
                .expect("profile blocked outcome should succeed")
        )
        .expect("report should serialize"),
        fixture["profile_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_request_runner_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-369-template-directory-session-request-runner-report/template-directory-session-request-runner-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let options_ready = decode_session_runner_request_from_fixture(
        &fixture["options_ready"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_request(&options_ready, &profiles)
                .expect("options ready runner should succeed")
        )
        .expect("report should serialize"),
        fixture["options_ready"]["expected"]
    );

    let options_blocked = decode_session_runner_request_from_fixture(
        &fixture["options_blocked"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_request(&options_blocked, &profiles)
                .expect("options blocked runner should succeed")
        )
        .expect("report should serialize"),
        fixture["options_blocked"]["expected"]
    );

    let profile_ready = decode_session_runner_request_from_fixture(
        &fixture["profile_ready"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_request(&profile_ready, &profiles)
                .expect("profile ready runner should succeed")
        )
        .expect("report should serialize"),
        fixture["profile_ready"]["expected"]
    );

    let profile_blocked = decode_session_runner_request_from_fixture(
        &fixture["profile_blocked"]["request"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_request(&profile_blocked, &profiles)
                .expect("profile blocked runner should succeed")
        )
        .expect("report should serialize"),
        fixture["profile_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_request_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-404-template-directory-session-request-transport-envelope/template-directory-session-request-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let request = decode_session_request_report_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionRequestEnvelope =
            serde_json::from_value(resolve_session_request_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_request_envelope(&request), expected);
        assert_eq!(import_session_request_envelope(&expected), Ok(request));
    }
}

#[test]
fn conforms_to_template_directory_session_request_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-405-template-directory-session-request-transport-rejection/template-directory-session-request-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionRequestEnvelope = serde_json::from_value(
            resolve_session_request_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionRequestTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_request_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_request_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-406-template-directory-session-request-envelope-application/template-directory-session-request-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionRequestEnvelope = serde_json::from_value(
            resolve_session_request_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let request =
            import_session_request_envelope(&envelope).expect("envelope import should succeed");
        let actual = run_template_directory_session_request(&request)
            .expect("request envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("outcome should serialize"),
            resolve_session_outcome_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionRequestEnvelope = serde_json::from_value(
            resolve_session_request_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionRequestTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_request_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_input_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-370-template-directory-session-runner-input-report/template-directory-session-runner-input-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");

    let options_ready =
        decode_session_runner_input_from_fixture(&fixture["options_ready"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_input(&options_ready))
            .expect("report should serialize"),
        fixture["options_ready"]["expected"]
    );

    let options_blocked = decode_session_runner_input_from_fixture(
        &fixture["options_blocked"]["input"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_input(&options_blocked))
            .expect("report should serialize"),
        fixture["options_blocked"]["expected"]
    );

    let profile_ready =
        decode_session_runner_input_from_fixture(&fixture["profile_ready"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_input(&profile_ready))
            .expect("report should serialize"),
        fixture["profile_ready"]["expected"]
    );

    let profile_blocked = decode_session_runner_input_from_fixture(
        &fixture["profile_blocked"]["input"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_input(&profile_blocked))
            .expect("report should serialize"),
        fixture["profile_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_runner_payload_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-371-template-directory-session-runner-payload-report/template-directory-session-runner-payload-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    let options_explicit = decode_session_runner_payload(&fixture["options_explicit"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_payload(&options_explicit))
            .expect("report should serialize"),
        fixture["options_explicit"]["expected"]
    );

    let options_inferred = decode_session_runner_payload(&fixture["options_inferred"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_payload(&options_inferred))
            .expect("report should serialize"),
        fixture["options_inferred"]["expected"]
    );

    let profile_default_name =
        decode_session_runner_payload(&fixture["profile_default_name"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_payload(
            &profile_default_name
        ))
        .expect("report should serialize"),
        fixture["profile_default_name"]["expected"]
    );

    let profile_explicit_name =
        decode_session_runner_payload(&fixture["profile_explicit_name"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_runner_payload(
            &profile_explicit_name
        ))
        .expect("report should serialize"),
        fixture["profile_explicit_name"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_runner_payload_outcome_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-372-template-directory-session-runner-payload-outcome-report/template-directory-session-runner-payload-outcome-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let options_ready = decode_session_runner_payload_from_fixture(
        &fixture["options_ready"]["payload"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_payload(&options_ready, &profiles)
                .expect("options ready payload runner should succeed")
        )
        .expect("report should serialize"),
        fixture["options_ready"]["expected"]
    );

    let options_blocked = decode_session_runner_payload_from_fixture(
        &fixture["options_blocked"]["payload"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_payload(&options_blocked, &profiles)
                .expect("options blocked payload runner should succeed")
        )
        .expect("report should serialize"),
        fixture["options_blocked"]["expected"]
    );

    let profile_ready = decode_session_runner_payload_from_fixture(
        &fixture["profile_ready"]["payload"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_payload(&profile_ready, &profiles)
                .expect("profile ready payload runner should succeed")
        )
        .expect("report should serialize"),
        fixture["profile_ready"]["expected"]
    );

    let profile_blocked = decode_session_runner_payload_from_fixture(
        &fixture["profile_blocked"]["payload"],
        fixture_root,
    );
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_runner_payload(&profile_blocked, &profiles)
                .expect("profile blocked payload runner should succeed")
        )
        .expect("report should serialize"),
        fixture["profile_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_entrypoint_outcome_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-373-template-directory-session-entrypoint-outcome-report/template-directory-session-entrypoint-outcome-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture should have parent");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let payload_ready =
        decode_session_entrypoint_from_fixture(&fixture["payload_ready"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_entrypoint(&payload_ready, &profiles)
                .expect("payload ready entrypoint should succeed")
        )
        .expect("report should serialize"),
        fixture["payload_ready"]["expected"]
    );

    let request_blocked =
        decode_session_entrypoint_from_fixture(&fixture["request_blocked"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_entrypoint(&request_blocked, &profiles)
                .expect("request blocked entrypoint should succeed")
        )
        .expect("report should serialize"),
        fixture["request_blocked"]["expected"]
    );

    let request_ready =
        decode_session_entrypoint_from_fixture(&fixture["request_ready"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_entrypoint(&request_ready, &profiles)
                .expect("request ready entrypoint should succeed")
        )
        .expect("report should serialize"),
        fixture["request_ready"]["expected"]
    );

    let payload_blocked =
        decode_session_entrypoint_from_fixture(&fixture["payload_blocked"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            run_template_directory_session_entrypoint(&payload_blocked, &profiles)
                .expect("payload blocked entrypoint should succeed")
        )
        .expect("report should serialize"),
        fixture["payload_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_entrypoint_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-374-template-directory-session-entrypoint-report/template-directory-session-entrypoint-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");

    let payload_ready = decode_session_entrypoint(&fixture["payload_ready"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_entrypoint(&payload_ready))
            .expect("report should serialize"),
        fixture["payload_ready"]["expected"]
    );

    let request_blocked = decode_session_entrypoint(&fixture["request_blocked"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_entrypoint(&request_blocked))
            .expect("report should serialize"),
        fixture["request_blocked"]["expected"]
    );

    let request_ready = decode_session_entrypoint(&fixture["request_ready"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_entrypoint(&request_ready))
            .expect("report should serialize"),
        fixture["request_ready"]["expected"]
    );

    let payload_blocked = decode_session_entrypoint(&fixture["payload_blocked"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_entrypoint(&payload_blocked))
            .expect("report should serialize"),
        fixture["payload_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_resolution_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-375-template-directory-session-resolution-report/template-directory-session-resolution-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let payload_ready = decode_session_entrypoint(&fixture["payload_ready"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_resolution(
            &payload_ready,
            &profiles
        ))
        .expect("report should serialize"),
        fixture["payload_ready"]["expected"]
    );

    let request_blocked = decode_session_entrypoint(&fixture["request_blocked"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_resolution(
            &request_blocked,
            &profiles
        ))
        .expect("report should serialize"),
        fixture["request_blocked"]["expected"]
    );

    let request_ready = decode_session_entrypoint(&fixture["request_ready"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_resolution(
            &request_ready,
            &profiles
        ))
        .expect("report should serialize"),
        fixture["request_ready"]["expected"]
    );

    let payload_blocked = decode_session_entrypoint(&fixture["payload_blocked"]["input"]);
    assert_eq!(
        serde_json::to_value(report_template_directory_session_resolution(
            &payload_blocked,
            &profiles
        ))
        .expect("report should serialize"),
        fixture["payload_blocked"]["expected"]
    );
}

#[test]
fn conforms_to_template_directory_session_inspection_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-376-template-directory-session-inspection-report/template-directory-session-inspection-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    let payload_ready =
        decode_session_entrypoint_from_fixture(&fixture["payload_ready"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            report_template_directory_session_inspection(&payload_ready, &profiles)
                .expect("report should succeed")
        )
        .expect("report should serialize"),
        resolve_session_inspection_expected_paths(
            &fixture["payload_ready"]["expected"],
            fixture_root
        )
    );

    let request_blocked =
        decode_session_entrypoint_from_fixture(&fixture["request_blocked"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            report_template_directory_session_inspection(&request_blocked, &profiles)
                .expect("report should succeed")
        )
        .expect("report should serialize"),
        resolve_session_inspection_expected_paths(
            &fixture["request_blocked"]["expected"],
            fixture_root
        )
    );

    let request_ready =
        decode_session_entrypoint_from_fixture(&fixture["request_ready"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            report_template_directory_session_inspection(&request_ready, &profiles)
                .expect("report should succeed")
        )
        .expect("report should serialize"),
        resolve_session_inspection_expected_paths(
            &fixture["request_ready"]["expected"],
            fixture_root
        )
    );

    let payload_blocked =
        decode_session_entrypoint_from_fixture(&fixture["payload_blocked"]["input"], fixture_root);
    assert_eq!(
        serde_json::to_value(
            report_template_directory_session_inspection(&payload_blocked, &profiles)
                .expect("report should succeed")
        )
        .expect("report should serialize"),
        resolve_session_inspection_expected_paths(
            &fixture["payload_blocked"]["expected"],
            fixture_root
        )
    );
}

#[test]
fn conforms_to_template_directory_session_inspection_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-410-template-directory-session-inspection-transport-envelope/template-directory-session-inspection-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let inspection: ast_template::SessionInspectionReport = serde_json::from_value(
            resolve_session_inspection_expected_paths(&test_case["input"], fixture_root),
        )
        .expect("inspection should deserialize");
        let expected: ast_template::SessionInspectionEnvelope =
            serde_json::from_value(resolve_session_inspection_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_inspection_envelope(&inspection), expected);
        assert_eq!(import_session_inspection_envelope(&expected), Ok(inspection));
    }
}

#[test]
fn conforms_to_template_directory_session_inspection_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-411-template-directory-session-inspection-transport-rejection/template-directory-session-inspection-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionInspectionEnvelope = serde_json::from_value(
            resolve_session_inspection_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionInspectionTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_inspection_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_inspection_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-412-template-directory-session-inspection-envelope-application/template-directory-session-inspection-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionInspectionEnvelope = serde_json::from_value(
            resolve_session_inspection_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let actual =
            import_session_inspection_envelope(&envelope).expect("envelope import should succeed");
        let expected: ast_template::SessionInspectionReport = serde_json::from_value(
            resolve_session_inspection_expected_paths(&test_case["expected"], fixture_root),
        )
        .expect("expected inspection should deserialize");
        assert_eq!(actual, expected);
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionInspectionEnvelope = serde_json::from_value(
            resolve_session_inspection_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionInspectionTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_inspection_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_dispatch_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-377-template-directory-session-dispatch-report/template-directory-session-dispatch-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for key in [
        "inspect_payload_ready",
        "inspect_request_blocked",
        "run_request_ready",
        "run_payload_blocked",
    ] {
        let case = &fixture[key];
        let input = case["input"].as_object().expect("input should be object");
        let operation = input["operation"].as_str().expect("operation should be string");
        let entrypoint = decode_session_entrypoint_from_fixture(&input["entrypoint"], fixture_root);
        assert_eq!(
            serde_json::to_value(
                run_template_directory_session_dispatch(operation, &entrypoint, &profiles)
                    .expect("dispatch should succeed")
            )
            .expect("report should serialize"),
            resolve_session_dispatch_expected_paths(&case["expected"], fixture_root)
        );
    }
}

#[test]
fn conforms_to_template_directory_session_command_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-378-template-directory-session-command-report/template-directory-session-command-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for key in ["inspect_payload_ready", "run_request_ready", "run_payload_blocked"] {
        let case = &fixture[key];
        let command = decode_session_command_from_fixture(&case["input"], fixture_root);
        assert_eq!(
            serde_json::to_value(
                run_template_directory_session_command(&command, &profiles)
                    .expect("command should succeed")
            )
            .expect("command should serialize"),
            resolve_session_dispatch_expected_paths(&case["expected"], fixture_root)
        );
    }
}

#[test]
fn conforms_to_template_directory_session_command_payload_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-379-template-directory-session-command-payload-report/template-directory-session-command-payload-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for key in ["inspect_ready", "run_profile_ready", "run_profile_blocked"] {
        let case = &fixture[key];
        let command = decode_session_command_payload_from_fixture(&case["input"], fixture_root);
        assert_eq!(
            serde_json::to_value(
                run_template_directory_session_command_payload(&command, &profiles)
                    .expect("command payload should succeed")
            )
            .expect("command payload should serialize"),
            resolve_session_dispatch_expected_paths(&case["expected"], fixture_root)
        );
    }
}

#[test]
fn conforms_to_template_directory_session_dispatch_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-380-template-directory-session-dispatch-rejection/template-directory-session-dispatch-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for case in fixture["cases"].as_array().expect("cases should be array") {
        let label = case["label"].as_str().expect("label should be string");
        let input = case["input"].as_object().expect("input should be object");
        let operation = input["operation"].as_str().expect("operation should be string");
        let entrypoint = decode_session_entrypoint_from_fixture(&input["entrypoint"], fixture_root);
        let error =
            run_template_directory_session_dispatch(operation, &entrypoint, &HashMap::new())
                .expect_err("dispatch rejection should fail");
        assert_eq!(
            error.to_string(),
            case["expected_error"].as_str().expect("expected_error should be string"),
            "{label}"
        );
    }
}

#[test]
fn conforms_to_template_directory_session_command_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-381-template-directory-session-command-rejection/template-directory-session-command-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for case in fixture["cases"].as_array().expect("cases should be array") {
        let label = case["label"].as_str().expect("label should be string");
        let command = decode_session_command_from_fixture(&case["input"], fixture_root);
        let error = run_template_directory_session_command(&command, &HashMap::new())
            .expect_err("command rejection should fail");
        assert_eq!(
            error.to_string(),
            case["expected_error"].as_str().expect("expected_error should be string"),
            "{label}"
        );
    }
}

#[test]
fn conforms_to_template_directory_session_command_payload_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-382-template-directory-session-command-payload-rejection/template-directory-session-command-payload-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for case in fixture["cases"].as_array().expect("cases should be array") {
        let label = case["label"].as_str().expect("label should be string");
        let command = decode_session_command_payload_from_fixture(&case["input"], fixture_root);
        let error = run_template_directory_session_command_payload(&command, &HashMap::new())
            .expect_err("command payload rejection should fail");
        assert_eq!(
            error.to_string(),
            case["expected_error"].as_str().expect("expected_error should be string"),
            "{label}"
        );
    }
}

#[test]
fn conforms_to_template_directory_session_command_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-389-template-directory-session-command-transport-envelope/template-directory-session-command-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let command = decode_session_command_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionCommandEnvelope =
            serde_json::from_value(resolve_session_command_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_command_envelope(&command), expected);
        assert_eq!(import_session_command_envelope(&expected), Ok(command));
    }
}

#[test]
fn conforms_to_template_directory_session_command_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-390-template-directory-session-command-transport-rejection/template-directory-session-command-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionCommandEnvelope = serde_json::from_value(
            resolve_session_command_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionCommandTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_command_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_command_payload_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-392-template-directory-session-command-payload-transport-envelope/template-directory-session-command-payload-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let payload =
            decode_session_command_payload_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionCommandPayloadEnvelope =
            serde_json::from_value(resolve_session_command_payload_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_command_payload_envelope(&payload), expected);
        assert_eq!(import_session_command_payload_envelope(&expected), Ok(payload));
    }
}

#[test]
fn conforms_to_template_directory_session_command_payload_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-393-template-directory-session-command-payload-transport-rejection/template-directory-session-command-payload-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionCommandPayloadEnvelope =
            serde_json::from_value(resolve_session_command_payload_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let expected: ast_template::SessionCommandPayloadTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_command_payload_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_entrypoint_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-395-template-directory-session-entrypoint-transport-envelope/template-directory-session-entrypoint-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let entrypoint = decode_session_entrypoint_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionEntrypointEnvelope =
            serde_json::from_value(resolve_session_entrypoint_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_entrypoint_envelope(&entrypoint), expected);
        assert_eq!(import_session_entrypoint_envelope(&expected), Ok(entrypoint));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_request_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-398-template-directory-session-runner-request-transport-envelope/template-directory-session-runner-request-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let request = decode_session_runner_request_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionRunnerRequestEnvelope =
            serde_json::from_value(resolve_session_runner_request_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_runner_request_envelope(&request), expected);
        assert_eq!(import_session_runner_request_envelope(&expected), Ok(request));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_payload_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-401-template-directory-session-runner-payload-transport-envelope/template-directory-session-runner-payload-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let payload = decode_session_runner_payload_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionRunnerPayloadEnvelope =
            serde_json::from_value(resolve_session_runner_payload_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_runner_payload_envelope(&payload), expected);
        assert_eq!(import_session_runner_payload_envelope(&expected), Ok(payload));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_payload_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-402-template-directory-session-runner-payload-transport-rejection/template-directory-session-runner-payload-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionRunnerPayloadEnvelope =
            serde_json::from_value(resolve_session_runner_payload_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let expected: ast_template::SessionRunnerPayloadTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_runner_payload_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_request_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-399-template-directory-session-runner-request-transport-rejection/template-directory-session-runner-request-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionRunnerRequestEnvelope =
            serde_json::from_value(resolve_session_runner_request_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let expected: ast_template::SessionRunnerRequestTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_runner_request_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_entrypoint_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-396-template-directory-session-entrypoint-transport-rejection/template-directory-session-entrypoint-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionEntrypointEnvelope = serde_json::from_value(
            resolve_session_entrypoint_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionEntrypointTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_entrypoint_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_command_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-391-template-directory-session-command-envelope-application/template-directory-session-command-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionCommandEnvelope = serde_json::from_value(
            resolve_session_command_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let command =
            import_session_command_envelope(&envelope).expect("envelope import should succeed");
        let actual = run_template_directory_session_command(&command, &profiles)
            .expect("command envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("dispatch report should serialize"),
            resolve_session_dispatch_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionCommandEnvelope = serde_json::from_value(
            resolve_session_command_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionCommandTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_command_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_command_payload_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-394-template-directory-session-command-payload-envelope-application/template-directory-session-command-payload-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionCommandPayloadEnvelope =
            serde_json::from_value(resolve_session_command_payload_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let payload = import_session_command_payload_envelope(&envelope)
            .expect("envelope import should succeed");
        let actual = run_template_directory_session_command_payload(&payload, &profiles)
            .expect("command payload envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("dispatch report should serialize"),
            resolve_session_dispatch_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionCommandPayloadEnvelope =
            serde_json::from_value(resolve_session_command_payload_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let expected: ast_template::SessionCommandPayloadTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_command_payload_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_entrypoint_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-397-template-directory-session-entrypoint-envelope-application/template-directory-session-entrypoint-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionEntrypointEnvelope = serde_json::from_value(
            resolve_session_entrypoint_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let entrypoint =
            import_session_entrypoint_envelope(&envelope).expect("envelope import should succeed");
        let actual = run_template_directory_session_entrypoint(&entrypoint, &profiles)
            .expect("entrypoint envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("outcome should serialize"),
            resolve_session_outcome_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionEntrypointEnvelope = serde_json::from_value(
            resolve_session_entrypoint_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionEntrypointTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_entrypoint_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_request_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-400-template-directory-session-runner-request-envelope-application/template-directory-session-runner-request-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionRunnerRequestEnvelope =
            serde_json::from_value(resolve_session_runner_request_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let request = import_session_runner_request_envelope(&envelope)
            .expect("envelope import should succeed");
        let actual = run_template_directory_session_runner_request(&request, &profiles)
            .expect("runner request envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("outcome should serialize"),
            resolve_session_outcome_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionRunnerRequestEnvelope =
            serde_json::from_value(resolve_session_runner_request_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let expected: ast_template::SessionRunnerRequestTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_runner_request_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_runner_payload_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-403-template-directory-session-runner-payload-envelope-application/template-directory-session-runner-payload-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionRunnerPayloadEnvelope =
            serde_json::from_value(resolve_session_runner_payload_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let payload = import_session_runner_payload_envelope(&envelope)
            .expect("envelope import should succeed");
        let actual = run_template_directory_session_runner_payload(&payload, &profiles)
            .expect("runner payload envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("outcome should serialize"),
            resolve_session_outcome_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionRunnerPayloadEnvelope =
            serde_json::from_value(resolve_session_runner_payload_envelope_fixture_paths(
                &test_case["envelope"],
                fixture_root,
            ))
            .expect("envelope should deserialize");
        let expected: ast_template::SessionRunnerPayloadTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_runner_payload_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_invocation_report_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-383-template-directory-session-invocation-report/template-directory-session-invocation-report.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for key in
        ["inspect_nested_payload_ready", "run_nested_request_ready", "run_flat_profile_blocked"]
    {
        let case = &fixture[key];
        let invocation = decode_session_invocation_from_fixture(&case["input"], fixture_root);
        assert_eq!(
            serde_json::to_value(
                run_template_directory_session(&invocation, &profiles)
                    .expect("invocation should succeed")
            )
            .expect("invocation should serialize"),
            resolve_session_dispatch_expected_paths(&case["expected"], fixture_root)
        );
    }
}

#[test]
fn conforms_to_template_directory_session_invocation_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-384-template-directory-session-invocation-rejection/template-directory-session-invocation-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let invocation = decode_session_invocation_from_fixture(&test_case["input"], fixture_root);
        let error = run_template_directory_session(&invocation, &HashMap::new())
            .expect_err("invocation rejection should fail");
        assert_eq!(
            error.to_string(),
            test_case["expected_error"].as_str().expect("expected error should be string")
        );
    }
}

#[test]
fn conforms_to_template_directory_session_invocation_json_roundtrip_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-385-template-directory-session-invocation-json-roundtrip/template-directory-session-invocation-json-roundtrip.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let invocation = decode_session_invocation_from_fixture(&test_case["input"], fixture_root);
        let payload = serde_json::to_vec(&invocation).expect("invocation should serialize");
        let round_tripped: ast_template::SessionInvocation =
            serde_json::from_slice(&payload).expect("invocation should deserialize");
        assert_eq!(
            serde_json::to_value(round_tripped).expect("invocation should serialize"),
            serde_json::to_value(invocation).expect("invocation should serialize")
        );
    }
}

#[test]
fn conforms_to_template_directory_session_invocation_transport_envelope_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-386-template-directory-session-invocation-transport-envelope/template-directory-session-invocation-envelope.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let invocation = decode_session_invocation_from_fixture(&test_case["input"], fixture_root);
        let expected: ast_template::SessionInvocationEnvelope =
            serde_json::from_value(resolve_session_invocation_envelope_fixture_paths(
                &test_case["expected_envelope"],
                fixture_root,
            ))
            .expect("expected envelope should deserialize");

        assert_eq!(session_invocation_envelope(&invocation), expected);
        assert_eq!(import_session_invocation_envelope(&expected), Ok(invocation));
    }
}

#[test]
fn conforms_to_template_directory_session_invocation_transport_rejection_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-387-template-directory-session-invocation-transport-rejection/template-directory-session-invocation-envelope-rejection.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionInvocationEnvelope = serde_json::from_value(
            resolve_session_invocation_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionInvocationTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");

        assert_eq!(import_session_invocation_envelope(&envelope), Err(expected));
    }
}

#[test]
fn conforms_to_template_directory_session_invocation_envelope_application_fixture() {
    let fixture_path = repo_root().join(
        "fixtures/diagnostics/slice-388-template-directory-session-invocation-envelope-application/template-directory-session-invocation-envelope-application.json",
    );
    let fixture: Value =
        serde_json::from_slice(&fs::read(&fixture_path).expect("fixture should be readable"))
            .expect("fixture should deserialize");
    let fixture_root = fixture_path.parent().expect("fixture root should exist");
    let profiles = decode_session_profiles(&fixture["profiles"]);

    for test_case in fixture["cases"].as_array().expect("cases should be array") {
        let envelope: ast_template::SessionInvocationEnvelope = serde_json::from_value(
            resolve_session_invocation_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let invocation =
            import_session_invocation_envelope(&envelope).expect("envelope import should succeed");
        let actual = run_template_directory_session(&invocation, &profiles)
            .expect("invocation envelope application should succeed");
        assert_eq!(
            serde_json::to_value(actual).expect("dispatch report should serialize"),
            resolve_session_dispatch_expected_paths(&test_case["expected"], fixture_root)
        );
    }

    for test_case in fixture["rejections"].as_array().expect("rejections should be array") {
        let envelope: ast_template::SessionInvocationEnvelope = serde_json::from_value(
            resolve_session_invocation_envelope_fixture_paths(&test_case["envelope"], fixture_root),
        )
        .expect("envelope should deserialize");
        let expected: ast_template::SessionInvocationTransportImportError =
            serde_json::from_value(test_case["expected_error"].clone())
                .expect("expected error should deserialize");
        assert_eq!(import_session_invocation_envelope(&envelope), Err(expected));
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repo root should resolve")
}

fn assert_registry_fixture_case(
    fixture: &Value,
    fixture_root: &std::path::Path,
    registry: &FamilyMergeAdapterRegistry,
) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/registry");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let actual = apply_template_directory_session_with_registry_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        registry,
        &default_template_token_config(),
    )
    .expect("registry session should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);

    fs::remove_dir_all(temp_root).expect("temp dir should be removable");
}

fn assert_default_discovery_fixture_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/discovery");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let allowed_families = fixture["allowed_families"].as_array().map(|families| {
        families
            .iter()
            .map(|family| family.as_str().expect("family should be string"))
            .collect::<Vec<_>>()
    });
    let actual = apply_template_directory_session_with_default_registry_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families.as_deref(),
        &default_template_token_config(),
    )
    .expect("discovery session should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);

    fs::remove_dir_all(temp_root).expect("temp dir should be removable");
}

fn assert_capability_fixture_case(
    fixture: &Value,
    fixture_root: &std::path::Path,
    registry: &FamilyMergeAdapterRegistry,
) {
    let actual = report_adapter_capabilities_from_directories(
        &fixture_root.join("apply-run/template"),
        &fixture_root.join("apply-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        registry,
        &default_template_token_config(),
    )
    .expect("capability report should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_default_capability_fixture_case(fixture: &Value, fixture_root: &std::path::Path) {
    let allowed_families = fixture["allowed_families"].as_array().map(|families| {
        families
            .iter()
            .map(|family| family.as_str().expect("family should be string"))
            .collect::<Vec<_>>()
    });
    let actual = report_default_adapter_capabilities_from_directories(
        &fixture_root.join("apply-run/template"),
        &fixture_root.join("apply-run/destination"),
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families.as_deref(),
        &default_template_token_config(),
    )
    .expect("default capability report should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_envelope_apply_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/envelope");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let allowed_families = fixture["allowed_families"].as_array().map(|families| {
        families
            .iter()
            .map(|family| family.as_str().expect("family should be string"))
            .collect::<Vec<_>>()
    });
    let actual = apply_template_directory_session_envelope_with_default_registry_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families.as_deref(),
        &default_template_token_config(),
    )
    .expect("apply envelope should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_status_apply_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/status");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let allowed_families = fixture["allowed_families"].as_array().map(|families| {
        families
            .iter()
            .map(|family| family.as_str().expect("family should be string"))
            .collect::<Vec<_>>()
    });
    let actual = apply_template_directory_session_envelope_with_default_registry_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families.as_deref(),
        &default_template_token_config(),
    )
    .expect("apply status should succeed");
    assert_eq!(
        serde_json::to_value(report_template_directory_session_status(&actual))
            .expect("status should serialize"),
        fixture["expected"]
    );
}

fn assert_session_diagnostics_apply_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/diagnostics");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let allowed_families = fixture["allowed_families"].as_array().map(|families| {
        families
            .iter()
            .map(|family| family.as_str().expect("family should be string"))
            .collect::<Vec<_>>()
    });
    let actual = apply_template_directory_session_diagnostics_with_default_registry_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families.as_deref(),
        &default_template_token_config(),
    )
    .expect("apply diagnostics should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_outcome_apply_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/outcome");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let allowed_families = fixture["allowed_families"].as_array().map(|families| {
        families
            .iter()
            .map(|family| family.as_str().expect("family should be string"))
            .collect::<Vec<_>>()
    });
    let actual = apply_template_directory_session_outcome_with_default_registry_to_directory(
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families.as_deref(),
        &default_template_token_config(),
    )
    .expect("apply outcome should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_runner_apply_case(
    fixture: &Value,
    fixture_root: &std::path::Path,
    mode: ast_template::DirectorySessionMode,
) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/runner");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    if mode == ast_template::DirectorySessionMode::Reapply {
        let _ = run_template_directory_session_with_default_registry_to_directory(
            ast_template::DirectorySessionMode::Apply,
            &fixture_root.join("apply-run/template"),
            &temp_root,
            &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
                .expect("context should deserialize"),
            serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
                .expect("strategy should deserialize"),
            &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
                .expect("overrides should deserialize"),
            &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
                .expect("replacements should deserialize"),
            None,
            &default_template_token_config(),
        )
        .expect("apply priming should succeed");
    }

    let actual = run_template_directory_session_with_default_registry_to_directory(
        mode,
        &fixture_root.join("apply-run/template"),
        &temp_root,
        &serde_json::from_value::<TemplateDestinationContext>(fixture["context"].clone())
            .expect("context should deserialize"),
        serde_json::from_value::<TemplateStrategy>(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        &serde_json::from_value::<Vec<TemplateStrategyOverride>>(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        &serde_json::from_value::<HashMap<String, String>>(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        None,
        &default_template_token_config(),
    )
    .expect("runner should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_options_apply_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/options");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let options = decode_session_options(
        &fixture["options"],
        fixture_root.join("apply-run/template"),
        temp_root.clone(),
    );
    let actual = run_template_directory_session_with_options(&options)
        .expect("apply options should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_options_reapply_case(fixture: &Value, fixture_root: &std::path::Path) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/options-reapply");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let priming_options = decode_session_options(
        &serde_json::json!({
            "mode": "apply",
            "context": fixture["options"]["context"].clone(),
            "default_strategy": fixture["options"]["default_strategy"].clone(),
            "overrides": fixture["options"]["overrides"].clone(),
            "replacements": fixture["options"]["replacements"].clone(),
            "allowed_families": fixture["options"]["allowed_families"].clone()
        }),
        fixture_root.join("apply-run/template"),
        temp_root.clone(),
    );
    let _ = run_template_directory_session_with_options(&priming_options)
        .expect("apply priming should succeed");

    let options = decode_session_options(
        &fixture["options"],
        fixture_root.join("apply-run/template"),
        temp_root.clone(),
    );
    let actual = run_template_directory_session_with_options(&options)
        .expect("reapply options should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn decode_session_options(
    fixture: &Value,
    template_root: PathBuf,
    destination_root: PathBuf,
) -> DirectorySessionOptions {
    DirectorySessionOptions {
        mode: serde_json::from_value(fixture["mode"].clone()).expect("mode should deserialize"),
        template_root,
        destination_root,
        context: serde_json::from_value(fixture["context"].clone())
            .expect("context should deserialize"),
        default_strategy: serde_json::from_value(fixture["default_strategy"].clone())
            .expect("strategy should deserialize"),
        overrides: serde_json::from_value(fixture["overrides"].clone())
            .expect("overrides should deserialize"),
        replacements: serde_json::from_value(fixture["replacements"].clone())
            .expect("replacements should deserialize"),
        allowed_families: fixture["allowed_families"].as_array().map(|families| {
            families
                .iter()
                .map(|family| family.as_str().expect("family should be string").to_string())
                .collect()
        }),
        config: None,
    }
}

fn decode_session_options_direct(fixture: &Value) -> DirectorySessionOptions {
    DirectorySessionOptions {
        mode: serde_json::from_value(fixture["mode"].clone()).expect("mode should deserialize"),
        template_root: PathBuf::from(
            fixture["template_root"].as_str().expect("template_root should be string"),
        ),
        destination_root: PathBuf::from(
            fixture["destination_root"].as_str().expect("destination_root should be string"),
        ),
        context: fixture
            .get("context")
            .map(|value| serde_json::from_value(value.clone()).expect("context should deserialize"))
            .unwrap_or_default(),
        default_strategy: fixture
            .get("default_strategy")
            .map(|value| {
                serde_json::from_value(value.clone()).expect("strategy should deserialize")
            })
            .unwrap_or(TemplateStrategy::Merge),
        overrides: fixture
            .get("overrides")
            .map(|value| {
                serde_json::from_value(value.clone()).expect("overrides should deserialize")
            })
            .unwrap_or_default(),
        replacements: fixture
            .get("replacements")
            .map(|value| {
                serde_json::from_value(value.clone()).expect("replacements should deserialize")
            })
            .unwrap_or_default(),
        allowed_families: fixture.get("allowed_families").and_then(|value| value.as_array()).map(
            |families| {
                families
                    .iter()
                    .map(|family| family.as_str().expect("family should be string").to_string())
                    .collect()
            },
        ),
        config: None,
    }
}

fn assert_session_profile_apply_case(
    fixture: &Value,
    fixture_root: &std::path::Path,
    profiles: &HashMap<String, DirectorySessionProfile>,
) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/profiles");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let overrides = DirectorySessionOptions {
        template_root: fixture_root.join("apply-run/template"),
        destination_root: temp_root.clone(),
        ..Default::default()
    };
    let actual = run_template_directory_session_with_profile(
        profiles,
        fixture["profile"].as_str().expect("profile should be string"),
        &overrides,
    )
    .expect("apply profile should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn assert_session_profile_reapply_case(
    fixture: &Value,
    fixture_root: &std::path::Path,
    profiles: &HashMap<String, DirectorySessionProfile>,
) {
    let temp_root = repo_root().join("rust/crates/ast-template/tmp/profiles-reapply");
    let _ = fs::remove_dir_all(&temp_root);
    write_relative_file_tree(
        &temp_root,
        &read_relative_file_tree(&fixture_root.join("apply-run/destination"))
            .expect("apply-run destination should read"),
    )
    .expect("apply-run destination should write");

    let priming = DirectorySessionOptions {
        template_root: fixture_root.join("apply-run/template"),
        destination_root: temp_root.clone(),
        ..Default::default()
    };
    let _ = run_template_directory_session_with_profile(profiles, "apply_run", &priming)
        .expect("apply priming should succeed");

    let mut overrides = decode_session_options(
        &serde_json::json!({
            "mode": fixture["overrides"]["mode"].clone(),
            "context": {},
            "default_strategy": "merge",
            "overrides": [],
            "replacements": {},
            "allowed_families": null
        }),
        fixture_root.join("apply-run/template"),
        temp_root.clone(),
    );
    overrides.template_root = fixture_root.join("apply-run/template");
    overrides.destination_root = temp_root;
    let actual = run_template_directory_session_with_profile(
        profiles,
        fixture["profile"].as_str().expect("profile should be string"),
        &overrides,
    )
    .expect("reapply profile should succeed");
    assert_eq!(serde_json::to_value(actual).expect("report should serialize"), fixture["expected"]);
}

fn decode_session_profiles(fixture: &Value) -> HashMap<String, DirectorySessionProfile> {
    fixture
        .as_object()
        .expect("profiles should be object")
        .iter()
        .map(|(name, profile)| {
            (
                name.clone(),
                serde_json::from_value(profile.clone()).expect("profile should deserialize"),
            )
        })
        .collect()
}

fn decode_session_request_report(fixture: &Value) -> ast_template::SessionRequestReport {
    ast_template::SessionRequestReport {
        request_kind: fixture["request_kind"]
            .as_str()
            .expect("request_kind should be string")
            .to_string(),
        profile_name: fixture["profile_name"].as_str().map(|value| value.to_string()),
        mode: serde_json::from_value(fixture["mode"].clone()).expect("mode should deserialize"),
        ready: fixture["ready"].as_bool().expect("ready should be boolean"),
        diagnostics: serde_json::from_value(fixture["diagnostics"].clone())
            .expect("diagnostics should deserialize"),
        resolved_options: fixture
            .get("resolved_options")
            .and_then(|value| (!value.is_null()).then(|| decode_session_options_direct(value))),
    }
}

fn decode_session_request_report_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionRequestReport {
    let mut report = decode_session_request_report(fixture);
    if let Some(options) = report.resolved_options.as_mut() {
        options.template_root = fixture_root.join(&options.template_root);
        options.destination_root = fixture_root.join(&options.destination_root);
    }
    report
}

fn resolve_session_request_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(request) = section.get_mut("request") {
            *request = serde_json::to_value(decode_session_request_report_from_fixture(
                request,
                fixture_root,
            ))
            .expect("request should serialize");
        }
    }
    resolved
}

fn decode_session_runner_request_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionRunnerRequest {
    ast_template::SessionRunnerRequest {
        request_kind: fixture["request_kind"]
            .as_str()
            .expect("request_kind should be string")
            .to_string(),
        profile_name: fixture["profile_name"].as_str().map(|value| value.to_string()),
        options: fixture.get("options").and_then(|value| {
            (!value.is_null()).then(|| resolve_runner_request_fixture_paths(value, fixture_root))
        }),
        overrides: fixture.get("overrides").and_then(|value| {
            (!value.is_null()).then(|| resolve_runner_request_fixture_paths(value, fixture_root))
        }),
    }
}

fn decode_session_runner_request(fixture: &Value) -> ast_template::SessionRunnerRequest {
    ast_template::SessionRunnerRequest {
        request_kind: fixture["request_kind"]
            .as_str()
            .expect("request_kind should be string")
            .to_string(),
        profile_name: fixture["profile_name"].as_str().map(|value| value.to_string()),
        options: fixture.get("options").and_then(|value| (!value.is_null()).then(|| value.clone())),
        overrides: fixture
            .get("overrides")
            .and_then(|value| (!value.is_null()).then(|| value.clone())),
    }
}

fn resolve_session_runner_request_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(request) = section.get_mut("request") {
            *request = serde_json::to_value(decode_session_runner_request_from_fixture(
                request,
                fixture_root,
            ))
            .expect("request should serialize");
        }
    }
    resolved
}

fn decode_session_runner_input_from_fixture(
    fixture: &Value,
    _fixture_root: &std::path::Path,
) -> ast_template::SessionRunnerInput {
    serde_json::from_value(fixture.clone()).expect("runner input should deserialize")
}

fn decode_session_runner_payload(fixture: &Value) -> ast_template::SessionRunnerPayload {
    serde_json::from_value(fixture.clone()).expect("runner payload should deserialize")
}

fn decode_session_runner_payload_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionRunnerPayload {
    let mut payload: ast_template::SessionRunnerPayload =
        serde_json::from_value(fixture.clone()).expect("runner payload should deserialize");
    if !payload.template_root.is_empty() {
        payload.template_root =
            fixture_root.join(&payload.template_root).to_string_lossy().into_owned();
    }
    if !payload.destination_root.is_empty() {
        payload.destination_root =
            fixture_root.join(&payload.destination_root).to_string_lossy().into_owned();
    }
    payload
}

fn resolve_session_runner_payload_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(payload) = section.get_mut("payload") {
            *payload = serde_json::to_value(decode_session_runner_payload_from_fixture(
                payload,
                fixture_root,
            ))
            .expect("payload should serialize");
        }
    }
    resolved
}

fn decode_session_entrypoint_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionEntrypoint {
    ast_template::SessionEntrypoint {
        payload: fixture.get("payload").and_then(|value| {
            (!value.is_null())
                .then(|| decode_session_runner_payload_from_fixture(value, fixture_root))
        }),
        request: fixture.get("request").and_then(|value| {
            (!value.is_null())
                .then(|| decode_session_runner_request_from_fixture(value, fixture_root))
        }),
    }
}

fn decode_session_entrypoint(fixture: &Value) -> ast_template::SessionEntrypoint {
    ast_template::SessionEntrypoint {
        payload: fixture
            .get("payload")
            .and_then(|value| (!value.is_null()).then(|| decode_session_runner_payload(value))),
        request: fixture
            .get("request")
            .and_then(|value| (!value.is_null()).then(|| decode_session_runner_request(value))),
    }
}

fn resolve_session_entrypoint_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(entrypoint) = section.get_mut("entrypoint") {
            *entrypoint = serde_json::to_value(decode_session_entrypoint_from_fixture(
                entrypoint,
                fixture_root,
            ))
            .expect("entrypoint should serialize");
        }
    }
    resolved
}

fn decode_session_command_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionCommand {
    ast_template::SessionCommand {
        operation: fixture.get("operation").and_then(Value::as_str).unwrap_or_default().to_string(),
        payload: fixture.get("payload").and_then(|value| {
            (!value.is_null())
                .then(|| decode_session_runner_payload_from_fixture(value, fixture_root))
        }),
        request: fixture.get("request").and_then(|value| {
            (!value.is_null())
                .then(|| decode_session_runner_request_from_fixture(value, fixture_root))
        }),
    }
}

fn resolve_session_command_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(command) = section.get_mut("command") {
            *command =
                serde_json::to_value(decode_session_command_from_fixture(command, fixture_root))
                    .expect("command should serialize");
        }
    }
    resolved
}

fn resolve_session_command_payload_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(payload) = section.get_mut("payload") {
            *payload = serde_json::to_value(decode_session_command_payload_from_fixture(
                payload,
                fixture_root,
            ))
            .expect("payload should serialize");
        }
    }
    resolved
}

fn decode_session_command_payload_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionCommandPayload {
    let mut payload: ast_template::SessionCommandPayload =
        serde_json::from_value(fixture.clone()).expect("command payload should deserialize");
    if !payload.template_root.is_empty() {
        payload.template_root =
            fixture_root.join(&payload.template_root).to_string_lossy().into_owned();
    }
    if !payload.destination_root.is_empty() {
        payload.destination_root =
            fixture_root.join(&payload.destination_root).to_string_lossy().into_owned();
    }
    payload
}

fn decode_session_invocation_from_fixture(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> ast_template::SessionInvocation {
    let mut invocation: ast_template::SessionInvocation =
        serde_json::from_value(fixture.clone()).expect("session invocation should deserialize");
    if let Some(payload) = invocation.payload.as_mut() {
        if !payload.template_root.is_empty() {
            payload.template_root =
                fixture_root.join(&payload.template_root).to_string_lossy().into_owned();
        }
        if !payload.destination_root.is_empty() {
            payload.destination_root =
                fixture_root.join(&payload.destination_root).to_string_lossy().into_owned();
        }
    }
    if let Some(request) = invocation.request.as_mut() {
        if let Some(options) = request.options.as_mut() {
            *options = resolve_runner_request_fixture_paths(options, fixture_root);
        }
        if let Some(overrides) = request.overrides.as_mut() {
            *overrides = resolve_runner_request_fixture_paths(overrides, fixture_root);
        }
    }
    if !invocation.template_root.is_empty() {
        invocation.template_root =
            fixture_root.join(&invocation.template_root).to_string_lossy().into_owned();
    }
    if !invocation.destination_root.is_empty() {
        invocation.destination_root =
            fixture_root.join(&invocation.destination_root).to_string_lossy().into_owned();
    }
    invocation
}

fn resolve_session_invocation_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(invocation) = section.get_mut("invocation") {
            *invocation = serde_json::to_value(decode_session_invocation_from_fixture(
                invocation,
                fixture_root,
            ))
            .expect("invocation should serialize");
        }
    }
    resolved
}

fn resolve_runner_request_fixture_paths(value: &Value, fixture_root: &std::path::Path) -> Value {
    let mut resolved = value.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(options) = section.get_mut("options") {
            if !options.is_null() {
                *options = resolve_runner_request_fixture_paths(options, fixture_root);
            }
        }
        if let Some(overrides) = section.get_mut("overrides") {
            if !overrides.is_null() {
                *overrides = resolve_runner_request_fixture_paths(overrides, fixture_root);
            }
        }
        if let Some(template_root) = section.get_mut("template_root") {
            if let Some(path) = template_root.as_str() {
                if !path.is_empty() {
                    *template_root =
                        Value::String(fixture_root.join(path).to_string_lossy().into_owned());
                }
            }
        }
        if let Some(destination_root) = section.get_mut("destination_root") {
            if let Some(path) = destination_root.as_str() {
                if !path.is_empty() {
                    *destination_root =
                        Value::String(fixture_root.join(path).to_string_lossy().into_owned());
                }
            }
        }
    }
    resolved
}

fn resolve_session_inspection_expected_paths(
    value: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = value.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(entrypoint_report) =
            section.get_mut("entrypoint_report").and_then(Value::as_object_mut)
        {
            if let Some(runner_request) = entrypoint_report.get_mut("runner_request") {
                *runner_request =
                    resolve_runner_request_fixture_paths(runner_request, fixture_root);
            }
        }
        if let Some(session_resolution) =
            section.get_mut("session_resolution").and_then(Value::as_object_mut)
        {
            if let Some(runner_request) = session_resolution.get_mut("runner_request") {
                *runner_request =
                    resolve_runner_request_fixture_paths(runner_request, fixture_root);
            }
            if let Some(session_request) =
                session_resolution.get_mut("session_request").and_then(Value::as_object_mut)
            {
                if let Some(resolved_options) = session_request.get_mut("resolved_options") {
                    if !resolved_options.is_null() {
                        *resolved_options =
                            resolve_runner_request_fixture_paths(resolved_options, fixture_root);
                    }
                }
            }
        }
    }
    resolved
}

fn resolve_session_dispatch_expected_paths(value: &Value, fixture_root: &std::path::Path) -> Value {
    let mut resolved = value.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(inspection) = section.get_mut("inspection") {
            if !inspection.is_null() {
                *inspection = resolve_session_inspection_expected_paths(inspection, fixture_root);
            }
        }
    }
    resolved
}

fn resolve_session_inspection_envelope_fixture_paths(
    fixture: &Value,
    fixture_root: &std::path::Path,
) -> Value {
    let mut resolved = fixture.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(inspection) = section.get_mut("inspection") {
            *inspection = resolve_session_inspection_expected_paths(inspection, fixture_root);
        }
    }
    resolved
}

fn resolve_session_outcome_expected_paths(value: &Value, fixture_root: &std::path::Path) -> Value {
    let mut resolved = value.clone();
    if let Some(section) = resolved.as_object_mut() {
        if let Some(session_report) =
            section.get_mut("session_report").and_then(Value::as_object_mut)
        {
            if let Some(mode) = session_report.get("mode").cloned() {
                session_report.insert("mode".to_string(), mode);
            }
        }
    }
    let _ = fixture_root;
    resolved
}

fn multi_family_merge_callback(
    entry: &TemplateExecutionPlanEntry,
) -> ast_merge::MergeResult<String> {
    ast_template::merge_prepared_content_from_registry(
        &HashMap::from([
            ("markdown".to_string(), markdown_adapter as FamilyMergeAdapter),
            ("ruby".to_string(), ruby_adapter as FamilyMergeAdapter),
            ("toml".to_string(), toml_adapter as FamilyMergeAdapter),
        ]),
        entry,
    )
}

fn markdown_adapter(entry: &TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String> {
    let template = entry.prepared_template_content.clone().unwrap_or_default();
    let destination = entry.destination_content.clone().unwrap_or_default();
    merge_markdown(&template, &destination, MarkdownDialect::Markdown)
}

fn toml_adapter(entry: &TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String> {
    let template = entry.prepared_template_content.clone().unwrap_or_default();
    let destination = entry.destination_content.clone().unwrap_or_default();
    merge_toml(&template, &destination, TomlDialect::Toml, None)
}

fn ruby_adapter(entry: &TemplateExecutionPlanEntry) -> ast_merge::MergeResult<String> {
    let template = entry.prepared_template_content.clone().unwrap_or_default();
    let destination = entry.destination_content.clone().unwrap_or_default();
    merge_ruby(&template, &destination, RubyDialect::Ruby)
}

#[test]
fn the_default_template_registry_walks_into_empty_ruby_blocks() {
    let root =
        std::env::temp_dir().join(format!("structuredmerge-template-walk-{}", std::process::id()));
    let template = root.join("template");
    let destination = root.join("destination");
    fs::create_dir_all(&template).unwrap();
    fs::create_dir_all(&destination).unwrap();
    fs::write(template.join("Gemfile"), "group :test do\n  gem 'rspec'\nend\n").unwrap();
    fs::write(destination.join("Gemfile"), "group :test do\nend # current\n").unwrap();

    apply_template_directory_session_with_default_registry_to_directory(
        &template,
        &destination,
        &TemplateDestinationContext::default(),
        TemplateStrategy::Merge,
        &[],
        &HashMap::new(),
        None,
        &default_template_token_config(),
    )
    .unwrap();
    let actual = fs::read_to_string(destination.join("Gemfile")).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert_eq!(actual, "group :test do\n  gem 'rspec'\nend # current\n");
}
