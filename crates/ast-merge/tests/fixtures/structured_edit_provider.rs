//! Structured-edit provider contracts.

use super::*;

#[test]
fn conforms_to_slice_453_structured_edit_provider_execution_request_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_request",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let execution_request = serde_json::from_value::<StructuredEditProviderExecutionRequest>(
            case["execution_request"].clone(),
        )
        .expect("provider execution request should deserialize");
        let round_tripped = serde_json::from_value::<StructuredEditProviderExecutionRequest>(
            serde_json::to_value(&execution_request)
                .expect("provider execution request should serialize"),
        )
        .expect("provider execution request should deserialize after roundtrip");

        assert_eq!(round_tripped, execution_request);
    }
}

#[test]
fn conforms_to_slice_454_structured_edit_provider_execution_request_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_request_envelope",
    ));
    let execution_request = serde_json::from_value::<StructuredEditProviderExecutionRequest>(
        fixture["structured_edit_provider_execution_request"].clone(),
    )
    .expect("provider execution request should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionRequestEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_request_envelope(&execution_request), expected);
    assert_eq!(
        import_structured_edit_provider_execution_request_envelope(&expected),
        Ok(execution_request)
    );
}

#[test]
fn conforms_to_slice_455_structured_edit_provider_execution_request_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_request_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionRequestEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_request_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_456_structured_edit_provider_execution_request_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_request_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionRequestEnvelope>(
        fixture["structured_edit_provider_execution_request_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionRequest>(
        fixture["expected_execution_request"].clone(),
    )
    .expect("expected execution request should deserialize");

    assert_eq!(import_structured_edit_provider_execution_request_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionRequestEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_request_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_461_structured_edit_provider_execution_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_application",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let application = serde_json::from_value::<StructuredEditProviderExecutionApplication>(
            case["application"].clone(),
        )
        .expect("provider execution application should deserialize");
        let round_tripped = serde_json::from_value::<StructuredEditProviderExecutionApplication>(
            serde_json::to_value(&application)
                .expect("provider execution application should serialize"),
        )
        .expect("provider execution application should deserialize after roundtrip");

        assert_eq!(round_tripped, application);
    }
}

#[test]
fn conforms_to_slice_469_structured_edit_provider_execution_dispatch_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_dispatch",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let dispatch = serde_json::from_value::<StructuredEditProviderExecutionDispatch>(
            case["dispatch"].clone(),
        )
        .expect("provider execution dispatch should deserialize");
        let round_tripped = serde_json::from_value::<StructuredEditProviderExecutionDispatch>(
            serde_json::to_value(&dispatch).expect("provider execution dispatch should serialize"),
        )
        .expect("provider execution dispatch should deserialize after roundtrip");

        assert_eq!(round_tripped, dispatch);
    }
}

#[test]
fn conforms_to_slice_470_structured_edit_provider_execution_dispatch_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_dispatch_envelope",
    ));
    let dispatch = serde_json::from_value::<StructuredEditProviderExecutionDispatch>(
        fixture["structured_edit_provider_execution_dispatch"].clone(),
    )
    .expect("provider execution dispatch should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionDispatchEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("dispatch envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_dispatch_envelope(&dispatch), expected);
    assert_eq!(
        import_structured_edit_provider_execution_dispatch_envelope(&expected),
        Ok(dispatch)
    );
}

#[test]
fn conforms_to_slice_471_structured_edit_provider_execution_dispatch_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_dispatch_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionDispatchEnvelope>(
            case["envelope"].clone(),
        )
        .expect("dispatch envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_dispatch_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_472_structured_edit_provider_execution_dispatch_envelope_application_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_dispatch_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionDispatchEnvelope>(
        fixture["structured_edit_provider_execution_dispatch_envelope"].clone(),
    )
    .expect("dispatch envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionDispatch>(
        fixture["expected_dispatch"].clone(),
    )
    .expect("expected dispatch should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_dispatch_envelope(&envelope),
        Ok(expected)
    );

    for case in fixture["cases"].as_array().expect("cases should be an array") {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionDispatchEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_dispatch_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_477_structured_edit_provider_execution_outcome_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_outcome",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let outcome = serde_json::from_value::<StructuredEditProviderExecutionOutcome>(
            case["outcome"].clone(),
        )
        .expect("provider execution outcome should deserialize");
        let round_tripped = serde_json::from_value::<StructuredEditProviderExecutionOutcome>(
            serde_json::to_value(&outcome).expect("provider execution outcome should serialize"),
        )
        .expect("provider execution outcome should deserialize after roundtrip");

        assert_eq!(round_tripped, outcome);
    }
}

#[test]
fn conforms_to_slice_478_structured_edit_provider_execution_outcome_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_outcome_envelope",
    ));
    let outcome = serde_json::from_value::<StructuredEditProviderExecutionOutcome>(
        fixture["structured_edit_provider_execution_outcome"].clone(),
    )
    .expect("provider execution outcome should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionOutcomeEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("outcome envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_outcome_envelope(&outcome), expected);
    assert_eq!(import_structured_edit_provider_execution_outcome_envelope(&expected), Ok(outcome));
}

#[test]
fn conforms_to_slice_479_structured_edit_provider_execution_outcome_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_outcome_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionOutcomeEnvelope>(
            case["envelope"].clone(),
        )
        .expect("outcome envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_outcome_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_480_structured_edit_provider_execution_outcome_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_outcome_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionOutcomeEnvelope>(
        fixture["structured_edit_provider_execution_outcome_envelope"].clone(),
    )
    .expect("outcome envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionOutcome>(
        fixture["expected_outcome"].clone(),
    )
    .expect("expected outcome should deserialize");

    assert_eq!(import_structured_edit_provider_execution_outcome_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionOutcomeEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_outcome_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_481_structured_edit_provider_batch_execution_outcome_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_outcome",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch = serde_json::from_value::<StructuredEditProviderBatchExecutionOutcome>(
            case["batch_outcome"].clone(),
        )
        .expect("provider batch execution outcome should deserialize");
        let round_tripped = serde_json::from_value::<StructuredEditProviderBatchExecutionOutcome>(
            serde_json::to_value(&batch)
                .expect("provider batch execution outcome should serialize"),
        )
        .expect("provider batch execution outcome should deserialize after roundtrip");

        assert_eq!(round_tripped, batch);
    }
}

#[test]
fn conforms_to_slice_482_structured_edit_provider_batch_execution_outcome_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_outcome_envelope",
    ));
    let batch = serde_json::from_value::<StructuredEditProviderBatchExecutionOutcome>(
        fixture["structured_edit_provider_batch_execution_outcome"].clone(),
    )
    .expect("provider batch execution outcome should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionOutcomeEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_batch_execution_outcome_envelope(&batch), expected);
    assert_eq!(
        import_structured_edit_provider_batch_execution_outcome_envelope(&expected),
        Ok(batch)
    );
}

#[test]
fn conforms_to_slice_483_structured_edit_provider_batch_execution_outcome_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_outcome_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope =
            serde_json::from_value::<StructuredEditProviderBatchExecutionOutcomeEnvelope>(
                case["envelope"].clone(),
            )
            .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_outcome_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_484_structured_edit_provider_batch_execution_outcome_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_outcome_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderBatchExecutionOutcomeEnvelope>(
        fixture["structured_edit_provider_batch_execution_outcome_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionOutcome>(
        fixture["expected_batch_outcome"].clone(),
    )
    .expect("expected batch outcome should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_outcome_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionOutcomeEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_outcome_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_485_structured_edit_provider_execution_provenance_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_provenance",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let provenance = serde_json::from_value::<StructuredEditProviderExecutionProvenance>(
            case["provenance"].clone(),
        )
        .expect("provider execution provenance should deserialize");
        let round_tripped = serde_json::from_value::<StructuredEditProviderExecutionProvenance>(
            serde_json::to_value(&provenance)
                .expect("provider execution provenance should serialize"),
        )
        .expect("provider execution provenance should deserialize after roundtrip");

        assert_eq!(round_tripped, provenance);
    }
}

#[test]
fn conforms_to_slice_486_structured_edit_provider_execution_provenance_transport_envelope_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_provenance_envelope",
    ));
    let provenance = serde_json::from_value::<StructuredEditProviderExecutionProvenance>(
        fixture["structured_edit_provider_execution_provenance"].clone(),
    )
    .expect("provider execution provenance should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionProvenanceEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_provenance_envelope(&provenance), expected);
    assert_eq!(
        import_structured_edit_provider_execution_provenance_envelope(&expected),
        Ok(provenance)
    );
}

#[test]
fn conforms_to_slice_487_structured_edit_provider_execution_provenance_transport_rejection_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_provenance_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionProvenanceEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_provenance_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_488_structured_edit_provider_execution_provenance_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_provenance_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionProvenanceEnvelope>(
        fixture["structured_edit_provider_execution_provenance_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionProvenance>(
        fixture["expected_provenance"].clone(),
    )
    .expect("expected provenance should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_provenance_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionProvenanceEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_provenance_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_489_structured_edit_provider_batch_execution_provenance_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_provenance",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch = serde_json::from_value::<StructuredEditProviderBatchExecutionProvenance>(
            case["batch_provenance"].clone(),
        )
        .expect("provider batch execution provenance should deserialize");
        let round_tripped =
            serde_json::from_value::<StructuredEditProviderBatchExecutionProvenance>(
                serde_json::to_value(&batch)
                    .expect("provider batch execution provenance should serialize"),
            )
            .expect("provider batch execution provenance should deserialize after roundtrip");

        assert_eq!(round_tripped, batch);
    }
}

#[test]
fn conforms_to_slice_490_structured_edit_provider_batch_execution_provenance_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_provenance_envelope",
    ));
    let batch = serde_json::from_value::<StructuredEditProviderBatchExecutionProvenance>(
        fixture["structured_edit_provider_batch_execution_provenance"].clone(),
    )
    .expect("provider batch execution provenance should deserialize");
    let expected =
        serde_json::from_value::<StructuredEditProviderBatchExecutionProvenanceEnvelope>(
            fixture["expected_envelope"].clone(),
        )
        .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_batch_execution_provenance_envelope(&batch), expected);
    assert_eq!(
        import_structured_edit_provider_batch_execution_provenance_envelope(&expected),
        Ok(batch)
    );
}

#[test]
fn conforms_to_slice_491_structured_edit_provider_batch_execution_provenance_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_provenance_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionProvenanceEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_provenance_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_492_structured_edit_provider_batch_execution_provenance_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_provenance_envelope_application",
    ));
    let envelope =
        serde_json::from_value::<StructuredEditProviderBatchExecutionProvenanceEnvelope>(
            fixture["structured_edit_provider_batch_execution_provenance_envelope"].clone(),
        )
        .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionProvenance>(
        fixture["expected_batch_provenance"].clone(),
    )
    .expect("expected batch provenance should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_provenance_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionProvenanceEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_provenance_envelope(&rejected_envelope,),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_493_structured_edit_provider_execution_replay_bundle_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_replay_bundle",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let replay_bundle = serde_json::from_value::<StructuredEditProviderExecutionReplayBundle>(
            case["replay_bundle"].clone(),
        )
        .expect("replay bundle should deserialize");
        let roundtrip = serde_json::to_value(&replay_bundle).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderExecutionReplayBundle>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, replay_bundle);
    }
}

#[test]
fn conforms_to_slice_494_structured_edit_provider_execution_replay_bundle_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_replay_bundle_envelope",
    ));
    let replay_bundle = serde_json::from_value::<StructuredEditProviderExecutionReplayBundle>(
        fixture["structured_edit_provider_execution_replay_bundle"].clone(),
    )
    .expect("replay bundle should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionReplayBundleEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_replay_bundle_envelope(&replay_bundle), expected);
    assert_eq!(
        import_structured_edit_provider_execution_replay_bundle_envelope(&expected),
        Ok(replay_bundle)
    );
}

