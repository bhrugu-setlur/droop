//! Read-only preparation. No process, attempt reservation or approval capability
//! is reachable here. The candidate is dropped after predictions are verified.

use super::contract::{self, digest};
use crate::cell_current::{
    acceptance_reference, deck, events,
    evidence::ReadAnchor,
    model::Model,
    types::{Prediction, Sha256},
    Case, CaseKind, Error, HeldOutSet, InputManifest, ReferenceProfile, Result,
};
use serde_json::{json, Value};
use std::path::Path;

const CANDIDATE_BYTES: usize = 277_069_787;
const CHUNKS: usize = 265;
const ARTIFACT_CAP: usize = 1024 * 1024;
// Full calibration retains all 37,044 invocation records in this immutable
// summary. Its exact pinned size is distinct from the new acceptance cap.
const CALIBRATION_SUMMARY_BYTES: usize = 30_000_600;

/// Closed preparation identities, distinct from any authenticated run contract.
/// Callers cannot replace a model, index or policy with a supplied hash.
struct Binding {
    candidate: &'static str,
    summary: &'static str,
    seal: &'static str,
    predictions: &'static str,
    resources: &'static [u8],
    storage_estimate: u64,
    required_free: u64,
    format: &'static str,
    full54: bool,
    set: HeldOutSet,
}

const FULL53: Binding = Binding {
    candidate: acceptance_reference::CANDIDATE_SHA256,
    summary: contract::CALIBRATION_SUMMARY,
    seal: contract::CALIBRATION_SEAL,
    predictions: contract::PREDICTION_INDEX,
    resources: contract::RESOURCES,
    storage_estimate: contract::STORAGE_ESTIMATE,
    required_free: contract::REQUIRED_FREE,
    format: "powerscope-full53-acceptance-preflight-v1",
    full54: false,
    set: HeldOutSet::Quarter,
};
const FULL54: Binding = Binding {
    candidate: acceptance_reference::FULL54_CANDIDATE_SHA256,
    summary: contract::FULL54_CALIBRATION_SUMMARY,
    seal: contract::FULL54_CALIBRATION_SEAL,
    predictions: contract::FULL54_PREDICTION_INDEX,
    resources: contract::FULL54_RESOURCES,
    storage_estimate: contract::FULL54_STORAGE_ESTIMATE,
    required_free: contract::REQUIRED_FREE,
    format: "powerscope-full54-acceptance-preflight-v1",
    full54: true,
    set: HeldOutSet::Quarter,
};
const OUTER_TWELFTHS: Binding = Binding {
    candidate: acceptance_reference::FULL54_CANDIDATE_SHA256,
    summary: contract::FULL54_CALIBRATION_SUMMARY,
    seal: contract::FULL54_CALIBRATION_SEAL,
    predictions: contract::OUTER_TWELFTHS_PREDICTION_INDEX,
    resources: contract::OUTER_TWELFTHS_RESOURCES,
    storage_estimate: contract::OUTER_TWELFTHS_STORAGE_ESTIMATE,
    required_free: contract::OUTER_TWELFTHS_REQUIRED_FREE,
    format: "powerscope-full54-outer-twelfths-acceptance-preflight-v1",
    full54: true,
    set: HeldOutSet::OuterTwelfths,
};

pub(super) struct PreparedPredictions {
    pub predictions: Vec<Prediction>,
    pub encoded: Vec<Vec<u8>>,
    pub index: Vec<u8>,
    pub deck_index_sha256: Sha256,
    pub report: Value,
}

