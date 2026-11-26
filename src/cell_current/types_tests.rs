// Regression coverage for the validated cell-current types.
use super::{
    dto, AcceptanceContract, AcceptanceMetricLimits, Bit, CaseId, CaseKind, Cell,
    CompatibilitySetting, ControlNumericalBudgets, Curve, Edge, EffectiveSettingsEvidence,
    Endpoints, EventGrid, EventId, EventNumericalBudgets, InputManifest, IntegrationMethod,
    NativeAttemptIssueStatus, NativeRecipeCodeIdentity, NativeRecipeEvidenceBinding,
    NoiseThresholdEquality, NonLabelAdmissionRefusalV1, ObservedSettings, Pin, Point, Prediction,
    Process, R2ReadinessLimitsV1, R3ReadinessFailureCode, R3ReadinessFailureStage,
    ReferenceProfile, RefinementLevel, RefinementTimingBounds, Result, RunContext, RunLimits,
    SettlingLimits, Sha256, SignalFloors, StagedNativeSourceIndex, StaticControlRecipe,
    StaticControlState, TraceLimits, UpstreamIssueStatus, Window,
};
use std::{fs, path::Path};

fn hash(character: char) -> Sha256 {
    Sha256::try_new(character.to_string().repeat(64), "synthetic hash")
        .expect("synthetic hash is valid")
}

#[test]
fn r3_non_label_refusal_has_exact_canonical_shape_and_limits() {
    let limits = R2ReadinessLimitsV1::try_new(
        1_048_576,
        1_048_576,
        1_048_576,
        1_073_741_824,
        1_000_000,
        30,
        22_680,
        2,
        10,
        756,
    )
    .expect("the fixed R2 readiness limits are valid");
    let refusal = NonLabelAdmissionRefusalV1::try_root_failure(
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        None,
        Some(limits),
        Some(Sha256::try_new("a".repeat(64), "measured identity").unwrap()),
    )
    .expect("the canonical after-manifest refusal is valid");

    let text = std::str::from_utf8(refusal.canonical_bytes()).unwrap();
    assert_eq!(
            text,
            concat!(
                "{\"format_version\":1,\"record_type\":\"powerscope.cell_current.r3.admission_refusal\",",
                "\"outcome\":\"blocked_before_label\",\"requested_label\":\"readiness-2\",",
                "\"requested_label_sha256\":\"ecea9353c52b3eb600ab2a1ffe1c674229fd673d08c1afb8691fe093c5c71d84\",",
                "\"native_call_count\":0,\"failure_stage\":\"admission\",",
                "\"failure_code\":\"R3_REQUIREMENTS_APPROVAL_MISMATCH\",",
                "\"primary_failure_detail\":null,\"cleanup_detail_codes\":[],",
                "\"r2_readiness_limits_state\":\"validated_after_manifest\",",
                "\"r2_readiness_limits\":{\"per_stream_byte_cap\":1048576,\"raw_byte_cap\":1048576,",
                "\"artifact_byte_cap\":1048576,\"attempt_byte_cap\":1073741824,",
                "\"maximum_samples\":1000000,\"per_child_wall_timeout_s\":30,",
                "\"total_attempt_wall_timeout_s\":22680,\"term_grace_s\":2,",
                "\"post_kill_reap_s\":10,\"maximum_child_invocations\":756},",
                "\"measured_identity_digest_sha256\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"}"
            )
        );
    assert!(refusal.canonical_bytes().len() <= 4096);
}

#[test]
fn r3_non_label_refusal_rejects_open_or_inconsistent_values() {
    assert!(R2ReadinessLimitsV1::try_new(1, 1, 1, 1, 1, 1, 1, 1, 1, 1).is_err());
    assert!(NonLabelAdmissionRefusalV1::try_root_failure(
        R3ReadinessFailureStage::Reservation,
        R3ReadinessFailureCode::AttemptReservationIndeterminate,
        Some("x".repeat(513)),
        None,
        None,
    )
    .is_err());
    assert!(NonLabelAdmissionRefusalV1::try_cleanup_replaced_failure(
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        vec![R3ReadinessFailureCode::GitHooksRootCleanupMismatch,],
        None,
        None,
    )
    .is_err());
    assert!(NonLabelAdmissionRefusalV1::try_cleanup_replaced_failure(
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch,
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch,
        Vec::new(),
        None,
        None,
    )
    .is_ok());
    for code in [
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
    ] {
        assert!(NonLabelAdmissionRefusalV1::try_root_failure(
            R3ReadinessFailureStage::Admission,
            code,
            None,
            None,
            None,
        )
        .is_err());
        assert!(NonLabelAdmissionRefusalV1::try_cleanup_replaced_failure(
            R3ReadinessFailureStage::Admission,
            code,
            R3ReadinessFailureCode::SentinelParentLifecycleMismatch,
            Vec::new(),
            None,
            None,
        )
        .is_err());
    }
    for code in [
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch,
        R3ReadinessFailureCode::SentinelParentLifecycleMismatch,
    ] {
        assert!(NonLabelAdmissionRefusalV1::try_root_failure(
            R3ReadinessFailureStage::Admission,
            code,
            None,
            None,
            None,
        )
        .is_ok());
    }
    assert!(NonLabelAdmissionRefusalV1::try_cleanup_replaced_failure(
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
        vec![R3ReadinessFailureCode::GitHooksRootCleanupMismatch],
        None,
        None,
    )
    .is_err());
    assert!(NonLabelAdmissionRefusalV1::try_cleanup_replaced_failure(
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
        vec![
            R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
            R3ReadinessFailureCode::NativeSourceSnapshotMismatch,
        ],
        None,
        None,
    )
    .is_err());

    let cleanup = NonLabelAdmissionRefusalV1::try_cleanup_replaced_failure(
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch,
        vec![
            R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
            R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
            R3ReadinessFailureCode::SentinelParentLifecycleMismatch,
        ],
        None,
        None,
    )
    .expect("the fixed cleanup precedence is representable");
    let cleanup_text = std::str::from_utf8(cleanup.canonical_bytes()).unwrap();
    assert!(cleanup_text.contains(
            "\"failure_code\":\"NATIVE_SOURCE_SNAPSHOT_MISMATCH\",\"primary_failure_detail\":\"R3_REQUIREMENTS_APPROVAL_MISMATCH\",\"cleanup_detail_codes\":[\"GIT_HOOKS_ROOT_CLEANUP_MISMATCH\",\"GIT_ENVIRONMENT_ROOT_CLEANUP_MISMATCH\",\"SENTINEL_PARENT_LIFECYCLE_MISMATCH\"]"
        ));
}

#[test]
fn r3_failure_stages_and_inherited_r2_codes_have_exact_wire_names() {
    let stages = [
        R3ReadinessFailureStage::Admission,
        R3ReadinessFailureStage::Reservation,
        R3ReadinessFailureStage::PreChild,
        R3ReadinessFailureStage::Child,
        R3ReadinessFailureStage::PostChild,
        R3ReadinessFailureStage::Artifact,
        R3ReadinessFailureStage::Checkpoint,
        R3ReadinessFailureStage::Summary,
        R3ReadinessFailureStage::Recovery,
    ];
    assert_eq!(
            serde_json::to_string(&stages).unwrap(),
            "[\"admission\",\"reservation\",\"pre_child\",\"child\",\"post_child\",\"artifact\",\"checkpoint\",\"summary\",\"recovery\"]"
        );
    assert_eq!(
        serde_json::to_string(&[
            R3ReadinessFailureCode::RepeatedNativeTime,
            R3ReadinessFailureCode::MaximumStepGapExceeded,
        ])
        .unwrap(),
        "[\"repeated_native_time\",\"maximum_step_gap_exceeded\"]"
    );
}

