//! Uneven-grid model assembly (plan step 6,
//! `docs/development/uneven-grid-model-assembly.md`). The fixed policy names
//! the full calibration and its rerun rungs by summary hash. Each condition
//! takes its saved row from the first source that validated it; a condition
//! no source validated is filled from its two measured neighbours by the fixed
//! rule. No simulator runs, and no accuracy claim follows.

use super::model::{
    assemble_model, fill_row, model_format_version, parse_row_artifact, FillAxis, Model, TableRow,
};
use super::types::Sha256;
use super::uneven_rerun::{self, read_case_states, read_regular};
use super::{events, Case, CaseKind, Error, InputManifest, ReferenceProfile, Result};
use sha2::{Digest, Sha256 as DigestSha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-grid-model-assembly.json");
/// The refined model's assembly (`docs/development/uneven-grid-refined-plan.md`,
/// after the run, step 2): the uneven policy's rows carried, then the refined
/// new-node run and its ladder rungs, then the fixed fills.
pub(crate) const REFINED_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-model-assembly.json");
/// The same rows and sources as `REFINED_POLICY_BYTES`, assembled as model
/// format 7, whose blend is the run-consistent lobe-aligned blend
/// (`docs/development/uneven-grid-refined-miss-fix.md`); fills use that blend.
pub(crate) const REFINED_ALIGNED_POLICY_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/uneven-refined-aligned-model-assembly.json");

type Condition = (u16, u8, u8);

#[derive(Debug, Clone)]
struct Source {
    label: String,
    summary_sha256: String,
    profile_sha256: String,
    rung: Option<char>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StatedFill {
    condition: Condition,
    axis: FillAxis,
    neighbours: [Condition; 2],
}

#[derive(Debug, Clone)]
pub(crate) struct AssemblyPolicy {
    identity: Sha256,
    sources: Vec<Source>,
    fills: Vec<StatedFill>,
}

impl AssemblyPolicy {
    pub(crate) fn identity(&self) -> &Sha256 {
        &self.identity
    }

    /// Source attempt labels and summary hashes, in selection order.
    pub(crate) fn sources(&self) -> Vec<(&str, &str)> {
        self.sources
            .iter()
            .map(|source| (source.label.as_str(), source.summary_sha256.as_str()))
            .collect()
    }
}

/// One filled condition as assembled.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Fill {
    pub(crate) condition: Condition,
    pub(crate) axis: FillAxis,
    pub(crate) neighbours: [Condition; 2],
    /// The upper neighbour's weight; the lower one has the rest.
    pub(crate) upper_weight: f64,
    pub(crate) fill_identity: String,
    /// The stored row against the model blend it averages.
    pub(crate) representation_maximum_difference_a: f64,
    pub(crate) representation_integrated_difference_c: f64,
}

pub(crate) struct Assembly {
    pub(crate) model: Model,
    /// Per canonical calibration condition: its source's index, or `None`
    /// for a fill.
    pub(crate) selection: Vec<Option<usize>>,
    pub(crate) fills: Vec<Fill>,
}

fn condition(value: &serde_json::Value) -> Option<Condition> {
    let parts = value.as_array().filter(|parts| parts.len() == 3)?;
    Some((
        u16::try_from(parts[0].as_u64()?).ok()?,
        u8::try_from(parts[1].as_u64()?).ok()?,
        u8::try_from(parts[2].as_u64()?).ok()?,
    ))
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", DigestSha256::digest(bytes))
}

/// Parse only the exact checked policy against the uneven-grid inputs and
/// calibration profile: the full calibration, then the ladder rungs a, b, c,
/// then the corner-step rung d, each under its own profile identity.
pub(crate) fn parse(
    bytes: &[u8],
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
) -> Result<AssemblyPolicy> {
    if bytes != POLICY_BYTES {
        return Err(Error::input(
            "model assembly policy differs from the checked proposal",
        ));
    }
    let refuse = || Error::input("model assembly policy identity or sources mismatch");
    let dto: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Error::input("invalid model assembly JSON"))?;
    if dto["format"] != "powerscope-uneven-grid-model-assembly-v1"
        || dto["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || dto["base_policy_sha256"] != uneven.profile_sha256().as_str()
        || !uneven.uneven_calibration()
        || uneven.uneven_rerun().is_some()
    {
        return Err(refuse());
    }
    uneven.verify_inputs(inputs)?;
    let [ladder, corner, ..] = uneven_rerun::policy_identities();
    let mut expected = vec![(uneven.profile_sha256().as_str().to_owned(), None)];
    expected.extend(
        uneven_rerun::RUNGS
            .iter()
            .map(|rung| (ladder.clone(), Some(rung.id))),
    );
    expected.extend(
        uneven_rerun::CORNER_STEP_RUNGS
            .iter()
            .map(|rung| (corner.clone(), Some(rung.id))),
    );
    let stated = dto["sources"].as_array().ok_or_else(refuse)?;
    if stated.len() != expected.len() {
        return Err(refuse());
    }
    let mut sources = Vec::new();
    for (source, (profile, rung)) in stated.iter().zip(expected) {
        let stated_rung = match &source["rung"] {
            serde_json::Value::Null => None,
            value => value.as_str().and_then(|id| id.chars().next()),
        };
        let (Some(label), Some(summary)) = (
            source["attempt_label"].as_str(),
            source["summary_sha256"].as_str(),
        ) else {
            return Err(refuse());
        };
        if source["profile_sha256"] != profile.as_str() || stated_rung != rung {
            return Err(refuse());
        }
        Sha256::try_new(summary.to_owned(), "assembly source summary hash")?;
        sources.push(Source {
            label: label.to_owned(),
            summary_sha256: summary.to_owned(),
            profile_sha256: profile,
            rung,
        });
    }
    let fills = stated_fills(&dto["fills"]).ok_or_else(refuse)?;
    Ok(AssemblyPolicy {
        identity: Sha256::try_new(sha(bytes), "model assembly policy hash")?,
        sources,
        fills,
    })
}

/// A policy's stated fills, or `None` if any is malformed.
fn stated_fills(value: &serde_json::Value) -> Option<Vec<StatedFill>> {
    value
        .as_array()?
        .iter()
        .map(|fill| {
            let axis = match fill["axis"].as_str()? {
                "load" => FillAxis::Load,
                "slew" => FillAxis::Slew,
                _ => return None,
            };
            let neighbours = fill["neighbours"].as_array().filter(|n| n.len() == 2)?;
            Some(StatedFill {
                condition: condition(&fill["condition"])?,
                axis,
                neighbours: [condition(&neighbours[0])?, condition(&neighbours[1])?],
            })
        })
        .collect()
}

/// The refined model's fixed assembly policy.
#[derive(Debug, Clone)]
pub(crate) struct RefinedAssemblyPolicy {
    identity: Sha256,
    sources: Vec<RefinedSource>,
    fills: Vec<StatedFill>,
    format_version: u32,
}

impl RefinedAssemblyPolicy {
    pub(crate) fn identity(&self) -> &Sha256 {
        &self.identity
    }

    /// The model format this policy assembles: 6, or 7 for the aligned policy.
    pub(crate) fn format_version(&self) -> u32 {
        self.format_version
    }
}

/// Parse only an exact checked refined assembly policy against the refined
/// inputs and calibration profile: it names the uneven assembly policy, whose
/// rows it carries, then the refined new-node run (rung n) and the refined
/// ladder's rungs a, b and c, each under its own policy identity. The original
/// policy assembles model format 6; the aligned policy the same rows as 7.
pub(crate) fn parse_refined(
    bytes: &[u8],
    inputs: &InputManifest,
    refined: &ReferenceProfile,
) -> Result<RefinedAssemblyPolicy> {
    let (format, format_version) = if bytes == REFINED_POLICY_BYTES {
        (
            "powerscope-uneven-refined-model-assembly-v1",
            super::model::refined_model_format_version(false),
        )
    } else if bytes == REFINED_ALIGNED_POLICY_BYTES {
        (
            "powerscope-uneven-refined-aligned-model-assembly-v1",
            super::model::refined_model_format_version(true),
        )
    } else {
        return Err(Error::input(
            "refined model assembly policy differs from the checked proposal",
        ));
    };
    let refuse = || Error::input("refined model assembly policy identity or sources mismatch");
    let dto: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::input("invalid refined model assembly JSON"))?;
    if dto["format"] != format
        || inputs.calibration_grid() != super::types::CalibrationGrid::UnevenRefined
        || dto["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || dto["base_policy_sha256"] != refined.profile_sha256().as_str()
        || refined.profile_sha256().as_str() != sha(super::uneven_grid::REFINED_POLICY_BYTES)
        || !refined.uneven_calibration()
        || refined.uneven_rerun().is_some()
        || dto["uneven_assembly_policy_sha256"] != sha(POLICY_BYTES).as_str()
    {
        return Err(refuse());
    }
    refined.verify_inputs(inputs)?;
    let mut expected: Vec<(&'static [u8], char)> = uneven_rerun::REFINED_NODE_RUNGS
        .iter()
        .map(|rung| (uneven_rerun::REFINED_NODE_POLICY_BYTES, rung.id))
        .collect();
    expected.extend(
        uneven_rerun::REFINED_LADDER_RUNGS
            .iter()
            .map(|rung| (uneven_rerun::REFINED_LADDER_POLICY_BYTES, rung.id)),
    );
    let stated = dto["sources"].as_array().ok_or_else(refuse)?;
    if stated.len() != expected.len() {
        return Err(refuse());
    }
    let mut sources = Vec::new();
    for (source, (policy_bytes, rung)) in stated.iter().zip(expected) {
        let (Some(label), Some(summary)) = (
            source["attempt_label"].as_str(),
            source["summary_sha256"].as_str(),
        ) else {
            return Err(refuse());
        };
        if source["policy_sha256"] != sha(policy_bytes).as_str()
            || source["rung"] != rung.to_string().as_str()
        {
            return Err(refuse());
        }
        Sha256::try_new(summary.to_owned(), "refined assembly source summary hash")?;
        sources.push(RefinedSource {
            label: label.to_owned(),
            summary_sha256: summary.to_owned(),
            policy_bytes,
            rung,
        });
    }
    Ok(RefinedAssemblyPolicy {
        identity: Sha256::try_new(sha(bytes), "refined model assembly policy hash")?,
        sources,
        fills: stated_fills(&dto["fills"]).ok_or_else(refuse)?,
        format_version,
    })
}

/// The profile a source's rows were saved under: the calibration profile for
/// the full run, its rung's profile for a rerun rung.
fn source_profile(
    source: &Source,
    summary: &serde_json::Value,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
) -> Result<ReferenceProfile> {
    let Some(rung) = source.rung else {
        return Ok(uneven.clone());
    };
    let refuse = || Error::approval(format!("assembly source {} is not its rung", source.label));
    let record = &summary["native_evidence"]["failed_point_rerun"];
    if record["rung"] != rung.to_string().as_str()
        || record["policy_sha256"] != source.profile_sha256.as_str()
    {
        return Err(refuse());
    }
    let bytes = if uneven_rerun::CORNER_STEP_RUNGS
        .iter()
        .any(|corner| corner.id == rung)
    {
        uneven_rerun::CORNER_STEP_POLICY_BYTES
    } else {
        uneven_rerun::POLICY_BYTES
    };
    let policy = uneven_rerun::parse(bytes, inputs, uneven)?;
    let rung = *policy
        .rungs()
        .iter()
        .find(|known| known.id == rung)
        .ok_or_else(refuse)?;
    let conditions = record["conditions"]
        .as_array()
        .ok_or_else(refuse)?
        .iter()
        .map(|value| condition(value).ok_or_else(refuse))
        .collect::<Result<Vec<_>>>()?;
    policy.rung_profile(uneven, rung, conditions)
}

/// Assemble the model from the sources' terminal summaries, given in policy
/// order. Every summary, case record and row is read through hash bindings.
pub(crate) fn assemble(
    policy: &AssemblyPolicy,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
    summaries: &[&Path],
) -> Result<Assembly> {
    let measured = measured_rows(policy, inputs, uneven, summaries)?;
    let Measured {
        cases,
        index,
        selection,
        mut rows,
    } = measured;
    let format_version = model_format_version(inputs, uneven)?;
    let fills = fill_unmeasured(
        &policy.fills,
        (inputs, uneven, format_version),
        (&cases, &index),
        &selection,
        &mut rows,
    )?;
    Ok(Assembly {
        model: finish(rows, &cases, (inputs, uneven, format_version))?,
        selection,
        fills,
    })
}

/// A grid's canonical calibration cases, their positions, and each
/// position's selected source and row so far.
struct Measured {
    cases: Vec<Case>,
    index: BTreeMap<Condition, usize>,
    selection: Vec<Option<usize>>,
    rows: Vec<Option<TableRow>>,
}

fn coordinate(case: &Case) -> Condition {
    let id = case.id();
    (id.event().get(), id.slew_index(), id.load_index())
}

fn canonical(inputs: &InputManifest) -> Result<Measured> {
    let cases = events::cases(inputs, CaseKind::Calibration)?;
    let index = cases
        .iter()
        .enumerate()
        .map(|(position, case)| (coordinate(case), position))
        .collect();
    Ok(Measured {
        selection: vec![None; cases.len()],
        rows: vec![None; cases.len()],
        cases,
        index,
    })
}

/// Each uneven-grid condition's row from the first of the policy's sources
/// that validated it; unvalidated conditions stay empty.
fn measured_rows(
    policy: &AssemblyPolicy,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
    summaries: &[&Path],
) -> Result<Measured> {
    if summaries.len() != policy.sources.len() {
        return Err(Error::input(
            "model assembly needs every source summary, in policy order",
        ));
    }
    let Measured {
        cases,
        index,
        mut selection,
        mut rows,
    } = canonical(inputs)?;
    for (source_index, (source, path)) in policy.sources.iter().zip(summaries).enumerate() {
        let outcomes: &[&str] = if source.rung.is_none() {
            &["finished_with_failures"]
        } else {
            &["finished_with_failures", "complete"]
        };
        let terminal = SourceRun {
            label: &source.label,
            summary_sha256: &source.summary_sha256,
            profile_sha256: &source.profile_sha256,
            summary_cap: super::evidence::UNEVEN_GRID_CALIBRATION_SUMMARY_BYTES,
            outcomes,
        };
        let read = read_source_rows(
            &terminal,
            path,
            inputs,
            (&cases, &index),
            &|position| selection[position].is_some(),
            &|summary| source_profile(source, summary, inputs, uneven),
        )?;
        for (position, row) in read {
            selection[position] = Some(source_index);
            rows[position] = Some(row);
        }
    }
    Ok(Measured {
        cases,
        index,
        selection,
        rows,
    })
}

/// Derive every fill from the fixed rule, require the policy's list, and
/// fill each from its two measured neighbours.
fn fill_unmeasured(
    stated: &[StatedFill],
    (inputs, profile, format_version): (&InputManifest, &ReferenceProfile, u32),
    (cases, index): (&[Case], &BTreeMap<Condition, usize>),
    selection: &[Option<usize>],
    rows: &mut [Option<TableRow>],
) -> Result<Vec<Fill>> {
    let conditions: Vec<Condition> = cases.iter().map(coordinate).collect();
    let measured: Vec<bool> = selection.iter().map(Option::is_some).collect();
    let derived = derive_fills(&conditions, &measured)?;
    if derived != stated {
        return Err(Error::case(
            "the conditions no source validated differ from the policy's fills",
        ));
    }
    let mut fills = Vec::new();
    for fill in &derived {
        let at = |condition: &Condition| index[condition];
        let [lower, upper] = fill.neighbours.map(|neighbour| at(&neighbour));
        let filled = fill_row(
            inputs,
            profile,
            &cases[at(&fill.condition)],
            (&cases[lower], rows[lower].as_ref().expect("measured")),
            (&cases[upper], rows[upper].as_ref().expect("measured")),
            format_version,
        )?;
        if filled.axis != fill.axis {
            return Err(Error::case("a fill's axis differs from the rule"));
        }
        fills.push(Fill {
            condition: fill.condition,
            axis: filled.axis,
            neighbours: fill.neighbours,
            upper_weight: filled.upper_weight,
            fill_identity: filled.row.raw_sha256().as_str().to_owned(),
            representation_maximum_difference_a: filled.representation_maximum_difference_a,
            representation_integrated_difference_c: filled.representation_integrated_difference_c,
        });
        rows[at(&fill.condition)] = Some(filled.row);
    }
    Ok(fills)
}

/// The model from one row per canonical case.
fn finish(
    rows: Vec<Option<TableRow>>,
    cases: &[Case],
    (inputs, profile, format_version): (&InputManifest, &ReferenceProfile, u32),
) -> Result<Model> {
    let rows: Vec<TableRow> = rows
        .into_iter()
        .map(|row| row.ok_or_else(|| Error::case("an assembled row is missing")))
        .collect::<Result<_>>()?;
    let distinct: BTreeSet<_> = rows.iter().map(|row| row.case_id().clone()).collect();
    if distinct.len() != cases.len() {
        return Err(Error::case("assembled rows repeat a condition"));
    }
    assemble_model(rows, inputs, profile, format_version)
}

/// A refined-grid source run: the new-node run or a later failed-point rerun
/// rung on the refined inputs, under its exact rerun policy.
#[derive(Debug, Clone)]
pub(crate) struct RefinedSource {
    pub(crate) label: String,
    pub(crate) summary_sha256: String,
    pub(crate) policy_bytes: &'static [u8],
    pub(crate) rung: char,
}

/// The refined model as assembled.
pub(crate) struct RefinedAssembly {
    pub(crate) model: Model,
    /// Per refined condition: the uneven policy's source index, then the
    /// refined sources' indices after those, or `None` for a fill.
    pub(crate) selection: Vec<Option<usize>>,
    /// Refined positions whose rows were carried from the uneven grid.
    pub(crate) carried: usize,
    pub(crate) fills: Vec<Fill>,
}

/// Assemble the refined model (`docs/development/uneven-grid-refined-plan.md`):
/// every measured uneven-grid row, read exactly as the uneven assembly reads
/// it, enters unchanged at its node on the refined grid after a bit-identity
/// check of event, slew and load; then each refined source's validated rows,
/// first source first; then the fixed fill rule on the refined grid, which
/// must give exactly `stated_fills`.
pub(crate) fn assemble_refined(
    uneven_policy: &AssemblyPolicy,
    (uneven_inputs, uneven): (&InputManifest, &ReferenceProfile),
    uneven_summaries: &[&Path],
    (inputs, refined): (&InputManifest, &ReferenceProfile),
    sources: &[(RefinedSource, &Path)],
    policy: &RefinedAssemblyPolicy,
) -> Result<RefinedAssembly> {
    let (stated_fills, format_version) = (&policy.fills, policy.format_version());
    if inputs.calibration_grid() != super::types::CalibrationGrid::UnevenRefined
        || !refined.uneven_calibration()
        || refined.uneven_rerun().is_some()
        || refined.profile_sha256().as_str() != sha(super::uneven_grid::REFINED_POLICY_BYTES)
    {
        return Err(Error::input(
            "the refined model needs the refined inputs and calibration profile",
        ));
    }
    let old = measured_rows(uneven_policy, uneven_inputs, uneven, uneven_summaries)?;
    let Measured {
        cases,
        index,
        mut selection,
        mut rows,
    } = canonical(inputs)?;
    let mut carried = 0;
    for ((case, source), row) in old.cases.iter().zip(&old.selection).zip(old.rows) {
        let (Some(source), Some(row)) = (source, row) else {
            continue;
        };
        let (event, slew, load) = coordinate(case);
        let (slew, load) = events::refined_node_of_uneven(slew, load);
        let position = *index
            .get(&(event, slew, load))
            .ok_or_else(|| Error::case("an uneven node is missing from the refined grid"))?;
        rows[position] = Some(row.at_same_point(case, &cases[position])?);
        selection[position] = Some(*source);
        carried += 1;
    }
    let offset = uneven_policy.sources.len();
    for (source_index, (source, path)) in sources.iter().enumerate() {
        let policy = super::uneven_rerun::parse(source.policy_bytes, inputs, refined)?;
        let rung = *policy
            .rungs()
            .iter()
            .find(|rung| rung.id == source.rung)
            .ok_or_else(|| Error::input("a refined source names a rung its policy lacks"))?;
        let terminal = SourceRun {
            label: &source.label,
            summary_sha256: &source.summary_sha256,
            profile_sha256: policy.identity().as_str(),
            summary_cap: super::evidence::calibration_summary_byte_cap(
                super::types::CalibrationGrid::UnevenRefined,
            ),
            outcomes: &["finished_with_failures", "complete"],
        };
        let profile_for = |summary: &serde_json::Value| {
            let refuse =
                || Error::approval(format!("assembly source {} is not its rung", source.label));
            let record = &summary["native_evidence"]["failed_point_rerun"];
            if record["rung"] != rung.id.to_string().as_str()
                || record["policy_sha256"] != policy.identity().as_str()
            {
                return Err(refuse());
            }
            let conditions = record["conditions"]
                .as_array()
                .ok_or_else(refuse)?
                .iter()
                .map(|value| condition(value).ok_or_else(refuse))
                .collect::<Result<Vec<_>>>()?;
            policy.rung_profile(refined, rung, conditions)
        };
        let read = read_source_rows(
            &terminal,
            path,
            inputs,
            (&cases, &index),
            &|position| selection[position].is_some(),
            &profile_for,
        )?;
        for (position, row) in read {
            selection[position] = Some(offset + source_index);
            rows[position] = Some(row);
        }
    }
    let fills = fill_unmeasured(
        stated_fills,
        (inputs, refined, format_version),
        (&cases, &index),
        &selection,
        &mut rows,
    )?;
    Ok(RefinedAssembly {
        model: finish(rows, &cases, (inputs, refined, format_version))?,
        selection,
        carried,
        fills,
    })
}

/// One terminal source run as a policy names it.
struct SourceRun<'a> {
    label: &'a str,
    summary_sha256: &'a str,
    profile_sha256: &'a str,
    summary_cap: usize,
    outcomes: &'a [&'a str],
}

