//! A separate proposed held-out reference identity. Parsing this fixed settings
//! policy is not native admission; legacy calibration admission rejects it.

use super::types::{HeldOutSet, Sha256};
use super::{Error, InputManifest, ReferenceProfile, Result};
use sha2::{Digest, Sha256 as DigestSha256};

pub(crate) const POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-held-out-full53-proposed.json"
);
pub(crate) const CANDIDATE_SHA256: &str =
    "3d38f66cb783bf5ab9fc199c09d9fc7a407b8f071cd8a3f9a204ca64429f3912";
pub(crate) const FULL54_POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-held-out-full54-proposed.json"
);
pub(crate) const FULL54_CANDIDATE_SHA256: &str =
    "38737f189403603948dabb9c3672333adb67af68a0d374216f6bdcc42f5fda75";
pub(crate) const OUTER_TWELFTHS_POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-held-out-full54-outer-twelfths-proposed.json"
);
pub(crate) const INPUTS_SHA256: &str =
    "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd";
pub(crate) const ADJACENT_TIMING_BOUND_S: f64 = 2e-12;
/// The uneven grid's held-out reference policy
/// (`docs/development/uneven-grid-held-out-design.md`).
pub(crate) const UNEVEN_POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-held-out-uneven-grid-proposed.json"
);
/// The fresh set's policy (`docs/development/uneven-grid-lower-cells-design.md`),
/// the same in every field but the set and the static-control limit.
pub(crate) const UNEVEN_LOWER_POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-held-out-uneven-lower-cells-proposed.json"
);
/// The refined grid's drawn set's policy
/// (`docs/development/uneven-grid-refined-held-out-design.md`): the fresh set's
/// rule and limits on the refined inputs and model, with event comparison
/// revision 15 in the main pass and every retry rung.
pub(crate) const REFINED_DRAWN_POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-held-out-refined-drawn-proposed.json"
);
/// The aligned refined model `uneven-refined-aligned-model-20261109-r2-1`
/// (format 7) and its assembly summary.
pub(crate) const REFINED_CANDIDATE_SHA256: &str =
    "34d48aab3d368452573ddc7c3e896345eff35f7c656a1be352108642c0d42764";
pub(crate) const REFINED_ASSEMBLY_SUMMARY_SHA256: &str =
    "932c26dd0890ebaa1bfb738a3f99a1abc209adb0151d286e5d067b0ebef485b4";
/// No cell of the drawn set has a filled or rerun-validated corner.
pub(crate) const REFINED_FILL_ADJACENT: [(u16, u8, u8); 0] = [];
/// 1.25 nA over the 24 ns window: the same mean current as the charge floor
/// over the 16 ns window it was first applied to.
pub(crate) const UNEVEN_LOWER_STATIC_CONTROL_LIMIT_C: f64 = 3e-17;
/// The assembled uneven-grid model `uneven-model-20261028-r2-1` and its summary.
pub(crate) const UNEVEN_CANDIDATE_SHA256: &str =
    "3cc94429e5b9936028084b526357239834270677df0a938d4433e3c46d0dda76";
pub(crate) const UNEVEN_ASSEMBLY_SUMMARY_SHA256: &str =
    "3c726c32558e73f9e7801ea6db9179caf6a16e1a342b7b2c5bb97b47ecf36928";
/// The held-out conditions whose model cell has a filled corner, as
/// (event, slew index, load index). They are graded and reported apart from
/// the main result.
pub(crate) const UNEVEN_FILL_ADJACENT: [(u16, u8, u8); 1] = [(23, 0, 0)];
/// No cell of the fresh set has a filled corner.
pub(crate) const UNEVEN_LOWER_FILL_ADJACENT: [(u16, u8, u8); 0] = [];
/// Frozen by `events` tests for the approved outer-twelfths coordinates.
pub(crate) const OUTER_TWELFTHS_COORDINATES_SHA256: &str =
    "93911ec6ef6fab5c34ace6fec7d5fc44bc6a6f0ca1e43bbc333ea12c8c63939c";

/// Only the exact checked proposal is recognized. A future frozen contract
/// must bind its complete bytes plus the original base/candidate identities.
pub(crate) fn parse(
    bytes: &[u8],
    inputs: &InputManifest,
    base: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    parse_policy(
        bytes,
        POLICY_BYTES,
        CANDIDATE_SHA256,
        inputs,
        base,
        Variant::Quarter,
    )
}

/// Candidate54 has its own proposal bytes. The full53 proposal is unchanged;
/// neither parser supplies a native approval capability.
pub(crate) fn parse_full54(
    bytes: &[u8],
    inputs: &InputManifest,
    base: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    parse_policy(
        bytes,
        FULL54_POLICY_BYTES,
        FULL54_CANDIDATE_SHA256,
        inputs,
        base,
        Variant::Quarter,
    )
}