#[test]
// Verifies the amended closed failure-code set has exactly 73 stable wire values.
fn r3_failure_codes_serialize_to_the_exact_complete_73_value_wire_set() {
    let codes = [
        R3ReadinessFailureCode::Staging,
        R3ReadinessFailureCode::Deck,
        R3ReadinessFailureCode::Process,
        R3ReadinessFailureCode::Diagnostic,
        R3ReadinessFailureCode::RepeatedNativeTime,
        R3ReadinessFailureCode::MaximumStepGapExceeded,
        R3ReadinessFailureCode::Trace,
        R3ReadinessFailureCode::Artifact,
        R3ReadinessFailureCode::Cleanup,
        R3ReadinessFailureCode::Resource,
        R3ReadinessFailureCode::Identity,
        R3ReadinessFailureCode::R3RequirementsApprovalMismatch,
        R3ReadinessFailureCode::R2GoverningDocumentIdentityMismatch,
        R3ReadinessFailureCode::R2RuntimeInputIdentityMismatch,
        R3ReadinessFailureCode::R2ManifestReadinessLimitMismatch,
        R3ReadinessFailureCode::R2NativeExecutableIdentityMismatch,
        R3ReadinessFailureCode::NativeSourceProvisioningMismatch,
        R3ReadinessFailureCode::NativeSourceCandidateRootMismatch,
        R3ReadinessFailureCode::NativeSourceProvisionedRootMismatch,
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch,
        R3ReadinessFailureCode::UnsupportedHTreeEntryMode,
        R3ReadinessFailureCode::UnsupportedGTreeEntryMode,
        R3ReadinessFailureCode::GitHistoryRewriteMetadata,
        R3ReadinessFailureCode::GitExecutableIdentityMismatch,
        R3ReadinessFailureCode::GitAdmissionProcessFailure,
        R3ReadinessFailureCode::GitAdmissionOutputMismatch,
        R3ReadinessFailureCode::UnreviewedBuildInput,
        R3ReadinessFailureCode::HTrackedPrivateExclusionPath,
        R3ReadinessFailureCode::CleanTreeIdentityMismatch,
        R3ReadinessFailureCode::RecheckWorkloadIdentityMismatch,
        R3ReadinessFailureCode::ParserTimingMaximumSetMismatch,
        R3ReadinessFailureCode::RecheckFeasibilityUnproved,
        R3ReadinessFailureCode::FreshCargoBuildRootMismatch,
        R3ReadinessFailureCode::StaleAttemptRootPrecondition,
        R3ReadinessFailureCode::GraphifyPostRefreshCleanupMismatch,
        R3ReadinessFailureCode::IgnoredGroupPathForceAddMismatch,
        R3ReadinessFailureCode::PublicReportCrossDeviceMismatch,
        R3ReadinessFailureCode::SentinelParentLifecycleMismatch,
        R3ReadinessFailureCode::AttemptReservationIndeterminate,
        R3ReadinessFailureCode::RetainedGovernanceArtifactIndeterminate,
        R3ReadinessFailureCode::TransientStageIdentityMismatch,
        R3ReadinessFailureCode::TransientStageRecheckMismatch,
        R3ReadinessFailureCode::TransientStageCleanupMismatch,
        R3ReadinessFailureCode::TransientStageRecoveryMismatch,
        R3ReadinessFailureCode::ChildEnvironmentIdentityMismatch,
        R3ReadinessFailureCode::ChildEnvironmentHardBoundaryMismatch,
        R3ReadinessFailureCode::ChildEnvironmentCleanupMismatch,
        R3ReadinessFailureCode::ChildEnvironmentRecoveryMismatch,
        R3ReadinessFailureCode::SandboxExecutableIdentityMismatch,
        R3ReadinessFailureCode::SandboxProfileIdentityMismatch,
        R3ReadinessFailureCode::SandboxAllowedStageParameterMismatch,
        R3ReadinessFailureCode::SandboxFdInheritanceMismatch,
        R3ReadinessFailureCode::SandboxHostIdentityMismatch,
        R3ReadinessFailureCode::SandboxDeprecationObservationMismatch,
        R3ReadinessFailureCode::SandboxBoundaryPolicyIdentityMismatch,
        R3ReadinessFailureCode::SandboxWrapperLaunchMismatch,
        R3ReadinessFailureCode::SandboxProcessGroupMismatch,
        R3ReadinessFailureCode::SandboxBoundaryRecheckMismatch,
        R3ReadinessFailureCode::SandboxBoundaryCleanupMismatch,
        R3ReadinessFailureCode::SandboxBoundaryRecoveryMismatch,
        R3ReadinessFailureCode::PreflightDurabilityCleanupMismatch,
        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
        R3ReadinessFailureCode::PreparedPrivateReportIndeterminate,
        R3ReadinessFailureCode::PreparedSummaryIndeterminate,
        R3ReadinessFailureCode::PostSummaryPublicationIndeterminate,
        R3ReadinessFailureCode::SummaryNameStateUncertain,
        R3ReadinessFailureCode::SummaryNameConflict,
        R3ReadinessFailureCode::EvidenceArtifactBudgetExhausted,
        R3ReadinessFailureCode::RecoveryEntryMismatch,
        R3ReadinessFailureCode::RecoveryJournalStateCombinationMismatch,
    ];
    let expected = [
        "staging",
        "deck",
        "process",
        "diagnostic",
        "repeated_native_time",
        "maximum_step_gap_exceeded",
        "trace",
        "artifact",
        "cleanup",
        "resource",
        "identity",
        "R3_REQUIREMENTS_APPROVAL_MISMATCH",
        "R2_GOVERNING_DOCUMENT_IDENTITY_MISMATCH",
        "R2_RUNTIME_INPUT_IDENTITY_MISMATCH",
        "R2_MANIFEST_READINESS_LIMIT_MISMATCH",
        "R2_NATIVE_EXECUTABLE_IDENTITY_MISMATCH",
        "NATIVE_SOURCE_PROVISIONING_MISMATCH",
        "NATIVE_SOURCE_CANDIDATE_ROOT_MISMATCH",
        "NATIVE_SOURCE_PROVISIONED_ROOT_MISMATCH",
        "NATIVE_SOURCE_SNAPSHOT_MISMATCH",
        "UNSUPPORTED_H_TREE_ENTRY_MODE",
        "UNSUPPORTED_G_TREE_ENTRY_MODE",
        "GIT_HISTORY_REWRITE_METADATA",
        "GIT_EXECUTABLE_IDENTITY_MISMATCH",
        "GIT_ADMISSION_PROCESS_FAILURE",
        "GIT_ADMISSION_OUTPUT_MISMATCH",
        "UNREVIEWED_BUILD_INPUT",
        "H_TRACKED_PRIVATE_EXCLUSION_PATH",
        "CLEAN_TREE_IDENTITY_MISMATCH",
        "RECHECK_WORKLOAD_IDENTITY_MISMATCH",
        "PARSER_TIMING_MAXIMUM_SET_MISMATCH",
        "RECHECK_FEASIBILITY_UNPROVED",
        "FRESH_CARGO_BUILD_ROOT_MISMATCH",
        "STALE_ATTEMPT_ROOT_PRECONDITION",
        "GRAPHIFY_POST_REFRESH_CLEANUP_MISMATCH",
        "IGNORED_GROUP_PATH_FORCE_ADD_MISMATCH",
        "PUBLIC_REPORT_CROSS_DEVICE_MISMATCH",
        "SENTINEL_PARENT_LIFECYCLE_MISMATCH",
        "ATTEMPT_RESERVATION_INDETERMINATE",
        "RETAINED_GOVERNANCE_ARTIFACT_INDETERMINATE",
        "TRANSIENT_STAGE_IDENTITY_MISMATCH",
        "TRANSIENT_STAGE_RECHECK_MISMATCH",
        "TRANSIENT_STAGE_CLEANUP_MISMATCH",
        "TRANSIENT_STAGE_RECOVERY_MISMATCH",
        "CHILD_ENVIRONMENT_IDENTITY_MISMATCH",
        "CHILD_ENVIRONMENT_HARD_BOUNDARY_MISMATCH",
        "CHILD_ENVIRONMENT_CLEANUP_MISMATCH",
        "CHILD_ENVIRONMENT_RECOVERY_MISMATCH",
        "SANDBOX_EXECUTABLE_IDENTITY_MISMATCH",
        "SANDBOX_PROFILE_IDENTITY_MISMATCH",
        "SANDBOX_ALLOWED_STAGE_PARAMETER_MISMATCH",
        "SANDBOX_FD_INHERITANCE_MISMATCH",
        "SANDBOX_HOST_IDENTITY_MISMATCH",
        "SANDBOX_DEPRECATION_OBSERVATION_MISMATCH",
        "SANDBOX_BOUNDARY_POLICY_IDENTITY_MISMATCH",
        "SANDBOX_WRAPPER_LAUNCH_MISMATCH",
        "SANDBOX_PROCESS_GROUP_MISMATCH",
        "SANDBOX_BOUNDARY_RECHECK_MISMATCH",
        "SANDBOX_BOUNDARY_CLEANUP_MISMATCH",
        "SANDBOX_BOUNDARY_RECOVERY_MISMATCH",
        "PREFLIGHT_DURABILITY_CLEANUP_MISMATCH",
        "GIT_HOOKS_ROOT_IDENTITY_MISMATCH",
        "GIT_HOOKS_ROOT_CLEANUP_MISMATCH",
        "GIT_ENVIRONMENT_ROOT_IDENTITY_MISMATCH",
        "GIT_ENVIRONMENT_ROOT_CLEANUP_MISMATCH",
        "PREPARED_PRIVATE_REPORT_INDETERMINATE",
        "PREPARED_SUMMARY_INDETERMINATE",
        "POST_SUMMARY_PUBLICATION_INDETERMINATE",
        "SUMMARY_NAME_STATE_UNCERTAIN",
        "SUMMARY_NAME_CONFLICT",
        "EVIDENCE_ARTIFACT_BUDGET_EXHAUSTED",
        "RECOVERY_ENTRY_MISMATCH",
        "RECOVERY_JOURNAL_STATE_COMBINATION_MISMATCH",
    ];

    assert_eq!(codes.len(), 73);
    assert_eq!(expected.len(), 73);
    for &code in &codes {
        match code {
            R3ReadinessFailureCode::Staging
            | R3ReadinessFailureCode::Deck
            | R3ReadinessFailureCode::Process
            | R3ReadinessFailureCode::Diagnostic
            | R3ReadinessFailureCode::RepeatedNativeTime
            | R3ReadinessFailureCode::MaximumStepGapExceeded
            | R3ReadinessFailureCode::Trace
            | R3ReadinessFailureCode::Artifact
            | R3ReadinessFailureCode::Cleanup
            | R3ReadinessFailureCode::Resource
            | R3ReadinessFailureCode::Identity
            | R3ReadinessFailureCode::R3RequirementsApprovalMismatch
            | R3ReadinessFailureCode::R2GoverningDocumentIdentityMismatch
            | R3ReadinessFailureCode::R2RuntimeInputIdentityMismatch
            | R3ReadinessFailureCode::R2ManifestReadinessLimitMismatch
            | R3ReadinessFailureCode::R2NativeExecutableIdentityMismatch
            | R3ReadinessFailureCode::NativeSourceProvisioningMismatch
            | R3ReadinessFailureCode::NativeSourceCandidateRootMismatch
            | R3ReadinessFailureCode::NativeSourceProvisionedRootMismatch
            | R3ReadinessFailureCode::NativeSourceSnapshotMismatch
            | R3ReadinessFailureCode::UnsupportedHTreeEntryMode
            | R3ReadinessFailureCode::UnsupportedGTreeEntryMode
            | R3ReadinessFailureCode::GitHistoryRewriteMetadata
            | R3ReadinessFailureCode::GitExecutableIdentityMismatch
            | R3ReadinessFailureCode::GitAdmissionProcessFailure
            | R3ReadinessFailureCode::GitAdmissionOutputMismatch
            | R3ReadinessFailureCode::UnreviewedBuildInput
            | R3ReadinessFailureCode::HTrackedPrivateExclusionPath
            | R3ReadinessFailureCode::CleanTreeIdentityMismatch
            | R3ReadinessFailureCode::RecheckWorkloadIdentityMismatch
            | R3ReadinessFailureCode::ParserTimingMaximumSetMismatch
            | R3ReadinessFailureCode::RecheckFeasibilityUnproved
            | R3ReadinessFailureCode::FreshCargoBuildRootMismatch
            | R3ReadinessFailureCode::StaleAttemptRootPrecondition
            | R3ReadinessFailureCode::GraphifyPostRefreshCleanupMismatch
            | R3ReadinessFailureCode::IgnoredGroupPathForceAddMismatch
            | R3ReadinessFailureCode::PublicReportCrossDeviceMismatch
            | R3ReadinessFailureCode::SentinelParentLifecycleMismatch
            | R3ReadinessFailureCode::AttemptReservationIndeterminate
            | R3ReadinessFailureCode::RetainedGovernanceArtifactIndeterminate
            | R3ReadinessFailureCode::TransientStageIdentityMismatch
            | R3ReadinessFailureCode::TransientStageRecheckMismatch
            | R3ReadinessFailureCode::TransientStageCleanupMismatch
            | R3ReadinessFailureCode::TransientStageRecoveryMismatch
            | R3ReadinessFailureCode::ChildEnvironmentIdentityMismatch
            | R3ReadinessFailureCode::ChildEnvironmentHardBoundaryMismatch
            | R3ReadinessFailureCode::ChildEnvironmentCleanupMismatch
            | R3ReadinessFailureCode::ChildEnvironmentRecoveryMismatch
            | R3ReadinessFailureCode::SandboxExecutableIdentityMismatch
            | R3ReadinessFailureCode::SandboxProfileIdentityMismatch
            | R3ReadinessFailureCode::SandboxAllowedStageParameterMismatch
            | R3ReadinessFailureCode::SandboxFdInheritanceMismatch
            | R3ReadinessFailureCode::SandboxHostIdentityMismatch
            | R3ReadinessFailureCode::SandboxDeprecationObservationMismatch
            | R3ReadinessFailureCode::SandboxBoundaryPolicyIdentityMismatch
            | R3ReadinessFailureCode::SandboxWrapperLaunchMismatch
            | R3ReadinessFailureCode::SandboxProcessGroupMismatch
            | R3ReadinessFailureCode::SandboxBoundaryRecheckMismatch
            | R3ReadinessFailureCode::SandboxBoundaryCleanupMismatch
            | R3ReadinessFailureCode::SandboxBoundaryRecoveryMismatch
            | R3ReadinessFailureCode::PreflightDurabilityCleanupMismatch
            | R3ReadinessFailureCode::GitHooksRootIdentityMismatch
            | R3ReadinessFailureCode::GitHooksRootCleanupMismatch
            | R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch
            | R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch
            | R3ReadinessFailureCode::PreparedPrivateReportIndeterminate
            | R3ReadinessFailureCode::PreparedSummaryIndeterminate
            | R3ReadinessFailureCode::PostSummaryPublicationIndeterminate
            | R3ReadinessFailureCode::SummaryNameStateUncertain
            | R3ReadinessFailureCode::SummaryNameConflict
            | R3ReadinessFailureCode::EvidenceArtifactBudgetExhausted
            | R3ReadinessFailureCode::RecoveryEntryMismatch
            | R3ReadinessFailureCode::RecoveryJournalStateCombinationMismatch => {}
        }
    }
    assert_eq!(
        serde_json::to_string(&codes[..]).unwrap(),
        serde_json::to_string(&expected[..]).unwrap()
    );
}

