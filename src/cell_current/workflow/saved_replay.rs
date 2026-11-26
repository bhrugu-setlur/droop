//! Opt-in offline replay of retained calibration invocations through the
//! production deck, diagnostic, trace, control and refinement checks. It never
//! launches ngspice; the saved archives are outside the repository, so the
//! test is ignored by default and configured by environment variables:
//!
//! - `POWERSCOPE_REPLAY_ATTEMPT`: directory holding `invocations/calibration/`
//! - `POWERSCOPE_REPLAY_NATIVE`: directory of `call-*` (default `<attempt>/native`)
//! - `POWERSCOPE_REPLAY_PROFILE`: profile fixture to evaluate with
//! - `POWERSCOPE_REPLAY_CONDITIONS`: `all` or `event:slew:load,...`
//! - `POWERSCOPE_REPLAY_OUTPUT`: JSON-lines result file
//! - `POWERSCOPE_REPLAY_SUBFEATURE_DIAGNOSTIC=1`: compare old-setting archives
//!   with revision 14 timing; marks every result as a diagnostic override.
//! - `POWERSCOPE_REPLAY_CHARGE_OVERRIDE=<coulombs>`: expect this uniform charge
//!   tolerance at every level (charge-sweep diagnostics); recorded per result.
//! - `POWERSCOPE_REPLAY_EDF_SWITCHING_CHARGE=<coulombs>`: test-only EDF
//!   switching floor for the role profile; controls stay fixed, results labeled.
//! - `POWERSCOPE_REPLAY_GUARD_OVERRIDE=<seconds>`: render and verify alternate
//!   auxiliary corner spacing in test-only pilots; recorded per result.
//! - `POWERSCOPE_REPLAY_INTEGRATION_OVERRIDE=backward_euler|trapezoidal`:
//!   test-only method/order selection, verified against runtime diagnostics.
//! - `POWERSCOPE_REPLAY_SOLVER_OVERRIDE=klu`: exact alternate solver decks and
//!   KLU runtime banner required; diagnostic results explicitly labeled.
//! - `POWERSCOPE_REPLAY_INPUTS`: manifest fixture (default: the 3 x 3
//!   calibration manifest). With the 7 x 7 manifest, a 3 x 3 archive is read at
//!   the shared coordinates only: fine indices 0, 3, 6 map to archive 0, 1, 2
//!   and every other fine condition is reported as not run.
//! - `POWERSCOPE_REPLAY_ARCHIVE_GRID=same`: the saved diagnostic uses the same
//!   grid as the selected manifest; do not remap its indices to a legacy grid.
//! - `POWERSCOPE_REPLAY_DETAILED_DIAGNOSTIC=1`: inspect all three independent
//!   signatures and raw pair differences without changing validation.
//! - `POWERSCOPE_REPLAY_FINITE_CORNER_PROTOTYPE=1`: test-only raw-preserving
//!   finite-corner classification; explicitly labeled, never official evidence.
//!
//! - `POWERSCOPE_REPLAY_RELATIVE_OVERRIDE=1e-6`: fixed diagnostic relative
//!   tolerance for approved calibration diagnostics; labeled in every row.
//!
//! - `POWERSCOPE_REPLAY_PREPARED_ROW_CHECK=1`: compare compact calibration
//!   rows and retained diagnostics with the original dense checked references.
//! - `POWERSCOPE_REPLAY_SCALED_PRECISION=1`: score each validated reference
//!   under the frozen fixed acceptance precision ceilings and the proposed
//!   per-condition scaled ceilings; validation itself is unchanged.
//!
//! A saved deck must render byte-identically under the chosen profile, or the
//! condition is reported as not replayable rather than judged.

use super::{
    parse_native_diagnostic_with_format, render_checked_deck, EffectiveSettingsEvidence,
    NativeDiagnosticFormat, RunContext,
};
use crate::cell_current::{events, parse_inputs, parse_profile, CaseKind, Trace};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, io::Write, path::PathBuf};

const ROLES: [(CaseKind, &str); 3] = [
    (CaseKind::Calibration, "calibration"),
    (
        CaseKind::CalibrationInitialControl,
        "calibration_initial_control",
    ),
    (
        CaseKind::CalibrationFinalControl,
        "calibration_final_control",
    ),
];

fn hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn integration_override() -> Option<crate::cell_current::process::replay_integration_override::Reset>
{
    std::env::var("POWERSCOPE_REPLAY_INTEGRATION_OVERRIDE")
        .ok()
        .map(|value| {
            let order = match value.as_str() {
                "backward_euler" => 1,
                "trapezoidal" => 2,
                _ => panic!("unsupported diagnostic integration method"),
            };
            crate::cell_current::process::replay_integration_override::enable(order)
        })
}

fn solver_override() -> Option<crate::cell_current::deck::replay_klu_override::Reset> {
    std::env::var("POWERSCOPE_REPLAY_SOLVER_OVERRIDE")
        .ok()
        .map(|value| {
            assert_eq!(value, "klu", "unsupported diagnostic solver override");
            crate::cell_current::deck::replay_klu_override::enable()
        })
}

fn solver_banner_matches(stdout: &[u8]) -> bool {
    !crate::cell_current::deck::replay_klu_override::get()
        || String::from_utf8_lossy(stdout)
            .lines()
            .any(|line| line.trim() == "Using KLU as Direct Linear Solver")
}

#[test]
fn saved_replay_klu_requires_runtime_solver_evidence() {
    let sparse = b"Using SPARSE 1.3 as Direct Linear Solver\n";
    assert!(solver_banner_matches(sparse));
    {
        let _reset = crate::cell_current::deck::replay_klu_override::enable();
        assert!(!solver_banner_matches(sparse));
        assert!(!solver_banner_matches(b""));
        assert!(solver_banner_matches(
            b"Using KLU as Direct Linear Solver\n"
        ));
    }
    assert!(solver_banner_matches(sparse));
}

fn guard_override() -> Option<crate::cell_current::deck::replay_guard_override::Reset> {
    std::env::var("POWERSCOPE_REPLAY_GUARD_OVERRIDE")
        .ok()
        .map(|value| {
            crate::cell_current::deck::replay_guard_override::enable(value.parse().unwrap())
        })
}

fn edf_switching_charge_override(
) -> Option<crate::cell_current::process::replay_edf_switching_charge_override::Reset> {
    std::env::var("POWERSCOPE_REPLAY_EDF_SWITCHING_CHARGE")
        .ok()
        .map(|value| {
            assert!(std::env::var("POWERSCOPE_REPLAY_CHARGE_OVERRIDE").is_err());
            crate::cell_current::process::replay_edf_switching_charge_override::enable(
                value.parse().unwrap(),
            )
        })
}

#[test]
fn edf_switching_charge_diagnostic_is_scoped_to_cell_role_and_thread() {
    use crate::cell_current::{process, Cell};
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let profile = parse_profile(include_bytes!(
        "../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-edf-role-fast-provisional.json"
    ), &inputs).unwrap();
    let legacy = parse_profile(include_bytes!(
        "../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json"
    ), &inputs).unwrap();
    for cell in Cell::ALL {
        for (kind, _) in ROLES {
            for level in 0..3 {
                let before = process::calibration_precision_for_invocation(
                    &profile,
                    level,
                    Some(cell),
                    Some(kind),
                )
                .unwrap()
                .unwrap();
                {
                    let _reset = process::replay_edf_switching_charge_override::enable(2.5e-22);
                    let mut expected = before;
                    if cell == Cell::Edfxtp1 && kind == CaseKind::Calibration {
                        expected.0 = 2.5e-22;
                    }
                    assert_eq!(
                        process::calibration_precision_for_invocation(
                            &profile,
                            level,
                            Some(cell),
                            Some(kind),
                        )
                        .unwrap(),
                        Some(expected)
                    );
                    assert_eq!(
                        process::calibration_precision_for_invocation(
                            &legacy,
                            level,
                            Some(Cell::Edfxtp1),
                            Some(kind),
                        )
                        .unwrap()
                        .unwrap()
                        .0,
                        2e-22
                    );
                    assert_eq!(
                        std::thread::spawn(process::replay_edf_switching_charge_override::get)
                            .join()
                            .unwrap(),
                        None
                    );
                    {
                        let _nested = process::replay_edf_switching_charge_override::enable(3e-22);
                        assert_eq!(
                            process::replay_edf_switching_charge_override::get(),
                            Some(3e-22)
                        );
                    }
                    assert_eq!(
                        process::replay_edf_switching_charge_override::get(),
                        Some(2.5e-22)
                    );
                    assert!(process::calibration_precision_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        None,
                    )
                    .is_err());
                }
                assert_eq!(process::replay_edf_switching_charge_override::get(), None);
            }
        }
    }
    for value in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e-20] {
        assert!(std::panic::catch_unwind(
            || process::replay_edf_switching_charge_override::enable(value)
        )
        .is_err());
    }
}

fn voltage_override() -> Option<crate::cell_current::process::replay_voltage_override::Reset> {
    std::env::var("POWERSCOPE_REPLAY_VOLTAGE_SCALE")
        .ok()
        .map(|value| {
            crate::cell_current::process::replay_voltage_override::enable(value.parse().unwrap())
        })
}

#[test]
fn charge_diagnostic_supersedes_fixed_cells_without_changing_other_precision() {
    use crate::cell_current::process::{calibration_precision_for_cell, replay_charge_override};
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let profile = parse_profile(
        include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json"),
        &inputs,
    )
    .unwrap();
    for cell in crate::cell_current::Cell::ALL {
        for level in 0..3 {
            let before = calibration_precision_for_cell(&profile, level, Some(cell)).unwrap();
            // The legacy replay override lasts for its test thread. Isolate it
            // here so the regression cannot change another test's settings.
            std::thread::scope(|scope| {
                scope
                    .spawn(|| {
                        replay_charge_override::enable(4e-22);
                        let mut expected = before;
                        expected.0 = 4e-22;
                        assert_eq!(
                            calibration_precision_for_cell(&profile, level, Some(cell)),
                            Some(expected)
                        );
                    })
                    .join()
                    .unwrap();
            });
            assert_eq!(replay_charge_override::get(), None);
            assert_eq!(
                calibration_precision_for_cell(&profile, level, Some(cell)),
                Some(before)
            );
        }
    }
}

#[test]
fn voltage_refinement_diagnostic_changes_only_voltage_and_resets() {
    use crate::cell_current::process::{calibration_precision_for_cell, replay_voltage_override};
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let profile = parse_profile(
        include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-mux-timing-fast-provisional.json"),
        &inputs,
    )
    .unwrap();
    for cell in crate::cell_current::Cell::ALL {
        for level in 0..3 {
            let before = calibration_precision_for_cell(&profile, level, Some(cell)).unwrap();
            {
                let _reset = replay_voltage_override::enable(0.5);
                let mut expected = before;
                expected.1 *= 0.5;
                assert_eq!(
                    calibration_precision_for_cell(&profile, level, Some(cell)),
                    Some(expected)
                );
                assert_eq!(
                    std::thread::spawn(replay_voltage_override::get)
                        .join()
                        .unwrap(),
                    None
                );
                {
                    let _nested = replay_voltage_override::enable(0.25);
                    assert_eq!(replay_voltage_override::get(), Some(0.25));
                }
                assert_eq!(replay_voltage_override::get(), Some(0.5));
            }
            assert_eq!(replay_voltage_override::get(), None);
            assert_eq!(
                calibration_precision_for_cell(&profile, level, Some(cell)),
                Some(before)
            );
        }
    }
    assert!(std::panic::catch_unwind(|| replay_voltage_override::enable(1.0)).is_err());
}

fn iteration_override() -> Option<crate::cell_current::process::replay_iteration_override::Reset> {
    std::env::var("POWERSCOPE_REPLAY_ITERATION_OVERRIDE")
        .ok()
        .map(|value| {
            assert!(matches!(value.as_str(), "100000" | "200000" | "1000000"));
            crate::cell_current::process::replay_iteration_override::enable_limit(
                value.parse().unwrap(),
            )
        })
}

fn relative_override() -> Option<crate::cell_current::process::replay_relative_override::Reset> {
    std::env::var("POWERSCOPE_REPLAY_RELATIVE_OVERRIDE")
        .ok()
        .map(|value| {
            assert_eq!(
                value, "1e-6",
                "only the approved relative tolerance is supported"
            );
            crate::cell_current::process::replay_relative_override::enable()
        })
}

fn check_relative_profile(profile: &crate::cell_current::ReferenceProfile) {
    if crate::cell_current::process::replay_relative_override::get().is_some() {
        assert_eq!(
            profile.profile_sha256().as_str(),
            crate::cell_current::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
        );
    }
}

// Legacy replay maps only shared coordinates; a diagnostic made on the selected
// grid must retain its own indices instead. Neither mode invents missing traces.
fn replay_archive_index(index: u8, axis_len: usize, same_grid: bool) -> Option<u8> {
    if usize::from(index) >= axis_len {
        return None;
    }
    let stride = if same_grid { 1 } else { (axis_len - 1) / 2 };
    (usize::from(index) % stride == 0).then(|| (usize::from(index) / stride) as u8)
}

#[test]
fn saved_replay_distinguishes_same_grid_from_legacy_coordinates() {
    for index in 0..7 {
        assert_eq!(replay_archive_index(index, 7, true), Some(index));
        assert_eq!(
            replay_archive_index(index, 7, false),
            if index % 3 == 0 {
                Some(index / 3)
            } else {
                None
            }
        );
    }
    for index in 0..3 {
        assert_eq!(replay_archive_index(index, 3, false), Some(index));
    }
    assert_eq!(replay_archive_index(7, 7, true), None);
    assert_eq!(replay_archive_index(3, 3, false), None);
}

/// Export canonical decks only: this ignored diagnostic never launches a child.
/// The selected 12 new calibration coordinates and output root are supplied by
/// the separately authorized pilot; all three roles and levels are mandatory.
#[test]
#[ignore = "exports decks for an explicitly budgeted local calibration pilot"]
fn export_fine_grid_pilot_decks() {
    export_pilot_decks(12);
}