/// Verify the fixed full53 candidate, every original prediction byte and every
/// proposed deck. The returned report expressly carries no native authority.
pub fn verify_full53_acceptance_preparation(
    inputs: &InputManifest,
    calibration_profile: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<Vec<u8>> {
    let prepared = prepare(inputs, calibration_profile, candidate_root, prediction_root)?;
    serde_json::to_vec_pretty(&prepared.report)
        .map_err(|_| Error::Evidence("acceptance preparation serialization failed".into()))
}

/// Verify candidate54 and its separately saved predictions and proposed decks.
/// This is read-only preparation, not a contract freeze or reference dispatch.
pub fn verify_full54_acceptance_preparation(
    inputs: &InputManifest,
    calibration_profile: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<Vec<u8>> {
    let prepared = prepare_full54(inputs, calibration_profile, candidate_root, prediction_root)?;
    serde_json::to_vec_pretty(&prepared.report)
        .map_err(|_| Error::Evidence("acceptance preparation serialization failed".into()))
}

/// Candidate54 on the approved outer-twelfths set, read-only like the others.
/// The calibration inputs are switched to that set here.
pub fn verify_full54_outer_twelfths_acceptance_preparation(
    inputs: &InputManifest,
    calibration_profile: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<Vec<u8>> {
    let inputs = inputs
        .clone()
        .with_held_out_set(HeldOutSet::OuterTwelfths)?;
    let prepared = prepare_outer_twelfths(
        &inputs,
        calibration_profile,
        candidate_root,
        prediction_root,
    )?;
    serde_json::to_vec_pretty(&prepared.report)
        .map_err(|_| Error::Evidence("acceptance preparation serialization failed".into()))
}

/// The uneven grid's held-out preparation, read-only like the others: the
/// assembled model through its pinned summary and chunks, the five calibration
/// summaries it names, every saved prediction byte and every deck the run may
/// render (main pass and retries). `base` is candidate54 on `base_inputs`.
/// `lower` selects the fresh set instead of the October 28 one.
pub fn verify_uneven_acceptance_preparation(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
    calibration_root: &Path,
    lower: bool,
) -> Result<Vec<u8>> {
    let inputs = inputs.clone().with_held_out_set(if lower {
        HeldOutSet::UnevenLowerCellCentres
    } else {
        HeldOutSet::UnevenCellCentres
    })?;
    let calibration = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::POLICY_BYTES,
        &inputs,
        base_inputs,
        base,
    )?;
    let prepared = prepare_uneven(
        &inputs,
        &calibration,
        candidate_root,
        prediction_root,
        calibration_root,
    )?;
    serde_json::to_vec_pretty(&prepared.report)
        .map_err(|_| Error::Evidence("acceptance preparation serialization failed".into()))
}

/// The refined grid's held-out preparation (`uneven-grid-refined-held-out-design.md`),
/// read-only like the uneven grid's: the format 7 model through its pinned
/// summary and chunks, the nine calibration summaries it names, every saved
/// prediction byte and every deck the run may render. `inputs` are the
/// refined-grid inputs; `base` is candidate54 on `base_inputs`.
pub fn verify_refined_acceptance_preparation(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
    calibration_root: &Path,
) -> Result<Vec<u8>> {
    let inputs = inputs.clone().with_held_out_set(HeldOutSet::RefinedDrawn)?;
    let calibration = crate::cell_current::uneven_grid::parse(
        crate::cell_current::uneven_grid::REFINED_POLICY_BYTES,
        &inputs,
        base_inputs,
        base,
    )?;
    let prepared = prepare_uneven(
        &inputs,
        &calibration,
        candidate_root,
        prediction_root,
        calibration_root,
    )?;
    serde_json::to_vec_pretty(&prepared.report)
        .map_err(|_| Error::Evidence("acceptance preparation serialization failed".into()))
}

/// Largest calibration summary the uneven model names (the full run's is
/// about 88 MB) and the assembly summary.
const UNEVEN_SOURCE_SUMMARY_BYTES: usize = 128 * 1024 * 1024;
const UNEVEN_ASSEMBLY_SUMMARY_BYTES: usize = 1024 * 1024;

pub(super) fn prepare_uneven(
    inputs: &InputManifest,
    calibration: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
    calibration_root: &Path,
) -> Result<PreparedPredictions> {
    let route = contract::UnevenRoute::for_set(inputs.held_out_set()).ok_or_else(|| {
        Error::approval("saved acceptance predictions belong to an uneven cell-centre set")
    })?;
    let profile = acceptance_reference::parse_uneven(route.policy(), inputs, calibration)?;
    let candidate = ReadAnchor::open(candidate_root)?;
    let summary = candidate.read(Path::new("summary.json"), UNEVEN_ASSEMBLY_SUMMARY_BYTES)?;
    if digest(&summary).as_str() != route.assembly_summary {
        return Err(Error::Evidence(
            "uneven model assembly summary changed".into(),
        ));
    }
    let summary: Value = serde_json::from_slice(&summary)
        .map_err(|_| Error::Evidence("invalid uneven model assembly summary".into()))?;
    let sources = verify_uneven_sources(&summary, &ReadAnchor::open(calibration_root)?, route)?;
    let model = load_uneven_model(&summary, &candidate, inputs, calibration, route)?;
    let retained = ReadAnchor::open(prediction_root)?;
    let index = retained.read(Path::new("index.json"), ARTIFACT_CAP)?;
    if digest(&index).as_str() != route.prediction_index {
        return Err(Error::Evidence(
            "original candidate prediction index changed".into(),
        ));
    }
    let decoded: Value = serde_json::from_slice(&index)
        .map_err(|_| Error::Evidence("invalid original prediction index".into()))?;
    let rows = decoded["predictions"]
        .as_array()
        .filter(|r| r.len() == 336)
        .ok_or_else(|| {
            Error::Evidence("prediction index must contain all 336 conditions".into())
        })?;
    let cases = events::cases(inputs, CaseKind::HeldOut)?;
    let fill_adjacent = uneven_fill_adjacent(inputs, &cases)?;
    let mut predictions = Vec::with_capacity(336);
    let mut encoded = Vec::with_capacity(336);
    let mut total = 0_u64;
    for (i, case) in cases.iter().enumerate() {
        let prediction = model.predict(case)?;
        let adjacent = fill_adjacent.contains(&i);
        let bytes = encode_uneven_prediction(&prediction, case, adjacent, route.set_name)?;
        let path = format!("case-{i:04}.json");
        verify_prediction_row(&rows[i], &path, case, &bytes)?;
        if rows[i]["fill_adjacent"] != adjacent {
            return Err(Error::Evidence(
                "original prediction index entry differs".into(),
            ));
        }
        if retained.read(Path::new(&path), ARTIFACT_CAP)? != bytes {
            return Err(Error::Evidence(
                "new prediction differs from original saved bytes".into(),
            ));
        }
        total += bytes.len() as u64;
        predictions.push(prediction);
        encoded.push(bytes);
    }
    drop(model);
    let retries = uneven_retry_profiles(&profile)?;
    let decks = deck_index(inputs, &profile, &retries)?;
    let deck_bytes = serde_json::to_vec(&decks)
        .map_err(|_| Error::Evidence("acceptance deck index serialization failed".into()))?;
    let deck_index_sha256 = digest(&deck_bytes);
    let report = json!({
        "format": "powerscope-uneven-grid-acceptance-preflight-v1",
        "status": "preparation_only_not_native_approval", "accuracy_claim": "not_evaluated",
        "native_references_generated": 0,
        "candidate_sha256": route.candidate,
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "calibration_profile_sha256": calibration.profile_sha256(),
        "reference_policy_sha256": profile.profile_sha256(),
        "calibration_archive_seal_sha256": contract::UNEVEN_CALIBRATION_SUMMARY,
        "calibration_summary_sha256": route.assembly_summary,
        "calibration_sources": sources,
        "held_out_set": route.set_name,
        "held_out_coordinates_sha256": route.coordinates_sha256,
        "fill_adjacent_cases": fill_adjacent,
        "prediction_index_sha256": digest(&index), "verified_predictions": predictions.len(),
        "verified_prediction_bytes": total, "fresh_requests": 3024,
        "possible_retry_requests": decks.len() - 3024,
        "metrics_policy_sha256": digest(contract::METRICS),
        "resource_policy_sha256": digest(route.resources),
        "storage_estimate_bytes": route.storage_estimate,
        "required_free_bytes": route.required_free,
        "deck_index_sha256": deck_index_sha256,
    });
    Ok(PreparedPredictions {
        predictions,
        encoded,
        index,
        deck_index_sha256,
        report,
    })
}

/// The held-out policy with each fixed retry rung, in rung order.
pub(super) fn uneven_retry_profiles(profile: &ReferenceProfile) -> Result<Vec<ReferenceProfile>> {
    crate::cell_current::uneven_rerun::RUNGS
        .iter()
        .map(|rung| profile.with_acceptance_retry(*rung))
        .collect()
}

/// Case indices of the policy's fill-adjacent conditions.
pub(super) fn uneven_fill_adjacent(inputs: &InputManifest, cases: &[Case]) -> Result<Vec<usize>> {
    let route = contract::UnevenRoute::for_set(inputs.held_out_set())
        .ok_or_else(|| Error::approval("the fill-adjacent list belongs to an uneven set"))?;
    Ok(cases
        .iter()
        .enumerate()
        .filter(|(_, case)| {
            route.fill_adjacent().contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ))
        })
        .map(|(i, _)| i)
        .collect())
}

