//! Fixed calibration-only preparation screens; neither constructs a candidate model.
use super::*;
use crate::cell_current::{check_controls, metrics, Curve, Window};
use serde_json::{json, Value};

pub(super) const EVENTS: [u16; 6] = [17, 25, 33, 35, 45, 57];
const LOADS: [u8; 4] = [2, 3, 4, 6];
pub(super) const NAND_BASELINE_INVENTORY_SHA256: &str =
    "ed241b80f19c2bb301641d0aa878731ec419a5e0b1dcfb3b21d994d44fcbaec5";
const NAND_BASELINE_PROBE_MATRIX_SHA256: &str =
    "3db69168340656a77f6e21a963e4431c9b4485d4866a9b62a3f5525a2534d986";
const NAND_BASELINE_PROBE_CONTRACT_SHA256: &str =
    "2dddbad61781b69cefd088aa8e5ff2103e347bec4fbcbb153c97e62ddb4c1f4a";
/// The calibration-only uneven-grid design pilot (`docs/development/uneven-grid-design.md`).
/// Labels `-r2-1` (contract `245ec633`) and `-r2-2` (`437063cf`) are
/// consumed. This rerun allows 600 s per child and records timeouts, ngspice
/// convergence aborts and numerical failures instead of stopping.
pub(super) const PILOT_LABEL: &str = "uneven-grid-pilot-20261023-r2-3";
pub(super) const PILOT_CONTRACT_SHA256: &str =
    "bc2c811137773112cff54aedabd133d316714ffe6a3ba254697b422a6d9e3f52";
pub(super) const PILOT_MATRIX_SHA256: &str =
    "1c5798384bc7752cbf1147c56bbe35d27ccc8272449aaadf9820ffaefc3c521c";
/// Distinct pilot decks; the rest are identical static controls reused
/// within the attempt.
pub(super) const PILOT_DISTINCT_DECKS: usize = 795;
const PILOT_REQUESTS: usize = 1305;
/// The calibration-only settling probe (`docs/development/settling-probe.md`).
pub(super) const SETTLING_PROBE_LABEL: &str = "settling-probe-20261024-r2-1";
pub(super) const SETTLING_PROBE_CONTRACT_SHA256: &str =
    "826326b989575a89019ae739c198c5366353a7714d84ec616d561360d2d2a2c8";
pub(super) const SETTLING_PROBE_MATRIX_SHA256: &str =
    "64bf4ce29d61ce992dceb4233e90075e2adab1e645fe42cddc08ed76506af61a";
pub(super) const SETTLING_PROBE_DISTINCT_DECKS: usize = 288;
const SETTLING_PROBE_REQUESTS: usize = 648;

/// Closed scopes keep inventory, admission and resources inseparable.
#[derive(Clone, Copy)]
pub(super) enum PreparationScope {
    Diagnostic,
    Qualification,
    SourcePointQualification,
    PrecisionProbe,
    NandBaselineProbe,
    BoundedRecovery,
    FiveCaseProbe,
    Full51Precision,
    ClockTruncation,
    ClockBalance,
    ClockQuarterGrid,
    Pilot,
    SettlingProbe,
}
impl PreparationScope {
    fn conditions_per_batch(self) -> usize {
        // The queue prepays source staging. Four conditions per batch keep
        // each scope within its fixed total cap (at most 36 calls per batch).
        if matches!(
            self,
            Self::Full51Precision
                | Self::ClockTruncation
                | Self::ClockBalance
                | Self::ClockQuarterGrid
        ) {
            4
        } else {
            8
        }
    }

    fn count(self) -> usize {
        match self {
            Self::Diagnostic => 24,
            Self::Qualification => 686,
            Self::SourcePointQualification => 690,
            Self::PrecisionProbe | Self::NandBaselineProbe => 1,
            Self::BoundedRecovery => 4,
            Self::FiveCaseProbe => 5,
            Self::Pilot => 145,
            Self::SettlingProbe => 72,
            Self::Full51Precision => 5,
            Self::ClockTruncation => 6,
            Self::ClockBalance => 7,
            Self::ClockQuarterGrid => 101,
        }
    }
    fn outcome(self, complete: bool) -> &'static str {
        match (self, complete) {
            (Self::Diagnostic, true) => "DIAGNOSTIC_COMPLETE",
            (Self::Diagnostic, false) => "DIAGNOSTIC_BLOCKED",
            (Self::Qualification | Self::SourcePointQualification, true) => {
                "QUALIFICATION_COMPLETE"
            }
            (Self::Qualification | Self::SourcePointQualification, false) => {
                "QUALIFICATION_BLOCKED"
            }
            (Self::PrecisionProbe, true) => "PRECISION_PROBE_COMPLETE",
            (Self::PrecisionProbe, false) => "PRECISION_PROBE_BLOCKED",
            (Self::NandBaselineProbe, true) => "NAND_BASELINE_PROBE_COMPLETE",
            (Self::NandBaselineProbe, false) => "NAND_BASELINE_PROBE_BLOCKED",
            (Self::BoundedRecovery, true) => "RECOVERY_DIAGNOSTIC_COMPLETE",
            (Self::BoundedRecovery, false) => "RECOVERY_DIAGNOSTIC_BLOCKED",
            (Self::FiveCaseProbe, true) => "FIVE_CASE_PROBE_COMPLETE",
            (Self::FiveCaseProbe, false) => "FIVE_CASE_PROBE_BLOCKED",
            (Self::Pilot, true) => "PILOT_COMPLETE",
            (Self::Pilot, false) => "PILOT_BLOCKED",
            (Self::SettlingProbe, true) => "PROBE_COMPLETE",
            (Self::SettlingProbe, false) => "PROBE_BLOCKED",
            (
                Self::Full51Precision
                | Self::ClockTruncation
                | Self::ClockBalance
                | Self::ClockQuarterGrid,
                true,
            ) => "FULL51_PRECISION_COMPLETE",
            (
                Self::Full51Precision
                | Self::ClockTruncation
                | Self::ClockBalance
                | Self::ClockQuarterGrid,
                false,
            ) => "FULL51_PRECISION_BLOCKED",
        }
    }
    fn terminal_path(self) -> &'static str {
        match self {
            Self::Diagnostic => "diagnostic-result.json",
            Self::Qualification | Self::SourcePointQualification => "qualification-result.json",
            Self::PrecisionProbe => "precision-probe-result.json",
            Self::NandBaselineProbe => "nand-baseline-probe-result.json",
            Self::BoundedRecovery => "recovery-diagnostic-result.json",
            Self::FiveCaseProbe => "five-case-probe-result.json",
            Self::Pilot => "pilot-result.json",
            Self::SettlingProbe => "settling-probe-result.json",
            Self::Full51Precision
            | Self::ClockTruncation
            | Self::ClockBalance
            | Self::ClockQuarterGrid => "full51-precision-result.json",
        }
    }
    fn limits(
        self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> crate::cell_current::types::RunLimits {
        match self {
            Self::Diagnostic => inputs
                .phase_limits()
                .calibration()
                .for_preparation_diagnostic(),
            Self::Qualification => inputs
                .phase_limits()
                .calibration()
                .for_preparation_qualification(),
            Self::SourcePointQualification => {
                if profile.source_point_calibration_arm()
                    == Some(crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs)
                {
                    inputs
                        .phase_limits()
                        .calibration()
                        .for_source_point_quarter_qualification()
                } else {
                    inputs
                        .phase_limits()
                        .calibration()
                        .for_source_point_qualification()
                }
            }
            Self::BoundedRecovery => inputs.phase_limits().calibration().for_bounded_recovery(),
            Self::FiveCaseProbe => inputs.phase_limits().calibration().for_five_case_probe(),
            Self::Pilot => inputs.phase_limits().calibration().for_pilot(),
            Self::SettlingProbe => inputs.phase_limits().calibration().for_settling_probe(),
            Self::Full51Precision => inputs.phase_limits().calibration().for_full51_precision(),
            Self::ClockTruncation => inputs.phase_limits().calibration().for_clock_truncation(),
            Self::ClockBalance => inputs.phase_limits().calibration().for_clock_balance(),
            Self::ClockQuarterGrid => inputs.phase_limits().calibration().for_clock_quarter_grid(),
            Self::PrecisionProbe | Self::NandBaselineProbe => inputs
                .phase_limits()
                .calibration()
                .for_preparation_precision_probe(),
        }
    }
    fn cases(
        self,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        kind: CaseKind,
    ) -> Result<Vec<Case>> {
        match self {
            Self::Diagnostic => selected_cases(inputs, kind),
            Self::Qualification => qualification_cases(inputs, kind),
            Self::SourcePointQualification => {
                source_point_qualification_cases(inputs, profile, kind)
            }
            Self::PrecisionProbe => precision_probe_cases(inputs, kind),
            Self::NandBaselineProbe => nand_baseline_probe_cases(inputs, kind),
            Self::BoundedRecovery => bounded_recovery_cases(inputs, kind),
            Self::FiveCaseProbe => five_case_probe_cases(inputs, kind),
            Self::Pilot => pilot_cases(inputs, kind),
            Self::SettlingProbe => settling_probe_cases(inputs, kind),
            Self::Full51Precision => crate::cell_current::full51_precision::cases(inputs, kind),
            Self::ClockTruncation => crate::cell_current::full51_precision::cases_for_arm(
                inputs,
                kind,
                crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter,
            ),
            Self::ClockQuarterGrid => crate::cell_current::full51_precision::cases_for_arm(
                inputs,
                kind,
                profile
                    .full51_precision_arm()
                    .filter(|arm| arm.is_clock_grid())
                    .ok_or_else(|| Error::case("clock-grid scope requires its exact profile"))?,
            ),
            Self::ClockBalance => crate::cell_current::full51_precision::cases_for_arm(
                inputs,
                kind,
                crate::cell_current::full51_precision::Arm::ClockTruncationFiveEighth,
            ),
        }
    }
}

pub(super) fn bounded_recovery_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    use crate::cell_current::recovery::COORDINATES;
    if !matches!(
        kind,
        CaseKind::Calibration
            | CaseKind::CalibrationInitialControl
            | CaseKind::CalibrationFinalControl
    ) {
        return Err(Error::case("bounded recovery forbids held-out conditions"));
    }
    let cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            COORDINATES.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ))
        })
        .collect();
    let actual: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    if actual != COORDINATES {
        return Err(Error::case(
            "bounded recovery requires the exact four ordered conditions",
        ));
    }
    Ok(cases)
}