#[test]
#[ignore = "exports the explicitly approved seven-condition relative-tolerance pilot"]
fn export_relative_tolerance_pilot_decks() {
    assert_eq!(
        std::env::var("POWERSCOPE_REPLAY_RELATIVE_OVERRIDE").as_deref(),
        Ok("1e-6")
    );
    export_pilot_decks(7);
}

// The complete remaining failure set after the seven-case guard40fs pilot.
// Fixed calibration coordinates prevent this diagnostic from selecting held-out data.
const REMAINING_FAILURES: [(u16, u8, u8); 19] = [
    (13, 0, 1),
    (21, 0, 2),
    (27, 2, 5),
    (34, 0, 2),
    (34, 0, 3),
    (34, 1, 0),
    (34, 1, 3),
    (34, 2, 0),
    (35, 0, 4),
    (35, 2, 0),
    (47, 3, 0),
    (50, 0, 3),
    (50, 0, 4),
    (50, 4, 2),
    (62, 1, 1),
    (64, 0, 5),
    (70, 2, 2),
    (71, 1, 5),
    (71, 2, 6),
];

#[test]
#[ignore = "exports only the approved 19 remaining calibration failures"]
fn export_remaining_failure_pilot_decks() {
    assert_eq!(
        std::env::var("POWERSCOPE_REPLAY_RELATIVE_OVERRIDE").as_deref(),
        Ok("1e-6")
    );
    assert_eq!(
        std::env::var("POWERSCOPE_REPLAY_GUARD_OVERRIDE").as_deref(),
        Ok("4e-14")
    );
    export_pilot_decks(19);
}