#[test]
fn r3_readiness_limits_are_derived_from_the_validated_manifest_limits() {
    let run_limits = RunLimits::new(
        dto::RunLimitsDto {
            per_child_wall_timeout_s: 30,
            total_attempt_wall_timeout_s: 22_680,
            term_grace_s: 2,
            post_kill_reap_s: 10,
            per_stream_byte_cap: 1_048_576,
            raw_byte_cap: 1_048_576,
            maximum_samples: 1_000_000,
            artifact_byte_cap: 1_048_576,
            attempt_byte_cap: 1_073_741_824,
            maximum_child_invocations: 756,
        },
        "readiness",
    )
    .expect("the exact R2 manifest limits validate");
    let limits = R2ReadinessLimitsV1::try_from_run_limits(&run_limits)
        .expect("the typed R3 limits are derived without caller-authored substitutions");
    assert_eq!(
            serde_json::to_string(&limits).unwrap(),
            "{\"per_stream_byte_cap\":1048576,\"raw_byte_cap\":1048576,\"artifact_byte_cap\":1048576,\"attempt_byte_cap\":1073741824,\"maximum_samples\":1000000,\"per_child_wall_timeout_s\":30,\"total_attempt_wall_timeout_s\":22680,\"term_grace_s\":2,\"post_kill_reap_s\":10,\"maximum_child_invocations\":756}"
        );
}

