// Checks that sibling code uses validated reports without exposing private diagnostics.

use super::{events, evidence, types};

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    sync::atomic::{AtomicU64, Ordering},
};

// Builds a valid synthetic digest for report construction.
fn hash(character: char) -> evidence::EvidenceHash {
    evidence::EvidenceHash::try_new(character.to_string().repeat(64), "synthetic hash")
        .expect("synthetic hash is valid")
}

// Supplies complete synthetic identities without claiming measured evidence.
fn identities() -> evidence::ReportIdentities {
    evidence::ReportIdentities::try_new(evidence::ReportIdentityValues {
        input_manifest_sha256: hash('a'),
        profile_sha256: hash('b'),
        source_snapshot_sha256: hash('c'),
        tool_sha256: hash('e'),
        model_sha256: evidence::Availability::unavailable(),
        acceptance_contract_sha256: evidence::Availability::unavailable(),
        approval_sha256: evidence::Availability::unavailable(),
        measured_source_revision: evidence::MeasuredSourceRevision::try_new("f".repeat(40))
            .expect("synthetic source revision is valid"),
    })
    .expect("complete typed identity set is valid")
}

// Selects primary level-zero cases from the real canonical inventory.
fn canonical_case_ids(inventory: &types::InvocationInventory) -> Vec<types::CaseId> {
    let mut ids = Vec::new();
    for key in inventory.keys() {
        let primary = match inventory.phase() {
            types::InvocationPhase::Readiness | types::InvocationPhase::Calibration => {
                types::CaseKind::Calibration
            }
            types::InvocationPhase::Acceptance => types::CaseKind::HeldOut,
        };
        if key.kind() != primary || key.level() != 0 {
            continue;
        }
        let id =
            types::CaseId::try_new(key.event(), key.kind(), key.slew_index(), key.load_index())
                .expect("canonical case ID is valid");
        ids.push(id);
    }
    ids
}

// Groups synthetic case failures into stable typed diagnostics.
fn diagnostics(cases: &[evidence::CaseResult]) -> Vec<evidence::DiagnosticGroup> {
    let mut groups = BTreeMap::<evidence::FailureCode, BTreeSet<types::CaseId>>::new();
    for case in cases {
        groups
            .entry(case.failure_code())
            .or_default()
            .insert(case.case_id().clone());
    }
    groups
        .into_iter()
        .map(|(code, ids)| {
            evidence::DiagnosticGroup::try_new(code, ids.into_iter().collect())
                .expect("typed stable diagnostic group is valid")
        })
        .collect()
}

// Exercises the sibling API and verifies private diagnostics stay out of portable reports.
#[test]
fn sibling_code_constructs_only_validated_reports_and_keeps_diagnostics_private() {
    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
    let root = std::env::current_dir()
        .expect("read the descriptor-safe test working directory")
        .join(format!(
            "powerscope-cell-current-shared-report-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::SeqCst),
        ));
    fs::create_dir(&root).expect("create a disposable evidence root");

    assert!(evidence::EvidenceHash::try_new("not-a-hash".to_owned(), "bad hash").is_err());
    assert!(evidence::ArtifactPath::try_new("../escape.json".to_owned()).is_err());
    assert!(evidence::CaseResult::try_new(
        canonical_case_ids(
            &events::invocation_inventory(types::InvocationPhase::Readiness).unwrap()
        )[0]
        .clone(),
        false,
        evidence::CaseOutcome::Pass,
        evidence::FailureCode::None,
        evidence::CaseMetrics::unavailable(),
        evidence::CaseMetricChecks::unavailable(),
        evidence::TimingClassification::Unavailable,
        evidence::Availability::unavailable(),
        evidence::Availability::unavailable(),
    )
    .is_err());

    let inventory = events::invocation_inventory(types::InvocationPhase::Readiness)
        .expect("readiness inventory is available");
    let ids = canonical_case_ids(&inventory);
    let artifact_evidence =
        vec![evidence::InvocationArtifactEvidence::unrun(); inventory.keys().len()];
    let cases = ids
        .iter()
        .cloned()
        .map(|id| {
            evidence::CaseResult::try_new(
                id,
                false,
                evidence::CaseOutcome::Invalid,
                evidence::FailureCode::RuntimeProofMissing,
                evidence::CaseMetrics::unavailable(),
                evidence::CaseMetricChecks::unavailable(),
                evidence::TimingClassification::Unavailable,
                evidence::Availability::unavailable(),
                evidence::Availability::unavailable(),
            )
            .expect("typed invalid synthetic case is valid")
        })
        .collect::<Vec<_>>();
    let report = evidence::RunReport::try_new(
        evidence::REPORT_FORMAT_VERSION,
        evidence::ReportPhase::Readiness,
        evidence::ReportOutcome::Blocked,
        0,
        identities(),
        evidence::Availability::value(
            evidence::ReadinessEvidence::try_new(
                evidence::EvidenceHash::try_new(
                    evidence::TASK5_SOURCE_AUDIT_SHA256.to_owned(),
                    "Task 5 source audit sha256",
                )
                .expect("pinned Task 5 source audit hash is valid"),
                vec![evidence::ReadinessBlockerCode::SourceRecipeUnapproved],
            )
            .expect("typed source-audit blocker is valid"),
        ),
        &inventory,
        artifact_evidence,
        cases.clone(),
        diagnostics(&cases),
        evidence::R2ClaimLimits::unavailable(),
        vec!["private diagnostic text".to_owned()],
    )
    .expect("the validated shared report is constructible by a sibling");
    assert_eq!(report.format_version(), evidence::REPORT_FORMAT_VERSION);
    assert_eq!(report.phase(), evidence::ReportPhase::Readiness);
    assert_eq!(report.outcome(), evidence::ReportOutcome::Blocked);
    assert_eq!(ids.len(), 84, "readiness has 84 primary experiment rows");
    assert_eq!(
        inventory.keys().len(),
        756,
        "readiness binds every event/control/level invocation artifact"
    );
    assert_eq!(report.cases().len(), ids.len());
    assert_eq!(report.expected_cases().len(), ids.len());
    assert_eq!(
        report.expected_invocation_artifacts().len(),
        inventory.keys().len()
    );

    let attempt = evidence::new_attempt(&root, "run").expect("create an owned attempt");
    attempt
        .publish_summary(&report)
        .expect("publish the validated report");
    let summary = fs::read(root.join("run/summary.json")).expect("read the summary");
    let summary_json: serde_json::Value =
        serde_json::from_slice(&summary).expect("published summary is complete JSON");
    assert_eq!(
        summary_json["expected_cases"].as_array().map(Vec::len),
        Some(84),
        "portable summary records only primary experiment cases"
    );
    assert_eq!(
        summary_json["expected_invocation_artifacts"]
            .as_array()
            .map(Vec::len),
        Some(756),
        "portable summary records every canonical invocation artifact"
    );
    assert!(
        !summary
            .windows(b"private diagnostic text".len())
            .any(|bytes| bytes == b"private diagnostic text"),
        "raw diagnostics must never enter portable JSON"
    );

    fs::remove_dir_all(root).expect("remove the owned disposable evidence root");
}
