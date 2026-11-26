//! Calibration profile for the uneven factor-2 grid
//! (`docs/development/uneven-grid-calibration-plan.md`). It inherits every
//! candidate54 calibration recipe, without the 7 x 7 grid's coordinate
//! overrides, on the pilot's longer window and the uneven-grid inputs.

use super::types::{CalibrationGrid, Sha256, TraceLimits};
use super::{Error, InputManifest, ReferenceProfile, Result};
use sha2::{Digest, Sha256 as DigestSha256};

pub(crate) const POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-calibration-policy.json");
/// The refined grid's profile (`docs/development/uneven-grid-refined-plan.md`):
/// the same derivation on the refined inputs.
pub(crate) const REFINED_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-calibration-policy.json");
const END_S: f64 = 16e-9;
/// The r2-3 pilot's largest raw at the same +16 ns window was 28.0 MB.
pub(crate) const RAW_BYTE_CAP: usize = 48 * 1024 * 1024;
pub(crate) const MAXIMUM_SAMPLES: usize = 1_000_000;

/// Parse only an exact checked policy, the uneven grid's or the refined
/// grid's, with the candidate54 base parsed on its own fine-grid inputs. This
/// grants no native admission.
pub(crate) fn parse(
    bytes: &[u8],
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    let (format, grid) = if bytes == POLICY_BYTES {
        (
            "powerscope-uneven-grid-calibration-policy-v1",
            CalibrationGrid::UnevenFactorTwo,
        )
    } else if bytes == REFINED_POLICY_BYTES {
        (
            "powerscope-uneven-refined-calibration-policy-v1",
            CalibrationGrid::UnevenRefined,
        )
    } else {
        return Err(Error::input(
            "uneven-grid calibration policy differs from the checked proposal",
        ));
    };
    let dto: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::input("invalid uneven-grid calibration policy JSON"))?;
    let limits = inputs.phase_limits().calibration();
    let uneven_identity = format!("{:x}", DigestSha256::digest(POLICY_BYTES));
    if dto["format"] != format
        || (grid == CalibrationGrid::UnevenRefined
            && dto["uneven_grid_policy_sha256"] != uneven_identity.as_str())
        || dto["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || dto["base_input_manifest_sha256"] != base_inputs.original_bytes_sha256().as_str()
        || dto["base_profile_sha256"] != base.profile_sha256().as_str()
        || inputs.calibration_grid() != grid
        || dto["analysis_window_end_s"].as_f64().map(f64::to_bits) != Some(END_S.to_bits())
        || dto["final_settling_window_s"] != serde_json::json!([15e-9, 16e-9])
        || dto["raw_byte_cap"] != RAW_BYTE_CAP
        || dto["maximum_samples"] != MAXIMUM_SAMPLES
        || limits.raw_byte_cap() != RAW_BYTE_CAP as u64
        || limits.maximum_samples() != MAXIMUM_SAMPLES as u64
        || dto["conditions"] != grid.calibration_conditions()
        || dto["requests"] != grid.calibration_invocations()
    {
        return Err(Error::input(
            "uneven-grid calibration policy identity or scope mismatch",
        ));
    }
    base.verify_inputs(base_inputs)?;
    let identity = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "uneven-grid calibration policy hash",
    )?;
    base.for_uneven_calibration(
        identity,
        inputs,
        TraceLimits::try_new(RAW_BYTE_CAP, MAXIMUM_SAMPLES)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::{
        deck::render_deck, events, parse_inputs, parse_profile, process, Case, CaseKind, Cell,
        EventId,
    };

    fn fixture() -> (
        InputManifest,
        InputManifest,
        ReferenceProfile,
        ReferenceProfile,
    ) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
        let read = |name: &str| std::fs::read(root.join(name)).unwrap();
        let inputs = parse_inputs(&read("input-manifest-r2-calibration-uneven-grid.json")).unwrap();
        let base_inputs =
            parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
        let base = parse_profile(
            &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
            &base_inputs,
        )
        .unwrap();
        let profile = parse(POLICY_BYTES, &inputs, &base_inputs, &base).unwrap();
        (inputs, base_inputs, base, profile)
    }

    fn case_at(inputs: &InputManifest, kind: CaseKind, event: u16, slew: u8, load: u8) -> Case {
        events::cases(inputs, kind)
            .unwrap()
            .into_iter()
            .find(|case| {
                case.id().event().get() == event
                    && case.id().slew_index() == slew
                    && case.id().load_index() == load
            })
            .unwrap()
    }

    #[test]
    fn profile_binds_the_uneven_inputs_and_extends_only_the_window() {
        let (inputs, base_inputs, base, profile) = fixture();
        assert!(profile.uneven_calibration());
        assert!(!profile.pilot_reference() && !profile.proposed_acceptance_reference());
        assert_eq!(
            profile.profile_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(POLICY_BYTES))
        );
        assert_eq!(
            profile.calibration_base_profile_sha256(),
            Some(base.profile_sha256())
        );
        assert_eq!(profile.policy_sha256(), base.policy_sha256());
        profile.verify_inputs(&inputs).unwrap();
        assert!(profile.verify_inputs(&base_inputs).is_err());
        assert_eq!(profile.trace_limits().raw_byte_cap(), RAW_BYTE_CAP);
        assert_eq!(profile.trace_limits().maximum_samples(), MAXIMUM_SAMPLES);
        for event in events::catalogue() {
            let grid = profile.event_grid(event.id()).unwrap();
            let base_grid = base.event_grid(event.id()).unwrap();
            assert_eq!(grid.analysis_window().end_s(), 16e-9);
            let n = base_grid.time_grid_s().len();
            assert_eq!(grid.time_grid_s().len(), n + 1000);
            assert_eq!(&grid.time_grid_s()[..n], base_grid.time_grid_s());
        }
        assert_eq!(
            profile.final_control_recipe().settling_window().start_s(),
            15e-9
        );
        // Only the exact policy, inputs and base derive it, and only once.
        assert!(parse(b"{}", &inputs, &base_inputs, &base).is_err());
        assert!(parse(POLICY_BYTES, &base_inputs, &base_inputs, &base).is_err());
        assert!(parse(POLICY_BYTES, &inputs, &base_inputs, &profile).is_err());
        assert!(profile
            .for_uneven_calibration(
                base.profile_sha256().clone(),
                &inputs,
                profile.trace_limits()
            )
            .is_err());
    }

    #[test]
    fn decks_keep_each_role_recipe_without_7x7_coordinate_overrides() {
        let (inputs, base_inputs, base, profile) = fixture();
        // The grid corner is the 7 x 7 corner: decks differ only in the stop
        // time, comments and each source's final hold, for every cell and role.
        for event in [0, 2, 10, 34, 36] {
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                let mine = case_at(&inputs, kind, event, 0, 0);
                let theirs = case_at(&base_inputs, kind, event, 0, 0);
                assert_eq!(mine.slew_s(), theirs.slew_s());
                assert_eq!(mine.load_f(), theirs.load_f());
                for level in 0..3 {
                    let a = render_deck(&inputs, &profile, &mine, level).unwrap();
                    let b = render_deck(&base_inputs, &base, &theirs, level).unwrap();
                    assert_eq!(a.lines().count(), b.lines().count());
                    for (x, y) in a.lines().zip(b.lines()).filter(|(x, y)| x != y) {
                        if x.starts_with(".tran") || x.starts_with('*') {
                            continue;
                        }
                        let xs: Vec<_> = x.split_whitespace().collect();
                        let ys: Vec<_> = y.split_whitespace().collect();
                        let n = xs.len();
                        assert!(
                            x.contains("PWL(")
                                && n == ys.len()
                                && xs[..n - 2] == ys[..n - 2]
                                && xs[n - 1] == ys[n - 1],
                            "unexpected deck difference: {x}"
                        );
                        let hold: f64 = xs[n - 2].parse().unwrap();
                        let base_hold: f64 = ys[n - 2].parse().unwrap();
                        assert!((hold - base_hold - 8e-9).abs() < 1e-18, "{x}");
                    }
                }
            }
        }
        // Clock-buffer event 34 at 755 ps and its center load is the 7 x 7
        // point (3, 3), whose finest switching call has a retained override;
        // here it is (7, 11) and keeps the role's default recipe.
        let override_point = case_at(&base_inputs, CaseKind::Calibration, 34, 3, 3);
        let same_point = case_at(&inputs, CaseKind::Calibration, 34, 7, 11);
        assert_eq!(override_point.slew_s(), same_point.slew_s());
        assert_eq!(override_point.load_f(), same_point.load_f());
        let cell = Some(Cell::Clkbuf16);
        let kind = Some(CaseKind::Calibration);
        let default = process::calibration_precision_for_invocation(&base, 2, cell, kind).unwrap();
        let overridden = process::calibration_precision_for_case(
            &base,
            2,
            cell,
            kind,
            Some(override_point.id()),
        )
        .unwrap();
        assert_ne!(overridden, default);
        for case in [
            &same_point,
            &case_at(&inputs, CaseKind::Calibration, 34, 3, 3),
        ] {
            assert_eq!(
                process::calibration_precision_for_case(&profile, 2, cell, kind, Some(case.id()))
                    .unwrap(),
                default
            );
            assert_eq!(
                process::calibration_device_bypass_for_case(
                    &profile,
                    2,
                    cell,
                    kind,
                    Some(case.id())
                )
                .unwrap(),
                Some(false)
            );
        }
        // Pilot and held-out cases are refused, and a role must match its case.
        let pilot = crate::cell_current::CaseId::try_new(
            EventId::try_new(12).unwrap(),
            CaseKind::Pilot,
            0,
            0,
        )
        .unwrap();
        assert!(process::calibration_precision_for_case(
            &profile,
            0,
            Some(Cell::Mux2_2),
            Some(CaseKind::Pilot),
            Some(&pilot)
        )
        .is_err());
        let held_out = &events::cases(&inputs, CaseKind::HeldOut).unwrap()[0];
        assert!(process::calibration_precision_for_case(
            &profile,
            0,
            Some(Cell::Inv1),
            Some(CaseKind::HeldOut),
            Some(held_out.id())
        )
        .is_err());
        assert!(process::calibration_precision_for_case(
            &profile,
            0,
            Some(Cell::Inv1),
            Some(CaseKind::CalibrationFinalControl),
            Some(case_at(&inputs, CaseKind::Calibration, 0, 0, 0).id())
        )
        .is_err());
    }
}