#[test]
fn conforms_to_slice_495_structured_edit_provider_execution_replay_bundle_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_replay_bundle_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope =
            serde_json::from_value::<StructuredEditProviderExecutionReplayBundleEnvelope>(
                case["envelope"].clone(),
            )
            .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_replay_bundle_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_496_structured_edit_provider_execution_replay_bundle_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_replay_bundle_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionReplayBundleEnvelope>(
        fixture["structured_edit_provider_execution_replay_bundle_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionReplayBundle>(
        fixture["expected_replay_bundle"].clone(),
    )
    .expect("replay bundle should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_replay_bundle_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReplayBundleEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_replay_bundle_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_497_structured_edit_provider_batch_execution_replay_bundle_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_replay_bundle",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_replay_bundle = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReplayBundle,
        >(case["batch_replay_bundle"].clone())
        .expect("batch replay bundle should deserialize");
        let roundtrip =
            serde_json::to_value(&batch_replay_bundle).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderBatchExecutionReplayBundle>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_replay_bundle);
    }
}

#[test]
fn conforms_to_slice_498_structured_edit_provider_batch_execution_replay_bundle_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_replay_bundle_envelope",
    ));
    let batch_replay_bundle =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReplayBundle>(
            fixture["structured_edit_provider_batch_execution_replay_bundle"].clone(),
        )
        .expect("batch replay bundle should deserialize");
    let expected =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReplayBundleEnvelope>(
            fixture["expected_envelope"].clone(),
        )
        .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_replay_bundle_envelope(&batch_replay_bundle),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_replay_bundle_envelope(&expected),
        Ok(batch_replay_bundle)
    );
}

#[test]
fn conforms_to_slice_499_structured_edit_provider_batch_execution_replay_bundle_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_replay_bundle_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReplayBundleEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_replay_bundle_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_500_structured_edit_provider_batch_execution_replay_bundle_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_replay_bundle_envelope_application",
    ));
    let envelope =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReplayBundleEnvelope>(
            fixture["structured_edit_provider_batch_execution_replay_bundle_envelope"].clone(),
        )
        .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionReplayBundle>(
        fixture["expected_batch_replay_bundle"].clone(),
    )
    .expect("batch replay bundle should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_replay_bundle_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReplayBundleEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_replay_bundle_envelope(
                &rejected_envelope,
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_501_structured_edit_provider_executor_profile_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_profile",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let executor_profile = serde_json::from_value::<StructuredEditProviderExecutorProfile>(
            case["executor_profile"].clone(),
        )
        .expect("executor profile should deserialize");
        let roundtrip =
            serde_json::to_value(&executor_profile).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutorProfile>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, executor_profile);
    }
}

#[test]
fn conforms_to_slice_693_structured_edit_provider_executor_operation_triad_profile_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_operation_triad_profile",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let executor_profile = serde_json::from_value::<StructuredEditProviderExecutorProfile>(
            case["executor_profile"].clone(),
        )
        .expect("provider executor operation triad profile should deserialize");
        let roundtrip = serde_json::to_value(&executor_profile)
            .expect("operation triad profile should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutorProfile>(roundtrip)
            .expect("operation triad profile should deserialize after roundtrip");

        assert_eq!(decoded, executor_profile);
    }
}

#[test]
fn conforms_to_slice_502_structured_edit_provider_executor_profile_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_profile_envelope",
    ));
    let executor_profile = serde_json::from_value::<StructuredEditProviderExecutorProfile>(
        fixture["structured_edit_provider_executor_profile"].clone(),
    )
    .expect("executor profile should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorProfileEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_executor_profile_envelope(&executor_profile), expected);
    assert_eq!(
        import_structured_edit_provider_executor_profile_envelope(&expected),
        Ok(executor_profile)
    );
}

#[test]
fn conforms_to_slice_503_structured_edit_provider_executor_profile_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_profile_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutorProfileEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_profile_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_504_structured_edit_provider_executor_profile_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_profile_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutorProfileEnvelope>(
        fixture["structured_edit_provider_executor_profile_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorProfile>(
        fixture["expected_executor_profile"].clone(),
    )
    .expect("executor profile should deserialize");

    assert_eq!(import_structured_edit_provider_executor_profile_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutorProfileEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_profile_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_505_structured_edit_provider_executor_registry_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_registry",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let executor_registry = serde_json::from_value::<StructuredEditProviderExecutorRegistry>(
            case["executor_registry"].clone(),
        )
        .expect("executor registry should deserialize");
        let roundtrip =
            serde_json::to_value(&executor_registry).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutorRegistry>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, executor_registry);
    }
}

#[test]
fn conforms_to_slice_506_structured_edit_provider_executor_registry_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_registry_envelope",
    ));
    let executor_registry = serde_json::from_value::<StructuredEditProviderExecutorRegistry>(
        fixture["structured_edit_provider_executor_registry"].clone(),
    )
    .expect("executor registry should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorRegistryEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_executor_registry_envelope(&executor_registry), expected);
    assert_eq!(
        import_structured_edit_provider_executor_registry_envelope(&expected),
        Ok(executor_registry)
    );
}

#[test]
fn conforms_to_slice_507_structured_edit_provider_executor_registry_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_registry_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutorRegistryEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_registry_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_508_structured_edit_provider_executor_registry_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_registry_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutorRegistryEnvelope>(
        fixture["structured_edit_provider_executor_registry_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorRegistry>(
        fixture["expected_executor_registry"].clone(),
    )
    .expect("executor registry should deserialize");

    assert_eq!(import_structured_edit_provider_executor_registry_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutorRegistryEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_registry_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_509_structured_edit_provider_executor_selection_policy_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_selection_policy",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let selection_policy = serde_json::from_value::<
            StructuredEditProviderExecutorSelectionPolicy,
        >(case["selection_policy"].clone())
        .expect("selection policy should deserialize");
        let roundtrip =
            serde_json::to_value(&selection_policy).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderExecutorSelectionPolicy>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, selection_policy);
    }
}

#[test]
fn conforms_to_slice_510_structured_edit_provider_executor_selection_policy_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_selection_policy_envelope",
    ));
    let selection_policy = serde_json::from_value::<StructuredEditProviderExecutorSelectionPolicy>(
        fixture["structured_edit_provider_executor_selection_policy"].clone(),
    )
    .expect("selection policy should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorSelectionPolicyEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_executor_selection_policy_envelope(&selection_policy),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_executor_selection_policy_envelope(&expected),
        Ok(selection_policy)
    );
}

#[test]
fn conforms_to_slice_511_structured_edit_provider_executor_selection_policy_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_selection_policy_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderExecutorSelectionPolicyEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_selection_policy_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_512_structured_edit_provider_executor_selection_policy_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_selection_policy_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutorSelectionPolicyEnvelope>(
        fixture["structured_edit_provider_executor_selection_policy_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorSelectionPolicy>(
        fixture["expected_selection_policy"].clone(),
    )
    .expect("selection policy should deserialize");

    assert_eq!(
        import_structured_edit_provider_executor_selection_policy_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutorSelectionPolicyEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_selection_policy_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_513_structured_edit_provider_executor_resolution_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_resolution",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let executor_resolution =
            serde_json::from_value::<StructuredEditProviderExecutorResolution>(
                case["executor_resolution"].clone(),
            )
            .expect("executor resolution should deserialize");
        let roundtrip =
            serde_json::to_value(&executor_resolution).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutorResolution>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, executor_resolution);
    }
}

#[test]
fn conforms_to_slice_514_structured_edit_provider_executor_resolution_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_resolution_envelope",
    ));
    let executor_resolution = serde_json::from_value::<StructuredEditProviderExecutorResolution>(
        fixture["structured_edit_provider_executor_resolution"].clone(),
    )
    .expect("executor resolution should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorResolutionEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_executor_resolution_envelope(&executor_resolution),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_executor_resolution_envelope(&expected),
        Ok(executor_resolution)
    );
}

#[test]
fn conforms_to_slice_515_structured_edit_provider_executor_resolution_transport_rejection_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_resolution_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutorResolutionEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_resolution_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_516_structured_edit_provider_executor_resolution_envelope_application_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_executor_resolution_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutorResolutionEnvelope>(
        fixture["structured_edit_provider_executor_resolution_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutorResolution>(
        fixture["expected_executor_resolution"].clone(),
    )
    .expect("executor resolution should deserialize");

    assert_eq!(
        import_structured_edit_provider_executor_resolution_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutorResolutionEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_executor_resolution_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_517_structured_edit_provider_execution_plan_fixture() {
    let fixture =
        read_fixture_from_path(diagnostics_fixture_path("structured_edit_provider_execution_plan"));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let execution_plan = serde_json::from_value::<StructuredEditProviderExecutionPlan>(
            case["execution_plan"].clone(),
        )
        .expect("execution plan should deserialize");
        let roundtrip = serde_json::to_value(&execution_plan).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutionPlan>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, execution_plan);
    }
}

#[test]
fn conforms_to_slice_525_structured_edit_provider_execution_handoff_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_handoff",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let execution_handoff = serde_json::from_value::<StructuredEditProviderExecutionHandoff>(
            case["execution_handoff"].clone(),
        )
        .expect("execution handoff should deserialize");
        let roundtrip =
            serde_json::to_value(&execution_handoff).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutionHandoff>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, execution_handoff);
    }
}

#[test]
fn conforms_to_slice_526_structured_edit_provider_execution_handoff_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_handoff_envelope",
    ));
    let execution_handoff = serde_json::from_value::<StructuredEditProviderExecutionHandoff>(
        fixture["structured_edit_provider_execution_handoff"].clone(),
    )
    .expect("execution handoff should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionHandoffEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_handoff_envelope(&execution_handoff), expected);
    assert_eq!(
        import_structured_edit_provider_execution_handoff_envelope(&expected),
        Ok(execution_handoff)
    );
}

#[test]
fn conforms_to_slice_527_structured_edit_provider_execution_handoff_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_handoff_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionHandoffEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_handoff_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_528_structured_edit_provider_execution_handoff_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_handoff_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionHandoffEnvelope>(
        fixture["structured_edit_provider_execution_handoff_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionHandoff>(
        fixture["expected_execution_handoff"].clone(),
    )
    .expect("execution handoff should deserialize");

    assert_eq!(import_structured_edit_provider_execution_handoff_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionHandoffEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_handoff_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_533_structured_edit_provider_execution_invocation_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_invocation",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let execution_invocation = serde_json::from_value::<
            StructuredEditProviderExecutionInvocation,
        >(case["execution_invocation"].clone())
        .expect("execution invocation should deserialize");
        let roundtrip =
            serde_json::to_value(&execution_invocation).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderExecutionInvocation>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, execution_invocation);
    }
}

#[test]
fn conforms_to_slice_534_structured_edit_provider_execution_invocation_transport_envelope_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_invocation_envelope",
    ));
    let execution_invocation = serde_json::from_value::<StructuredEditProviderExecutionInvocation>(
        fixture["structured_edit_provider_execution_invocation"].clone(),
    )
    .expect("execution invocation should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionInvocationEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_execution_invocation_envelope(&execution_invocation),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_execution_invocation_envelope(&expected),
        Ok(execution_invocation)
    );
}

#[test]
fn conforms_to_slice_535_structured_edit_provider_execution_invocation_transport_rejection_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_invocation_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionInvocationEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_invocation_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_536_structured_edit_provider_execution_invocation_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_invocation_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionInvocationEnvelope>(
        fixture["structured_edit_provider_execution_invocation_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionInvocation>(
        fixture["expected_execution_invocation"].clone(),
    )
    .expect("execution invocation should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_invocation_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionInvocationEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_invocation_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_537_structured_edit_provider_batch_execution_invocation_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_invocation",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_execution_invocation = serde_json::from_value::<
            StructuredEditProviderBatchExecutionInvocation,
        >(case["batch_execution_invocation"].clone())
        .expect("batch execution invocation should deserialize");
        let roundtrip =
            serde_json::to_value(&batch_execution_invocation).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderBatchExecutionInvocation>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_execution_invocation);
    }
}