/// Candidate54 on the user-approved fresh outer-twelfths coordinates, with
/// the scaled raw-difference precision rule. Inputs must already select that
/// set; parsing grants no native approval.
pub(crate) fn parse_outer_twelfths(
    bytes: &[u8],
    inputs: &InputManifest,
    base: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    parse_policy(
        bytes,
        OUTER_TWELFTHS_POLICY_BYTES,
        FULL54_CANDIDATE_SHA256,
        inputs,
        base,
        Variant::OuterTwelfths,
    )?
    .with_outer_twelfths_scaled_raw_policy()
}

/// The policy bytes bound to one uneven held-out set.
pub(crate) fn uneven_policy_bytes(set: HeldOutSet) -> Option<&'static [u8]> {
    match set {
        HeldOutSet::UnevenCellCentres => Some(UNEVEN_POLICY_BYTES),
        HeldOutSet::UnevenLowerCellCentres => Some(UNEVEN_LOWER_POLICY_BYTES),
        HeldOutSet::RefinedDrawn => Some(REFINED_DRAWN_POLICY_BYTES),
        HeldOutSet::Quarter | HeldOutSet::OuterTwelfths => None,
    }
}

/// The uneven grid's held-out policy, derived from the exact uneven-grid
/// calibration profile. Inputs must already select the policy's own set;
/// parsing grants no native approval.
pub(crate) fn parse_uneven(
    bytes: &[u8],
    inputs: &InputManifest,
    calibration: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    if bytes.len() > 16 * 1024 || uneven_policy_bytes(inputs.held_out_set()) != Some(bytes) {
        return Err(Error::input(
            "held-out reference policy differs from the checked proposal",
        ));
    }
    let lower = inputs.held_out_set() == HeldOutSet::UnevenLowerCellCentres;
    let refined = inputs.held_out_set().is_refined();
    let manifest = if refined {
        super::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256
    } else {
        super::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256
    };
    if inputs.original_bytes_sha256().as_str() != manifest {
        return Err(Error::input(
            "the uneven held-out policy requires the uneven-grid inputs and cell-centre set",
        ));
    }
    calibration.verify_inputs(inputs)?;
    let dto: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::input("invalid held-out reference policy JSON"))?;
    let first = super::events::catalogue()
        .into_iter()
        .next()
        .ok_or_else(|| Error::input("the event catalogue is empty"))?
        .id();
    let window = calibration.event_grid(first)?.analysis_window();
    let settling = calibration.final_control_recipe().settling_window();
    let (format, set, coordinates, fill_adjacent, control_limit) = if refined {
        (
            "powerscope-refined-grid-held-out-reference-policy-v1",
            "refined_drawn",
            super::events::REFINED_DRAWN_COORDINATES_SHA256,
            serde_json::json!(REFINED_FILL_ADJACENT),
            Some(UNEVEN_LOWER_STATIC_CONTROL_LIMIT_C),
        )
    } else if lower {
        (
            "powerscope-uneven-grid-held-out-reference-policy-v2",
            "uneven_lower_cell_centres",
            super::events::UNEVEN_LOWER_CELL_CENTRES_COORDINATES_SHA256,
            serde_json::json!(UNEVEN_LOWER_FILL_ADJACENT),
            Some(UNEVEN_LOWER_STATIC_CONTROL_LIMIT_C),
        )
    } else {
        (
            "powerscope-uneven-grid-held-out-reference-policy-v1",
            "uneven_cell_centres",
            super::events::UNEVEN_CELL_CENTRES_COORDINATES_SHA256,
            serde_json::json!(UNEVEN_FILL_ADJACENT),
            None,
        )
    };
    if dto["format"] != format
        || dto["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || dto["calibration_profile_sha256"] != calibration.profile_sha256().as_str()
        || dto["base_profile_sha256"]
            != super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
        || dto["candidate_sha256"]
            != if refined {
                REFINED_CANDIDATE_SHA256
            } else {
                UNEVEN_CANDIDATE_SHA256
            }
        || dto["model_assembly_summary_sha256"]
            != if refined {
                REFINED_ASSEMBLY_SUMMARY_SHA256
            } else {
                UNEVEN_ASSEMBLY_SUMMARY_SHA256
            }
        || (refined
            && (dto["event_comparison"]
                != "revision_15_corner_step_ends_in_the_main_pass_and_every_retry_rung"
                || dto["held_out_points_sha256"] != super::events::REFINED_HELD_OUT_POINTS_SHA256))
        || (!refined && !dto["event_comparison"].is_null())
        || dto["recipe"]
            != "uneven_grid_calibration_recipes_candidate54_defaults_without_coordinate_overrides"
        || dto["roles"] != "held_out_event_and_matching_initial_final_controls_only"
        || dto["held_out_set"] != set
        || dto["held_out_coordinates_sha256"] != coordinates
        || dto["static_control_quiescence"]["charge_c"]
            .as_f64()
            .map(f64::to_bits)
            != control_limit.map(f64::to_bits)
        || dto["adjacent_activity_timing_bound_s"]
            .as_f64()
            .map(f64::to_bits)
            != Some(ADJACENT_TIMING_BOUND_S.to_bits())
        || dto["analysis_window_end_s"].as_f64().map(f64::to_bits)
            != Some(window.end_s().to_bits())
        || dto["final_settling_window_s"]
            != serde_json::json!([settling.start_s(), settling.end_s()])
        || dto["reference_precision"]["ceilings"]
            != "one_tenth_of_each_comparison_allowance_for_the_finest_reference_never_below_the_fixed_ceilings"
        || dto["reference_precision"]["representation_residuals"]
            != "required_but_excluded_from_precision_terms"
        || dto["reference_precision"]["static_control_activity"]
            != "reported_not_gated_control_convergence_budgets_apply"
        || dto["failed_reference_retries"]["rerun_policy_sha256"]
            != format!(
                "{:x}",
                DigestSha256::digest(super::uneven_rerun::POLICY_BYTES)
            )
        || dto["failed_reference_retries"]["rungs"]
            != serde_json::json!(super::uneven_rerun::RUNGS
                .iter()
                .map(|rung| rung.id.to_string())
                .collect::<Vec<_>>())
        || dto["failed_reference_retries"]["maximum_conditions"]
            != super::types::UNEVEN_ACCEPTANCE_MAX_RETRIED_CONDITIONS
        || dto["fill_adjacent_conditions"] != fill_adjacent
    {
        return Err(Error::input(
            "uneven held-out policy identity, set, rule or retry mismatch",
        ));
    }
    let identity = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "held-out reference policy hash",
    )?;
    let profile = calibration.for_uneven_acceptance_reference(
        identity,
        inputs.held_out_set(),
        control_limit,
    )?;
    verify_policy_settings(&dto, &profile)?;
    Ok(profile)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    Quarter,
    OuterTwelfths,
}