/// Every validated row of one terminal source run whose canonical position
/// in `cases` is not `taken`, read through its summary's hash bindings and
/// parsed under the profile `profile_for` derives from its summary.
fn read_source_rows(
    source: &SourceRun<'_>,
    path: &Path,
    inputs: &InputManifest,
    (cases, index): (&[Case], &BTreeMap<Condition, usize>),
    taken: &dyn Fn(usize) -> bool,
    profile_for: &dyn Fn(&serde_json::Value) -> Result<ReferenceProfile>,
) -> Result<Vec<(usize, TableRow)>> {
    let refuse =
        |reason: &str| Error::approval(format!("assembly source {} {reason}", source.label));
    let bytes =
        read_regular(path, source.summary_cap).map_err(|_| refuse("summary is unreadable"))?;
    if sha(&bytes) != source.summary_sha256 {
        return Err(refuse("summary hash differs from the policy"));
    }
    let summary: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| refuse("summary is not JSON"))?;
    if summary["format"] != "powerscope-cell-current-calibration-v1"
        || summary["attempt_label"] != source.label
        || !source
            .outcomes
            .iter()
            .any(|outcome| summary["outcome"] == *outcome)
        || summary["input_manifest_sha256"] != inputs.original_bytes_sha256().as_str()
        || summary["profile_sha256"] != source.profile_sha256
    {
        return Err(refuse("summary is not the policy's terminal run"));
    }
    let profile = profile_for(&summary)?;
    let directory = path
        .parent()
        .ok_or_else(|| refuse("directory is unavailable"))?;
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for (condition, validated) in
        read_case_states(directory, &summary).map_err(|reason| refuse(reason))?
    {
        let position = *index
            .get(&condition)
            .ok_or_else(|| refuse("names a condition outside the grid"))?;
        if !seen.insert(position) {
            return Err(refuse("names a condition twice"));
        }
        if !validated || taken(position) {
            continue;
        }
        let path = format!("rows/condition-{position:05}.bin");
        let row_bytes = read_regular(
            &directory.join(&path),
            super::evidence::MAX_CASE_ARTIFACT_BYTES,
        )
        .map_err(|_| refuse("row is unreadable"))?;
        if summary["artifact_sha256"][&path] != sha(&row_bytes).as_str() {
            return Err(refuse("row differs from its summary binding"));
        }
        let row = parse_row_artifact(&row_bytes, inputs, &profile)?;
        if row.case_id() != cases[position].id() {
            return Err(refuse("row names another case"));
        }
        rows.push((position, row));
    }
    Ok(rows)
}

