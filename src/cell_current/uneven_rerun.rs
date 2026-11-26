//! Failed-point rerun of the uneven-grid calibration (plan step 5,
//! `docs/development/uneven-grid-failed-point-rerun.md`). The ladder policy
//! lists exactly the conditions the source calibration left invalid and
//! three ordered switching recipes ("rungs"), each stricter than the
//! calibration's. Rungs run in order; each runs only the listed conditions no
//! earlier rung validated. Every check and limit is the calibration's.
//!
//! The corner-step policy then lists conditions the ladder's last rung left
//! invalid. Its single rung keeps the calibration recipe and selects event
//! comparison revision 15 (`discontinuity::corner_steps`) for them only.
//!
//! The precision-check policy lists one validated calibration node per event.
//! Its single rung keeps the calibration recipe and checks and retains every
//! raw output, so the held-out reference precision rule can be graded on
//! calibration points first (`docs/development/uneven-grid-held-out-design.md`).
//!
//! The interior-probe policy lists off-grid conditions, as pilot kinds, at the
//! centres of fast-slew model cells. Its single rung keeps the calibration
//! recipe with event comparison revision 15. Its rows only grade the model
//! (`docs/development/uneven-grid-interior-probe.md`); they never enter one.
//!
//! The closer-slew policy runs that same rung on new anchors around saved
//! probe rows, to predict those rows from closer slews, and on a few model
//! nodes as a check on the route
//! (`docs/development/uneven-grid-closer-slew-pilot.md`). Its rows never enter
//! a model either.
//!
//! The closer-load policy runs it again on anchors at those closer slews and
//! closer loads, around the same saved probe rows, with the same node checks
//! (`docs/development/uneven-grid-closer-load-pilot.md`). Its rows never enter
//! a model.
//!
//! The refined grid's new-node policy runs, on the refined-grid inputs, every
//! refined node that is not an uneven-grid node, with the calibration recipe
//! compared with revision 15 (`docs/development/uneven-grid-refined-plan.md`).
//! Its rows enter the refined model beside the uneven grid's.
//!
//! The refined ladder policy lists exactly the conditions that run left
//! invalid, with the ladder's three rungs, each compared with revision 15 as
//! that run was (`docs/development/uneven-grid-refined-run-results.md`).
//!
//! The refined probe policy runs the interior probe's rung on the refined-grid
//! inputs, at the centres of refined model cells in every slew region, and on
//! a few refined nodes as a check on the route
//! (`docs/development/uneven-grid-refined-probe.md`). Its rows only grade the
//! refined model; they never enter one.

use super::events;
use super::types::{CalibrationGrid, RerunRung, Sha256, UnevenRerun};
use super::{CaseKind, Error, InputManifest, ReferenceProfile, Result};
use sha2::{Digest, Sha256 as DigestSha256};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;

pub(crate) const POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-rerun-policy.json");
pub(crate) const CORNER_STEP_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-corner-step-rerun-policy.json");
pub(crate) const PRECISION_CHECK_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-precision-check-policy.json");
/// The same check beside the fresh held-out set's cells
/// (`docs/development/uneven-grid-lower-cells-design.md`).
pub(crate) const LOWER_CELLS_PRECISION_CHECK_POLICY_BYTES: &[u8] = include_bytes!(
    "../../fixtures/cell-current/uneven-grid-lower-cells-precision-check-policy.json"
);
pub(crate) const INTERIOR_PROBE_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-interior-probe-policy.json");
pub(crate) const CLOSER_SLEW_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-closer-slew-policy.json");
pub(crate) const CLOSER_LOAD_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-closer-load-policy.json");
pub(crate) const REFINED_NODE_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-new-node-policy.json");
pub(crate) const REFINED_LADDER_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-rerun-policy.json");
pub(crate) const REFINED_PROBE_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-probe-policy.json");
/// The refined held-out set's pre-check on calibration nodes
/// (`docs/development/uneven-grid-refined-held-out-design.md`).
pub(crate) const REFINED_PRECISION_CHECK_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-precision-check-policy.json");

