//! Calibration-only uneven-grid design pilot (`docs/development/uneven-grid-design.md`).
//! The pilot profile inherits every candidate54 calibration recipe and limit
//! and only lengthens the analysis window. Pilot data never becomes
//! calibration, held-out or model evidence.

use super::types::{
    CalibrationGrid, Sha256, TraceLimits, SETTLING_PROBE_MAXIMUM_SAMPLES,
    SETTLING_PROBE_RAW_BYTE_CAP,
};
use super::{Error, InputManifest, ReferenceProfile, Result};
use sha2::{Digest, Sha256 as DigestSha256};

pub(crate) const POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/pilot-uneven-grid-policy.json");
const END_S: f64 = 16e-9;

/// The calibration-only settling probe: every MUX2 and flip-flop event at the
/// minimum slew and load, on a +48 ns window. Same base recipes and limits;
/// only the window, its parser limits and the event set differ.
pub(crate) const PROBE_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/settling-probe-policy.json");
const PROBE_END_S: f64 = 48e-9;

/// Parse only the exact checked settling-probe policy on the exact candidate54
/// inputs and calibration base. This grants no native admission.
pub(crate) fn parse_settling_probe(
    bytes: &[u8],
    inputs: &InputManifest,
    base: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    if bytes != PROBE_POLICY_BYTES {
        return Err(Error::input(
            "settling-probe policy differs from the checked proposal",
        ));
    }
    let dto: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::input("invalid settling-probe policy JSON"))?;
    let events: Vec<u16> = serde_json::from_value(dto["events"].clone())
        .map_err(|_| Error::input("invalid settling-probe policy events"))?;
    if dto["format"] != "powerscope-settling-probe-policy-v1"
        || dto["input_manifest_sha256"] != super::acceptance_reference::INPUTS_SHA256
        || inputs.original_bytes_sha256().as_str() != super::acceptance_reference::INPUTS_SHA256
        || inputs.calibration_grid() != CalibrationGrid::UniformSixths7x7
        || dto["base_profile_sha256"] != base.profile_sha256().as_str()
        || events != super::events::settling_probe_events()
        || dto["analysis_window_end_s"].as_f64().map(f64::to_bits) != Some(PROBE_END_S.to_bits())
        || dto["final_settling_window_s"] != serde_json::json!([47e-9, 48e-9])
        || dto["raw_byte_cap"] != SETTLING_PROBE_RAW_BYTE_CAP
        || dto["maximum_samples"] != SETTLING_PROBE_MAXIMUM_SAMPLES
        || dto["requests"] != super::events::settling_probe_invocation_keys(inputs)?.len()
    {
        return Err(Error::input(
            "settling-probe policy identity or scope mismatch",
        ));
    }
    base.verify_inputs(inputs)?;
    let identity = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "settling-probe policy hash",
    )?;
    base.for_pilot_design(
        identity,
        PROBE_END_S,
        TraceLimits::try_new(SETTLING_PROBE_RAW_BYTE_CAP, SETTLING_PROBE_MAXIMUM_SAMPLES)?,
        design_coordinates(inputs, true)?,
    )
}

/// Parse only the exact checked pilot policy on the exact candidate54 inputs
/// and calibration base. This grants no native admission.
pub(crate) fn parse(
    bytes: &[u8],
    inputs: &InputManifest,
    base: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    if bytes != POLICY_BYTES {
        return Err(Error::input(
            "pilot policy differs from the checked proposal",
        ));
    }
    let dto: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Error::input("invalid pilot policy JSON"))?;
    let events: Vec<u16> = serde_json::from_value(dto["events"].clone())
        .map_err(|_| Error::input("invalid pilot policy events"))?;
    if dto["format"] != "powerscope-uneven-grid-pilot-policy-v1"
        || dto["input_manifest_sha256"] != super::acceptance_reference::INPUTS_SHA256
        || inputs.original_bytes_sha256().as_str() != super::acceptance_reference::INPUTS_SHA256
        || inputs.calibration_grid() != CalibrationGrid::UniformSixths7x7
        || dto["base_profile_sha256"] != base.profile_sha256().as_str()
        || events != super::events::PILOT_EVENTS
        || dto["analysis_window_end_s"].as_f64().map(f64::to_bits) != Some(END_S.to_bits())
        || dto["final_settling_window_s"] != serde_json::json!([15e-9, 16e-9])
        || dto["requests"] != super::events::pilot_invocation_keys(inputs)?.len()
    {
        return Err(Error::input("pilot policy identity or scope mismatch"));
    }
    base.verify_inputs(inputs)?;
    let identity = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "pilot policy hash",
    )?;
    base.for_pilot(identity, END_S, design_coordinates(inputs, false)?)
}