#[test]
fn upstream_issue_status_has_the_closed_four_state_wire_contract() {
    let statuses = [
        (UpstreamIssueStatus::OpenNoReply, "open_no_reply"),
        (
            UpstreamIssueStatus::RepliedNonContradictory,
            "replied_non_contradictory",
        ),
        (UpstreamIssueStatus::Confirmed, "confirmed"),
        (UpstreamIssueStatus::Contradicted, "contradicted"),
    ];
    for (status, expected) in statuses {
        assert_eq!(
            serde_json::to_string(&status).expect("closed status serializes"),
            format!("\"{expected}\"")
        );
    }
}

#[test]
fn r2_implementation_review_requires_hashed_exact_non_build_file_entries() {
    let valid = br#"{
            "implementation_commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "independent_code_review_sha256":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "reviewer":"gpt_5_6_sol",
            "verdict":"approved",
            "native_recipe_spec_sha256":"78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a",
            "native_recipe_approval_sha256":"46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd",
            "reviewed_non_build_untracked_allowlist":[{
                "relative_path":"graphify-out/memory/query.md",
                "sha256":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
            }]
        }"#;
    let review = super::NativeRecipeImplementationReview::parse(valid)
        .expect("an independently reviewed exact Graphify file and hash are accepted");
    let portable = serde_json::to_value(&review).expect("review record serializes");
    assert_eq!(
        portable["reviewed_non_build_untracked_allowlist"][0]["relative_path"],
        "graphify-out/memory/query.md"
    );
    assert_eq!(
        portable["reviewed_non_build_untracked_allowlist"][0]["sha256"],
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
    );

    for rejected_path in [
        "graphify-out/memory",
        "graphify-out/cache/expanded.json",
        ".superpowers/sdd/task.log",
        "src/cell_current/workflow.rs",
    ] {
        let rejected = String::from_utf8(valid.to_vec())
            .expect("test JSON is UTF-8")
            .replace("graphify-out/memory/query.md", rejected_path);
        assert!(
            super::NativeRecipeImplementationReview::parse(rejected.as_bytes()).is_err(),
            "the review allowlist must reject the non-build path {rejected_path}"
        );
    }

    let mut legacy_string_entry: serde_json::Value =
        serde_json::from_slice(valid).expect("test JSON parses");
    legacy_string_entry["reviewed_non_build_untracked_allowlist"] =
        serde_json::json!(["graphify-out/memory/query.md"]);
    let legacy_string_entry =
        serde_json::to_vec(&legacy_string_entry).expect("legacy test JSON serializes");
    assert!(
        super::NativeRecipeImplementationReview::parse(&legacy_string_entry).is_err(),
        "the review format must not accept an unhashed legacy path string"
    );
}