/// The fills the fixed rule gives every unmeasured condition of the canonical
/// inventory `conditions` (`measured` in the same order): its adjacent loads
/// at the same slew, or, on the first or last load, its adjacent slews at the
/// same load. Both neighbours must be measured.
fn derive_fills(conditions: &[Condition], measured: &[bool]) -> Result<Vec<StatedFill>> {
    let index: BTreeMap<Condition, usize> = conditions
        .iter()
        .enumerate()
        .map(|(position, condition)| (*condition, position))
        .collect();
    let on_grid = |condition: &Condition| index.contains_key(condition);
    let mut derived = Vec::new();
    for (&(event, slew, load), _) in conditions.iter().zip(measured).filter(|(_, m)| !**m) {
        let load_pair = load
            .checked_sub(1)
            .map(|lower| [(event, slew, lower), (event, slew, load + 1)])
            .filter(|pair| pair.iter().all(on_grid));
        let slew_pair = slew
            .checked_sub(1)
            .map(|lower| [(event, lower, load), (event, slew + 1, load)])
            .filter(|pair| pair.iter().all(on_grid));
        let (axis, neighbours) = match (load_pair, slew_pair) {
            (Some(pair), _) => (FillAxis::Load, pair),
            (None, Some(pair)) => (FillAxis::Slew, pair),
            (None, None) => {
                return Err(Error::case(
                    "an unvalidated condition has no fill neighbours",
                ))
            }
        };
        if !neighbours
            .iter()
            .all(|neighbour| measured[index[neighbour]])
        {
            return Err(Error::case("a fill's neighbours must both be measured"));
        }
        derived.push(StatedFill {
            condition: (event, slew, load),
            axis,
            neighbours,
        });
    }
    Ok(derived)
}