#[test]
fn conforms_to_slice_538_structured_edit_provider_batch_execution_invocation_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_invocation_envelope",
    ));
    let batch_execution_invocation =
        serde_json::from_value::<StructuredEditProviderBatchExecutionInvocation>(
            fixture["structured_edit_provider_batch_execution_invocation"].clone(),
        )
        .expect("batch execution invocation should deserialize");
    let expected =
        serde_json::from_value::<StructuredEditProviderBatchExecutionInvocationEnvelope>(
            fixture["expected_envelope"].clone(),
        )
        .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_invocation_envelope(&batch_execution_invocation),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_invocation_envelope(&expected),
        Ok(batch_execution_invocation)
    );
}

#[test]
fn conforms_to_slice_539_structured_edit_provider_batch_execution_invocation_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_invocation_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionInvocationEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_invocation_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_540_structured_edit_provider_batch_execution_invocation_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_invocation_envelope_application",
    ));
    let envelope =
        serde_json::from_value::<StructuredEditProviderBatchExecutionInvocationEnvelope>(
            fixture["structured_edit_provider_batch_execution_invocation_envelope"].clone(),
        )
        .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionInvocation>(
        fixture["expected_batch_execution_invocation"].clone(),
    )
    .expect("batch execution invocation should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_invocation_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionInvocationEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_invocation_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_541_structured_edit_provider_execution_run_result_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_run_result",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let execution_run_result =
            serde_json::from_value::<StructuredEditProviderExecutionRunResult>(
                case["execution_run_result"].clone(),
            )
            .expect("execution run result should deserialize");
        let roundtrip =
            serde_json::to_value(&execution_run_result).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutionRunResult>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, execution_run_result);
    }
}

#[test]
fn conforms_to_slice_542_structured_edit_provider_execution_run_result_transport_envelope_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_run_result_envelope",
    ));
    let execution_run_result = serde_json::from_value::<StructuredEditProviderExecutionRunResult>(
        fixture["structured_edit_provider_execution_run_result"].clone(),
    )
    .expect("execution run result should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionRunResultEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_execution_run_result_envelope(&execution_run_result),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_execution_run_result_envelope(&expected),
        Ok(execution_run_result)
    );
}

#[test]
fn conforms_to_slice_543_structured_edit_provider_execution_run_result_transport_rejection_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_run_result_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionRunResultEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_run_result_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_544_structured_edit_provider_execution_run_result_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_run_result_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionRunResultEnvelope>(
        fixture["structured_edit_provider_execution_run_result_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionRunResult>(
        fixture["expected_execution_run_result"].clone(),
    )
    .expect("execution run result should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_run_result_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionRunResultEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_run_result_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_545_structured_edit_provider_batch_execution_run_result_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_run_result",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_execution_run_result = serde_json::from_value::<
            StructuredEditProviderBatchExecutionRunResult,
        >(case["batch_execution_run_result"].clone())
        .expect("batch execution run result should deserialize");
        let roundtrip =
            serde_json::to_value(&batch_execution_run_result).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderBatchExecutionRunResult>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_execution_run_result);
    }
}

#[test]
fn conforms_to_slice_546_structured_edit_provider_batch_execution_run_result_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_run_result_envelope",
    ));
    let batch_execution_run_result =
        serde_json::from_value::<StructuredEditProviderBatchExecutionRunResult>(
            fixture["structured_edit_provider_batch_execution_run_result"].clone(),
        )
        .expect("batch execution run result should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionRunResultEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_run_result_envelope(&batch_execution_run_result),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_run_result_envelope(&expected),
        Ok(batch_execution_run_result)
    );
}

#[test]
fn conforms_to_slice_547_structured_edit_provider_batch_execution_run_result_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_run_result_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionRunResultEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_run_result_envelope(&envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_548_structured_edit_provider_batch_execution_run_result_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_run_result_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderBatchExecutionRunResultEnvelope>(
        fixture["structured_edit_provider_batch_execution_run_result_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionRunResult>(
        fixture["expected_batch_execution_run_result"].clone(),
    )
    .expect("expected batch execution run result should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_run_result_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionRunResultEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_run_result_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_549_structured_edit_provider_execution_receipt_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let execution_receipt = serde_json::from_value::<StructuredEditProviderExecutionReceipt>(
            case["execution_receipt"].clone(),
        )
        .expect("execution receipt should deserialize");
        let roundtrip =
            serde_json::to_value(&execution_receipt).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderExecutionReceipt>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, execution_receipt);
    }
}

#[test]
fn conforms_to_slice_550_structured_edit_provider_execution_receipt_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_envelope",
    ));
    let execution_receipt = serde_json::from_value::<StructuredEditProviderExecutionReceipt>(
        fixture["structured_edit_provider_execution_receipt"].clone(),
    )
    .expect("execution receipt should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionReceiptEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_receipt_envelope(&execution_receipt), expected);
    assert_eq!(
        import_structured_edit_provider_execution_receipt_envelope(&expected),
        Ok(execution_receipt)
    );
}

#[test]
fn conforms_to_slice_551_structured_edit_provider_execution_receipt_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionReceiptEnvelope>(
            case["envelope"].clone(),
        )
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_envelope(&envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_552_structured_edit_provider_execution_receipt_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionReceiptEnvelope>(
        fixture["structured_edit_provider_execution_receipt_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionReceipt>(
        fixture["expected_execution_receipt"].clone(),
    )
    .expect("expected execution receipt should deserialize");

    assert_eq!(import_structured_edit_provider_execution_receipt_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_553_structured_edit_provider_batch_execution_receipt_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_execution_receipt = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceipt,
        >(case["batch_execution_receipt"].clone())
        .expect("batch execution receipt should deserialize");
        let roundtrip =
            serde_json::to_value(&batch_execution_receipt).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderBatchExecutionReceipt>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_execution_receipt);
    }
}

#[test]
fn conforms_to_slice_554_structured_edit_provider_batch_execution_receipt_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_envelope",
    ));
    let batch_execution_receipt =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceipt>(
            fixture["structured_edit_provider_batch_execution_receipt"].clone(),
        )
        .expect("batch execution receipt should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_receipt_envelope(&batch_execution_receipt),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_envelope(&expected),
        Ok(batch_execution_receipt)
    );
}

#[test]
fn conforms_to_slice_555_structured_edit_provider_batch_execution_receipt_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope =
            serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptEnvelope>(
                case["envelope"].clone(),
            )
            .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_envelope(&envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_556_structured_edit_provider_batch_execution_receipt_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptEnvelope>(
        fixture["structured_edit_provider_batch_execution_receipt_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionReceipt>(
        fixture["expected_batch_execution_receipt"].clone(),
    )
    .expect("expected batch execution receipt should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_557_structured_edit_provider_execution_receipt_replay_request_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_request",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let receipt_replay_request = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayRequest,
        >(case["receipt_replay_request"].clone())
        .expect("receipt replay request should deserialize");
        let roundtrip =
            serde_json::to_value(&receipt_replay_request).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayRequest>(
                roundtrip,
            )
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, receipt_replay_request);
    }
}

#[test]
fn conforms_to_slice_558_structured_edit_provider_execution_receipt_replay_request_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_request_envelope",
    ));
    let receipt_replay_request =
        serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayRequest>(
            fixture["structured_edit_provider_execution_receipt_replay_request"].clone(),
        )
        .expect("receipt replay request should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderExecutionReceiptReplayRequestEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_execution_receipt_replay_request_envelope(&receipt_replay_request),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_execution_receipt_replay_request_envelope(&expected),
        Ok(receipt_replay_request)
    );
}

#[test]
fn conforms_to_slice_559_structured_edit_provider_execution_receipt_replay_request_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_request_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayRequestEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_request_envelope(&envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_560_structured_edit_provider_execution_receipt_replay_request_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_request_envelope_application",
    ));
    let envelope =
        serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayRequestEnvelope>(
            fixture["structured_edit_provider_execution_receipt_replay_request_envelope"].clone(),
        )
        .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayRequest>(
        fixture["expected_receipt_replay_request"].clone(),
    )
    .expect("expected receipt replay request should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_receipt_replay_request_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayRequestEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_request_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_561_structured_edit_provider_batch_execution_receipt_replay_request_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_request",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_receipt_replay_request = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayRequest,
        >(case["batch_receipt_replay_request"].clone())
        .expect("batch receipt replay request should deserialize");
        let roundtrip = serde_json::to_value(&batch_receipt_replay_request)
            .expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayRequest,
        >(roundtrip)
        .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_receipt_replay_request);
    }
}

#[test]
fn conforms_to_slice_562_structured_edit_provider_batch_execution_receipt_replay_request_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_request_envelope",
    ));
    let batch_receipt_replay_request =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplayRequest>(
            fixture["structured_edit_provider_batch_execution_receipt_replay_request"].clone(),
        )
        .expect("batch receipt replay request should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayRequestEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_receipt_replay_request_envelope(
            &batch_receipt_replay_request
        ),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_replay_request_envelope(&expected),
        Ok(batch_receipt_replay_request)
    );
}

#[test]
fn conforms_to_slice_563_structured_edit_provider_batch_execution_receipt_replay_request_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_request_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayRequestEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_request_envelope(
                &envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_564_structured_edit_provider_batch_execution_receipt_replay_request_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_request_envelope_application",
    ));
    let envelope = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayRequestEnvelope,
    >(
        fixture["structured_edit_provider_batch_execution_receipt_replay_request_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplayRequest>(
            fixture["expected_batch_receipt_replay_request"].clone(),
        )
        .expect("expected batch receipt replay request should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_replay_request_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayRequestEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_request_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_565_structured_edit_provider_execution_receipt_replay_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_application",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let receipt_replay_application = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayApplication,
        >(case["receipt_replay_application"].clone())
        .expect("receipt replay application should deserialize");
        let roundtrip =
            serde_json::to_value(&receipt_replay_application).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayApplication,
        >(roundtrip)
        .expect("roundtrip should deserialize");

        assert_eq!(decoded, receipt_replay_application);
    }
}

#[test]
fn conforms_to_slice_566_structured_edit_provider_execution_receipt_replay_application_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_application_envelope",
    ));
    let receipt_replay_application =
        serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayApplication>(
            fixture["structured_edit_provider_execution_receipt_replay_application"].clone(),
        )
        .expect("receipt replay application should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderExecutionReceiptReplayApplicationEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_execution_receipt_replay_application_envelope(
            &receipt_replay_application
        ),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_execution_receipt_replay_application_envelope(&expected),
        Ok(receipt_replay_application)
    );
}

#[test]
fn conforms_to_slice_567_structured_edit_provider_execution_receipt_replay_application_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_application_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayApplicationEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_application_envelope(
                &envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_568_structured_edit_provider_execution_receipt_replay_application_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_application_envelope_application",
    ));
    let envelope = serde_json::from_value::<
        StructuredEditProviderExecutionReceiptReplayApplicationEnvelope,
    >(
        fixture["structured_edit_provider_execution_receipt_replay_application_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected =
        serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayApplication>(
            fixture["expected_receipt_replay_application"].clone(),
        )
        .expect("expected receipt replay application should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_receipt_replay_application_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayApplicationEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_application_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_569_structured_edit_provider_batch_execution_receipt_replay_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_application",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_receipt_replay_application =
            serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplayApplication>(
                case["batch_receipt_replay_application"].clone(),
            )
            .expect("batch receipt replay application should deserialize");
        let roundtrip = serde_json::to_value(&batch_receipt_replay_application)
            .expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayApplication,
        >(roundtrip)
        .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_receipt_replay_application);
    }
}

#[test]
fn conforms_to_slice_570_structured_edit_provider_batch_execution_receipt_replay_application_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_application_envelope",
    ));
    let batch_receipt_replay_application =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplayApplication>(
            fixture["structured_edit_provider_batch_execution_receipt_replay_application"].clone(),
        )
        .expect("batch receipt replay application should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayApplicationEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_receipt_replay_application_envelope(
            &batch_receipt_replay_application
        ),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_replay_application_envelope(
            &expected
        ),
        Ok(batch_receipt_replay_application)
    );
}