/// Every deck the run may render: the 3,024 main-pass decks in condition
/// order, then each retry rung's event decks.
fn deck_index(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    retries: &[ReferenceProfile],
) -> Result<Vec<Value>> {
    let roles = [
        CaseKind::HeldOut,
        CaseKind::HeldOutInitialControl,
        CaseKind::HeldOutFinalControl,
    ]
    .into_iter()
    .map(|kind| events::cases(inputs, kind))
    .collect::<Result<Vec<_>>>()?;
    let mut decks = Vec::with_capacity(3024 * (1 + retries.len()) / 3);
    let render = |profile: &ReferenceProfile, case: &Case, level: usize| -> Result<Value> {
        let rendered = deck::render_checked_deck(inputs, profile, case, level)?;
        let bytes = rendered.bytes();
        if bytes.is_empty() || bytes.len() > ARTIFACT_CAP {
            return Err(Error::Evidence(
                "acceptance deck exceeds its fixed bound".into(),
            ));
        }
        let mut row = json!({"case_id": case.id(), "level": level,
            "byte_len": bytes.len(), "sha256": digest(bytes)});
        if let Some(rung) = profile.acceptance_retry() {
            row["retry_rung"] = rung.id.to_string().into();
        }
        Ok(row)
    };
    for i in 0..336 {
        for cases in &roles {
            for level in 0..3 {
                decks.push(render(profile, &cases[i], level)?);
            }
        }
    }
    for retry in retries {
        for case in &roles[0] {
            for level in 0..3 {
                decks.push(render(retry, case, level)?);
            }
        }
    }
    Ok(decks)
}