/// The ladder policy's rungs, in order. The policy JSON must state exactly these.
pub(crate) const RUNGS: [RerunRung; 3] = [
    RerunRung {
        id: 'a',
        truncation_scale: 0.5,
        voltage_scale: 1.0,
        switch_matrix_solver: false,
        corner_step_ends: false,
        retain_raws: false,
        interior_probe: false,
    },
    RerunRung {
        id: 'b',
        truncation_scale: 0.5,
        voltage_scale: 1.0,
        switch_matrix_solver: true,
        corner_step_ends: false,
        retain_raws: false,
        interior_probe: false,
    },
    RerunRung {
        id: 'c',
        truncation_scale: 0.25,
        voltage_scale: 0.5,
        switch_matrix_solver: false,
        corner_step_ends: false,
        retain_raws: false,
        interior_probe: false,
    },
];

/// The corner-step policy's single rung: the calibration recipe, compared
/// with revision 15.
pub(crate) const CORNER_STEP_RUNGS: [RerunRung; 1] = [RerunRung {
    id: 'd',
    truncation_scale: 1.0,
    voltage_scale: 1.0,
    switch_matrix_solver: false,
    corner_step_ends: true,
    retain_raws: false,
    interior_probe: false,
}];

/// The precision-check policy's single rung: the calibration recipe, every
/// raw output retained.
pub(crate) const PRECISION_CHECK_RUNGS: [RerunRung; 1] = [RerunRung {
    id: 'p',
    truncation_scale: 1.0,
    voltage_scale: 1.0,
    switch_matrix_solver: false,
    corner_step_ends: false,
    retain_raws: true,
    interior_probe: false,
}];

/// The interior probe's single rung: the calibration recipe compared with
/// revision 15, on the probe's own conditions.
pub(crate) const INTERIOR_PROBE_RUNGS: [RerunRung; 1] = [RerunRung {
    id: 'q',
    truncation_scale: 1.0,
    voltage_scale: 1.0,
    switch_matrix_solver: false,
    corner_step_ends: true,
    retain_raws: false,
    interior_probe: true,
}];

/// The refined grid's new nodes: the calibration recipe compared with
/// revision 15, as the corner-step rung, under its own id.
pub(crate) const REFINED_NODE_RUNGS: [RerunRung; 1] = [RerunRung {
    id: 'n',
    truncation_scale: 1.0,
    voltage_scale: 1.0,
    switch_matrix_solver: false,
    corner_step_ends: true,
    retain_raws: false,
    interior_probe: false,
}];

/// The refined ladder's rungs: the ladder's recipes, each compared with
/// revision 15 as the refined new-node run was.
pub(crate) const REFINED_LADDER_RUNGS: [RerunRung; 3] = [
    RerunRung {
        corner_step_ends: true,
        ..RUNGS[0]
    },
    RerunRung {
        corner_step_ends: true,
        ..RUNGS[1]
    },
    RerunRung {
        corner_step_ends: true,
        ..RUNGS[2]
    },
];

/// The refined pre-check's single rung: the calibration recipe compared with
/// revision 15, as the refined new-node run was, every raw output retained.
pub(crate) const REFINED_PRECISION_CHECK_RUNGS: [RerunRung; 1] = [RerunRung {
    corner_step_ends: true,
    ..PRECISION_CHECK_RUNGS[0]
}];

/// The new nodes the refined grid's new-node policy runs.
const REFINED_NEW_NODES: usize = 20_454;

/// The identities of every admitted rerun policy: ladder, corner step, both
/// precision checks, the interior probe and both closer pilots on the uneven
/// grid's inputs; the refined grid's new nodes, its ladder and its probe on
/// the refined-grid inputs.
pub(crate) fn policy_identities() -> [String; 11] {
    [
        POLICY_BYTES,
        CORNER_STEP_POLICY_BYTES,
        PRECISION_CHECK_POLICY_BYTES,
        LOWER_CELLS_PRECISION_CHECK_POLICY_BYTES,
        INTERIOR_PROBE_POLICY_BYTES,
        CLOSER_SLEW_POLICY_BYTES,
        CLOSER_LOAD_POLICY_BYTES,
        REFINED_NODE_POLICY_BYTES,
        REFINED_LADDER_POLICY_BYTES,
        REFINED_PROBE_POLICY_BYTES,
        REFINED_PRECISION_CHECK_POLICY_BYTES,
    ]
    .map(|bytes| format!("{:x}", DigestSha256::digest(bytes)))
}