#[test]
fn r2_portable_recipe_evidence_keeps_the_qualified_assumption_and_code_identity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let inputs = crate::cell_current::parse_inputs(
        &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
            .expect("R2 input fixture exists"),
    )
    .expect("R2 manifest parses");
    let profile = crate::cell_current::parse_profile(
        &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
            .expect("R2 profile fixture exists"),
        &inputs,
    )
    .expect("R2 profile binds the exact manifest bytes");
    let issue = inputs
        .license_assumption()
        .expect("R2 carries the user assumption")
        .upstream_issue_url()
        .to_owned();
    let issue_status = NativeAttemptIssueStatus::try_new(
        UpstreamIssueStatus::OpenNoReply,
        issue.clone(),
        Vec::new(),
        "The exact-byte issue was read and still has no reply.".to_owned(),
    )
    .expect("the saved no-reply snapshot is valid");
    let identity = NativeRecipeCodeIdentity::try_new(
        "a".repeat(40),
        "a".repeat(40),
        "a".repeat(40),
        false,
        vec![super::ReviewedNonBuildUntrackedFile::try_new(
            "graphify-out/.graphify_python".to_owned(),
            hash('c'),
            "synthetic reviewed non-build file",
        )
        .expect("an exact synthetic Graphify file is valid")],
    )
    .expect("a clean reviewed code identity is valid");
    let evidence = NativeRecipeEvidenceBinding::try_new(
        &inputs,
        &profile,
        issue_status,
        identity,
        false,
        None,
        None,
    )
    .expect("R2 portable evidence binds only the qualified user assumption");
    let portable = serde_json::to_value(&evidence).expect("R2 evidence serializes");

    assert_eq!(
        portable["input_manifest_sha256"],
        inputs.original_bytes_sha256().as_str()
    );
    assert_eq!(
        portable["profile_sha256"],
        profile.profile_sha256().as_str()
    );
    assert_eq!(portable["source_identities"].as_array().unwrap().len(), 12);
    assert_eq!(
        portable["expected_staged_tree_index"]["entries"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    assert_eq!(
        portable["expected_staged_tree_index"]["sha256"]
            .as_str()
            .expect("the expected staged index has a SHA-256"),
        StagedNativeSourceIndex::from_r2_manifest(&inputs)
            .expect("R2 manifest has the exact eleven-file staging index")
            .sha256()
            .as_str()
    );
    assert_eq!(
        portable["license_assumption"]["display"],
        "Apache-2.0 — user-assumed; upstream unconfirmed"
    );
    assert_eq!(portable["native_recipe_approved"], false);
    assert_eq!(
        portable["diagnostic_inheritance"],
        "required_in_every_later_native_reference_deck"
    );
    assert_eq!(
        portable["fixed_argv"],
        serde_json::json!(["-n", "-D", "ngbehavior=hsa", "-b", "deck.cir"])
    );
    assert!(!serde_json::to_string(&evidence)
        .expect("R2 evidence serializes")
        .contains("\"license\":\"Apache-2.0\""));

    let contradicted = NativeAttemptIssueStatus::try_new(
            UpstreamIssueStatus::Contradicted,
            issue,
            vec!["https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-1".to_owned()],
            "The official reply contradicts the previous assumption.".to_owned(),
        )
        .expect("a contradicted saved snapshot is structurally valid");
    let clean_identity = NativeRecipeCodeIdentity::try_new(
        "a".repeat(40),
        "a".repeat(40),
        "a".repeat(40),
        false,
        Vec::new(),
    )
    .expect("a clean code identity is valid");
    assert!(NativeRecipeEvidenceBinding::try_new(
        &inputs,
        &profile,
        contradicted,
        clean_identity,
        false,
        None,
        None,
    )
    .is_err());
    assert!(NativeRecipeCodeIdentity::try_new(
        "a".repeat(40),
        "a".repeat(40),
        "a".repeat(40),
        true,
        Vec::new(),
    )
    .is_err());
}

#[test]
fn native_attempt_issue_snapshot_is_closed_and_only_a_contradiction_blocks_a_new_call() {
    let issue = "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5";
    let open = NativeAttemptIssueStatus::try_new(
        UpstreamIssueStatus::OpenNoReply,
        issue.to_owned(),
        Vec::new(),
        "No maintainer reply is visible at the recorded check.".to_owned(),
    )
    .expect("an unanswered exact issue can use the user's stated assumption");
    assert!(open.permits_native_attempt());

    let reply = "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-1";
    for status in [
        UpstreamIssueStatus::RepliedNonContradictory,
        UpstreamIssueStatus::Confirmed,
    ] {
        let snapshot = NativeAttemptIssueStatus::try_new(
            status,
            issue.to_owned(),
            vec![reply.to_owned()],
            "The recorded reply does not contradict the authorized use.".to_owned(),
        )
        .expect("a reply status requires a fetched comment identity");
        assert!(snapshot.permits_native_attempt());
    }
    let later_non_contradictory = NativeAttemptIssueStatus::try_new(
            UpstreamIssueStatus::RepliedNonContradictory,
            issue.to_owned(),
            vec![
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465847439".to_owned(),
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465895330".to_owned(),
            ],
            "The two recorded contributor replies provide non-contradictory provenance leads but do not bind the exact pinned Liberty bytes to a licensed build.".to_owned(),
        )
        .expect("the later no-network status snapshot has canonical fetched comment identities");
    assert!(later_non_contradictory.permits_native_attempt());
    let contradiction = NativeAttemptIssueStatus::try_new(
        UpstreamIssueStatus::Contradicted,
        issue.to_owned(),
        vec![reply.to_owned()],
        "The recorded reply contradicts the exact-blob assumption.".to_owned(),
    )
    .expect("a contradiction is a valid closed status snapshot");
    assert!(!contradiction.permits_native_attempt());
    assert!(NativeAttemptIssueStatus::try_new(
        UpstreamIssueStatus::OpenNoReply,
        issue.to_owned(),
        vec![reply.to_owned()],
        "An open-no-reply status cannot carry a comment.".to_owned(),
    )
    .is_err());
    assert!(NativeAttemptIssueStatus::try_new(
        UpstreamIssueStatus::Confirmed,
        issue.to_owned(),
        Vec::new(),
        "A confirmed status without a fetched comment is unsupported.".to_owned(),
    )
    .is_err());
}

fn point(t_s: f64, value: f64) -> Point {
    Point::try_new(t_s, value).expect("finite synthetic point")
}

fn metric_limits() -> AcceptanceMetricLimits {
    AcceptanceMetricLimits::try_new(
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
    )
    .expect("positive synthetic metric limits are valid")
}

fn metric_limits_with_timing(
    t10_error_s: f64,
    t50_error_s: f64,
    t90_error_s: f64,
) -> AcceptanceMetricLimits {
    AcceptanceMetricLimits::try_new(
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        1.0,
        t10_error_s,
        t50_error_s,
        t90_error_s,
    )
    .expect("positive synthetic metric limits are valid")
}

fn synthetic_contract(
    limits: AcceptanceMetricLimits,
    bounds: RefinementTimingBounds,
) -> Result<AcceptanceContract> {
    AcceptanceContract::try_new(
        hash('a'),
        hash('b'),
        hash('c'),
        hash('d'),
        hash('e'),
        limits,
        bounds,
        1.0e-6,
        1.0e-15,
        1.0e-16,
        10.0,
        NoiseThresholdEquality::AtThresholdIsQuiescent,
    )
}

#[test]
fn task_six_metric_records_bind_identities_and_explicit_timing_policy() {
    let case_id = CaseId::try_new(
        EventId::try_new(0).expect("valid event"),
        CaseKind::HeldOut,
        0,
        0,
    )
    .expect("valid held-out case");
    let prediction = Prediction::try_new(
        case_id.clone(),
        hash('a'),
        hash('b'),
        hash('c'),
        hash('d'),
        Curve::try_new(vec![point(0.0, 0.0), point(1.0, 1.0)]).expect("valid curve"),
        Endpoints::try_new(0.0, 1.0).expect("finite endpoints"),
    )
    .expect("complete prediction is valid");
    assert_eq!(prediction.case_id(), &case_id);
    assert_eq!(prediction.model_sha256(), &hash('c'));

    let limits = metric_limits();
    let contract = AcceptanceContract::try_new(
        hash('a'),
        hash('b'),
        hash('c'),
        hash('d'),
        hash('e'),
        limits.clone(),
        RefinementTimingBounds::try_new(0.1, 0.1).expect("timing bounds at equality pass"),
        1.0e-6,
        1.0e-15,
        1.0e-16,
        10.0,
        NoiseThresholdEquality::AtThresholdIsQuiescent,
    )
    .expect("positive synthetic metric contract is valid");
    assert_eq!(
        contract.noise_threshold_equality(),
        NoiseThresholdEquality::AtThresholdIsQuiescent
    );
    assert_eq!(contract.baseline_factor(), 10.0);

    assert!(AcceptanceContract::try_new(
        hash('a'),
        hash('b'),
        hash('c'),
        hash('d'),
        hash('e'),
        limits,
        RefinementTimingBounds::try_new(0.100_000_1, 0.1)
            .expect("finite timing bounds are syntactically valid"),
        1.0e-6,
        1.0e-15,
        1.0e-16,
        9.999,
        NoiseThresholdEquality::AtThresholdIsActive,
    )
    .is_err());
}

#[test]
fn task_six_contract_enforces_both_refinement_timing_pairs_at_the_exact_tenth() {
    let equality_bounds = RefinementTimingBounds::try_new(0.1, 0.1)
        .expect("positive synthetic timing bounds are valid");

    for (name, limits) in [
        ("t10", metric_limits_with_timing(1.0, 2.0, 2.0)),
        ("t50", metric_limits_with_timing(2.0, 1.0, 2.0)),
        ("t90", metric_limits_with_timing(2.0, 2.0, 1.0)),
    ] {
        assert!(
            synthetic_contract(limits.clone(), equality_bounds).is_ok(),
            "both timing pairs at one tenth of {name} must pass inclusively"
        );

        let above = f64::from_bits(0.1_f64.to_bits() + 1);
        assert!(
            synthetic_contract(
                limits.clone(),
                RefinementTimingBounds::try_new(above, 0.1).unwrap(),
            )
            .is_err(),
            "level zero-to-one next-up bound must fail {name}"
        );
        assert!(
            synthetic_contract(limits, RefinementTimingBounds::try_new(0.1, above).unwrap(),)
                .is_err(),
            "level one-to-two next-up bound must fail {name}"
        );
    }
}

#[test]
fn run_limits_expose_validated_execution_and_artifact_bounds() {
    let limits = RunLimits::new(
        dto::RunLimitsDto {
            per_child_wall_timeout_s: 7,
            total_attempt_wall_timeout_s: 11,
            term_grace_s: 2,
            post_kill_reap_s: 3,
            per_stream_byte_cap: 13,
            raw_byte_cap: 17,
            maximum_samples: 19,
            artifact_byte_cap: 23,
            attempt_byte_cap: 29,
            maximum_child_invocations: super::READINESS_MAX_CHILD_INVOCATIONS,
        },
        "readiness",
    )
    .expect("synthetic readiness limits are valid");

    assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 11);
    assert_eq!(limits.maximum_samples(), 19);
    assert_eq!(limits.artifact_byte_cap(), 23);
    assert_eq!(limits.attempt_byte_cap(), 29);
    assert_eq!(
        limits.maximum_child_invocations(),
        super::READINESS_MAX_CHILD_INVOCATIONS
    );
}