#[test]
fn conforms_to_slice_571_structured_edit_provider_batch_execution_receipt_replay_application_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_application_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayApplicationEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_application_envelope(
                &envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_572_structured_edit_provider_batch_execution_receipt_replay_application_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_application_envelope_application",
    ));
    let envelope = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayApplicationEnvelope,
    >(
        fixture["structured_edit_provider_batch_execution_receipt_replay_application_envelope"]
            .clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayApplication,
    >(fixture["expected_batch_receipt_replay_application"].clone())
    .expect("expected batch receipt replay application should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_replay_application_envelope(
            &envelope
        ),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayApplicationEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_application_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_573_structured_edit_provider_execution_receipt_replay_session_fixture() {
    run_with_large_stack(|| {
        let fixture = read_fixture_from_path(diagnostics_fixture_path(
            "structured_edit_provider_execution_receipt_replay_session",
        ));
        let cases = fixture["cases"].as_array().expect("cases should be an array");

        for case in cases {
            let receipt_replay_session = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplaySession,
            >(case["receipt_replay_session"].clone())
            .expect("receipt replay session should deserialize");
            let roundtrip =
                serde_json::to_value(&receipt_replay_session).expect("roundtrip should serialize");
            let decoded = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplaySession,
            >(roundtrip)
            .expect("roundtrip should deserialize");

            assert_eq!(decoded, receipt_replay_session);
        }
    });
}

#[test]
fn conforms_to_slice_574_structured_edit_provider_execution_receipt_replay_session_transport_envelope_fixture()
 {
    run_with_large_stack(|| {
        let fixture = read_fixture_from_path(diagnostics_fixture_path(
            "structured_edit_provider_execution_receipt_replay_session_envelope",
        ));
        let receipt_replay_session =
            serde_json::from_value::<StructuredEditProviderExecutionReceiptReplaySession>(
                fixture["structured_edit_provider_execution_receipt_replay_session"].clone(),
            )
            .expect("receipt replay session should deserialize");
        let expected = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplaySessionEnvelope,
        >(fixture["expected_envelope"].clone())
        .expect("envelope should deserialize");

        assert_eq!(
            structured_edit_provider_execution_receipt_replay_session_envelope(
                &receipt_replay_session
            ),
            expected
        );
        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_session_envelope(&expected),
            Ok(receipt_replay_session)
        );
    });
}

#[test]
fn conforms_to_slice_575_structured_edit_provider_execution_receipt_replay_session_transport_rejection_fixture()
 {
    run_with_large_stack(|| {
        let fixture = read_fixture_from_path(diagnostics_fixture_path(
            "structured_edit_provider_execution_receipt_replay_session_envelope_rejection",
        ));
        let cases = fixture["cases"].as_array().expect("cases should be an array");

        for case in cases {
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplaySessionEnvelope,
            >(case["envelope"].clone())
            .expect("rejected envelope should deserialize");
            let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                case["expected_error"].clone(),
            )
            .expect("expected error should deserialize");

            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_session_envelope(
                    &envelope
                ),
                Err(expected_error)
            );
        }
    });
}

#[test]
fn conforms_to_slice_576_structured_edit_provider_execution_receipt_replay_session_envelope_application_fixture()
 {
    run_with_large_stack(|| {
        let fixture = read_fixture_from_path(diagnostics_fixture_path(
            "structured_edit_provider_execution_receipt_replay_session_envelope_application",
        ));
        let envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplaySessionEnvelope,
        >(
            fixture["structured_edit_provider_execution_receipt_replay_session_envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected =
            serde_json::from_value::<StructuredEditProviderExecutionReceiptReplaySession>(
                fixture["expected_receipt_replay_session"].clone(),
            )
            .expect("expected receipt replay session should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_session_envelope(&envelope),
            Ok(expected)
        );

        let cases = fixture["cases"].as_array().expect("cases should be an array");
        for case in cases {
            let rejected_envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplaySessionEnvelope,
            >(case["envelope"].clone())
            .expect("rejected envelope should deserialize");
            let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                case["expected_error"].clone(),
            )
            .expect("expected error should deserialize");

            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_session_envelope(
                    &rejected_envelope
                ),
                Err(expected_error)
            );
        }
    });
}

#[test]
fn conforms_to_slice_577_structured_edit_provider_batch_execution_receipt_replay_session_fixture() {
    run_with_large_stack(|| {
        let fixture = read_fixture_from_path(diagnostics_fixture_path(
            "structured_edit_provider_batch_execution_receipt_replay_session",
        ));
        let cases = fixture["cases"].as_array().expect("cases should be an array");

        for case in cases {
            let batch_receipt_replay_session =
                serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplaySession>(
                    case["batch_receipt_replay_session"].clone(),
                )
                .expect("batch receipt replay session should deserialize");
            let roundtrip = serde_json::to_value(&batch_receipt_replay_session)
                .expect("roundtrip should serialize");
            let decoded = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplaySession,
            >(roundtrip)
            .expect("roundtrip should deserialize");

            assert_eq!(decoded, batch_receipt_replay_session);
        }
    });
}

#[test]
fn conforms_to_slice_578_structured_edit_provider_batch_execution_receipt_replay_session_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_session_envelope",
    ));
    let batch_receipt_replay_session =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplaySession>(
            fixture["structured_edit_provider_batch_execution_receipt_replay_session"].clone(),
        )
        .expect("batch receipt replay session should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplaySessionEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_receipt_replay_session_envelope(
            &batch_receipt_replay_session
        ),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_replay_session_envelope(&expected),
        Ok(batch_receipt_replay_session)
    );
}

#[test]
fn conforms_to_slice_579_structured_edit_provider_batch_execution_receipt_replay_session_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_session_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplaySessionEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_session_envelope(
                &envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_580_structured_edit_provider_batch_execution_receipt_replay_session_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_session_envelope_application",
    ));
    let envelope = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplaySessionEnvelope,
    >(
        fixture["structured_edit_provider_batch_execution_receipt_replay_session_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplaySession>(
            fixture["expected_batch_receipt_replay_session"].clone(),
        )
        .expect("expected batch receipt replay session should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_receipt_replay_session_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplaySessionEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_session_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_581_structured_edit_provider_execution_receipt_replay_workflow_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_workflow",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let receipt_replay_workflow = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayWorkflow,
        >(case["receipt_replay_workflow"].clone())
        .expect("receipt replay workflow should deserialize");
        let roundtrip =
            serde_json::to_value(&receipt_replay_workflow).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayWorkflow>(
                roundtrip,
            )
            .expect("roundtrip should deserialize");

        assert_eq!(
            serde_json::to_value(decoded).expect("decoded workflow should serialize"),
            serde_json::to_value(receipt_replay_workflow)
                .expect("expected workflow should serialize")
        );
    }
}

#[test]
fn conforms_to_slice_582_structured_edit_provider_execution_receipt_replay_workflow_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_workflow_envelope",
    ));
    let receipt_replay_workflow =
        serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayWorkflow>(
            fixture["structured_edit_provider_execution_receipt_replay_workflow"].clone(),
        )
        .expect("receipt replay workflow should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderExecutionReceiptReplayWorkflowEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        serde_json::to_value(structured_edit_provider_execution_receipt_replay_workflow_envelope(
            &receipt_replay_workflow
        ))
        .expect("workflow envelope should serialize"),
        serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
    );
    assert_eq!(
        serde_json::to_value(
            import_structured_edit_provider_execution_receipt_replay_workflow_envelope(&expected)
                .expect("workflow envelope should import")
        )
        .expect("imported workflow should serialize"),
        serde_json::to_value(receipt_replay_workflow).expect("expected workflow should serialize")
    );
}

#[test]
fn conforms_to_slice_583_structured_edit_provider_execution_receipt_replay_workflow_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_workflow_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayWorkflowEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_workflow_envelope(&envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_584_structured_edit_provider_execution_receipt_replay_workflow_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_receipt_replay_workflow_envelope_application",
    ));
    let envelope =
        serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayWorkflowEnvelope>(
            fixture["structured_edit_provider_execution_receipt_replay_workflow_envelope"].clone(),
        )
        .expect("envelope should deserialize");
    let mut actual = serde_json::to_value(
        import_structured_edit_provider_execution_receipt_replay_workflow_envelope(&envelope)
            .expect("workflow envelope application should import"),
    )
    .expect("applied workflow should serialize");
    let mut expected = fixture["expected_receipt_replay_workflow"].clone();
    prune_empty_metadata(&mut actual);
    prune_empty_metadata(&mut expected);
    assert!(actual == expected, "workflow envelope application payload should match fixture");

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionReceiptReplayWorkflowEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_receipt_replay_workflow_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_585_structured_edit_provider_batch_execution_receipt_replay_workflow_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_workflow",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_receipt_replay_workflow = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayWorkflow,
        >(case["batch_receipt_replay_workflow"].clone())
        .expect("batch receipt replay workflow should deserialize");
        let roundtrip = serde_json::to_value(&batch_receipt_replay_workflow)
            .expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayWorkflow,
        >(roundtrip)
        .expect("roundtrip should deserialize");

        assert_eq!(
            serde_json::to_value(decoded).expect("decoded batch workflow should serialize"),
            serde_json::to_value(batch_receipt_replay_workflow)
                .expect("expected batch workflow should serialize")
        );
    }
}

#[test]
fn conforms_to_slice_586_structured_edit_provider_batch_execution_receipt_replay_workflow_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_workflow_envelope",
    ));
    let batch_receipt_replay_workflow =
        serde_json::from_value::<StructuredEditProviderBatchExecutionReceiptReplayWorkflow>(
            fixture["structured_edit_provider_batch_execution_receipt_replay_workflow"].clone(),
        )
        .expect("batch receipt replay workflow should deserialize");
    let expected = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayWorkflowEnvelope,
    >(fixture["expected_envelope"].clone())
    .expect("envelope should deserialize");

    assert_eq!(
        serde_json::to_value(
            structured_edit_provider_batch_execution_receipt_replay_workflow_envelope(
                &batch_receipt_replay_workflow
            )
        )
        .expect("batch workflow envelope should serialize"),
        serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
    );
    assert_eq!(
        serde_json::to_value(
            import_structured_edit_provider_batch_execution_receipt_replay_workflow_envelope(
                &expected
            )
            .expect("batch workflow envelope should import")
        )
        .expect("imported batch workflow should serialize"),
        serde_json::to_value(batch_receipt_replay_workflow)
            .expect("expected batch workflow should serialize")
    );
}

#[test]
fn conforms_to_slice_587_structured_edit_provider_batch_execution_receipt_replay_workflow_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_workflow_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayWorkflowEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_workflow_envelope(
                &envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_588_structured_edit_provider_batch_execution_receipt_replay_workflow_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_receipt_replay_workflow_envelope_application",
    ));
    let envelope = serde_json::from_value::<
        StructuredEditProviderBatchExecutionReceiptReplayWorkflowEnvelope,
    >(
        fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_envelope"]
            .clone(),
    )
    .expect("envelope should deserialize");
    let mut actual = serde_json::to_value(
        import_structured_edit_provider_batch_execution_receipt_replay_workflow_envelope(&envelope)
            .expect("batch workflow envelope application should import"),
    )
    .expect("applied batch workflow should serialize");
    let mut expected = fixture["expected_batch_receipt_replay_workflow"].clone();
    prune_empty_metadata(&mut actual);
    prune_empty_metadata(&mut expected);
    assert!(actual == expected, "batch workflow envelope application payload should match fixture");

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionReceiptReplayWorkflowEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_receipt_replay_workflow_envelope(
                &rejected_envelope
            ),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_589_structured_edit_provider_execution_receipt_replay_workflow_result_fixture()
{
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_result",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowResult,
                    >(case["receipt_replay_workflow_result"].clone())
                    .expect("receipt replay workflow result should deserialize"),
                )
                .expect("receipt replay workflow result should serialize");
                let mut expected = case["receipt_replay_workflow_result"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "workflow result payload should match fixture");
            }
        })
        .expect("workflow result validation thread should spawn")
        .join()
        .expect("workflow result validation thread should complete");
}