/// The policies on the refined-grid inputs.
pub(crate) fn refined_policy_identities() -> [String; 4] {
    [
        REFINED_NODE_POLICY_BYTES,
        REFINED_LADDER_POLICY_BYTES,
        REFINED_PROBE_POLICY_BYTES,
        REFINED_PRECISION_CHECK_POLICY_BYTES,
    ]
    .map(|bytes| format!("{:x}", DigestSha256::digest(bytes)))
}

/// What a policy's source is and what its listed conditions are there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PolicyKind {
    /// The full calibration; the list is exactly its invalid conditions.
    Ladder,
    /// The ladder's last rung; every listed condition is invalid there.
    CornerStep,
    /// The full calibration; every listed condition validated there.
    PrecisionCheck,
    /// The full calibration, named as the model's source; the list is every
    /// interior-probe condition, none of them a calibration node.
    InteriorProbe,
    /// The same source; the list is a subset of the closer-slew inventory.
    CloserSlew,
    /// The same source; the list is a subset of the closer-load inventory.
    CloserLoad,
    /// The uneven-grid model, on the refined-grid inputs; the list is every
    /// refined node that is not an uneven-grid node.
    RefinedNodes,
    /// The refined new-node run; the list is exactly its invalid conditions.
    RefinedLadder,
    /// The refined new-node run, named as the refined model's source; the list
    /// is every refined-probe condition, none of them a model node's name.
    RefinedProbe,
    /// The refined new-node run; every listed condition, a new node, validated
    /// there.
    RefinedPrecisionCheck,
}

impl PolicyKind {
    fn is_refined(self) -> bool {
        matches!(
            self,
            Self::RefinedNodes
                | Self::RefinedLadder
                | Self::RefinedProbe
                | Self::RefinedPrecisionCheck
        )
    }
}

const SOURCE_CONDITIONS: usize = 11_418;

#[derive(Debug, Clone)]
pub(crate) struct RerunPolicy {
    identity: Sha256,
    rungs: &'static [RerunRung],
    conditions: Vec<(u16, u8, u8)>,
    source_attempt_label: String,
    source_summary_sha256: String,
    kind: PolicyKind,
}

impl RerunPolicy {
    pub(crate) fn identity(&self) -> &Sha256 {
        &self.identity
    }

    /// The policy's rungs, in run order.
    pub(crate) fn rungs(&self) -> &'static [RerunRung] {
        self.rungs
    }

    /// Every listed condition, in canonical order.
    pub(crate) fn conditions(&self) -> &[(u16, u8, u8)] {
        &self.conditions
    }

    pub(crate) fn source_attempt_label(&self) -> &str {
        &self.source_attempt_label
    }

    pub(crate) fn source_summary_sha256(&self) -> &str {
        &self.source_summary_sha256
    }

    /// The refined grid's new-node policy, which has no calibration source.
    pub(crate) fn is_refined_nodes(&self) -> bool {
        self.kind == PolicyKind::RefinedNodes
    }

    /// The profile of one rung over `conditions`, a canonical-order subset of
    /// the listed conditions.
    pub(crate) fn rung_profile(
        &self,
        uneven: &ReferenceProfile,
        rung: RerunRung,
        conditions: Vec<(u16, u8, u8)>,
    ) -> Result<ReferenceProfile> {
        let mut listed = self.conditions.iter();
        if !self.rungs.contains(&rung)
            || conditions.is_empty()
            || !conditions
                .iter()
                .all(|condition| listed.any(|listed| listed == condition))
        {
            return Err(Error::case(
                "a rerun rung runs a canonical subset of the listed conditions",
            ));
        }
        uneven.for_uneven_rerun(self.identity.clone(), UnevenRerun { rung, conditions })
    }
}