/// Each calibration source the assembly names must be retained unchanged as
/// `<attempt label>/summary.json` under the calibration archive: the uneven
/// model's five, or the refined model's nine (the uneven five, then the
/// refined runs, each read with its own grid's summary cap).
fn verify_uneven_sources(
    summary: &Value,
    archive: &ReadAnchor,
    route: &contract::UnevenRoute,
) -> Result<Vec<Value>> {
    let count = if route.is_refined() { 9 } else { 5 };
    let sources = summary["sources"]
        .as_array()
        .filter(|sources| {
            sources.len() == count
                && sources[0]["summary_sha256"] == contract::UNEVEN_CALIBRATION_SUMMARY
                && (!route.is_refined()
                    || sources
                        .iter()
                        .enumerate()
                        .all(|(i, s)| s["grid"] == if i < 5 { "uneven" } else { "refined" }))
        })
        .ok_or_else(|| Error::Evidence("uneven model calibration sources changed".into()))?;
    let mut verified = Vec::new();
    for source in sources {
        let label = source["attempt_label"]
            .as_str()
            .filter(|label| {
                !label.is_empty()
                    && label
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            })
            .ok_or_else(|| Error::Evidence("invalid uneven calibration source label".into()))?;
        let cap = if source["grid"] == "refined" {
            crate::cell_current::evidence::calibration_summary_byte_cap(
                crate::cell_current::types::CalibrationGrid::UnevenRefined,
            )
        } else {
            UNEVEN_SOURCE_SUMMARY_BYTES
        };
        let bytes = archive.read(&Path::new(label).join("summary.json"), cap)?;
        if source["summary_sha256"] != digest(&bytes).as_str() {
            return Err(Error::Evidence(
                "an uneven calibration source summary changed".into(),
            ));
        }
        verified.push(json!({"attempt_label": label, "byte_len": bytes.len(),
            "summary_sha256": source["summary_sha256"]}));
    }
    Ok(verified)
}