#[test]
fn conforms_to_slice_590_structured_edit_provider_execution_receipt_replay_workflow_result_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_result_envelope",
            ));
            let receipt_replay_workflow_result =
                serde_json::from_value::<StructuredEditProviderExecutionReceiptReplayWorkflowResult>(
                    fixture["structured_edit_provider_execution_receipt_replay_workflow_result"]
                        .clone(),
                )
                .expect("receipt replay workflow result should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowResultEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_execution_receipt_replay_workflow_result_envelope(
                        &receipt_replay_workflow_result
                    )
                )
                .expect("workflow result envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_execution_receipt_replay_workflow_result_envelope(
                        &expected
                    )
                    .expect("workflow result envelope should import")
                )
                .expect("imported workflow result should serialize"),
                serde_json::to_value(receipt_replay_workflow_result)
                    .expect("expected workflow result should serialize")
            );
        })
        .expect("workflow result envelope thread should spawn")
        .join()
        .expect("workflow result envelope thread should complete");
}

#[test]
fn conforms_to_slice_591_structured_edit_provider_execution_receipt_replay_workflow_result_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_result_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_result_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("workflow result rejection thread should spawn")
        .join()
        .expect("workflow result rejection thread should complete");
}

#[test]
fn conforms_to_slice_592_structured_edit_provider_execution_receipt_replay_workflow_result_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_result_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowResultEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_result_envelope"]
                    .clone(),
            )
            .expect("envelope should deserialize");
            let expected_payload = fixture["expected_receipt_replay_workflow_result"].clone();
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_result_envelope(
                    &envelope,
                )
                .expect("workflow result envelope application should import"),
            )
            .expect("applied workflow result should serialize");
            let mut expected = expected_payload.clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "workflow result envelope application payload should match fixture"
            );
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_result_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("workflow result application thread should spawn")
        .join()
        .expect("workflow result application thread should complete");
}

#[test]
fn conforms_to_slice_593_structured_edit_provider_batch_execution_receipt_replay_workflow_result_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_result",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowResult,
                    >(case["batch_receipt_replay_workflow_result"].clone())
                    .expect("batch receipt replay workflow result should deserialize"),
                )
                .expect("batch receipt replay workflow result should serialize");
                let mut expected = case["batch_receipt_replay_workflow_result"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "batch workflow result payload should match fixture");
            }
        })
        .expect("batch workflow result thread should spawn")
        .join()
        .expect("batch workflow result thread should complete");
}

#[test]
fn conforms_to_slice_597_structured_edit_provider_execution_receipt_replay_workflow_review_request_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_review_request",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowReviewRequest,
                    >(case["receipt_replay_workflow_review_request"].clone())
                    .expect("receipt replay workflow review request should deserialize"),
                )
                .expect("receipt replay workflow review request should serialize");
                let mut expected = case["receipt_replay_workflow_review_request"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "workflow review request payload should match fixture");
            }
        })
        .expect("workflow review request thread should spawn")
        .join()
        .expect("workflow review request thread should complete");
}

#[test]
fn conforms_to_slice_605_structured_edit_provider_execution_receipt_replay_workflow_apply_request_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_request",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyRequest,
                    >(case["receipt_replay_workflow_apply_request"].clone())
                    .expect("receipt replay workflow apply request should deserialize"),
                )
                .expect("receipt replay workflow apply request should serialize");
                let mut expected = case["receipt_replay_workflow_apply_request"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "workflow apply request payload should match fixture");
            }
        })
        .expect("workflow apply request thread should spawn")
        .join()
        .expect("workflow apply request thread should complete");
}

#[test]
fn conforms_to_slice_613_structured_edit_provider_execution_receipt_replay_workflow_apply_session_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_session",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplySession,
                    >(case["receipt_replay_workflow_apply_session"].clone())
                    .expect("receipt replay workflow apply session should deserialize"),
                )
                .expect("receipt replay workflow apply session should serialize");
                let mut expected = case["receipt_replay_workflow_apply_session"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "workflow apply session payload should match fixture");
            }
        })
        .expect("workflow apply session thread should spawn")
        .join()
        .expect("workflow apply session thread should complete");
}

#[test]
fn conforms_to_slice_621_structured_edit_provider_execution_receipt_replay_workflow_apply_result_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_result",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyResult,
                    >(case["receipt_replay_workflow_apply_result"].clone())
                    .expect("receipt replay workflow apply result should deserialize"),
                )
                .expect("receipt replay workflow apply result should serialize");
                let mut expected = case["receipt_replay_workflow_apply_result"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "workflow apply result payload should match fixture");
            }
        })
        .expect("workflow apply result thread should spawn")
        .join()
        .expect("workflow apply result thread should complete");
}

#[test]
fn conforms_to_slice_622_structured_edit_provider_execution_receipt_replay_workflow_apply_result_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope",
            ));
            let apply_result = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyResult,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_result"].clone())
            .expect("apply result should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyResultEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope(
                    &apply_result
                ),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope(&expected)
                    .expect("apply result envelope should import"),
                apply_result
            );
        })
        .expect("workflow apply result transport envelope thread should spawn")
        .join()
        .expect("workflow apply result transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_623_structured_edit_provider_execution_receipt_replay_workflow_apply_result_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope(&envelope)
                        .expect_err("rejected envelope should fail"),
                    expected_error
                );
            }
        })
        .expect("workflow apply result transport rejection thread should spawn")
        .join()
        .expect("workflow apply result transport rejection thread should complete");
}

#[test]
fn conforms_to_slice_624_structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyResultEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope"]
                    .clone(),
            )
            .expect("supported envelope should deserialize");
            let mut expected = fixture["expected_receipt_replay_workflow_apply_result"].clone();
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope(&envelope)
                    .expect("supported envelope should import"),
            )
            .expect("imported apply result should serialize");
            prune_empty_metadata(&mut expected);
            prune_empty_metadata(&mut actual);
            assert_eq!(actual, expected);

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_result_envelope(&envelope)
                        .expect_err("rejected envelope should fail"),
                    expected_error
                );
            }
        })
        .expect("workflow apply result envelope application thread should spawn")
        .join()
        .expect("workflow apply result envelope application thread should complete");
}

#[test]
fn conforms_to_slice_614_structured_edit_provider_execution_receipt_replay_workflow_apply_session_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope",
            ));
            let apply_session = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplySession,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_session"].clone())
            .expect("apply session should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplySessionEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope(
                        &apply_session
                    )
                )
                .expect("apply session envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope(
                        &expected
                    )
                    .expect("apply session envelope should import")
                )
                .expect("imported apply session should serialize"),
                serde_json::to_value(apply_session).expect("expected apply session should serialize")
            );
        })
        .expect("apply session envelope thread should spawn")
        .join()
        .expect("apply session envelope thread should complete");
}

#[test]
fn conforms_to_slice_615_structured_edit_provider_execution_receipt_replay_workflow_apply_session_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplySessionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("apply session rejection thread should spawn")
        .join()
        .expect("apply session rejection thread should complete");
}

#[test]
fn conforms_to_slice_616_structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplySessionEnvelope,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope"].clone())
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope(
                    &envelope,
                )
                .expect("apply session envelope application should import"),
            )
            .expect("applied apply session should serialize");
            let mut expected = fixture["expected_receipt_replay_workflow_apply_session"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "apply session envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplySessionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_session_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("apply session application thread should spawn")
        .join()
        .expect("apply session application thread should complete");
}

#[test]
fn conforms_to_slice_606_structured_edit_provider_execution_receipt_replay_workflow_apply_request_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope",
            ));
            let apply_request = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyRequest,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_request"]
                    .clone(),
            )
            .expect("apply request should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyRequestEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope(
                        &apply_request
                    )
                )
                .expect("apply request envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope(
                        &expected
                    )
                    .expect("apply request envelope should import")
                )
                .expect("imported apply request should serialize"),
                serde_json::to_value(apply_request).expect("expected apply request should serialize")
            );
        })
        .expect("apply request envelope thread should spawn")
        .join()
        .expect("apply request envelope thread should complete");
}

#[test]
fn conforms_to_slice_607_structured_edit_provider_execution_receipt_replay_workflow_apply_request_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("apply request rejection thread should spawn")
        .join()
        .expect("apply request rejection thread should complete");
}

#[test]
fn conforms_to_slice_608_structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyRequestEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope"]
                    .clone(),
            )
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope(
                    &envelope,
                )
                .expect("apply request envelope application should import"),
            )
            .expect("applied apply request should serialize");
            let mut expected = fixture["expected_receipt_replay_workflow_apply_request"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "apply request envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_request_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("apply request application thread should spawn")
        .join()
        .expect("apply request application thread should complete");
}

#[test]
fn conforms_to_slice_609_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyRequest,
                    >(
                        case["batch_receipt_replay_workflow_apply_request"].clone()
                    )
                    .expect("batch apply request should deserialize"),
                )
                .expect("batch apply request should serialize");
                let mut expected = case["batch_receipt_replay_workflow_apply_request"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "batch apply request payload should match fixture");
            }
        })
        .expect("batch apply request thread should spawn")
        .join()
        .expect("batch apply request thread should complete");
}

#[test]
fn conforms_to_slice_610_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope",
            ));
            let apply_request = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyRequest,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request"].clone())
            .expect("batch apply request should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyRequestEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope(
                        &apply_request
                    )
                )
                .expect("batch apply request envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope(
                        &expected
                    )
                    .expect("batch apply request envelope should import")
                )
                .expect("imported batch apply request should serialize"),
                serde_json::to_value(apply_request).expect("expected batch apply request should serialize")
            );
        })
        .expect("batch apply request envelope thread should spawn")
        .join()
        .expect("batch apply request envelope thread should complete");
}

#[test]
fn conforms_to_slice_611_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply request rejection thread should spawn")
        .join()
        .expect("batch apply request rejection thread should complete");
}

#[test]
fn conforms_to_slice_612_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyRequestEnvelope,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope"].clone())
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope(
                    &envelope,
                )
                .expect("batch apply request envelope application should import"),
            )
            .expect("applied batch apply request should serialize");
            let mut expected = fixture["expected_batch_receipt_replay_workflow_apply_request"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch apply request envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_request_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply request application thread should spawn")
        .join()
        .expect("batch apply request application thread should complete");
}

#[test]
fn conforms_to_slice_617_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplySession,
                    >(
                        case["batch_receipt_replay_workflow_apply_session"].clone()
                    )
                    .expect("batch apply session should deserialize"),
                )
                .expect("batch apply session should serialize");
                let mut expected = case["batch_receipt_replay_workflow_apply_session"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "batch apply session payload should match fixture");
            }
        })
        .expect("batch apply session thread should spawn")
        .join()
        .expect("batch apply session thread should complete");
}

#[test]
fn conforms_to_slice_618_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope",
            ));
            let apply_session = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplySession,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session"].clone())
            .expect("batch apply session should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplySessionEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope(
                        &apply_session
                    )
                )
                .expect("batch apply session envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope(
                        &expected
                    )
                    .expect("batch apply session envelope should import")
                )
                .expect("imported batch apply session should serialize"),
                serde_json::to_value(apply_session).expect("expected batch apply session should serialize")
            );
        })
        .expect("batch apply session envelope thread should spawn")
        .join()
        .expect("batch apply session envelope thread should complete");
}

#[test]
fn conforms_to_slice_619_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplySessionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply session rejection thread should spawn")
        .join()
        .expect("batch apply session rejection thread should complete");
}

#[test]
fn conforms_to_slice_620_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplySessionEnvelope,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope"].clone())
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope(
                    &envelope,
                )
                .expect("batch apply session envelope application should import"),
            )
            .expect("applied batch apply session should serialize");
            let mut expected = fixture["expected_batch_receipt_replay_workflow_apply_session"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch apply session envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplySessionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_session_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply session application thread should spawn")
        .join()
        .expect("batch apply session application thread should complete");
}