/// The published assembly (route `assemble-uneven-model`).
#[derive(Debug)]
pub struct AssemblyPublication {
    label: String,
    model_sha256: Sha256,
    model_byte_len: usize,
    fills: usize,
    summary_sha256: String,
}

impl AssemblyPublication {
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn model_sha256(&self) -> &str {
        self.model_sha256.as_str()
    }
    pub fn model_byte_len(&self) -> usize {
        self.model_byte_len
    }
    pub fn fill_count(&self) -> usize {
        self.fills
    }
    pub fn summary_sha256(&self) -> &str {
        &self.summary_sha256
    }
}

/// Assemble the uneven-grid model from the policy's source summaries, given
/// in policy order, and publish it under `scratch/cell-current-models/<label>`.
/// Everything is checked and the model built before the label is reserved.
pub fn publish_uneven_model_assembly(
    inputs: &InputManifest,
    base_inputs: &InputManifest,
    base_profile: &ReferenceProfile,
    label: &str,
    summaries: &[&Path],
) -> Result<AssemblyPublication> {
    let uneven = super::uneven_grid::parse(
        super::uneven_grid::POLICY_BYTES,
        inputs,
        base_inputs,
        base_profile,
    )?;
    let policy = parse(POLICY_BYTES, inputs, &uneven)?;
    let assembly = assemble(&policy, inputs, &uneven, summaries)?;
    publish_at(
        Path::new("scratch/cell-current-models"),
        label,
        &policy,
        inputs,
        &uneven,
        &assembly,
    )
}