pub(super) fn five_case_probe_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    use crate::cell_current::recovery::FIVE_CASE_COORDINATES;
    if !matches!(
        kind,
        CaseKind::Calibration
            | CaseKind::CalibrationInitialControl
            | CaseKind::CalibrationFinalControl
    ) {
        return Err(Error::case("five-case probe forbids held-out conditions"));
    }
    let cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            FIVE_CASE_COORDINATES.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ))
        })
        .collect();
    let actual: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    if actual != FIVE_CASE_COORDINATES {
        return Err(Error::case(
            "five-case probe requires the exact five ordered conditions",
        ));
    }
    Ok(cases)
}

/// Hash-bound approved requests checked before consuming a label or native resources.
pub(super) fn verify_bounded_recovery_decks(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    let arm = profile
        .recovery_arm()
        .ok_or_else(|| Error::case("missing bounded recovery arm"))?;
    let (contract, matrix): (&[u8], &[u8]) = if arm.source_point() {
        (
            include_bytes!(
                "../../../../fixtures/cell-current/source-point-recovery-proposed-contract.json"
            ),
            include_bytes!(
                "../../../../fixtures/cell-current/source-point-recovery-deck-matrix.json"
            ),
        )
    } else {
        (
            include_bytes!(
                "../../../../fixtures/cell-current/bounded-recovery-approved-proposal.json"
            ),
            include_bytes!("../../../../fixtures/cell-current/bounded-recovery-deck-matrix.json"),
        )
    };
    if format!("{:x}", DigestSha256::digest(contract)) != arm.contract_sha256()
        || format!("{:x}", DigestSha256::digest(matrix)) != arm.matrix_sha256()
    {
        return Err(Error::case(
            "bounded recovery approved contract/matrix identity differs",
        ));
    }
    let rows: Vec<Value> = serde_json::from_slice(matrix)
        .map_err(|_| Error::case("invalid bounded recovery matrix"))?;
    let selected: Vec<_> = rows.iter().filter(|row| row["arm"] == arm.name()).collect();
    let rows: Vec<&Value> = if arm.source_point() {
        if selected.len() != 1 {
            return Err(Error::case("invalid source-point recovery arm count"));
        }
        selected[0]["requests"]
            .as_array()
            .ok_or_else(|| Error::case("invalid source-point recovery requests"))?
            .iter()
            .collect()
    } else {
        selected
    };
    if rows.len() != 36 {
        return Err(Error::case("invalid bounded recovery request count"));
    }
    let roles = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ];
    let cases = roles
        .map(|kind| bounded_recovery_cases(inputs, kind))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let mut distinct = std::collections::BTreeSet::new();
    let mut ordinal = 0;
    for index in 0..4 {
        for (role, role_cases) in cases.iter().enumerate() {
            let case = &role_cases[index];
            for level in 0..3 {
                let deck = render_checked_deck(inputs, profile, case, level)?;
                let hash = format!("{:x}", DigestSha256::digest(deck.bytes()));
                let row = rows[ordinal];
                if row["ordinal"] != ordinal
                    || row["event"] != case.id().event().get()
                    || row["slew"] != case.id().slew_index()
                    || row["load"] != case.id().load_index()
                    || row["kind"]
                        != [
                            "calibration",
                            "calibration_initial_control",
                            "calibration_final_control",
                        ][role]
                    || row["level"] != level
                    || row["deck_sha256"] != hash
                {
                    return Err(Error::case(
                        "bounded recovery deck differs from approved frozen request",
                    ));
                }
                distinct.insert(hash);
                ordinal += 1;
            }
        }
    }
    if distinct.len() != 30 {
        return Err(Error::case("bounded recovery distinct-deck count differs"));
    }
    Ok(())
}

/// The scope runner asks for the three calibration roles; a pilot design
/// answers with the matching pilot kinds.
fn pilot_kind(kind: CaseKind) -> Result<CaseKind> {
    match kind {
        CaseKind::Calibration => Ok(CaseKind::Pilot),
        CaseKind::CalibrationInitialControl => Ok(CaseKind::PilotInitialControl),
        CaseKind::CalibrationFinalControl => Ok(CaseKind::PilotFinalControl),
        _ => Err(Error::case(
            "a pilot design has only calibration-role conditions",
        )),
    }
}

/// The uneven-grid pilot's fixed list.
pub(super) fn pilot_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    events::uneven_grid_pilot_cases(inputs, pilot_kind(kind)?)
}

/// The settling probe's fixed list.
pub(super) fn settling_probe_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    events::settling_probe_cases(inputs, pilot_kind(kind)?)
}

/// Every pilot request in run order: per condition, switching then both
/// controls, each at three levels.
pub(super) fn pilot_deck_rows(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<Vec<Value>> {
    design_deck_rows(inputs, profile, pilot_cases)
}

/// Every settling-probe request in run order, as for the pilot.
pub(super) fn settling_probe_deck_rows(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<Vec<Value>> {
    design_deck_rows(inputs, profile, settling_probe_cases)
}

type DesignCases = fn(&InputManifest, CaseKind) -> Result<Vec<Case>>;

fn design_deck_rows(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    cases: DesignCases,
) -> Result<Vec<Value>> {
    if !profile.pilot_reference() {
        return Err(Error::case("pilot decks require the pilot profile"));
    }
    let roles = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]
    .map(|kind| cases(inputs, kind))
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let mut rows = Vec::new();
    for index in 0..roles[0].len() {
        for role_cases in &roles {
            let case = &role_cases[index];
            for level in 0..3 {
                let deck = render_checked_deck(inputs, profile, case, level)?;
                rows.push(json!({
                    "ordinal": rows.len(),
                    "event": case.id().event().get(),
                    "slew": case.id().slew_index(),
                    "load": case.id().load_index(),
                    "kind": case.id().kind(),
                    "slew_s": case.slew_s(),
                    "load_f": case.load_f(),
                    "level": level,
                    "deck_sha256": format!("{:x}", DigestSha256::digest(deck.bytes())),
                    "byte_len": deck.bytes().len(),
                }));
            }
        }
    }
    Ok(rows)
}

/// Hash-bound pilot requests checked before consuming the label.
pub(super) fn verify_pilot_decks(inputs: &InputManifest, profile: &ReferenceProfile) -> Result<()> {
    verify_design_decks(
        inputs,
        profile,
        PinnedDesign {
            contract: include_bytes!(
                "../../../../fixtures/cell-current/uneven-grid-pilot-contract-r2-3.json"
            ),
            contract_sha256: PILOT_CONTRACT_SHA256,
            matrix: include_bytes!(
                "../../../../fixtures/cell-current/uneven-grid-pilot-deck-matrix.json"
            ),
            matrix_sha256: PILOT_MATRIX_SHA256,
            requests: PILOT_REQUESTS,
            distinct: PILOT_DISTINCT_DECKS,
            rows: pilot_deck_rows,
        },
    )
}

/// Hash-bound settling-probe requests checked before consuming the label.
pub(super) fn verify_settling_probe_decks(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    verify_design_decks(
        inputs,
        profile,
        PinnedDesign {
            contract: include_bytes!(
                "../../../../fixtures/cell-current/settling-probe-contract.json"
            ),
            contract_sha256: SETTLING_PROBE_CONTRACT_SHA256,
            matrix: include_bytes!(
                "../../../../fixtures/cell-current/settling-probe-deck-matrix.json"
            ),
            matrix_sha256: SETTLING_PROBE_MATRIX_SHA256,
            requests: SETTLING_PROBE_REQUESTS,
            distinct: SETTLING_PROBE_DISTINCT_DECKS,
            rows: settling_probe_deck_rows,
        },
    )
}

struct PinnedDesign {
    contract: &'static [u8],
    contract_sha256: &'static str,
    matrix: &'static [u8],
    matrix_sha256: &'static str,
    requests: usize,
    distinct: usize,
    rows: fn(&InputManifest, &ReferenceProfile) -> Result<Vec<Value>>,
}

fn verify_design_decks(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    design: PinnedDesign,
) -> Result<()> {
    if format!("{:x}", DigestSha256::digest(design.contract)) != design.contract_sha256
        || format!("{:x}", DigestSha256::digest(design.matrix)) != design.matrix_sha256
    {
        return Err(Error::case(
            "pilot contract or deck matrix identity differs",
        ));
    }
    let actual = (design.rows)(inputs, profile)?;
    // Compare serialized bytes: parsing decimals back is not bit-exact.
    let mut rendered = serde_json::to_vec_pretty(&actual)
        .map_err(|_| Error::case("pilot deck matrix serialization failed"))?;
    rendered.push(b'\n');
    let distinct = actual
        .iter()
        .map(|row| row["deck_sha256"].as_str().unwrap_or_default())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    if actual.len() != design.requests
        || rendered.as_slice() != design.matrix
        || distinct != design.distinct
    {
        return Err(Error::case("pilot decks differ from the approved matrix"));
    }
    Ok(())
}

/// Verify the closed five-case matrix before creating an attempt or starting a child.
pub(super) fn verify_five_case_probe_decks(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    use crate::cell_current::recovery::{FIVE_CASE_CONTRACT_SHA256, FIVE_CASE_MATRIX_SHA256};
    let contract =
        include_bytes!("../../../../fixtures/cell-current/five-case-probe-approved-contract.json");
    let matrix =
        include_bytes!("../../../../fixtures/cell-current/five-case-probe-deck-matrix.json");
    if !profile.five_case_probe()
        || format!("{:x}", DigestSha256::digest(contract)) != FIVE_CASE_CONTRACT_SHA256
        || format!("{:x}", DigestSha256::digest(matrix)) != FIVE_CASE_MATRIX_SHA256
    {
        return Err(Error::case(
            "five-case probe contract/profile/matrix identity differs",
        ));
    }
    let rows: Vec<Value> = serde_json::from_slice(matrix)
        .map_err(|_| Error::case("invalid five-case probe matrix"))?;
    if rows.len() != 45 {
        return Err(Error::case("invalid five-case probe request count"));
    }
    let cases = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]
    .map(|kind| five_case_probe_cases(inputs, kind))
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let mut distinct = std::collections::BTreeSet::new();
    let mut ordinal = 0;
    for index in 0..5 {
        for (role, role_cases) in cases.iter().enumerate() {
            let case = &role_cases[index];
            for level in 0..3 {
                let deck = render_checked_deck(inputs, profile, case, level)?;
                let hash = format!("{:x}", DigestSha256::digest(deck.bytes()));
                let row = &rows[ordinal];
                if row["ordinal"] != ordinal
                    || row["event"] != case.id().event().get()
                    || row["slew"] != case.id().slew_index()
                    || row["load"] != case.id().load_index()
                    || row["kind"]
                        != [
                            "calibration",
                            "calibration_initial_control",
                            "calibration_final_control",
                        ][role]
                    || row["level"] != level
                    || row["deck_sha256"] != hash
                    || row["byte_len"] != deck.bytes().len()
                {
                    return Err(Error::case(
                        "five-case probe deck differs from approved request",
                    ));
                }
                distinct.insert(hash);
                ordinal += 1;
            }
        }
    }
    if distinct.len() != 39 {
        return Err(Error::case("five-case probe distinct-deck count differs"));
    }
    Ok(())
}