/// Parse only an exact checked policy against the uneven-grid inputs and
/// the exact uneven-grid calibration profile. This grants no admission.
pub(crate) fn parse(
    bytes: &[u8],
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
) -> Result<RerunPolicy> {
    let (format, rungs, kind): (_, &'static [RerunRung], _) = if bytes == POLICY_BYTES {
        (
            "powerscope-uneven-grid-rerun-policy-v1",
            &RUNGS,
            PolicyKind::Ladder,
        )
    } else if bytes == CORNER_STEP_POLICY_BYTES {
        (
            "powerscope-uneven-grid-rerun-policy-v2",
            &CORNER_STEP_RUNGS,
            PolicyKind::CornerStep,
        )
    } else if bytes == PRECISION_CHECK_POLICY_BYTES {
        (
            "powerscope-uneven-grid-precision-check-policy-v1",
            &PRECISION_CHECK_RUNGS,
            PolicyKind::PrecisionCheck,
        )
    } else if bytes == LOWER_CELLS_PRECISION_CHECK_POLICY_BYTES {
        (
            "powerscope-uneven-grid-precision-check-policy-v2",
            &PRECISION_CHECK_RUNGS,
            PolicyKind::PrecisionCheck,
        )
    } else if bytes == INTERIOR_PROBE_POLICY_BYTES {
        (
            "powerscope-uneven-grid-interior-probe-policy-v1",
            &INTERIOR_PROBE_RUNGS,
            PolicyKind::InteriorProbe,
        )
    } else if bytes == CLOSER_SLEW_POLICY_BYTES {
        (
            "powerscope-uneven-grid-closer-slew-policy-v1",
            &INTERIOR_PROBE_RUNGS,
            PolicyKind::CloserSlew,
        )
    } else if bytes == CLOSER_LOAD_POLICY_BYTES {
        (
            "powerscope-uneven-grid-closer-load-policy-v1",
            &INTERIOR_PROBE_RUNGS,
            PolicyKind::CloserLoad,
        )
    } else if bytes == REFINED_NODE_POLICY_BYTES {
        (
            "powerscope-uneven-refined-new-node-policy-v1",
            &REFINED_NODE_RUNGS,
            PolicyKind::RefinedNodes,
        )
    } else if bytes == REFINED_LADDER_POLICY_BYTES {
        (
            "powerscope-uneven-refined-rerun-policy-v1",
            &REFINED_LADDER_RUNGS,
            PolicyKind::RefinedLadder,
        )
    } else if bytes == REFINED_PROBE_POLICY_BYTES {
        (
            "powerscope-uneven-refined-probe-policy-v1",
            &INTERIOR_PROBE_RUNGS,
            PolicyKind::RefinedProbe,
        )
    } else if bytes == REFINED_PRECISION_CHECK_POLICY_BYTES {
        (
            "powerscope-uneven-refined-precision-check-policy-v1",
            &REFINED_PRECISION_CHECK_RUNGS,
            PolicyKind::RefinedPrecisionCheck,
        )
    } else {
        return Err(Error::input(
            "failed-point rerun policy differs from the checked proposals",
        ));
    };
    let dto: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::input("invalid failed-point rerun policy JSON"))?;
    let stated_rungs: Vec<serde_json::Value> = rungs
        .iter()
        .map(|rung| {
            let mut stated = serde_json::json!({
                "id": rung.id.to_string(),
                "truncation_tolerance_scale": rung.truncation_scale,
                "voltage_tolerance_scale": rung.voltage_scale,
                "matrix_solver": if rung.switch_matrix_solver { "switched" } else { "calibration" },
            });
            if rung.corner_step_ends {
                stated["comparison"] = "corner_step_ends".into();
            }
            if rung.retain_raws {
                stated["raw_outputs"] = "retained".into();
            }
            if rung.interior_probe {
                stated["conditions"] = "interior_probe".into();
            }
            stated
        })
        .collect();
    let ladder = format!("{:x}", DigestSha256::digest(POLICY_BYTES));
    let probe_identity = format!("{:x}", DigestSha256::digest(INTERIOR_PROBE_POLICY_BYTES));
    let closer_slew_identity = format!("{:x}", DigestSha256::digest(CLOSER_SLEW_POLICY_BYTES));
    let refined_node_identity = format!("{:x}", DigestSha256::digest(REFINED_NODE_POLICY_BYTES));
    if dto["format"] != format
        || dto["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || dto["base_policy_sha256"] != uneven.profile_sha256().as_str()
        || !uneven.uneven_calibration()
        || uneven.uneven_rerun().is_some()
        || dto["rungs"] != serde_json::Value::from(stated_rungs)
        || (kind == PolicyKind::CornerStep && dto["source_rerun_policy_sha256"] != ladder.as_str())
        || (matches!(kind, PolicyKind::CloserSlew | PolicyKind::CloserLoad)
            && dto["probe_policy_sha256"] != probe_identity.as_str())
        || (kind == PolicyKind::CloserLoad
            && dto["closer_slew_policy_sha256"] != closer_slew_identity.as_str())
        || (matches!(
            kind,
            PolicyKind::RefinedLadder
                | PolicyKind::RefinedProbe
                | PolicyKind::RefinedPrecisionCheck
        ) && dto["source_policy_sha256"] != refined_node_identity.as_str())
        || (kind == PolicyKind::RefinedPrecisionCheck
            && dto["held_out_points_sha256"] != events::REFINED_HELD_OUT_POINTS_SHA256)
        || (kind.is_refined() != (inputs.calibration_grid() == CalibrationGrid::UnevenRefined))
    {
        return Err(Error::input(
            "failed-point rerun policy identity or recipe mismatch",
        ));
    }
    uneven.verify_inputs(inputs)?;
    let listed: BTreeSet<(u16, u8, u8)> = dto["conditions"]
        .as_array()
        .ok_or_else(|| Error::input("failed-point rerun conditions are absent"))?
        .iter()
        .map(|condition| {
            let parts = condition.as_array().filter(|parts| parts.len() == 3);
            let part = |index: usize| {
                parts
                    .and_then(|parts| parts[index].as_u64())
                    .ok_or_else(|| Error::input("failed-point rerun condition is malformed"))
            };
            Ok((
                u16::try_from(part(0)?).map_err(|_| Error::input("rerun event is invalid"))?,
                u8::try_from(part(1)?).map_err(|_| Error::input("rerun slew is invalid"))?,
                u8::try_from(part(2)?).map_err(|_| Error::input("rerun load is invalid"))?,
            ))
        })
        .collect::<Result<_>>()?;
    // Canonical order is the calibration inventory's, or the off-grid design's;
    // every listed condition must be one of its cases, each listed once.
    let probe = matches!(kind, PolicyKind::InteriorProbe | PolicyKind::RefinedProbe);
    let canonical = match kind {
        PolicyKind::InteriorProbe => events::interior_probe_cases(inputs, CaseKind::Pilot)?,
        PolicyKind::RefinedProbe => events::refined_probe_cases(inputs, CaseKind::Pilot)?,
        PolicyKind::CloserSlew => events::closer_slew_cases(inputs, CaseKind::Pilot)?,
        PolicyKind::CloserLoad => events::closer_load_cases(inputs, CaseKind::Pilot)?,
        _ => events::cases(inputs, CaseKind::Calibration)?,
    };
    let conditions: Vec<(u16, u8, u8)> = canonical
        .iter()
        .map(|case| {
            let id = case.id();
            (id.event().get(), id.slew_index(), id.load_index())
        })
        .filter(|condition| listed.contains(condition))
        .collect();
    let stated = dto["conditions"].as_array().map(Vec::len);
    // The new-node list is exactly the refined nodes off the uneven grid.
    let refined_nodes = kind == PolicyKind::RefinedNodes
        && canonical
            .iter()
            .filter(|case| {
                events::is_new_refined_node(case.id().slew_index(), case.id().load_index())
            })
            .count()
            != conditions.len();
    if conditions.is_empty()
        || conditions.len() != listed.len()
        || stated != Some(listed.len())
        || (probe && conditions.len() != canonical.len())
        || refined_nodes
        || (kind.is_refined()
            && kind != PolicyKind::RefinedProbe
            && conditions
                .iter()
                .any(|(_, slew, load)| !events::is_new_refined_node(*slew, *load)))
    {
        return Err(Error::input(
            "failed-point rerun conditions are not distinct canonical calibration cases",
        ));
    }
    let as_json = |conditions: &[(u16, u8, u8)]| {
        serde_json::Value::from(
            conditions
                .iter()
                .map(|(event, slew, load)| serde_json::json!([event, slew, load]))
                .collect::<Vec<_>>(),
        )
    };
    let label = dto["source_attempt_label"].as_str();
    let summary = dto["source_summary_sha256"].as_str();
    let (Some(label), Some(summary), true) =
        (label, summary, dto["conditions"] == as_json(&conditions))
    else {
        return Err(Error::input(
            "failed-point rerun source or condition order is invalid",
        ));
    };
    Sha256::try_new(summary.to_owned(), "rerun source summary hash")?;
    Ok(RerunPolicy {
        identity: Sha256::try_new(
            format!("{:x}", DigestSha256::digest(bytes)),
            "failed-point rerun policy hash",
        )?,
        rungs,
        conditions,
        source_attempt_label: label.to_owned(),
        source_summary_sha256: summary.to_owned(),
        kind,
    })
}