#[test]
fn effective_settings_bind_checked_observations_to_inputs_and_profile_level() {
    let inputs = crate::cell_current::inputs::test_manifest_for_events();
    let profile = super::test_reference_profile_for_inputs(&inputs);
    let observed = observed_settings(
        25.0,
        "tt",
        "compatibility",
        "all",
        IntegrationMethod::Gear,
        1.0e-9,
        1.0e-5,
        1.0e-12,
    );

    let evidence = EffectiveSettingsEvidence::try_new(
        &inputs,
        &profile,
        0,
        observed,
        Sha256::try_new("e".repeat(64), "synthetic stdout hash").unwrap(),
        Sha256::try_new("f".repeat(64), "synthetic stderr hash").unwrap(),
    )
    .expect("synthetic checked settings match level zero");

    assert_eq!(evidence.operating_temperature_c(), 25.0);
    assert_eq!(evidence.process(), Process::Typical);
    assert_eq!(evidence.legacy_tt_section(), Some("tt"));
    assert_eq!(evidence.integration_method(), IntegrationMethod::Gear);
    assert_eq!(evidence.maximum_timestep_s(), 1.0e-9);
    assert_eq!(evidence.relative_tolerance(), 1.0e-5);
    assert_eq!(evidence.absolute_tolerance_a(), 1.0e-12);
    assert_eq!(evidence.compatibility_settings()[0].key(), "compatibility");
    assert_eq!(evidence.compatibility_settings()[0].value(), "all");

    for (label, observed) in [
        (
            "temperature",
            observed_settings(
                26.0,
                "tt",
                "compatibility",
                "all",
                IntegrationMethod::Gear,
                1.0e-9,
                1.0e-5,
                1.0e-12,
            ),
        ),
        (
            "section",
            observed_settings(
                25.0,
                "ff",
                "compatibility",
                "all",
                IntegrationMethod::Gear,
                1.0e-9,
                1.0e-5,
                1.0e-12,
            ),
        ),
        (
            "compatibility value",
            observed_settings(
                25.0,
                "tt",
                "compatibility",
                "none",
                IntegrationMethod::Gear,
                1.0e-9,
                1.0e-5,
                1.0e-12,
            ),
        ),
        (
            "integration method",
            observed_settings(
                25.0,
                "tt",
                "compatibility",
                "all",
                IntegrationMethod::Trapezoidal,
                1.0e-9,
                1.0e-5,
                1.0e-12,
            ),
        ),
        (
            "maximum timestep",
            observed_settings(
                25.0,
                "tt",
                "compatibility",
                "all",
                IntegrationMethod::Gear,
                2.0e-9,
                1.0e-5,
                1.0e-12,
            ),
        ),
        (
            "relative tolerance",
            observed_settings(
                25.0,
                "tt",
                "compatibility",
                "all",
                IntegrationMethod::Gear,
                1.0e-9,
                2.0e-5,
                1.0e-12,
            ),
        ),
        (
            "absolute current tolerance",
            observed_settings(
                25.0,
                "tt",
                "compatibility",
                "all",
                IntegrationMethod::Gear,
                1.0e-9,
                1.0e-5,
                2.0e-12,
            ),
        ),
    ] {
        assert!(
            EffectiveSettingsEvidence::try_new(
                &inputs,
                &profile,
                0,
                observed,
                Sha256::try_new("e".repeat(64), "synthetic stdout hash").unwrap(),
                Sha256::try_new("f".repeat(64), "synthetic stderr hash").unwrap(),
            )
            .is_err(),
            "observed {label} mismatch was accepted"
        );
    }
    assert!(
        ObservedSettings::try_new(
            f64::NAN,
            Process::Typical,
            "tt".into(),
            vec![CompatibilitySetting::new("compatibility".into(), "all".into()).unwrap()],
            IntegrationMethod::Gear,
            1.0e-12,
            1.0e-5,
            1.0e-12,
        )
        .is_err(),
        "nonfinite observed temperature was accepted"
    );
}

#[test]
fn r2_direct_diagnostic_can_bind_a_canonical_context_without_a_liberty_section() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let inputs = crate::cell_current::parse_inputs(
        &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
            .expect("R2 input fixture exists"),
    )
    .expect("R2 input fixture parses");
    let profile = crate::cell_current::parse_profile(
        &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
            .expect("R2 profile fixture exists"),
        &inputs,
    )
    .expect("R2 profile binds the exact manifest");
    let diagnostic = crate::cell_current::workflow::parse_native_diagnostic(
        &fs::read(root.join("fixtures/cell-current/ngspice-47-r2-native-diagnostic.txt"))
            .expect("R2 diagnostic fixture exists"),
        b"",
    )
    .expect("R2 diagnostic parses");
    let direct = diagnostic
        .r2_direct_source_settings_evidence(&inputs, &profile, 0)
        .expect("R2 diagnostic binds direct source settings");
    let settings =
        EffectiveSettingsEvidence::from_verified_r2_direct_source(&inputs, &profile, 0, direct)
            .expect("R2 direct settings bind a full canonical context");
    let case = crate::cell_current::cases(&inputs, CaseKind::Calibration)
        .expect("R2 calibration cases exist")
        .into_iter()
        .find(|case| {
            case.id().event().get() == 0
                && case.id().slew_index() == 1
                && case.id().load_index() == 1
        })
        .expect("R2 midpoint inverter case exists");
    let context = RunContext::from_canonical_invocation(
        crate::cell_current::deck::render_checked_deck(&inputs, &profile, &case, 0)
            .expect("R2 canonical deck renders")
            .into_invocation(),
        &inputs,
        &profile,
        settings,
    )
    .expect("R2 direct diagnostics bind the canonical context");

    assert_eq!(context.effective_settings().legacy_tt_section(), None);
    assert_eq!(
        context.effective_settings().direct_model_selection_id(),
        Some("direct_tt_nfet_01v8_pfet_01v8_hvt")
    );
}