fn parse_policy(
    bytes: &[u8],
    expected: &[u8],
    candidate: &str,
    inputs: &InputManifest,
    base: &ReferenceProfile,
    variant: Variant,
) -> Result<ReferenceProfile> {
    if bytes.len() > 16 * 1024 || bytes != expected {
        return Err(Error::input(
            "held-out reference policy differs from the checked proposal",
        ));
    }
    let (set, format) = match variant {
        Variant::Quarter => (
            HeldOutSet::Quarter,
            "powerscope-held-out-reference-policy-v1",
        ),
        Variant::OuterTwelfths => (
            HeldOutSet::OuterTwelfths,
            "powerscope-held-out-reference-policy-v2",
        ),
    };
    if inputs.held_out_set() != set {
        return Err(Error::input(
            "held-out reference policy does not match the selected held-out set",
        ));
    }
    base.verify_inputs(inputs)?;
    if inputs.original_bytes_sha256().as_str() != INPUTS_SHA256 {
        return Err(Error::input(
            "held-out reference policy requires the original full53 inputs",
        ));
    }
    let dto: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::input("invalid held-out reference policy JSON"))?;
    if dto["format"] != format
        || dto["input_manifest_sha256"] != INPUTS_SHA256
        || dto["base_profile_sha256"] != base.profile_sha256().as_str()
        || dto["candidate_sha256"] != candidate
        || dto["recipe"] != "full53_default_cell_recipes_without_calibration_coordinate_overrides"
        || dto["roles"] != "held_out_event_and_matching_initial_final_controls_only"
        || dto["adjacent_activity_timing_bound_s"]
            .as_f64()
            .map(f64::to_bits)
            != Some(ADJACENT_TIMING_BOUND_S.to_bits())
    {
        return Err(Error::input(
            "held-out policy identity or fixed recipe mismatch",
        ));
    }
    if variant == Variant::OuterTwelfths
        && (dto["held_out_set"] != "outer_twelfths_cell_centers"
            || dto["held_out_coordinates_sha256"] != OUTER_TWELFTHS_COORDINATES_SHA256
            || dto["reference_precision"]["ceilings"]
                != "one_tenth_of_each_comparison_allowance_for_the_finest_reference_never_below_the_fixed_ceilings"
            || dto["reference_precision"]["representation_residuals"]
                != "required_but_excluded_from_precision_terms"
            || dto["reference_precision"]["static_control_activity"]
                != "reported_not_gated_control_convergence_budgets_apply")
    {
        return Err(Error::input(
            "outer-twelfths policy set or precision rule mismatch",
        ));
    }
    let identity = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "held-out reference policy hash",
    )?;
    let profile = base.for_proposed_acceptance_reference(identity)?;
    verify_policy_settings(&dto, &profile)?;
    Ok(profile)
}