/// Assemble the refined model from the uneven assembly policy's five source
/// summaries and the refined policy's four, each list in policy order, and
/// publish it under `scratch/cell-current-models/<label>`. `inputs` are the
/// refined-grid inputs. `aligned` selects the aligned policy, which writes the
/// same rows as model format 7. Everything is checked and the model built
/// before the label is reserved.
#[allow(clippy::too_many_arguments)]
pub fn publish_refined_model_assembly(
    inputs: &InputManifest,
    uneven_inputs: &InputManifest,
    base_inputs: &InputManifest,
    base_profile: &ReferenceProfile,
    label: &str,
    uneven_summaries: &[&Path],
    refined_summaries: &[&Path],
    aligned: bool,
) -> Result<AssemblyPublication> {
    let uneven = super::uneven_grid::parse(
        super::uneven_grid::POLICY_BYTES,
        uneven_inputs,
        base_inputs,
        base_profile,
    )?;
    let refined = super::uneven_grid::parse(
        super::uneven_grid::REFINED_POLICY_BYTES,
        inputs,
        base_inputs,
        base_profile,
    )?;
    let uneven_policy = parse(POLICY_BYTES, uneven_inputs, &uneven)?;
    let policy_bytes = if aligned {
        REFINED_ALIGNED_POLICY_BYTES
    } else {
        REFINED_POLICY_BYTES
    };
    let policy = parse_refined(policy_bytes, inputs, &refined)?;
    if refined_summaries.len() != policy.sources.len() {
        return Err(Error::input(
            "the refined model needs every refined source summary, in policy order",
        ));
    }
    let sources: Vec<(RefinedSource, &Path)> = policy
        .sources
        .iter()
        .cloned()
        .zip(refined_summaries.iter().copied())
        .collect();
    let assembly = assemble_refined(
        &uneven_policy,
        (uneven_inputs, &uneven),
        uneven_summaries,
        (inputs, &refined),
        &sources,
        &policy,
    )?;
    publish_refined_at(
        Path::new("scratch/cell-current-models"),
        label,
        (&uneven_policy, &policy),
        (uneven_inputs, inputs),
        &refined,
        &assembly,
    )
}