pub(super) fn precision_probe_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    let cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            case.id().event().get() == 47
                && case.id().slew_index() == 0
                && case.id().load_index() == 3
        })
        .collect();
    if cases.len() != 1 {
        return Err(Error::case(
            "precision probe requires its fixed fine-grid case",
        ));
    }
    Ok(cases)
}

/// The failed full52 NAND condition is fixed before any new native work.
pub(super) fn nand_baseline_probe_cases(
    inputs: &InputManifest,
    kind: CaseKind,
) -> Result<Vec<Case>> {
    if !matches!(
        kind,
        CaseKind::Calibration
            | CaseKind::CalibrationInitialControl
            | CaseKind::CalibrationFinalControl
    ) {
        return Err(Error::case(
            "NAND baseline probe forbids held-out conditions",
        ));
    }
    let cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ) == (2, 2, 4)
        })
        .collect();
    if cases.len() != 1 {
        return Err(Error::case(
            "NAND baseline probe requires its fixed condition",
        ));
    }
    Ok(cases)
}

pub(super) fn verify_nand_baseline_probe_decks(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    let matrix =
        include_bytes!("../../../../fixtures/cell-current/nand-baseline-probe-deck-matrix.json");
    let contract =
        include_bytes!("../../../../fixtures/cell-current/nand-baseline-probe-contract.json");
    if !profile.nand_baseline_calibration()
        || format!("{:x}", DigestSha256::digest(matrix)) != NAND_BASELINE_PROBE_MATRIX_SHA256
        || format!("{:x}", DigestSha256::digest(contract)) != NAND_BASELINE_PROBE_CONTRACT_SHA256
    {
        return Err(Error::case(
            "NAND baseline probe requires its frozen profile, contract and decks",
        ));
    }
    let rows: Vec<Value> = serde_json::from_slice(matrix)
        .map_err(|_| Error::case("invalid NAND baseline probe matrix"))?;
    if rows.len() != 9 {
        return Err(Error::case("NAND baseline probe requires nine requests"));
    }
    for (role, kind) in [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ]
    .into_iter()
    .enumerate()
    {
        let cases = nand_baseline_probe_cases(inputs, kind)?;
        for level in 0..3 {
            let ordinal = role * 3 + level;
            let deck =
                crate::cell_current::deck::render_checked_deck(inputs, profile, &cases[0], level)?;
            let row = &rows[ordinal];
            if row["name"] != format!("native/call-{ordinal:04}")
                || row["event"] != 2
                || row["slew"] != 2
                || row["load"] != 4
                || row["kind"]
                    != [
                        "calibration",
                        "calibration_initial_control",
                        "calibration_final_control",
                    ][role]
                || row["level"] != level
                || row["deck_sha256"] != format!("{:x}", DigestSha256::digest(deck.bytes()))
            {
                return Err(Error::case(
                    "NAND baseline probe deck differs from its frozen request",
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn qualification_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    let bytes = include_bytes!(
        "../../../../fixtures/cell-current/long-preparation-qualification-conditions.json"
    );
    if format!("{:x}", DigestSha256::digest(bytes))
        != "32cc1aee39f67a79ab9b9cfeaca8f9bf2725fb9915aa9b87eac5eeb705f089e1"
    {
        return Err(Error::case("qualification inventory identity differs"));
    }
    let frozen: Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::case("invalid qualification inventory"))?;
    let selected: Vec<(u16, u8, u8)> = serde_json::from_value(frozen["conditions"].clone())
        .map_err(|_| Error::case("invalid qualification coordinates"))?;
    let cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            selected
                .binary_search(&(
                    case.id().event().get(),
                    case.id().slew_index(),
                    case.id().load_index(),
                ))
                .is_ok()
        })
        .collect();
    let actual: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    if selected.len() != 686 || actual != selected {
        return Err(Error::case(
            "qualification requires its exact ordered 686-case fine grid",
        ));
    }
    Ok(cases)
}

pub(super) const SOURCE_POINT_INVENTORY_SHA256: &str =
    "2cb2062f57238f3d5b0ea7509705fd6eddd13b463e6e83c1342614fe7e051ff0";

pub(super) const SOURCE_POINT_QUARTER_INVENTORY_SHA256: &str =
    "651dfb03724958a3e948afa586ed679b4c4f2205e0ee9fe72260937c0883608c";

pub(super) const CELL_TRUNCATION_INVENTORY_SHA256: &str =
    "bf94cdae1fb291964b68518598d83bf9039d203c77f078950270c3a8226433bc";

pub(super) const CLOCK_TRUNCATION_INVENTORY_SHA256: &str =
    "ce147f68e1d7f085da2a29d0c3a2ef3f44238e48bf04fce0b4355473254ae972";

pub(super) const CLOCK_BALANCE_INVENTORY_SHA256: &str =
    "65580ad9baebcecc18a0c163cf914c95821ad49b963ea0587e5a0cff9fc7f580";

pub(super) const CLOCK_SELECTIVE_MIDPOINT_INVENTORY_SHA256: &str =
    "9564927589cfc3428bd2fc8e4abdf2e5e86a24e0062ea08c3c4fc4272ea3cd7e";

/// Preserve the original qualification and add every calibration49 failure coordinate.
pub(super) fn source_point_qualification_cases(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    kind: CaseKind,
) -> Result<Vec<Case>> {
    let (bytes, inventory_hash): (&[u8], &str) = if profile.nand_baseline_calibration() {
        (
            include_bytes!(
                "../../../../fixtures/cell-current/nand-baseline-qualification-conditions.json"
            ),
            NAND_BASELINE_INVENTORY_SHA256,
        )
    } else if profile.clock_selective_midpoint_calibration() {
        (
            include_bytes!("../../../../fixtures/cell-current/clock-selective-midpoint-qualification-conditions.json"),
            CLOCK_SELECTIVE_MIDPOINT_INVENTORY_SHA256,
        )
    } else if profile.clock_balance_calibration() {
        (
            include_bytes!(
                "../../../../fixtures/cell-current/clock-balance-qualification-conditions.json"
            ),
            CLOCK_BALANCE_INVENTORY_SHA256,
        )
    } else if profile.clock_truncation_calibration() {
        (
            include_bytes!(
                "../../../../fixtures/cell-current/clock-truncation-qualification-conditions.json"
            ),
            CLOCK_TRUNCATION_INVENTORY_SHA256,
        )
    } else if profile.cell_truncation_calibration() {
        (
            include_bytes!(
                "../../../../fixtures/cell-current/cell-truncation-qualification-conditions.json"
            ),
            CELL_TRUNCATION_INVENTORY_SHA256,
        )
    } else {
        match profile.source_point_calibration_arm() {
        Some(crate::cell_current::recovery::RecoveryArm::MuxChargeHalfClock62p5fs) => (
            include_bytes!("../../../../fixtures/cell-current/source-point-qualification-conditions.json"), SOURCE_POINT_INVENTORY_SHA256),
        Some(crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs) => (
            include_bytes!("../../../../fixtures/cell-current/source-point-quarter-qualification-conditions.json"), SOURCE_POINT_QUARTER_INVENTORY_SHA256),
        _ => return Err(Error::case("source-point qualification requires its exact promoted profile")),
    }
    };
    if format!("{:x}", DigestSha256::digest(bytes)) != inventory_hash {
        return Err(Error::case(
            "source-point qualification inventory identity differs",
        ));
    }
    let frozen: Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::case("invalid source-point qualification inventory"))?;
    let mut cases = qualification_cases(inputs, kind)?;
    cases.extend(bounded_recovery_cases(inputs, kind)?);
    cases.sort_by_key(|case| {
        (
            case.id().event().get(),
            case.id().slew_index(),
            case.id().load_index(),
        )
    });
    let actual: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    if cases.len() != 690
        || serde_json::to_value(actual).map_err(|_| Error::case("invalid coordinates"))?
            != frozen["conditions"]
        || frozen["profile_sha256"] != profile.profile_sha256().as_str()
        || frozen["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
    {
        return Err(Error::case(
            "source-point qualification requires its exact ordered 690-case union",
        ));
    }
    Ok(cases)
}

#[derive(Debug)]
pub struct PreparationDiagnosticPublication {
    complete: bool,
    finished_with_failures: bool,
    attempt_label: String,
    failure_detail: Option<String>,
}
impl PreparationDiagnosticPublication {
    pub fn is_complete(&self) -> bool {
        self.complete
    }
    /// Pilot only: every request ran or was recorded, no deck was launched
    /// twice, and at least one condition failed. Never a complete result.
    pub fn is_finished_with_failures(&self) -> bool {
        self.finished_with_failures
    }
    pub fn attempt_label(&self) -> &str {
        &self.attempt_label
    }
    /// Private local detail; do not copy source paths into portable evidence.
    pub fn failure_detail(&self) -> Option<&str> {
        self.failure_detail.as_deref()
    }
}

pub(super) fn selected_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    let cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            EVENTS.contains(&case.id().event().get())
                && case.id().slew_index() == 0
                && LOADS.contains(&case.id().load_index())
        })
        .collect();
    if cases.len() != 24 {
        return Err(Error::case(
            "diagnostic requires its fixed 24-case fine grid",
        ));
    }
    Ok(cases)
}