/// The policy's stated floors, budgets and trace caps must equal what its
/// adapter derived.
fn verify_policy_settings(dto: &serde_json::Value, profile: &ReferenceProfile) -> Result<()> {
    let event = profile.event_numerical_budgets();
    let control = profile.control_numerical_budgets();
    let floors = profile.signal_floors();
    for (group, key, value) in [
        ("signal_floors", "noise_voltage_v", floors.noise_voltage_v()),
        ("signal_floors", "current_floor_a", floors.current_floor_a()),
        ("signal_floors", "charge_floor_c", floors.charge_floor_c()),
        (
            "event_numerical_budgets",
            "maximum_current_difference_a",
            event.maximum_current_difference_a(),
        ),
        (
            "event_numerical_budgets",
            "integrated_current_difference_c",
            event.integrated_current_difference_c(),
        ),
        (
            "event_numerical_budgets",
            "total_energy_difference_j",
            event.total_energy_difference_j(),
        ),
        (
            "event_numerical_budgets",
            "resampling_current_difference_a",
            event.resampling_current_difference_a(),
        ),
        (
            "control_numerical_budgets",
            "maximum_current_difference_a",
            control.maximum_current_difference_a(),
        ),
        (
            "control_numerical_budgets",
            "integrated_current_difference_c",
            control.integrated_current_difference_c(),
        ),
        (
            "control_numerical_budgets",
            "total_energy_difference_j",
            control.total_energy_difference_j(),
        ),
        (
            "control_numerical_budgets",
            "initial_endpoint_difference_a",
            control.initial_endpoint_difference_a(),
        ),
        (
            "control_numerical_budgets",
            "final_endpoint_difference_a",
            control.final_endpoint_difference_a(),
        ),
    ] {
        if dto[group][key].as_f64().map(f64::to_bits) != Some(value.to_bits()) {
            return Err(Error::input(
                "held-out policy budgets differ from their adapter",
            ));
        }
    }
    if dto["raw_byte_cap"].as_u64() != Some(profile.trace_limits().raw_byte_cap() as u64)
        || dto["maximum_samples"].as_u64() != Some(profile.trace_limits().maximum_samples() as u64)
    {
        return Err(Error::input(
            "held-out policy trace caps differ from the base",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::{events, process, CaseId, CaseKind};

    fn fixture() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
        let inputs = super::super::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let base=super::super::parse_profile(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),&inputs).unwrap();
        let profile = parse(POLICY_BYTES, &inputs, &base).unwrap();
        (inputs, base, profile)
    }

    #[test]
    fn keeps_base_and_proposed_reference_identities_separate() {
        let (_, base, profile) = fixture();
        assert!(!base.proposed_acceptance_reference());
        assert!(profile.proposed_acceptance_reference());
        assert_ne!(base.profile_sha256(), profile.profile_sha256());
        assert_eq!(base.policy_sha256(), profile.policy_sha256());
        assert_eq!(base.signal_floors().charge_floor_c(), 1e-12);
        assert_eq!(profile.signal_floors().charge_floor_c(), 0.02e-15);
        assert!(!process::calibration_r2_profile(&profile));
        assert!(process::calibration_r2_profile(&base));
        assert!(process::corrected_r2_profile(&profile));
        assert_eq!(
            base.ngspice_command_header(),
            profile.ngspice_command_header()
        );
    }

    #[test]
    fn full54_is_separately_bound_and_preserves_every_proposed_recipe() {
        let (inputs, base, full53) = fixture();
        let full54 = parse_full54(FULL54_POLICY_BYTES, &inputs, &base).unwrap();
        assert_ne!(full53.profile_sha256(), full54.profile_sha256());
        assert!(parse(FULL54_POLICY_BYTES, &inputs, &base).is_err());
        assert!(parse_full54(POLICY_BYTES, &inputs, &base).is_err());
        let mut changed: serde_json::Value = serde_json::from_slice(FULL54_POLICY_BYTES).unwrap();
        changed["candidate_sha256"] = CANDIDATE_SHA256.into();
        assert!(parse_full54(&serde_json::to_vec(&changed).unwrap(), &inputs, &base).is_err());
        assert!(parse_full54(FULL54_POLICY_BYTES, &inputs, &full53).is_err());
        assert!(!process::calibration_r2_profile(&full54));
        let old_hash = full53.profile_sha256().as_str();
        let new_hash = full54.profile_sha256().as_str();
        let mut checked = 0;
        for kind in [
            CaseKind::HeldOut,
            CaseKind::HeldOutInitialControl,
            CaseKind::HeldOutFinalControl,
        ] {
            for case in events::cases(&inputs, kind).unwrap() {
                for level in 0..3 {
                    let old =
                        super::super::deck::render_checked_deck(&inputs, &full53, &case, level)
                            .unwrap();
                    let new =
                        super::super::deck::render_checked_deck(&inputs, &full54, &case, level)
                            .unwrap();
                    assert_eq!(old.bytes(), new.bytes());
                    assert_eq!(old.into_invocation().profile_sha256().as_str(), old_hash);
                    assert_eq!(new.into_invocation().profile_sha256().as_str(), new_hash);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 3024);
    }

    #[test]
    fn outer_twelfths_policy_binds_its_set_rule_and_every_setting() {
        use crate::cell_current::types::AcceptancePrecisionRule;
        use crate::cell_current::HeldOutSet;
        let (inputs, base, full53) = fixture();
        let full54 = parse_full54(FULL54_POLICY_BYTES, &inputs, &base).unwrap();
        let fresh_inputs = inputs
            .clone()
            .with_held_out_set(HeldOutSet::OuterTwelfths)
            .unwrap();
        let fresh =
            parse_outer_twelfths(OUTER_TWELFTHS_POLICY_BYTES, &fresh_inputs, &base).unwrap();
        assert_eq!(
            fresh.acceptance_precision_rule(),
            AcceptancePrecisionRule::ScaledRawDifferences
        );
        assert_eq!(
            full54.acceptance_precision_rule(),
            AcceptancePrecisionRule::Fixed
        );
        assert_ne!(fresh.profile_sha256(), full54.profile_sha256());
        // Each policy works only with its own coordinate set.
        assert!(parse_outer_twelfths(OUTER_TWELFTHS_POLICY_BYTES, &inputs, &base).is_err());
        assert!(parse_full54(FULL54_POLICY_BYTES, &fresh_inputs, &base).is_err());
        assert!(parse(POLICY_BYTES, &fresh_inputs, &base).is_err());
        assert!(parse_outer_twelfths(FULL54_POLICY_BYTES, &fresh_inputs, &base).is_err());
        assert!(fresh.verify_inputs(&inputs).is_err());
        assert!(full54.verify_inputs(&fresh_inputs).is_err());
        assert!(fresh.verify_inputs(&fresh_inputs).is_ok());
        assert!(parse_outer_twelfths(OUTER_TWELFTHS_POLICY_BYTES, &fresh_inputs, &full53).is_err());
        assert!(fresh
            .clone()
            .with_outer_twelfths_scaled_raw_policy()
            .is_err());
        // Only the declared fields differ from the candidate54 policy.
        let old: serde_json::Value = serde_json::from_slice(FULL54_POLICY_BYTES).unwrap();
        let new: serde_json::Value = serde_json::from_slice(OUTER_TWELFTHS_POLICY_BYTES).unwrap();
        for (key, value) in old.as_object().unwrap() {
            if key != "format" {
                assert_eq!(&new[key], value, "policy field {key}");
            }
        }
        let mut extra: Vec<_> = new
            .as_object()
            .unwrap()
            .keys()
            .filter(|k| old.get(*k).is_none())
            .cloned()
            .collect();
        extra.sort();
        assert_eq!(
            extra,
            [
                "amendment",
                "held_out_coordinates_sha256",
                "held_out_set",
                "reference_precision"
            ]
        );
        // Every fresh setting renders under the new identity; the fresh
        // policy refuses the quarter-point coordinates.
        let new_hash = fresh.profile_sha256().as_str();
        let mut checked = 0;
        for kind in [
            CaseKind::HeldOut,
            CaseKind::HeldOutInitialControl,
            CaseKind::HeldOutFinalControl,
        ] {
            let quarter = events::cases(&inputs, kind).unwrap();
            for (case, old_case) in events::cases(&fresh_inputs, kind)
                .unwrap()
                .iter()
                .zip(&quarter)
            {
                assert_eq!(case.id(), old_case.id());
                for level in 0..3 {
                    let deck =
                        super::super::deck::render_checked_deck(&fresh_inputs, &fresh, case, level)
                            .unwrap();
                    // Shared IDs: the proof binds this set's physical point only.
                    assert!(deck
                        .clone()
                        .into_invocation()
                        .matches_case_coordinates(case));
                    assert!(!deck
                        .clone()
                        .into_invocation()
                        .matches_case_coordinates(old_case));
                    assert!(super::super::deck::render_checked_deck(
                        &inputs, &fresh, old_case, level
                    )
                    .is_err());
                    assert_eq!(deck.into_invocation().profile_sha256().as_str(), new_hash);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 3024);
    }

    #[test]
    fn refuses_modified_policy_wrong_base_and_recursive_adaptation() {
        let (inputs, base, profile) = fixture();
        let mut changed = POLICY_BYTES.to_vec();
        changed.push(b' ');
        assert!(parse(&changed, &inputs, &base).is_err());
        assert!(parse(POLICY_BYTES, &inputs, &profile).is_err());
        assert!(base
            .for_proposed_acceptance_reference(base.profile_sha256().clone())
            .is_err());
    }

    #[test]
    fn all_3024_held_out_settings_use_default_cell_recipes_and_strict_roles() {
        let (inputs, base, profile) = fixture();
        let mut count = 0;
        for (held, cal) in [
            (CaseKind::HeldOut, CaseKind::Calibration),
            (
                CaseKind::HeldOutInitialControl,
                CaseKind::CalibrationInitialControl,
            ),
            (
                CaseKind::HeldOutFinalControl,
                CaseKind::CalibrationFinalControl,
            ),
        ] {
            for case in events::cases(&inputs, held).unwrap() {
                let cell = Some(
                    inputs
                        .events()
                        .iter()
                        .find(|event| event.id() == case.id().event())
                        .unwrap()
                        .cell(),
                );
                for level in 0..3 {
                    let base_id = CaseId::try_new(case.id().event(), cal, 0, 0).unwrap();
                    let expected = process::calibration_precision_for_case(
                        &base,
                        level,
                        cell,
                        Some(cal),
                        Some(&base_id),
                    )
                    .unwrap();
                    let actual = process::calibration_precision_for_case(
                        &profile,
                        level,
                        cell,
                        Some(held),
                        Some(case.id()),
                    )
                    .unwrap();
                    assert_eq!(actual, expected);
                    let expected_bypass = process::calibration_device_bypass_for_case(
                        &base,
                        level,
                        cell,
                        Some(cal),
                        Some(&base_id),
                    )
                    .unwrap();
                    let actual_bypass = process::calibration_device_bypass_for_case(
                        &profile,
                        level,
                        cell,
                        Some(held),
                        Some(case.id()),
                    )
                    .unwrap();
                    assert_eq!(actual_bypass, expected_bypass);
                    assert!(process::calibration_precision_for_case(
                        &base,
                        level,
                        cell,
                        Some(held),
                        Some(case.id())
                    )
                    .is_err());
                    assert!(process::calibration_precision_for_case(
                        &profile,
                        level,
                        cell,
                        Some(cal),
                        Some(&base_id)
                    )
                    .is_err());
                    let rendered = crate::cell_current::deck::render_checked_deck(
                        &inputs, &profile, &case, level,
                    )
                    .unwrap();
                    assert!(rendered.bytes().len() <= 1024 * 1024);
                    let text = std::str::from_utf8(rendered.bytes()).unwrap();
                    let clock_event =
                        cell == Some(super::super::Cell::Clkbuf16) && held == CaseKind::HeldOut;
                    assert_eq!(actual_bypass, clock_event.then_some(false));
                    assert_eq!(text.contains("option bypass=0\n"), clock_event);
                    assert_eq!(text.contains("echo bypass = $bypass\n"), clock_event);
                    assert_eq!(
                        rendered.into_invocation().profile_sha256(),
                        profile.profile_sha256()
                    );
                    count += 1;
                }
            }
        }
        assert_eq!(count, 3024);
        assert!(process::calibration_precision_for_invocation(
            &profile,
            0,
            None,
            Some(CaseKind::HeldOut)
        )
        .is_err());
        assert!(process::calibration_precision_for_invocation(
            &profile,
            0,
            Some(super::super::Cell::Inv1),
            None
        )
        .is_err());
    }

    fn uneven_fixture() -> (InputManifest, ReferenceProfile, ReferenceProfile) {
        let inputs = super::super::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
        ))
        .unwrap()
        .with_held_out_set(HeldOutSet::UnevenCellCentres)
        .unwrap();
        let (base_inputs, base, _) = fixture();
        let calibration = super::super::uneven_grid::parse(
            super::super::uneven_grid::POLICY_BYTES,
            &inputs,
            &base_inputs,
            &base,
        )
        .unwrap();
        let profile = parse_uneven(UNEVEN_POLICY_BYTES, &inputs, &calibration).unwrap();
        (inputs, calibration, profile)
    }

    #[test]
    fn lower_cells_policy_changes_only_its_set_and_the_static_control_limit() {
        let (inputs, calibration, earlier) = uneven_fixture();
        let lower_inputs = inputs
            .clone()
            .with_held_out_set(HeldOutSet::UnevenLowerCellCentres)
            .unwrap();
        let profile = parse_uneven(UNEVEN_LOWER_POLICY_BYTES, &lower_inputs, &calibration).unwrap();
        assert!(profile.uneven_acceptance() && profile.proposed_acceptance_reference());

        // The same mean current as the floor over the 16 ns window.
        let first = crate::cell_current::events::catalogue()[0].id();
        let window = profile.event_grid(first).unwrap().analysis_window();
        let seconds = window.end_s() - window.start_s();
        let floor = profile.signal_floors().charge_floor_c();
        let limit = profile.static_control_quiescence_charge_c();
        assert_eq!(
            limit.to_bits(),
            UNEVEN_LOWER_STATIC_CONTROL_LIMIT_C.to_bits()
        );
        assert!((limit / seconds / (floor / 16e-9) - 1.0).abs() < 1e-12);
        assert!((limit / seconds - 1.25e-9).abs() < 1e-20);

        // The event floor and every budget stay; the earlier policy keeps its limit.
        assert_eq!(
            floor.to_bits(),
            earlier.signal_floors().charge_floor_c().to_bits()
        );
        assert_eq!(
            earlier.static_control_quiescence_charge_c().to_bits(),
            floor.to_bits()
        );
        assert_eq!(
            calibration.static_control_quiescence_charge_c().to_bits(),
            1e-12_f64.to_bits()
        );

        let parsed = |bytes: &[u8]| {
            let mut value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            let fields = value.as_object_mut().unwrap();
            for key in [
                "format",
                "held_out_set",
                "held_out_coordinates_sha256",
                "design",
                "static_control_quiescence",
                "fill_adjacent_conditions",
                "fill_adjacent_reporting",
            ] {
                fields.remove(key);
            }
            fields["reference_precision"]
                .as_object_mut()
                .unwrap()
                .remove("approved");
            value
        };
        assert_eq!(
            parsed(UNEVEN_LOWER_POLICY_BYTES),
            parsed(UNEVEN_POLICY_BYTES)
        );

        assert!(parse_uneven(UNEVEN_POLICY_BYTES, &lower_inputs, &calibration).is_err());
        assert!(parse_uneven(UNEVEN_LOWER_POLICY_BYTES, &inputs, &calibration).is_err());
    }

    /// The refined drawn set's policy: the fresh set's rule and limits on the
    /// refined inputs, calibration and model, with revision 15 for every event
    /// reference, retries included; nothing else changes and the October
    /// policies keep revision 14.
    #[test]
    fn refined_policy_moves_the_fresh_set_to_the_refined_grid_with_revision_15() {
        let (inputs, uneven_calibration, earlier) = uneven_fixture();
        let lower_inputs = inputs
            .clone()
            .with_held_out_set(HeldOutSet::UnevenLowerCellCentres)
            .unwrap();
        let lower = parse_uneven(
            UNEVEN_LOWER_POLICY_BYTES,
            &lower_inputs,
            &uneven_calibration,
        )
        .unwrap();
        let refined_inputs = super::super::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"
        ))
        .unwrap();
        let drawn = refined_inputs
            .clone()
            .with_held_out_set(HeldOutSet::RefinedDrawn)
            .unwrap();
        let (base_inputs, base, _) = fixture();
        let calibration = super::super::uneven_grid::parse(
            super::super::uneven_grid::REFINED_POLICY_BYTES,
            &refined_inputs,
            &base_inputs,
            &base,
        )
        .unwrap();
        let profile = parse_uneven(REFINED_DRAWN_POLICY_BYTES, &drawn, &calibration).unwrap();
        assert!(profile.uneven_acceptance() && profile.proposed_acceptance_reference());
        // Revision 15 extends isolated-crossing timing, which the refined
        // calibration profile (and so this policy) uses.
        assert!(profile.corner_step_ends() && profile.isolated_crossing_timing());
        assert!(!lower.corner_step_ends() && !earlier.corner_step_ends());
        assert!(!calibration.corner_step_ends());
        assert_eq!(
            profile.acceptance_calibration_profile_sha256(),
            Some(calibration.profile_sha256())
        );
        assert_eq!(
            profile.static_control_quiescence_charge_c().to_bits(),
            UNEVEN_LOWER_STATIC_CONTROL_LIMIT_C.to_bits()
        );
        assert_eq!(profile.signal_floors(), lower.signal_floors());
        assert_eq!(
            profile.event_numerical_budgets(),
            lower.event_numerical_budgets()
        );
        assert_eq!(
            profile.control_numerical_budgets(),
            lower.control_numerical_budgets()
        );
        assert_eq!(
            profile.acceptance_precision_rule(),
            lower.acceptance_precision_rule()
        );
        assert_eq!(profile.trace_limits(), calibration.trace_limits());
        // Retries carry revision 15 with their switching rung.
        for rung in super::super::uneven_rerun::RUNGS {
            let retry = profile.with_acceptance_retry(rung).unwrap();
            assert!(retry.corner_step_ends());
        }
        // The pre-check replay takes the policy's revision with its gates.
        assert!(calibration.with_held_out_gates(&profile).corner_step_ends());
        assert!(!uneven_calibration
            .with_held_out_gates(&lower)
            .corner_step_ends());

        // Apart from the fields naming its grid, set and revision, the policy
        // is the fresh set's.
        let parsed = |bytes: &[u8]| {
            let mut value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            let fields = value.as_object_mut().unwrap();
            for key in [
                "format",
                "input_manifest_sha256",
                "calibration_profile_sha256",
                "candidate_sha256",
                "model_assembly_summary_sha256",
                "event_comparison",
                "held_out_set",
                "held_out_coordinates_sha256",
                "held_out_points_sha256",
                "design",
                "inherited",
                "fill_adjacent_reporting",
            ] {
                fields.remove(key);
            }
            fields["reference_precision"]
                .as_object_mut()
                .unwrap()
                .remove("approved");
            value
        };
        assert_eq!(
            parsed(REFINED_DRAWN_POLICY_BYTES),
            parsed(UNEVEN_LOWER_POLICY_BYTES)
        );

        // Only these inputs, this set and the refined calibration derive it.
        assert!(parse_uneven(REFINED_DRAWN_POLICY_BYTES, &refined_inputs, &calibration).is_err());
        assert!(parse_uneven(
            REFINED_DRAWN_POLICY_BYTES,
            &lower_inputs,
            &uneven_calibration
        )
        .is_err());
        assert!(parse_uneven(REFINED_DRAWN_POLICY_BYTES, &drawn, &uneven_calibration).is_err());
        assert!(parse_uneven(UNEVEN_LOWER_POLICY_BYTES, &drawn, &calibration).is_err());
        let mut changed: serde_json::Value =
            serde_json::from_slice(REFINED_DRAWN_POLICY_BYTES).unwrap();
        changed["event_comparison"] = "revision_14".into();
        assert!(
            parse_uneven(&serde_json::to_vec(&changed).unwrap(), &drawn, &calibration).is_err()
        );
    }

    fn options(deck: &[u8]) -> Vec<String> {
        String::from_utf8(deck.to_vec())
            .unwrap()
            .lines()
            .filter(|line| line.starts_with(".option"))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn uneven_policy_inherits_its_calibration_and_binds_its_set_rule_and_retries() {
        use crate::cell_current::types::AcceptancePrecisionRule;
        let (inputs, calibration, profile) = uneven_fixture();
        assert!(profile.uneven_acceptance() && profile.proposed_acceptance_reference());
        assert!(!profile.uneven_calibration() && profile.uneven_rerun().is_none());
        assert_eq!(
            profile.acceptance_calibration_profile_sha256(),
            Some(calibration.profile_sha256())
        );
        assert_eq!(
            profile.profile_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(UNEVEN_POLICY_BYTES))
        );
        assert_eq!(
            profile.acceptance_precision_rule(),
            AcceptancePrecisionRule::ScaledRawDifferences
        );
        assert_eq!(profile.trace_limits(), calibration.trace_limits());
        assert_eq!(
            profile.final_control_recipe(),
            calibration.final_control_recipe()
        );
        assert_eq!(profile.signal_floors().charge_floor_c(), 0.02e-15);
        assert!(!process::calibration_r2_profile(&profile));
        profile.verify_inputs(&inputs).unwrap();
        // Only these inputs, this set and the exact calibration derive it.
        let plain = super::super::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
        ))
        .unwrap();
        assert!(profile.verify_inputs(&plain).is_err());
        assert!(parse_uneven(UNEVEN_POLICY_BYTES, &plain, &calibration).is_err());
        let (base_inputs, base, _) = fixture();
        assert!(parse_uneven(UNEVEN_POLICY_BYTES, &inputs, &base).is_err());
        assert!(parse_uneven(UNEVEN_POLICY_BYTES, &inputs, &profile).is_err());
        assert!(parse_uneven(OUTER_TWELFTHS_POLICY_BYTES, &inputs, &calibration).is_err());
        assert!(parse_outer_twelfths(UNEVEN_POLICY_BYTES, &inputs, &calibration).is_err());
        assert!(parse_full54(UNEVEN_POLICY_BYTES, &base_inputs, &base).is_err());
        assert!(profile
            .clone()
            .with_outer_twelfths_scaled_raw_policy()
            .is_err());
        assert!(profile
            .for_proposed_acceptance_reference(profile.profile_sha256().clone())
            .is_err());
        // Retries keep the identity, apply one switching rung, never twice.
        for rung in super::super::uneven_rerun::RUNGS {
            let retry = profile.with_acceptance_retry(rung).unwrap();
            assert_eq!(retry.profile_sha256(), profile.profile_sha256());
            assert_eq!(retry.acceptance_retry(), Some(&rung));
            assert!(retry.with_acceptance_retry(rung).is_err());
        }
        assert!(profile
            .with_acceptance_retry(super::super::uneven_rerun::CORNER_STEP_RUNGS[0])
            .is_err());
        assert!(calibration
            .with_acceptance_retry(super::super::uneven_rerun::RUNGS[0])
            .is_err());
    }

    #[test]
    fn uneven_held_out_decks_use_the_calibration_recipe_and_retries_change_only_event_calls() {
        let (inputs, calibration, profile) = uneven_fixture();
        let retries: Vec<_> = super::super::uneven_rerun::RUNGS
            .iter()
            .map(|rung| profile.with_acceptance_retry(*rung).unwrap())
            .collect();
        let calibration_cases = events::cases(&inputs, CaseKind::Calibration).unwrap();
        let mut checked = 0;
        for (held, role) in [
            (CaseKind::HeldOut, CaseKind::Calibration),
            (
                CaseKind::HeldOutInitialControl,
                CaseKind::CalibrationInitialControl,
            ),
            (
                CaseKind::HeldOutFinalControl,
                CaseKind::CalibrationFinalControl,
            ),
        ] {
            let roles = events::cases(&inputs, role).unwrap();
            for case in events::cases(&inputs, held).unwrap() {
                let node = roles
                    .iter()
                    .find(|node| node.id().event() == case.id().event())
                    .unwrap();
                assert!(calibration_cases
                    .iter()
                    .any(|c| c.id().event() == node.id().event()));
                for level in 0..3 {
                    let deck =
                        super::super::deck::render_checked_deck(&inputs, &profile, &case, level)
                            .unwrap();
                    let calibration_deck =
                        super::super::deck::render_checked_deck(&inputs, &calibration, node, level)
                            .unwrap();
                    // The calibration's own recipe for this role and level.
                    assert_eq!(options(deck.bytes()), options(calibration_deck.bytes()));
                    for retry in &retries {
                        let retried =
                            super::super::deck::render_checked_deck(&inputs, retry, &case, level)
                                .unwrap();
                        assert_eq!(
                            retried.bytes() == deck.bytes(),
                            held != CaseKind::HeldOut,
                            "{:?} level {level}",
                            case.id()
                        );
                    }
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 3024);
    }
}