#[test]
fn conforms_to_slice_625_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyResult,
                    >(
                        case["batch_receipt_replay_workflow_apply_result"].clone()
                    )
                    .expect("batch apply result should deserialize"),
                )
                .expect("batch apply result should serialize");
                let mut expected = case["batch_receipt_replay_workflow_apply_result"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "batch apply result payload should match fixture");
            }
        })
        .expect("batch apply result thread should spawn")
        .join()
        .expect("batch apply result thread should complete");
}

#[test]
fn conforms_to_slice_626_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope",
            ));
            let apply_result = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyResult,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result"].clone())
            .expect("batch apply result should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyResultEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope(
                    &apply_result
                ),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope(
                    &expected
                )
                .expect("batch apply result envelope should import"),
                apply_result
            );
        })
        .expect("batch apply result envelope thread should spawn")
        .join()
        .expect("batch apply result envelope thread should complete");
}

#[test]
fn conforms_to_slice_627_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply result rejection thread should spawn")
        .join()
        .expect("batch apply result rejection thread should complete");
}

#[test]
fn conforms_to_slice_628_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyResultEnvelope,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope"].clone())
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope(
                    &envelope,
                )
                .expect("batch apply result envelope application should import"),
            )
            .expect("applied batch apply result should serialize");
            let mut expected = fixture["expected_batch_receipt_replay_workflow_apply_result"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch apply result envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_result_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply result application thread should spawn")
        .join()
        .expect("batch apply result application thread should complete");
}

#[test]
fn conforms_to_slice_629_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecision,
                    >(case["receipt_replay_workflow_apply_decision"].clone())
                    .expect("apply decision should deserialize"),
                )
                .expect("apply decision should serialize");
                let mut expected = case["receipt_replay_workflow_apply_decision"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "apply decision payload should match fixture");
            }
        })
        .expect("apply decision thread should spawn")
        .join()
        .expect("apply decision thread should complete");
}

#[test]
fn conforms_to_slice_637_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionOutcome,
                    >(
                        case["receipt_replay_workflow_apply_decision_outcome"].clone()
                    )
                    .expect("apply decision outcome should deserialize"),
                )
                .expect("apply decision outcome should serialize");
                let mut expected = case["receipt_replay_workflow_apply_decision_outcome"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "apply decision outcome payload should match fixture");
            }
        })
        .expect("apply decision outcome thread should spawn")
        .join()
        .expect("apply decision outcome thread should complete");
}

#[test]
fn conforms_to_slice_645_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlement,
                    >(
                        case["receipt_replay_workflow_apply_decision_settlement"].clone()
                    )
                    .expect("apply decision settlement should deserialize"),
                )
                .expect("apply decision settlement should serialize");
                let mut expected =
                    case["receipt_replay_workflow_apply_decision_settlement"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "apply decision settlement payload should match fixture"
                );
            }
        })
        .expect("apply decision settlement thread should spawn")
        .join()
        .expect("apply decision settlement thread should complete");
}

#[test]
fn conforms_to_slice_653_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmation,
                    >(
                        case["receipt_replay_workflow_apply_decision_confirmation"].clone()
                    )
                    .expect("apply decision confirmation should deserialize"),
                )
                .expect("apply decision confirmation should serialize");
                let mut expected =
                    case["receipt_replay_workflow_apply_decision_confirmation"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "apply decision confirmation payload should match fixture"
                );
            }
        })
        .expect("apply decision confirmation thread should spawn")
        .join()
        .expect("apply decision confirmation thread should complete");
}

#[test]
fn conforms_to_slice_654_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope",
            ));
            let confirmation = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmation,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation"].clone(),
            )
            .expect("apply decision confirmation should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&confirmation),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&expected)
                    .expect("apply decision confirmation envelope should import"),
                confirmation
            );
        })
        .expect("apply decision confirmation transport envelope thread should spawn")
        .join()
        .expect("apply decision confirmation transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_655_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
                >(case["envelope"].clone())
                .expect("envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&envelope)
                    .expect_err("confirmation envelope import should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("apply decision confirmation rejection thread should spawn")
        .join()
        .expect("apply decision confirmation rejection thread should complete");
}

#[test]
fn conforms_to_slice_656_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope"].clone(),
            )
            .expect("envelope should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmation,
            >(
                fixture["expected_receipt_replay_workflow_apply_decision_confirmation"].clone(),
            )
            .expect("expected confirmation should deserialize");

            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&envelope)
                    .expect("apply decision confirmation envelope should import"),
                expected
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&rejected)
                    .expect_err("confirmation envelope application rejection should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("apply decision confirmation application thread should spawn")
        .join()
        .expect("apply decision confirmation application thread should complete");
}

#[test]
fn conforms_to_slice_657_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmation,
                    >(
                        case["batch_receipt_replay_workflow_apply_decision_confirmation"].clone()
                    )
                    .expect("batch apply decision confirmation should deserialize"),
                )
                .expect("batch apply decision confirmation should serialize");
                let mut expected =
                    case["batch_receipt_replay_workflow_apply_decision_confirmation"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "batch apply decision confirmation payload should match fixture"
                );
            }
        })
        .expect("batch apply decision confirmation thread should spawn")
        .join()
        .expect("batch apply decision confirmation thread should complete");
}

#[test]
fn conforms_to_slice_658_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope",
            ));
            let confirmation = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmation,
            >(
                fixture["batch_receipt_replay_workflow_apply_decision_confirmation"].clone(),
            )
            .expect("batch apply decision confirmation should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&confirmation),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&expected)
                    .expect("batch apply decision confirmation envelope should import"),
                confirmation
            );
        })
        .expect("batch apply decision confirmation transport envelope thread should spawn")
        .join()
        .expect("batch apply decision confirmation transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_659_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
                >(case["envelope"].clone())
                .expect("envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&envelope)
                    .expect_err("batch confirmation envelope import should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("batch apply decision confirmation rejection thread should spawn")
        .join()
        .expect("batch apply decision confirmation rejection thread should complete");
}

#[test]
fn conforms_to_slice_660_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
            >(
                fixture["batch_receipt_replay_workflow_apply_decision_confirmation_envelope"].clone(),
            )
            .expect("envelope should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmation,
            >(
                fixture["expected_batch_receipt_replay_workflow_apply_decision_confirmation"].clone(),
            )
            .expect("expected batch confirmation should deserialize");

            assert_eq!(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&envelope)
                    .expect("batch apply decision confirmation envelope should import"),
                expected
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionConfirmationEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_confirmation_envelope(&rejected)
                    .expect_err("batch confirmation envelope application rejection should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("batch apply decision confirmation application thread should spawn")
        .join()
        .expect("batch apply decision confirmation application thread should complete");
}

#[test]
fn conforms_to_slice_661_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReport,
                    >(
                        case["receipt_replay_workflow_apply_decision_closure_report"].clone()
                    )
                    .expect("apply decision closure report should deserialize"),
                )
                .expect("apply decision closure report should serialize");
                let mut expected =
                    case["receipt_replay_workflow_apply_decision_closure_report"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "apply decision closure report payload should match fixture"
                );
            }
        })
        .expect("apply decision closure report thread should spawn")
        .join()
        .expect("apply decision closure report thread should complete");
}

#[test]
fn conforms_to_slice_669_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_audit_record_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_audit_record",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionAuditRecord,
                >(case["receipt_replay_workflow_apply_decision_audit_record"].clone())
                .expect("apply decision audit record should deserialize"),
            )
            .expect("apply decision audit record should serialize");
                let mut expected =
                    case["receipt_replay_workflow_apply_decision_audit_record"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "apply decision audit record payload should match fixture"
                );
            }
        })
        .expect("apply decision audit record thread should spawn")
        .join()
        .expect("apply decision audit record thread should complete");
}

#[test]
fn conforms_to_slice_662_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope",
            ));
            let report = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReport,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report"].clone(),
            )
            .expect("apply decision closure report should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&report),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&expected)
                    .expect("apply decision closure report envelope should import"),
                report
            );
        })
        .expect("apply decision closure report transport envelope thread should spawn")
        .join()
        .expect("apply decision closure report transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_663_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
                >(case["envelope"].clone())
                .expect("envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&envelope)
                    .expect_err("closure report envelope import should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("apply decision closure report rejection thread should spawn")
        .join()
        .expect("apply decision closure report rejection thread should complete");
}

#[test]
fn conforms_to_slice_664_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope"].clone(),
            )
            .expect("envelope should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReport,
            >(
                fixture["expected_receipt_replay_workflow_apply_decision_closure_report"].clone(),
            )
            .expect("expected closure report should deserialize");

            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&envelope)
                    .expect("apply decision closure report envelope should import"),
                expected
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&rejected)
                    .expect_err("closure report envelope application rejection should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("apply decision closure report application thread should spawn")
        .join()
        .expect("apply decision closure report application thread should complete");
}

#[test]
fn conforms_to_slice_665_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReport,
                    >(
                        case["batch_receipt_replay_workflow_apply_decision_closure_report"].clone()
                    )
                    .expect("batch apply decision closure report should deserialize"),
                )
                .expect("batch apply decision closure report should serialize");
                let mut expected =
                    case["batch_receipt_replay_workflow_apply_decision_closure_report"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "batch apply decision closure report payload should match fixture"
                );
            }
        })
        .expect("batch apply decision closure report thread should spawn")
        .join()
        .expect("batch apply decision closure report thread should complete");
}

#[test]
fn conforms_to_slice_666_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope",
            ));
            let report = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReport,
            >(
                fixture["batch_receipt_replay_workflow_apply_decision_closure_report"].clone(),
            )
            .expect("batch apply decision closure report should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&report),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&expected)
                    .expect("batch apply decision closure report envelope should import"),
                report
            );
        })
        .expect("batch apply decision closure report transport envelope thread should spawn")
        .join()
        .expect("batch apply decision closure report transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_667_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
                >(case["envelope"].clone())
                .expect("envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&envelope)
                    .expect_err("batch closure report envelope import should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("batch apply decision closure report rejection thread should spawn")
        .join()
        .expect("batch apply decision closure report rejection thread should complete");
}

#[test]
fn conforms_to_slice_668_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
            >(
                fixture["batch_receipt_replay_workflow_apply_decision_closure_report_envelope"].clone(),
            )
            .expect("envelope should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReport,
            >(
                fixture["expected_batch_receipt_replay_workflow_apply_decision_closure_report"].clone(),
            )
            .expect("expected batch closure report should deserialize");

            assert_eq!(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&envelope)
                    .expect("batch apply decision closure report envelope should import"),
                expected
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionClosureReportEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_closure_report_envelope(&rejected)
                    .expect_err("batch closure report envelope application rejection should fail");
                assert_eq!(actual, expected);
            }
        })
        .expect("batch apply decision closure report application thread should spawn")
        .join()
        .expect("batch apply decision closure report application thread should complete");
}

#[test]
fn conforms_to_slice_646_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope",
            ));
            let settlement = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlement,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement"].clone())
            .expect("apply decision settlement should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlementEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope(&settlement),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope(&expected)
                    .expect("apply decision settlement envelope should import"),
                settlement
            );
        })
        .expect("apply decision settlement transport envelope thread should spawn")
        .join()
        .expect("apply decision settlement transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_647_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlementEnvelope,
                >(case["envelope"].clone())
                .expect("rejection envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope(&envelope)
                    .expect_err("rejection case should fail");
                assert_eq!(actual, expected_error);
            }
        })
        .expect("apply decision settlement rejection thread should spawn")
        .join()
        .expect("apply decision settlement rejection thread should complete");
}