/// The event comparison revision a source's rows passed: 15 where its rung
/// selects the corner step ends, 14 for the October calibration's main pass
/// and its ladder rungs (`docs/development/uneven-grid-refined-plan.md`).
fn comparison_revision(corner_step_ends: bool) -> u8 {
    if corner_step_ends {
        15
    } else {
        14
    }
}

/// Write the model as consecutive chunks of at most one artifact each; return
/// the chunk list and each chunk's hash binding.
fn write_library(
    attempt: &super::evidence::Attempt,
    model: &Model,
) -> Result<(Vec<serde_json::Value>, BTreeMap<String, String>)> {
    let mut chunks = Vec::new();
    let mut bindings = BTreeMap::new();
    for (index, bytes) in model
        .bytes()
        .chunks(super::evidence::MAX_CASE_ARTIFACT_BYTES)
        .enumerate()
    {
        let path = format!("library/chunk-{index:04}.bin");
        attempt.write_new(Path::new(&path), bytes)?;
        bindings.insert(path.clone(), sha(bytes));
        chunks.push(serde_json::json!({"path": path, "byte_len": bytes.len()}));
    }
    Ok((chunks, bindings))
}

/// The refined model's chunks, then its one summary binding both policies,
/// all nine sources (the uneven policy's five, then the refined four; the
/// selection indexes this list), the carried count, fills and chunks.
fn publish_refined_at(
    root: &Path,
    label: &str,
    (uneven_policy, policy): (&AssemblyPolicy, &RefinedAssemblyPolicy),
    (uneven_inputs, inputs): (&InputManifest, &InputManifest),
    refined: &ReferenceProfile,
    assembly: &RefinedAssembly,
) -> Result<AssemblyPublication> {
    let attempt = super::evidence::new_attempt_creating_root(root, label)?;
    let model = &assembly.model;
    let (chunks, bindings) = write_library(&attempt, model)?;
    let mut sources = Vec::new();
    for source in &uneven_policy.sources {
        let corner_step_ends = match source.rung {
            None => false,
            Some(id) => {
                uneven_rerun::RUNGS
                    .iter()
                    .chain(&uneven_rerun::CORNER_STEP_RUNGS)
                    .find(|rung| rung.id == id)
                    .ok_or_else(|| Error::case("an uneven source names an unknown rung"))?
                    .corner_step_ends
            }
        };
        sources.push(serde_json::json!({
            "attempt_label": source.label,
            "summary_sha256": source.summary_sha256,
            "grid": "uneven",
            "rung": source.rung.map(|id| id.to_string()),
            "profile_sha256": source.profile_sha256,
            "comparison_revision": comparison_revision(corner_step_ends),
        }));
    }
    for source in &policy.sources {
        let corner_step_ends = uneven_rerun::REFINED_NODE_RUNGS
            .iter()
            .chain(&uneven_rerun::REFINED_LADDER_RUNGS)
            .find(|rung| rung.id == source.rung)
            .ok_or_else(|| Error::case("a refined source names an unknown rung"))?
            .corner_step_ends;
        sources.push(serde_json::json!({
            "attempt_label": source.label,
            "summary_sha256": source.summary_sha256,
            "grid": "refined",
            "rung": source.rung.to_string(),
            "profile_sha256": sha(source.policy_bytes),
            "comparison_revision": comparison_revision(corner_step_ends),
        }));
    }
    let summary = serde_json::json!({
        "format": "powerscope-cell-current-refined-model-assembly-v1",
        "attempt_label": label,
        "outcome": "assembled",
        "accuracy_claim": "not_evaluated",
        "assembly_policy_sha256": policy.identity(),
        "uneven_assembly_policy_sha256": uneven_policy.identity(),
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "uneven_input_manifest_sha256": uneven_inputs.original_bytes_sha256(),
        "profile_sha256": refined.profile_sha256(),
        "tool_sha256": inputs.ngspice().executable_sha256(),
        "sources": sources,
        "comparison_note": "each source's rows passed the event comparison revision it states: 14 for the October calibration's main pass and ladder rungs a to c, 15 for its corner-step rung d and for every refined source",
        "selection": assembly.selection,
        "carried_uneven_rows": assembly.carried,
        "fills": assembly.fills,
        "library": {
            "encoding": format!("ordered_concatenation_of_model_v{}_bytes", model.format_version()),
            "sha256": model.sha256(),
            "byte_len": model.bytes().len(),
            "chunks": chunks,
        },
        "artifact_sha256": bindings,
    });
    let bytes = serde_json::to_vec(&summary)
        .map_err(|_| Error::Evidence("model assembly summary serialization failed".into()))?;
    attempt.publish_model_assembly_summary(&bytes)?;
    Ok(AssemblyPublication {
        label: label.to_owned(),
        model_sha256: model.sha256().clone(),
        model_byte_len: model.bytes().len(),
        fills: assembly.fills.len(),
        summary_sha256: sha(&bytes),
    })
}