/// Check the source's terminal records before any label: its summary has the
/// policy's hash and finished with failures on these inputs. For the ladder
/// it is the full uneven-grid calibration whose invalid conditions are
/// exactly the listed ones; for the corner-step policy it is the ladder's
/// last rung, and every listed condition is invalid there; for the refined
/// ladder it is the refined new-node run, read with the refined grid's
/// summary cap, whose invalid conditions are exactly the listed ones; for the
/// refined probe it is that same run, with no condition in common. Every
/// case record is read through its summary binding.
pub(crate) fn verify_source(
    summary_path: &Path,
    policy: &RerunPolicy,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
) -> Result<()> {
    let refuse = |reason: &str| Error::approval(format!("rerun source calibration {reason}"));
    if policy.kind == PolicyKind::RefinedNodes {
        return Err(refuse("does not exist for the refined grid's new nodes"));
    }
    let refined_ladder = matches!(
        policy.kind,
        PolicyKind::RefinedLadder | PolicyKind::RefinedProbe | PolicyKind::RefinedPrecisionCheck
    );
    let bytes = read_regular(
        summary_path,
        super::evidence::calibration_summary_byte_cap(inputs.calibration_grid()),
    )
    .map_err(|_| refuse("summary is unreadable"))?;
    if format!("{:x}", DigestSha256::digest(&bytes)) != policy.source_summary_sha256 {
        return Err(refuse("summary hash differs from the policy"));
    }
    let summary: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| refuse("summary is not JSON"))?;
    let cases = summary["cases"].as_array();
    let ladder = format!("{:x}", DigestSha256::digest(POLICY_BYTES));
    let record = &summary["native_evidence"]["failed_point_rerun"];
    let last_rung = RUNGS[RUNGS.len() - 1].id.to_string();
    let refined_nodes = format!("{:x}", DigestSha256::digest(REFINED_NODE_POLICY_BYTES));
    let (profile, count) = if policy.kind == PolicyKind::CornerStep {
        if record["policy_sha256"] != ladder.as_str() || record["rung"] != last_rung.as_str() {
            return Err(refuse("summary is not the ladder's last rung"));
        }
        (
            ladder.as_str(),
            record["conditions"].as_array().map(Vec::len),
        )
    } else if refined_ladder {
        let rung = REFINED_NODE_RUNGS[0].id.to_string();
        if record["policy_sha256"] != refined_nodes.as_str()
            || record["rung"] != rung.as_str()
            || record["conditions"].as_array().map(Vec::len) != Some(REFINED_NEW_NODES)
        {
            return Err(refuse("summary is not the refined grid's new-node run"));
        }
        (refined_nodes.as_str(), Some(REFINED_NEW_NODES))
    } else {
        (uneven.profile_sha256().as_str(), Some(SOURCE_CONDITIONS))
    };
    if summary["format"] != "powerscope-cell-current-calibration-v1"
        || summary["attempt_label"] != policy.source_attempt_label.as_str()
        || summary["outcome"] != "finished_with_failures"
        || summary["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || summary["profile_sha256"] != profile
        || count.is_none()
        || cases.map(Vec::len) != count
    {
        return Err(refuse(
            "summary is not the policy's finished uneven-grid run",
        ));
    }
    let directory = summary_path
        .parent()
        .ok_or_else(|| refuse("directory is unavailable"))?;
    let states = read_case_states(directory, &summary).map_err(|reason| refuse(reason))?;
    let invalid: Vec<_> = states
        .iter()
        .filter(|(_, validated)| !validated)
        .map(|(condition, _)| *condition)
        .collect();
    let listed = match policy.kind {
        PolicyKind::Ladder | PolicyKind::RefinedLadder => invalid == policy.conditions,
        PolicyKind::CornerStep => policy
            .conditions
            .iter()
            .all(|condition| invalid.contains(condition)),
        PolicyKind::PrecisionCheck | PolicyKind::RefinedPrecisionCheck => {
            policy.conditions.iter().all(|condition| {
                states
                    .iter()
                    .any(|(state, validated)| state == condition && *validated)
            })
        }
        PolicyKind::InteriorProbe
        | PolicyKind::CloserSlew
        | PolicyKind::CloserLoad
        | PolicyKind::RefinedProbe => true,
        PolicyKind::RefinedNodes => false,
    };
    if !listed {
        return Err(refuse("invalid conditions differ from the policy's list"));
    }
    Ok(())
}