#[test]
fn conforms_to_slice_648_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlementEnvelope,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope"].clone())
            .expect("application envelope should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlement,
            >(fixture["expected_receipt_replay_workflow_apply_decision_settlement"].clone())
            .expect("expected settlement should deserialize");

            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope(&envelope)
                    .expect("application envelope should import"),
                expected
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionSettlementEnvelope,
                >(case["envelope"].clone())
                .expect("rejection envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                let actual = import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_settlement_envelope(&rejected)
                    .expect_err("application rejection case should fail");
                assert_eq!(actual, expected_error);
            }
        })
        .expect("apply decision settlement application thread should spawn")
        .join()
        .expect("apply decision settlement application thread should complete");
}

#[test]
fn conforms_to_slice_638_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope",
            ));
            let outcome = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionOutcome,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome"].clone())
            .expect("apply decision outcome should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&outcome),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&expected)
                    .expect("apply decision outcome envelope should import"),
                outcome
            );
        })
        .expect("apply decision outcome transport envelope thread should spawn")
        .join()
        .expect("apply decision outcome transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_639_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&envelope)
                        .expect_err("rejected envelope should fail"),
                    expected_error
                );
            }
        })
        .expect("apply decision outcome transport rejection thread should spawn")
        .join()
        .expect("apply decision outcome transport rejection thread should complete");
}

#[test]
fn conforms_to_slice_640_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope"]
                    .clone(),
            )
            .expect("supported envelope should deserialize");
            let mut expected =
                fixture["expected_receipt_replay_workflow_apply_decision_outcome"].clone();
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&envelope)
                    .expect("supported envelope should import"),
            )
            .expect("imported apply decision outcome should serialize");
            prune_empty_metadata(&mut expected);
            prune_empty_metadata(&mut actual);
            assert_eq!(actual, expected);

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&envelope)
                        .expect_err("rejected envelope should fail"),
                    expected_error
                );
            }
        })
        .expect("apply decision outcome envelope application thread should spawn")
        .join()
        .expect("apply decision outcome envelope application thread should complete");
}

#[test]
fn conforms_to_slice_630_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope",
            ));
            let apply_decision = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecision,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision"]
                    .clone(),
            )
            .expect("apply decision should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope(
                        &apply_decision
                    )
                )
                .expect("apply decision envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope(
                        &expected
                    )
                    .expect("apply decision envelope should import")
                )
                .expect("imported apply decision should serialize"),
                serde_json::to_value(apply_decision).expect("expected apply decision should serialize")
            );
        })
        .expect("apply decision envelope thread should spawn")
        .join()
        .expect("apply decision envelope thread should complete");
}

#[test]
fn conforms_to_slice_631_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("apply decision rejection thread should spawn")
        .join()
        .expect("apply decision rejection thread should complete");
}

#[test]
fn conforms_to_slice_632_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
            >(fixture["structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope"].clone())
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope(
                    &envelope,
                )
                .expect("apply decision envelope application should import"),
            )
            .expect("applied apply decision should serialize");
            let mut expected =
                fixture["expected_receipt_replay_workflow_apply_decision"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "apply decision envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_apply_decision_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("apply decision application thread should spawn")
        .join()
        .expect("apply decision application thread should complete");
}

#[test]
fn conforms_to_slice_633_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecision,
                    >(
                        case["batch_receipt_replay_workflow_apply_decision"].clone()
                    )
                    .expect("batch apply decision should deserialize"),
                )
                .expect("batch apply decision should serialize");
                let mut expected = case["batch_receipt_replay_workflow_apply_decision"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "batch apply decision payload should match fixture");
            }
        })
        .expect("batch apply decision thread should spawn")
        .join()
        .expect("batch apply decision thread should complete");
}

#[test]
fn conforms_to_slice_634_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope",
            ));
            let batch_apply_decision = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecision,
            >(
                fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision"]
                    .clone(),
            )
            .expect("batch apply decision should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope(
                        &batch_apply_decision
                    )
                )
                .expect("batch apply decision envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope(
                        &expected
                    )
                    .expect("batch apply decision envelope should import")
                )
                .expect("imported batch apply decision should serialize"),
                serde_json::to_value(batch_apply_decision).expect("expected batch apply decision should serialize")
            );
        })
        .expect("batch apply decision envelope thread should spawn")
        .join()
        .expect("batch apply decision envelope thread should complete");
}

#[test]
fn conforms_to_slice_635_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply decision rejection thread should spawn")
        .join()
        .expect("batch apply decision rejection thread should complete");
}

#[test]
fn conforms_to_slice_636_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope"].clone())
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope(
                    &envelope,
                )
                .expect("batch apply decision envelope application should import"),
            )
            .expect("applied batch apply decision should serialize");
            let mut expected =
                fixture["expected_batch_receipt_replay_workflow_apply_decision"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch apply decision envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch apply decision application thread should spawn")
        .join()
        .expect("batch apply decision application thread should complete");
}

#[test]
fn conforms_to_slice_641_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionOutcome,
                    >(case["batch_receipt_replay_workflow_apply_decision_outcome"].clone())
                    .expect("batch apply decision outcome should deserialize"),
                )
                .expect("batch apply decision outcome should serialize");
                let mut expected =
                    case["batch_receipt_replay_workflow_apply_decision_outcome"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(
                    actual == expected,
                    "batch apply decision outcome payload should match fixture"
                );
            }
        })
        .expect("batch apply decision outcome thread should spawn")
        .join()
        .expect("batch apply decision outcome thread should complete");
}

#[test]
fn conforms_to_slice_642_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope",
            ));
            let batch_outcome = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionOutcome,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome"].clone())
            .expect("batch apply decision outcome should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&batch_outcome),
                expected
            );
            assert_eq!(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&expected)
                    .expect("batch apply decision outcome envelope should import"),
                batch_outcome
            );
        })
        .expect("batch apply decision outcome transport envelope thread should spawn")
        .join()
        .expect("batch apply decision outcome transport envelope thread should complete");
}

#[test]
fn conforms_to_slice_643_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&envelope)
                        .expect_err("rejected envelope should fail"),
                    expected_error
                );
            }
        })
        .expect("batch apply decision outcome rejection thread should spawn")
        .join()
        .expect("batch apply decision outcome rejection thread should complete");
}

#[test]
fn conforms_to_slice_644_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
            >(fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope"].clone())
            .expect("supported envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&envelope)
                    .expect("batch apply decision outcome envelope application should import"),
            )
            .expect("applied batch apply decision outcome should serialize");
            let mut expected =
                fixture["expected_batch_receipt_replay_workflow_apply_decision_outcome"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch apply decision outcome envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowApplyDecisionOutcomeEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_apply_decision_outcome_envelope(&rejected_envelope)
                        .expect_err("rejected envelope should fail"),
                    expected_error
                );
            }
        })
        .expect("batch apply decision outcome application thread should spawn")
        .join()
        .expect("batch apply decision outcome application thread should complete");
}

#[test]
fn conforms_to_slice_598_structured_edit_provider_execution_receipt_replay_workflow_review_request_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope",
            ));
            let review_request = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowReviewRequest,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_review_request"]
                    .clone(),
            )
            .expect("review request should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowReviewRequestEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope(
                        &review_request
                    )
                )
                .expect("review request envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope(
                        &expected
                    )
                    .expect("review request envelope should import")
                )
                .expect("imported review request should serialize"),
                serde_json::to_value(review_request).expect("expected review request should serialize")
            );
        })
        .expect("review request envelope thread should spawn")
        .join()
        .expect("review request envelope thread should complete");
}

#[test]
fn conforms_to_slice_599_structured_edit_provider_execution_receipt_replay_workflow_review_request_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowReviewRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("review request rejection thread should spawn")
        .join()
        .expect("review request rejection thread should complete");
}

#[test]
fn conforms_to_slice_600_structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderExecutionReceiptReplayWorkflowReviewRequestEnvelope,
            >(
                fixture["structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope"]
                    .clone(),
            )
            .expect("envelope should deserialize");
            let expected_payload = fixture["expected_receipt_replay_workflow_review_request"].clone();
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope(
                    &envelope,
                )
                .expect("review request envelope application should import"),
            )
            .expect("applied review request should serialize");
            let mut expected = expected_payload.clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "review request envelope application payload should match fixture"
            );
            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderExecutionReceiptReplayWorkflowReviewRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_execution_receipt_replay_workflow_review_request_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("review request application thread should spawn")
        .join()
        .expect("review request application thread should complete");
}

#[test]
fn conforms_to_slice_601_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_review_request",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let mut actual = serde_json::to_value(
                    serde_json::from_value::<
                        StructuredEditProviderBatchExecutionReceiptReplayWorkflowReviewRequest,
                    >(
                        case["batch_receipt_replay_workflow_review_request"].clone()
                    )
                    .expect("batch review request should deserialize"),
                )
                .expect("batch review request should serialize");
                let mut expected = case["batch_receipt_replay_workflow_review_request"].clone();
                prune_empty_metadata(&mut actual);
                prune_empty_metadata(&mut expected);
                assert!(actual == expected, "batch review request payload should match fixture");
            }
        })
        .expect("batch review request thread should spawn")
        .join()
        .expect("batch review request thread should complete");
}

#[test]
fn conforms_to_slice_602_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope",
            ));
            let batch_review_request = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowReviewRequest,
            >(
                fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_review_request"]
                    .clone(),
            )
            .expect("batch review request should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowReviewRequestEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope(
                        &batch_review_request
                    )
                )
                .expect("batch review request envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope(
                        &expected
                    )
                    .expect("batch review request envelope should import")
                )
                .expect("imported batch review request should serialize"),
                serde_json::to_value(batch_review_request)
                    .expect("expected batch review request should serialize")
            );
        })
        .expect("batch review request envelope thread should spawn")
        .join()
        .expect("batch review request envelope thread should complete");
}

#[test]
fn conforms_to_slice_603_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowReviewRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch review request rejection thread should spawn")
        .join()
        .expect("batch review request rejection thread should complete");
}

#[test]
fn conforms_to_slice_604_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowReviewRequestEnvelope,
            >(
                fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope"]
                    .clone(),
            )
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope(
                    &envelope,
                )
                .expect("batch review request envelope application should import"),
            )
            .expect("applied batch review request should serialize");
            let mut expected = fixture["expected_batch_receipt_replay_workflow_review_request"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch review request envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowReviewRequestEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_review_request_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch review request application thread should spawn")
        .join()
        .expect("batch review request application thread should complete");
}

#[test]
fn conforms_to_slice_594_structured_edit_provider_batch_execution_receipt_replay_workflow_result_transport_envelope_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope",
            ));
            let batch_receipt_replay_workflow_result = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowResult,
            >(
                fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_result"]
                    .clone(),
            )
            .expect("batch receipt replay workflow result should deserialize");
            let expected = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowResultEnvelope,
            >(fixture["expected_envelope"].clone())
            .expect("envelope should deserialize");

            assert_eq!(
                serde_json::to_value(
                    structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope(
                        &batch_receipt_replay_workflow_result
                    )
                )
                .expect("batch workflow result envelope should serialize"),
                serde_json::to_value(expected.clone()).expect("expected envelope should serialize")
            );
            assert_eq!(
                serde_json::to_value(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope(
                        &expected
                    )
                    .expect("batch workflow result envelope should import")
                )
                .expect("imported batch workflow result should serialize"),
                serde_json::to_value(batch_receipt_replay_workflow_result)
                    .expect("expected batch workflow result should serialize")
            );
        })
        .expect("batch workflow result envelope thread should spawn")
        .join()
        .expect("batch workflow result envelope thread should complete");
}