fn load_uneven_model(
    summary: &Value,
    root: &ReadAnchor,
    inputs: &InputManifest,
    calibration: &ReferenceProfile,
    route: &contract::UnevenRoute,
) -> Result<Model> {
    use crate::cell_current::types::CalibrationGrid;
    let (grid, format) = if route.is_refined() {
        (
            CalibrationGrid::UnevenRefined,
            "powerscope-cell-current-refined-model-assembly-v1",
        )
    } else {
        (
            CalibrationGrid::UnevenFactorTwo,
            "powerscope-cell-current-model-assembly-v1",
        )
    };
    let byte_len = summary["library"]["byte_len"]
        .as_u64()
        .filter(|&n| n > 0 && n <= crate::cell_current::model::model_byte_cap(grid) as u64)
        .ok_or_else(|| Error::Evidence("uneven model size changed".into()))?
        as usize;
    let chunks = summary["library"]["chunks"]
        .as_array()
        .ok_or_else(|| Error::Evidence("uneven model chunk inventory changed".into()))?;
    if summary["format"] != format
        || summary["outcome"] != "assembled"
        || summary["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || summary["profile_sha256"] != calibration.profile_sha256().as_str()
        || summary["library"]["sha256"] != route.candidate
    {
        return Err(Error::Evidence(
            "uneven model summary identities changed".into(),
        ));
    }
    let mut model = Vec::with_capacity(byte_len);
    for (i, row) in chunks.iter().enumerate() {
        let path = format!("library/chunk-{i:04}.bin");
        let bytes = root.read(Path::new(&path), ARTIFACT_CAP)?;
        if row["path"] != path
            || row["byte_len"].as_u64() != Some(bytes.len() as u64)
            || summary["artifact_sha256"][&path] != digest(&bytes).as_str()
            || model.len() + bytes.len() > byte_len
        {
            return Err(Error::Evidence(
                "uneven model chunk bytes or order changed".into(),
            ));
        }
        model.extend(bytes);
    }
    let hash = digest(&model);
    if model.len() != byte_len || hash.as_str() != route.candidate {
        return Err(Error::Evidence(
            "uneven model complete bytes changed".into(),
        ));
    }
    Model::parse(&model, &hash, inputs, calibration)
}

/// Byte-compatible with `uneven_held_out_prediction_preparation`, which
/// saved the originals.
fn encode_uneven_prediction(
    prediction: &Prediction,
    case: &Case,
    fill_adjacent: bool,
    set_name: &str,
) -> Result<Vec<u8>> {
    let mut value = prediction_value(prediction, case);
    value["held_out_set"] = set_name.into();
    value["fill_adjacent"] = fill_adjacent.into();
    let bytes = serde_json::to_vec(&value)
        .map_err(|_| Error::Evidence("prediction serialization failed".into()))?;
    if bytes.len() > ARTIFACT_CAP {
        return Err(Error::Evidence(
            "prediction exceeds fixed artifact bound".into(),
        ));
    }
    Ok(bytes)
}

pub(super) fn prepare_outer_twelfths(
    inputs: &InputManifest,
    base: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<PreparedPredictions> {
    prepare_bound(
        &OUTER_TWELFTHS,
        inputs,
        base,
        candidate_root,
        prediction_root,
    )
}

pub(super) fn prepare_full54(
    inputs: &InputManifest,
    base: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<PreparedPredictions> {
    prepare_bound(&FULL54, inputs, base, candidate_root, prediction_root)
}

pub(super) fn prepare(
    inputs: &InputManifest,
    base: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<PreparedPredictions> {
    prepare_bound(&FULL53, inputs, base, candidate_root, prediction_root)
}

fn prepare_bound(
    binding: &Binding,
    inputs: &InputManifest,
    base: &ReferenceProfile,
    candidate_root: &Path,
    prediction_root: &Path,
) -> Result<PreparedPredictions> {
    // Each binding's saved predictions belong to exactly one held-out set.
    if inputs.held_out_set() != binding.set {
        return Err(Error::approval(if binding.set == HeldOutSet::Quarter {
            "saved acceptance predictions belong to the quarter-point held-out set"
        } else {
            "saved acceptance predictions belong to the outer-twelfths held-out set"
        }));
    }
    let profile = match (binding.full54, binding.set) {
        (true, HeldOutSet::OuterTwelfths) => acceptance_reference::parse_outer_twelfths(
            acceptance_reference::OUTER_TWELFTHS_POLICY_BYTES,
            inputs,
            base,
        )?,
        (true, HeldOutSet::Quarter) => acceptance_reference::parse_full54(
            acceptance_reference::FULL54_POLICY_BYTES,
            inputs,
            base,
        )?,
        (
            true,
            HeldOutSet::UnevenCellCentres
            | HeldOutSet::UnevenLowerCellCentres
            | HeldOutSet::RefinedDrawn,
        ) => {
            return Err(Error::approval(
                "the full54 acceptance route has no uneven-grid held-out set",
            ))
        }
        (false, _) => {
            acceptance_reference::parse(acceptance_reference::POLICY_BYTES, inputs, base)?
        }
    };
    let model = load_model(binding, inputs, base, &ReadAnchor::open(candidate_root)?)?;
    let retained = ReadAnchor::open(prediction_root)?;
    let index = retained.read(Path::new("index.json"), ARTIFACT_CAP)?;
    if digest(&index).as_str() != binding.predictions {
        return Err(Error::Evidence(
            "original candidate prediction index changed".into(),
        ));
    }
    let decoded: Value = serde_json::from_slice(&index)
        .map_err(|_| Error::Evidence("invalid original prediction index".into()))?;
    let rows = decoded["predictions"]
        .as_array()
        .filter(|r| r.len() == 336)
        .ok_or_else(|| {
            Error::Evidence("prediction index must contain all 336 conditions".into())
        })?;
    let cases = events::cases(inputs, CaseKind::HeldOut)?;
    let mut predictions = Vec::with_capacity(336);
    let mut encoded = Vec::with_capacity(336);
    let mut total = 0_u64;
    for (i, case) in cases.iter().enumerate() {
        let prediction = model.predict(case)?;
        let bytes = encode_prediction(&prediction, case, binding.set)?;
        let path = format!("case-{i:04}.json");
        verify_prediction_row(&rows[i], &path, case, &bytes)?;
        if retained.read(Path::new(&path), ARTIFACT_CAP)? != bytes {
            return Err(Error::Evidence(
                "new prediction differs from original saved bytes".into(),
            ));
        }
        total += bytes.len() as u64;
        predictions.push(prediction);
        encoded.push(bytes);
    }
    // No model object is retained in the reference-stage package.
    drop(model);
    let mut decks = Vec::with_capacity(3024);
    let roles = [
        CaseKind::HeldOut,
        CaseKind::HeldOutInitialControl,
        CaseKind::HeldOutFinalControl,
    ]
    .into_iter()
    .map(|kind| events::cases(inputs, kind))
    .collect::<Result<Vec<_>>>()?;
    for i in 0..336 {
        for cases in &roles {
            for level in 0..3 {
                let case = &cases[i];
                let rendered = deck::render_checked_deck(inputs, &profile, case, level)?;
                let bytes = rendered.bytes();
                if bytes.is_empty() || bytes.len() > ARTIFACT_CAP {
                    return Err(Error::Evidence(
                        "acceptance deck exceeds its fixed bound".into(),
                    ));
                }
                decks.push(json!({"case_id": case.id(), "level": level,
                    "byte_len": bytes.len(), "sha256": digest(bytes)}));
            }
        }
    }
    let deck_bytes = serde_json::to_vec(&decks)
        .map_err(|_| Error::Evidence("acceptance deck index serialization failed".into()))?;
    let deck_index_sha256 = digest(&deck_bytes);
    let report = json!({
        "format": binding.format,
        "status": "preparation_only_not_native_approval", "accuracy_claim": "not_evaluated",
        "native_references_generated": 0, "candidate_sha256": binding.candidate,
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "calibration_profile_sha256": base.profile_sha256(), "reference_policy_sha256": profile.profile_sha256(),
        "calibration_archive_seal_sha256": binding.seal,
        "calibration_summary_sha256": binding.summary,
        "prediction_index_sha256": digest(&index), "verified_predictions": predictions.len(),
        "verified_prediction_bytes": total, "fresh_requests": decks.len(),
        "metrics_policy_sha256": digest(contract::METRICS), "resource_policy_sha256": digest(binding.resources),
        "storage_estimate_bytes": binding.storage_estimate, "required_free_bytes": binding.required_free,
        "deck_index_sha256": deck_index_sha256, "deck_index": decks,
    });
    Ok(PreparedPredictions {
        predictions,
        encoded,
        index,
        deck_index_sha256,
        report,
    })
}

fn load_model(
    binding: &Binding,
    inputs: &InputManifest,
    base: &ReferenceProfile,
    root: &ReadAnchor,
) -> Result<Model> {
    let summary = root.read(Path::new("summary.json"), CALIBRATION_SUMMARY_BYTES)?;
    if digest(&summary).as_str() != binding.summary {
        return Err(Error::Evidence("candidate summary changed".into()));
    }
    let summary: Value = serde_json::from_slice(&summary)
        .map_err(|_| Error::Evidence("invalid candidate53 summary".into()))?;
    let chunks = summary["library"]["chunks"]
        .as_array()
        .filter(|c| c.len() == CHUNKS)
        .ok_or_else(|| Error::Evidence("candidate53 chunk inventory changed".into()))?;
    if summary["outcome"] != "candidate"
        || summary["phase"] != "calibration"
        || summary["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || summary["profile_sha256"] != base.profile_sha256().as_str()
        || summary["library"]["byte_len"] != CANDIDATE_BYTES
        || summary["library"]["sha256"] != binding.candidate
    {
        return Err(Error::Evidence(
            "candidate53 summary identities changed".into(),
        ));
    }
    let mut model = Vec::with_capacity(CANDIDATE_BYTES);
    for (i, row) in chunks.iter().enumerate() {
        let path = format!("library/chunk-{i:04}.bin");
        let bytes = root.read(Path::new(&path), ARTIFACT_CAP)?;
        if row["path"] != path
            || row["byte_len"].as_u64() != Some(bytes.len() as u64)
            || summary["artifact_sha256"][&path] != digest(&bytes).as_str()
            || model.len() + bytes.len() > CANDIDATE_BYTES
        {
            return Err(Error::Evidence(
                "candidate53 chunk bytes or order changed".into(),
            ));
        }
        model.extend(bytes);
    }
    if model.len() != CANDIDATE_BYTES || digest(&model).as_str() != binding.candidate {
        return Err(Error::Evidence("candidate53 complete bytes changed".into()));
    }
    Model::parse(&model, &digest(&model), inputs, base)
}

// Byte-compatible with the original preparation exporters. Do not parse and
// re-encode the saved floating-point data to create a false match.
fn prediction_value(prediction: &Prediction, case: &Case) -> Value {
    json!({
        "format": "powerscope-preparation-prediction-v1", "case_id": prediction.case_id(),
        "slew_s": case.slew_s(), "load_f": case.load_f(),
        "input_manifest_sha256": prediction.input_manifest_sha256(),
        "profile_sha256": prediction.profile_sha256(), "model_sha256": prediction.model_sha256(),
        "source_sha256": prediction.source_sha256(), "time_unit": "s", "current_unit": "a",
        "points": prediction.supply_current_a().points().iter().map(|p| [p.t_s(),p.value()]).collect::<Vec<_>>(),
        "initial_current_a": prediction.endpoints().initial_a(), "final_current_a": prediction.endpoints().final_a(),
    })
}

fn encode_prediction(prediction: &Prediction, case: &Case, set: HeldOutSet) -> Result<Vec<u8>> {
    let mut value = prediction_value(prediction, case);
    // The exporter names the fresh set in each prediction (saved_replay.rs).
    if set == HeldOutSet::OuterTwelfths {
        value["held_out_set"] = "outer_twelfths".into();
    }
    let bytes = serde_json::to_vec(&value)
        .map_err(|_| Error::Evidence("prediction serialization failed".into()))?;
    if bytes.len() > ARTIFACT_CAP {
        return Err(Error::Evidence(
            "prediction exceeds fixed artifact bound".into(),
        ));
    }
    Ok(bytes)
}

fn verify_prediction_row(row: &Value, path: &str, case: &Case, bytes: &[u8]) -> Result<()> {
    if row["case_id"]
        != serde_json::to_value(case.id()).map_err(|_| Error::case("invalid case ID"))?
        || row["path"] != path
        || row["byte_len"].as_u64() != Some(bytes.len() as u64)
        || row["sha256"] != digest(bytes).as_str()
    {
        return Err(Error::Evidence(
            "original prediction index entry differs".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full54_resources_keep_bounds_and_the_earlier_free_space_floor() {
        let r: Value = serde_json::from_slice(contract::FULL54_RESOURCES).unwrap();
        let old: Value = serde_json::from_slice(contract::RESOURCES).unwrap();
        let mib = 1024_u64 * 1024;
        let estimate = 3024 * (22_085_114 + 4 * mib) + 4 * 1024 * mib + 129_348_409 + 4 * 64 * mib;
        assert_eq!(estimate, FULL54.storage_estimate);
        assert_eq!(r["storage_estimate_bytes"].as_u64(), Some(estimate));
        assert_eq!(
            r["required_free_bytes"].as_u64(),
            Some(contract::REQUIRED_FREE)
        );
        assert!((estimate * 3).div_ceil(2) + contract::FIXED_RESERVE <= contract::REQUIRED_FREE);
        for (key, value) in old.as_object().unwrap() {
            if ![
                "format",
                "planning_maximum_observed_full53_raw_bytes",
                "planning_saved_prediction_bytes",
                "storage_estimate_bytes",
            ]
            .contains(&key.as_str())
            {
                assert_eq!(&r[key], value, "resource field {key}");
            }
        }
        assert_eq!(
            r["planning_maximum_observed_full54_raw_bytes"],
            old["planning_maximum_observed_full53_raw_bytes"]
        );
        assert_ne!(FULL53.candidate, FULL54.candidate);
        assert_ne!(FULL53.summary, FULL54.summary);
        assert_ne!(FULL53.predictions, FULL54.predictions);
        assert_ne!(FULL53.seal, FULL54.seal);
    }

    #[test]
    fn quarter_point_predictions_refuse_the_fresh_held_out_set() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let base = crate::cell_current::parse_profile(
            include_bytes!(
                "../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        let inputs = inputs
            .with_held_out_set(crate::cell_current::HeldOutSet::OuterTwelfths)
            .unwrap();
        let missing = Path::new("/nonexistent-candidate-root");
        let Err(error) = prepare_bound(&FULL54, &inputs, &base, missing, missing) else {
            panic!("quarter-point predictions accepted the fresh held-out set");
        };
        assert!(error.to_string().contains("quarter-point"), "{error}");
    }

    #[test]
    fn prediction_rows_bind_case_order_bytes_and_length() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let cases = events::cases(&inputs, CaseKind::HeldOut).unwrap();
        let bytes = b"synthetic prediction bytes";
        let row = json!({"case_id":cases[0].id(),"path":"case-0000.json","byte_len":bytes.len(),"sha256":digest(bytes)});
        assert!(verify_prediction_row(&row, "case-0000.json", &cases[0], bytes).is_ok());
        assert!(verify_prediction_row(&row, "case-0001.json", &cases[0], bytes).is_err());
        assert!(verify_prediction_row(&row, "case-0000.json", &cases[1], bytes).is_err());
        assert!(verify_prediction_row(&row, "case-0000.json", &cases[0], b"altered").is_err());
        for field in ["case_id", "path", "byte_len", "sha256"] {
            let mut altered = row.clone();
            altered.as_object_mut().unwrap().remove(field);
            assert!(verify_prediction_row(&altered, "case-0000.json", &cases[0], bytes).is_err());
        }
    }
}