/// Write the model as consecutive chunks of at most one artifact each, then
/// the one summary binding the policy, sources, selection, fills and chunks.
fn publish_at(
    root: &Path,
    label: &str,
    policy: &AssemblyPolicy,
    inputs: &InputManifest,
    uneven: &ReferenceProfile,
    assembly: &Assembly,
) -> Result<AssemblyPublication> {
    let attempt = super::evidence::new_attempt_creating_root(root, label)?;
    let model = &assembly.model;
    let (chunks, bindings) = write_library(&attempt, model)?;
    let summary = serde_json::json!({
        "format": "powerscope-cell-current-model-assembly-v1",
        "attempt_label": label,
        "outcome": "assembled",
        "accuracy_claim": "not_evaluated",
        "assembly_policy_sha256": policy.identity(),
        "input_manifest_sha256": inputs.original_bytes_sha256(),
        "profile_sha256": uneven.profile_sha256(),
        "tool_sha256": inputs.ngspice().executable_sha256(),
        "sources": policy
            .sources()
            .iter()
            .map(|(label, summary)| serde_json::json!({"attempt_label": label, "summary_sha256": summary}))
            .collect::<Vec<_>>(),
        "selection": assembly.selection,
        "fills": assembly.fills,
        "library": {
            "encoding": format!("ordered_concatenation_of_model_v{}_bytes", model.format_version()),
            "sha256": model.sha256(),
            "byte_len": model.bytes().len(),
            "chunks": chunks,
        },
        "artifact_sha256": bindings,
    });
    let bytes = serde_json::to_vec(&summary)
        .map_err(|_| Error::Evidence("model assembly summary serialization failed".into()))?;
    attempt.publish_model_assembly_summary(&bytes)?;
    Ok(AssemblyPublication {
        label: label.to_owned(),
        model_sha256: model.sha256().clone(),
        model_byte_len: model.bytes().len(),
        fills: assembly.fills.len(),
        summary_sha256: sha(&bytes),
    })
}

#[cfg(test)]
mod tests;