/// The exact (event, slew index, load index) conditions of one design.
fn design_coordinates(inputs: &InputManifest, probe: bool) -> Result<Vec<(u16, u8, u8)>> {
    let cases = if probe {
        super::events::settling_probe_cases(inputs, super::CaseKind::Pilot)?
    } else {
        super::events::uneven_grid_pilot_cases(inputs, super::CaseKind::Pilot)?
    };
    Ok(cases
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::{
        deck::render_deck, events, parse_inputs, parse_profile, process, CaseKind,
    };

    fn fixture() -> (InputManifest, ReferenceProfile) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = parse_inputs(
            &std::fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let base = parse_profile(
            &std::fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        (inputs, base)
    }

    #[test]
    fn pilot_cases_are_the_fixed_ladders_and_heavy_points() {
        let (inputs, _) = fixture();
        let cases = events::uneven_grid_pilot_cases(&inputs, CaseKind::Pilot).unwrap();
        assert_eq!(cases.len(), 145);
        assert_eq!(events::pilot_invocation_keys(&inputs).unwrap().len(), 1305);
        for kind in [CaseKind::PilotInitialControl, CaseKind::PilotFinalControl] {
            let controls = events::uneven_grid_pilot_cases(&inputs, kind).unwrap();
            assert!(cases
                .iter()
                .zip(&controls)
                .all(|(a, b)| a.slew_s() == b.slew_s() && a.load_f() == b.load_f()));
        }
        let grid = events::cases(&inputs, CaseKind::Calibration).unwrap();
        for event in events::PILOT_EVENTS {
            let mine: Vec<_> = cases
                .iter()
                .filter(|case| case.id().event().get() == event)
                .collect();
            assert_eq!(mine.len(), 29);
            let slews: Vec<f64> = mine[..11].iter().map(|case| case.slew_s()).collect();
            assert!((slews[0] - 10e-12).abs() < 1e-24 && (slews[10] - 320e-12).abs() < 1e-21);
            assert!(mine[..11].iter().all(|case| case.load_f() == 5e-16));
            let loads: Vec<f64> = mine[11..23].iter().map(|case| case.load_f()).collect();
            assert!((loads[11] - 32e-15).abs() < 1e-27);
            assert!(mine[11..23].iter().all(|case| case.slew_s() == 1e-11));
            // The heavy points reuse the two heaviest calibration loads exactly.
            let heavy: Vec<f64> = grid
                .iter()
                .filter(|case| case.id().event().get() == event && case.id().slew_index() == 0)
                .map(|case| case.load_f())
                .collect();
            for case in &mine[23..] {
                assert!(case.load_f() == heavy[5] || case.load_f() == heavy[6]);
            }
        }
        // The pilot is not a grid, and never a readiness or acceptance key.
        assert!(events::cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .iter()
            .all(|case| !case.id().kind().is_pilot()));
        let event = cases[0].id().event();
        for phase in [
            crate::cell_current::InvocationPhase::Readiness,
            crate::cell_current::InvocationPhase::Acceptance,
        ] {
            assert!(crate::cell_current::InvocationKey::try_new(
                phase,
                event,
                1,
                1,
                CaseKind::Pilot,
                0
            )
            .is_err());
        }
    }

    #[test]
    fn pilot_profile_extends_only_the_window_and_keeps_every_recipe() {
        let (inputs, base) = fixture();
        let pilot = parse(POLICY_BYTES, &inputs, &base).unwrap();
        assert!(pilot.pilot_reference() && !pilot.proposed_acceptance_reference());
        assert_ne!(pilot.profile_sha256(), base.profile_sha256());
        assert_eq!(pilot.policy_sha256(), base.policy_sha256());
        assert!(parse(b"{}", &inputs, &base).is_err());
        assert!(pilot
            .for_pilot(
                base.profile_sha256().clone(),
                END_S,
                design_coordinates(&inputs, false).unwrap()
            )
            .is_err());
        let grid = pilot
            .event_grid(crate::cell_current::EventId::try_new(1).unwrap())
            .unwrap();
        assert_eq!(grid.analysis_window().end_s(), 16e-9);
        assert_eq!(*grid.time_grid_s().last().unwrap(), 16e-9);
        let base_grid = base
            .event_grid(crate::cell_current::EventId::try_new(1).unwrap())
            .unwrap();
        // The base grid is finer around the event; the tail adds 1,000 8 ps steps.
        let n = base_grid.time_grid_s().len();
        assert_eq!(grid.time_grid_s().len(), n + 1000);
        assert_eq!(&grid.time_grid_s()[..n], base_grid.time_grid_s());
        assert_eq!(
            pilot.final_control_recipe().settling_window().start_s(),
            15e-9
        );
        // The first slew-ladder point is the calibration grid's corner. Its
        // decks must equal calibration's apart from the window and labels, for
        // every pilot event and role.
        let mut corners = Vec::new();
        for event in events::PILOT_EVENTS {
            for (pilot_kind, calibration_kind) in [
                (CaseKind::Pilot, CaseKind::Calibration),
                (
                    CaseKind::PilotInitialControl,
                    CaseKind::CalibrationInitialControl,
                ),
                (
                    CaseKind::PilotFinalControl,
                    CaseKind::CalibrationFinalControl,
                ),
            ] {
                let corner = |kind| {
                    events::cases(&inputs, kind)
                        .unwrap()
                        .into_iter()
                        .find(|case| {
                            case.id().event().get() == event
                                && case.id().slew_index() == 0
                                && case.id().load_index() == 0
                        })
                        .unwrap()
                };
                corners.push((corner(pilot_kind), corner(calibration_kind)));
            }
        }
        let pilot_case = corners[corners.len() - 3].0.clone();
        for (pilot_case, calibration_case) in &corners {
            assert_eq!(pilot_case.slew_s(), calibration_case.slew_s());
            assert_eq!(pilot_case.load_f(), calibration_case.load_f());
            for level in 0..3 {
                let a = render_deck(&inputs, &pilot, pilot_case, level).unwrap();
                let b = render_deck(&inputs, &base, calibration_case, level).unwrap();
                let differing: Vec<_> = a
                    .lines()
                    .zip(b.lines())
                    .filter(|(x, y)| x != y)
                    .map(|(x, _)| x.to_owned())
                    .collect();
                assert_eq!(a.lines().count(), b.lines().count());
                assert!(!differing.is_empty());
                // Only the stop time, comments and each source's final hold time
                // may differ; every waveform point before the hold is identical.
                for (x, y) in a.lines().zip(b.lines()).filter(|(x, y)| x != y) {
                    if x.starts_with(".tran") || x.starts_with('*') {
                        continue;
                    }
                    let (xs, ys): (Vec<_>, Vec<_>) = (
                        x.split_whitespace().collect(),
                        y.split_whitespace().collect(),
                    );
                    let n = xs.len();
                    assert!(
                        x.contains("PWL(")
                            && n == ys.len()
                            && n >= 3
                            && xs[..n - 2] == ys[..n - 2]
                            && xs[n - 1] == ys[n - 1],
                        "unexpected pilot deck difference: {x}"
                    );
                    let hold: f64 = xs[n - 2].parse().unwrap();
                    let base_hold: f64 = ys[n - 2].parse().unwrap();
                    assert!((hold - base_hold - 8e-9).abs() < 1e-18, "{x}");
                }
                for (cell, kind) in [
                    (crate::cell_current::Cell::Edfxtp1, CaseKind::Pilot),
                    (
                        crate::cell_current::Cell::Edfxtp1,
                        CaseKind::PilotFinalControl,
                    ),
                ] {
                    let calibration_kind = match kind {
                        CaseKind::Pilot => CaseKind::Calibration,
                        _ => CaseKind::CalibrationFinalControl,
                    };
                    assert_eq!(
                        process::calibration_method_for_invocation(
                            &pilot,
                            level,
                            Some(cell),
                            Some(kind)
                        )
                        .unwrap(),
                        process::calibration_method_for_invocation(
                            &base,
                            level,
                            Some(cell),
                            Some(calibration_kind)
                        )
                        .unwrap()
                    );
                    assert_eq!(
                        process::calibration_precision_for_invocation(
                            &pilot,
                            level,
                            Some(cell),
                            Some(kind)
                        )
                        .unwrap(),
                        process::calibration_precision_for_invocation(
                            &base,
                            level,
                            Some(cell),
                            Some(calibration_kind)
                        )
                        .unwrap()
                    );
                }
            }
        }
        // A pilot case is refused under the calibration base profile.
        assert!(process::calibration_precision_for_case(
            &base,
            0,
            Some(crate::cell_current::Cell::Edfxtp1),
            Some(CaseKind::Pilot),
            Some(pilot_case.id())
        )
        .is_err());
    }

    #[test]
    fn settling_probe_covers_every_mux2_and_flip_flop_event_at_the_grid_corner() {
        let (inputs, base) = fixture();
        let expected: Vec<u16> = (10..34).chain(36..84).collect();
        assert_eq!(events::settling_probe_events(), expected);
        let cases = events::settling_probe_cases(&inputs, CaseKind::Pilot).unwrap();
        assert_eq!(cases.len(), 72);
        assert_eq!(
            events::settling_probe_invocation_keys(&inputs)
                .unwrap()
                .len(),
            648
        );
        let grid = events::cases(&inputs, CaseKind::Calibration).unwrap();
        for case in &cases {
            assert_eq!((case.id().slew_index(), case.id().load_index()), (0, 0));
            let corner = grid
                .iter()
                .find(|c| {
                    c.id().event() == case.id().event()
                        && c.id().slew_index() == 0
                        && c.id().load_index() == 0
                })
                .unwrap();
            assert_eq!(case.slew_s(), corner.slew_s());
            assert_eq!(case.load_f(), corner.load_f());
        }
        // The canonical pilot-kind list holds both designs, each case once;
        // events 12 and 42 share their corner.
        assert_eq!(
            events::cases(&inputs, CaseKind::Pilot).unwrap().len(),
            145 + 70
        );

        let probe = parse_settling_probe(PROBE_POLICY_BYTES, &inputs, &base).unwrap();
        assert!(probe.pilot_reference() && !probe.proposed_acceptance_reference());
        assert_eq!(probe.pilot_events(), expected);
        assert_eq!(
            probe.profile_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(PROBE_POLICY_BYTES))
        );
        assert_eq!(probe.trace_limits().raw_byte_cap(), 64 * 1024 * 1024);
        assert_eq!(probe.trace_limits().maximum_samples(), 1_500_000);
        let event = crate::cell_current::EventId::try_new(42).unwrap();
        let probe_grid = probe.event_grid(event).unwrap();
        let base_grid = base.event_grid(event).unwrap();
        let n = base_grid.time_grid_s().len();
        assert_eq!(probe_grid.analysis_window().end_s(), 48e-9);
        assert_eq!(probe_grid.time_grid_s().len(), n + 5000);
        assert_eq!(&probe_grid.time_grid_s()[..n], base_grid.time_grid_s());
        // Resampled rows stay inside the existing per-row point cap.
        assert!(probe_grid.time_grid_s().len() < 11_096);
        assert_eq!(
            probe.final_control_recipe().settling_window().start_s(),
            47e-9
        );
        assert!(parse_settling_probe(POLICY_BYTES, &inputs, &base).is_err());
        assert!(parse_settling_probe(PROBE_POLICY_BYTES, &inputs, &probe).is_err());

        // Each design renders only its own events.
        let pilot = parse(POLICY_BYTES, &inputs, &base).unwrap();
        let mux = cases.iter().find(|c| c.id().event().get() == 10).unwrap();
        assert!(render_deck(&inputs, &pilot, mux, 0).is_err());
        let inverter = events::uneven_grid_pilot_cases(&inputs, CaseKind::Pilot)
            .unwrap()
            .into_iter()
            .find(|c| c.id().event().get() == 1)
            .unwrap();
        assert!(render_deck(&inputs, &probe, &inverter, 0).is_err());
        // Events 12 and 42 belong to both designs: the probe profile renders
        // only their corner, the pilot profile also their ladder points.
        for event in [12, 42] {
            for kind in [
                CaseKind::Pilot,
                CaseKind::PilotInitialControl,
                CaseKind::PilotFinalControl,
            ] {
                let all = events::cases(&inputs, kind).unwrap();
                for (slew, load) in [(1, 0), (0, 1), (12, 14)] {
                    let ladder = all
                        .iter()
                        .find(|c| {
                            c.id().event().get() == event
                                && c.id().slew_index() == slew
                                && c.id().load_index() == load
                        })
                        .unwrap();
                    assert!(render_deck(&inputs, &probe, ladder, 0).is_err());
                    assert!(render_deck(&inputs, &pilot, ladder, 0).is_ok());
                }
                let corner = all
                    .iter()
                    .find(|c| {
                        c.id().event().get() == event
                            && c.id().slew_index() == 0
                            && c.id().load_index() == 0
                    })
                    .unwrap();
                assert!(render_deck(&inputs, &probe, corner, 0).is_ok());
                assert!(render_deck(&inputs, &pilot, corner, 0).is_ok());
            }
        }
        // A pilot design never renders a calibration-kind case.
        let calibration_corner = events::cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .find(|c| c.id().event().get() == 12)
            .unwrap();
        assert!(render_deck(&inputs, &probe, &calibration_corner, 0).is_err());
        assert!(render_deck(&inputs, &pilot, &calibration_corner, 0).is_err());
        assert!(render_deck(&inputs, &base, &calibration_corner, 0).is_ok());

        // Probe decks equal calibration's corner decks apart from the stop
        // time, comments and each source's final hold, 40 ns later.
        for event in [10, 33, 36, 83] {
            for (probe_kind, calibration_kind) in [
                (CaseKind::Pilot, CaseKind::Calibration),
                (
                    CaseKind::PilotInitialControl,
                    CaseKind::CalibrationInitialControl,
                ),
                (
                    CaseKind::PilotFinalControl,
                    CaseKind::CalibrationFinalControl,
                ),
            ] {
                let corner = |kind| {
                    events::cases(&inputs, kind)
                        .unwrap()
                        .into_iter()
                        .find(|case| {
                            case.id().event().get() == event
                                && case.id().slew_index() == 0
                                && case.id().load_index() == 0
                        })
                        .unwrap()
                };
                let (probe_case, calibration_case) = (corner(probe_kind), corner(calibration_kind));
                for level in 0..3 {
                    let a = render_deck(&inputs, &probe, &probe_case, level).unwrap();
                    let b = render_deck(&inputs, &base, &calibration_case, level).unwrap();
                    assert_eq!(a.lines().count(), b.lines().count());
                    for (x, y) in a.lines().zip(b.lines()).filter(|(x, y)| x != y) {
                        if x.starts_with(".tran") || x.starts_with('*') {
                            continue;
                        }
                        let (xs, ys): (Vec<_>, Vec<_>) = (
                            x.split_whitespace().collect(),
                            y.split_whitespace().collect(),
                        );
                        let n = xs.len();
                        assert!(
                            x.contains("PWL(")
                                && n == ys.len()
                                && n >= 3
                                && xs[..n - 2] == ys[..n - 2]
                                && xs[n - 1] == ys[n - 1],
                            "unexpected probe deck difference: {x}"
                        );
                        let hold: f64 = xs[n - 2].parse().unwrap();
                        let base_hold: f64 = ys[n - 2].parse().unwrap();
                        assert!((hold - base_hold - 40e-9).abs() < 1e-18, "{x}");
                    }
                }
            }
        }
    }
}