/// Every case record of a terminal calibration summary in `directory`, read
/// through its summary hash binding in index order: each condition and
/// whether it validated. The error is a fixed reason.
pub(crate) fn read_case_states(
    directory: &Path,
    summary: &serde_json::Value,
) -> std::result::Result<Vec<((u16, u8, u8), bool)>, &'static str> {
    read_case_states_of_kind(directory, summary, "calibration")
}

/// `read_case_states` for one case kind's records.
pub(crate) fn read_case_states_of_kind(
    directory: &Path,
    summary: &serde_json::Value,
    kind: &str,
) -> std::result::Result<Vec<((u16, u8, u8), bool)>, &'static str> {
    let cases_directory = directory.join("cases");
    if !std::fs::symlink_metadata(&cases_directory).is_ok_and(|metadata| metadata.is_dir()) {
        return Err("case directory is not a plain directory");
    }
    let mut states = Vec::new();
    for (index, entry) in summary["cases"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let path = format!("cases/case-{index:04}.json");
        if entry["path"] != path.as_str() {
            return Err("case index is not canonical");
        }
        let case_bytes = read_regular(
            &directory.join(&path),
            super::evidence::MAX_CASE_ARTIFACT_BYTES,
        )
        .map_err(|_| "case record is unreadable")?;
        if summary["artifact_sha256"][&path]
            != format!("{:x}", DigestSha256::digest(&case_bytes)).as_str()
        {
            return Err("case record differs from its summary binding");
        }
        let case: serde_json::Value =
            serde_json::from_slice(&case_bytes).map_err(|_| "case record is not JSON")?;
        let id = &case["case"]["case_id"];
        if *id != entry["case_id"] || id["kind"] != kind {
            return Err("case record names another case");
        }
        let validated = match case["case"]["state"].as_str() {
            Some("validated") => true,
            Some("invalid") => false,
            _ => return Err("case record is not terminal"),
        };
        let coordinate = |key: &str| id[key].as_u64().ok_or("case id is malformed");
        states.push((
            (
                u16::try_from(coordinate("event")?).map_err(|_| "case event is invalid")?,
                u8::try_from(coordinate("slew_index")?).map_err(|_| "case slew is invalid")?,
                u8::try_from(coordinate("load_index")?).map_err(|_| "case load is invalid")?,
            ),
            validated,
        ));
    }
    Ok(states)
}

/// Read one regular file, refusing a final symlink and anything over `cap`.
pub(crate) fn read_regular(path: &Path, cap: usize) -> std::io::Result<Vec<u8>> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > cap as u64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "not a bounded regular file",
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(cap as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > cap {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "file grew past its cap",
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod refined_tests;