#[test]
fn r2_direct_recipe_cannot_be_represented_as_legacy_tt_section_evidence() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let inputs = crate::cell_current::parse_inputs(
        &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
            .expect("R2 input fixture exists"),
    )
    .expect("R2 manifest parses");
    let profile = crate::cell_current::parse_profile(
        &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
            .expect("R2 profile fixture exists"),
        &inputs,
    )
    .expect("R2 profile binds its manifest");
    let level = profile.level(0).expect("R2 profile has level zero");
    let observed = ObservedSettings::try_new(
        inputs.cells()[0].temperature_c(),
        Process::Typical,
        inputs.tt_section().to_owned(),
        inputs.ngspice().compatibility_settings().to_vec(),
        level.integration_method(),
        level.maximum_timestep_s(),
        level.relative_tolerance(),
        level.absolute_tolerance_a(),
    )
    .expect("a structurally valid legacy-shaped observation can be constructed");

    assert!(
        EffectiveSettingsEvidence::try_new(&inputs, &profile, 0, observed, hash('e'), hash('f'),)
            .is_err(),
        "R2 must not turn the Liberty corner into runtime model-selection evidence"
    );
}

#[test]
fn curve_rejects_a_single_point() {
    let point = Point::try_new(0.0, -2.0).expect("finite test point");
    assert!(Curve::try_new(vec![point]).is_err());
}

#[test]
fn curve_new_uses_the_same_minimum_point_rule() {
    let point = Point::try_new(0.0, -2.0).expect("finite test point");
    assert!(Curve::new(vec![point]).is_err());
}

#[test]
fn curve_interpolates_inside_its_domain_without_extrapolation() {
    let curve = Curve::new(vec![
        Point::try_new(0.0, -2.0).expect("finite test point"),
        Point::try_new(2.0, 0.0).expect("finite test point"),
    ])
    .expect("two points form a curve");

    assert_eq!(curve.value_at(1.0).unwrap(), -1.0);
    assert!(curve.value_at(-0.1).is_err());
    assert!(curve.value_at(2.1).is_err());
}

#[test]
fn linear_curve_integral_keeps_returned_current() {
    let curve = Curve::new(vec![
        Point::try_new(0.0, -2.0).expect("finite test point"),
        Point::try_new(2.0, 0.0).expect("finite test point"),
    ])
    .expect("two points form a curve");
    let window = Window::try_new(0.0, 2.0).expect("valid test window");

    assert_eq!(curve.integral(window).unwrap(), -2.0);
}

#[test]
fn curve_and_window_accept_negative_relative_times() {
    let curve = Curve::new(vec![
        Point::try_new(-1.0, 0.0).expect("relative time is finite"),
        Point::try_new(1.0, 2.0).expect("relative time is finite"),
    ])
    .expect("relative-time curve is valid");
    let window = Window::try_new(-1.0, 1.0).expect("relative window is valid");

    assert_eq!(curve.integral(window).unwrap(), 2.0);
}

#[test]
fn reference_profile_enforces_inclusive_control_budget_ceilings() {
    let inputs = crate::cell_current::inputs::test_manifest_for_events();
    let floors =
        SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).expect("valid synthetic signal floors");
    let current_ceiling_a = floors.current_floor_a() / 10.0;
    let charge_ceiling_c = floors.charge_floor_c() / 10.0;
    let energy_ceiling_j = 1.8 * floors.charge_floor_c() / 10.0;
    let budgets = |maximum_current_difference_a,
                   integrated_current_difference_c,
                   total_energy_difference_j,
                   initial_endpoint_difference_a,
                   final_endpoint_difference_a| {
        ControlNumericalBudgets::try_new(
            maximum_current_difference_a,
            integrated_current_difference_c,
            total_energy_difference_j,
            initial_endpoint_difference_a,
            final_endpoint_difference_a,
        )
        .expect("positive synthetic control budgets")
    };

    assert!(profile_with_control_budgets(
        &inputs,
        floors,
        budgets(
            current_ceiling_a / 2.0,
            charge_ceiling_c / 2.0,
            energy_ceiling_j / 2.0,
            current_ceiling_a / 2.0,
            current_ceiling_a / 2.0,
        ),
    )
    .is_ok());
    assert!(profile_with_control_budgets(
        &inputs,
        floors,
        budgets(
            current_ceiling_a,
            charge_ceiling_c,
            energy_ceiling_j,
            current_ceiling_a,
            current_ceiling_a,
        ),
    )
    .is_ok());

    for (field, budget) in [
        (
            "maximum current",
            budgets(
                current_ceiling_a * 1.1,
                charge_ceiling_c / 2.0,
                energy_ceiling_j / 2.0,
                current_ceiling_a / 2.0,
                current_ceiling_a / 2.0,
            ),
        ),
        (
            "integrated current",
            budgets(
                current_ceiling_a / 2.0,
                charge_ceiling_c * 1.1,
                energy_ceiling_j / 2.0,
                current_ceiling_a / 2.0,
                current_ceiling_a / 2.0,
            ),
        ),
        (
            "energy",
            budgets(
                current_ceiling_a / 2.0,
                charge_ceiling_c / 2.0,
                energy_ceiling_j * 1.1,
                current_ceiling_a / 2.0,
                current_ceiling_a / 2.0,
            ),
        ),
        (
            "initial endpoint",
            budgets(
                current_ceiling_a / 2.0,
                charge_ceiling_c / 2.0,
                energy_ceiling_j / 2.0,
                current_ceiling_a * 1.1,
                current_ceiling_a / 2.0,
            ),
        ),
        (
            "final endpoint",
            budgets(
                current_ceiling_a / 2.0,
                charge_ceiling_c / 2.0,
                energy_ceiling_j / 2.0,
                current_ceiling_a / 2.0,
                current_ceiling_a * 1.1,
            ),
        ),
    ] {
        assert!(
            profile_with_control_budgets(&inputs, floors, budget).is_err(),
            "{field} budget above its ceiling was accepted"
        );
    }

    let overflow_charge_floor = SignalFloors::try_new(1.0e-6, 1.0e-6, f64::MAX)
        .expect("finite signal floors can expose derived ceiling overflow");
    assert!(profile_with_control_budgets(
        &inputs,
        overflow_charge_floor,
        budgets(
            current_ceiling_a / 2.0,
            charge_ceiling_c / 2.0,
            energy_ceiling_j / 2.0,
            current_ceiling_a / 2.0,
            current_ceiling_a / 2.0,
        ),
    )
    .is_err());
}