/// Preparation harness: render every uneven-grid request once and report the
/// distinct decks by role. It also writes the request-to-deck matrix when
/// `POWERSCOPE_UNEVEN_MATRIX_OUTPUT` names a new file. No simulator runs.
#[cfg(test)]
mod deck_matrix {
    use super::*;
    use crate::cell_current::{deck::render_checked_deck, events, parse_inputs, parse_profile};
    use crate::cell_current::{CaseKind, InvocationPhase};
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    #[ignore = "renders all 102,762 uneven-grid decks (about a minute in release)"]
    fn uneven_grid_deck_matrix() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
        let read = |name: &str| std::fs::read(root.join(name)).unwrap();
        let inputs = parse_inputs(&read("input-manifest-r2-calibration-uneven-grid.json")).unwrap();
        let base_inputs =
            parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json")).unwrap();
        let base = parse_profile(
            &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
            &base_inputs,
        )
        .unwrap();
        let profile = parse(POLICY_BYTES, &inputs, &base_inputs, &base).unwrap();
        let mut cases = BTreeMap::new();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for case in events::cases(&inputs, kind).unwrap() {
                cases.insert(case.id().clone(), case);
            }
        }
        let keys = events::invocation_inventory_for_grid(
            InvocationPhase::Calibration,
            inputs.calibration_grid(),
        )
        .unwrap();
        let mut rows = Vec::new();
        let mut users: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        let mut switching = BTreeSet::new();
        let mut controls = BTreeSet::new();
        for (ordinal, key) in keys.keys().iter().enumerate() {
            let id = crate::cell_current::CaseId::try_new(
                key.event(),
                key.kind(),
                key.slew_index(),
                key.load_index(),
            )
            .unwrap();
            let deck = render_checked_deck(&inputs, &profile, &cases[&id], key.level() as usize)
                .unwrap()
                .into_invocation()
                .deck_sha256()
                .as_str()
                .to_owned();
            users.entry(deck.clone()).or_default().insert(ordinal / 9);
            if key.kind() == CaseKind::Calibration {
                switching.insert(deck.clone());
            } else {
                controls.insert(deck.clone());
            }
            rows.push(serde_json::json!({"ordinal": ordinal, "key": key, "deck_sha256": deck}));
        }
        let shared_switching = switching
            .iter()
            .filter(|deck| users[*deck].len() > 1)
            .count();
        let mixed = switching.intersection(&controls).count();
        let summary = serde_json::json!({
            "requests": rows.len(),
            "distinct_decks": users.len(),
            "distinct_switching_decks": switching.len(),
            "distinct_control_decks": controls.len(),
            "switching_decks_shared_by_conditions": shared_switching,
            "decks_used_as_switching_and_control": mixed,
            "largest_control_condition_count": controls.iter().map(|deck| users[deck].len()).max(),
        });
        println!("{summary}");
        assert_eq!(rows.len(), 102_762);
        assert_eq!(switching.len(), 34_254);
        assert_eq!(
            shared_switching, 0,
            "the retention rule relies on unshared switching decks"
        );
        assert_eq!(mixed, 0);
        if let Some(path) = std::env::var_os("POWERSCOPE_UNEVEN_MATRIX_OUTPUT") {
            let bytes = serde_json::to_vec(&serde_json::json!({
                "format": "powerscope-uneven-calibration-deck-matrix-v1",
                "input_manifest_sha256": inputs.original_bytes_sha256(),
                "profile_sha256": profile.profile_sha256(),
                "summary": summary,
                "requests": rows,
            }))
            .unwrap();
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap();
            std::io::Write::write_all(&mut file, &bytes).unwrap();
        }
    }
}