fn window_points(curve: &Curve, window: Window) -> Result<Vec<(f64, f64)>> {
    let mut points = vec![(window.start_s(), curve.value_at(window.start_s())?)];
    points.extend(
        curve
            .points()
            .iter()
            .filter(|p| p.t_s() > window.start_s() && p.t_s() < window.end_s())
            .map(|p| (p.t_s(), p.value())),
    );
    points.push((window.end_s(), curve.value_at(window.end_s())?));
    Ok(points)
}

fn spread_drift(curve: &Curve, window: Window) -> Result<(f64, f64)> {
    let points = window_points(curve, window)?;
    let min = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    Ok((max - min, (points.last().unwrap().1 - points[0].1).abs()))
}

// Exact absolute area of a linear signal, including sign crossings.
fn absolute_area(curve: &Curve, window: Window, baseline: f64) -> Result<f64> {
    Ok(window_points(curve, window)?
        .windows(2)
        .map(|pair| {
            let a = pair[0].1 - baseline;
            let b = pair[1].1 - baseline;
            let dt = pair[1].0 - pair[0].0;
            if a * b < 0.0 {
                dt * (a * a + b * b) / (2.0 * (a.abs() + b.abs()))
            } else {
                dt * (a.abs() + b.abs()) / 2.0
            }
        })
        .sum())
}

fn difference_area(a: &Curve, b: &Curve, window: Window) -> Result<f64> {
    let mut times: Vec<f64> = window_points(a, window)?
        .into_iter()
        .map(|p| p.0)
        .chain(window_points(b, window)?.into_iter().map(|p| p.0))
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let points = times
        .into_iter()
        .map(|t| crate::cell_current::Point::try_new(t, a.value_at(t)? - b.value_at(t)?))
        .collect::<Result<Vec<_>>>()?;
    absolute_area(&Curve::try_new(points)?, window, 0.0)
}