#[test]
fn reference_profile_rejects_endpoint_and_preparation_windows_that_touch_or_cross_the_widest_ramp()
{
    let inputs = crate::cell_current::inputs::test_manifest_for_events();
    let unchanged_nand = inputs
        .events()
        .iter()
        .find(|event| {
            event.cell() == Cell::Nand2_1
                && event.changed() == Pin::A
                && event.edge() == Edge::Rise
                && event.before()[1].1 == Bit::Low
        })
        .expect("canonical unchanged-output NAND event exists");
    assert_eq!(
        crate::cell_current::expected_output(unchanged_nand, false).unwrap(),
        Bit::High
    );
    assert_eq!(
        crate::cell_current::expected_output(unchanged_nand, true).unwrap(),
        Bit::High
    );
    let metadata = inputs
        .cells()
        .iter()
        .find(|metadata| metadata.cell() == unchanged_nand.cell())
        .expect("validated metadata exists for NAND");
    let thresholds = metadata.rise_slew_thresholds();
    let half_widest_ramp_s = metadata.legal_slew().maximum_s()
        / (thresholds.high_fraction() - thresholds.low_fraction())
        / 2.0;
    let maximum_crossing_shift_s = 1.0e-12;
    let before_ramp_limit_s = -half_widest_ramp_s - maximum_crossing_shift_s;
    let after_ramp_limit_s = half_widest_ramp_s + maximum_crossing_shift_s;

    let valid_initial = Window::try_new(-1.5e-9, -1.0e-9).unwrap();
    let valid_final = Window::try_new(1.0e-9, 1.5e-9).unwrap();
    let valid_preparation = Window::try_new(-1.5e-9, -1.0e-9).unwrap();
    for (label, initial, final_control, preparation) in [
        (
            "reversed endpoint windows",
            Window::try_new(1.0e-9, 1.5e-9).unwrap(),
            Window::try_new(-1.5e-9, -1.0e-9).unwrap(),
            valid_preparation,
        ),
        (
            "overlapping endpoint windows before the event",
            valid_initial,
            Window::try_new(-1.4e-9, -9.0e-10).unwrap(),
            valid_preparation,
        ),
        (
            "initial window intersects the widest measured ramp",
            Window::try_new(-9.0e-10, -8.0e-10).unwrap(),
            valid_final,
            valid_preparation,
        ),
        (
            "final window intersects the widest measured ramp",
            valid_initial,
            Window::try_new(8.0e-10, 9.0e-10).unwrap(),
            valid_preparation,
        ),
        (
            "initial window touches the allowed crossing margin",
            Window::try_new(before_ramp_limit_s - 1.0e-10, before_ramp_limit_s).unwrap(),
            valid_final,
            valid_preparation,
        ),
        (
            "final window touches the allowed crossing margin",
            valid_initial,
            Window::try_new(after_ramp_limit_s, after_ramp_limit_s + 1.0e-10).unwrap(),
            valid_preparation,
        ),
        (
            "preparation settling window intersects the widest measured ramp",
            valid_initial,
            valid_final,
            Window::try_new(-9.0e-10, -8.0e-10).unwrap(),
        ),
        (
            "preparation settling window touches the allowed crossing margin",
            valid_initial,
            valid_final,
            Window::try_new(before_ramp_limit_s - 1.0e-10, before_ramp_limit_s).unwrap(),
        ),
    ] {
        assert!(
            profile_with_event_windows(
                &inputs,
                unchanged_nand.id(),
                initial,
                final_control,
                preparation,
            )
            .is_err(),
            "{label} was accepted for the unchanged-output NAND event"
        );
    }
}

fn profile_with_event_windows(
    inputs: &InputManifest,
    event_id: super::EventId,
    initial_window: Window,
    final_window: Window,
    preparation_window: Window,
) -> Result<ReferenceProfile> {
    let analysis_window = Window::try_new(-2.0e-9, 2.0e-9)?;
    let default_preparation_window = Window::try_new(-1.5e-9, -1.0e-9)?;
    let event_grids = inputs
        .events()
        .iter()
        .map(|event| {
            EventGrid::try_new(
                event.id(),
                4.0e-9,
                analysis_window,
                1.0e-10,
                if event.id() == event_id {
                    preparation_window
                } else {
                    default_preparation_window
                },
                vec![-2.0e-9, 0.0, 2.0e-9],
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let levels = (0..3)
        .map(|level| {
            RefinementLevel::try_new(
                level,
                1.0e-12 / (level as f64 + 1.0),
                IntegrationMethod::Gear,
                1.0e-5,
                1.0e-12,
                1.0e-6,
                1.0e-3,
            )
        })
        .collect::<Result<Vec<_>>>()?;

    ReferenceProfile::try_new(
        inputs,
        Sha256::try_new("c".repeat(64), "synthetic profile hash")?,
        event_grids,
        levels,
        StaticControlRecipe::try_new(StaticControlState::Initial, initial_window, true)?,
        StaticControlRecipe::try_new(StaticControlState::Final, final_window, true)?,
        SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6)?,
        TraceLimits::try_new(1024 * 1024, 10_000)?,
        SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15)?,
        EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6)?,
        ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8)?,
    )
}

fn profile_with_control_budgets(
    inputs: &InputManifest,
    signal_floors: SignalFloors,
    control_numerical_budgets: ControlNumericalBudgets,
) -> Result<ReferenceProfile> {
    let analysis_window = Window::try_new(-2.0e-9, 2.0e-9)?;
    let event_grids = inputs
        .events()
        .iter()
        .map(|event| {
            EventGrid::try_new(
                event.id(),
                4.0e-9,
                analysis_window,
                1.0e-10,
                Window::try_new(-1.5e-9, -1.0e-9)?,
                vec![-2.0e-9, 0.0, 2.0e-9],
            )
        })
        .collect::<Result<Vec<_>>>()?;
    let levels = (0..3)
        .map(|level| {
            RefinementLevel::try_new(
                level,
                1.0e-12 / (level as f64 + 1.0),
                IntegrationMethod::Gear,
                1.0e-5,
                1.0e-12,
                1.0e-6,
                1.0e-3,
            )
        })
        .collect::<Result<Vec<_>>>()?;

    ReferenceProfile::try_new(
        inputs,
        Sha256::try_new("b".repeat(64), "synthetic profile hash")?,
        event_grids,
        levels,
        StaticControlRecipe::try_new(
            StaticControlState::Initial,
            Window::try_new(-1.5e-9, -1.0e-9)?,
            true,
        )?,
        StaticControlRecipe::try_new(
            StaticControlState::Final,
            Window::try_new(1.0e-9, 1.5e-9)?,
            true,
        )?,
        SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6)?,
        TraceLimits::try_new(1024 * 1024, 10_000)?,
        signal_floors,
        EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6)?,
        control_numerical_budgets,
    )
}

#[allow(clippy::too_many_arguments)]
fn observed_settings(
    operating_temperature_c: f64,
    tt_section: &str,
    compatibility_key: &str,
    compatibility_value: &str,
    integration_method: IntegrationMethod,
    maximum_timestep_s: f64,
    relative_tolerance: f64,
    absolute_tolerance_a: f64,
) -> ObservedSettings {
    ObservedSettings::try_new(
        operating_temperature_c,
        Process::Typical,
        tt_section.into(),
        vec![
            CompatibilitySetting::new(compatibility_key.into(), compatibility_value.into())
                .expect("synthetic compatibility setting is valid"),
        ],
        integration_method,
        maximum_timestep_s,
        relative_tolerance,
        absolute_tolerance_a,
    )
    .expect("synthetic observed settings are finite and well formed")
}