#[test]
fn conforms_to_slice_595_structured_edit_provider_batch_execution_receipt_replay_workflow_result_transport_rejection_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope_rejection",
            ));
            let cases = fixture["cases"].as_array().expect("cases should be an array");

            for case in cases {
                let envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope(
                        &envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch workflow result rejection thread should spawn")
        .join()
        .expect("batch workflow result rejection thread should complete");
}

#[test]
fn conforms_to_slice_596_structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope_application_fixture()
 {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            let fixture = read_fixture_from_path(diagnostics_fixture_path(
                "structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope_application",
            ));
            let envelope = serde_json::from_value::<
                StructuredEditProviderBatchExecutionReceiptReplayWorkflowResultEnvelope,
            >(
                fixture["structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope"]
                    .clone(),
            )
            .expect("envelope should deserialize");
            let mut actual = serde_json::to_value(
                import_structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope(
                    &envelope,
                )
                .expect("batch workflow result envelope application should import"),
            )
            .expect("applied batch workflow result should serialize");
            let mut expected = fixture["expected_batch_receipt_replay_workflow_result"].clone();
            prune_empty_metadata(&mut actual);
            prune_empty_metadata(&mut expected);
            assert!(
                actual == expected,
                "batch workflow result envelope application payload should match fixture"
            );

            let cases = fixture["cases"].as_array().expect("cases should be an array");
            for case in cases {
                let rejected_envelope = serde_json::from_value::<
                    StructuredEditProviderBatchExecutionReceiptReplayWorkflowResultEnvelope,
                >(case["envelope"].clone())
                .expect("rejected envelope should deserialize");
                let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
                    case["expected_error"].clone(),
                )
                .expect("expected error should deserialize");

                assert_eq!(
                    import_structured_edit_provider_batch_execution_receipt_replay_workflow_result_envelope(
                        &rejected_envelope
                    ),
                    Err(expected_error)
                );
            }
        })
        .expect("batch workflow result application thread should spawn")
        .join()
        .expect("batch workflow result application thread should complete");
}

#[test]
fn conforms_to_slice_529_structured_edit_provider_batch_execution_handoff_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_handoff",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_execution_handoff = serde_json::from_value::<
            StructuredEditProviderBatchExecutionHandoff,
        >(case["batch_execution_handoff"].clone())
        .expect("batch execution handoff should deserialize");
        let roundtrip =
            serde_json::to_value(&batch_execution_handoff).expect("roundtrip should serialize");
        let decoded =
            serde_json::from_value::<StructuredEditProviderBatchExecutionHandoff>(roundtrip)
                .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_execution_handoff);
    }
}

#[test]
fn conforms_to_slice_530_structured_edit_provider_batch_execution_handoff_transport_envelope_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_handoff_envelope",
    ));
    let batch_execution_handoff =
        serde_json::from_value::<StructuredEditProviderBatchExecutionHandoff>(
            fixture["structured_edit_provider_batch_execution_handoff"].clone(),
        )
        .expect("batch execution handoff should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionHandoffEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_handoff_envelope(&batch_execution_handoff),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_handoff_envelope(&expected),
        Ok(batch_execution_handoff)
    );
}

#[test]
fn conforms_to_slice_531_structured_edit_provider_batch_execution_handoff_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_handoff_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope =
            serde_json::from_value::<StructuredEditProviderBatchExecutionHandoffEnvelope>(
                case["envelope"].clone(),
            )
            .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_handoff_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_532_structured_edit_provider_batch_execution_handoff_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_handoff_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderBatchExecutionHandoffEnvelope>(
        fixture["structured_edit_provider_batch_execution_handoff_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionHandoff>(
        fixture["expected_batch_execution_handoff"].clone(),
    )
    .expect("batch execution handoff should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_handoff_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionHandoffEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_handoff_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_518_structured_edit_provider_execution_plan_transport_envelope_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_plan_envelope",
    ));
    let execution_plan = serde_json::from_value::<StructuredEditProviderExecutionPlan>(
        fixture["structured_edit_provider_execution_plan"].clone(),
    )
    .expect("execution plan should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionPlanEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_plan_envelope(&execution_plan), expected);
    assert_eq!(
        import_structured_edit_provider_execution_plan_envelope(&expected),
        Ok(execution_plan)
    );
}

#[test]
fn conforms_to_slice_519_structured_edit_provider_execution_plan_transport_rejection_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_plan_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderExecutionPlanEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_plan_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_520_structured_edit_provider_execution_plan_envelope_application_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_plan_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionPlanEnvelope>(
        fixture["structured_edit_provider_execution_plan_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionPlan>(
        fixture["expected_execution_plan"].clone(),
    )
    .expect("execution plan should deserialize");

    assert_eq!(import_structured_edit_provider_execution_plan_envelope(&envelope), Ok(expected));

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope =
            serde_json::from_value::<StructuredEditProviderExecutionPlanEnvelope>(
                case["envelope"].clone(),
            )
            .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_plan_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_521_structured_edit_provider_batch_execution_plan_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_plan",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let batch_execution_plan =
            serde_json::from_value::<StructuredEditProviderBatchExecutionPlan>(
                case["batch_execution_plan"].clone(),
            )
            .expect("batch execution plan should deserialize");
        let roundtrip =
            serde_json::to_value(&batch_execution_plan).expect("roundtrip should serialize");
        let decoded = serde_json::from_value::<StructuredEditProviderBatchExecutionPlan>(roundtrip)
            .expect("roundtrip should deserialize");

        assert_eq!(decoded, batch_execution_plan);
    }
}

#[test]
fn conforms_to_slice_522_structured_edit_provider_batch_execution_plan_transport_envelope_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_plan_envelope",
    ));
    let batch_execution_plan = serde_json::from_value::<StructuredEditProviderBatchExecutionPlan>(
        fixture["structured_edit_provider_batch_execution_plan"].clone(),
    )
    .expect("batch execution plan should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionPlanEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(
        structured_edit_provider_batch_execution_plan_envelope(&batch_execution_plan),
        expected
    );
    assert_eq!(
        import_structured_edit_provider_batch_execution_plan_envelope(&expected),
        Ok(batch_execution_plan)
    );
}

#[test]
fn conforms_to_slice_523_structured_edit_provider_batch_execution_plan_transport_rejection_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_plan_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope = serde_json::from_value::<StructuredEditProviderBatchExecutionPlanEnvelope>(
            case["envelope"].clone(),
        )
        .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_plan_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_524_structured_edit_provider_batch_execution_plan_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_batch_execution_plan_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderBatchExecutionPlanEnvelope>(
        fixture["structured_edit_provider_batch_execution_plan_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderBatchExecutionPlan>(
        fixture["expected_batch_execution_plan"].clone(),
    )
    .expect("batch execution plan should deserialize");

    assert_eq!(
        import_structured_edit_provider_batch_execution_plan_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderBatchExecutionPlanEnvelope,
        >(case["envelope"].clone())
        .expect("envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_batch_execution_plan_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_462_structured_edit_provider_execution_application_transport_envelope_fixture()
{
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_application_envelope",
    ));
    let application = serde_json::from_value::<StructuredEditProviderExecutionApplication>(
        fixture["structured_edit_provider_execution_application"].clone(),
    )
    .expect("provider execution application should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionApplicationEnvelope>(
        fixture["expected_envelope"].clone(),
    )
    .expect("envelope should deserialize");

    assert_eq!(structured_edit_provider_execution_application_envelope(&application), expected);
    assert_eq!(
        import_structured_edit_provider_execution_application_envelope(&expected),
        Ok(application)
    );
}

#[test]
fn conforms_to_slice_463_structured_edit_provider_execution_application_transport_rejection_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_application_envelope_rejection",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let envelope =
            serde_json::from_value::<StructuredEditProviderExecutionApplicationEnvelope>(
                case["envelope"].clone(),
            )
            .expect("envelope should deserialize");
        let expected = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_application_envelope(&envelope),
            Err(expected)
        );
    }
}

#[test]
fn conforms_to_slice_464_structured_edit_provider_execution_application_envelope_application_fixture()
 {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_provider_execution_application_envelope_application",
    ));
    let envelope = serde_json::from_value::<StructuredEditProviderExecutionApplicationEnvelope>(
        fixture["structured_edit_provider_execution_application_envelope"].clone(),
    )
    .expect("envelope should deserialize");
    let expected = serde_json::from_value::<StructuredEditProviderExecutionApplication>(
        fixture["expected_application"].clone(),
    )
    .expect("expected application should deserialize");

    assert_eq!(
        import_structured_edit_provider_execution_application_envelope(&envelope),
        Ok(expected)
    );

    let cases = fixture["cases"].as_array().expect("cases should be an array");
    for case in cases {
        let rejected_envelope = serde_json::from_value::<
            StructuredEditProviderExecutionApplicationEnvelope,
        >(case["envelope"].clone())
        .expect("rejected envelope should deserialize");
        let expected_error = serde_json::from_value::<StructuredEditTransportImportError>(
            case["expected_error"].clone(),
        )
        .expect("expected error should deserialize");

        assert_eq!(
            import_structured_edit_provider_execution_application_envelope(&rejected_envelope),
            Err(expected_error)
        );
    }
}

#[test]
fn conforms_to_slice_677_structured_edit_crispr_overmatch_fail_closed_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_crispr_overmatch_fail_closed",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let mut actual = serde_json::to_value(
            serde_json::from_value::<StructuredEditExecutionReport>(case["report"].clone())
                .expect("crispr overmatch report should deserialize"),
        )
        .expect("crispr overmatch report should serialize");
        let mut expected = case["report"].clone();
        prune_empty_metadata(&mut actual);
        prune_empty_metadata(&mut expected);
        assert!(actual == expected, "crispr overmatch fail closed payload should match fixture");
    }
}

#[test]
fn conforms_to_slice_695_structured_edit_crispr_acceptance_scenario_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_crispr_acceptance_scenario",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let mut actual = serde_json::to_value(
            serde_json::from_value::<StructuredEditExecutionReport>(case["report"].clone())
                .expect("crispr acceptance scenario report should deserialize"),
        )
        .expect("crispr acceptance scenario report should serialize");
        let mut expected = case["report"].clone();
        prune_empty_metadata(&mut actual);
        prune_empty_metadata(&mut expected);
        assert!(actual == expected, "crispr acceptance scenario payload should match fixture");
    }
}

#[test]
fn conforms_to_slice_678_structured_edit_crispr_append_fallback_insert_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_crispr_append_fallback_insert",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let mut actual = serde_json::to_value(
            serde_json::from_value::<StructuredEditExecutionReport>(case["report"].clone())
                .expect("crispr append fallback report should deserialize"),
        )
        .expect("crispr append fallback report should serialize");
        let mut expected = case["report"].clone();
        prune_empty_metadata(&mut actual);
        prune_empty_metadata(&mut expected);
        assert!(actual == expected, "crispr append fallback insert payload should match fixture");
    }
}

#[test]
fn conforms_to_slice_679_structured_edit_crispr_ruby_comment_owned_rewrite_delete_parity_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_crispr_ruby_comment_owned_rewrite_delete_parity",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let mut actual = serde_json::to_value(
            serde_json::from_value::<StructuredEditExecutionReport>(case["report"].clone()).expect(
                "crispr ruby comment owned rewrite delete parity report should deserialize",
            ),
        )
        .expect("crispr ruby comment owned rewrite delete parity report should serialize");
        let mut expected = case["report"].clone();
        prune_empty_metadata(&mut actual);
        prune_empty_metadata(&mut expected);
        assert!(
            actual == expected,
            "crispr ruby comment owned rewrite delete parity payload should match fixture"
        );
    }
}

#[test]
fn conforms_to_slice_680_structured_edit_crispr_ruby_callable_destination_move_parity_fixture() {
    let fixture = read_fixture_from_path(diagnostics_fixture_path(
        "structured_edit_crispr_ruby_callable_destination_move_parity",
    ));
    let cases = fixture["cases"].as_array().expect("cases should be an array");

    for case in cases {
        let mut actual = serde_json::to_value(
            serde_json::from_value::<StructuredEditExecutionReport>(case["report"].clone())
                .expect("crispr ruby callable destination move parity report should deserialize"),
        )
        .expect("crispr ruby callable destination move parity report should serialize");
        let mut expected = case["report"].clone();
        prune_empty_metadata(&mut actual);
        prune_empty_metadata(&mut expected);
        assert!(
            actual == expected,
            "crispr ruby callable destination move parity payload should match fixture"
        );
    }
}