fn explain(
    trace: &Trace,
    case: &Case,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<Value> {
    let early = Window::try_new(-8e-9, -7e-9)?;
    let (current_spread, current_drift) = spread_drift(trace.supply_current_a(), early)?;
    let (voltage_spread, voltage_drift) = spread_drift(trace.output_voltage_v(), early)?;
    let limits = profile.settling_limits();
    let event = &inputs.events()[case.id().event().get() as usize];
    let metadata = inputs
        .cells()
        .iter()
        .find(|m| m.cell() == event.cell())
        .unwrap();
    let thresholds = match event.edge() {
        crate::cell_current::Edge::Rise => metadata.rise_slew_thresholds(),
        crate::cell_current::Edge::Fall => metadata.fall_slew_thresholds(),
    };
    let ramp_start =
        -case.slew_s() / (thresholds.high_fraction() - thresholds.low_fraction()) / 2.0;
    let grid = profile.event_grid(case.id().event())?;
    let pre = Window::try_new(grid.analysis_window().start_s(), ramp_start)?;
    let iq = trace.endpoints().initial_a();
    let measured = metrics::measure(trace, profile)?;
    Ok(json!({
        "early_window_s": [-8e-9,-7e-9],
        "early_current_spread_a": current_spread, "early_current_drift_a": current_drift,
        "early_voltage_spread_v": voltage_spread, "early_voltage_drift_v": voltage_drift,
        "early_current_within_existing_limits": current_spread <= limits.maximum_current_spread_a()
            && current_drift <= limits.maximum_current_drift_a(),
        "early_voltage_within_existing_limits": voltage_spread <= limits.maximum_voltage_spread_v()
            && voltage_drift <= limits.maximum_voltage_drift_v(),
        "analysis_start_output_v": trace.output_voltage_v().value_at(pre.start_s())?,
        "pre_ramp_end_s": ramp_start,
        "native_linear_pre_ramp_signed_energy_j": 1.8*trace.supply_current_a().integral(pre)?,
        "native_linear_pre_ramp_excess_energy_j": 1.8*(trace.supply_current_a().integral(pre)?-iq*(pre.end_s()-pre.start_s())),
        "native_linear_pre_ramp_activity_c": absolute_area(trace.supply_current_a(), pre, iq)?,
        "production_total_signed_energy_j": measured.total_signed_energy_j(),
        "production_signed_excess_energy_j": measured.signed_excess_energy_j(),
        "production_activity_charge_c": measured.activity_charge_c(),
        "initial_endpoint_a": measured.initial_endpoint_a(), "final_endpoint_a": measured.final_endpoint_a()
    }))
}

fn case_report(
    traces: &[Trace],
    case: &Case,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<Value> {
    let mut controls = Vec::new();
    for level in 0..3 {
        controls.push(check_controls(
            &traces[level],
            &traces[3 + level],
            &traces[6 + level],
            profile,
        )?);
    }
    let levels = std::array::from_fn(|level| traces[level].clone());
    let controls = std::array::from_fn(|level| controls[level].clone());
    let (result, failures) = metrics::check_refinement_collect(&levels, &controls, profile);
    let explanation = traces
        .iter()
        .map(|trace| explain(trace, case, inputs, profile))
        .collect::<Result<Vec<_>>>()?;
    let grid = profile.event_grid(case.id().event())?;
    let pre_end = explanation[2]["pre_ramp_end_s"].as_f64().unwrap();
    let pre = Window::try_new(grid.analysis_window().start_s(), pre_end)?;
    let event_initial_pre_l1: Vec<f64> = (0..3)
        .map(|level| {
            difference_area(
                traces[level].supply_current_a(),
                traces[3 + level].supply_current_a(),
                pre,
            )
        })
        .collect::<Result<_>>()?;
    let checked = match result {
        Ok(reference) => json!({
            "event_identities": reference.event_identities(),
            "initial_control_identities": reference.initial_control_identities(),
            "final_control_identities": reference.final_control_identities(),
            "event_convergence": reference.event_convergence(),
            "initial_control_convergence": reference.initial_control_convergence(),
            "final_control_convergence": reference.final_control_convergence(),
            "discontinuous_signatures": reference.discontinuous_signatures()
        }),
        Err(_) => Value::Null,
    };
    Ok(
        json!({ "validated": failures.is_empty(), "refinement": checked,
        "refinement_failures": failures.iter().map(|(stage,error)| json!({"stage":stage,"detail":error.to_string()})).collect::<Vec<_>>(),
        "explanation_order":"event levels 0/1/2, initial-control levels 0/1/2, final-control levels 0/1/2",
        "native_linear_event_initial_control_pre_ramp_l1_c":event_initial_pre_l1,
        "role_level_explanations": explanation }),
    )
}

fn invocation_counts(reports: &[Value]) -> (usize, usize) {
    let invocations = reports
        .iter()
        .flat_map(|report| report["invocations"].as_array().into_iter().flatten());
    let returned = invocations
        .clone()
        .filter(|row| row["state"] == "returned")
        .count();
    let reused = invocations
        .filter(|row| row["state"] == "returned" && !row["reused_from_ordinal"].is_null())
        .count();
    (returned, reused)
}

/// Request and distinct-deck counts of a pilot design scope.
fn pilot_design_counts(scope: PreparationScope) -> Option<(usize, usize)> {
    match scope {
        PreparationScope::Pilot => Some((PILOT_REQUESTS, PILOT_DISTINCT_DECKS)),
        PreparationScope::SettlingProbe => {
            Some((SETTLING_PROBE_REQUESTS, SETTLING_PROBE_DISTINCT_DECKS))
        }
        _ => None,
    }
}

/// A pilot design's partial outcome. Every distinct deck launched exactly
/// once; each request either returned, recorded its own failure, or names
/// the failed request whose deck it repeats.
fn pilot_finished_with_failures(
    reports: &[Value],
    budget: &AttemptBudget,
    identity_failed: bool,
    scope: PreparationScope,
) -> bool {
    let Some((requests, distinct)) = pilot_design_counts(scope) else {
        return false;
    };
    let rows: Vec<&Value> = reports
        .iter()
        .flat_map(|report| report["invocations"].as_array().into_iter().flatten())
        .collect();
    let recorded = |row: &Value| {
        [
            "returned",
            "timed_out",
            "solver_aborted",
            "numerical_failure",
            "not_rerun_failed_deck",
        ]
        .iter()
        .any(|state| row["state"] == *state)
    };
    let native = rows
        .iter()
        .filter(|row| {
            row["reused_from_ordinal"].is_null() && row["state"] != "not_rerun_failed_deck"
        })
        .count();
    !identity_failed
        && !budget.is_poisoned()
        && reports.len() == scope.count()
        && rows.len() == requests
        && rows
            .iter()
            .enumerate()
            .all(|(index, row)| row["ordinal"].as_u64() == Some(index as u64) && recorded(row))
        && native == distinct
        && budget.launch_count() == distinct as u64
        && budget.spawned_child_count() == budget.launch_count()
}

fn complete_outcome(
    reports: &[Value],
    budget: &AttemptBudget,
    identity_failed: bool,
    scope: PreparationScope,
) -> bool {
    let (returned, reused) = invocation_counts(reports);
    let ordered = reports
        .iter()
        .flat_map(|report| report["invocations"].as_array().into_iter().flatten())
        .enumerate()
        .all(|(index, row)| row["ordinal"].as_u64() == Some(index as u64));
    !identity_failed
        && !budget.is_poisoned()
        && ordered
        && reports.len() == scope.count()
        && reports.iter().all(|report| {
            report["validated"] == true
                && report["invocations"]
                    .as_array()
                    .is_some_and(|rows| rows.len() == 9)
        })
        && returned == scope.count() * 9
        && (returned - reused) as u64 == budget.launch_count()
        && budget.spawned_child_count() == budget.launch_count()
        && match scope {
            PreparationScope::NandBaselineProbe => {
                returned == 9 && reused == 0 && budget.launch_count() == 9
            }
            PreparationScope::BoundedRecovery => {
                returned == 36 && reused == 6 && budget.launch_count() == 30
            }
            PreparationScope::FiveCaseProbe => {
                returned == 45 && reused == 6 && budget.launch_count() == 39
            }
            PreparationScope::Pilot | PreparationScope::SettlingProbe => {
                let (requests, distinct) = pilot_design_counts(scope).unwrap();
                returned == requests
                    && reused == requests - distinct
                    && budget.launch_count() == distinct as u64
            }
            PreparationScope::Full51Precision => {
                returned == 45 && reused == 0 && budget.launch_count() == 45
            }
            PreparationScope::ClockTruncation => {
                returned == 54 && reused == 0 && budget.launch_count() == 54
            }
            PreparationScope::ClockBalance => {
                returned == 63 && reused == 0 && budget.launch_count() == 63
            }
            _ => true,
        }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn publish_at_with(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
    readiness: &CalibrationReadiness,
    issue: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    driver: &mut dyn NativeCalibrationDriver,
) -> Result<PreparationDiagnosticPublication> {
    publish_scope_at_with(
        inputs,
        profile,
        attempt_root,
        label,
        readiness,
        issue,
        review,
        resolver,
        driver,
        PreparationScope::Diagnostic,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn publish_scope_at_with(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    attempt_root: &Path,
    label: &str,
    readiness: &CalibrationReadiness,
    issue: NativeAttemptIssueStatus,
    review: NativeRecipeImplementationReview,
    resolver: &mut dyn NativeRecipeCodeIdentityResolver,
    driver: &mut dyn NativeCalibrationDriver,
    scope: PreparationScope,
) -> Result<PreparationDiagnosticPublication> {
    if matches!(scope, PreparationScope::NandBaselineProbe) {
        if !profile.nand_baseline_calibration() || label != "nand-baseline-probe-20261016-r2-1" {
            return Err(Error::approval(
                "NAND baseline probe requires its fixed profile and unused label",
            ));
        }
        verify_nand_baseline_probe_decks(inputs, profile)?;
    }
    if matches!(
        scope,
        PreparationScope::Full51Precision
            | PreparationScope::ClockTruncation
            | PreparationScope::ClockBalance
            | PreparationScope::ClockQuarterGrid
    ) {
        let arm = profile
            .full51_precision_arm()
            .ok_or_else(|| Error::approval("full51 precision requires an exact arm"))?;
        if label != arm.label()
            || matches!(scope, PreparationScope::ClockTruncation)
                != (arm == crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter)
            || matches!(scope, PreparationScope::ClockBalance)
                != (arm == crate::cell_current::full51_precision::Arm::ClockTruncationFiveEighth)
            || matches!(scope, PreparationScope::ClockQuarterGrid) != arm.is_clock_grid()
        {
            return Err(Error::approval(
                "full51 precision requires its fixed unused arm label",
            ));
        }
    }
    let pre = measure_reviewed_r2_code_state(resolver, &review)?;
    let admission = match scope {
        PreparationScope::NandBaselineProbe => {
            NativeAttemptAdmission::try_new_source_point_qualification(
                inputs,
                profile,
                issue.clone(),
                &review,
                readiness,
            )?
        }
        PreparationScope::Diagnostic => NativeAttemptAdmission::try_new_preparation_diagnostic(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        PreparationScope::Qualification => {
            NativeAttemptAdmission::try_new_preparation_qualification(
                inputs,
                profile,
                issue.clone(),
                &review,
                readiness,
            )?
        }
        PreparationScope::SourcePointQualification => {
            NativeAttemptAdmission::try_new_source_point_qualification(
                inputs,
                profile,
                issue.clone(),
                &review,
                readiness,
            )?
        }
        PreparationScope::BoundedRecovery => NativeAttemptAdmission::try_new_bounded_recovery(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        PreparationScope::Pilot => NativeAttemptAdmission::try_new_pilot(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        PreparationScope::SettlingProbe => NativeAttemptAdmission::try_new_settling_probe(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        PreparationScope::FiveCaseProbe => NativeAttemptAdmission::try_new_five_case_probe(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        PreparationScope::Full51Precision
        | PreparationScope::ClockTruncation
        | PreparationScope::ClockBalance
        | PreparationScope::ClockQuarterGrid => NativeAttemptAdmission::try_new_full51_precision(
            inputs,
            profile,
            issue.clone(),
            &review,
            readiness,
        )?,
        PreparationScope::PrecisionProbe => {
            NativeAttemptAdmission::try_new_preparation_precision_probe(
                inputs,
                profile,
                issue.clone(),
                &review,
                readiness,
            )?
        }
    };

    if matches!(scope, PreparationScope::BoundedRecovery) {
        verify_bounded_recovery_decks(inputs, profile)?;
    }
    if matches!(scope, PreparationScope::FiveCaseProbe) {
        verify_five_case_probe_decks(inputs, profile)?;
    }
    if matches!(scope, PreparationScope::Pilot) {
        if label != PILOT_LABEL {
            return Err(Error::approval("the pilot requires its fixed unused label"));
        }
        verify_pilot_decks(inputs, profile)?;
    }
    if matches!(scope, PreparationScope::SettlingProbe) {
        if label != SETTLING_PROBE_LABEL {
            return Err(Error::approval(
                "the settling probe requires its fixed unused label",
            ));
        }
        verify_settling_probe_decks(inputs, profile)?;
    }
    let events = scope.cases(inputs, profile, CaseKind::Calibration)?;
    let initial = scope.cases(inputs, profile, CaseKind::CalibrationInitialControl)?;
    let final_cases = scope.cases(inputs, profile, CaseKind::CalibrationFinalControl)?;
    let limits = scope.limits(inputs, profile);
    let mut budget = AttemptBudget::try_new(&limits)?;
    match scope {
        PreparationScope::Diagnostic => budget.enable_preparation_diagnostic_storage()?,
        PreparationScope::Qualification => budget.enable_preparation_qualification_storage()?,
        PreparationScope::SourcePointQualification => {
            budget.enable_source_point_qualification_storage()?
        }
        PreparationScope::PrecisionProbe | PreparationScope::NandBaselineProbe => {
            budget.enable_preparation_precision_probe_storage()?
        }
        PreparationScope::BoundedRecovery => budget.enable_bounded_recovery_storage()?,
        PreparationScope::FiveCaseProbe => budget.enable_five_case_probe_storage()?,
        PreparationScope::Pilot => budget.enable_pilot_storage()?,
        PreparationScope::SettlingProbe => budget.enable_settling_probe_storage()?,
        PreparationScope::Full51Precision => budget.enable_five_case_probe_storage()?,
        PreparationScope::ClockTruncation => budget.enable_clock_truncation_storage()?,
        PreparationScope::ClockBalance => budget.enable_clock_balance_storage()?,
        PreparationScope::ClockQuarterGrid => budget.enable_clock_quarter_grid_storage()?,
    }
    budget.enable_pooled_calibration_window(72)?;
    evidence::require_attempt_label_absent_creating_root(attempt_root, label)?;
    driver.reserve_output_prefix(label)?;
    let attempt = evidence::new_attempt_creating_root(attempt_root, label)?;
    let mut coordinator = NativeCoordinator {
        inputs,
        profile,
        admission: &admission,
        review: &review,
        resolver,
        driver,
        attempt: &attempt,
        code_identity_failed: false,
        reuse_sources: HashMap::new(),
        failed_sources: HashMap::new(),
        retired: RetiredRaws::default(),
        #[cfg(test)]
        fail_worker_spawn_at: None,
    };
    let mut reports = Vec::new();
    let mut failure_detail = None;
    // The failure that stopped the attempt, which can follow cancelled,
    // undispatched requests at lower ordinals.
    let mut stopping_detail = None;
    let mut ordinal = 0;
    for start in (0..scope.count()).step_by(scope.conditions_per_batch()) {
        let end = (start + scope.conditions_per_batch()).min(scope.count());
        let mut requests = Vec::new();
        for index in start..end {
            for case in [&events[index], &initial[index], &final_cases[index]] {
                for level in 0..3 {
                    requests.push(CalibrationRequest {
                        ordinal,
                        case,
                        level,
                    });
                    ordinal += 1;
                }
            }
        }
        let responses = if budget.is_poisoned() || coordinator.code_identity_failed {
            Vec::new()
        } else {
            coordinator.reference_batch(&requests, &mut budget)
        };
        let mut responses = responses.into_iter();
        for index in start..end {
            let mut traces = Vec::new();
            let mut errors = Vec::new();
            let mut invocations = Vec::new();
            for request in &requests[(index - start) * 9..(index - start + 1) * 9] {
                let mut invocation = json!({"ordinal":request.ordinal,"case_id":request.case.id(),"level":request.level});
                match responses.next() {
                    Some(response) => {
                        invocation["reused_from_ordinal"] = json!(response.reused_from);
                        invocation["initiated_cancellation"] =
                            json!(response.initiated_cancellation);
                        match response.result {
                            Ok(trace) => {
                                invocation["state"] = json!("returned");
                                invocation["raw_sha256"] = json!(trace.provenance().raw_sha256());
                                invocation["deck_sha256"] =
                                    json!(trace.provenance().context().deck_sha256());
                                traces.push(trace);
                            }
                            Err(error) => {
                                if response.numerical_evidence.is_none() {
                                    budget.poison_after_terminal_failure();
                                }
                                if failure_detail.is_none() {
                                    failure_detail = Some(error.to_string());
                                }
                                if response.initiated_cancellation && stopping_detail.is_none() {
                                    stopping_detail = Some(error.to_string());
                                }
                                invocation["state"] = json!(match response
                                    .numerical_evidence
                                    .as_ref()
                                    .map(|evidence| evidence["kind"].as_str())
                                {
                                    Some(Some("child_timeout")) => "timed_out",
                                    Some(Some("solver_abort")) => "solver_aborted",
                                    Some(Some("failed_deck_not_rerun")) => "not_rerun_failed_deck",
                                    Some(_) => "numerical_failure",
                                    None => "failed",
                                });
                                invocation["detail"] = json!(error.to_string());
                                invocation["numerical_evidence"] =
                                    json!(response.numerical_evidence);
                                errors.push(invocation.clone());
                            }
                        }
                    }
                    None => {
                        invocation["state"] = json!("not_run");
                        errors.push(invocation.clone());
                    }
                }
                invocations.push(invocation);
            }
            let mut report = if errors.is_empty() {
                match case_report(&traces, &events[index], inputs, profile) {
                    Ok(report) => report,
                    Err(error) => json!({"validated":false,"validation_error":error.to_string()}),
                }
            } else {
                json!({"validated":false, "invocation_errors":errors})
            };
            report["case_id"] = json!(events[index].id());
            report["invocations"] = json!(invocations);
            reports.push(report);
        }
    }
    if stopping_detail.is_some() {
        failure_detail = stopping_detail;
    }
    let post = coordinator.measure();
    let identity_failed = coordinator.code_identity_failed;
    drop(coordinator);
    let deadline_failed = budget.check_deadline().is_err();
    if deadline_failed {
        failure_detail = Some("diagnostic total wall deadline expired".into());
    }
    let mut complete = complete_outcome(&reports, &budget, identity_failed, scope);
    let mut finished_with_failures = !complete
        && !deadline_failed
        && pilot_finished_with_failures(&reports, &budget, identity_failed, scope);
    if matches!(scope, PreparationScope::SourcePointQualification)
        && profile.source_point_calibration_arm()
            == Some(crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs)
    {
        let (returned, reused) = invocation_counts(&reports);
        complete &= returned == 6210 && reused == 3618 && budget.launch_count() == 2592;
    }
    let (returned, reused) = invocation_counts(&reports);
    let recipe = match post {
        Ok(post) if !identity_failed => Some(NativeRecipeEvidenceBinding::try_new_reviewed(
            inputs,
            profile,
            issue.clone(),
            reviewed_r2_code_identity(&pre, &post, &review)?,
            review.clone(),
        )?),
        _ => None,
    };
    let case_bytes: Vec<Vec<u8>> = reports
        .iter()
        .map(serde_json::to_vec)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Error::Evidence("diagnostic report serialization failed".into()))?;
    let case_paths: Vec<_> = events
        .iter()
        .map(|case| {
            format!(
                "diagnostic-cases/{:02}-{}-{}.json",
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index()
            )
        })
        .collect();
    let case_hashes: BTreeMap<_, _> = case_paths
        .iter()
        .zip(&case_bytes)
        .map(|(path, bytes)| (path, format!("{:x}", DigestSha256::digest(bytes))))
        .collect();
    let mut terminal_value = json!({
        "format_version":1, "outcome":match (finished_with_failures, scope) { (true, PreparationScope::SettlingProbe) => "PROBE_FINISHED_WITH_FAILURES", (true, _) => "PILOT_FINISHED_WITH_FAILURES", (false, _) => scope.outcome(complete) },
        "claim_limit":match scope { PreparationScope::Diagnostic => "24 calibration conditions only; no model, held-out references, or acceptance result", PreparationScope::Qualification => "686 calibration conditions only; no model, held-out references, or acceptance result", PreparationScope::SourcePointQualification => "690 calibration conditions only; no model, full-grid pass, held-out references, or acceptance result", PreparationScope::PrecisionProbe => "one calibration condition only; no model, full qualification, held-out references, or acceptance result", PreparationScope::NandBaselineProbe => "one fixed NAND calibration condition only; no model, qualification, full-grid pass, held-out or acceptance result", PreparationScope::BoundedRecovery => "four fixed calibration conditions only; no model, qualification, full calibration, held-out references, or acceptance result", PreparationScope::FiveCaseProbe => "five fixed calibration conditions only; no model, qualification, full calibration, held-out references, or acceptance result", PreparationScope::Pilot => "145 fixed calibration-only design-pilot conditions only; no model, calibration, qualification, held-out references, or acceptance result", PreparationScope::SettlingProbe => "72 fixed calibration-only settling-probe conditions only; no model, calibration, qualification, held-out references, or acceptance result", PreparationScope::Full51Precision => "five fixed full51 diagnostic conditions only; no model, qualification, full calibration, held-out references, or acceptance result", PreparationScope::ClockTruncation => "six fixed clock-truncation diagnostic conditions only; no model, qualification, full calibration, held-out references, or acceptance result", PreparationScope::ClockBalance => "seven fixed clock-balance diagnostic conditions only; no model, qualification, full calibration, held-out references, or acceptance result", PreparationScope::ClockQuarterGrid => "101 fixed calibration diagnostics covering the full clock grid; no model, qualification, full calibration, held-out references, or acceptance result" },
        "attempt_label":label, "input_manifest_sha256": inputs.original_bytes_sha256(),
        "profile_sha256":profile.profile_sha256(), "readiness_summary_sha256":CalibrationReadiness::SHA256,
        "implementation_review":review, "attempt_issue_status":issue, "native_recipe_evidence":recipe,
        "code_identity_failed":identity_failed,"total_deadline_failed":deadline_failed, "measured_clean_head_at_admission":pre.head,
        "case_count":scope.count(), "validated_case_count": reports.iter().filter(|report| report["validated"] == true).count(),
        "reserved_invocation_count":budget.launch_count(), "launched_invocation_count":budget.spawned_child_count(),
        "requested_invocation_count":scope.count()*9,"returned_invocation_count":returned,
        "reused_invocation_count":reused,
        "storage_reserved_byte_upper_bound":budget.reserved_artifact_bytes(),
        "resources":{"raw_byte_cap":limits.raw_byte_cap(),"maximum_samples":limits.maximum_samples(),"per_stream_byte_cap":1048576,
            "child_wall_timeout_s":limits.per_child_wall_timeout().as_secs(),"total_wall_timeout_s":limits.total_attempt_wall_timeout().as_secs(),"attempt_byte_cap":limits.attempt_byte_cap(),"workers":4,"maximum_requests":scope.count()*9},
        "case_artifact_sha256":case_hashes, "native_artifact_sha256":attempt.calibration_artifact_bindings()?
    });
    if matches!(scope, PreparationScope::NandBaselineProbe) {
        terminal_value["probe_contract_sha256"] = json!(NAND_BASELINE_PROBE_CONTRACT_SHA256);
        terminal_value["probe_deck_matrix_sha256"] = json!(NAND_BASELINE_PROBE_MATRIX_SHA256);
        terminal_value["expected_distinct_decks"] = json!(9);
    }
    if matches!(scope, PreparationScope::BoundedRecovery) {
        let arm = profile.recovery_arm().unwrap();
        terminal_value["bounded_recovery_arm"] = json!(arm.name());
        terminal_value["approved_contract_sha256"] = json!(arm.contract_sha256());
        terminal_value["approved_deck_matrix_sha256"] = json!(arm.matrix_sha256());
        terminal_value["expected_distinct_decks"] = json!(30);
    }
    if matches!(scope, PreparationScope::Pilot) {
        terminal_value["pilot_policy"] = json!("powerscope-uneven-grid-pilot-policy-v1");
        terminal_value["superseded_attempt_labels"] = json!([
            "uneven-grid-pilot-20261023-r2-1",
            "uneven-grid-pilot-20261023-r2-2"
        ]);
        terminal_value["approved_contract_sha256"] = json!(PILOT_CONTRACT_SHA256);
        terminal_value["approved_deck_matrix_sha256"] = json!(PILOT_MATRIX_SHA256);
        terminal_value["expected_distinct_decks"] = json!(PILOT_DISTINCT_DECKS);
    }
    if matches!(scope, PreparationScope::SettlingProbe) {
        terminal_value["probe_policy"] = json!("powerscope-settling-probe-policy-v1");
        terminal_value["approved_contract_sha256"] = json!(SETTLING_PROBE_CONTRACT_SHA256);
        terminal_value["approved_deck_matrix_sha256"] = json!(SETTLING_PROBE_MATRIX_SHA256);
        terminal_value["expected_distinct_decks"] = json!(SETTLING_PROBE_DISTINCT_DECKS);
    }
    if matches!(scope, PreparationScope::FiveCaseProbe) {
        terminal_value["source_point_five_case_probe_arm"] =
            json!("mux-charge-quarter-clock-125fs");
        terminal_value["approved_contract_sha256"] =
            json!(crate::cell_current::recovery::FIVE_CASE_CONTRACT_SHA256);
        terminal_value["approved_deck_matrix_sha256"] =
            json!(crate::cell_current::recovery::FIVE_CASE_MATRIX_SHA256);
        terminal_value["expected_distinct_decks"] = json!(39);
    }
    if matches!(
        scope,
        PreparationScope::Full51Precision
            | PreparationScope::ClockTruncation
            | PreparationScope::ClockBalance
            | PreparationScope::ClockQuarterGrid
    ) {
        let arm = profile.full51_precision_arm().unwrap();
        terminal_value["full51_precision_diagnostic_arm"] = json!(arm.name());
        terminal_value["approved_contract_sha256"] = json!(arm.contract_sha256());
        terminal_value["approved_deck_matrix_sha256"] = json!(arm.matrix_sha256());
        terminal_value["expected_distinct_decks"] = json!(arm.distinct_decks());
        terminal_value["resources"]["terminal_byte_cap"] =
            json!(crate::cell_current::evidence::MAX_SUMMARY_BYTES);
    }
    if matches!(scope, PreparationScope::SourcePointQualification) {
        let arm = profile.source_point_calibration_arm().unwrap();
        terminal_value["qualification_inventory_sha256"] = json!(if profile
            .nand_baseline_calibration()
        {
            NAND_BASELINE_INVENTORY_SHA256
        } else if profile.clock_selective_midpoint_calibration() {
            CLOCK_SELECTIVE_MIDPOINT_INVENTORY_SHA256
        } else if profile.clock_balance_calibration() {
            CLOCK_BALANCE_INVENTORY_SHA256
        } else if profile.clock_truncation_calibration() {
            CLOCK_TRUNCATION_INVENTORY_SHA256
        } else if profile.cell_truncation_calibration() {
            CELL_TRUNCATION_INVENTORY_SHA256
        } else if arm == crate::cell_current::recovery::RecoveryArm::MuxChargeQuarterClock125fs {
            SOURCE_POINT_QUARTER_INVENTORY_SHA256
        } else {
            SOURCE_POINT_INVENTORY_SHA256
        });
        terminal_value["source_point_calibration_arm"] = json!(arm.name());
    }
    let terminal = serde_json::to_vec(&terminal_value)
        .map_err(|_| Error::Evidence("diagnostic terminal serialization failed".into()))?;
    match scope {
        PreparationScope::Diagnostic => {
            budget.reserve_preparation_diagnostic_publication(&case_bytes, &terminal)?
        }
        PreparationScope::Qualification => {
            budget.reserve_preparation_qualification_publication(&case_bytes, &terminal)?
        }
        PreparationScope::SourcePointQualification => {
            budget.reserve_source_point_qualification_publication(&case_bytes, &terminal)?
        }
        PreparationScope::PrecisionProbe | PreparationScope::NandBaselineProbe => {
            budget.reserve_preparation_precision_probe_publication(&case_bytes, &terminal)?
        }
        PreparationScope::BoundedRecovery => {
            budget.reserve_bounded_recovery_publication(&case_bytes, &terminal)?
        }
        PreparationScope::FiveCaseProbe => {
            budget.reserve_five_case_probe_publication(&case_bytes, &terminal)?
        }
        PreparationScope::Pilot => budget.reserve_pilot_publication(&case_bytes, &terminal)?,
        PreparationScope::SettlingProbe => {
            budget.reserve_settling_probe_publication(&case_bytes, &terminal)?
        }
        PreparationScope::Full51Precision => {
            budget.reserve_full51_precision_publication(&case_bytes, &terminal)?
        }
        PreparationScope::ClockTruncation => {
            budget.reserve_clock_truncation_publication(&case_bytes, &terminal)?
        }
        PreparationScope::ClockBalance => {
            budget.reserve_clock_balance_publication(&case_bytes, &terminal)?
        }
        PreparationScope::ClockQuarterGrid => {
            budget.reserve_clock_quarter_grid_publication(&case_bytes, &terminal)?
        }
    }
    for (path, bytes) in case_paths.iter().zip(&case_bytes) {
        attempt.write_new(Path::new(path), bytes)?;
    }
    if !identity_failed {
        measure_reviewed_r2_code_state(resolver, &review)?;
    }
    // Check after case writes and the final code-identity measurement as well:
    // a completed last child does not imply the entire attempt met its deadline.
    if budget.check_deadline().is_err() {
        complete = false;
        finished_with_failures = false;
        failure_detail = Some("diagnostic total wall deadline expired".into());
        terminal_value["outcome"] = json!(scope.outcome(false));
        terminal_value["total_deadline_failed"] = json!(true);
    }
    let final_terminal = serde_json::to_vec(&terminal_value)
        .map_err(|_| Error::Evidence("diagnostic terminal serialization failed".into()))?;
    // Late failure only shortens the prepaid outcome/boolean representation.
    if final_terminal.len() > terminal.len() {
        return Err(Error::Evidence(
            "diagnostic terminal exceeds prepaid bytes".into(),
        ));
    }
    match scope {
        PreparationScope::Diagnostic
        | PreparationScope::PrecisionProbe
        | PreparationScope::NandBaselineProbe
        | PreparationScope::BoundedRecovery
        | PreparationScope::FiveCaseProbe
        | PreparationScope::Full51Precision
        | PreparationScope::ClockTruncation
        | PreparationScope::ClockBalance
        | PreparationScope::ClockQuarterGrid
        | PreparationScope::Pilot
        | PreparationScope::SettlingProbe => {
            attempt.write_new(Path::new(scope.terminal_path()), &final_terminal)?
        }
        PreparationScope::Qualification | PreparationScope::SourcePointQualification => {
            attempt.publish_preparation_qualification_summary(&final_terminal)?
        }
    }
    Ok(PreparationDiagnosticPublication {
        complete,
        finished_with_failures,
        attempt_label: label.into(),
        failure_detail,
    })
}

/// Live, fixed-inventory calibration-only diagnostic; never a candidate publication.
pub fn publish_native_preparation_diagnostic(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::Diagnostic,
    )
}

/// Live qualification of the profile's frozen inventory; no model or held-out references.
pub fn publish_native_preparation_qualification(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        if profile.source_point_calibration() {
            PreparationScope::SourcePointQualification
        } else {
            PreparationScope::Qualification
        },
    )
}

/// Fixed precision probe at 47:0:3; does not qualify a full calibration.
pub fn publish_native_preparation_precision_probe(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::PrecisionProbe,
    )
}

/// Fixed full52 NAND regression condition; no model or qualification publication.
pub fn publish_native_nand_baseline_probe(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::NandBaselineProbe,
    )
}

/// Approved four-condition diagnostic arm. Cannot qualify or publish a model.
pub fn publish_native_bounded_recovery_diagnostic(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::BoundedRecovery,
    )
}

/// User-approved fixed five-case probe; no qualification or model.
pub fn publish_native_five_case_probe(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::FiveCaseProbe,
    )
}

/// Calibration-only uneven-grid design pilot. The caller supplies the
/// candidate54 calibration profile; the pilot profile is derived from it here.
pub fn publish_native_uneven_grid_pilot(
    inputs: &InputManifest,
    calibration_profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    let profile = crate::cell_current::pilot::parse(
        crate::cell_current::pilot::POLICY_BYTES,
        inputs,
        calibration_profile,
    )?;
    publish_native_scope(
        inputs,
        &profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::Pilot,
    )
}

/// Calibration-only settling probe of every MUX2 and flip-flop event. The
/// caller supplies the candidate54 calibration profile; the probe profile is
/// derived from it here.
pub fn publish_native_settling_probe(
    inputs: &InputManifest,
    calibration_profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    let profile = crate::cell_current::pilot::parse_settling_probe(
        crate::cell_current::pilot::PROBE_POLICY_BYTES,
        inputs,
        calibration_profile,
    )?;
    publish_native_scope(
        inputs,
        &profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        PreparationScope::SettlingProbe,
    )
}

/// User-approved full51 comparison arm; never a qualification or model.
pub fn publish_native_full51_precision_diagnostic(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
) -> Result<PreparationDiagnosticPublication> {
    publish_native_scope(
        inputs,
        profile,
        label,
        readiness_summary,
        issue_bytes,
        review_bytes,
        match profile.full51_precision_arm() {
            Some(
                crate::cell_current::full51_precision::Arm::ClockQuarterGrid
                | crate::cell_current::full51_precision::Arm::ClockChargeGrid
                | crate::cell_current::full51_precision::Arm::ClockFirstOrderGrid
                | crate::cell_current::full51_precision::Arm::ClockEulerGrid
                | crate::cell_current::full51_precision::Arm::ClockIterationGrid
                | crate::cell_current::full51_precision::Arm::ClockNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockBypassIterationGrid
                | crate::cell_current::full51_precision::Arm::ClockBypass200kGrid
                | crate::cell_current::full51_precision::Arm::ClockBypass500kGrid
                | crate::cell_current::full51_precision::Arm::ClockBypass750kGrid
                | crate::cell_current::full51_precision::Arm::ClockLevelIterationGrid
                | crate::cell_current::full51_precision::Arm::ClockLevel200kGrid
                | crate::cell_current::full51_precision::Arm::ClockSwitchingTrapezoidalGrid
                | crate::cell_current::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSplitNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSelectiveNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockSelectiveFineGrid
                | crate::cell_current::full51_precision::Arm::ClockSelectiveMidpointGrid
                | crate::cell_current::full51_precision::Arm::ClockHalfNoBypassGrid
                | crate::cell_current::full51_precision::Arm::ClockMiddleTrapezoidalGrid,
            ) => PreparationScope::ClockQuarterGrid,
            Some(crate::cell_current::full51_precision::Arm::ClockTruncationThreeQuarter) => {
                PreparationScope::ClockTruncation
            }
            Some(crate::cell_current::full51_precision::Arm::ClockTruncationFiveEighth) => {
                PreparationScope::ClockBalance
            }
            _ => PreparationScope::Full51Precision,
        },
    )
}

fn publish_native_scope(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    label: &str,
    readiness_summary: &[u8],
    issue_bytes: &[u8],
    review_bytes: &[u8],
    scope: PreparationScope,
) -> Result<PreparationDiagnosticPublication> {
    let readiness = CalibrationReadiness::from_bytes(readiness_summary)?;
    let issue = parse_native_attempt_issue_status(issue_bytes)?;
    let review = NativeRecipeImplementationReview::parse(review_bytes)?;
    super::super::super::process::verify_r2_review_inputs(inputs, profile, &review)?;
    let identity = review
        .run_identity()
        .ok_or_else(|| Error::approval("diagnostic requires a version-2 review identity"))?;
    identity.verify_executable(
        &std::env::current_exe()
            .map_err(|_| Error::approval("could not locate diagnostic executable"))?,
    )?;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if std::env::current_dir()
        .map_err(|_| Error::approval("could not locate diagnostic repository"))?
        != root
    {
        return Err(Error::approval(
            "diagnostic must run from its reviewed repository root",
        ));
    }
    verify_r2_governing_record_identities(&root, &review)?;
    super::verify_cell_truncation_prerequisite(&root, profile)?;
    if matches!(
        scope,
        PreparationScope::Full51Precision
            | PreparationScope::ClockTruncation
            | PreparationScope::ClockBalance
            | PreparationScope::ClockQuarterGrid
    ) && profile.full51_precision_arm()
        == Some(crate::cell_current::full51_precision::Arm::VoltageHalf)
    {
        let baseline = evidence::open_existing_attempt(
            Path::new("scratch/cell-current"),
            crate::cell_current::full51_precision::Arm::Baseline.label(),
        )?;
        let [terminal, replay, confirmation] = baseline.read_full51_baseline_evidence()?;
        crate::cell_current::full51_precision::verify_baseline_confirmation(
            &terminal,
            &replay,
            &confirmation,
            review.implementation_commit(),
        )?;
    }
    if matches!(
        scope,
        PreparationScope::Full51Precision
            | PreparationScope::ClockTruncation
            | PreparationScope::ClockBalance
            | PreparationScope::ClockQuarterGrid
    ) && profile
        .full51_precision_arm()
        .is_some_and(|arm| arm.is_relative_candidate() && !arm.uses_completed_relative_baseline())
    {
        // This approved arm reuses only the closed baseline for comparison. All
        // candidate calls are fresh. Read its actual bytes through the existing
        // no-follow evidence anchor; no copied ownership marker is synthesized.
        let sibling = root
            .parent()
            .ok_or_else(|| Error::approval("baseline build parent is unavailable"))?
            .join("native-full51-precision-replacement-build/scratch/cell-current");
        let baseline = evidence::open_existing_attempt(
            &sibling,
            crate::cell_current::full51_precision::Arm::Baseline.label(),
        )?;
        let [terminal, replay, confirmation] = baseline.read_full51_baseline_evidence()?;
        crate::cell_current::full51_precision::verify_retained_baseline(
            &terminal,
            &replay,
            &confirmation,
        )?;
    }
    if matches!(
        scope,
        PreparationScope::Full51Precision
            | PreparationScope::ClockTruncation
            | PreparationScope::ClockBalance
            | PreparationScope::ClockQuarterGrid
    ) && profile
        .full51_precision_arm()
        .is_some_and(|arm| arm.uses_completed_relative_baseline())
    {
        let repository = root
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| Error::approval("comparison repository is unavailable"))?;
        let records = evidence::read_full51_truncation_baseline(repository)?;
        crate::cell_current::full51_precision::verify_retained_truncation_baseline(&records)?;
    }
    let mut resolver = RepositoryCodeIdentityResolver::new(root);
    let interrupts = NativeInterruptGuard::register()?;
    let mut driver =
        CheckedR2NativeReadinessDriver::new(PathBuf::from("scratch/cell-current-native-runs"));
    driver.interrupted = interrupts.flag();
    publish_scope_at_with(
        inputs,
        profile,
        Path::new("scratch/cell-current"),
        label,
        &readiness,
        issue,
        review,
        &mut resolver,
        &mut driver,
        scope,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::Point;

    fn pilot_pair() -> (InputManifest, ReferenceProfile) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &std::fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let base = crate::cell_current::parse_profile(
            &std::fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        let pilot = crate::cell_current::pilot::parse(
            crate::cell_current::pilot::POLICY_BYTES,
            &inputs,
            &base,
        )
        .unwrap();
        (inputs, pilot)
    }

    fn probe_pair() -> (InputManifest, ReferenceProfile) {
        let (inputs, _) = pilot_pair();
        let base = crate::cell_current::parse_profile(
            &std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(
                "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        let probe = crate::cell_current::pilot::parse_settling_probe(
            crate::cell_current::pilot::PROBE_POLICY_BYTES,
            &inputs,
            &base,
        )
        .unwrap();
        (inputs, probe)
    }

    /// Writes the settling-probe deck matrix to `POWERSCOPE_PROBE_MATRIX_OUTPUT`.
    #[test]
    #[ignore = "exports the settling-probe deck matrix for review"]
    fn export_settling_probe_deck_matrix() {
        let (inputs, probe) = probe_pair();
        let rows = settling_probe_deck_rows(&inputs, &probe).unwrap();
        let mut bytes = serde_json::to_vec_pretty(&rows).unwrap();
        bytes.push(b'\n');
        std::fs::write(
            std::env::var("POWERSCOPE_PROBE_MATRIX_OUTPUT").unwrap(),
            bytes,
        )
        .unwrap();
    }

    /// Writes the pilot deck matrix to `POWERSCOPE_PILOT_MATRIX_OUTPUT`.
    #[test]
    #[ignore = "exports the pilot deck matrix for review"]
    fn export_pilot_deck_matrix() {
        let (inputs, pilot) = pilot_pair();
        let rows = pilot_deck_rows(&inputs, &pilot).unwrap();
        let mut bytes = serde_json::to_vec_pretty(&rows).unwrap();
        bytes.push(b'\n');
        std::fs::write(
            std::env::var("POWERSCOPE_PILOT_MATRIX_OUTPUT").unwrap(),
            bytes,
        )
        .unwrap();
    }

    #[test]
    fn settling_probe_decks_match_the_pinned_matrix_and_refuse_other_profiles() {
        let (inputs, probe) = probe_pair();
        verify_settling_probe_decks(&inputs, &probe).unwrap();
        let (_, pilot) = pilot_pair();
        assert!(verify_settling_probe_decks(&inputs, &pilot).is_err());
        assert!(verify_pilot_decks(&inputs, &probe).is_err());
        assert!(settling_probe_cases(&inputs, CaseKind::HeldOut).is_err());
        let limits = inputs.phase_limits().calibration().for_settling_probe();
        assert_eq!(limits.maximum_child_invocations(), 648);
        assert_eq!(limits.raw_byte_cap(), 64 * 1024 * 1024);
        assert_eq!(limits.maximum_samples(), 1_500_000);
        assert_eq!(limits.per_child_wall_timeout().as_secs(), 1800);
        assert_eq!(limits.total_attempt_wall_timeout().as_secs(), 24 * 3600);
        assert_eq!(limits.attempt_byte_cap(), 32 * 1024 * 1024 * 1024);
        // Parser and run raw limits agree.
        assert_eq!(
            probe.trace_limits().raw_byte_cap() as u64,
            limits.raw_byte_cap()
        );
        assert_eq!(
            probe.trace_limits().maximum_samples() as u64,
            limits.maximum_samples()
        );
    }

    #[test]
    fn pilot_decks_match_the_pinned_matrix_and_refuse_other_profiles() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, pilot) = pilot_pair();
        verify_pilot_decks(&inputs, &pilot).unwrap();
        let (_, base) = super::super::tests::fine_grid_pair();
        assert!(verify_pilot_decks(&inputs, &base).is_err());
        assert!(pilot_cases(&inputs, CaseKind::HeldOut).is_err());
        let limits = inputs.phase_limits().calibration().for_pilot();
        assert_eq!(limits.maximum_child_invocations(), 1305);
        assert_eq!(limits.raw_byte_cap(), 48 * 1024 * 1024);
    }
    #[test]
    fn full51_precision_batches_fit_the_unchanged_storage_budget() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, _) = super::super::tests::fine_grid_pair();
        let limits = inputs.phase_limits().calibration().for_full51_precision();
        assert_eq!(limits.attempt_byte_cap(), 4 * 1024 * 1024 * 1024);
        let make_budget = || {
            let mut budget = AttemptBudget::try_new(&limits).unwrap();
            budget.enable_five_case_probe_storage().unwrap();
            budget.enable_pooled_calibration_window(72).unwrap();
            budget
        };
        // Reproduce the real refusal: no child can start when the whole
        // 45-request queue must be prepaid before dispatch.
        let mut oversized = make_budget();
        assert!((0..45).any(|_| oversized.fork_calibration_call().is_err()));
        assert_eq!(oversized.spawned_child_count(), 0);

        let scope = PreparationScope::Full51Precision;
        let mut budget = make_budget();
        for start in (0..scope.count()).step_by(scope.conditions_per_batch()) {
            let end = (start + scope.conditions_per_batch()).min(scope.count());
            let workers: Vec<_> = (0..(end - start) * 9)
                .map(|_| budget.fork_calibration_call().unwrap())
                .collect();
            for mut worker in workers {
                worker.admit_launch().unwrap();
                worker.record_child_spawn();
                // Synthetic successful staging cleanup releases only its
                // source credit; all worst-case retained output credit stays.
                worker.release_readiness_staging_after_cleanup().unwrap();
                budget.join_calibration_call(worker).unwrap();
            }
        }
        assert_eq!(budget.launch_count(), 45);
        assert_eq!(budget.spawned_child_count(), 45);
        assert!(!budget.is_poisoned());
        for unchanged in [
            PreparationScope::Diagnostic,
            PreparationScope::Qualification,
            PreparationScope::SourcePointQualification,
            PreparationScope::PrecisionProbe,
            PreparationScope::BoundedRecovery,
            PreparationScope::FiveCaseProbe,
        ] {
            assert_eq!(unchanged.conditions_per_batch(), 8);
        }
    }

    fn curve(values: &[(f64, f64)]) -> Curve {
        Curve::try_new(
            values
                .iter()
                .map(|(t, v)| Point::try_new(*t, *v).unwrap())
                .collect(),
        )
        .unwrap()
    }
    #[test]
    fn preparation_diagnostic_absolute_area_checks_crossings_and_baselines() {
        let x = curve(&[(0.0, -1.0), (1.0, 1.0)]);
        let w = Window::try_new(0.0, 1.0).unwrap();
        assert_eq!(absolute_area(&x, w, 0.0).unwrap(), 0.5);
        assert_eq!(absolute_area(&x, w, 1.0).unwrap(), 1.0);
        assert_eq!(spread_drift(&x, w).unwrap(), (2.0, 2.0));
        let y = curve(&[(0.0, 0.0), (0.2, 0.0), (1.0, 0.0)]);
        assert!((difference_area(&x, &y, w).unwrap() - 0.5).abs() < 1e-14);
    }
    #[test]
    fn preparation_diagnostic_success_counts_reused_requests_without_native_launches() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let (inputs, _) = super::super::tests::fine_grid_pair();
        let limits = inputs
            .phase_limits()
            .calibration()
            .for_preparation_diagnostic();
        let mut budget = AttemptBudget::try_new(&limits).unwrap();
        let mut reports = Vec::new();
        for case in 0..24 {
            let mut rows = Vec::new();
            for level in 0..9 {
                let ordinal = case * 9 + level;
                let reused = level >= 6;
                if !reused {
                    budget.admit_launch().unwrap();
                    budget.record_child_spawn();
                }
                rows.push(json!({"ordinal":ordinal,"state":"returned","reused_from_ordinal":if reused {Some(ordinal-3)} else {None}}));
            }
            reports.push(json!({"validated":true,"invocations":rows}));
        }
        assert_eq!(budget.launch_count(), 144);
        assert_eq!(invocation_counts(&reports), (216, 72));
        assert!(complete_outcome(
            &reports,
            &budget,
            false,
            PreparationScope::Diagnostic
        ));
        assert!(!complete_outcome(
            &reports,
            &budget,
            true,
            PreparationScope::Diagnostic
        ));
        reports[0]["validated"] = json!(false);
        assert!(!complete_outcome(
            &reports,
            &budget,
            false,
            PreparationScope::Diagnostic
        ));
        reports[0]["validated"] = json!(true);
        reports[0]["invocations"][0]["state"] = json!("failed");
        assert!(!complete_outcome(
            &reports,
            &budget,
            false,
            PreparationScope::Diagnostic
        ));
        reports[0]["invocations"][0]["state"] = json!("returned");
        budget.expire_for_test();
        assert!(budget.check_deadline().is_err());
        assert!(!complete_outcome(
            &reports,
            &budget,
            false,
            PreparationScope::Diagnostic
        ));
    }
}