#[test]
fn remaining_failure_decks_preserve_non_source_settings_and_reset() {
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let profile = parse_profile(include_bytes!(
        "../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-guard20fs-provisional.json"
    ), &inputs).unwrap();
    let mut count = 0;
    for (kind, _) in ROLES {
        for case in events::cases(&inputs, kind).unwrap() {
            if !REMAINING_FAILURES.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )) {
                continue;
            }
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let after = {
                    let _relative =
                        crate::cell_current::process::replay_relative_override::enable();
                    let _guard = crate::cell_current::deck::replay_guard_override::enable(4e-14);
                    render_checked_deck(&inputs, &profile, &case, level).unwrap()
                };
                let before_text = std::str::from_utf8(before.bytes()).unwrap();
                let after_text = std::str::from_utf8(after.bytes()).unwrap();
                let normalize = |text: &str| {
                    text.lines()
                        .filter(|line| !line.starts_with("V_IN_"))
                        .map(|line| {
                            line.split_whitespace()
                                .map(|token| {
                                    if token.starts_with("reltol=") {
                                        "reltol=DIAGNOSTIC"
                                    } else {
                                        token
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .collect::<Vec<_>>()
                };
                assert_eq!(normalize(before_text), normalize(after_text));
                let restored = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                assert_eq!(before.bytes(), restored.bytes());
                count += 1;
            }
        }
    }
    assert_eq!(count, 171);
}

// Fixed recovery regression set: all 74 failed attempt-41 conditions, every
// event at the calibration center, and the earlier pilot regression 75/0/2.
const RECOVERY_SCREEN: [(u16, u8, u8); 159] = [
    (0, 3, 3),
    (1, 3, 3),
    (2, 3, 3),
    (3, 3, 3),
    (4, 3, 3),
    (5, 3, 3),
    (6, 3, 3),
    (7, 3, 3),
    (8, 3, 3),
    (9, 3, 3),
    (10, 3, 3),
    (11, 3, 3),
    (12, 1, 0),
    (12, 3, 3),
    (13, 0, 1),
    (13, 3, 3),
    (14, 3, 3),
    (15, 3, 3),
    (16, 3, 3),
    (17, 3, 3),
    (18, 3, 3),
    (19, 3, 3),
    (20, 3, 3),
    (21, 0, 2),
    (21, 3, 3),
    (22, 3, 3),
    (23, 3, 3),
    (24, 3, 3),
    (25, 3, 3),
    (26, 1, 0),
    (26, 1, 1),
    (26, 1, 2),
    (26, 1, 3),
    (26, 1, 4),
    (26, 1, 5),
    (26, 1, 6),
    (26, 3, 3),
    (27, 1, 0),
    (27, 1, 1),
    (27, 1, 2),
    (27, 1, 3),
    (27, 1, 4),
    (27, 1, 5),
    (27, 1, 6),
    (27, 2, 5),
    (27, 3, 3),
    (28, 1, 0),
    (28, 1, 1),
    (28, 1, 2),
    (28, 1, 3),
    (28, 1, 4),
    (28, 1, 5),
    (28, 1, 6),
    (28, 3, 3),
    (29, 1, 0),
    (29, 1, 1),
    (29, 1, 2),
    (29, 1, 3),
    (29, 1, 4),
    (29, 1, 5),
    (29, 1, 6),
    (29, 3, 3),
    (30, 1, 0),
    (30, 1, 1),
    (30, 1, 2),
    (30, 1, 3),
    (30, 1, 4),
    (30, 1, 5),
    (30, 1, 6),
    (30, 3, 3),
    (31, 1, 0),
    (31, 1, 1),
    (31, 1, 2),
    (31, 1, 3),
    (31, 1, 4),
    (31, 1, 5),
    (31, 1, 6),
    (31, 3, 3),
    (32, 3, 0),
    (32, 3, 3),
    (33, 3, 3),
    (34, 0, 2),
    (34, 0, 3),
    (34, 1, 0),
    (34, 1, 3),
    (34, 2, 0),
    (34, 3, 3),
    (35, 0, 3),
    (35, 0, 4),
    (35, 2, 0),
    (35, 3, 3),
    (36, 3, 3),
    (37, 3, 3),
    (38, 3, 3),
    (39, 3, 3),
    (40, 3, 3),
    (41, 3, 3),
    (42, 3, 3),
    (43, 3, 3),
    (44, 3, 3),
    (45, 3, 3),
    (46, 3, 3),
    (47, 3, 0),
    (47, 3, 3),
    (48, 3, 3),
    (49, 3, 3),
    (50, 0, 3),
    (50, 0, 4),
    (50, 3, 3),
    (50, 4, 2),
    (51, 3, 3),
    (52, 3, 3),
    (53, 3, 3),
    (54, 3, 3),
    (55, 3, 3),
    (56, 3, 3),
    (57, 3, 3),
    (58, 3, 3),
    (59, 3, 3),
    (60, 3, 3),
    (61, 3, 3),
    (62, 1, 1),
    (62, 3, 3),
    (63, 3, 3),
    (64, 0, 5),
    (64, 3, 3),
    (65, 3, 3),
    (66, 3, 3),
    (67, 3, 3),
    (68, 3, 3),
    (69, 3, 3),
    (70, 2, 2),
    (70, 3, 3),
    (71, 1, 5),
    (71, 2, 6),
    (71, 3, 3),
    (72, 3, 3),
    (73, 3, 3),
    (74, 3, 3),
    (75, 0, 1),
    (75, 0, 2),
    (75, 0, 6),
    (75, 3, 3),
    (76, 3, 3),
    (77, 3, 3),
    (78, 3, 3),
    (78, 4, 0),
    (79, 3, 3),
    (80, 3, 3),
    (81, 3, 3),
    (82, 3, 3),
    (82, 4, 0),
    (82, 4, 1),
    (82, 4, 2),
    (82, 4, 3),
    (82, 4, 4),
    (82, 4, 5),
    (82, 4, 6),
    (83, 3, 3),
];

#[test]
fn full_nand_screen_covers_the_manifest_calibration_grid() {
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let expected: std::collections::BTreeSet<_> = events::cases(&inputs, CaseKind::Calibration)
        .unwrap()
        .into_iter()
        .filter(|case| {
            inputs
                .events()
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap()
                .cell()
                == crate::cell_current::Cell::Nand2_1
        })
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    let selected = full_nand_screen();
    assert_eq!(selected.len(), 392);
    assert_eq!(
        selected
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        expected
    );
    // Check the newly failed point and all five earlier native failures first.
    assert_eq!(
        &selected[..6],
        &[
            (2, 1, 3),
            (2, 3, 3),
            (5, 1, 1),
            (5, 1, 3),
            (5, 2, 2),
            (5, 4, 6)
        ]
    );
}

// The prior native failures lead the fixed screen; every NAND calibration
// coordinate follows exactly once. No held-out references are exported.
fn full_nand_screen() -> Vec<(u16, u8, u8)> {
    let mut selected = vec![
        (2, 1, 3),
        (2, 3, 3),
        (5, 1, 1),
        (5, 1, 3),
        (5, 2, 2),
        (5, 4, 6),
    ];
    for event in 2..10 {
        for slew in 0..7 {
            for load in 0..7 {
                selected.push((event, slew, load));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    selected.retain(|key| seen.insert(*key));
    selected
}

#[test]
#[ignore = "exports all NAND calibration coordinates; never runs ngspice"]
fn export_full_nand_screen_decks() {
    export_pilot_decks(392);
}

// The approved expansion preserves the prior screen and covers every calibration
// slew/load pair for the two event classes with newly observed native failures.
fn expanded_recovery_screen() -> Vec<(u16, u8, u8)> {
    let mut selected = RECOVERY_SCREEN.to_vec();
    for event in [1, 5] {
        for slew in 0..7 {
            for load in 0..7 {
                selected.push((event, slew, load));
            }
        }
    }
    selected.sort_unstable();
    selected.dedup();
    selected
}

// Controls do not depend on slew. The fastest-slew plane covers every load
// and preparation class; retain all earlier flip-flop curve regression points.
fn edf_control_recovery_screen() -> Vec<(u16, u8, u8)> {
    let mut selected: Vec<_> = expanded_recovery_screen()
        .into_iter()
        .filter(|key| key.0 >= 36)
        .collect();
    for event in 36..84 {
        for load in 0..7 {
            selected.push((event, 0, load));
        }
    }
    selected.sort_unstable();
    selected.dedup();
    selected
}

#[test]
#[ignore = "exports flip-flop control coverage and earlier regressions; never runs ngspice"]
fn export_edf_control_recovery_screen_decks() {
    export_pilot_decks(398);
}

fn long_preparation_qualification_conditions() -> Vec<(u16, u8, u8)> {
    let mut selected = edf_control_recovery_screen();
    for event in 0..84 {
        for (slew, load) in [(0, 0), (0, 6), (6, 0), (6, 6), (3, 3)] {
            selected.push((event, slew, load));
        }
    }
    for event in [17, 25, 33, 35, 45, 57] {
        for load in [2, 3, 4, 6] {
            selected.push((event, 0, load));
        }
    }
    selected.sort_unstable();
    selected.dedup();
    selected
}

#[test]
fn long_preparation_qualification_inventory_matches_frozen_union() {
    let bytes = include_bytes!(
        "../../../fixtures/cell-current/long-preparation-qualification-conditions.json"
    );
    assert_eq!(
        hex(bytes),
        "32cc1aee39f67a79ab9b9cfeaca8f9bf2725fb9915aa9b87eac5eeb705f089e1"
    );
    let frozen: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    let selected = long_preparation_qualification_conditions();
    assert_eq!(selected.len(), 686);
    assert_eq!(
        frozen["conditions"],
        serde_json::to_value(selected).unwrap()
    );
    assert_eq!(frozen["requested_invocations"], 686 * 9);
    assert_eq!(
        frozen["profile_sha256"],
        crate::cell_current::process::CALIBRATION_LONG_PREPARATION_PROFILE_SHA256
    );
}

#[test]
#[ignore = "exports the frozen longer-preparation qualification; never runs ngspice"]
fn export_long_preparation_qualification_decks() {
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("POWERSCOPE_REPLAY_")) {
        assert!(
            matches!(
                name.as_str(),
                "POWERSCOPE_REPLAY_INPUTS"
                    | "POWERSCOPE_REPLAY_PROFILE"
                    | "POWERSCOPE_REPLAY_CONDITIONS"
            ),
            "longer-preparation qualification forbids replay overrides"
        );
    }
    export_pilot_decks(686);
}

#[test]
#[ignore = "exports the frozen 690-condition source-point qualification; never runs ngspice"]
fn export_source_point_qualification_decks() {
    reject_precision_export_overrides();
    export_pilot_decks(690);
}

#[test]
#[ignore = "exports the fixed one-case precision probe; never runs ngspice"]
fn export_long_preparation_precision_probe_decks() {
    reject_precision_export_overrides();
    export_pilot_decks(1);
}

#[test]
#[ignore = "exports the full exact precision candidate; never runs ngspice"]
fn export_long_preparation_precision_calibration_decks() {
    reject_precision_export_overrides();
    export_pilot_decks(4116);
}

#[test]
#[ignore = "exports approved four-condition recovery arm; never runs ngspice"]
fn export_bounded_recovery_diagnostic_decks() {
    reject_precision_export_overrides();
    export_pilot_decks(4);
}

#[test]
#[ignore = "exports the approved fixed five-case probe; never runs ngspice"]
fn export_five_case_probe_decks() {
    reject_precision_export_overrides();
    export_pilot_decks(5);
}

fn reject_precision_export_overrides() {
    for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("POWERSCOPE_REPLAY_")) {
        assert!(
            matches!(
                name.as_str(),
                "POWERSCOPE_REPLAY_INPUTS"
                    | "POWERSCOPE_REPLAY_PROFILE"
                    | "POWERSCOPE_REPLAY_CONDITIONS"
            ),
            "precision export forbids replay overrides"
        );
    }
}

#[test]
fn edf_control_recovery_screen_covers_all_control_decks() {
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let profile = parse_profile(
        include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json"),
        &inputs,
    )
    .unwrap();
    let selected = edf_control_recovery_screen();
    assert_eq!(selected.len(), 398);
    assert!(selected.contains(&(37, 0, 0)));
    assert!(selected.contains(&(71, 2, 6)));
    for (kind, _) in &ROLES[1..] {
        let mut all = std::collections::BTreeSet::new();
        let mut covered = std::collections::BTreeSet::new();
        for case in events::cases(&inputs, *kind).unwrap() {
            let key = (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            );
            if key.0 < 36 {
                continue;
            }
            for level in 0..3 {
                let deck = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let digest = hex(deck.bytes());
                all.insert(digest.clone());
                if selected.binary_search(&key).is_ok() {
                    covered.insert(digest);
                }
            }
        }
        assert_eq!(covered, all);
    }
}

#[test]
#[ignore = "exports the approved expanded calibration screen; never runs ngspice"]
fn export_expanded_recovery_screen_decks() {
    export_pilot_decks(255);
}

#[test]
fn expanded_recovery_screen_matches_approved_selection() {
    let selected = expanded_recovery_screen();
    assert_eq!(selected.len(), 255);
    assert_eq!(
        hex(&serde_json::to_vec(&selected).unwrap()),
        "f9dea6e8e63c227ac25a594cad232d7ad46f93ecf8805c8b9388dc13dc2a61b9"
    );
    assert!(RECOVERY_SCREEN.iter().all(|key| selected.contains(key)));
    for event in [1, 5] {
        for slew in 0..7 {
            for load in 0..7 {
                assert!(selected.contains(&(event, slew, load)));
            }
        }
    }
    assert_eq!(
        selected
            .iter()
            .filter(|key| !RECOVERY_SCREEN.contains(key))
            .count(),
        96
    );
}

#[test]
#[ignore = "exports the fixed calibration-only recovery screen; never runs ngspice"]
fn export_recovery_screen_decks() {
    export_pilot_decks(159);
}

// Attempt 46's two clock-buffer failures lead; every clock-buffer calibration
// coordinate (events 34 and 35) follows exactly once.
fn clkbuf_screen() -> Vec<(u16, u8, u8)> {
    let mut selected = vec![(34, 2, 6), (34, 2, 2)];
    for event in [34, 35] {
        for slew in 0..7 {
            for load in 0..7 {
                selected.push((event, slew, load));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    selected.retain(|key| seen.insert(*key));
    selected
}

#[test]
#[ignore = "exports every clock-buffer calibration coordinate; never runs ngspice"]
fn export_clkbuf_screen_decks() {
    export_pilot_decks(98);
}

const FULL51_FAILURES: [(u16, u8, u8); 5] =
    [(13, 0, 1), (34, 1, 3), (34, 1, 6), (47, 6, 4), (71, 1, 1)];

// This exporter can prepare a proposal, but cannot admit or launch native work.
fn full51_failure_export_scope_allowed(
    input_hash: &str,
    profile_hash: &str,
    coordinates: &[(u16, u8, u8)],
    voltage_scale: Option<f64>,
    other_overrides: bool,
) -> bool {
    input_hash == "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd"
        && profile_hash == "2e10a1cc78a4275e989b43731126056309300610e4cfd6340c2d2b41d97c3637"
        && coordinates == FULL51_FAILURES
        && matches!(voltage_scale, None | Some(0.5))
        && !other_overrides
}

#[test]
fn full51_failure_export_refuses_changed_identity_scope_or_settings() {
    let allowed = |input, profile, coordinates: &[_], scale, other| {
        full51_failure_export_scope_allowed(input, profile, coordinates, scale, other)
    };
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let parsed = parse_profile(
        include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-source-point-quarter-provisional.json"),
        &inputs,
    )
    .unwrap();
    let input = parsed.input_manifest_sha256().as_str();
    let profile = parsed.profile_sha256().as_str();
    assert!(allowed(input, profile, &FULL51_FAILURES, None, false));
    assert!(allowed(input, profile, &FULL51_FAILURES, Some(0.5), false));
    assert!(!allowed("changed", profile, &FULL51_FAILURES, None, false));
    assert!(!allowed(input, "changed", &FULL51_FAILURES, None, false));
    // The inherited execution-policy selector is not this profile's identity.
    assert!(!allowed(
        input,
        parsed.policy_sha256(),
        &FULL51_FAILURES,
        None,
        false
    ));
    assert!(!allowed(input, profile, &FULL51_FAILURES[..4], None, false));
    let mut reordered = FULL51_FAILURES;
    reordered.swap(0, 1);
    assert!(!allowed(input, profile, &reordered, None, false));
    assert!(!allowed(
        input,
        profile,
        &FULL51_FAILURES,
        Some(0.25),
        false
    ));
    assert!(!allowed(input, profile, &FULL51_FAILURES, Some(0.5), true));
}

#[test]
#[ignore = "exports the two fixed full51 precision proposals; never runs ngspice"]
fn export_full51_failed_precision_decks() {
    export_pilot_decks_with_full51_scope(5, true);
}

fn export_pilot_decks(count: usize) {
    export_pilot_decks_with_full51_scope(count, false);
}

fn export_pilot_decks_with_full51_scope(count: usize, full51: bool) {
    let _edf_switching_charge = edf_switching_charge_override();
    let _voltage_override = voltage_override();
    assert!(matches!(
        count,
        1 | 4 | 5 | 7 | 12 | 19 | 98 | 159 | 255 | 392 | 398 | 686 | 690 | 4116
    ));
    let _relative_override = relative_override();
    let _iteration_override = iteration_override();
    let _guard_override = guard_override();
    let _solver_override = solver_override();
    let _integration_override = integration_override();
    if let Ok(value) = std::env::var("POWERSCOPE_REPLAY_CHARGE_OVERRIDE") {
        crate::cell_current::process::replay_charge_override::enable(value.parse().unwrap());
    }
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let inputs =
        parse_inputs(&fs::read(root.join(env("POWERSCOPE_REPLAY_INPUTS"))).unwrap()).unwrap();
    let profile = parse_profile(
        &fs::read(root.join(env("POWERSCOPE_REPLAY_PROFILE"))).unwrap(),
        &inputs,
    )
    .unwrap();
    check_relative_profile(&profile);
    if crate::cell_current::process::replay_edf_switching_charge_override::get().is_some() {
        assert!(crate::cell_current::process::calibration_role_policy(
            &profile
        ));
    }
    assert_eq!(inputs.calibration_grid().square_axis_len(), Some(7));
    let selected = env("POWERSCOPE_REPLAY_CONDITIONS");
    let wanted: Vec<(u16, u8, u8)> = selected
        .split(',')
        .map(|item| {
            let values: Vec<u16> = item.split(':').map(|v| v.parse().unwrap()).collect();
            assert_eq!(values.len(), 3);
            assert!(values[0] < 84 && values[1] < 7 && values[2] < 7);
            if count == 12 {
                assert!(
                    values[1] % 3 != 0 || values[2] % 3 != 0,
                    "pilot points must be new"
                );
            }
            (values[0], values[1] as u8, values[2] as u8)
        })
        .collect();
    if count == 4 {
        assert!(profile.recovery_arm().is_some());
        assert_eq!(wanted, crate::cell_current::recovery::COORDINATES);
    }
    if count == 5 {
        if full51 {
            let other_overrides = crate::cell_current::process::replay_charge_override::get()
                .is_some()
                || crate::cell_current::process::replay_edf_switching_charge_override::get()
                    .is_some()
                || crate::cell_current::process::replay_relative_override::get().is_some()
                || crate::cell_current::process::replay_iteration_override::get().is_some()
                || crate::cell_current::deck::replay_guard_override::get().is_some()
                || crate::cell_current::deck::replay_klu_override::get()
                || crate::cell_current::process::replay_integration_override::get().is_some();
            assert!(full51_failure_export_scope_allowed(
                profile.input_manifest_sha256().as_str(),
                profile.profile_sha256().as_str(),
                &wanted,
                crate::cell_current::process::replay_voltage_override::get(),
                other_overrides,
            ));
        } else {
            assert!(profile.five_case_probe());
            assert_eq!(wanted, crate::cell_current::recovery::FIVE_CASE_COORDINATES);
        }
    }
    if count == 686 {
        assert!(profile.long_preparation_calibration());
        assert_eq!(wanted, long_preparation_qualification_conditions());
    }
    if count == 690 {
        assert!(profile.source_point_calibration());
        let mut expected = long_preparation_qualification_conditions();
        expected.extend(crate::cell_current::recovery::COORDINATES);
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(wanted, expected);
    }
    if count == 1 {
        assert!(profile.edf_switching_precision());
        assert_eq!(
            wanted,
            if profile.nand_baseline_calibration() {
                vec![(2, 2, 4)]
            } else {
                vec![(47, 0, 3)]
            }
        );
    }
    if count == 4116 {
        assert!(profile.edf_switching_precision());
        let expected: Vec<_> = (0..84)
            .flat_map(|event| {
                (0..7).flat_map(move |slew| (0..7).map(move |load| (event, slew, load)))
            })
            .collect();
        assert_eq!(wanted, expected);
    }
    if count == 7 {
        assert_eq!(
            wanted,
            vec![
                (75, 0, 1),
                (35, 0, 3),
                (75, 0, 6),
                (32, 3, 0),
                (12, 1, 0),
                (27, 1, 0),
                (75, 0, 2)
            ]
        );
    }
    if count == 19 {
        assert_eq!(wanted, REMAINING_FAILURES);
    }
    if count == 159 {
        assert_eq!(wanted, RECOVERY_SCREEN);
    }
    if count == 255 {
        assert_eq!(wanted, expanded_recovery_screen());
    }
    if count == 392 {
        assert_eq!(wanted, full_nand_screen());
    }
    if count == 398 {
        assert_eq!(wanted, edf_control_recovery_screen());
    }
    if count == 98 {
        assert_eq!(wanted, clkbuf_screen());
    }
    assert_eq!(wanted.len(), count);
    assert_eq!(
        wanted
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        count
    );
    let all: Vec<Vec<_>> = ROLES
        .iter()
        .map(|(kind, _)| events::cases(&inputs, *kind).unwrap())
        .collect();
    let output = PathBuf::from(env("POWERSCOPE_PILOT_EXPORT"));
    fs::create_dir(&output).unwrap();
    let mut rows = Vec::new();
    for (event, slew, load) in wanted {
        for (role, (_, name)) in ROLES.iter().enumerate() {
            let case = all[role]
                .iter()
                .find(|c| {
                    c.id().event().get() == event
                        && c.id().slew_index() == slew
                        && c.id().load_index() == load
                })
                .unwrap();
            for level in 0..3 {
                let rendered = render_checked_deck(&inputs, &profile, case, level).unwrap();
                let directory = format!("native/call-{:04}", rows.len());
                fs::create_dir_all(output.join(&directory)).unwrap();
                fs::write(output.join(&directory).join("deck.cir"), rendered.bytes()).unwrap();
                rows.push(serde_json::json!({"name": directory, "event": event,
                    "kind": name, "slew": slew, "load": load, "level": level,
                    "slew_s": case.slew_s(), "load_f": case.load_f(),
                    "breakpoint_guard_override_s": crate::cell_current::deck::replay_guard_override::get(),
                    "relative_tolerance_override": crate::cell_current::process::replay_relative_override::get(),
                    "transient_iteration_override": crate::cell_current::process::replay_iteration_override::get(),
                    "charge_override_c": crate::cell_current::process::replay_charge_override::get(),
                    "edf_switching_charge_override_c": crate::cell_current::process::replay_edf_switching_charge_override::get(),
                    "voltage_tolerance_scale": crate::cell_current::process::replay_voltage_override::get(),
                    "matrix_solver_override": crate::cell_current::deck::replay_klu_override::get().then_some("klu"),
                    "integration_order_override": crate::cell_current::process::replay_integration_override::get(),
                    "deck_sha256": hex(rendered.bytes())}));
            }
        }
    }
    assert_eq!(rows.len(), count * 9);
    fs::write(
        output.join("matrix.json"),
        serde_json::to_vec_pretty(&rows).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "reads retained native archives outside the repository"]
fn replay_saved_calibration_conditions() {
    let _edf_switching_charge = edf_switching_charge_override();
    let _voltage_override = voltage_override();
    let _relative_override = relative_override();
    let _iteration_override = iteration_override();
    let _guard_override = guard_override();
    let _solver_override = solver_override();
    let _integration_override = integration_override();
    let finite_corner_prototype =
        std::env::var("POWERSCOPE_REPLAY_FINITE_CORNER_PROTOTYPE").as_deref() == Ok("1");
    let _corner_guard = finite_corner_prototype
        .then(crate::cell_current::discontinuity::finite_corner_prototype::enable);
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let subfeature_diagnostic =
        std::env::var("POWERSCOPE_REPLAY_SUBFEATURE_DIAGNOSTIC").as_deref() == Ok("1");
    if subfeature_diagnostic {
        crate::cell_current::discontinuity::subfeatures::replay_override::enable();
    }
    let charge_override = std::env::var("POWERSCOPE_REPLAY_CHARGE_OVERRIDE")
        .ok()
        .map(|value| value.parse::<f64>().unwrap());
    if let Some(charge) = charge_override {
        crate::cell_current::process::replay_charge_override::enable(charge);
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let attempt = PathBuf::from(env("POWERSCOPE_REPLAY_ATTEMPT"));
    let native = std::env::var("POWERSCOPE_REPLAY_NATIVE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| attempt.join("native"));
    let inputs = parse_inputs(
        &fs::read(root.join(
            std::env::var("POWERSCOPE_REPLAY_INPUTS").unwrap_or_else(|_| {
                "fixtures/cell-current/input-manifest-r2-calibration.json".into()
            }),
        ))
        .unwrap(),
    )
    .unwrap();
    let profile = parse_profile(
        &fs::read(root.join(env("POWERSCOPE_REPLAY_PROFILE"))).unwrap(),
        &inputs,
    )
    .unwrap();
    check_relative_profile(&profile);
    if crate::cell_current::process::replay_edf_switching_charge_override::get().is_some() {
        assert!(crate::cell_current::process::calibration_role_policy(
            &profile
        ));
    }
    let same_grid = match std::env::var("POWERSCOPE_REPLAY_ARCHIVE_GRID").as_deref() {
        Err(_) | Ok("legacy_3x3") => false,
        Ok("same") => true,
        Ok(value) => panic!("unknown replay archive grid: {value}"),
    };
    let archive_index = |index| {
        replay_archive_index(
            index,
            inputs
                .calibration_grid()
                .square_axis_len()
                .expect("saved replays use a square grid"),
            same_grid,
        )
    };
    let mut decks = HashMap::new();
    for entry in fs::read_dir(&native).unwrap() {
        let dir = entry.unwrap().path();
        if dir.join("trace.raw").is_file() {
            decks.insert(hex(&fs::read(dir.join("deck.cir")).unwrap()), dir);
        }
    }
    let all: Vec<Vec<_>> = ROLES
        .iter()
        .map(|(kind, _)| events::cases(&inputs, *kind).unwrap())
        .collect();
    let selected = env("POWERSCOPE_REPLAY_CONDITIONS");
    let wanted: Option<Vec<(u16, u8, u8)>> = (selected != "all").then(|| {
        selected
            .split(',')
            .map(|item| {
                let v: Vec<_> = item.split(':').map(|x| x.parse::<u16>().unwrap()).collect();
                (v[0], v[1] as u8, v[2] as u8)
            })
            .collect()
    });
    let mut output = fs::File::create(env("POWERSCOPE_REPLAY_OUTPUT")).unwrap();
    for event_case in &all[0] {
        let id = event_case.id();
        let key = (
            id.event().get() as u16,
            id.slew_index() as u8,
            id.load_index() as u8,
        );
        if wanted.as_ref().is_some_and(|w| !w.contains(&key)) {
            continue;
        }
        crate::cell_current::discontinuity::replay_diagnostics::take();
        let mut traces: Vec<Option<Trace>> = Vec::new();
        let mut problem = None;
        'roles: for (role, (_, name)) in ROLES.iter().enumerate() {
            let case = all[role]
                .iter()
                .find(|c| {
                    c.id().event() == id.event()
                        && c.id().slew_index() == id.slew_index()
                        && c.id().load_index() == id.load_index()
                })
                .unwrap();
            let (Some(slew), Some(load)) = (archive_index(key.1), archive_index(key.2)) else {
                problem = Some("not run".to_owned());
                break 'roles;
            };
            let dir = attempt.join(format!(
                "invocations/calibration/event-{:02}-{name}-slew-{slew}-load-{load}",
                key.0
            ));
            for level in 0..3usize {
                let record = dir.join(format!("level-{level}.json"));
                let Ok(record) = fs::read(&record) else {
                    problem = Some("not run".to_owned());
                    break 'roles;
                };
                let record: serde_json::Value = serde_json::from_slice(&record).unwrap();
                let deck_sha = record["deck_sha256"].as_str().unwrap().to_owned();
                let rendered = render_checked_deck(&inputs, &profile, case, level).unwrap();
                if hex(rendered.bytes()) != deck_sha {
                    problem = Some("saved deck differs from the profile's deck".to_owned());
                    break 'roles;
                }
                let Some(call) = decks.get(&deck_sha) else {
                    problem = Some("saved trace missing".to_owned());
                    break 'roles;
                };
                let stdout = fs::read(dir.join(format!("level-{level}.stdout.txt"))).unwrap();
                let stderr = fs::read(dir.join(format!("level-{level}.stderr.txt"))).unwrap();
                if !solver_banner_matches(&stdout) {
                    problem = Some(format!(
                        "{name} level {level}: KLU runtime solver not observed"
                    ));
                    break 'roles;
                }
                let parsed = parse_native_diagnostic_with_format(
                    &stdout,
                    &stderr,
                    NativeDiagnosticFormat::for_inputs(&inputs),
                )
                .and_then(|d| {
                    d.r2_direct_source_settings_for_case(&inputs, &profile, case.id(), level)
                })
                .and_then(|direct| {
                    EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs,
                        &profile,
                        level as u8,
                        direct,
                    )
                })
                .and_then(|effective| {
                    RunContext::from_canonical_invocation(
                        rendered.into_invocation(),
                        &inputs,
                        &profile,
                        effective,
                    )
                })
                .and_then(|context| {
                    let raw = fs::read(call.join("trace.raw")).unwrap();
                    crate::cell_current::parse_trace(&raw, case, &profile, &context)
                });
                match parsed {
                    Ok(trace) => traces.push(Some(trace)),
                    Err(error) => {
                        problem = Some(format!("{name} level {level} trace: {error}"));
                        break 'roles;
                    }
                }
            }
        }
        let mut line = serde_json::json!({
            "event": key.0, "slew": key.1, "load": key.2,
        });
        if crate::cell_current::deck::replay_klu_override::get() {
            line["matrix_solver_override"] = "klu".into();
        }
        if subfeature_diagnostic {
            line["comparison_override"] = "revision-14 subfeature timing diagnostic".into();
        }
        if let Some(order) = crate::cell_current::process::replay_integration_override::get() {
            line["integration_order_override"] = order.into();
        }
        if let Some(relative) = crate::cell_current::process::replay_relative_override::get() {
            line["relative_tolerance_override"] = relative.into();
        }
        if finite_corner_prototype {
            line["finite_corner_prototype"] = true.into();
        }
        if let Some(charge) = charge_override {
            line["charge_override_c"] = charge.into();
        }
        if let Some(charge) =
            crate::cell_current::process::replay_edf_switching_charge_override::get()
        {
            line["edf_switching_charge_override_c"] = charge.into();
        }
        if let Some(scale) = crate::cell_current::process::replay_voltage_override::get() {
            line["voltage_tolerance_scale"] = scale.into();
        }
        if let Some(iterations) = crate::cell_current::process::replay_iteration_override::get() {
            line["transient_iteration_override"] = iterations.into();
        }
        if let Some(guard_s) = crate::cell_current::deck::replay_guard_override::get() {
            line["breakpoint_guard_override_s"] = guard_s.into();
        }
        if let Some(problem) = problem {
            line["state"] = "not replayed".into();
            line["reason"] = problem.into();
        } else {
            let traces: Vec<Trace> = traces.into_iter().map(Option::unwrap).collect();
            if std::env::var("POWERSCOPE_REPLAY_DETAILED_DIAGNOSTIC").as_deref() == Ok("1") {
                line["trace_diagnostics"] =
                    crate::cell_current::metrics::saved_trace_diagnostics(&traces[..3], &profile)
                        .unwrap();
            }
            let mut controls = Vec::new();
            let mut failures = Vec::new();
            for level in 0..3 {
                match crate::cell_current::check_controls(
                    &traces[level],
                    &traces[3 + level],
                    &traces[6 + level],
                    &profile,
                ) {
                    Ok(control) => controls.push(control),
                    Err(error) => failures.push(format!("controls level {level}: {error}")),
                }
            }
            if failures.is_empty() {
                let levels = std::array::from_fn(|level| traces[level].clone());
                let controls = controls.try_into().unwrap();
                let (result, checks) = crate::cell_current::metrics::check_refinement_collect(
                    &levels, &controls, &profile,
                );
                failures.extend(checks.into_iter().map(|(check, e)| format!("{check}: {e}")));
                if let Ok(reference) = result {
                    line["event_convergence"] =
                        serde_json::to_value(reference.event_convergence()).unwrap();
                    if std::env::var("POWERSCOPE_REPLAY_SCALED_PRECISION").as_deref() == Ok("1") {
                        line["acceptance_precision"] =
                            crate::cell_current::metrics::proposed_acceptance::calibration_precision_diagnostic(
                                reference.clone(),
                                &levels,
                                &profile,
                            )
                            .unwrap_or_else(|error| serde_json::json!({"error": error.to_string()}));
                    }
                    if std::env::var("POWERSCOPE_REPLAY_PREPARED_ROW_CHECK").as_deref() == Ok("1") {
                        use crate::cell_current::model::{
                            CheckedModelReference, PreparedModelReference,
                        };
                        let expected = reference
                            .model_row(&profile)
                            .expect("saved finest row resamples");
                        let diagnostics = reference.calibration_diagnostics();
                        let finest_points =
                            reference.finest_trace().supply_current_a().points().len();
                        let prepared = PreparedModelReference::new(
                            reference,
                            &inputs,
                            std::sync::Arc::new(profile.clone()),
                        );
                        prepared.validate_identity(&inputs, &profile).unwrap();
                        let actual = prepared.model_row(&profile).unwrap();
                        assert_eq!(
                            actual, expected,
                            "saved native row changed during compaction"
                        );
                        assert_eq!(prepared.diagnostics(), &diagnostics);
                        line["prepared_row_matches_dense_reference"] = true.into();
                        line["finest_current_points"] = finest_points.into();
                        line["prepared_current_points"] =
                            actual.supply_current().points().len().into();
                    }
                }
            }
            line["state"] = if failures.is_empty() {
                "validated"
            } else {
                "invalid"
            }
            .into();
            line["failures"] = failures.into();
            let details = crate::cell_current::discontinuity::replay_diagnostics::take();
            line["smooth_failure_peaks"] = details
                .iter()
                .filter(|d| d.get("maximum_smooth_difference_a").is_some())
                .cloned()
                .collect::<Vec<_>>()
                .into();
            if std::env::var("POWERSCOPE_REPLAY_DETAILED_DIAGNOSTIC").as_deref() == Ok("1") {
                line["comparison_diagnostics"] = details.into();
            }
        }
        writeln!(output, "{line}").unwrap();
    }
}

/// Opt-in: write the calibration interpolation self-check for a published
/// candidate library. `POWERSCOPE_SELF_TEST_ARCHIVE` is the calibration archive
/// holding `summary.json` and `library/`; `POWERSCOPE_SELF_TEST_PROFILE` its profile;
/// `POWERSCOPE_SELF_TEST_OUTPUT` a JSON-lines file.
#[test]
#[ignore = "reads a retained calibration archive outside the repository"]
fn calibration_interpolation_self_test() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let archive = PathBuf::from(env("POWERSCOPE_SELF_TEST_ARCHIVE"));
    let inputs = parse_inputs(
        &fs::read(root.join("fixtures/cell-current/input-manifest-r2-calibration.json")).unwrap(),
    )
    .unwrap();
    let profile = parse_profile(
        &fs::read(root.join(env("POWERSCOPE_SELF_TEST_PROFILE"))).unwrap(),
        &inputs,
    )
    .unwrap();
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    assert_eq!(hex(&bytes), summary["library"]["sha256"].as_str().unwrap());
    let rows = if std::env::var("POWERSCOPE_SELF_TEST_CURVES").as_deref() == Ok("1") {
        crate::cell_current::model::interpolation_self_test::curves(&bytes, &inputs, &profile)
    } else {
        crate::cell_current::model::interpolation_self_test::rows(&bytes, &inputs, &profile)
    }
    .unwrap();
    let mut output = fs::File::create(env("POWERSCOPE_SELF_TEST_OUTPUT")).unwrap();
    for row in rows {
        writeln!(output, "{row}").unwrap();
    }
}

/// Opt-in calibration-only interpolation diagnostics for a published library:
/// `outer_420` for a 3 x 3 library, `closer_420` and `subgrid_2772` for 7 x 7.
/// `POWERSCOPE_DIAGNOSTIC_ARCHIVE` holds `summary.json` and `library/`;
/// `POWERSCOPE_DIAGNOSTIC_INPUTS` (default the 3 x 3 manifest) and
/// `POWERSCOPE_DIAGNOSTIC_PROFILE` are fixture paths;
/// `POWERSCOPE_DIAGNOSTIC_OUTPUT` is a new directory for `checks.jsonl` and
/// `summary.json`. No reference is generated and no limit is changed.
#[test]
#[ignore = "reads a retained calibration archive outside the repository"]
fn calibration_interpolation_diagnostics() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let inverter_prototype = match std::env::var("POWERSCOPE_DIAGNOSTIC_INVERTER_PHASE") {
        Ok(value) if value == "1" => Some(false),
        Ok(value) if value == "budgeted1024" => Some(true),
        Err(std::env::VarError::NotPresent) => None,
        _ => panic!("POWERSCOPE_DIAGNOSTIC_INVERTER_PHASE must be absent,1 or budgeted1024"),
    };
    let (inputs, profile, model, sha256) = diagnostic_model();
    if inverter_prototype.is_some() {
        assert_eq!(model.format_version(), 3);
        assert_eq!(
            sha256.as_str(),
            "3d38f66cb783bf5ab9fc199c09d9fc7a407b8f071cd8a3f9a204ca64429f3912"
        );
        assert!(profile.nand_baseline_calibration());
    }
    let cells: HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    let name = |event: u16| cells[&event].clone();
    let output = PathBuf::from(env("POWERSCOPE_DIAGNOSTIC_OUTPUT"));
    fs::create_dir(&output).unwrap();
    let mut all = Vec::new();
    for set in crate::cell_current::model::diagnostics::CheckSet::for_axis_len(
        inputs
            .calibration_grid()
            .square_axis_len()
            .expect("saved replays use a square grid"),
    ) {
        all.extend(if let Some(budgeted) = inverter_prototype {
            crate::cell_current::model::diagnostics::run_inverter_prototype(
                &model, set, &name, budgeted,
            )
            .unwrap()
        } else {
            crate::cell_current::model::diagnostics::run(&model, set, &name).unwrap()
        });
    }
    let mut checks = fs::File::create_new(output.join("checks.jsonl")).unwrap();
    for row in &all {
        writeln!(checks, "{row}").unwrap();
    }
    let mut report = crate::cell_current::model::diagnostics::summarize(&all);
    report["library_sha256"] = sha256.as_str().into();
    report["input_manifest_sha256"] = inputs.original_bytes_sha256().as_str().into();
    report["profile_sha256"] = profile.profile_sha256().as_str().into();
    if inverter_prototype.is_some() {
        assert_eq!(all.len(), 2 * (10 + 66));
        report["scope"] = "Calibration-only inverter prototype, post-hoc selection; no production model or held-out reference changed.".into();
    }
    fs::write(
        output.join("summary.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

/// Loads the calibration library named by `POWERSCOPE_DIAGNOSTIC_ARCHIVE` with
/// the `POWERSCOPE_DIAGNOSTIC_INPUTS` and `POWERSCOPE_DIAGNOSTIC_PROFILE` fixtures.
fn diagnostic_model() -> (
    crate::cell_current::InputManifest,
    crate::cell_current::ReferenceProfile,
    crate::cell_current::model::Model,
    crate::cell_current::types::Sha256,
) {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let archive = PathBuf::from(env("POWERSCOPE_DIAGNOSTIC_ARCHIVE"));
    let inputs = parse_inputs(
        &fs::read(root.join(
            std::env::var("POWERSCOPE_DIAGNOSTIC_INPUTS").unwrap_or_else(|_| {
                "fixtures/cell-current/input-manifest-r2-calibration.json".into()
            }),
        ))
        .unwrap(),
    )
    .unwrap();
    let profile = parse_profile(
        &fs::read(root.join(env("POWERSCOPE_DIAGNOSTIC_PROFILE"))).unwrap(),
        &inputs,
    )
    .unwrap();
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(archive.join("summary.json")).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for chunk in summary["library"]["chunks"].as_array().unwrap() {
        bytes.extend(fs::read(archive.join(chunk["path"].as_str().unwrap())).unwrap());
    }
    let sha256 = crate::cell_current::types::Sha256::try_new(hex(&bytes), "library").unwrap();
    assert_eq!(
        sha256.as_str(),
        summary["library"]["sha256"].as_str().unwrap()
    );
    let model =
        crate::cell_current::model::Model::parse(&bytes, &sha256, &inputs, &profile).unwrap();
    (inputs, profile, model, sha256)
}

/// Calibration-only comparison of index and log-coordinate blend weights,
/// graded by the acceptance comparison against stored calibration rows.
/// Uses the same environment as `calibration_interpolation_diagnostics`.
/// No held-out data is read and no model or limit changes.
#[test]
#[ignore = "reads a retained calibration archive outside the repository"]
fn calibration_weighting_experiment() {
    use crate::cell_current::model::diagnostics::{self, CheckSet, Weighting};
    let (inputs, profile, model, sha256) = diagnostic_model();
    let cells: HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    let name = |event: u16| cells[&event].clone();
    let output = PathBuf::from(std::env::var("POWERSCOPE_DIAGNOSTIC_OUTPUT").unwrap());
    fs::create_dir(&output).unwrap();
    let mut all = Vec::new();
    for set in CheckSet::for_axis_len(
        inputs
            .calibration_grid()
            .square_axis_len()
            .expect("saved replays use a square grid"),
    ) {
        for weighting in [Weighting::Index, Weighting::Log] {
            all.extend(diagnostics::run_weighting(&model, set, &name, weighting).unwrap());
        }
    }
    let mut checks = fs::File::create_new(output.join("checks.jsonl")).unwrap();
    for row in &all {
        writeln!(checks, "{row}").unwrap();
    }
    let mut report = diagnostics::summarize_weighting(&all);
    report["library_sha256"] = sha256.as_str().into();
    report["input_manifest_sha256"] = inputs.original_bytes_sha256().as_str().into();
    report["profile_sha256"] = profile.profile_sha256().as_str().into();
    report["scope"] =
        "Calibration-only weighting experiment; no held-out data, model or limit changed.".into();
    fs::write(
        output.join("summary.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

/// Calibration-only heavy-load settling tails; writes `tails.jsonl` to
/// `POWERSCOPE_DIAGNOSTIC_OUTPUT`. Same environment as the experiment above.
#[test]
#[ignore = "reads a retained calibration archive outside the repository"]
fn calibration_settling_tails() {
    let (inputs, _, model, _) = diagnostic_model();
    let cells: HashMap<u16, String> = inputs
        .events()
        .iter()
        .map(|event| (event.id().get(), format!("{:?}", event.cell())))
        .collect();
    let name = |event: u16| cells[&event].clone();
    let output = PathBuf::from(std::env::var("POWERSCOPE_DIAGNOSTIC_OUTPUT").unwrap());
    fs::create_dir(&output).unwrap();
    let mut file = fs::File::create_new(output.join("tails.jsonl")).unwrap();
    for row in crate::cell_current::model::diagnostics::settling_tails(&model, &name).unwrap() {
        writeln!(file, "{row}").unwrap();
    }
}

/// Save candidate predictions without opening references or constructing an
/// acceptance approval. These are preparation artifacts; a future reviewed
/// native route must bind their exact bytes or verify identical predictions.
/// `POWERSCOPE_PREDICTION_HELD_OUT_SET=outer_twelfths` selects the approved
/// fresh set; each prediction and the index then name that set.
/// Opt-in, read-only analysis of the finished calibration-only uneven-grid
/// pilot. Re-parses every saved trace with the pilot profile, repeats the
/// control and refinement checks, then runs the ladder hide-one checks and
/// settling. No ngspice runs and nothing is written to the attempt.
/// `POWERSCOPE_PILOT_ATTEMPT`: attempt directory; `POWERSCOPE_PILOT_NATIVE`:
/// its native run directory; `POWERSCOPE_PILOT_OUTPUT`: a new output directory.
#[test]
#[ignore = "reads a retained pilot attempt outside the repository"]
fn uneven_grid_pilot_analysis() {
    use crate::cell_current::model::diagnostics;
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let attempt = PathBuf::from(env("POWERSCOPE_PILOT_ATTEMPT"));
    let native = PathBuf::from(env("POWERSCOPE_PILOT_NATIVE"));
    let output = PathBuf::from(env("POWERSCOPE_PILOT_OUTPUT"));
    fs::create_dir(&output).expect("the pilot analysis output directory must be new");
    let inputs = parse_inputs(
        &fs::read(root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"))
            .unwrap(),
    )
    .unwrap();
    let base = parse_profile(
        &fs::read(root.join(
            "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json",
        ))
        .unwrap(),
        &inputs,
    )
    .unwrap();
    // `POWERSCOPE_PILOT_DESIGN=settling_probe` reads the settling probe's
    // attempt instead of the uneven-grid pilot's; it has no ladders, so only
    // settling is analysed.
    let probe = match std::env::var("POWERSCOPE_PILOT_DESIGN").as_deref() {
        Err(_) | Ok("uneven_grid") => false,
        Ok("settling_probe") => true,
        Ok(other) => panic!("unknown pilot design: {other}"),
    };
    let profile = if probe {
        crate::cell_current::pilot::parse_settling_probe(
            crate::cell_current::pilot::PROBE_POLICY_BYTES,
            &inputs,
            &base,
        )
    } else {
        crate::cell_current::pilot::parse(crate::cell_current::pilot::POLICY_BYTES, &inputs, &base)
    }
    .unwrap();
    let design_cases = if probe {
        events::settling_probe_cases
    } else {
        events::uneven_grid_pilot_cases
    };
    let format_version = diagnostics::production_format_version(&inputs, &base).unwrap();
    let mut decks = HashMap::new();
    for entry in fs::read_dir(&native).unwrap() {
        let dir = entry.unwrap().path();
        if dir.join("trace.raw").is_file() {
            decks.insert(hex(&fs::read(dir.join("deck.cir")).unwrap()), dir);
        }
    }
    let roles = [
        (CaseKind::Pilot, "pilot"),
        (CaseKind::PilotInitialControl, "pilot_initial_control"),
        (CaseKind::PilotFinalControl, "pilot_final_control"),
    ];
    let all: Vec<Vec<_>> = roles
        .iter()
        .map(|(kind, _)| design_cases(&inputs, *kind).unwrap())
        .collect();
    let mut samples: std::collections::BTreeMap<u16, Vec<diagnostics::PilotSample>> =
        Default::default();
    // Optional "event:slew:load,..." subset for focused diagnosis.
    let wanted: Option<Vec<(u16, u8, u8)>> =
        std::env::var("POWERSCOPE_PILOT_CONDITIONS")
            .ok()
            .map(|list| {
                list.split(',')
                    .map(|item| {
                        let v: Vec<u16> = item.split(':').map(|x| x.parse().unwrap()).collect();
                        (v[0], v[1] as u8, v[2] as u8)
                    })
                    .collect()
            });
    let mut conditions = fs::File::create(output.join("conditions.jsonl")).unwrap();
    for event_case in &all[0] {
        let id = event_case.id();
        let event = id.event().get();
        if wanted
            .as_ref()
            .is_some_and(|w| !w.contains(&(event, id.slew_index(), id.load_index())))
        {
            continue;
        }
        let mut traces = Vec::new();
        let mut problem = None;
        'roles: for (role, (_, name)) in roles.iter().enumerate() {
            let case = all[role]
                .iter()
                .find(|c| {
                    c.id().event() == id.event()
                        && c.id().slew_index() == id.slew_index()
                        && c.id().load_index() == id.load_index()
                })
                .unwrap();
            let dir = attempt.join(format!(
                "invocations/calibration/event-{event:02}-{name}-slew-{}-load-{}",
                id.slew_index(),
                id.load_index()
            ));
            for level in 0..3usize {
                let Ok(record) = fs::read(dir.join(format!("level-{level}.json"))) else {
                    problem = Some(format!("{name} level {level}: no returned proof"));
                    break 'roles;
                };
                let record: serde_json::Value = serde_json::from_slice(&record).unwrap();
                let rendered = render_checked_deck(&inputs, &profile, case, level).unwrap();
                assert_eq!(
                    hex(rendered.bytes()),
                    record["deck_sha256"].as_str().unwrap(),
                    "saved deck differs from the pilot profile's deck"
                );
                let call = &decks[record["deck_sha256"].as_str().unwrap()];
                let raw = fs::read(call.join("trace.raw")).unwrap();
                assert_eq!(hex(&raw), record["raw_sha256"].as_str().unwrap());
                let stdout = fs::read(dir.join(format!("level-{level}.stdout.txt"))).unwrap();
                let stderr = fs::read(dir.join(format!("level-{level}.stderr.txt"))).unwrap();
                let trace = parse_native_diagnostic_with_format(
                    &stdout,
                    &stderr,
                    NativeDiagnosticFormat::for_inputs(&inputs),
                )
                .and_then(|d| {
                    d.r2_direct_source_settings_for_case(&inputs, &profile, case.id(), level)
                })
                .and_then(|direct| {
                    EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs,
                        &profile,
                        level as u8,
                        direct,
                    )
                })
                .and_then(|effective| {
                    RunContext::from_canonical_invocation(
                        rendered.into_invocation(),
                        &inputs,
                        &profile,
                        effective,
                    )
                })
                .and_then(|context| {
                    crate::cell_current::parse_trace(&raw, case, &profile, &context)
                })
                .unwrap();
                traces.push(trace);
            }
        }
        let mut failures = Vec::new();
        let mut reference = None;
        if problem.is_none() {
            let mut controls = Vec::new();
            for level in 0..3 {
                match crate::cell_current::check_controls(
                    &traces[level],
                    &traces[3 + level],
                    &traces[6 + level],
                    &profile,
                ) {
                    Ok(control) => controls.push(control),
                    Err(error) => failures.push(format!("controls level {level}: {error}")),
                }
            }
            if failures.is_empty() {
                let levels = std::array::from_fn(|level| traces[level].clone());
                let (result, checks) = crate::cell_current::metrics::check_refinement_collect(
                    &levels,
                    &controls.try_into().unwrap(),
                    &profile,
                );
                failures.extend(checks.into_iter().map(|(check, e)| format!("{check}: {e}")));
                reference = result.ok();
            }
        }
        // The replay must reproduce the run's own validation verdict.
        let recorded: serde_json::Value = serde_json::from_slice(
            &fs::read(attempt.join(format!(
                "diagnostic-cases/{event:02}-{}-{}.json",
                id.slew_index(),
                id.load_index()
            )))
            .unwrap(),
        )
        .unwrap();
        let validated = problem.is_none() && failures.is_empty() && reference.is_some();
        assert_eq!(recorded["validated"] == true, validated, "{event} {id:?}");
        writeln!(
            conditions,
            "{}",
            serde_json::json!({
                "event": event, "slew_index": id.slew_index(), "load_index": id.load_index(),
                "slew_s": event_case.slew_s(), "load_f": event_case.load_f(),
                "validated": validated, "problem": problem, "failures": failures,
            })
        )
        .unwrap();
        if let Some(reference) = reference.filter(|_| validated) {
            samples.entry(event).or_default().push(
                diagnostics::PilotSample::new(
                    &reference,
                    // The finest (level 2) matched final control.
                    &traces[8],
                    &profile,
                    event_case.slew_s(),
                    event_case.load_f(),
                )
                .unwrap(),
            );
        }
    }
    let cell = |event: u16| {
        let id = crate::cell_current::EventId::try_new(event).unwrap();
        format!(
            "{:?}",
            events::catalogue()
                .iter()
                .find(|e| e.id() == id)
                .unwrap()
                .cell()
        )
    };
    let (mut hide_one, mut settling) = (Vec::new(), Vec::new());
    for (event, samples) in &samples {
        let id = crate::cell_current::EventId::try_new(*event).unwrap();
        let grid = profile.event_grid(id).unwrap();
        if !probe {
            hide_one.extend(
                diagnostics::pilot_hide_one(
                    format_version,
                    id,
                    &cell(*event),
                    grid.time_grid_s(),
                    samples,
                )
                .unwrap(),
            );
        }
        settling.extend(diagnostics::pilot_settling(id, &cell(*event), samples).unwrap());
    }
    for (name, rows) in [("hide-one.jsonl", &hide_one), ("settling.jsonl", &settling)] {
        let mut file = fs::File::create(output.join(name)).unwrap();
        for row in rows {
            writeln!(file, "{row}").unwrap();
        }
    }
    let summary = diagnostics::summarize_pilot(&hide_one, &settling);
    fs::write(
        output.join("summary.json"),
        serde_json::to_vec_pretty(&summary).unwrap(),
    )
    .unwrap();
}

#[test]
#[ignore = "prepares predictions from a retained calibration archive; no native execution"]
fn held_out_prediction_preparation() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let archive = PathBuf::from(env("POWERSCOPE_PREDICTION_ARCHIVE"));
    let summary_bytes = fs::read(archive.join("summary.json")).unwrap();
    assert_eq!(
        hex(&summary_bytes),
        env("POWERSCOPE_PREDICTION_SUMMARY_SHA256")
    );
    let summary: serde_json::Value = serde_json::from_slice(&summary_bytes).unwrap();
    assert_eq!(summary["outcome"], "candidate");
    assert_eq!(summary["phase"], "calibration");
    let inputs =
        parse_inputs(&fs::read(root.join(env("POWERSCOPE_PREDICTION_INPUTS"))).unwrap()).unwrap();
    let profile = parse_profile(
        &fs::read(root.join(env("POWERSCOPE_PREDICTION_PROFILE"))).unwrap(),
        &inputs,
    )
    .unwrap();
    let fresh_set = match std::env::var("POWERSCOPE_PREDICTION_HELD_OUT_SET").as_deref() {
        Err(_) => false,
        Ok("outer_twelfths") => true,
        Ok(value) => panic!("unknown held-out set: {value}"),
    };
    let inputs = if fresh_set {
        inputs
            .with_held_out_set(crate::cell_current::HeldOutSet::OuterTwelfths)
            .unwrap()
    } else {
        inputs
    };
    assert_eq!(
        summary["input_manifest_sha256"],
        inputs.original_bytes_sha256().as_str()
    );
    assert_eq!(summary["profile_sha256"], profile.profile_sha256().as_str());
    let mut bytes = Vec::new();
    for (i, chunk) in summary["library"]["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let path = format!("library/chunk-{i:04}.bin");
        assert_eq!(chunk["path"], path);
        let part = fs::read(archive.join(&path)).unwrap();
        assert_eq!(part.len() as u64, chunk["byte_len"].as_u64().unwrap());
        assert_eq!(
            hex(&part),
            summary["artifact_sha256"][&path].as_str().unwrap()
        );
        bytes.extend(part);
    }
    assert_eq!(
        bytes.len() as u64,
        summary["library"]["byte_len"].as_u64().unwrap()
    );
    let expected = env("POWERSCOPE_PREDICTION_MODEL_SHA256");
    assert_eq!(hex(&bytes), expected);
    assert_eq!(summary["library"]["sha256"], expected);
    let hash = crate::cell_current::types::Sha256::try_new(expected, "model").unwrap();
    let model = crate::cell_current::model::Model::parse(&bytes, &hash, &inputs, &profile).unwrap();
    let cases = events::cases(&inputs, CaseKind::HeldOut).unwrap();
    assert_eq!(cases.len(), 336);
    let calibration = events::cases(&inputs, CaseKind::Calibration).unwrap();
    assert!(cases.iter().all(|case| calibration
        .iter()
        .all(|c| case.id().event() != c.id().event()
            || case.slew_s() != c.slew_s()
            || case.load_f() != c.load_f())));
    let output = PathBuf::from(env("POWERSCOPE_PREDICTION_OUTPUT"));
    fs::create_dir(&output).unwrap();
    let mut index = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let prediction = model.predict(case).unwrap();
        let mut value = serde_json::json!({
            "format": "powerscope-preparation-prediction-v1", "case_id": prediction.case_id(),
            "slew_s": case.slew_s(), "load_f": case.load_f(),
            "input_manifest_sha256": prediction.input_manifest_sha256(),
            "profile_sha256": prediction.profile_sha256(), "model_sha256": prediction.model_sha256(),
            "source_sha256": prediction.source_sha256(), "time_unit": "s", "current_unit": "a",
            "points": prediction.supply_current_a().points().iter().map(|p| [p.t_s(), p.value()]).collect::<Vec<_>>(),
            "initial_current_a": prediction.endpoints().initial_a(), "final_current_a": prediction.endpoints().final_a(),
        });
        if fresh_set {
            value["held_out_set"] = "outer_twelfths".into();
        }
        let encoded = serde_json::to_vec(&value).unwrap();
        assert!(encoded.len() <= crate::cell_current::evidence::MAX_CASE_ARTIFACT_BYTES);
        let path = format!("case-{i:04}.json");
        fs::File::create_new(output.join(&path))
            .unwrap()
            .write_all(&encoded)
            .unwrap();
        assert_eq!(fs::read(output.join(&path)).unwrap(), encoded);
        index.push(serde_json::json!({"case_id": case.id(), "path": path, "byte_len": encoded.len(), "sha256": hex(&encoded)}));
    }
    // The index is last: an interrupted export cannot look complete. Its
    // presence does not authorize references or constitute an accuracy result.
    let mut value = serde_json::json!({
        "format": "powerscope-preparation-prediction-index-v1", "phase": "prediction_preparation",
        "accuracy_claim": "not_evaluated", "native_references_generated": 0,
        "final_acceptance_approved": false, "model_sha256": model.sha256(),
        "calibration_summary_sha256": hex(&summary_bytes), "predictions": index,
    });
    if fresh_set {
        value["held_out_set"] = "outer_twelfths".into();
    }
    let encoded = serde_json::to_vec_pretty(&value).unwrap();
    fs::File::create_new(output.join("index.json"))
        .unwrap()
        .write_all(&encoded)
        .unwrap();
}

#[test]
fn recovery_iteration_override_changes_only_iteration_token_and_resets() {
    let inputs = parse_inputs(include_bytes!(
        "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
    ))
    .unwrap();
    let profile = parse_profile(include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-guard20fs-provisional.json"), &inputs).unwrap();
    let selected = [(27, 2, 5), (34, 1, 3), (47, 3, 0)];
    let mut count = 0;
    for (kind, _) in ROLES {
        for case in events::cases(&inputs, kind).unwrap() {
            if !selected.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )) {
                continue;
            }
            for level in 0..3 {
                let before = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let after = {
                    let _iterations =
                        crate::cell_current::process::replay_iteration_override::enable();
                    render_checked_deck(&inputs, &profile, &case, level).unwrap()
                };
                let text = std::str::from_utf8(before.bytes()).unwrap();
                assert_eq!(text.matches("itl4=1000\n").count(), 1);
                assert_eq!(
                    text.replace("itl4=1000\n", "itl4=100000\n").as_bytes(),
                    after.bytes()
                );
                assert_eq!(
                    before.bytes(),
                    render_checked_deck(&inputs, &profile, &case, level)
                        .unwrap()
                        .bytes()
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 27);
}

#[test]
fn recovery_iteration_margin_is_scoped_and_rejects_other_settings() {
    use crate::cell_current::process::replay_iteration_override as setting;
    assert_eq!(setting::get(), None);
    for limit in [200_000, 1_000_000] {
        {
            let _guard = setting::enable_limit(limit);
            assert_eq!(setting::get(), Some(limit));
        }
        assert_eq!(setting::get(), None);
    }
    assert!(std::panic::catch_unwind(|| setting::enable_limit(500)).is_err());
    assert_eq!(setting::get(), None);
}

/// Opt-in: replay retained uneven-grid calibration or failed-point rerun
/// conditions through the production deck, trace, control and refinement
/// checks, reporting how far each failed check is from its limit. Launches
/// nothing; decks must render byte-identically under the rebuilt profile.
///
/// - `POWERSCOPE_UNEVEN_REPLAY_ATTEMPT`: attempt directory (`summary.json`,
///   `invocations/calibration/`)
/// - `POWERSCOPE_UNEVEN_REPLAY_NATIVE`: its native output prefix (`call-*`)
/// - `POWERSCOPE_UNEVEN_REPLAY_RUNG`: `none` (the full calibration) or the
///   rerun rung `a`, `b`, `c`, `d` or `p`, whose condition list is read from the summary
/// - `POWERSCOPE_UNEVEN_REPLAY_LOWER_CELLS=1`: rung `p` is the fresh set's pre-check
/// - `POWERSCOPE_UNEVEN_REPLAY_REFINED=1`: the refined grid's inputs and
///   calibration profile; rung `p` is the refined drawn set's pre-check and the
///   full held-out check takes the refined drawn set's policy
/// - `POWERSCOPE_UNEVEN_REPLAY_CONDITIONS`: `event:slew:load,...`
/// - `POWERSCOPE_UNEVEN_REPLAY_OUTPUT`: JSON-lines result file
/// - `POWERSCOPE_UNEVEN_REPLAY_CORNER_STEPS=1`: compare with the revision 15
///   corner step-end landmarks; labeled in every row
/// - `POWERSCOPE_UNEVEN_REPLAY_PRECISION=1`: grade each validated condition
///   with the held-out reference precision rule (`held_out_precision`; the
///   `approved` entry is exactly a held-out reference's grade)
/// - `POWERSCOPE_UNEVEN_REPLAY_FULL_HELD_OUT=1`: also take each condition
///   through every check of the fresh set's held-out policy
///   (`held_out_reference`), as calibration evidence about that policy;
///   `POWERSCOPE_UNEVEN_REPLAY_HELD_OUT_POLICY=october-28` selects the consumed
///   set's policy instead
#[test]
#[ignore = "reads a retained uneven-grid attempt outside the repository"]
fn replay_uneven_grid_conditions() {
    use crate::cell_current::{acceptance_reference, uneven_grid, uneven_rerun, HeldOutSet};
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixture = |name: &str| fs::read(root.join("fixtures/cell-current").join(name)).unwrap();
    let refined = std::env::var("POWERSCOPE_UNEVEN_REPLAY_REFINED").as_deref() == Ok("1");
    let inputs = parse_inputs(&fixture(if refined {
        "input-manifest-r2-calibration-uneven-refined.json"
    } else {
        "input-manifest-r2-calibration-uneven-grid.json"
    }))
    .unwrap();
    let base_inputs =
        parse_inputs(&fixture("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let base = parse_profile(
        &fixture("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let uneven = uneven_grid::parse(
        if refined {
            uneven_grid::REFINED_POLICY_BYTES
        } else {
            uneven_grid::POLICY_BYTES
        },
        &inputs,
        &base_inputs,
        &base,
    )
    .unwrap();
    let attempt = PathBuf::from(env("POWERSCOPE_UNEVEN_REPLAY_ATTEMPT"));
    let native = PathBuf::from(env("POWERSCOPE_UNEVEN_REPLAY_NATIVE"));
    let rung = env("POWERSCOPE_UNEVEN_REPLAY_RUNG");
    let corner_steps = std::env::var("POWERSCOPE_UNEVEN_REPLAY_CORNER_STEPS").as_deref() == Ok("1");
    let precision = std::env::var("POWERSCOPE_UNEVEN_REPLAY_PRECISION").as_deref() == Ok("1");
    let _corner_steps =
        corner_steps.then(crate::cell_current::discontinuity::corner_step_prototype::enable);
    let profile = if rung == "none" {
        uneven.clone()
    } else {
        let bytes = match rung.as_str() {
            "p" if refined => uneven_rerun::REFINED_PRECISION_CHECK_POLICY_BYTES,
            "d" => uneven_rerun::CORNER_STEP_POLICY_BYTES,
            "p" if std::env::var("POWERSCOPE_UNEVEN_REPLAY_LOWER_CELLS").as_deref() == Ok("1") => {
                uneven_rerun::LOWER_CELLS_PRECISION_CHECK_POLICY_BYTES
            }
            "p" => uneven_rerun::PRECISION_CHECK_POLICY_BYTES,
            _ => uneven_rerun::POLICY_BYTES,
        };
        let policy = uneven_rerun::parse(bytes, &inputs, &uneven).unwrap();
        let rung = *policy
            .rungs()
            .iter()
            .find(|r| r.id.to_string() == rung)
            .unwrap_or_else(|| panic!("unknown rung {rung}"));
        let summary: serde_json::Value =
            serde_json::from_slice(&fs::read(attempt.join("summary.json")).unwrap()).unwrap();
        let record = &summary["native_evidence"]["failed_point_rerun"];
        // An attempt of another recipe (the full calibration for rung d, whose
        // decks are the calibration's) is replayed over the policy's list.
        let conditions = if record.is_null() {
            policy.conditions().to_vec()
        } else {
            assert_eq!(record["rung"], rung.id.to_string());
            record["conditions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    let c: Vec<u64> = serde_json::from_value(c.clone()).unwrap();
                    (c[0] as u16, c[1] as u8, c[2] as u8)
                })
                .collect()
        };
        policy.rung_profile(&uneven, rung, conditions).unwrap()
    };
    let held_out_gates = (std::env::var("POWERSCOPE_UNEVEN_REPLAY_FULL_HELD_OUT").as_deref()
        == Ok("1"))
    .then(|| {
        // `october-28` is the negative control: that policy's limit must refuse
        // the flip-flop states it refused in its own run.
        let set = if refined {
            HeldOutSet::RefinedDrawn
        } else if std::env::var("POWERSCOPE_UNEVEN_REPLAY_HELD_OUT_POLICY").as_deref()
            == Ok("october-28")
        {
            HeldOutSet::UnevenCellCentres
        } else {
            HeldOutSet::UnevenLowerCellCentres
        };
        let selected = inputs.clone().with_held_out_set(set).unwrap();
        let held_out = acceptance_reference::parse_uneven(
            acceptance_reference::uneven_policy_bytes(set).unwrap(),
            &selected,
            &uneven,
        )
        .unwrap();
        profile.with_held_out_gates(&held_out)
    });
    let mut decks = HashMap::new();
    for entry in fs::read_dir(&native).unwrap() {
        let dir = entry.unwrap().path();
        if dir.join("trace.raw").is_file() {
            decks.insert(hex(&fs::read(dir.join("deck.cir")).unwrap()), dir);
        }
    }
    let all: Vec<Vec<_>> = ROLES
        .iter()
        .map(|(kind, _)| events::cases(&inputs, *kind).unwrap())
        .collect();
    let mut output = fs::File::create(env("POWERSCOPE_UNEVEN_REPLAY_OUTPUT")).unwrap();
    for item in env("POWERSCOPE_UNEVEN_REPLAY_CONDITIONS").split(',') {
        let v: Vec<u16> = item.split(':').map(|x| x.parse().unwrap()).collect();
        let key = (v[0], v[1] as u8, v[2] as u8);
        crate::cell_current::discontinuity::replay_diagnostics::take();
        let mut traces = Vec::new();
        let mut problem = None;
        let mut condition = serde_json::Value::Null;
        'roles: for (role, (_, name)) in ROLES.iter().enumerate() {
            let case = all[role]
                .iter()
                .find(|c| {
                    (
                        c.id().event().get() as u16,
                        c.id().slew_index() as u8,
                        c.id().load_index() as u8,
                    ) == key
                })
                .unwrap();
            if role == 0 {
                condition = serde_json::json!({"slew_s": case.slew_s(), "load_f": case.load_f()});
            }
            let dir = attempt.join(format!(
                "invocations/calibration/event-{:02}-{name}-slew-{}-load-{}",
                key.0, key.1, key.2
            ));
            for level in 0..3usize {
                let Ok(record) = fs::read(dir.join(format!("level-{level}.json"))) else {
                    problem = Some(format!("{name} level {level}: no returned call"));
                    break 'roles;
                };
                let record: serde_json::Value = serde_json::from_slice(&record).unwrap();
                let deck_sha = record["deck_sha256"].as_str().unwrap().to_owned();
                let rendered = render_checked_deck(&inputs, &profile, case, level).unwrap();
                assert_eq!(
                    hex(rendered.bytes()),
                    deck_sha,
                    "{name} level {level} deck differs"
                );
                let Some(call) = decks.get(&deck_sha) else {
                    problem = Some(format!("{name} level {level}: raw removed"));
                    break 'roles;
                };
                let stdout = fs::read(dir.join(format!("level-{level}.stdout.txt"))).unwrap();
                let stderr = fs::read(dir.join(format!("level-{level}.stderr.txt"))).unwrap();
                let trace = parse_native_diagnostic_with_format(
                    &stdout,
                    &stderr,
                    NativeDiagnosticFormat::for_inputs(&inputs),
                )
                .and_then(|d| {
                    d.r2_direct_source_settings_for_case(&inputs, &profile, case.id(), level)
                })
                .and_then(|direct| {
                    EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs,
                        &profile,
                        level as u8,
                        direct,
                    )
                })
                .and_then(|effective| {
                    RunContext::from_canonical_invocation(
                        rendered.into_invocation(),
                        &inputs,
                        &profile,
                        effective,
                    )
                })
                .and_then(|context| {
                    crate::cell_current::parse_trace(
                        &fs::read(call.join("trace.raw")).unwrap(),
                        case,
                        &profile,
                        &context,
                    )
                });
                match trace {
                    Ok(trace) => traces.push(trace),
                    Err(error) => {
                        problem = Some(format!("{name} level {level} trace: {error}"));
                        break 'roles;
                    }
                }
            }
        }
        let mut line = serde_json::json!({
            "event": key.0, "slew": key.1, "load": key.2, "rung": rung, "condition": condition,
        });
        if corner_steps {
            line["corner_step_prototype"] = true.into();
        }
        if let Some(problem) = problem {
            line["state"] = "not replayed".into();
            line["reason"] = problem.into();
            writeln!(output, "{line}").unwrap();
            continue;
        }
        let peak = |trace: &Trace| {
            trace
                .supply_current_a()
                .points()
                .iter()
                .map(|p| p.value().abs())
                .fold(0.0_f64, f64::max)
        };
        line["peak_supply_current_a"] = (0..3).map(|l| peak(&traces[l])).collect::<Vec<_>>().into();
        let activity = |trace: &Trace| {
            crate::cell_current::metrics::measure(trace, &profile)
                .unwrap()
                .activity_charge_c()
        };
        line["activity_charge_c"] = serde_json::json!({
            "event": (0..3).map(|l| activity(&traces[l])).collect::<Vec<_>>(),
            "initial_control": (0..3).map(|l| activity(&traces[3 + l])).collect::<Vec<_>>(),
            "final_control": (0..3).map(|l| activity(&traces[6 + l])).collect::<Vec<_>>(),
        });
        line["trace_diagnostics"] =
            crate::cell_current::metrics::saved_trace_diagnostics(&traces[..3], &profile).unwrap();
        // Raw supply samples within 2 fs of each prescribed input corner.
        line["corner_samples"] = line["trace_diagnostics"]["signatures"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&traces)
            .map(|(signature, trace)| {
                signature["corners_s"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|corner| {
                        let corner = corner.as_f64().unwrap();
                        trace
                            .supply_current_a()
                            .points()
                            .iter()
                            .filter(|p| (p.t_s() - corner).abs() <= 2e-15)
                            .map(|p| [p.t_s() - corner, p.value()])
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
            .into();
        crate::cell_current::discontinuity::replay_diagnostics::take();
        let mut controls = Vec::new();
        let mut failures = Vec::new();
        for level in 0..3 {
            match crate::cell_current::check_controls(
                &traces[level],
                &traces[3 + level],
                &traces[6 + level],
                &profile,
            ) {
                Ok(control) => controls.push(control),
                Err(error) => failures.push(format!("controls level {level}: {error}")),
            }
        }
        if failures.is_empty() {
            let levels = std::array::from_fn(|level| traces[level].clone());
            let controls = controls.try_into().unwrap();
            let (result, checks) = crate::cell_current::metrics::check_refinement_collect(
                &levels, &controls, &profile,
            );
            failures.extend(checks.into_iter().map(|(check, e)| format!("{check}: {e}")));
            if let (Ok(reference), true) = (result, precision) {
                line["held_out_precision"] =
                    crate::cell_current::metrics::proposed_acceptance::calibration_precision_diagnostic(
                        reference, &levels, &profile,
                    )
                    .unwrap_or_else(|error| serde_json::json!({"error": error.to_string()}));
            }
        }
        if let Some(gates) = &held_out_gates {
            let levels: [Trace; 3] = std::array::from_fn(|level| traces[level].clone());
            let assessment = (0..3)
                .map(|level| {
                    crate::cell_current::check_controls(
                        &traces[level],
                        &traces[3 + level],
                        &traces[6 + level],
                        gates,
                    )
                })
                .collect::<crate::cell_current::Result<Vec<_>>>()
                .and_then(|controls| {
                    crate::cell_current::metrics::proposed_acceptance::assess_calibration_node(
                        &levels,
                        &controls.try_into().unwrap(),
                        gates,
                    )
                });
            line["held_out_reference"] = match assessment {
                Ok(assessment) => serde_json::json!({
                    "prerequisites": "passed",
                    "valid": assessment.precision().all_checks_pass,
                    "precision": assessment.precision(),
                }),
                Err(error) => serde_json::json!({
                    "prerequisites": "failed",
                    "valid": false,
                    "error": error.to_string(),
                }),
            };
        }
        line["state"] = if failures.is_empty() {
            "validated"
        } else {
            "invalid"
        }
        .into();
        line["failures"] = failures.into();
        line["comparison_diagnostics"] =
            crate::cell_current::discontinuity::replay_diagnostics::take().into();
        writeln!(output, "{line}").unwrap();
    }
}

/// Opt-in: replay retained uneven-grid held-out conditions through the
/// production trace, control, refinement and precision checks and report every
/// failed check (the acceptance summary keeps only the outcome). Launches
/// nothing; decks must render byte-identically under the rebuilt profile.
///
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_BUNDLE`: the run's governing bundle
///   (`inputs.json`, `base-inputs.json`, `profile.json`)
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_ATTEMPT`: attempt directory
///   (`invocations/acceptance/`)
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_NATIVE`: its native output prefix (`call-*`)
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_CONDITIONS`: `event:slew:load,...`
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_OUTPUT`: JSON-lines result file
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_SET=lower`: the fresh set of
///   `docs/development/uneven-grid-lower-cells-design.md`; otherwise the first
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_RETRY_RUNG`: `a`, `b` or `c` replays that
///   retry rung's event calls with the main pass's controls, as the run did
/// - `POWERSCOPE_UNEVEN_ACCEPTANCE_CORNER_STEPS=1`: diagnosis only, compare
///   with the revision 15 corner step ends, which the held-out policy does not use
#[test]
#[ignore = "reads a retained uneven-grid held-out attempt outside the repository"]
fn replay_uneven_acceptance_conditions() {
    use crate::cell_current::{acceptance_reference, metrics, uneven_grid, HeldOutSet};
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let bundle = PathBuf::from(env("POWERSCOPE_UNEVEN_ACCEPTANCE_BUNDLE"));
    let read = |name: &str| fs::read(bundle.join(name)).unwrap();
    let set = if std::env::var("POWERSCOPE_UNEVEN_ACCEPTANCE_SET").as_deref() == Ok("lower") {
        HeldOutSet::UnevenLowerCellCentres
    } else {
        HeldOutSet::UnevenCellCentres
    };
    let inputs = parse_inputs(&read("inputs.json"))
        .unwrap()
        .with_held_out_set(set)
        .unwrap();
    let base_inputs = parse_inputs(&read("base-inputs.json")).unwrap();
    let base = parse_profile(&read("profile.json"), &base_inputs).unwrap();
    let calibration =
        uneven_grid::parse(uneven_grid::POLICY_BYTES, &inputs, &base_inputs, &base).unwrap();
    let profile = acceptance_reference::parse_uneven(
        acceptance_reference::uneven_policy_bytes(set).unwrap(),
        &inputs,
        &calibration,
    )
    .unwrap();
    let attempt = PathBuf::from(env("POWERSCOPE_UNEVEN_ACCEPTANCE_ATTEMPT"));
    let native = PathBuf::from(env("POWERSCOPE_UNEVEN_ACCEPTANCE_NATIVE"));
    // Each trace is read from its own call (`call-<ordinal>`), found through
    // the summary's ordered invocation list; repeated decks are not merged.
    let summary: serde_json::Value =
        serde_json::from_slice(&fs::read(attempt.join("summary.json")).unwrap()).unwrap();
    let key_of = |key: &serde_json::Value| {
        [
            "phase",
            "kind",
            "event",
            "slew_index",
            "load_index",
            "level",
        ]
        .map(|field| key[field].to_string())
        .join("/")
    };
    let ordinals: HashMap<String, usize> = summary["invocations"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(ordinal, row)| (key_of(&row["key"]), ordinal))
        .collect();
    let _corner_steps = (std::env::var("POWERSCOPE_UNEVEN_ACCEPTANCE_CORNER_STEPS").as_deref()
        == Ok("1"))
    .then(crate::cell_current::discontinuity::corner_step_prototype::enable);
    let rung = std::env::var("POWERSCOPE_UNEVEN_ACCEPTANCE_RETRY_RUNG").ok();
    let retried: HashMap<String, usize> = summary["retry_invocations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| rung.as_deref().is_some_and(|rung| row["rung"] == rung))
        .map(|row| {
            (
                key_of(&row["key"]),
                row["ordinal"].as_u64().unwrap() as usize,
            )
        })
        .collect();
    let rung_profile = rung.as_deref().map(|id| {
        let rung = crate::cell_current::uneven_rerun::RUNGS
            .iter()
            .find(|rung| rung.id.to_string() == id)
            .unwrap();
        profile.with_acceptance_retry(*rung).unwrap()
    });
    let roles = [
        (CaseKind::HeldOut, "held_out"),
        (CaseKind::HeldOutInitialControl, "held_out_initial_control"),
        (CaseKind::HeldOutFinalControl, "held_out_final_control"),
    ];
    let all: Vec<Vec<_>> = roles
        .iter()
        .map(|(kind, _)| events::cases(&inputs, *kind).unwrap())
        .collect();
    let mut output = fs::File::create(env("POWERSCOPE_UNEVEN_ACCEPTANCE_OUTPUT")).unwrap();
    for item in env("POWERSCOPE_UNEVEN_ACCEPTANCE_CONDITIONS").split(',') {
        let v: Vec<u16> = item.split(':').map(|x| x.parse().unwrap()).collect();
        let key = (v[0], v[1] as u8, v[2] as u8);
        let mut traces = Vec::new();
        let mut condition = serde_json::Value::Null;
        for (role, (_, name)) in roles.iter().enumerate() {
            let case = all[role]
                .iter()
                .find(|c| {
                    (
                        c.id().event().get() as u16,
                        c.id().slew_index() as u8,
                        c.id().load_index() as u8,
                    ) == key
                })
                .unwrap();
            if role == 0 {
                condition = serde_json::json!({"slew_s": case.slew_s(), "load_f": case.load_f()});
            }
            // Only a rung's event calls were rerun; its controls are the main pass's.
            let rerun = rung.as_deref().filter(|_| role == 0);
            let active = rung_profile
                .as_ref()
                .filter(|_| role == 0)
                .unwrap_or(&profile);
            let dir = attempt.join(format!(
                "invocations/acceptance{}/event-{:02}-{name}-slew-{}-load-{}",
                rerun
                    .map(|rung| format!("-retry-{rung}"))
                    .unwrap_or_default(),
                key.0,
                key.1,
                key.2
            ));
            for level in 0..3usize {
                let record: serde_json::Value = serde_json::from_slice(
                    &fs::read(dir.join(format!("level-{level}.json"))).unwrap(),
                )
                .unwrap();
                let deck_sha = record["deck_sha256"].as_str().unwrap().to_owned();
                let rendered = render_checked_deck(&inputs, active, case, level).unwrap();
                assert_eq!(
                    hex(rendered.bytes()),
                    deck_sha,
                    "{name} level {level} deck differs"
                );
                let ordinal_key = key_of(&record["invocation_key"]);
                let call = native.join(format!(
                    "call-{:04}",
                    if rerun.is_some() {
                        retried[&ordinal_key]
                    } else {
                        ordinals[&ordinal_key]
                    }
                ));
                assert_eq!(hex(&fs::read(call.join("deck.cir")).unwrap()), deck_sha);
                let raw = fs::read(call.join("trace.raw")).unwrap();
                assert_eq!(
                    hex(&raw),
                    record["raw_sha256"].as_str().unwrap(),
                    "{name} level {level} raw differs from its record"
                );
                let stdout = fs::read(dir.join(format!("level-{level}.stdout.txt"))).unwrap();
                let stderr = fs::read(dir.join(format!("level-{level}.stderr.txt"))).unwrap();
                let trace = parse_native_diagnostic_with_format(
                    &stdout,
                    &stderr,
                    NativeDiagnosticFormat::for_inputs(&inputs),
                )
                .and_then(|d| {
                    d.r2_direct_source_settings_for_case(&inputs, active, case.id(), level)
                })
                .and_then(|direct| {
                    EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs,
                        active,
                        level as u8,
                        direct,
                    )
                })
                .and_then(|effective| {
                    RunContext::from_canonical_invocation(
                        rendered.into_invocation(),
                        &inputs,
                        active,
                        effective,
                    )
                })
                .and_then(|context| crate::cell_current::parse_trace(&raw, case, active, &context))
                .unwrap_or_else(|e| panic!("{item} {name} level {level} trace: {e}"));
                traces.push(trace);
            }
        }
        let profile = rung_profile.as_ref().unwrap_or(&profile);
        let mut line = serde_json::json!({
            "event": key.0, "slew": key.1, "load": key.2, "condition": condition,
        });
        // Distances behind each control agreement check, per level.
        line["control_agreement"] = (0..3)
            .map(|level| {
                let settings = profile.level(level).unwrap();
                let (event, initial, last) =
                    (&traces[level], &traces[3 + level], &traces[6 + level]);
                serde_json::json!({
                    "initial_current_difference_a":
                        event.endpoints().initial_a() - initial.endpoints().initial_a(),
                    "final_current_difference_a":
                        event.endpoints().final_a() - last.endpoints().final_a(),
                    "current_tolerance_a": settings.control_agreement_current_a(),
                    "voltage_tolerance_v": settings.control_agreement_voltage_v(),
                })
            })
            .collect::<Vec<_>>()
            .into();
        // Activity charge of each role per level; the static controls must be
        // strictly below the profile's charge floor.
        let activity = |trace: &Trace| {
            metrics::measure(trace, &profile)
                .unwrap()
                .activity_charge_c()
        };
        line["charge_floor_c"] = profile.signal_floors().charge_floor_c().into();
        line["activity_charge_c"] = serde_json::json!({
            "event": (0..3).map(|l| activity(&traces[l])).collect::<Vec<_>>(),
            "initial_control": (0..3).map(|l| activity(&traces[3 + l])).collect::<Vec<_>>(),
            "final_control": (0..3).map(|l| activity(&traces[6 + l])).collect::<Vec<_>>(),
        });
        crate::cell_current::discontinuity::replay_diagnostics::take();
        let mut controls = Vec::new();
        let mut failures = Vec::new();
        for level in 0..3 {
            match crate::cell_current::check_controls(
                &traces[level],
                &traces[3 + level],
                &traces[6 + level],
                &profile,
            ) {
                Ok(control) => controls.push(control),
                Err(error) => failures.push(format!("controls level {level}: {error}")),
            }
        }
        if failures.is_empty() {
            let levels: [Trace; 3] = std::array::from_fn(|level| traces[level].clone());
            let controls: [_; 3] = controls.try_into().unwrap();
            line["assessment"] = match metrics::proposed_acceptance::assess_reference(
                &levels, &controls, &profile,
            ) {
                Err(error) => {
                    failures.push(format!("reference: {error}"));
                    serde_json::json!({"error": error.to_string()})
                }
                Ok(assessment) => {
                    let precision = serde_json::to_value(assessment.precision()).unwrap();
                    let validated = assessment.into_validated().is_ok();
                    if !validated {
                        failures.push("reference: precision rule failed".into());
                    }
                    serde_json::json!({"precision": precision, "precision_validated": validated})
                }
            };
        }
        line["state"] = if failures.is_empty() {
            "validated"
        } else {
            "invalid"
        }
        .into();
        line["failures"] = failures.into();
        line["comparison_diagnostics"] =
            crate::cell_current::discontinuity::replay_diagnostics::take().into();
        writeln!(output, "{line}").unwrap();
    }
}

/// Opt-in: save the uneven grid's held-out predictions before any reference
/// (`docs/development/uneven-grid-held-out-design.md`). Reads the assembled
/// model archive and writes `case-NNNN.json` per held-out condition, then
/// `index.json` last. Launches nothing.
///
/// - `POWERSCOPE_UNEVEN_PREDICTION_ARCHIVE`: the assembly directory
///   (`summary.json`, `library/`)
/// - `POWERSCOPE_UNEVEN_PREDICTION_SUMMARY_SHA256`, `..._MODEL_SHA256`
/// - `POWERSCOPE_UNEVEN_PREDICTION_OUTPUT`: a new directory
/// - `POWERSCOPE_UNEVEN_PREDICTION_SET=lower`: the fresh set of
///   `docs/development/uneven-grid-lower-cells-design.md`; `=refined`: the
///   refined drawn set of `docs/development/uneven-grid-refined-held-out-design.md`
///   from the format 7 refined model; otherwise the first
#[test]
#[ignore = "prepares predictions from the retained uneven-grid model; no native execution"]
fn uneven_held_out_prediction_preparation() {
    use crate::cell_current::{uneven_grid, HeldOutSet};
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is required"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixture = |name: &str| fs::read(root.join("fixtures/cell-current").join(name)).unwrap();
    let archive = PathBuf::from(env("POWERSCOPE_UNEVEN_PREDICTION_ARCHIVE"));
    let summary_bytes = fs::read(archive.join("summary.json")).unwrap();
    assert_eq!(
        hex(&summary_bytes),
        env("POWERSCOPE_UNEVEN_PREDICTION_SUMMARY_SHA256")
    );
    let summary: serde_json::Value = serde_json::from_slice(&summary_bytes).unwrap();
    let chosen = std::env::var("POWERSCOPE_UNEVEN_PREDICTION_SET");
    let lower = chosen.as_deref() == Ok("lower");
    // The refined drawn set (`docs/development/uneven-grid-refined-held-out-design.md`)
    // is predicted by the format 7 refined model on the refined inputs.
    let refined = chosen.as_deref() == Ok("refined");
    assert_eq!(
        summary["format"],
        if refined {
            "powerscope-cell-current-refined-model-assembly-v1"
        } else {
            "powerscope-cell-current-model-assembly-v1"
        }
    );
    assert_eq!(summary["outcome"], "assembled");
    let (set, set_name, coordinates, fill_adjacent_count) = if refined {
        (
            HeldOutSet::RefinedDrawn,
            "refined_drawn",
            events::REFINED_DRAWN_COORDINATES_SHA256,
            0,
        )
    } else if lower {
        (
            HeldOutSet::UnevenLowerCellCentres,
            "uneven_lower_cell_centres",
            events::UNEVEN_LOWER_CELL_CENTRES_COORDINATES_SHA256,
            0,
        )
    } else {
        (
            HeldOutSet::UnevenCellCentres,
            "uneven_cell_centres",
            events::UNEVEN_CELL_CENTRES_COORDINATES_SHA256,
            1,
        )
    };
    let inputs = parse_inputs(&fixture(if refined {
        "input-manifest-r2-calibration-uneven-refined.json"
    } else {
        "input-manifest-r2-calibration-uneven-grid.json"
    }))
    .unwrap()
    .with_held_out_set(set)
    .unwrap();
    let base_inputs =
        parse_inputs(&fixture("input-manifest-r2-calibration-fine-grid.json")).unwrap();
    let base = parse_profile(
        &fixture("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
        &base_inputs,
    )
    .unwrap();
    let policy = if refined {
        uneven_grid::REFINED_POLICY_BYTES
    } else {
        uneven_grid::POLICY_BYTES
    };
    let profile = uneven_grid::parse(policy, &inputs, &base_inputs, &base).unwrap();
    assert_eq!(
        summary["input_manifest_sha256"],
        inputs.original_bytes_sha256().as_str()
    );
    assert_eq!(summary["profile_sha256"], profile.profile_sha256().as_str());
    let mut bytes = Vec::new();
    for (i, chunk) in summary["library"]["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let path = format!("library/chunk-{i:04}.bin");
        assert_eq!(chunk["path"], path);
        let part = fs::read(archive.join(&path)).unwrap();
        assert_eq!(part.len() as u64, chunk["byte_len"].as_u64().unwrap());
        assert_eq!(
            hex(&part),
            summary["artifact_sha256"][&path].as_str().unwrap()
        );
        bytes.extend(part);
    }
    let expected = env("POWERSCOPE_UNEVEN_PREDICTION_MODEL_SHA256");
    assert_eq!(hex(&bytes), expected);
    assert_eq!(summary["library"]["sha256"], expected);
    let hash = crate::cell_current::types::Sha256::try_new(expected, "model").unwrap();
    let model = crate::cell_current::model::Model::parse(&bytes, &hash, &inputs, &profile).unwrap();
    drop(bytes);
    if refined {
        assert_eq!(model.format_version(), 7);
    }
    let cases = events::cases(&inputs, CaseKind::HeldOut).unwrap();
    assert_eq!(cases.len(), 336);
    assert_eq!(
        hex(cases
            .iter()
            .map(|case| {
                format!(
                    "{},{},{},{:016x},{:016x}\n",
                    case.id().event().get(),
                    case.id().slew_index(),
                    case.id().load_index(),
                    case.slew_s().to_bits(),
                    case.load_f().to_bits()
                )
            })
            .collect::<String>()
            .as_bytes()),
        coordinates
    );
    // A condition is fill-adjacent when a corner of its model cell is one of
    // the assembly's filled nodes.
    let calibration = events::cases(&inputs, CaseKind::Calibration).unwrap();
    let filled: Vec<(u64, u64, u64)> = summary["fills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fill| {
            let c = &fill["condition"];
            (
                c[0].as_u64().unwrap(),
                c[1].as_u64().unwrap(),
                c[2].as_u64().unwrap(),
            )
        })
        .collect();
    let fill_adjacent = |case: &crate::cell_current::Case| {
        let nodes: Vec<_> = calibration
            .iter()
            .filter(|node| node.id().event() == case.id().event())
            .collect();
        let bracket =
            |value: f64, coordinate: &dyn Fn(&&crate::cell_current::Case) -> (f64, u8)| {
                let mut axis: Vec<(f64, u8)> = nodes.iter().map(coordinate).collect();
                axis.sort_by(|a, b| a.0.total_cmp(&b.0));
                axis.dedup();
                let cell = axis
                    .windows(2)
                    .find(|pair| pair[0].0 < value && value < pair[1].0)
                    .unwrap();
                [cell[0].1, cell[1].1]
            };
        let slews = bracket(case.slew_s(), &|n| (n.slew_s(), n.id().slew_index()));
        let loads = bracket(case.load_f(), &|n| (n.load_f(), n.id().load_index()));
        filled.iter().any(|(event, slew, load)| {
            *event == u64::from(case.id().event().get())
                && slews.iter().any(|s| u64::from(*s) == *slew)
                && loads.iter().any(|l| u64::from(*l) == *load)
        })
    };
    let output = PathBuf::from(env("POWERSCOPE_UNEVEN_PREDICTION_OUTPUT"));
    fs::create_dir(&output).unwrap();
    let mut index = Vec::new();
    for (i, case) in cases.iter().enumerate() {
        let prediction = model.predict(case).unwrap();
        let adjacent = fill_adjacent(case);
        let value = serde_json::json!({
            "format": "powerscope-preparation-prediction-v1", "case_id": prediction.case_id(),
            "slew_s": case.slew_s(), "load_f": case.load_f(),
            "input_manifest_sha256": prediction.input_manifest_sha256(),
            "profile_sha256": prediction.profile_sha256(), "model_sha256": prediction.model_sha256(),
            "source_sha256": prediction.source_sha256(), "time_unit": "s", "current_unit": "a",
            "points": prediction.supply_current_a().points().iter().map(|p| [p.t_s(), p.value()]).collect::<Vec<_>>(),
            "initial_current_a": prediction.endpoints().initial_a(), "final_current_a": prediction.endpoints().final_a(),
            "held_out_set": set_name, "fill_adjacent": adjacent,
        });
        let encoded = serde_json::to_vec(&value).unwrap();
        assert!(encoded.len() <= crate::cell_current::evidence::MAX_CASE_ARTIFACT_BYTES);
        let path = format!("case-{i:04}.json");
        fs::File::create_new(output.join(&path))
            .unwrap()
            .write_all(&encoded)
            .unwrap();
        assert_eq!(fs::read(output.join(&path)).unwrap(), encoded);
        index.push(serde_json::json!({"case_id": case.id(), "path": path, "byte_len": encoded.len(), "sha256": hex(&encoded), "fill_adjacent": adjacent}));
    }
    assert_eq!(
        index
            .iter()
            .filter(|row| row["fill_adjacent"] == true)
            .count(),
        fill_adjacent_count
    );
    // The index is last: an interrupted export cannot look complete. Its
    // presence does not authorize references or constitute an accuracy result.
    let value = serde_json::json!({
        "format": "powerscope-preparation-prediction-index-v1", "phase": "prediction_preparation",
        "accuracy_claim": "not_evaluated", "native_references_generated": 0,
        "final_acceptance_approved": false, "model_sha256": model.sha256(),
        "model_assembly_summary_sha256": hex(&summary_bytes),
        "held_out_set": set_name,
        "held_out_coordinates_sha256": coordinates,
        "predictions": index,
    });
    let encoded = serde_json::to_vec_pretty(&value).unwrap();
    fs::File::create_new(output.join("index.json"))
        .unwrap()
        .write_all(&encoded)
        .unwrap();
}
