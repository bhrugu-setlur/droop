//! Calibration-only signed-current tables.
//!
//! A `Model` contains checked current signatures, endpoint values, and
//! provenance for the calibration references that produced them. Version 1 uses
//! the profile grid; version 2 also retains smooth refinement and jump knots.
//! Version 3 stores version-2 rows on the uniform-sixths 7 x 7 calibration grid
//! and predicts between rows by activity-quantile blending (see `quantile`).
//! Version 4 retains those rows and uses input-ramp phase transport only for
//! canonical inverter events, under the exact approved NAND-baseline pair.
//! Version 5 applies the version-4 blend rules to the uneven factor-2 grid,
//! whose tables are not square and differ in load length by cell.
//! Versions 1 and 2 keep their 3 x 3 tables and pointwise bilinear blending. The
//! model deliberately does not retain output voltages, native raw bytes, or
//! any held-out reference data.

use std::{collections::BTreeMap, sync::Arc};

use sha2::{Digest, Sha256 as DigestSha256};

use super::metrics::{
    absolute_current_difference, resample_finest_current, ReferenceDiagnostics, TraceIdentity,
    ValidatedReference,
};
use super::types::{
    validate_finite, validate_positive_finite, CalibrationGrid, Cell, HeldOutSet, Prediction,
    Sha256, MAX_EVENTS,
};
use super::{
    events, Case, CaseId, CaseKind, Curve, Endpoints, Error, EventId, InputManifest, Point,
    ReferenceProfile, Result, Window,
};

#[cfg(test)]
pub(crate) mod diagnostics;
mod phase_quantile;
mod quantile;

const MODEL_DOMAIN: &[u8] = b"powerscope.cell-current-model";
const MODEL_FORMAT_VERSION: u32 = 1;
const FINE_GRID_MODEL_FORMAT_VERSION: u32 = 3;
const INVERTER_PHASE_MODEL_FORMAT_VERSION: u32 = 4;
const UNEVEN_GRID_MODEL_FORMAT_VERSION: u32 = 5;
const UNEVEN_REFINED_MODEL_FORMAT_VERSION: u32 = 6;
/// The refined grid's rows with the run-consistent lobe-aligned blend
/// (`docs/development/uneven-grid-refined-miss-fix.md`). Written only by the
/// aligned refined assembly; format 6 models keep their blend.
const UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION: u32 = 7;
const MODEL_ROWS_PER_EVENT: usize = 9;
const MODEL_BYTE_CAP: usize = 128 * 1024 * 1024;
/// The 7 x 7 table has 49/9 as many rows. 704 MiB is 5.5 times the 3 x 3 cap,
/// so each row keeps at least its original byte allowance.
const FINE_GRID_MODEL_BYTE_CAP: usize = 704 * 1024 * 1024;
/// The uneven grid has 11,418 rows, 15.10 times the 3 x 3 grid's 756. 1,952 MiB
/// is 15.25 times the 3 x 3 cap, so each row keeps at least its original allowance.
const UNEVEN_GRID_MODEL_BYTE_CAP: usize = 1_952 * 1024 * 1024;
/// The refined grid has 31,872 rows, 42.16 times 756; 5,408 MiB is 42.25 times
/// the 3 x 3 cap.
const UNEVEN_REFINED_MODEL_BYTE_CAP: usize = 5_408 * 1024 * 1024;
const MODEL_TOTAL_POINT_CAP: usize = 8 * 1024 * 1024;
/// Per-row point cap; unchanged for every grid.
pub(crate) const MODEL_GRID_POINT_CAP: usize =
    MODEL_TOTAL_POINT_CAP / (MAX_EVENTS * MODEL_ROWS_PER_EVENT);

/// Serialized model byte ceiling, also prepaid by calibration storage.
pub(crate) fn model_byte_cap(grid: CalibrationGrid) -> usize {
    match grid {
        CalibrationGrid::Legacy3x3 => MODEL_BYTE_CAP,
        CalibrationGrid::UniformSixths7x7 => FINE_GRID_MODEL_BYTE_CAP,
        CalibrationGrid::UnevenFactorTwo => UNEVEN_GRID_MODEL_BYTE_CAP,
        CalibrationGrid::UnevenRefined => UNEVEN_REFINED_MODEL_BYTE_CAP,
    }
}

fn model_total_point_cap(grid: CalibrationGrid) -> usize {
    match grid {
        CalibrationGrid::Legacy3x3 => MODEL_TOTAL_POINT_CAP,
        CalibrationGrid::UniformSixths7x7
        | CalibrationGrid::UnevenFactorTwo
        | CalibrationGrid::UnevenRefined => MODEL_GRID_POINT_CAP * grid.calibration_conditions(),
    }
}

/// The uneven grids' formats: the factor-2 grid's and the refined grid's two.
fn uneven_format(format_version: u32) -> bool {
    matches!(
        format_version,
        UNEVEN_GRID_MODEL_FORMAT_VERSION
            | UNEVEN_REFINED_MODEL_FORMAT_VERSION
            | UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION
    )
}

fn grid_for_format(format_version: u32) -> CalibrationGrid {
    match format_version {
        FINE_GRID_MODEL_FORMAT_VERSION | INVERTER_PHASE_MODEL_FORMAT_VERSION => {
            CalibrationGrid::UniformSixths7x7
        }
        UNEVEN_GRID_MODEL_FORMAT_VERSION => CalibrationGrid::UnevenFactorTwo,
        UNEVEN_REFINED_MODEL_FORMAT_VERSION | UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION => {
            CalibrationGrid::UnevenRefined
        }
        _ => CalibrationGrid::Legacy3x3,
    }
}

/// The catalogue cell of one event, which fixes its table shape.
fn event_cell(event_id: EventId) -> Result<Cell> {
    events::catalogue()
        .iter()
        .find(|event| event.id() == event_id)
        .map(|event| event.cell())
        .ok_or_else(|| Error::case("model event is absent from the catalogue"))
}

/// Original format for existing libraries. Reading never upgrades their rule.
fn expected_format_version(profile: &ReferenceProfile, grid: CalibrationGrid) -> Result<u32> {
    Ok(match (grid, profile.discontinuous_current()) {
        (CalibrationGrid::Legacy3x3, false) => MODEL_FORMAT_VERSION,
        (CalibrationGrid::Legacy3x3, true) => 2,
        (CalibrationGrid::UniformSixths7x7, _) => FINE_GRID_MODEL_FORMAT_VERSION,
        (CalibrationGrid::UnevenFactorTwo, true) => UNEVEN_GRID_MODEL_FORMAT_VERSION,
        (CalibrationGrid::UnevenRefined, true) => UNEVEN_REFINED_MODEL_FORMAT_VERSION,
        (CalibrationGrid::UnevenFactorTwo | CalibrationGrid::UnevenRefined, false) => {
            return Err(Error::case(
                "the uneven-grid model requires a discontinuous-current profile",
            ))
        }
    })
}

fn inverter_phase_pair(inputs: &InputManifest, profile: &ReferenceProfile) -> bool {
    inputs.calibration_grid() == CalibrationGrid::UniformSixths7x7
        && inputs.original_bytes_sha256().as_str()
            == super::process::CALIBRATION_FINE_GRID_R2_INPUT_SHA256
        && profile.profile_sha256().as_str()
            == super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
}

fn new_model_format_version(inputs: &InputManifest, profile: &ReferenceProfile) -> Result<u32> {
    if inverter_phase_pair(inputs, profile) {
        Ok(INVERTER_PHASE_MODEL_FORMAT_VERSION)
    } else {
        expected_format_version(profile, inputs.calibration_grid())
    }
}

fn supports_format_version(
    version: u32,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<bool> {
    let expected = expected_format_version(profile, inputs.calibration_grid())?;
    Ok(version == expected
        || (version == INVERTER_PHASE_MODEL_FORMAT_VERSION && inverter_phase_pair(inputs, profile))
        || (version == UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION
            && expected == UNEVEN_REFINED_MODEL_FORMAT_VERSION))
}

/// The format a new model of these inputs and profile is written in.
pub(crate) fn model_format_version(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<u32> {
    new_model_format_version(inputs, profile)
}

/// The format a refined-grid assembly writes: 6, the original blend, or 7, the
/// run-consistent lobe-aligned blend.
pub(crate) fn refined_model_format_version(aligned: bool) -> u32 {
    if aligned {
        UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION
    } else {
        UNEVEN_REFINED_MODEL_FORMAT_VERSION
    }
}
const TIME_UNIT: &[u8] = b"s";
const SLEW_UNIT: &[u8] = b"s";
const LOAD_UNIT: &[u8] = b"f";
const CURRENT_UNIT: &[u8] = b"a";

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TableRow {
    case_id: CaseId,
    raw_sha256: Sha256,
    supply_current_a: Curve,
    endpoints: Endpoints,
}

#[cfg(test)]
impl TableRow {
    pub(crate) fn supply_current(&self) -> &Curve {
        &self.supply_current_a
    }

    /// The same row with every current value and endpoint times `factor`.
    pub(crate) fn scaled_for_test(&self, factor: f64) -> Self {
        let points = self
            .supply_current_a
            .points()
            .iter()
            .map(|p| Point::try_new(p.t_s(), p.value() * factor).unwrap())
            .collect();
        Self {
            supply_current_a: Curve::with_jumps(points).unwrap(),
            endpoints: Endpoints::try_new(
                self.endpoints.initial_a() * factor,
                self.endpoints.final_a() * factor,
            )
            .unwrap(),
            ..self.clone()
        }
    }

    pub(crate) fn endpoints(&self) -> Endpoints {
        self.endpoints
    }
}

/// Only checked references can prepare a model row. The dense finest trace is
/// released after this conversion; raw bytes remain in the attempt evidence.
#[derive(Debug)]
pub(crate) struct PreparedModelReference {
    diagnostics: ReferenceDiagnostics,
    input_sha256: Sha256,
    profile: Arc<ReferenceProfile>,
    identity_check: Result<()>,
    row: Result<TableRow>,
}

impl PreparedModelReference {
    pub(crate) fn new(
        reference: ValidatedReference,
        inputs: &InputManifest,
        profile: Arc<ReferenceProfile>,
    ) -> Self {
        let identity_check = validate_reference_identity(&reference, inputs, &profile);
        // Keep model failures deferred until the original terminal model stage,
        // so request coverage and numerical-failure precedence stay unchanged.
        let row = identity_check
            .clone()
            .and_then(|()| reference.model_row(&profile));
        Self {
            diagnostics: reference.calibration_diagnostics(),
            input_sha256: inputs.original_bytes_sha256().clone(),
            profile,
            identity_check,
            row,
        }
    }

    pub(crate) fn diagnostics(&self) -> &ReferenceDiagnostics {
        &self.diagnostics
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        self.diagnostics.event_identities[2].case_id()
    }

    /// The durable compact row of one validated condition, saved before its
    /// switching raws are deleted (uneven-grid calibration). It binds the
    /// inputs, profile and tool, and the row's own finest raw hash.
    pub(crate) fn row_artifact(&self) -> Result<Vec<u8>> {
        self.identity_check.clone()?;
        let row = self.row.as_ref().map_err(Clone::clone)?;
        encode_row(
            row,
            [
                &self.input_sha256,
                self.profile.profile_sha256(),
                self.diagnostics.event_identities[2].tool_sha256(),
            ],
            self.profile.discontinuous_current(),
        )
    }
}

fn encode_row(row: &TableRow, identities: [&Sha256; 3], discontinuous: bool) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(ROW_DOMAIN);
    write_u32(&mut bytes, ROW_FORMAT_VERSION);
    for sha256 in identities {
        write_sha256(&mut bytes, sha256)?;
    }
    write_case_id(&mut bytes, &row.case_id);
    write_sha256(&mut bytes, &row.raw_sha256)?;
    write_u32(
        &mut bytes,
        u32::try_from(row.supply_current_a.points().len())
            .map_err(|_| Error::case("model row length does not fit u32"))?,
    );
    for point in row.supply_current_a.points() {
        if discontinuous {
            write_f64(&mut bytes, point.t_s());
        }
        write_f64(&mut bytes, point.value());
    }
    write_f64(&mut bytes, row.endpoints.initial_a());
    write_f64(&mut bytes, row.endpoints.final_a());
    Ok(bytes)
}

/// Test only: a flat saved row for one canonical calibration case of these
/// inputs and profile, with the bytes `row_artifact` would write.
#[cfg(test)]
pub(crate) fn test_saved_row(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
) -> (Vec<u8>, TableRow) {
    let grid = profile.event_grid(case.id().event()).unwrap().time_grid_s();
    let points = grid
        .iter()
        .map(|t| Point::try_new(*t, 1e-9).unwrap())
        .collect::<Vec<_>>();
    let row = TableRow {
        case_id: case.id().clone(),
        raw_sha256: Sha256::try_new("e".repeat(64), "test raw").unwrap(),
        supply_current_a: if profile.discontinuous_current() {
            Curve::with_jumps(points).unwrap()
        } else {
            Curve::new(points).unwrap()
        },
        endpoints: Endpoints::try_new(1e-9, 1e-9).unwrap(),
    };
    let bytes = encode_row(
        &row,
        [
            inputs.original_bytes_sha256(),
            profile.profile_sha256(),
            inputs.ngspice().executable_sha256(),
        ],
        profile.discontinuous_current(),
    )
    .unwrap();
    (bytes, row)
}

const ROW_DOMAIN: &[u8] = b"powerscope.cell-current-model-row";
const ROW_FORMAT_VERSION: u32 = 1;

/// Strictly read one saved row for these exact inputs, profile and tool. The
/// row must name a canonical calibration case and keep its event's profile
/// grid, exactly as a model table row.
pub(crate) fn parse_row_artifact(
    bytes: &[u8],
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<TableRow> {
    profile.verify_inputs(inputs)?;
    let mut reader = Reader::new(bytes);
    reader.expect_bytes(ROW_DOMAIN, "row domain")?;
    if reader.read_u32("row format version")? != ROW_FORMAT_VERSION {
        return Err(Error::case("model row format version is unsupported"));
    }
    if reader.read_sha256("row input manifest sha256")? != *inputs.original_bytes_sha256()
        || reader.read_sha256("row profile sha256")? != *profile.profile_sha256()
        || reader.read_sha256("row tool sha256")? != *inputs.ngspice().executable_sha256()
    {
        return Err(Error::case(
            "model row identities do not match the validated input/profile/tool bindings",
        ));
    }
    // An interior-probe row names its own pilot-kind condition, never a node.
    let (case_id, row_kind) = if profile.interior_probe() {
        (reader.read_interior_probe_case_id()?, CaseKind::Pilot)
    } else {
        (reader.read_case_id()?, CaseKind::Calibration)
    };
    if case_id.kind() != row_kind
        || !events::cases(inputs, row_kind)?
            .iter()
            .any(|case| case.id() == &case_id)
    {
        return Err(Error::case(
            "model row does not name a canonical calibration case",
        ));
    }
    let raw_sha256 = reader.read_sha256("row raw reference sha256")?;
    let grid = profile.event_grid(case_id.event())?.time_grid_s();
    let point_count = reader.read_u32("row point count")? as usize;
    let discontinuous = profile.discontinuous_current();
    if if discontinuous {
        point_count < grid.len() || point_count > MODEL_GRID_POINT_CAP
    } else {
        point_count != grid.len()
    } {
        return Err(Error::case(
            "model row point count does not match its event signature grid",
        ));
    }
    let mut points = Vec::with_capacity(point_count);
    for index in 0..point_count {
        let t_s = if discontinuous {
            reader.read_f64("row current time")?
        } else {
            grid[index]
        };
        points.push(Point::try_new(t_s, reader.read_f64("row current value")?)?);
    }
    let endpoints = Endpoints::try_new(
        reader.read_f64("row initial endpoint")?,
        reader.read_f64("row final endpoint")?,
    )?;
    reader.finish()?;
    let supply_current_a = if discontinuous {
        Curve::with_jumps(points)?
    } else {
        Curve::new(points)?
    };
    ensure_model_curve(&supply_current_a, grid, "model row current", discontinuous)?;
    Ok(TableRow {
        case_id,
        raw_sha256,
        supply_current_a,
        endpoints,
    })
}

// Private construction keeps prepared rows tied to checked references. Both
// paths use the same inventory, canonical assembly and final record checks.
mod checked_reference_seal {
    pub trait Sealed {}
    impl Sealed for super::ValidatedReference {}
    impl Sealed for super::PreparedModelReference {}
}

pub(crate) trait CheckedModelReference: checked_reference_seal::Sealed {
    fn case_id(&self) -> &CaseId;
    fn validate_identity(&self, inputs: &InputManifest, profile: &ReferenceProfile) -> Result<()>;
    fn model_row(&self, profile: &ReferenceProfile) -> Result<TableRow>;
}

impl CheckedModelReference for ValidatedReference {
    fn case_id(&self) -> &CaseId {
        self.case_id()
    }

    fn validate_identity(&self, inputs: &InputManifest, profile: &ReferenceProfile) -> Result<()> {
        validate_reference_identity(self, inputs, profile)
    }

    fn model_row(&self, profile: &ReferenceProfile) -> Result<TableRow> {
        Ok(TableRow {
            case_id: self.case_id().clone(),
            raw_sha256: self.finest_trace().provenance().raw_sha256().clone(),
            supply_current_a: resample_finest_current(self, profile)?,
            endpoints: self.finest_trace().endpoints(),
        })
    }
}

impl CheckedModelReference for PreparedModelReference {
    fn case_id(&self) -> &CaseId {
        self.case_id()
    }

    fn validate_identity(&self, inputs: &InputManifest, profile: &ReferenceProfile) -> Result<()> {
        if self.input_sha256 != *inputs.original_bytes_sha256() || *self.profile != *profile {
            return Err(Error::case(
                "prepared model reference input/profile binding changed",
            ));
        }
        self.identity_check.clone()
    }

    fn model_row(&self, profile: &ReferenceProfile) -> Result<TableRow> {
        if *self.profile != *profile {
            return Err(Error::case("prepared model reference profile changed"));
        }
        self.row.clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct EventTable {
    event_id: EventId,
    time_grid_s: Vec<f64>,
    slew_axis_s: Vec<f64>,
    load_axis_f: Vec<f64>,
    rows: Vec<TableRow>,
}

#[derive(Debug, Clone, PartialEq)]
struct ModelRecord {
    format_version: u32,
    /// Rows keep one-sided jump knots. Not serialized: the profile selects it.
    discontinuous: bool,
    input_manifest_sha256: Sha256,
    source_sha256: Sha256,
    profile_sha256: Sha256,
    tool_sha256: Sha256,
    events: Vec<EventTable>,
}

/// A private, immutable calibration table. Its SHA-256 is outside the exact
/// serialized record so the record never tries to hash itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Model {
    record: ModelRecord,
    serialized: Vec<u8>,
    sha256: Sha256,
    /// Taken from the manifest the model was parsed with; it selects which
    /// held-out coordinates `predict` accepts.
    held_out_set: HeldOutSet,
}

/// A calibration-only cross-check. It predicts each stored center from the
/// four corner rows but never changes the table or any later limit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EndpointOnlyMidpointDiagnostic {
    model_sha256: Sha256,
    rows: Vec<EndpointOnlyMidpointRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EndpointOnlyMidpointRow {
    event_id: EventId,
    predicted_supply_current_a: Curve,
    predicted_endpoints: Endpoints,
    stored_supply_current_a: Curve,
    stored_endpoints: Endpoints,
    maximum_absolute_current_difference_a: f64,
    integrated_absolute_current_difference_c: f64,
    initial_endpoint_difference_a: f64,
    final_endpoint_difference_a: f64,
}

impl EndpointOnlyMidpointDiagnostic {
    pub(crate) fn model_sha256(&self) -> &Sha256 {
        &self.model_sha256
    }

    pub(crate) fn rows(&self) -> &[EndpointOnlyMidpointRow] {
        &self.rows
    }

    pub(crate) fn feature_blurring_limit(&self) -> &'static str {
        "Bilinear mixing of calibration curves can blur narrow current features; this diagnostic limits this table model only."
    }
}

impl EndpointOnlyMidpointRow {
    pub(crate) fn event_id(&self) -> EventId {
        self.event_id
    }

    pub(crate) fn predicted_supply_current_a(&self) -> &Curve {
        &self.predicted_supply_current_a
    }

    pub(crate) fn predicted_endpoints(&self) -> Endpoints {
        self.predicted_endpoints
    }

    pub(crate) fn stored_supply_current_a(&self) -> &Curve {
        &self.stored_supply_current_a
    }

    pub(crate) fn stored_endpoints(&self) -> Endpoints {
        self.stored_endpoints
    }

    pub(crate) fn maximum_absolute_current_difference_a(&self) -> f64 {
        self.maximum_absolute_current_difference_a
    }

    pub(crate) fn integrated_absolute_current_difference_c(&self) -> f64 {
        self.integrated_absolute_current_difference_c
    }

    pub(crate) fn initial_endpoint_difference_a(&self) -> f64 {
        self.initial_endpoint_difference_a
    }

    pub(crate) fn final_endpoint_difference_a(&self) -> f64 {
        self.final_endpoint_difference_a
    }
}

impl Model {
    pub(crate) fn format_version(&self) -> u32 {
        self.record.format_version
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.serialized
    }

    pub(crate) fn input_manifest_sha256(&self) -> &Sha256 {
        &self.record.input_manifest_sha256
    }

    pub(crate) fn source_sha256(&self) -> &Sha256 {
        &self.record.source_sha256
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.record.profile_sha256
    }

    pub(crate) fn tool_sha256(&self) -> &Sha256 {
        &self.record.tool_sha256
    }

    /// Strictly read the profile-selected model version whose external hash has been
    /// bound by the caller's immutable evidence index.
    pub(crate) fn parse(
        bytes: &[u8],
        expected_sha256: &Sha256,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> Result<Self> {
        let grid = inputs.calibration_grid();
        check_model_byte_length(bytes.len(), grid)?;
        let actual_sha256 = model_sha256(bytes)?;
        if &actual_sha256 != expected_sha256 {
            return Err(Error::case(
                "model bytes do not match their external SHA-256 binding",
            ));
        }

        let mut reader = Reader::new(bytes);
        reader.expect_bytes(MODEL_DOMAIN, "model domain")?;
        let format_version = reader.read_u32("model format version")?;
        if !supports_format_version(format_version, inputs, profile)? {
            return Err(Error::case("model format version is unsupported"));
        }
        for (field, expected) in [
            ("model time unit", TIME_UNIT),
            ("model slew unit", SLEW_UNIT),
            ("model load unit", LOAD_UNIT),
            ("model current unit", CURRENT_UNIT),
        ] {
            reader.expect_length_prefixed(expected, field)?;
        }
        let record = ModelRecord {
            format_version,
            discontinuous: profile.discontinuous_current(),
            input_manifest_sha256: reader.read_sha256("model input manifest sha256")?,
            source_sha256: reader.read_sha256("model source sha256")?,
            profile_sha256: reader.read_sha256("model profile sha256")?,
            tool_sha256: reader.read_sha256("model tool sha256")?,
            events: read_event_tables(&mut reader, profile, grid)?,
        };
        reader.finish()?;
        validate_record(&record, inputs, profile)?;
        Ok(Self {
            record,
            serialized: bytes.to_vec(),
            sha256: actual_sha256,
            held_out_set: inputs.held_out_set(),
        })
    }

    /// Predict a signed current curve only at the canonical physical point
    /// named by an event CaseId. Model axes always came from the validated
    /// manifest's calibration cases, never from the references themselves.
    pub(crate) fn predict(&self, case: &Case) -> Result<Prediction> {
        if !matches!(case.id().kind(), CaseKind::Calibration | CaseKind::HeldOut) {
            return Err(Error::case(
                "model prediction accepts only calibration or held-out event cases",
            ));
        }
        validate_positive_finite(case.slew_s(), "prediction slew_s")?;
        validate_positive_finite(case.load_f(), "prediction load_f")?;
        let table = self
            .record
            .events
            .iter()
            .find(|table| table.event_id == case.id().event())
            .ok_or_else(|| Error::case("prediction event is absent from the model"))?;

        // A held-out set for an uneven grid is designed with its model (plan
        // step 6); the existing sets name coordinates of the square grids.
        if !predicts_held_out_set(self.record.format_version, self.held_out_set)
            && case.id().kind() == CaseKind::HeldOut
        {
            return Err(Error::case(
                "the uneven-grid model predicts only its own held-out set",
            ));
        }
        validate_prediction_case_coordinate(case, table, self.held_out_set)?;

        let (slew_lower, slew_upper, u) =
            locate_axis(&table.slew_axis_s, case.slew_s(), "prediction slew_s")?;
        let (load_lower, load_upper, v) =
            locate_axis(&table.load_axis_f, case.load_f(), "prediction load_f")?;

        let (supply_current_a, endpoints) = if slew_lower == slew_upper && load_lower == load_upper
        {
            let row = table_row(table, slew_lower, load_lower)?;
            (row.supply_current_a.clone(), row.endpoints)
        } else {
            let rows = [
                table_row(table, slew_lower, load_lower)?,
                table_row(table, slew_upper, load_lower)?,
                table_row(table, slew_lower, load_upper)?,
                table_row(table, slew_upper, load_upper)?,
            ];
            blend_rows(
                self.record.format_version,
                table.event_id,
                &rows,
                &table.time_grid_s,
                weights(u, v)?,
                [
                    table.slew_axis_s[slew_lower],
                    table.slew_axis_s[slew_upper],
                    table.slew_axis_s[slew_lower],
                    table.slew_axis_s[slew_upper],
                ],
            )?
        };

        Prediction::try_new(
            case.id().clone(),
            self.record.input_manifest_sha256.clone(),
            self.record.profile_sha256.clone(),
            self.sha256.clone(),
            self.record.source_sha256.clone(),
            supply_current_a,
            endpoints,
        )
    }

    /// The supply-current curve for `event` at any slew and load inside the
    /// event's calibrated axes, for whole-chip estimates. It interpolates
    /// exactly as `predict` does (same rows, same blend) but does not require
    /// the point to be a calibration or held-out coordinate; points outside
    /// the axes are refused. `predict` itself is left unchanged because it is
    /// bound to the acceptance evidence.
    pub(crate) fn curve_in_range(&self, event: EventId, slew_s: f64, load_f: f64) -> Result<Curve> {
        validate_positive_finite(slew_s, "curve slew_s")?;
        validate_positive_finite(load_f, "curve load_f")?;
        let table = self
            .record
            .events
            .iter()
            .find(|table| table.event_id == event)
            .ok_or_else(|| Error::case("curve event is absent from the model"))?;
        let (slew_lower, slew_upper, u) = locate_axis(&table.slew_axis_s, slew_s, "curve slew_s")?;
        let (load_lower, load_upper, v) = locate_axis(&table.load_axis_f, load_f, "curve load_f")?;
        if slew_lower == slew_upper && load_lower == load_upper {
            return Ok(table_row(table, slew_lower, load_lower)?
                .supply_current_a
                .clone());
        }
        let rows = [
            table_row(table, slew_lower, load_lower)?,
            table_row(table, slew_upper, load_lower)?,
            table_row(table, slew_lower, load_upper)?,
            table_row(table, slew_upper, load_upper)?,
        ];
        let (curve, _) = blend_rows(
            self.record.format_version,
            table.event_id,
            &rows,
            &table.time_grid_s,
            weights(u, v)?,
            [
                table.slew_axis_s[slew_lower],
                table.slew_axis_s[slew_upper],
                table.slew_axis_s[slew_lower],
                table.slew_axis_s[slew_upper],
            ],
        )?;
        Ok(curve)
    }

    pub(crate) fn endpoint_only_midpoint_diagnostic(
        &self,
    ) -> Result<EndpointOnlyMidpointDiagnostic> {
        // The stored midpoint row is the middle index of a square grid; the
        // uneven grid's physical midpoints are at other indices.
        if uneven_format(self.record.format_version) {
            return Err(Error::case(
                "the endpoint-only midpoint diagnostic requires a square grid",
            ));
        }
        let mut rows = Vec::with_capacity(self.record.events.len());
        for table in &self.record.events {
            let last = table.slew_axis_s.len() - 1;
            let corners = [
                table_row(table, 0, 0)?,
                table_row(table, last, 0)?,
                table_row(table, 0, last)?,
                table_row(table, last, last)?,
            ];
            let (predicted_supply_current_a, predicted_endpoints) = blend_rows(
                self.record.format_version,
                table.event_id,
                &corners,
                &table.time_grid_s,
                [0.25; 4],
                [
                    table.slew_axis_s[0],
                    table.slew_axis_s[last],
                    table.slew_axis_s[0],
                    table.slew_axis_s[last],
                ],
            )?;
            let stored = table_row(table, last / 2, last / 2)?;
            let (maximum_absolute_current_difference_a, integrated_absolute_current_difference_c) =
                if self.record.format_version != MODEL_FORMAT_VERSION {
                    absolute_current_difference(
                        &predicted_supply_current_a,
                        &stored.supply_current_a,
                        Window::try_new(table.time_grid_s[0], *table.time_grid_s.last().unwrap())?,
                    )?
                } else {
                    curve_difference(
                        &predicted_supply_current_a,
                        &stored.supply_current_a,
                        &table.time_grid_s,
                    )?
                };
            let initial_endpoint_difference_a =
                (predicted_endpoints.initial_a() - stored.endpoints.initial_a()).abs();
            let final_endpoint_difference_a =
                (predicted_endpoints.final_a() - stored.endpoints.final_a()).abs();
            validate_finite(
                initial_endpoint_difference_a,
                "endpoint-only initial endpoint difference",
            )?;
            validate_finite(
                final_endpoint_difference_a,
                "endpoint-only final endpoint difference",
            )?;
            rows.push(EndpointOnlyMidpointRow {
                event_id: table.event_id,
                predicted_supply_current_a,
                predicted_endpoints,
                stored_supply_current_a: stored.supply_current_a.clone(),
                stored_endpoints: stored.endpoints,
                maximum_absolute_current_difference_a,
                integrated_absolute_current_difference_c,
                initial_endpoint_difference_a,
                final_endpoint_difference_a,
            });
        }
        Ok(EndpointOnlyMidpointDiagnostic {
            model_sha256: self.sha256.clone(),
            rows,
        })
    }
}

/// Construct the one complete calibration model from checked finest-level
/// references. Coarse-level data never enters the table.
pub(crate) fn build_model<T: CheckedModelReference>(
    calibration: &[T],
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<Model> {
    profile.verify_inputs(inputs)?;
    let grid = inputs.calibration_grid();
    let format_version = new_model_format_version(inputs, profile)?;
    let expected_cases = events::cases(inputs, CaseKind::Calibration)?;
    let expected_count = grid.calibration_conditions();
    if expected_cases.len() != expected_count {
        return Err(Error::case(
            "validated input manifest does not produce the exact model calibration inventory",
        ));
    }
    if calibration.len() != expected_count {
        return Err(Error::case(
            "model requires exactly one checked calibration reference for every canonical slot",
        ));
    }

    let expected_by_id = expected_cases
        .iter()
        .map(|case| (case.id().clone(), case))
        .collect::<BTreeMap<_, _>>();
    let mut references = BTreeMap::new();
    for reference in calibration {
        let case_id = reference.case_id();
        if case_id.kind() != CaseKind::Calibration {
            return Err(Error::case(
                "model calibration inventory contains a non-calibration reference",
            ));
        }
        if !expected_by_id.contains_key(case_id) {
            return Err(Error::case(
                "model calibration inventory contains a foreign reference slot",
            ));
        }
        reference.validate_identity(inputs, profile)?;
        if references.insert(case_id.clone(), reference).is_some() {
            return Err(Error::case(
                "model calibration inventory repeats a reference slot",
            ));
        }
    }
    if references.len() != expected_by_id.len() {
        return Err(Error::case("model calibration inventory is incomplete"));
    }
    model_from_rows(inputs, profile, format_version, |case| {
        references
            .get(case.id())
            .ok_or_else(|| {
                Error::case("model calibration inventory is missing a canonical reference slot")
            })?
            .model_row(profile)
    })
}

/// Construct the uneven-grid model from one assembled row per canonical
/// calibration case (`uneven_model`): measured rows read from saved row
/// artifacts and the fixed neighbour fills. The same table and record checks
/// as `build_model` apply. The model is written in `format_version`, which
/// must be a format these inputs and profile support (`model_format_version`,
/// or the refined grid's 7).
pub(crate) fn assemble_model(
    rows: Vec<TableRow>,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    format_version: u32,
) -> Result<Model> {
    profile.verify_inputs(inputs)?;
    if !supports_format_version(format_version, inputs, profile)? {
        return Err(Error::case(
            "assembled model format is unsupported for these inputs",
        ));
    }
    if !matches!(
        inputs.calibration_grid(),
        CalibrationGrid::UnevenFactorTwo | CalibrationGrid::UnevenRefined
    ) || !profile.uneven_calibration()
        || profile.uneven_rerun().is_some()
    {
        return Err(Error::case(
            "only the uneven-grid calibration model is assembled from saved rows",
        ));
    }
    let mut by_case = BTreeMap::new();
    for row in rows {
        if by_case.insert(row.case_id.clone(), row).is_some() {
            return Err(Error::case("assembled model repeats a calibration row"));
        }
    }
    let expected = events::cases(inputs, CaseKind::Calibration)?;
    if by_case.len() != expected.len()
        || expected.iter().any(|case| !by_case.contains_key(case.id()))
    {
        return Err(Error::case(
            "assembled model needs exactly one row for every canonical case",
        ));
    }
    model_from_rows(inputs, profile, format_version, |case| {
        by_case
            .remove(case.id())
            .ok_or_else(|| Error::case("assembled model row is missing"))
    })
}

/// Which grid axis a fill interpolates along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FillAxis {
    Slew,
    Load,
}

/// Fill one uneven-grid calibration row from its two measured neighbours on
/// one axis (`docs/development/uneven-grid-model-assembly.md`): the model
/// format's own blend at the node's physical coordinate, weighted by the axis
/// fraction, which is the model's prediction there from a table without the
/// node, stored as its cell averages on the event's time grid. The blend is
/// that of `format_version`, a format these inputs and profile support.
pub(crate) fn fill_row(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    lower: (&Case, &TableRow),
    upper: (&Case, &TableRow),
    format_version: u32,
) -> Result<FilledRow> {
    if !supports_format_version(format_version, inputs, profile)? {
        return Err(Error::case("a fill's model format is unsupported"));
    }
    let id = case.id();
    let (lower_id, upper_id) = (lower.0.id(), upper.0.id());
    if id.kind() != CaseKind::Calibration
        || lower.1.case_id != *lower_id
        || upper.1.case_id != *upper_id
        || [lower_id, upper_id]
            .iter()
            .any(|other| other.kind() != id.kind() || other.event() != id.event())
    {
        return Err(Error::case(
            "a fill needs two calibration rows of the same event",
        ));
    }
    let (axis, values) = if lower_id.slew_index() == id.slew_index()
        && upper_id.slew_index() == id.slew_index()
        && lower_id.load_index() + 1 == id.load_index()
        && id.load_index() + 1 == upper_id.load_index()
    {
        (
            FillAxis::Load,
            [lower.0.load_f(), case.load_f(), upper.0.load_f()],
        )
    } else if lower_id.load_index() == id.load_index()
        && upper_id.load_index() == id.load_index()
        && lower_id.slew_index() + 1 == id.slew_index()
        && id.slew_index() + 1 == upper_id.slew_index()
    {
        (
            FillAxis::Slew,
            [lower.0.slew_s(), case.slew_s(), upper.0.slew_s()],
        )
    } else {
        return Err(Error::case(
            "a fill's neighbours are the adjacent nodes on one axis",
        ));
    };
    let fraction = (values[1] - values[0]) / (values[2] - values[0]);
    validate_finite(fraction, "fill axis fraction")?;
    if !(fraction > 0.0 && fraction < 1.0) {
        return Err(Error::case("a fill lies strictly between its neighbours"));
    }
    let (rows, weights, slews) = match axis {
        FillAxis::Load => (
            [lower.1, lower.1, upper.1, upper.1],
            weights(0.0, fraction)?,
            [case.slew_s(); 4],
        ),
        FillAxis::Slew => (
            [lower.1, upper.1, lower.1, upper.1],
            weights(fraction, 0.0)?,
            [
                lower.0.slew_s(),
                upper.0.slew_s(),
                lower.0.slew_s(),
                upper.0.slew_s(),
            ],
        ),
    };
    let grid = profile.event_grid(id.event())?.time_grid_s();
    let (blended, endpoints) = blend_rows(format_version, id.event(), &rows, grid, weights, slews)?;
    // The blend is a staircase of thousands of small steps, more knots than a
    // row may hold. The row keeps exactly the grid times, each with the
    // blend's average over its cell (halfway to each neighbouring grid time):
    // the blend's timing and charge at the grid's own resolution.
    let mut points = Vec::with_capacity(grid.len());
    for (index, &time) in grid.iter().enumerate() {
        let start = if index == 0 {
            time
        } else {
            grid[index - 1] + (time - grid[index - 1]) / 2.0
        };
        let end = if index + 1 == grid.len() {
            time
        } else {
            time + (grid[index + 1] - time) / 2.0
        };
        let value = blended.integral(Window::try_new(start, end)?)? / (end - start);
        validate_finite(value, "filled model row current")?;
        points.push(Point::try_new(time, value)?);
    }
    let supply_current_a = if profile.discontinuous_current() {
        Curve::with_jumps(points)?
    } else {
        Curve::new(points)?
    };
    let representation = super::metrics::fill_representation_difference(
        &supply_current_a,
        &blended,
        Window::try_new(grid[0], grid[grid.len() - 1])?,
    )?;
    ensure_model_curve(
        &supply_current_a,
        grid,
        "filled model row current",
        profile.discontinuous_current(),
    )?;
    let mut identity = FILL_DOMAIN.to_vec();
    write_case_id(&mut identity, id);
    for row in [lower.1, upper.1] {
        write_sha256(&mut identity, &row.raw_sha256)?;
    }
    Ok(FilledRow {
        row: TableRow {
            case_id: id.clone(),
            raw_sha256: Sha256::try_new(
                format!("{:x}", DigestSha256::digest(&identity)),
                "fill identity",
            )?,
            supply_current_a,
            endpoints,
        },
        axis,
        upper_weight: fraction,
        representation_maximum_difference_a: representation.0,
        representation_integrated_difference_c: representation.1,
    })
}

/// A filled row with how it was made.
pub(crate) struct FilledRow {
    pub(crate) row: TableRow,
    pub(crate) axis: FillAxis,
    /// The upper neighbour's weight; the lower one has the rest.
    pub(crate) upper_weight: f64,
    /// The stored row against the blend it averages: max |dI| and integral |dI|.
    pub(crate) representation_maximum_difference_a: f64,
    pub(crate) representation_integrated_difference_c: f64,
}

const FILL_DOMAIN: &[u8] = b"powerscope.cell-current-model-fill-v1";

/// Opt-in diagnostic: blend two axis neighbours of a measured node both
/// pointwise (format 2) and by this format's quantile transport, and score
/// each against the node's measured row: (max |dI|, integral |dI|) per method.
#[cfg(test)]
pub(crate) fn leave_one_out_for_test(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    weight: f64,
    axis_is_load: bool,
    slews: [f64; 2],
    lower: &TableRow,
    node: &TableRow,
    upper: &TableRow,
) -> [(f64, f64); 2] {
    let format_version = new_model_format_version(inputs, profile).unwrap();
    let event = node.case_id.event();
    let grid = profile.event_grid(event).unwrap().time_grid_s();
    let (rows, weights, slews) = if axis_is_load {
        (
            [lower, lower, upper, upper],
            weights(0.0, weight).unwrap(),
            [slews[0]; 4],
        )
    } else {
        (
            [lower, upper, lower, upper],
            weights(weight, 0.0).unwrap(),
            [slews[0], slews[1], slews[0], slews[1]],
        )
    };
    let window = Window::try_new(grid[0], *grid.last().unwrap()).unwrap();
    let pointwise = interpolate_discontinuous_rows(&rows, grid, weights)
        .unwrap()
        .0;
    let quantile = blend_rows(format_version, event, &rows, grid, weights, slews)
        .unwrap()
        .0;
    [pointwise, quantile]
        .map(|curve| absolute_current_difference(&curve, &node.supply_current_a, window).unwrap())
}

impl TableRow {
    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    /// The finest raw file's hash, or a fill's identity.
    pub(crate) fn raw_sha256(&self) -> &Sha256 {
        &self.raw_sha256
    }

    /// The same saved row, unchanged, named by another grid's calibration
    /// case at the bit-identical event, slew and load: an uneven-grid node on
    /// the refined grid (`docs/development/uneven-grid-refined-plan.md`).
    /// Their decks are byte-identical, so the row is that node's row.
    pub(crate) fn at_same_point(self, from: &Case, to: &Case) -> Result<Self> {
        if self.case_id != *from.id()
            || to.id().kind() != CaseKind::Calibration
            || to.id().event() != from.id().event()
            || to.slew_s().to_bits() != from.slew_s().to_bits()
            || to.load_f().to_bits() != from.load_f().to_bits()
        {
            return Err(Error::case(
                "a carried row needs the same event, slew and load on both grids",
            ));
        }
        Ok(Self {
            case_id: to.id().clone(),
            ..self
        })
    }
}

fn model_from_rows(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    format_version: u32,
    mut row_for: impl FnMut(&Case) -> Result<TableRow>,
) -> Result<Model> {
    let grid = inputs.calibration_grid();
    let expected_cases = events::cases(inputs, CaseKind::Calibration)?;
    let mut tables = Vec::with_capacity(MAX_EVENTS);
    let mut total_model_points = 0_usize;
    for event in inputs.events() {
        let rows_per_event = grid.conditions_per_event(event.cell());
        let event_cases = expected_cases
            .iter()
            .filter(|case| case.id().event() == event.id())
            .collect::<Vec<_>>();
        if event_cases.len() != rows_per_event {
            return Err(Error::case(
                "model event does not have its grid's calibration cases",
            ));
        }
        let (slew_axis_s, load_axis_f) = case_axes(&event_cases, grid, event.cell());
        validate_axis(&slew_axis_s, "model slew axis", grid)?;
        validate_axis(&load_axis_f, "model load axis", grid)?;
        let time_grid = profile.event_grid(event.id())?.time_grid_s();
        validate_time_grid(time_grid, "model event signature grid")?;
        total_model_points = total_model_points
            .checked_add(
                time_grid
                    .len()
                    .checked_mul(rows_per_event)
                    .ok_or_else(|| Error::case("model event point count overflows"))?,
            )
            .ok_or_else(|| Error::case("model point count overflows"))?;
        check_model_total_points(total_model_points, grid)?;

        let mut rows = Vec::with_capacity(rows_per_event);
        for expected_case in event_cases {
            let row = row_for(expected_case)?;
            if row.case_id != *expected_case.id() {
                return Err(Error::case("model row names another calibration case"));
            }
            ensure_model_curve(
                &row.supply_current_a,
                time_grid,
                "model resampled current",
                profile.discontinuous_current(),
            )?;
            rows.push(row);
        }
        tables.push(EventTable {
            event_id: event.id(),
            time_grid_s: time_grid.to_vec(),
            slew_axis_s,
            load_axis_f,
            rows,
        });
    }

    let record = ModelRecord {
        format_version,
        discontinuous: profile.discontinuous_current(),
        input_manifest_sha256: inputs.original_bytes_sha256().clone(),
        // Task 7 has one source identity: the verified original manifest
        // bytes. A later approval record owns any executable source revision.
        source_sha256: inputs.original_bytes_sha256().clone(),
        profile_sha256: profile.profile_sha256().clone(),
        tool_sha256: inputs.ngspice().executable_sha256().clone(),
        events: tables,
    };
    validate_record(&record, inputs, profile)?;
    let bytes = serialize_record(&record)?;
    let sha256 = model_sha256(&bytes)?;
    Model::parse(&bytes, &sha256, inputs, profile)
}

fn validate_reference_identity(
    reference: &ValidatedReference,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    let expected_case = reference.case_id();
    let (initial_kind, final_kind) = if expected_case.kind() == CaseKind::Pilot {
        (CaseKind::PilotInitialControl, CaseKind::PilotFinalControl)
    } else {
        (
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        )
    };
    for (level, identity) in reference.event_identities().iter().enumerate() {
        validate_identity(
            identity,
            expected_case,
            level as u8,
            inputs,
            profile,
            "event",
        )?;
    }
    for (level, identity) in reference.initial_control_identities().iter().enumerate() {
        let expected = CaseId::try_new(
            expected_case.event(),
            initial_kind,
            expected_case.slew_index(),
            expected_case.load_index(),
        )?;
        validate_identity(
            identity,
            &expected,
            level as u8,
            inputs,
            profile,
            "initial control",
        )?;
    }
    for (level, identity) in reference.final_control_identities().iter().enumerate() {
        let expected = CaseId::try_new(
            expected_case.event(),
            final_kind,
            expected_case.slew_index(),
            expected_case.load_index(),
        )?;
        validate_identity(
            identity,
            &expected,
            level as u8,
            inputs,
            profile,
            "final control",
        )?;
    }
    let finest = reference.finest_trace();
    if finest.case_id() != expected_case
        || finest.provenance().context().level() != 2
        || finest.provenance().context().source_sha256() != inputs.original_bytes_sha256()
        || finest.provenance().context().profile_sha256() != profile.profile_sha256()
        || finest.provenance().context().tool_sha256() != inputs.ngspice().executable_sha256()
    {
        return Err(Error::case(
            "model finest reference does not retain its checked input/source/profile/tool identity",
        ));
    }
    Ok(())
}

fn validate_identity(
    identity: &TraceIdentity,
    expected_case: &CaseId,
    expected_level: u8,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    role: &str,
) -> Result<()> {
    if identity.case_id() != expected_case
        || identity.level() != expected_level
        || identity.source_sha256() != inputs.original_bytes_sha256()
        || identity.profile_sha256() != profile.profile_sha256()
        || identity.tool_sha256() != inputs.ngspice().executable_sha256()
    {
        return Err(Error::case(format!(
            "model {role} reference identity does not match the validated input/profile/tool bindings"
        )));
    }
    Ok(())
}

fn validate_record(
    record: &ModelRecord,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
) -> Result<()> {
    profile.verify_inputs(inputs)?;
    let grid = inputs.calibration_grid();
    if !supports_format_version(record.format_version, inputs, profile)?
        || record.discontinuous != profile.discontinuous_current()
    {
        return Err(Error::case(
            "model format does not match profile current representation",
        ));
    }
    if record.input_manifest_sha256 != *inputs.original_bytes_sha256()
        || record.source_sha256 != *inputs.original_bytes_sha256()
        || record.profile_sha256 != *profile.profile_sha256()
        || record.tool_sha256 != *inputs.ngspice().executable_sha256()
    {
        return Err(Error::case(
            "model identities do not match the validated input/profile/tool bindings",
        ));
    }
    if record.events.len() != MAX_EVENTS || record.events.len() != inputs.events().len() {
        return Err(Error::case(
            "model record must contain exactly 84 event tables",
        ));
    }

    let expected_cases = events::cases(inputs, CaseKind::Calibration)?;
    let mut total_points = 0_usize;
    for (event_index, (event, table)) in inputs.events().iter().zip(&record.events).enumerate() {
        if table.event_id != event.id() {
            return Err(Error::case(format!(
                "model event table order is not canonical at index {event_index}"
            )));
        }
        let time_grid = profile.event_grid(event.id())?.time_grid_s();
        if table.time_grid_s.len() != time_grid.len()
            || table
                .time_grid_s
                .iter()
                .zip(time_grid)
                .any(|(actual, expected)| actual.to_bits() != expected.to_bits())
        {
            return Err(Error::case(
                "model event signature grid does not match the validated profile grid",
            ));
        }
        validate_time_grid(&table.time_grid_s, "model event signature grid")?;
        validate_axis(&table.slew_axis_s, "model slew axis", grid)?;
        validate_axis(&table.load_axis_f, "model load axis", grid)?;
        let rows_per_event = grid.conditions_per_event(event.cell());
        let event_cases = expected_cases
            .iter()
            .filter(|case| case.id().event() == event.id())
            .collect::<Vec<_>>();
        if event_cases.len() != rows_per_event || table.rows.len() != rows_per_event {
            return Err(Error::case(
                "model event table must contain exactly its grid's calibration rows",
            ));
        }
        let (expected_slew_axis_s, expected_load_axis_f) =
            case_axes(&event_cases, grid, event.cell());
        let same_bits = |actual: &[f64], expected: &[f64]| {
            actual.len() == expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(actual, expected)| actual.to_bits() == expected.to_bits())
        };
        if !same_bits(&table.slew_axis_s, &expected_slew_axis_s)
            || !same_bits(&table.load_axis_f, &expected_load_axis_f)
        {
            return Err(Error::case(
                "model physical axes do not match the validated canonical calibration cases",
            ));
        }
        for (row_index, (expected_case, row)) in event_cases.iter().zip(&table.rows).enumerate() {
            if row.case_id != *expected_case.id() {
                return Err(Error::case(format!(
                    "model calibration row order is not canonical at event {event_index} row {row_index}"
                )));
            }
            ensure_model_curve(
                &row.supply_current_a,
                &table.time_grid_s,
                "model row current",
                record.discontinuous,
            )?;
            validate_finite(row.endpoints.initial_a(), "model initial endpoint")?;
            validate_finite(row.endpoints.final_a(), "model final endpoint")?;
            total_points = total_points
                .checked_add(row.supply_current_a.points().len())
                .ok_or_else(|| Error::case("model point count overflows"))?;
            check_model_total_points(total_points, grid)?;
        }
    }
    Ok(())
}

/// Physical axes of one event's canonical, slew-major calibration cases.
fn case_axes(event_cases: &[&Case], grid: CalibrationGrid, cell: Cell) -> (Vec<f64>, Vec<f64>) {
    let (slews, loads) = grid.shape(cell);
    (
        (0..slews)
            .map(|slew| event_cases[slew * loads].slew_s())
            .collect(),
        (0..loads).map(|load| event_cases[load].load_f()).collect(),
    )
}

/// Every axis length a grid's tables use: the refined grid's 16 slews and 23,
/// 25 or 29 loads only on that grid, and the older grids' lengths elsewhere.
fn axis_length_supported(length: usize, grid: CalibrationGrid) -> bool {
    if grid == CalibrationGrid::UnevenRefined {
        matches!(length, 16 | 23 | 25 | 29)
    } else {
        matches!(length, 3 | 7 | 11 | 12 | 13 | 15)
    }
}

fn validate_axis(axis: &[f64], field: &str, grid: CalibrationGrid) -> Result<()> {
    if !axis_length_supported(axis.len(), grid) {
        return Err(Error::case(format!("{field} has an unsupported length")));
    }
    validate_axis_values(axis, field)
}

fn validate_axis_values(axis: &[f64], field: &str) -> Result<()> {
    for value in axis {
        validate_positive_finite(*value, field)?;
    }
    if axis.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(Error::case(format!("{field} must be strictly increasing")));
    }
    Ok(())
}

fn validate_time_grid(time_grid_s: &[f64], field: &str) -> Result<()> {
    check_model_grid_point_count(time_grid_s.len())
        .map_err(|_| Error::case(format!("{field} has an invalid point count")))?;
    for time_s in time_grid_s {
        validate_finite(*time_s, field)?;
    }
    if time_grid_s.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(Error::case(format!("{field} must be strictly increasing")));
    }
    Ok(())
}

fn ensure_curve_on_grid(curve: &Curve, grid: &[f64], field: &str) -> Result<()> {
    if curve.points().len() != grid.len()
        || curve
            .points()
            .iter()
            .zip(grid)
            .any(|(point, time_s)| point.t_s().to_bits() != time_s.to_bits())
    {
        return Err(Error::case(format!(
            "{field} does not use the event-specific signature grid"
        )));
    }
    for point in curve.points() {
        validate_finite(point.value(), field)?;
    }
    Ok(())
}

fn ensure_model_curve(curve: &Curve, grid: &[f64], field: &str, discontinuous: bool) -> Result<()> {
    if !discontinuous {
        return ensure_curve_on_grid(curve, grid, field);
    }
    if curve.points().len() > MODEL_GRID_POINT_CAP
        || curve.points().first().map(|p| p.t_s()) != grid.first().copied()
        || curve.points().last().map(|p| p.t_s()) != grid.last().copied()
        || grid.iter().any(|t| {
            curve
                .points()
                .binary_search_by(|p| p.t_s().total_cmp(t))
                .is_err()
        })
    {
        return Err(Error::case(
            "discontinuous model row must retain its bounded profile grid",
        ));
    }
    Curve::with_jumps(curve.points().to_vec())?;
    Ok(())
}

/// The original bilinear observable is preserved exactly: mix all contributing
/// one-sided curves on their union of knots. Extra jumps are visible, not merged
/// or moved to obtain a favorable later acceptance comparison.
fn interpolate_discontinuous_rows(
    rows: &[&TableRow; 4],
    grid: &[f64],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    let mut times = Vec::new();
    for (row, weight) in rows.iter().zip(weights) {
        ensure_model_curve(
            &row.supply_current_a,
            grid,
            "discontinuous interpolation row",
            true,
        )?;
        if weight != 0.0 {
            times.extend(row.supply_current_a.points().iter().map(|p| p.t_s()));
        }
    }
    times.sort_by(f64::total_cmp);
    times.dedup();
    let mut points = Vec::new();
    for time in times {
        let mut left = 0.0;
        let mut right = 0.0;
        for (row, weight) in rows.iter().zip(weights) {
            left += weight * row.supply_current_a.left_limit_at(time)?;
            right += weight * row.supply_current_a.value_at(time)?;
        }
        points.push(Point::try_new(time, left)?);
        if left != right {
            points.push(Point::try_new(time, right)?);
        }
    }
    let initial = rows
        .iter()
        .zip(weights)
        .map(|(r, w)| w * r.endpoints.initial_a())
        .sum();
    let final_a = rows
        .iter()
        .zip(weights)
        .map(|(r, w)| w * r.endpoints.final_a())
        .sum();
    Ok((
        Curve::with_jumps(points)?,
        Endpoints::try_new(initial, final_a)?,
    ))
}

/// Format 4 changes only canonical inverter events. Format 3 always retains
/// whole-window quantile transport; formats 1/2 retain pointwise blending.
fn blend_rows(
    format_version: u32,
    event_id: EventId,
    rows: &[&TableRow; 4],
    grid: &[f64],
    weights: [f64; 4],
    slews: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    match format_version {
        FINE_GRID_MODEL_FORMAT_VERSION
        | INVERTER_PHASE_MODEL_FORMAT_VERSION
        | UNEVEN_GRID_MODEL_FORMAT_VERSION
        | UNEVEN_REFINED_MODEL_FORMAT_VERSION
        | UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION => {
            for row in rows {
                ensure_model_curve(
                    &row.supply_current_a,
                    grid,
                    "quantile interpolation row",
                    true,
                )?;
            }
            let curves = rows.map(|row| (&row.supply_current_a, row.endpoints));
            let aligned = format_version == UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION;
            if matches!(
                format_version,
                INVERTER_PHASE_MODEL_FORMAT_VERSION
                    | UNEVEN_GRID_MODEL_FORMAT_VERSION
                    | UNEVEN_REFINED_MODEL_FORMAT_VERSION
                    | UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION
            ) && events::catalogue()
                .iter()
                .any(|event| event.id() == event_id && event.cell() == super::Cell::Inv1)
            {
                return if aligned {
                    phase_quantile::blend_budgeted_aligned_runs(curves, weights, slews)
                } else {
                    phase_quantile::blend_budgeted(curves, weights, slews)
                };
            }
            if aligned {
                return quantile::blend_aligned_runs(curves, weights);
            }
            quantile::blend(curves, weights)
        }
        2 => interpolate_discontinuous_rows(rows, grid, weights),
        _ => interpolate_rows(rows, grid, weights),
    }
}

/// The axis cell enclosing `value`. Tables reach here only from a model that
/// checked each axis against its own grid, so any grid's length is accepted.
fn locate_axis(axis: &[f64], value: f64, field: &str) -> Result<(usize, usize, f64)> {
    if !CalibrationGrid::ALL
        .iter()
        .any(|grid| axis_length_supported(axis.len(), *grid))
    {
        return Err(Error::case(format!("{field} has an unsupported length")));
    }
    validate_axis_values(axis, field)?;
    validate_finite(value, field)?;
    if value < axis[0] || value > axis[axis.len() - 1] {
        return Err(Error::case(format!(
            "{field} is outside the model axis range"
        )));
    }
    for (index, axis_value) in axis.iter().enumerate() {
        if value.to_bits() == axis_value.to_bits() {
            return Ok((index, index, 0.0));
        }
    }
    let upper = axis
        .iter()
        .position(|axis_value| value < *axis_value)
        .ok_or_else(|| Error::case(format!("{field} has no enclosing model axis cell")))?;
    let lower = upper
        .checked_sub(1)
        .ok_or_else(|| Error::case(format!("{field} has no lower model axis cell")))?;
    let span = axis[upper] - axis[lower];
    let numerator = value - axis[lower];
    validate_positive_finite(span, "model axis cell span")?;
    validate_finite(numerator, "model axis numerator")?;
    let fraction = numerator / span;
    validate_finite(fraction, "model interpolation fraction")?;
    if !(0.0..=1.0).contains(&fraction) {
        return Err(Error::case(
            "model interpolation fraction is outside the closed unit interval",
        ));
    }
    Ok((lower, upper, fraction))
}

/// Whether a model of `format_version` predicts the held-out set `set`: each
/// uneven grid's model only its own sets, the square grids' models only theirs.
fn predicts_held_out_set(format_version: u32, set: HeldOutSet) -> bool {
    match grid_for_format(format_version) {
        CalibrationGrid::UnevenFactorTwo => set.is_uneven(),
        CalibrationGrid::UnevenRefined => set.is_refined(),
        CalibrationGrid::Legacy3x3 | CalibrationGrid::UniformSixths7x7 => {
            !set.is_uneven() && !set.is_refined()
        }
    }
}

/// Bind a public `Case` to the one physical point assigned to its immutable
/// catalogue coordinates. A calibration ID selects a stored node. A held-out
/// ID selects the checked midpoint of the adjacent legacy nodes (endpoint and
/// midpoint), which the 7 x 7 grid stores at indices 0, 3 and 6. This keeps
/// callers from using a well-formed CaseId as a free-form interpolation query.
fn validate_prediction_case_coordinate(
    case: &Case,
    table: &EventTable,
    set: HeldOutSet,
) -> Result<()> {
    let stride = (table.slew_axis_s.len() - 1) / 2;
    // The refined drawn set: the geometric centre of the event's own drawn
    // cell on each axis.
    if set.is_refined() && case.id().kind() == CaseKind::HeldOut {
        let (slew_cells, load_cells) = events::refined_held_out_cells(table.event_id)?;
        let pick = |cells: [usize; 2], index: u8| {
            cells
                .get(usize::from(index))
                .copied()
                .ok_or_else(|| Error::case("prediction case index is outside the drawn set"))
        };
        let expected = (
            events::refined_cell_centre(
                &table.slew_axis_s,
                pick(slew_cells, case.id().slew_index())?,
                "prediction held-out slew",
            )?,
            events::refined_cell_centre(
                &table.load_axis_f,
                pick(load_cells, case.id().load_index())?,
                "prediction held-out load",
            )?,
        );
        if case.slew_s().to_bits() != expected.0.to_bits()
            || case.load_f().to_bits() != expected.1.to_bits()
        {
            return Err(Error::case(
                "prediction case coordinates do not match its canonical catalogue slot",
            ));
        }
        return Ok(());
    }
    let node = |axis: &[f64], index: u8| {
        axis.get(usize::from(index))
            .copied()
            .ok_or_else(|| Error::case("prediction case index is outside the model grid"))
    };
    let held_out = |axis: &[f64], index: u8, field: &str| {
        let (lower, upper) = match (set, index) {
            (HeldOutSet::Quarter, _) => {
                let lower = usize::from(index) * stride;
                (lower, lower + stride)
            }
            // Centers of the first and last calibration cells.
            (HeldOutSet::OuterTwelfths, 0) => (0, 1),
            (HeldOutSet::OuterTwelfths, 1) => (axis.len() - 2, axis.len() - 1),
            (HeldOutSet::OuterTwelfths, _) => (axis.len(), axis.len()),
            // The uneven grid's ladder cell, then the cell holding 7/12 of
            // the range (the 3/6 to 4/6 sixth nodes), or 5/12 for the lower
            // set (the 2/6 to 3/6 nodes).
            (HeldOutSet::UnevenCellCentres | HeldOutSet::UnevenLowerCellCentres, 0) => {
                let ladder = if set == HeldOutSet::UnevenCellCentres {
                    events::UNEVEN_HELD_OUT_LADDER_CELL
                } else {
                    events::UNEVEN_LOWER_HELD_OUT_LADDER_CELL
                };
                let k = ladder[usize::from(field == "prediction held-out load")] as usize;
                (k, k + 1)
            }
            (HeldOutSet::UnevenCellCentres | HeldOutSet::UnevenLowerCellCentres, 1) => {
                let twelfths = if set == HeldOutSet::UnevenCellCentres {
                    7.0
                } else {
                    5.0
                };
                let target = axis[0] + (axis[axis.len() - 1] - axis[0]) * twelfths / 12.0;
                let lower = axis
                    .windows(2)
                    .position(|pair| pair[0] < target && target < pair[1])
                    .unwrap_or(axis.len());
                (lower, lower + 1)
            }
            // Handled above by its own drawn cells.
            (HeldOutSet::UnevenCellCentres | HeldOutSet::UnevenLowerCellCentres, _)
            | (HeldOutSet::RefinedDrawn, _) => (axis.len(), axis.len()),
        };
        match (axis.get(lower), axis.get(upper)) {
            (Some(left), Some(right)) => model_midpoint(*left, *right, field),
            _ => Err(Error::case(
                "prediction case index is outside the model grid",
            )),
        }
    };
    let (expected_slew_s, expected_load_f) = match case.id().kind() {
        CaseKind::Calibration => (
            node(&table.slew_axis_s, case.id().slew_index())?,
            node(&table.load_axis_f, case.id().load_index())?,
        ),
        CaseKind::HeldOut => (
            held_out(
                &table.slew_axis_s,
                case.id().slew_index(),
                "prediction held-out slew",
            )?,
            held_out(
                &table.load_axis_f,
                case.id().load_index(),
                "prediction held-out load",
            )?,
        ),
        CaseKind::CalibrationInitialControl
        | CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::Pilot
        | CaseKind::PilotInitialControl
        | CaseKind::PilotFinalControl => {
            return Err(Error::case(
                "model prediction accepts only calibration or held-out event cases",
            ));
        }
    };
    if case.slew_s().to_bits() != expected_slew_s.to_bits()
        || case.load_f().to_bits() != expected_load_f.to_bits()
    {
        return Err(Error::case(
            "prediction case coordinates do not match its canonical catalogue slot",
        ));
    }
    Ok(())
}

// This deliberately matches the catalogue's checked midpoint arithmetic.
fn model_midpoint(left: f64, right: f64, field: &str) -> Result<f64> {
    let sum = left + right;
    if !sum.is_finite() {
        return Err(Error::numeric(format!("{field} midpoint overflows")));
    }
    let midpoint = sum / 2.0;
    if !midpoint.is_finite() {
        return Err(Error::numeric(format!("{field} midpoint is not finite")));
    }
    if midpoint <= left || midpoint >= right {
        return Err(Error::numeric(format!(
            "{field} midpoint collapses to an endpoint"
        )));
    }
    Ok(midpoint)
}

fn weights(u: f64, v: f64) -> Result<[f64; 4]> {
    for (value, field) in [(u, "model slew fraction"), (v, "model load fraction")] {
        validate_finite(value, field)?;
        if !(0.0..=1.0).contains(&value) {
            return Err(Error::case(format!(
                "{field} is outside the closed unit interval"
            )));
        }
    }
    let weights = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
    let mut sum = 0.0;
    for weight in weights {
        validate_finite(weight, "model bilinear weight")?;
        if weight < 0.0 || weight > 1.0 {
            return Err(Error::case(
                "model bilinear weight is outside the closed unit interval",
            ));
        }
        sum += weight;
        validate_finite(sum, "model bilinear weight sum")?;
    }
    let scale = u.abs().max(v.abs()).max(1.0);
    if (sum - 1.0).abs() > 32.0 * f64::EPSILON * scale {
        return Err(Error::numeric("model bilinear weights do not sum to one"));
    }
    Ok(weights)
}

/// Rows are slew-major: each slew holds one row per load.
fn table_row(table: &EventTable, slew_index: usize, load_index: usize) -> Result<&TableRow> {
    let loads = table.load_axis_f.len();
    if slew_index >= table.slew_axis_s.len() || load_index >= loads {
        return Err(Error::case("model table coordinate is outside the grid"));
    }
    let index = slew_index
        .checked_mul(loads)
        .and_then(|base| base.checked_add(load_index))
        .ok_or_else(|| Error::case("model table row index overflows"))?;
    table
        .rows
        .get(index)
        .ok_or_else(|| Error::case("model table row is missing"))
}

fn interpolate_rows(
    rows: &[&TableRow; 4],
    grid: &[f64],
    weights: [f64; 4],
) -> Result<(Curve, Endpoints)> {
    for row in rows {
        ensure_curve_on_grid(&row.supply_current_a, grid, "model interpolation row")?;
    }
    let mut points = Vec::with_capacity(grid.len());
    for point_index in 0..grid.len() {
        let mut value = 0.0;
        for (weight, row) in weights.iter().zip(rows) {
            let contribution = *weight * row.supply_current_a.points()[point_index].value();
            validate_finite(contribution, "model interpolated current contribution")?;
            value += contribution;
            validate_finite(value, "model interpolated current")?;
        }
        points.push(Point::try_new(grid[point_index], value)?);
    }
    let mut initial_a = 0.0;
    let mut final_a = 0.0;
    for (weight, row) in weights.iter().zip(rows) {
        let initial_contribution = *weight * row.endpoints.initial_a();
        let final_contribution = *weight * row.endpoints.final_a();
        validate_finite(
            initial_contribution,
            "model interpolated initial endpoint contribution",
        )?;
        validate_finite(
            final_contribution,
            "model interpolated final endpoint contribution",
        )?;
        initial_a += initial_contribution;
        final_a += final_contribution;
        validate_finite(initial_a, "model interpolated initial endpoint")?;
        validate_finite(final_a, "model interpolated final endpoint")?;
    }
    Ok((Curve::new(points)?, Endpoints::try_new(initial_a, final_a)?))
}

fn curve_difference(left: &Curve, right: &Curve, grid: &[f64]) -> Result<(f64, f64)> {
    ensure_curve_on_grid(left, grid, "endpoint-only predicted current")?;
    ensure_curve_on_grid(right, grid, "endpoint-only stored current")?;
    let window = Window::try_new(
        grid[0],
        *grid.last().expect("validated grid has two points"),
    )?;
    absolute_current_difference(left, right, window)
}

fn serialize_record(record: &ModelRecord) -> Result<Vec<u8>> {
    validate_record_shape_only(record)?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(MODEL_DOMAIN);
    write_u32(&mut bytes, record.format_version);
    for unit in [TIME_UNIT, SLEW_UNIT, LOAD_UNIT, CURRENT_UNIT] {
        write_length_prefixed(&mut bytes, unit, "model unit")?;
    }
    for sha256 in [
        &record.input_manifest_sha256,
        &record.source_sha256,
        &record.profile_sha256,
        &record.tool_sha256,
    ] {
        write_sha256(&mut bytes, sha256)?;
    }
    write_u16(
        &mut bytes,
        u16::try_from(record.events.len())
            .map_err(|_| Error::case("model event count does not fit u16"))?,
    );
    for table in &record.events {
        write_u16(&mut bytes, table.event_id.get());
        write_u32(
            &mut bytes,
            u32::try_from(table.time_grid_s.len())
                .map_err(|_| Error::case("model grid length does not fit u32"))?,
        );
        for time_s in &table.time_grid_s {
            write_f64(&mut bytes, *time_s);
        }
        for value in table.slew_axis_s.iter().chain(&table.load_axis_f) {
            write_f64(&mut bytes, *value);
        }
        write_row_count(
            &mut bytes,
            grid_for_format(record.format_version),
            table.rows.len(),
        )?;
        for row in &table.rows {
            write_case_id(&mut bytes, &row.case_id);
            write_sha256(&mut bytes, &row.raw_sha256)?;
            write_u32(
                &mut bytes,
                u32::try_from(row.supply_current_a.points().len())
                    .map_err(|_| Error::case("model curve length does not fit u32"))?,
            );
            for point in row.supply_current_a.points() {
                if record.discontinuous {
                    write_f64(&mut bytes, point.t_s());
                }
                write_f64(&mut bytes, point.value());
            }
            write_f64(&mut bytes, row.endpoints.initial_a());
            write_f64(&mut bytes, row.endpoints.final_a());
        }
    }
    check_model_byte_length(bytes.len(), grid_for_format(record.format_version))?;
    Ok(bytes)
}

fn validate_record_shape_only(record: &ModelRecord) -> Result<()> {
    if !matches!(
        (record.format_version, record.discontinuous),
        (1, false) | (2, true) | (3, _) | (4, true) | (5, true) | (6, true) | (7, true)
    ) {
        return Err(Error::case("model format version is unsupported"));
    }
    if record.format_version == INVERTER_PHASE_MODEL_FORMAT_VERSION
        && (record.input_manifest_sha256.as_str()
            != super::process::CALIBRATION_FINE_GRID_R2_INPUT_SHA256
            || record.source_sha256 != record.input_manifest_sha256
            || record.profile_sha256.as_str()
                != super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256)
    {
        return Err(Error::case(
            "inverter phase model requires its exact approved input/profile pair",
        ));
    }
    let uneven_manifest = match record.format_version {
        UNEVEN_GRID_MODEL_FORMAT_VERSION => {
            Some(super::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256)
        }
        UNEVEN_REFINED_MODEL_FORMAT_VERSION | UNEVEN_REFINED_ALIGNED_MODEL_FORMAT_VERSION => {
            Some(super::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256)
        }
        _ => None,
    };
    if uneven_manifest.is_some_and(|manifest| {
        record.input_manifest_sha256.as_str() != manifest
            || record.source_sha256 != record.input_manifest_sha256
    }) {
        return Err(Error::case(
            "uneven-grid model requires its exact input manifest",
        ));
    }
    let grid = grid_for_format(record.format_version);
    if record.events.len() != MAX_EVENTS {
        return Err(Error::case(
            "model record must contain exactly 84 event tables",
        ));
    }
    let mut total_points = 0_usize;
    for table in &record.events {
        validate_time_grid(&table.time_grid_s, "model event signature grid")?;
        validate_axis(&table.slew_axis_s, "model slew axis", grid)?;
        validate_axis(&table.load_axis_f, "model load axis", grid)?;
        let cell = event_cell(table.event_id)?;
        let (slews, loads) = grid.shape(cell);
        if table.slew_axis_s.len() != slews
            || table.load_axis_f.len() != loads
            || table.rows.len() != grid.conditions_per_event(cell)
        {
            return Err(Error::case(
                "model event table must contain exactly its grid's calibration rows",
            ));
        }
        for row in &table.rows {
            ensure_model_curve(
                &row.supply_current_a,
                &table.time_grid_s,
                "model row current",
                record.discontinuous,
            )?;
            validate_finite(row.endpoints.initial_a(), "model initial endpoint")?;
            validate_finite(row.endpoints.final_a(), "model final endpoint")?;
            total_points = total_points
                .checked_add(row.supply_current_a.points().len())
                .ok_or_else(|| Error::case("model point count overflows"))?;
            check_model_total_points(total_points, grid)?;
        }
    }
    Ok(())
}

/// An event table's row count: one byte, except on the refined grid, whose
/// events have up to 464 rows (format 6), where it is a u16.
fn write_row_count(bytes: &mut Vec<u8>, grid: CalibrationGrid, rows: usize) -> Result<()> {
    if grid == CalibrationGrid::UnevenRefined {
        write_u16(
            bytes,
            u16::try_from(rows).map_err(|_| Error::case("model row count does not fit u16"))?,
        );
    } else {
        bytes.push(u8::try_from(rows).map_err(|_| Error::case("model row count does not fit u8"))?);
    }
    Ok(())
}

fn read_row_count(reader: &mut Reader<'_>, grid: CalibrationGrid) -> Result<usize> {
    Ok(if grid == CalibrationGrid::UnevenRefined {
        reader.read_u16("model row count")? as usize
    } else {
        reader.read_u8("model row count")? as usize
    })
}

fn read_event_tables(
    reader: &mut Reader<'_>,
    profile: &ReferenceProfile,
    grid: CalibrationGrid,
) -> Result<Vec<EventTable>> {
    let event_count = reader.read_u16("model event count")? as usize;
    if event_count != MAX_EVENTS {
        return Err(Error::case(
            "model record must encode exactly 84 event tables",
        ));
    }
    let mut tables = Vec::with_capacity(event_count);
    let mut total_points = 0_usize;
    for event_index in 0..event_count {
        let event_id = EventId::try_new(reader.read_u16("model event id")?)?;
        let cell = event_cell(event_id)?;
        let (slew_len, load_len) = grid.shape(cell);
        let rows_per_event = grid.conditions_per_event(cell);
        let expected_grid = profile.event_grid(event_id)?.time_grid_s();
        let grid_count = reader.read_u32("model event grid count")? as usize;
        if grid_count != expected_grid.len() || check_model_grid_point_count(grid_count).is_err() {
            return Err(Error::case(
                "model event grid count does not match the bounded profile signature grid",
            ));
        }
        let mut time_grid_s = Vec::with_capacity(grid_count);
        for _ in 0..grid_count {
            time_grid_s.push(reader.read_f64("model event grid time")?);
        }
        let slew_axis_s = (0..slew_len)
            .map(|_| reader.read_f64("model slew axis"))
            .collect::<Result<Vec<_>>>()?;
        let load_axis_f = (0..load_len)
            .map(|_| reader.read_f64("model load axis"))
            .collect::<Result<Vec<_>>>()?;
        let row_count = read_row_count(reader, grid)?;
        if row_count != rows_per_event {
            return Err(Error::case(
                "model event table must encode exactly its grid's rows",
            ));
        }
        let mut rows = Vec::with_capacity(row_count);
        for _ in 0..row_count {
            let case_id = reader.read_case_id()?;
            let raw_sha256 = reader.read_sha256("model raw reference sha256")?;
            let point_count = reader.read_u32("model row point count")? as usize;
            if if profile.discontinuous_current() {
                point_count < grid_count || point_count > MODEL_GRID_POINT_CAP
            } else {
                point_count != grid_count
            } {
                return Err(Error::case(
                    "model row point count does not match its event signature grid",
                ));
            }
            total_points = total_points
                .checked_add(point_count)
                .ok_or_else(|| Error::case("model point count overflows"))?;
            check_model_total_points(total_points, grid)?;
            let mut points = Vec::with_capacity(point_count);
            for index in 0..point_count {
                points.push(Point::try_new(
                    if profile.discontinuous_current() {
                        reader.read_f64("model current time")?
                    } else {
                        time_grid_s[index]
                    },
                    reader.read_f64("model current value")?,
                )?);
            }
            let endpoints = Endpoints::try_new(
                reader.read_f64("model initial endpoint")?,
                reader.read_f64("model final endpoint")?,
            )?;
            rows.push(TableRow {
                case_id,
                raw_sha256,
                supply_current_a: if profile.discontinuous_current() {
                    Curve::with_jumps(points)?
                } else {
                    Curve::new(points)?
                },
                endpoints,
            });
        }
        tables.push(EventTable {
            event_id,
            time_grid_s,
            slew_axis_s,
            load_axis_f,
            rows,
        });
        if tables[event_index].event_id.get() != event_index as u16 {
            return Err(Error::case(
                "model event table identifiers are not canonical",
            ));
        }
    }
    Ok(tables)
}

fn model_sha256(bytes: &[u8]) -> Result<Sha256> {
    Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "model serialized bytes sha256",
    )
}

fn check_model_byte_length(length: usize, grid: CalibrationGrid) -> Result<()> {
    if length > model_byte_cap(grid) {
        Err(Error::case(
            "model serialized bytes exceed the checked byte cap",
        ))
    } else {
        Ok(())
    }
}

fn check_model_grid_point_count(length: usize) -> Result<()> {
    if !(2..=MODEL_GRID_POINT_CAP).contains(&length) {
        return Err(Error::case(
            "model event grid exceeds the checked allocation cap",
        ));
    }
    Ok(())
}

fn check_model_total_points(total_points: usize, grid: CalibrationGrid) -> Result<()> {
    if total_points > model_total_point_cap(grid) {
        return Err(Error::case(
            "model point count exceeds the checked allocation cap",
        ));
    }
    Ok(())
}

fn write_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn write_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn write_f64(bytes: &mut Vec<u8>, value: f64) {
    bytes.extend_from_slice(&value.to_bits().to_be_bytes());
}

fn write_length_prefixed(bytes: &mut Vec<u8>, value: &[u8], field: &str) -> Result<()> {
    let length = u8::try_from(value.len())
        .map_err(|_| Error::case(format!("{field} length does not fit u8")))?;
    bytes.push(length);
    bytes.extend_from_slice(value);
    Ok(())
}

fn write_sha256(bytes: &mut Vec<u8>, sha256: &Sha256) -> Result<()> {
    let value = sha256.as_str().as_bytes();
    if value.len() != 64 {
        return Err(Error::case("validated SHA-256 does not have 64 bytes"));
    }
    bytes.extend_from_slice(value);
    Ok(())
}

fn write_case_id(bytes: &mut Vec<u8>, case_id: &CaseId) {
    write_u16(bytes, case_id.event().get());
    bytes.push(case_kind_tag(case_id.kind()));
    bytes.push(case_id.slew_index());
    bytes.push(case_id.load_index());
}

fn case_kind_tag(kind: CaseKind) -> u8 {
    match kind {
        CaseKind::Calibration => 0,
        CaseKind::HeldOut => 1,
        CaseKind::CalibrationInitialControl => 2,
        CaseKind::CalibrationFinalControl => 3,
        CaseKind::HeldOutInitialControl => 4,
        CaseKind::HeldOutFinalControl => 5,
        // Pilot data never enters a model; a model parse refuses these tags.
        // Only an interior-probe row reads tag 6, on its own path.
        CaseKind::Pilot => 6,
        CaseKind::PilotInitialControl => 7,
        CaseKind::PilotFinalControl => 8,
    }
}

fn case_kind_from_tag(tag: u8) -> Result<CaseKind> {
    match tag {
        0 => Ok(CaseKind::Calibration),
        1 => Ok(CaseKind::HeldOut),
        2 => Ok(CaseKind::CalibrationInitialControl),
        3 => Ok(CaseKind::CalibrationFinalControl),
        4 => Ok(CaseKind::HeldOutInitialControl),
        5 => Ok(CaseKind::HeldOutFinalControl),
        _ => Err(Error::case("model case kind tag is unsupported")),
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, length: usize, field: &str) -> Result<&'a [u8]> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or_else(|| Error::case(format!("{field} length overflows")))?;
        let value = self
            .bytes
            .get(self.offset..end)
            .ok_or_else(|| Error::case(format!("model bytes are truncated before {field}")))?;
        self.offset = end;
        Ok(value)
    }

    fn expect_bytes(&mut self, expected: &[u8], field: &str) -> Result<()> {
        if self.take(expected.len(), field)? == expected {
            Ok(())
        } else {
            Err(Error::case(format!("model {field} is not recognized")))
        }
    }

    fn expect_length_prefixed(&mut self, expected: &[u8], field: &str) -> Result<()> {
        let length = self.read_u8(field)? as usize;
        if self.take(length, field)? == expected {
            Ok(())
        } else {
            Err(Error::case(format!(
                "model {field} is not the required SI unit"
            )))
        }
    }

    fn read_u8(&mut self, field: &str) -> Result<u8> {
        Ok(self.take(1, field)?[0])
    }

    fn read_u16(&mut self, field: &str) -> Result<u16> {
        let bytes: [u8; 2] = self
            .take(2, field)?
            .try_into()
            .expect("exact fixed-width reader slice");
        Ok(u16::from_be_bytes(bytes))
    }

    fn read_u32(&mut self, field: &str) -> Result<u32> {
        let bytes: [u8; 4] = self
            .take(4, field)?
            .try_into()
            .expect("exact fixed-width reader slice");
        Ok(u32::from_be_bytes(bytes))
    }

    fn read_f64(&mut self, field: &str) -> Result<f64> {
        let bytes: [u8; 8] = self
            .take(8, field)?
            .try_into()
            .expect("exact fixed-width reader slice");
        let value = f64::from_bits(u64::from_be_bytes(bytes));
        validate_finite(value, field)?;
        Ok(value)
    }

    fn read_sha256(&mut self, field: &str) -> Result<Sha256> {
        let bytes = self.take(64, field)?;
        let value = std::str::from_utf8(bytes)
            .map_err(|_| Error::case(format!("model {field} is not ASCII")))?
            .to_owned();
        Sha256::try_new(value, field)
    }

    fn read_case_id(&mut self) -> Result<CaseId> {
        let event = EventId::try_new(self.read_u16("model case event id")?)?;
        let kind = case_kind_from_tag(self.read_u8("model case kind")?)?;
        let slew_index = self.read_u8("model case slew index")?;
        let load_index = self.read_u8("model case load index")?;
        CaseId::try_new(event, kind, slew_index, load_index)
    }

    /// An interior-probe row's condition. No model parse reads this kind.
    fn read_interior_probe_case_id(&mut self) -> Result<CaseId> {
        let event = EventId::try_new(self.read_u16("row case event id")?)?;
        if self.read_u8("row case kind")? != case_kind_tag(CaseKind::Pilot) {
            return Err(Error::case(
                "an interior-probe row must name a pilot-kind condition",
            ));
        }
        let slew_index = self.read_u8("row case slew index")?;
        let load_index = self.read_u8("row case load index")?;
        CaseId::try_new(event, CaseKind::Pilot, slew_index, load_index)
    }

    fn finish(self) -> Result<()> {
        if self.offset == self.bytes.len() {
            Ok(())
        } else {
            Err(Error::case("model bytes contain trailing data"))
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::{
        build_model, check_model_byte_length, check_model_total_points, interpolate_rows,
        locate_axis, model_sha256, new_model_format_version, phase_quantile,
        resample_finest_current, serialize_record, supports_format_version, table_row,
        validate_time_grid, weights, EndpointOnlyMidpointDiagnostic, Model, ModelRecord,
        MODEL_BYTE_CAP, MODEL_DOMAIN, MODEL_GRID_POINT_CAP, MODEL_TOTAL_POINT_CAP,
    };
    use crate::cell_current::deck::render_checked_deck;
    use crate::cell_current::inputs::test_manifest_for_model_axes;
    use crate::cell_current::metrics::{check_refinement, ValidatedReference};
    use crate::cell_current::trace::synthetic_trace_for_test;
    use crate::cell_current::types::{
        ControlNumericalBudgets, EventGrid, EventNumericalBudgets, IntegrationMethod,
        ObservedSettings, Process, RefinementLevel, SettlingLimits, Sha256, SignalFloors,
        StaticControlRecipe, StaticControlState, TraceLimits,
    };
    use crate::cell_current::{
        cases, check_controls, events, expected_output, Bit, Case, CaseId, CaseKind, Cell, Curve,
        EffectiveSettingsEvidence, Endpoints, InputManifest, InputVoltage, Point, ReferenceProfile,
        RunContext, Window,
    };

    const GRID: [f64; 9] = [-10.0, -3.8, -3.7, 0.0, 1.0, 2.0, 3.7, 3.8, 10.0];

    struct Fixture {
        inputs: InputManifest,
        profile: ReferenceProfile,
        calibration: Vec<ValidatedReference>,
    }

    pub(crate) fn discontinuous_fixture_model() -> (InputManifest, ReferenceProfile, Model) {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-discontinuous-provisional.json"), &inputs).unwrap();
        let all = cases(&inputs, CaseKind::Calibration).unwrap();
        let mut tables = Vec::new();
        for event_cases in all.chunks(9) {
            let event = event_cases[0].id().event();
            let grid = profile.event_grid(event).unwrap().time_grid_s();
            let rows = event_cases
                .iter()
                .enumerate()
                .map(|(index, case)| {
                    let jump = -5e-12 + index as f64 * 1e-15;
                    let mut points: Vec<_> = grid
                        .iter()
                        .filter(|t| **t != jump)
                        .map(|t| Point::try_new(*t, if *t < jump { 0.0 } else { 2e-6 }).unwrap())
                        .collect();
                    points.push(Point::try_new(jump, 0.0).unwrap());
                    points.push(Point::try_new(jump, 2e-6).unwrap());
                    points.sort_by(|a, b| a.t_s().total_cmp(&b.t_s()));
                    super::TableRow {
                        case_id: case.id().clone(),
                        raw_sha256: hash(91),
                        supply_current_a: Curve::with_jumps(points).unwrap(),
                        endpoints: Endpoints::try_new(0.0, 2e-6).unwrap(),
                    }
                })
                .collect();
            tables.push(super::EventTable {
                event_id: event,
                time_grid_s: grid.to_vec(),
                slew_axis_s: vec![
                    event_cases[0].slew_s(),
                    event_cases[3].slew_s(),
                    event_cases[6].slew_s(),
                ],
                load_axis_f: vec![
                    event_cases[0].load_f(),
                    event_cases[1].load_f(),
                    event_cases[2].load_f(),
                ],
                rows,
            });
        }
        let record = ModelRecord {
            format_version: 2,
            discontinuous: true,
            input_manifest_sha256: inputs.original_bytes_sha256().clone(),
            source_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256: profile.profile_sha256().clone(),
            tool_sha256: inputs.ngspice().executable_sha256().clone(),
            events: tables,
        };
        let bytes = serialize_record(&record).unwrap();
        let model =
            Model::parse(&bytes, &model_sha256(&bytes).unwrap(), &inputs, &profile).unwrap();
        (inputs, profile, model)
    }

    /// One stored row of the fine pulse family: baseline 1 nA / 2 nA plus a
    /// rectangular excess pulse starting 100 ps later per slew index, 50 ps
    /// wide, with amplitude 1 mA + 0.1 mA per load index.
    fn fine_pulse_row(
        grid: &[f64],
        case: &Case,
        slew_index: usize,
        load_index: usize,
    ) -> super::TableRow {
        let (start, end) = (
            100e-12 + 100e-12 * slew_index as f64,
            150e-12 + 100e-12 * slew_index as f64,
        );
        let amplitude = 1e-3 + 1e-4 * load_index as f64;
        let base = |t: f64| if t < 0.0 { 1e-9 } else { 2e-9 };
        let mut points: Vec<_> = grid
            .iter()
            .filter(|t| **t != start && **t != end)
            .map(|t| {
                let pulse = if start <= *t && *t < end {
                    amplitude
                } else {
                    0.0
                };
                Point::try_new(*t, base(*t) + pulse).unwrap()
            })
            .collect();
        for (t, left, right) in [(start, 0.0, amplitude), (end, amplitude, 0.0)] {
            points.push(Point::try_new(t, base(t) + left).unwrap());
            points.push(Point::try_new(t, base(t) + right).unwrap());
        }
        points.sort_by(|a, b| a.t_s().total_cmp(&b.t_s()));
        super::TableRow {
            case_id: case.id().clone(),
            raw_sha256: hash(92),
            supply_current_a: Curve::with_jumps(points).unwrap(),
            endpoints: Endpoints::try_new(1e-9, 2e-9).unwrap(),
        }
    }

    fn fine_pulse_tables(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        event_count: usize,
    ) -> Vec<super::EventTable> {
        let all = cases(inputs, CaseKind::Calibration).unwrap();
        all.chunks(49)
            .take(event_count)
            .map(|event_cases| {
                let event = event_cases[0].id().event();
                let grid = profile.event_grid(event).unwrap().time_grid_s();
                super::EventTable {
                    event_id: event,
                    time_grid_s: grid.to_vec(),
                    slew_axis_s: (0..7).map(|i| event_cases[i * 7].slew_s()).collect(),
                    load_axis_f: (0..7).map(|j| event_cases[j].load_f()).collect(),
                    rows: event_cases
                        .iter()
                        .enumerate()
                        .map(|(index, case)| fine_pulse_row(grid, case, index / 7, index % 7))
                        .collect(),
                }
            })
            .collect()
    }

    fn fine_pair() -> (InputManifest, ReferenceProfile) {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        (inputs, profile)
    }

    fn fine_record(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        events: Vec<super::EventTable>,
    ) -> ModelRecord {
        ModelRecord {
            format_version: 3,
            discontinuous: true,
            input_manifest_sha256: inputs.original_bytes_sha256().clone(),
            source_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256: profile.profile_sha256().clone(),
            tool_sha256: inputs.ngspice().executable_sha256().clone(),
            events,
        }
    }

    #[test]
    fn fine_grid_model_returns_stored_rows_and_blends_held_out_points_by_activity() {
        let (inputs, profile) = fine_pair();
        let record = fine_record(&inputs, &profile, fine_pulse_tables(&inputs, &profile, 84));
        let bytes = serialize_record(&record).unwrap();
        let model =
            Model::parse(&bytes, &model_sha256(&bytes).unwrap(), &inputs, &profile).unwrap();
        assert_eq!(model.format_version(), 3);
        let calibration = cases(&inputs, CaseKind::Calibration).unwrap();
        for (index, case) in calibration.iter().take(49).enumerate() {
            let prediction = model.predict(case).unwrap();
            assert_eq!(
                prediction.supply_current_a(),
                &record.events[0].rows[index].supply_current_a
            );
        }
        // Held-out (0, 0) lies half-way between fine indices 1 and 2 on both
        // axes: the pulse starts 250 ps with amplitude 1.15 mA.
        let held_out = cases(&inputs, CaseKind::HeldOut).unwrap();
        let prediction = model.predict(&held_out[0]).unwrap();
        let curve = prediction.supply_current_a();
        let value = |t: f64| curve.value_at(t).unwrap();
        let (slew, load) = (held_out[0].slew_s(), held_out[0].load_f());
        let slews = &record.events[0].slew_axis_s;
        let loads = &record.events[0].load_axis_f;
        let u = (slew - slews[1]) / (slews[2] - slews[1]);
        let v = (load - loads[1]) / (loads[2] - loads[1]);
        let start = 200e-12 + 100e-12 * u;
        let amplitude = 1.1e-3 + 1e-4 * v;
        assert!((value(start + 25e-12) - (2e-9 + amplitude)).abs() < 1e-9);
        assert!((value(start - 1e-12) - 2e-9).abs() < 1e-12);
        assert!((value(start + 51e-12) - 2e-9).abs() < 1e-12);
        assert_eq!(
            prediction.endpoints(),
            Endpoints::try_new(1e-9, 2e-9).unwrap()
        );
        // Out-of-grid and non-canonical coordinates remain refused.
        let moved = Case::try_new(held_out[0].id().clone(), slew * 1.01, load).unwrap();
        assert!(model.predict(&moved).is_err());
        let control = cases(&inputs, CaseKind::CalibrationInitialControl).unwrap();
        assert!(model.predict(&control[0]).is_err());
        // Neither legacy manifest nor legacy format can be substituted.
        let (legacy_inputs, legacy_profile, legacy_model) = discontinuous_fixture_model();
        assert!(Model::parse(&bytes, model.sha256(), &legacy_inputs, &legacy_profile).is_err());
        assert!(Model::parse(
            legacy_model.bytes(),
            legacy_model.sha256(),
            &inputs,
            &profile
        )
        .is_err());
        let mut wrong_version = bytes.clone();
        wrong_version[MODEL_DOMAIN.len() + 3] = 2;
        assert!(Model::parse(
            &wrong_version,
            &model_sha256(&wrong_version).unwrap(),
            &inputs,
            &profile
        )
        .is_err());
    }

    fn phase_pair() -> (InputManifest, ReferenceProfile) {
        let (inputs, _) = fine_pair();
        let profile = crate::cell_current::parse_profile(
            include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
            &inputs,
        ).unwrap();
        (inputs, profile)
    }

    #[test]
    fn inverter_phase_format_is_exact_pair_and_keeps_original_libraries() {
        let (inputs, profile) = phase_pair();
        let (_, earlier_profile) = fine_pair();
        assert_eq!(new_model_format_version(&inputs, &profile).unwrap(), 4);
        assert_eq!(
            new_model_format_version(&inputs, &earlier_profile).unwrap(),
            3
        );
        assert!(supports_format_version(3, &inputs, &profile).unwrap());
        assert!(!supports_format_version(4, &inputs, &earlier_profile).unwrap());
        let mut record = fine_record(&inputs, &profile, fine_pulse_tables(&inputs, &profile, 84));
        let original = serialize_record(&record).unwrap();
        let original_hash = model_sha256(&original).unwrap();
        let parsed = Model::parse(&original, &original_hash, &inputs, &profile).unwrap();
        assert_eq!(parsed.format_version(), 3);
        assert_eq!(serialize_record(&parsed.record).unwrap(), original);
        record.format_version = 4;
        let bytes = serialize_record(&record).unwrap();
        let current =
            Model::parse(&bytes, &model_sha256(&bytes).unwrap(), &inputs, &profile).unwrap();
        assert_eq!(current.format_version(), 4);
        assert_ne!(current.sha256(), &original_hash);
        let mut restored = bytes.clone();
        restored[MODEL_DOMAIN.len()..MODEL_DOMAIN.len() + 4].copy_from_slice(&3u32.to_be_bytes());
        assert_eq!(
            restored, original,
            "only the explicit format tag changes stored rows"
        );
        assert!(Model::parse(&bytes, current.sha256(), &inputs, &earlier_profile).is_err());
        for field in 0..4 {
            let mut invalid = record.clone();
            match field {
                0 => invalid.profile_sha256 = earlier_profile.profile_sha256().clone(),
                1 => invalid.input_manifest_sha256 = hash(55),
                2 => invalid.source_sha256 = hash(56),
                _ => invalid.discontinuous = false,
            }
            assert!(serialize_record(&invalid).is_err());
        }
    }

    #[test]
    fn uneven_held_out_cases_bind_to_the_centres_of_their_model_cells() {
        use super::HeldOutSet::{
            OuterTwelfths, Quarter, UnevenCellCentres, UnevenLowerCellCentres,
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
        for (set, other) in [
            (UnevenCellCentres, UnevenLowerCellCentres),
            (UnevenLowerCellCentres, UnevenCellCentres),
        ] {
            let inputs = crate::cell_current::parse_inputs(
                &std::fs::read(root.join("input-manifest-r2-calibration-uneven-grid.json"))
                    .unwrap(),
            )
            .unwrap()
            .with_held_out_set(set)
            .unwrap();
            let grid = inputs.calibration_grid();
            let calibration = events::cases(&inputs, CaseKind::Calibration).unwrap();
            let held_out = events::cases(&inputs, CaseKind::HeldOut).unwrap();
            for event in inputs.events() {
                let event_cases: Vec<_> = calibration
                    .iter()
                    .filter(|case| case.id().event() == event.id())
                    .collect();
                let (slew_axis_s, load_axis_f) = super::case_axes(&event_cases, grid, event.cell());
                let table = super::EventTable {
                    event_id: event.id(),
                    time_grid_s: Vec::new(),
                    slew_axis_s,
                    load_axis_f,
                    rows: Vec::new(),
                };
                for case in held_out
                    .iter()
                    .filter(|case| case.id().event() == event.id())
                {
                    super::validate_prediction_case_coordinate(case, &table, set).unwrap();
                    // Another set's slots name other cells of this grid.
                    for set in [Quarter, OuterTwelfths, other] {
                        assert!(
                            super::validate_prediction_case_coordinate(case, &table, set).is_err()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn predictions_accept_only_the_parsed_held_out_set() {
        use crate::cell_current::HeldOutSet;
        let (inputs, profile) = phase_pair();
        let mut record = fine_record(&inputs, &profile, fine_pulse_tables(&inputs, &profile, 84));
        record.format_version = 4;
        let bytes = serialize_record(&record).unwrap();
        let sha = model_sha256(&bytes).unwrap();
        let fresh_inputs = inputs
            .clone()
            .with_held_out_set(super::HeldOutSet::OuterTwelfths)
            .unwrap();
        let quarter = Model::parse(&bytes, &sha, &inputs, &profile).unwrap();
        let fresh = Model::parse(&bytes, &sha, &fresh_inputs, &profile).unwrap();
        let quarter_cases = cases(&inputs, CaseKind::HeldOut).unwrap();
        let fresh_cases = cases(&fresh_inputs, CaseKind::HeldOut).unwrap();
        for (q, f) in quarter_cases.iter().zip(&fresh_cases) {
            assert!(quarter.predict(q).is_ok());
            assert!(fresh.predict(f).is_ok());
            assert!(quarter.predict(f).is_err());
            assert!(fresh.predict(q).is_err());
        }
        // Calibration nodes are unaffected by the held-out selection.
        for case in cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .iter()
            .step_by(97)
        {
            assert_eq!(
                quarter.predict(case).unwrap().supply_current_a(),
                fresh.predict(case).unwrap().supply_current_a()
            );
        }
    }

    #[test]
    fn inverter_phase_format_routes_only_inverters_and_preserves_every_node() {
        let (inputs, profile) = phase_pair();
        let record = fine_record(&inputs, &profile, fine_pulse_tables(&inputs, &profile, 84));
        let original_bytes = serialize_record(&record).unwrap();
        let original = Model::parse(
            &original_bytes,
            &model_sha256(&original_bytes).unwrap(),
            &inputs,
            &profile,
        )
        .unwrap();
        let mut phase_record = record.clone();
        phase_record.format_version = 4;
        let bytes = serialize_record(&phase_record).unwrap();
        let phase =
            Model::parse(&bytes, &model_sha256(&bytes).unwrap(), &inputs, &profile).unwrap();
        for case in cases(&inputs, CaseKind::Calibration).unwrap() {
            let before = original.predict(&case).unwrap();
            let after = phase.predict(&case).unwrap();
            assert_eq!(after.supply_current_a(), before.supply_current_a());
            assert_eq!(after.endpoints(), before.endpoints());
        }
        let catalogue = events::catalogue();
        let mut changed_inverter = false;
        for case in cases(&inputs, CaseKind::HeldOut).unwrap() {
            let before = original.predict(&case).unwrap();
            let after = phase.predict(&case).unwrap();
            let event = catalogue
                .iter()
                .find(|event| event.id() == case.id().event())
                .unwrap();
            if event.cell() != crate::cell_current::Cell::Inv1 {
                assert_eq!(after.supply_current_a(), before.supply_current_a());
                assert_eq!(after.endpoints(), before.endpoints());
                continue;
            }
            let table = &record.events[usize::from(event.id().get())];
            let (lo, hi, u) = locate_axis(&table.slew_axis_s, case.slew_s(), "slew").unwrap();
            let (left, right, v) = locate_axis(&table.load_axis_f, case.load_f(), "load").unwrap();
            let rows = [
                table_row(table, lo, left).unwrap(),
                table_row(table, hi, left).unwrap(),
                table_row(table, lo, right).unwrap(),
                table_row(table, hi, right).unwrap(),
            ];
            let expected = phase_quantile::blend_budgeted(
                rows.map(|row| (&row.supply_current_a, row.endpoints)),
                weights(u, v).unwrap(),
                [
                    table.slew_axis_s[lo],
                    table.slew_axis_s[hi],
                    table.slew_axis_s[lo],
                    table.slew_axis_s[hi],
                ],
            )
            .unwrap();
            assert_eq!(after.supply_current_a(), &expected.0);
            assert_eq!(after.endpoints(), expected.1);
            changed_inverter |= after.supply_current_a() != before.supply_current_a();
        }
        assert!(changed_inverter);
        let before = original.endpoint_only_midpoint_diagnostic().unwrap();
        let after = phase.endpoint_only_midpoint_diagnostic().unwrap();
        for (a, b) in before.rows.iter().zip(&after.rows).skip(2) {
            assert_eq!(a, b);
        }
    }

    #[test]
    fn diagnostics_exclude_targets_and_separate_the_two_blends() {
        use super::diagnostics::{run, summarize, CheckSet};
        let (inputs, profile) = fine_pair();
        // Two events keep this synthetic diagnostic small; it is not parsed.
        let record = fine_record(&inputs, &profile, fine_pulse_tables(&inputs, &profile, 2));
        let model = Model {
            record,
            serialized: Vec::new(),
            sha256: hash(93),
            held_out_set: crate::cell_current::HeldOutSet::Quarter,
        };
        let name = |_| "synthetic".to_owned();
        let closer = run(&model, CheckSet::Closer420, &name).unwrap();
        let subgrid = run(&model, CheckSet::Subgrid2772, &name).unwrap();
        assert_eq!(closer.len(), 2 * 5 * 2);
        assert_eq!(subgrid.len(), 2 * 33 * 2);
        for row in closer.iter().chain(&subgrid) {
            let [di, dj] = [&row["anchor_offset"][0], &row["anchor_offset"][1]]
                .map(|value| value.as_u64().unwrap());
            assert!(di + dj > 0, "a target never predicts itself");
            if row["method"] == "quantile" {
                assert_eq!(row["all"], true, "{row}");
            }
        }
        // Pointwise blending of pulses 100 ps apart splits the pulse in two.
        assert!(subgrid
            .iter()
            .any(|row| row["method"] == "pointwise" && row["pass"]["peak"] == false));
        let summary = summarize(&subgrid);
        assert!(summary["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| { entry["method"] == "quantile" && entry["passed"]["all"] == "66/66" }));
        assert!(run(&model, CheckSet::Outer420, &name).is_err());
    }

    #[test]
    fn diagnostics_do_not_pass_active_baseline_dominated_timing() {
        use super::diagnostics::{run, CheckSet};
        let (inputs, profile) = fine_pair();
        let mut tables = fine_pulse_tables(&inputs, &profile, 1);
        let grid = tables[0].time_grid_s.clone();
        for row in &mut tables[0].rows {
            row.endpoints = Endpoints::try_new(0.0, 10e-9).unwrap();
            row.supply_current_a = Curve::new(
                grid.iter()
                    .map(|t| Point::try_new(*t, 5e-9).unwrap())
                    .collect(),
            )
            .unwrap();
        }
        let model = Model {
            record: fine_record(&inputs, &profile, tables),
            serialized: Vec::new(),
            sha256: hash(93),
            held_out_set: crate::cell_current::HeldOutSet::Quarter,
        };
        let rows = run(&model, CheckSet::Closer420, &|_| "synthetic".into()).unwrap();
        for row in rows.iter().filter(|row| row["method"] == "pointwise") {
            assert_eq!(row["timing_state"], "active_baseline_dominated");
            assert!(row["pass"]["timing"].is_null());
            assert!(row["pass"]
                .as_object()
                .unwrap()
                .values()
                .all(|v| v.as_bool() != Some(false)));
            assert_eq!(row["all"], false);
            assert_eq!(row["outcome"], "invalid");
        }
    }

    #[test]
    fn discontinuous_model_roundtrip_prediction_and_legacy_format_rejection() {
        let (inputs, profile, model) = discontinuous_fixture_model();
        let all = cases(&inputs, CaseKind::Calibration).unwrap();
        let record = model.record.clone();
        let bytes = model.bytes().to_vec();
        assert_eq!(model.format_version(), 2);
        let node = model.predict(&all[0]).unwrap();
        assert_eq!(
            node.supply_current_a(),
            &record.events[0].rows[0].supply_current_a
        );
        // This is a synthetic coordinate prediction; no held-out reference is generated.
        let query = cases(&inputs, CaseKind::HeldOut).unwrap().remove(0);
        let prediction = model.predict(&query).unwrap();
        assert_eq!(prediction.supply_current_a().jump_times().len(), 4);
        let area = prediction
            .supply_current_a()
            .integral(Window::try_new(-8e-9, 8e-9).unwrap())
            .unwrap();
        let expected: f64 = [0, 1, 3, 4]
            .iter()
            .map(|index| {
                record.events[0].rows[*index]
                    .supply_current_a
                    .integral(Window::try_new(-8e-9, 8e-9).unwrap())
                    .unwrap()
                    / 4.0
            })
            .sum();
        assert!((area - expected).abs() < 1e-27);
        let mut wrong_version = bytes.clone();
        wrong_version[MODEL_DOMAIN.len()..MODEL_DOMAIN.len() + 4]
            .copy_from_slice(&1u32.to_be_bytes());
        assert!(Model::parse(
            &wrong_version,
            &model_sha256(&wrong_version).unwrap(),
            &inputs,
            &profile
        )
        .is_err());
        let mut malformed = record.clone();
        malformed.events[0].rows[0].supply_current_a = Curve::new(vec![
            Point::try_new(-8e-9, 0.0).unwrap(),
            Point::try_new(8e-9, 0.0).unwrap(),
        ])
        .unwrap();
        assert!(serialize_record(&malformed).is_err());
        let mut extra_limit = record.events[0].rows[0].supply_current_a.points().to_vec();
        let at = extra_limit
            .windows(2)
            .position(|p| p[0].t_s() == p[1].t_s())
            .unwrap();
        extra_limit.insert(at, extra_limit[at]);
        assert!(Curve::with_jumps(extra_limit).is_err());
    }

    #[test]
    fn interpolates_the_complete_affine_surface_without_changing_grid_nodes() {
        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile)
            .expect("complete checked calibration library builds a model");
        let event = fixture.inputs.events()[0].id();

        for (slew_index, load_index, expected, initial_a, final_a) in [
            (0, 0, [-1.5, -0.5, -1.5], 2.5, 6.5),
            (1, 0, [0.5, 1.5, 0.5], 3.5, 8.5),
            (0, 1, [-4.5, -3.5, -4.5], 0.5, 5.5),
            (1, 1, [-2.5, -1.5, -2.5], 1.5, 7.5),
        ] {
            let prediction = model
                .predict(&held_out_case(
                    &fixture.inputs,
                    event,
                    slew_index,
                    load_index,
                ))
                .expect("in-range held-out centre predicts");
            assert_core_values(&prediction.supply_current_a().clone(), expected);
            assert_eq!(prediction.endpoints().initial_a(), initial_a);
            assert_eq!(prediction.endpoints().final_a(), final_a);
            assert_eq!(prediction.model_sha256(), model.sha256());
            assert_eq!(
                prediction.input_manifest_sha256(),
                model.input_manifest_sha256()
            );
            assert_eq!(prediction.profile_sha256(), model.profile_sha256());
            assert_eq!(prediction.source_sha256(), model.source_sha256());
        }

        for slew_index in 0..3 {
            for load_index in 0..3 {
                let case = calibration_case(&fixture.inputs, event, slew_index, load_index);
                let prediction = model.predict(&case).expect("grid node predicts exactly");
                let expected = affine_curve_values(case.slew_s(), case.load_f(), 0.0);
                assert_eq!(
                    prediction
                        .supply_current_a()
                        .points()
                        .iter()
                        .map(Point::value)
                        .collect::<Vec<_>>(),
                    expected,
                    "grid nodes return their stored curve without interpolation perturbation"
                );
                let expected_endpoints = affine_endpoints(case.slew_s(), case.load_f(), 0.0);
                assert_eq!(prediction.endpoints(), expected_endpoints);
            }
        }

        // Canonical CaseIds do not describe mixed node/centre edge points,
        // so cover the closed-edge bilinear calculation directly without
        // weakening Model::predict into a free-form physical query.
        let table = &model.record.events[0];
        let slew_edge_rows = [
            table_row(table, 0, 1).unwrap(),
            table_row(table, 0, 1).unwrap(),
            table_row(table, 0, 2).unwrap(),
            table_row(table, 0, 2).unwrap(),
        ];
        let (slew_edge_current, slew_edge_endpoints) = interpolate_rows(
            &slew_edge_rows,
            &table.time_grid_s,
            weights(0.0, 0.5).unwrap(),
        )
        .unwrap();
        assert_core_values(&slew_edge_current, [-5.5, -4.5, -5.5]);
        assert_eq!(slew_edge_endpoints, Endpoints::try_new(0.0, 4.5).unwrap());

        let load_edge_rows = [
            table_row(table, 1, 0).unwrap(),
            table_row(table, 2, 0).unwrap(),
            table_row(table, 1, 0).unwrap(),
            table_row(table, 2, 0).unwrap(),
        ];
        let (load_edge_current, load_edge_endpoints) = interpolate_rows(
            &load_edge_rows,
            &table.time_grid_s,
            weights(0.5, 0.0).unwrap(),
        )
        .unwrap();
        assert_core_values(&load_edge_current, [2.0, 3.0, 2.0]);
        assert_eq!(load_edge_endpoints, Endpoints::try_new(4.5, 9.0).unwrap());

        let negative = model
            .predict(&calibration_case(&fixture.inputs, event, 0, 2))
            .expect("signed negative grid row predicts");
        assert_core_values(negative.supply_current_a(), [-7.0, -6.0, -7.0]);
        assert_eq!(negative.endpoints(), Endpoints::try_new(-1.0, 4.0).unwrap());

        let below = f64::from_bits(1.0_f64.to_bits() - 1);
        let above = f64::from_bits(3.0_f64.to_bits() + 1);
        assert!(locate_axis(&table.slew_axis_s, below, "test slew").is_err());
        assert!(locate_axis(&table.slew_axis_s, above, "test slew").is_err());
        let control = matching_case(
            &fixture.inputs,
            &calibration_case(&fixture.inputs, event, 1, 1),
            CaseKind::CalibrationInitialControl,
        );
        assert!(model.predict(&control).is_err());
    }

    #[test]
    fn keeps_storage_q_events_separate() {
        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let (low, high) = matching_storage_q_events(&fixture.inputs);

        let low_prediction = model
            .predict(&held_out_case(&fixture.inputs, low, 0, 0))
            .unwrap();
        let high_prediction = model
            .predict(&held_out_case(&fixture.inputs, high, 0, 0))
            .unwrap();
        assert_eq!(
            high_prediction
                .supply_current_a()
                .points()
                .iter()
                .zip(low_prediction.supply_current_a().points())
                .map(|(high, low)| high.value() - low.value())
                .collect::<Vec<_>>(),
            vec![17.0; GRID.len()]
        );
        assert_eq!(
            high_prediction.endpoints().initial_a() - low_prediction.endpoints().initial_a(),
            17.0
        );
        assert_eq!(
            high_prediction.endpoints().final_a() - low_prediction.endpoints().final_a(),
            17.0
        );

        let mut replaced = fixture.calibration.clone();
        let high_index = replaced
            .iter()
            .position(|reference| reference.case_id().event() == high)
            .unwrap();
        let low_reference = replaced
            .iter()
            .find(|reference| reference.case_id().event() == low)
            .unwrap()
            .clone();
        replaced[high_index] = low_reference;
        assert!(build_model(&replaced, &fixture.inputs, &fixture.profile).is_err());
    }

    #[test]
    fn prediction_binds_case_indices_to_canonical_physical_coordinates() {
        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let event = fixture.inputs.events()[0].id();

        let held_out = held_out_case(&fixture.inputs, event, 0, 0);
        assert!(model.predict(&held_out).is_ok());

        let swapped_held_out = Case::try_new(
            CaseId::try_new(event, CaseKind::HeldOut, 1, 0).unwrap(),
            held_out.slew_s(),
            held_out.load_f(),
        )
        .unwrap();
        assert!(model.predict(&swapped_held_out).is_err());

        let calibration = calibration_case(&fixture.inputs, event, 0, 2);
        let swapped_calibration = Case::try_new(
            CaseId::try_new(event, CaseKind::Calibration, 2, 0).unwrap(),
            calibration.slew_s(),
            calibration.load_f(),
        )
        .unwrap();
        assert!(model.predict(&swapped_calibration).is_err());

        let arbitrary_in_range = Case::try_new(
            CaseId::try_new(event, CaseKind::HeldOut, 0, 0).unwrap(),
            1.75,
            1.5,
        )
        .unwrap();
        assert!(model.predict(&arbitrary_in_range).is_err());
    }

    #[test]
    fn prepared_row_releases_dense_curves_and_keeps_only_the_model_grid() {
        use super::CheckedModelReference;
        let fixture = affine_fixture();
        let case = cases(&fixture.inputs, CaseKind::Calibration)
            .unwrap()
            .remove(0);
        let finest = fixture.calibration[0].finest_trace();
        let mut dense = Vec::new();
        for segment in finest.supply_current_a().points().windows(2) {
            for step in 0..256 {
                let t =
                    segment[0].t_s() + (segment[1].t_s() - segment[0].t_s()) * step as f64 / 256.0;
                dense.push(
                    Point::try_new(t, finest.supply_current_a().value_at(t).unwrap()).unwrap(),
                );
            }
        }
        dense.push(*finest.supply_current_a().points().last().unwrap());
        let dense = Curve::new(dense).unwrap();
        let dense_count = dense.points().len();
        let levels = std::array::from_fn(|level| {
            trace_for_case(
                &fixture.inputs,
                &fixture.profile,
                &case,
                level as u8,
                dense.clone(),
                finest.endpoints(),
                20_000 + level,
            )
        });
        let controls = std::array::from_fn(|level| {
            let initial =
                matching_case(&fixture.inputs, &case, CaseKind::CalibrationInitialControl);
            let final_case =
                matching_case(&fixture.inputs, &case, CaseKind::CalibrationFinalControl);
            let a = calibration_fixture_trace(
                &fixture.inputs,
                &fixture.profile,
                &initial,
                level as u8,
                21_000 + level,
                0.0,
            );
            let b = calibration_fixture_trace(
                &fixture.inputs,
                &fixture.profile,
                &final_case,
                level as u8,
                22_000 + level,
                0.0,
            );
            check_controls(&levels[level], &a, &b, &fixture.profile).unwrap()
        });
        let reference = check_refinement(&levels, &controls, &fixture.profile).unwrap();
        let expected = reference.model_row(&fixture.profile).unwrap();
        let prepared = super::PreparedModelReference::new(
            reference,
            &fixture.inputs,
            std::sync::Arc::new(fixture.profile.clone()),
        );
        drop(levels);
        drop(dense);
        let actual = prepared.model_row(&fixture.profile).unwrap();
        assert_eq!(actual, expected);
        assert!(dense_count > 100 * actual.supply_current_a.points().len());
        assert_eq!(actual.supply_current_a.points().len(), GRID.len());
    }

    #[test]
    fn prepared_references_preserve_exact_model_bytes_and_proof_details() {
        let fixture = affine_fixture();
        let original =
            build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let profile = std::sync::Arc::new(fixture.profile.clone());
        let mut prepared = fixture
            .calibration
            .iter()
            .cloned()
            .map(|reference| {
                super::PreparedModelReference::new(reference, &fixture.inputs, profile.clone())
            })
            .collect::<Vec<_>>();
        for (original, prepared) in fixture.calibration.iter().zip(&prepared) {
            assert_eq!(prepared.diagnostics(), &original.calibration_diagnostics());
            assert_eq!(prepared.case_id(), original.case_id());
            assert!(std::sync::Arc::ptr_eq(&profile, &prepared.profile));
        }
        prepared.reverse();
        let compact = build_model(&prepared, &fixture.inputs, &fixture.profile).unwrap();
        assert_eq!(compact.bytes(), original.bytes());
        assert_eq!(compact.sha256(), original.sha256());
        prepared.pop();
        assert!(build_model(&prepared, &fixture.inputs, &fixture.profile).is_err());
    }

    #[test]
    fn prepared_references_keep_model_failures_and_reject_changed_profile() {
        let fixture = affine_fixture();
        let profile = std::sync::Arc::new(fixture.profile.clone());
        let prepared = fixture
            .calibration
            .iter()
            .cloned()
            .map(|reference| {
                super::PreparedModelReference::new(reference, &fixture.inputs, profile.clone())
            })
            .collect::<Vec<_>>();
        let changed = affine_profile(
            &fixture.inputs,
            fixture.profile.profile_sha256().clone(),
            vec![-10.0, -3.8, -3.7, 0.0, 2.0, 3.7, 3.8, 10.0],
            0.5,
        );
        assert!(build_model(&prepared, &fixture.inputs, &changed).is_err());
        let rejected = fixture
            .calibration
            .iter()
            .cloned()
            .map(|reference| {
                super::PreparedModelReference::new(
                    reference,
                    &fixture.inputs,
                    std::sync::Arc::new(changed.clone()),
                )
            })
            .collect::<Vec<_>>();
        assert!(rejected[0].row.is_err());
        assert_eq!(
            build_model(&rejected, &fixture.inputs, &changed).unwrap_err(),
            build_model(&fixture.calibration, &fixture.inputs, &changed).unwrap_err()
        );
        let mut duplicate = prepared;
        duplicate[1] = super::PreparedModelReference::new(
            fixture.calibration[0].clone(),
            &fixture.inputs,
            profile,
        );
        assert!(build_model(&duplicate, &fixture.inputs, &fixture.profile).is_err());
    }

    #[test]
    fn rejects_inventory_mutations_but_canonicalizes_complete_input_sets() {
        let fixture = affine_fixture();
        let canonical =
            build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let mut shuffled = fixture.calibration.clone();
        shuffled.reverse();
        let reordered = build_model(&shuffled, &fixture.inputs, &fixture.profile)
            .expect("a complete unique set is canonically sorted internally");
        assert_eq!(reordered.bytes(), canonical.bytes());
        assert_eq!(reordered.sha256(), canonical.sha256());

        let mut missing = fixture.calibration.clone();
        missing.pop();
        assert!(build_model(&missing, &fixture.inputs, &fixture.profile).is_err());

        let mut duplicate = fixture.calibration.clone();
        let final_index = duplicate.len() - 1;
        duplicate[final_index] = duplicate[0].clone();
        assert!(build_model(&duplicate, &fixture.inputs, &fixture.profile).is_err());

        let mut foreign = fixture.calibration.clone();
        foreign[1] = foreign[0].clone();
        assert!(build_model(&foreign, &fixture.inputs, &fixture.profile).is_err());

        let held_out = cases(&fixture.inputs, CaseKind::HeldOut)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let held_out_reference =
            checked_reference(&fixture.inputs, &fixture.profile, &held_out, 9_000);
        let mut non_calibration = fixture.calibration.clone();
        non_calibration[0] = held_out_reference;
        assert!(build_model(&non_calibration, &fixture.inputs, &fixture.profile).is_err());

        let mut extra = fixture.calibration.clone();
        extra.push(extra[0].clone());
        assert!(build_model(&extra, &fixture.inputs, &fixture.profile).is_err());
    }

    #[test]
    fn rechecks_resampling_and_identity_bindings_before_table_storage() {
        let fixture = affine_fixture();
        let first = &fixture.calibration[0];
        let reduced_grid = vec![-10.0, -3.8, -3.7, 0.0, 2.0, 3.7, 3.8, 10.0];
        let tighter_same_identity = affine_profile(
            &fixture.inputs,
            fixture.profile.profile_sha256().clone(),
            reduced_grid,
            0.5,
        );
        assert!(resample_finest_current(first, &tighter_same_identity).is_err());
        assert!(build_model(
            &fixture.calibration,
            &fixture.inputs,
            &tighter_same_identity
        )
        .is_err());

        let alternative_profile =
            affine_profile(&fixture.inputs, hash(42_424), GRID.to_vec(), 1.0e-8);
        let case = calibration_case(&fixture.inputs, fixture.inputs.events()[0].id(), 0, 0);
        let foreign_profile_reference =
            checked_reference(&fixture.inputs, &alternative_profile, &case, 12_000);
        let mut wrong_profile = fixture.calibration.clone();
        wrong_profile[0] = foreign_profile_reference;
        assert!(build_model(&wrong_profile, &fixture.inputs, &fixture.profile).is_err());
    }

    #[test]
    fn resampling_boundary_rejects_valid_held_out_reference() {
        let fixture = affine_fixture();
        let case = held_out_case(&fixture.inputs, fixture.inputs.events()[0].id(), 0, 0);
        let reference = checked_reference(&fixture.inputs, &fixture.profile, &case, 13_000);

        assert!(resample_finest_current(&reference, &fixture.profile).is_err());
    }

    #[test]
    fn strictly_parses_canonical_binary_records_and_external_hashes() {
        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let parsed = Model::parse(
            model.bytes(),
            model.sha256(),
            &fixture.inputs,
            &fixture.profile,
        )
        .expect("canonical record round trips");
        assert_eq!(parsed.bytes(), model.bytes());
        assert_eq!(parsed.sha256(), model.sha256());
        assert_eq!(serialize_record(&parsed.record).unwrap(), model.bytes());

        assert!(Model::parse(
            model.bytes(),
            &hash(99_999),
            &fixture.inputs,
            &fixture.profile,
        )
        .is_err());
        let mut trailing = model.bytes().to_vec();
        trailing.push(0);
        let trailing_hash = model_sha256(&trailing).unwrap();
        assert!(
            Model::parse(&trailing, &trailing_hash, &fixture.inputs, &fixture.profile,).is_err()
        );

        let mut noncanonical = model.record.clone();
        noncanonical.events[0].rows.swap(0, 1);
        let noncanonical_bytes = serialize_record(&noncanonical).unwrap();
        let noncanonical_hash = model_sha256(&noncanonical_bytes).unwrap();
        assert!(Model::parse(
            &noncanonical_bytes,
            &noncanonical_hash,
            &fixture.inputs,
            &fixture.profile,
        )
        .is_err());

        let mut altered = model.record.clone();
        altered.input_manifest_sha256 = hash(80_001);
        assert_record_rejected(&altered, &fixture.inputs, &fixture.profile);

        let mut altered = model.record.clone();
        altered.source_sha256 = hash(80_002);
        assert_record_rejected(&altered, &fixture.inputs, &fixture.profile);

        let mut altered = model.record.clone();
        altered.profile_sha256 = hash(80_003);
        assert_record_rejected(&altered, &fixture.inputs, &fixture.profile);

        let mut altered = model.record.clone();
        altered.tool_sha256 = hash(80_004);
        assert_record_rejected(&altered, &fixture.inputs, &fixture.profile);

        assert!(check_model_byte_length(
            MODEL_BYTE_CAP,
            crate::cell_current::types::CalibrationGrid::Legacy3x3
        )
        .is_ok());
        assert!(check_model_byte_length(
            MODEL_BYTE_CAP + 1,
            crate::cell_current::types::CalibrationGrid::Legacy3x3
        )
        .is_err());
    }

    #[test]
    fn bounds_durable_grid_and_point_allocations_before_decoding() {
        let maximum_grid = strictly_increasing_grid(MODEL_GRID_POINT_CAP);
        assert!(validate_time_grid(&maximum_grid, "model test grid").is_ok());
        let oversized_grid = strictly_increasing_grid(MODEL_GRID_POINT_CAP + 1);
        assert!(validate_time_grid(&oversized_grid, "model test grid").is_err());

        assert!(check_model_total_points(
            MODEL_TOTAL_POINT_CAP,
            crate::cell_current::types::CalibrationGrid::Legacy3x3
        )
        .is_ok());
        assert!(check_model_total_points(
            MODEL_TOTAL_POINT_CAP + 1,
            crate::cell_current::types::CalibrationGrid::Legacy3x3
        )
        .is_err());
    }

    #[test]
    fn rejects_tampered_binary_format_and_binds_raw_reference_hashes() {
        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();

        let mut bad_domain = model.bytes().to_vec();
        bad_domain[0] ^= 1;
        assert_bytes_rejected(&bad_domain, &fixture.inputs, &fixture.profile);

        let mut bad_version = model.bytes().to_vec();
        let version_start = MODEL_DOMAIN.len();
        bad_version[version_start..version_start + 4].copy_from_slice(&2_u32.to_be_bytes());
        assert_bytes_rejected(&bad_version, &fixture.inputs, &fixture.profile);

        let mut bad_unit = model.bytes().to_vec();
        let first_unit_value = MODEL_DOMAIN.len() + 4 + 1;
        bad_unit[first_unit_value] = b'x';
        assert_bytes_rejected(&bad_unit, &fixture.inputs, &fixture.profile);

        let mut wrong_axis = model.record.clone();
        wrong_axis.events[0].slew_axis_s[1] = 2.25;
        assert_record_rejected(&wrong_axis, &fixture.inputs, &fixture.profile);

        let mut repeated_axis = model.record.clone();
        repeated_axis.events[0].load_axis_f[1] = repeated_axis.events[0].load_axis_f[0];
        assert!(serialize_record(&repeated_axis).is_err());

        let mut changed_raw_reference = model.record.clone();
        changed_raw_reference.events[0].rows[0].raw_sha256 = hash(80_005);
        let changed_bytes = serialize_record(&changed_raw_reference).unwrap();
        let changed_hash = model_sha256(&changed_bytes).unwrap();
        assert_ne!(changed_hash, *model.sha256());
        assert!(Model::parse(
            &changed_bytes,
            &changed_hash,
            &fixture.inputs,
            &fixture.profile,
        )
        .is_ok());
    }

    #[test]
    fn rejects_invalid_weights_and_uses_only_adjacent_edge_rows() {
        assert_eq!(weights(0.5, 0.5).unwrap(), [0.25; 4]);
        for (u, v) in [
            (f64::NAN, 0.5),
            (0.5, f64::NAN),
            (f64::INFINITY, 0.5),
            (0.5, f64::NEG_INFINITY),
            (-f64::EPSILON, 0.5),
            (0.5, 1.0 + f64::EPSILON),
        ] {
            assert!(weights(u, v).is_err());
        }

        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let mut altered = model.record.clone();
        let grid = altered.events[0].time_grid_s.clone();
        altered.events[0].rows[4].supply_current_a = peak_curve(&grid);
        altered.events[0].rows[4].endpoints = Endpoints::try_new(100.0, 200.0).unwrap();
        let bytes = serialize_record(&altered).unwrap();
        let sha256 = model_sha256(&bytes).unwrap();
        let altered_model =
            Model::parse(&bytes, &sha256, &fixture.inputs, &fixture.profile).unwrap();
        let table = &altered_model.record.events[0];
        let rows = [
            table_row(table, 0, 1).unwrap(),
            table_row(table, 0, 1).unwrap(),
            table_row(table, 0, 2).unwrap(),
            table_row(table, 0, 2).unwrap(),
        ];
        let (edge_current, edge_endpoints) =
            interpolate_rows(&rows, &table.time_grid_s, weights(0.0, 0.5).unwrap()).unwrap();
        assert_core_values(&edge_current, [-5.5, -4.5, -5.5]);
        assert_eq!(edge_endpoints, Endpoints::try_new(0.0, 4.5).unwrap());
    }

    #[test]
    fn endpoint_only_midpoint_diagnostic_is_separate_and_reports_feature_blurring() {
        let fixture = affine_fixture();
        let model = build_model(&fixture.calibration, &fixture.inputs, &fixture.profile).unwrap();
        let before_bytes = model.bytes().to_vec();
        let diagnostic = model.endpoint_only_midpoint_diagnostic().unwrap();
        assert_eq!(diagnostic.model_sha256(), model.sha256());
        assert!(diagnostic.feature_blurring_limit().contains("blur"));
        let first = &diagnostic.rows()[0];
        assert_core_values(first.predicted_supply_current_a(), [-2.0, -1.0, -2.0]);
        assert_eq!(
            first.predicted_endpoints(),
            Endpoints::try_new(2.0, 7.0).unwrap()
        );
        assert_eq!(first.maximum_absolute_current_difference_a(), 0.0);
        assert_eq!(first.integrated_absolute_current_difference_c(), 0.0);
        assert_eq!(first.initial_endpoint_difference_a(), 0.0);
        assert_eq!(first.final_endpoint_difference_a(), 0.0);
        assert_eq!(model.bytes(), before_bytes.as_slice());

        let blurred = feature_blurred_model(&model, &fixture.inputs, &fixture.profile);
        let diagnostic = blurred.endpoint_only_midpoint_diagnostic().unwrap();
        let first = &diagnostic.rows()[0];
        assert_eq!(first.maximum_absolute_current_difference_a(), 10.0);
        assert_eq!(first.integrated_absolute_current_difference_c(), 10.0);
        assert_core_values(first.predicted_supply_current_a(), [0.0, 0.0, 0.0]);
        assert_core_values(first.stored_supply_current_a(), [0.0, 10.0, 0.0]);
        let event = fixture.inputs.events()[0].id();
        let stored_midpoint = blurred
            .predict(&calibration_case(&fixture.inputs, event, 1, 1))
            .unwrap();
        assert_core_values(stored_midpoint.supply_current_a(), [0.0, 10.0, 0.0]);
    }

    #[test]
    fn midpoint_diagnostic_difference_splits_an_interior_zero_crossing() {
        let predicted = Curve::new(
            [
                Point::try_new(0.0, -1.0).unwrap(),
                Point::try_new(1.0, 1.0).unwrap(),
            ]
            .to_vec(),
        )
        .unwrap();
        let stored = Curve::new(
            [
                Point::try_new(0.0, 0.0).unwrap(),
                Point::try_new(1.0, 0.0).unwrap(),
            ]
            .to_vec(),
        )
        .unwrap();

        let (maximum_absolute_current_a, integrated_absolute_current_c) =
            super::curve_difference(&predicted, &stored, &[0.0, 1.0]).unwrap();

        assert_eq!(maximum_absolute_current_a, 1.0);
        assert_eq!(integrated_absolute_current_c, 0.5);
    }

    pub(crate) fn calibration_fixture_inputs() -> (InputManifest, ReferenceProfile) {
        let inputs = test_manifest_for_model_axes().with_test_calibration_limits(6804, 600);
        let profile = affine_fixture_profile(&inputs);
        (inputs, profile)
    }

    pub(crate) fn affine_fixture_profile(inputs: &InputManifest) -> ReferenceProfile {
        affine_profile(inputs, hash(41), GRID.to_vec(), 1.0e-8)
    }

    // A zero-baseline triangular pulse makes timing eligible independently of
    // cell truth. Its amplitude is affine in the two axes, so all 336 center
    // predictions have an analytic oracle with no interpolation error.
    pub(crate) fn acceptance_fixture_trace(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        raw_seed: usize,
        offset: f64,
    ) -> crate::cell_current::Trace {
        let event = matches!(case.id().kind(), CaseKind::Calibration | CaseKind::HeldOut);
        let current = Curve::new(
            GRID.iter()
                .map(|t| {
                    let value = if event {
                        if *t == 1.0 {
                            case.slew_s() + case.load_f() + offset
                        } else {
                            0.0
                        }
                    } else {
                        offset
                    };
                    Point::try_new(*t, value).unwrap()
                })
                .collect(),
        )
        .unwrap();
        let endpoint = if event { 0.0 } else { offset };
        trace_for_case(
            inputs,
            profile,
            case,
            level,
            current,
            Endpoints::try_new(endpoint, endpoint).unwrap(),
            raw_seed,
        )
    }

    pub(crate) fn acceptance_fixture_model() -> (InputManifest, ReferenceProfile, Model) {
        let inputs =
            test_manifest_for_model_axes().with_test_acceptance_limits(3024, 128 * 1024 * 1024);
        let profile = affine_profile(&inputs, hash(41), GRID.to_vec(), 1e-8);
        let mut references = Vec::new();
        for (i, case) in cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .iter()
            .enumerate()
        {
            let initial = matching_case(&inputs, case, CaseKind::CalibrationInitialControl);
            let final_case = matching_case(&inputs, case, CaseKind::CalibrationFinalControl);
            let levels = std::array::from_fn(|level| {
                acceptance_fixture_trace(&inputs, &profile, case, level as u8, i * 9 + level, 0.0)
            });
            let controls = std::array::from_fn(|level| {
                let a = acceptance_fixture_trace(
                    &inputs,
                    &profile,
                    &initial,
                    level as u8,
                    i * 9 + level + 3,
                    0.0,
                );
                let b = acceptance_fixture_trace(
                    &inputs,
                    &profile,
                    &final_case,
                    level as u8,
                    i * 9 + level + 6,
                    0.0,
                );
                check_controls(&levels[level], &a, &b, &profile).unwrap()
            });
            references.push(check_refinement(&levels, &controls, &profile).unwrap());
        }
        let model = build_model(&references, &inputs, &profile).unwrap();
        (inputs, profile, model)
    }

    // Reuse the model's synthetic affine surface to test its upstream
    // coordinator through real control/refinement checks, without a simulator.
    pub(crate) fn calibration_fixture_trace(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        raw_seed: usize,
        offset_a: f64,
    ) -> crate::cell_current::Trace {
        let endpoints = affine_endpoints(case.slew_s(), case.load_f(), q_offset(inputs, case));
        let (current, endpoints) = match case.id().kind() {
            CaseKind::Calibration | CaseKind::Pilot => (
                affine_curve(case.slew_s(), case.load_f(), q_offset(inputs, case)),
                endpoints,
            ),
            CaseKind::CalibrationInitialControl
            | CaseKind::CalibrationFinalControl
            | CaseKind::PilotInitialControl
            | CaseKind::PilotFinalControl => {
                let value = if matches!(
                    case.id().kind(),
                    CaseKind::CalibrationInitialControl | CaseKind::PilotInitialControl
                ) {
                    endpoints.initial_a()
                } else {
                    endpoints.final_a()
                };
                (
                    constant_curve(profile, case.id().event(), value),
                    Endpoints::try_new(value, value).unwrap(),
                )
            }
            _ => panic!("calibration fixture cannot produce held-out traces"),
        };
        let current = Curve::new(
            current
                .points()
                .iter()
                .map(|point| Point::try_new(point.t_s(), point.value() + offset_a).unwrap())
                .collect(),
        )
        .unwrap();
        let endpoints = Endpoints::try_new(
            endpoints.initial_a() + offset_a,
            endpoints.final_a() + offset_a,
        )
        .unwrap();
        trace_for_case(inputs, profile, case, level, current, endpoints, raw_seed)
    }

    fn affine_fixture() -> Fixture {
        let inputs = test_manifest_for_model_axes();
        let profile = affine_profile(&inputs, hash(41), GRID.to_vec(), 1.0e-8);
        let calibration = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .enumerate()
            .map(|(index, case)| checked_reference(&inputs, &profile, &case, index * 9))
            .collect();
        Fixture {
            inputs,
            profile,
            calibration,
        }
    }

    fn affine_profile(
        inputs: &InputManifest,
        profile_sha256: Sha256,
        time_grid_s: Vec<f64>,
        resampling_budget_a: f64,
    ) -> ReferenceProfile {
        let analysis = Window::try_new(-10.0, 10.0).unwrap();
        let preparation = Window::try_new(-3.8, -3.7).unwrap();
        let final_window = Window::try_new(3.7, 3.8).unwrap();
        let grids = inputs
            .events()
            .iter()
            .map(|event| {
                EventGrid::try_new(
                    event.id(),
                    100.0,
                    analysis,
                    4.0,
                    preparation,
                    time_grid_s.clone(),
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        let levels = [0.1, 0.05, 0.025]
            .into_iter()
            .enumerate()
            .map(|(level, maximum_timestep_s)| {
                RefinementLevel::try_new(
                    level as u8,
                    maximum_timestep_s,
                    IntegrationMethod::Gear,
                    1.0e-5,
                    1.0e-12,
                    1.0e-9,
                    1.0e-9,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        ReferenceProfile::try_new(
            inputs,
            profile_sha256,
            grids,
            levels,
            StaticControlRecipe::try_new(StaticControlState::Initial, preparation, true).unwrap(),
            StaticControlRecipe::try_new(StaticControlState::Final, final_window, true).unwrap(),
            SettlingLimits::try_new(1.0e-9, 1.0e-9, 1.0e-9, 1.0e-9, 0.2, 1.6).unwrap(),
            TraceLimits::try_new(1024 * 1024, 10_000).unwrap(),
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-6).unwrap(),
            EventNumericalBudgets::try_new(1.0e-8, 1.0e-8, 1.0e-8, resampling_budget_a).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-8, 1.0e-8, 1.0e-8, 1.0e-8).unwrap(),
        )
        .unwrap()
    }

    fn checked_reference(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        raw_seed: usize,
    ) -> ValidatedReference {
        let endpoints = affine_endpoints(case.slew_s(), case.load_f(), q_offset(inputs, case));
        let event_current = affine_curve(case.slew_s(), case.load_f(), q_offset(inputs, case));
        let (initial_kind, final_kind) = match case.id().kind() {
            CaseKind::Calibration => (
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ),
            CaseKind::HeldOut => (
                CaseKind::HeldOutInitialControl,
                CaseKind::HeldOutFinalControl,
            ),
            _ => panic!("synthetic model fixture requires an event role"),
        };
        let initial_case = matching_case(inputs, case, initial_kind);
        let final_case = matching_case(inputs, case, final_kind);
        let initial_current = constant_curve(profile, case.id().event(), endpoints.initial_a());
        let final_current = constant_curve(profile, case.id().event(), endpoints.final_a());
        let initial_endpoints =
            Endpoints::try_new(endpoints.initial_a(), endpoints.initial_a()).unwrap();
        let final_endpoints = Endpoints::try_new(endpoints.final_a(), endpoints.final_a()).unwrap();
        let entries: [(
            crate::cell_current::Trace,
            crate::cell_current::ValidatedControls,
        ); 3] = std::array::from_fn(|level| {
            let reference = trace_for_case(
                inputs,
                profile,
                case,
                level as u8,
                event_current.clone(),
                endpoints,
                raw_seed + level * 3,
            );
            let initial = trace_for_case(
                inputs,
                profile,
                &initial_case,
                level as u8,
                initial_current.clone(),
                initial_endpoints,
                raw_seed + level * 3 + 1,
            );
            let final_control = trace_for_case(
                inputs,
                profile,
                &final_case,
                level as u8,
                final_current.clone(),
                final_endpoints,
                raw_seed + level * 3 + 2,
            );
            let controls = check_controls(&reference, &initial, &final_control, profile)
                .expect("synthetic controls validate");
            (reference, controls)
        });
        let levels = std::array::from_fn(|index| entries[index].0.clone());
        let controls = std::array::from_fn(|index| entries[index].1.clone());
        check_refinement(&levels, &controls, profile).expect("synthetic refinement validates")
    }

    fn trace_for_case(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        current: Curve,
        endpoints: Endpoints,
        raw_seed: usize,
    ) -> crate::cell_current::Trace {
        let rendered = render_checked_deck(inputs, profile, case, level as usize)
            .expect("synthetic canonical deck renders");
        let context = RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            inputs,
            profile,
            effective_settings(inputs, profile, level),
        )
        .expect("synthetic checked run context");
        let origin = context.nominal_event_origin_s();
        let input_voltages = context
            .emitted_inputs()
            .inputs()
            .iter()
            .map(|input| {
                InputVoltage::try_new(
                    input.pin(),
                    Curve::new(
                        input
                            .curve_v()
                            .points()
                            .iter()
                            .map(|point| Point::try_new(point.t_s() - origin, point.value()))
                            .collect::<crate::cell_current::Result<Vec<_>>>()?,
                    )?,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        synthetic_trace_for_test(
            case.id().clone(),
            context,
            hash(raw_seed),
            input_voltages,
            output_curve(inputs, case, current.points()),
            current,
            endpoints,
        )
        .expect("synthetic parsed trace")
    }

    fn output_curve(inputs: &InputManifest, case: &Case, current_points: &[Point]) -> Curve {
        let event = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.id().event())
            .unwrap();
        let before = bit_voltage(expected_output(event, false).unwrap());
        let after = bit_voltage(expected_output(event, true).unwrap());
        let fixed = match case.id().kind() {
            CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => None,
            CaseKind::CalibrationInitialControl
            | CaseKind::HeldOutInitialControl
            | CaseKind::PilotInitialControl => Some(before),
            CaseKind::CalibrationFinalControl
            | CaseKind::HeldOutFinalControl
            | CaseKind::PilotFinalControl => Some(after),
        };
        Curve::new(
            current_points
                .iter()
                .map(|point| {
                    let value =
                        fixed.unwrap_or_else(|| if point.t_s() < 0.0 { before } else { after });
                    Point::try_new(point.t_s(), value)
                })
                .collect::<crate::cell_current::Result<Vec<_>>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn effective_settings(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: u8,
    ) -> EffectiveSettingsEvidence {
        let settings = profile.level(level as usize).unwrap();
        let observed = ObservedSettings::try_new(
            25.0,
            Process::Typical,
            "tt".to_owned(),
            inputs.ngspice().compatibility_settings().to_vec(),
            settings.integration_method(),
            settings.maximum_timestep_s(),
            settings.relative_tolerance(),
            settings.absolute_tolerance_a(),
        )
        .unwrap();
        EffectiveSettingsEvidence::try_new(
            inputs,
            profile,
            level,
            observed,
            hash(70_000 + level as usize),
            hash(71_000 + level as usize),
        )
        .unwrap()
    }

    fn matching_case(inputs: &InputManifest, reference: &Case, kind: CaseKind) -> Case {
        cases(inputs, kind)
            .unwrap()
            .into_iter()
            .find(|candidate| {
                candidate.id().event() == reference.id().event()
                    && candidate.id().slew_index() == reference.id().slew_index()
                    && candidate.id().load_index() == reference.id().load_index()
            })
            .unwrap()
    }

    fn calibration_case(
        inputs: &InputManifest,
        event: crate::cell_current::EventId,
        slew_index: u8,
        load_index: u8,
    ) -> Case {
        cases(inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .find(|case| {
                case.id().event() == event
                    && case.id().slew_index() == slew_index
                    && case.id().load_index() == load_index
            })
            .unwrap()
    }

    fn held_out_case(
        inputs: &InputManifest,
        event: crate::cell_current::EventId,
        slew_index: u8,
        load_index: u8,
    ) -> Case {
        cases(inputs, CaseKind::HeldOut)
            .unwrap()
            .into_iter()
            .find(|case| {
                case.id().event() == event
                    && case.id().slew_index() == slew_index
                    && case.id().load_index() == load_index
            })
            .unwrap()
    }

    fn q_offset(inputs: &InputManifest, case: &Case) -> f64 {
        let event = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.id().event())
            .unwrap();
        if event.cell() == Cell::Edfxtp1 && event.q_before() == Some(Bit::High) {
            17.0
        } else {
            0.0
        }
    }

    fn matching_storage_q_events(
        inputs: &InputManifest,
    ) -> (crate::cell_current::EventId, crate::cell_current::EventId) {
        let low = inputs
            .events()
            .iter()
            .find(|event| event.cell() == Cell::Edfxtp1 && event.q_before() == Some(Bit::Low))
            .unwrap();
        let high = inputs
            .events()
            .iter()
            .find(|event| {
                event.cell() == Cell::Edfxtp1
                    && event.q_before() == Some(Bit::High)
                    && event.changed() == low.changed()
                    && event.edge() == low.edge()
                    && event.before() == low.before()
            })
            .unwrap();
        (low.id(), high.id())
    }

    fn affine_curve(slew_s: f64, load_f: f64, offset: f64) -> Curve {
        let endpoints = affine_endpoints(slew_s, load_f, offset);
        let core = 2.0 * slew_s - 3.0 * load_f + offset;
        Curve::new(
            GRID.into_iter()
                .map(|time_s| {
                    let value = match time_s {
                        -10.0 | -3.8 | -3.7 => endpoints.initial_a(),
                        0.0 | 2.0 => core,
                        1.0 => core + 1.0,
                        3.7 | 3.8 | 10.0 => endpoints.final_a(),
                        _ => unreachable!("fixed affine test grid"),
                    };
                    Point::try_new(time_s, value)
                })
                .collect::<crate::cell_current::Result<Vec<_>>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn affine_curve_values(slew_s: f64, load_f: f64, offset: f64) -> Vec<f64> {
        affine_curve(slew_s, load_f, offset)
            .points()
            .iter()
            .map(Point::value)
            .collect()
    }

    fn affine_endpoints(slew_s: f64, load_f: f64, offset: f64) -> Endpoints {
        Endpoints::try_new(
            4.0 + slew_s - 2.0 * load_f + offset,
            5.0 + 2.0 * slew_s - load_f + offset,
        )
        .unwrap()
    }

    fn constant_curve(
        profile: &ReferenceProfile,
        event: crate::cell_current::EventId,
        value: f64,
    ) -> Curve {
        Curve::new(
            profile
                .event_grid(event)
                .unwrap()
                .time_grid_s()
                .iter()
                .map(|time_s| Point::try_new(*time_s, value))
                .collect::<crate::cell_current::Result<Vec<_>>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn bit_voltage(bit: Bit) -> f64 {
        match bit {
            Bit::Low => 0.0,
            Bit::High => 1.8,
        }
    }

    fn assert_record_rejected(
        record: &ModelRecord,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) {
        let bytes = serialize_record(record).unwrap();
        let sha256 = model_sha256(&bytes).unwrap();
        assert!(Model::parse(&bytes, &sha256, inputs, profile).is_err());
    }

    fn assert_bytes_rejected(bytes: &[u8], inputs: &InputManifest, profile: &ReferenceProfile) {
        let sha256 = model_sha256(bytes).unwrap();
        assert!(Model::parse(bytes, &sha256, inputs, profile).is_err());
    }

    fn assert_core_values(curve: &Curve, expected: [f64; 3]) {
        for (time_s, value) in [0.0, 1.0, 2.0].into_iter().zip(expected) {
            assert_eq!(curve.value_at(time_s).unwrap(), value);
        }
    }

    fn hash(value: usize) -> Sha256 {
        Sha256::try_new(format!("{value:064x}"), "synthetic model hash").unwrap()
    }

    fn strictly_increasing_grid(length: usize) -> Vec<f64> {
        (0..length).map(|value| value as f64).collect()
    }

    fn feature_blurred_model(
        model: &Model,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> Model {
        let mut record = model.record.clone();
        let grid = record.events[0].time_grid_s.clone();
        for index in [0, 2, 6, 8] {
            record.events[0].rows[index].supply_current_a = zero_curve(&grid);
            record.events[0].rows[index].endpoints = Endpoints::try_new(0.0, 0.0).unwrap();
        }
        record.events[0].rows[4].supply_current_a = peak_curve(&grid);
        record.events[0].rows[4].endpoints = Endpoints::try_new(0.0, 0.0).unwrap();
        let bytes = serialize_record(&record).unwrap();
        let sha256 = model_sha256(&bytes).unwrap();
        Model::parse(&bytes, &sha256, inputs, profile).unwrap()
    }

    fn zero_curve(grid: &[f64]) -> Curve {
        Curve::new(
            grid.iter()
                .map(|time_s| Point::try_new(*time_s, 0.0))
                .collect::<crate::cell_current::Result<Vec<_>>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn peak_curve(grid: &[f64]) -> Curve {
        Curve::new(
            grid.iter()
                .map(|time_s| Point::try_new(*time_s, if *time_s == 1.0 { 10.0 } else { 0.0 }))
                .collect::<crate::cell_current::Result<Vec<_>>>()
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn saved_rows_read_back_exactly_and_only_for_their_inputs_profile_and_case() {
        use super::CheckedModelReference;
        let fixture = affine_fixture();
        let profile = std::sync::Arc::new(fixture.profile.clone());
        for reference in fixture.calibration.iter().take(3) {
            let expected = reference.model_row(&fixture.profile).unwrap();
            let prepared = super::PreparedModelReference::new(
                reference.clone(),
                &fixture.inputs,
                profile.clone(),
            );
            let bytes = prepared.row_artifact().unwrap();
            assert_eq!(
                super::parse_row_artifact(&bytes, &fixture.inputs, &fixture.profile).unwrap(),
                expected
            );
            let mut trailing = bytes.clone();
            trailing.push(0);
            assert!(
                super::parse_row_artifact(&trailing, &fixture.inputs, &fixture.profile).is_err()
            );
            assert!(super::parse_row_artifact(
                &bytes[..bytes.len() - 1],
                &fixture.inputs,
                &fixture.profile
            )
            .is_err());
        }
        // Another profile identity, or a case outside the calibration inventory,
        // is refused.
        let row = fixture.calibration[0].model_row(&fixture.profile).unwrap();
        let tool = fixture.inputs.ngspice().executable_sha256().clone();
        let input = fixture.inputs.original_bytes_sha256().clone();
        let foreign = super::encode_row(&row, [&input, &hash(77), &tool], false).unwrap();
        assert!(super::parse_row_artifact(&foreign, &fixture.inputs, &fixture.profile).is_err());
        let mut held_out = row.clone();
        held_out.case_id = cases(&fixture.inputs, CaseKind::HeldOut).unwrap()[0]
            .id()
            .clone();
        let bytes = super::encode_row(
            &held_out,
            [&input, fixture.profile.profile_sha256(), &tool],
            false,
        )
        .unwrap();
        assert!(super::parse_row_artifact(&bytes, &fixture.inputs, &fixture.profile).is_err());

        // A discontinuous row keeps its jump knots.
        let (inputs, profile, model) = discontinuous_fixture_model();
        let row = &model.record.events[0].rows[4];
        let bytes = super::encode_row(
            row,
            [
                inputs.original_bytes_sha256(),
                profile.profile_sha256(),
                inputs.ngspice().executable_sha256(),
            ],
            true,
        )
        .unwrap();
        assert_eq!(
            &super::parse_row_artifact(&bytes, &inputs, &profile).unwrap(),
            row
        );
    }

    #[allow(dead_code)]
    fn _assert_diagnostic_type(_: &EndpointOnlyMidpointDiagnostic) {}
}

/// Test-only calibration self-check for sizing acceptance limits: predict each
/// in-between calibration point of every event (the four edge midpoints and the
/// centre) from the four outer corners with the production interpolation, and
/// report the spec's section 7 measures for prediction and stored reference.
/// Uses calibration data only; the interpolation span is twice the held-out span.
#[cfg(test)]
pub(crate) mod interpolation_self_test {
    use super::*;

    const SUPPLY_V: f64 = 1.8;

    fn baseline(t: f64, e: &Endpoints) -> f64 {
        if t < 0.0 {
            e.initial_a()
        } else {
            e.final_a()
        }
    }

    // Trapezoid integrals over the stored points; jumps are zero-width segments.
    fn activity(curve: &Curve, e: &Endpoints) -> serde_json::Value {
        let p = curve.points();
        let (mut charge, mut excess, mut active, mut peak) = (0.0, 0.0, 0.0, 0.0f64);
        let mut cumulative = vec![0.0];
        for w in p.windows(2) {
            let dt = w[1].t_s() - w[0].t_s();
            let (a, b) = (w[0].value(), w[1].value());
            let (ea, eb) = (a - baseline(w[0].t_s(), e), b - baseline(w[1].t_s(), e));
            charge += 0.5 * (a + b) * dt;
            excess += 0.5 * (ea + eb) * dt;
            active += 0.5 * (ea.abs() + eb.abs()) * dt;
            cumulative.push(active);
            peak = peak.max(ea.abs()).max(eb.abs());
        }
        let crossing = |fraction: f64| {
            let target = fraction * active;
            cumulative
                .iter()
                .position(|c| *c >= target)
                .map(|i| p[i].t_s())
        };
        serde_json::json!({
            "energy_j": SUPPLY_V * charge,
            "excess_energy_j": SUPPLY_V * excess,
            "activity_c": active,
            "peak_excess_current_a": peak,
            "t10_s": crossing(0.1), "t50_s": crossing(0.5), "t90_s": crossing(0.9),
            "initial_a": e.initial_a(), "final_a": e.final_a(),
        })
    }

    // Cumulative charge at each stored point (trapezoid), then Q(t) by linear
    // interpolation of that cumulative curve; jumps are zero-width segments.
    fn cumulative(curve: &Curve) -> (Vec<f64>, Vec<f64>) {
        let p = curve.points();
        let mut q = vec![0.0];
        for w in p.windows(2) {
            q.push(
                q.last().unwrap() + 0.5 * (w[0].value() + w[1].value()) * (w[1].t_s() - w[0].t_s()),
            );
        }
        (p.iter().map(|x| x.t_s()).collect(), q)
    }

    fn charge_at(t: f64, times: &[f64], q: &[f64]) -> f64 {
        let i = times.partition_point(|x| *x <= t);
        if i == 0 {
            return q[0];
        }
        if i >= times.len() {
            return *q.last().unwrap();
        }
        let (t0, t1) = (times[i - 1], times[i]);
        if t1 == t0 {
            return q[i];
        }
        q[i - 1] + (q[i] - q[i - 1]) * (t - t0) / (t1 - t0)
    }

    /// Maximum difference of tau-averaged currents on a 1 ps grid, and the
    /// averaged reference peak excess over its final endpoint baseline.
    fn averaged_maximum(pred: &Curve, reference: &Curve, window: Window, tau: f64) -> (f64, f64) {
        let (tp, qp) = cumulative(pred);
        let (tr, qr) = cumulative(reference);
        let (mut worst, mut peak) = (0.0f64, 0.0f64);
        let base_i = reference.points()[0].value();
        let base_f = reference.points().last().unwrap().value();
        let mut t = window.start_s() + tau / 2.0;
        while t <= window.end_s() - tau / 2.0 {
            let ip =
                (charge_at(t + tau / 2.0, &tp, &qp) - charge_at(t - tau / 2.0, &tp, &qp)) / tau;
            let ir =
                (charge_at(t + tau / 2.0, &tr, &qr) - charge_at(t - tau / 2.0, &tr, &qr)) / tau;
            worst = worst.max((ip - ir).abs());
            peak = peak.max((ir - if t < 0.0 { base_i } else { base_f }).abs());
            t += 1e-12;
        }
        (worst, peak)
    }

    /// Every stored calibration curve with its axes and endpoints, for
    /// calibration-only prototyping of alternative interpolation methods.
    pub(crate) fn curves(
        bytes: &[u8],
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> Result<Vec<serde_json::Value>> {
        let model = Model::parse(bytes, &model_sha256(bytes)?, inputs, profile)?;
        let mut out = Vec::new();
        for table in &model.record.events {
            let n = table.slew_axis_s.len();
            for slew in 0..n {
                for load in 0..n {
                    let row = table_row(table, slew, load)?;
                    out.push(serde_json::json!({
                        "event": table.event_id.get(), "slew_index": slew, "load_index": load,
                        "slew_s": table.slew_axis_s[slew], "load_f": table.load_axis_f[load],
                        "initial_a": row.endpoints.initial_a(), "final_a": row.endpoints.final_a(),
                        "window_s": [table.time_grid_s[0], *table.time_grid_s.last().unwrap()],
                        "points": row.supply_current_a.points().iter()
                            .map(|p| [p.t_s(), p.value()]).collect::<Vec<_>>(),
                    }));
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn rows(
        bytes: &[u8],
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> Result<Vec<serde_json::Value>> {
        let model = Model::parse(bytes, &model_sha256(bytes)?, inputs, profile)?;
        if grid_for_format(model.record.format_version) == CalibrationGrid::UniformSixths7x7 {
            return Err(Error::case("the legacy self-test rows need a 3 x 3 model"));
        }
        let mut out = Vec::new();
        for table in &model.record.events {
            let corners = [
                table_row(table, 0, 0)?,
                table_row(table, 2, 0)?,
                table_row(table, 0, 2)?,
                table_row(table, 2, 2)?,
            ];
            let window = Window::try_new(table.time_grid_s[0], *table.time_grid_s.last().unwrap())?;
            for (slew, load) in [(1, 0), (1, 2), (0, 1), (2, 1), (1, 1)] {
                let w = weights(slew as f64 / 2.0, load as f64 / 2.0)?;
                let (predicted, endpoints) = if model.record.format_version != MODEL_FORMAT_VERSION
                {
                    interpolate_discontinuous_rows(&corners, &table.time_grid_s, w)?
                } else {
                    interpolate_rows(&corners, &table.time_grid_s, w)?
                };
                let stored = table_row(table, slew, load)?;
                let (maximum, integrated) =
                    absolute_current_difference(&predicted, &stored.supply_current_a, window)?;
                let averaged =
                    averaged_maximum(&predicted, &stored.supply_current_a, window, 10e-12);
                out.push(serde_json::json!({
                    "event": table.event_id.get(), "slew_index": slew, "load_index": load,
                    "averaged_10ps_maximum_difference_a": averaged.0,
                    "averaged_10ps_reference_peak_excess_a": averaged.1,
                    "maximum_current_difference_a": maximum,
                    "integrated_absolute_difference_c": integrated,
                    "predicted": activity(&predicted, &endpoints),
                    "reference": activity(&stored.supply_current_a, &stored.endpoints),
                }));
            }
        }
        Ok(out)
    }
}

/// Format 5 on the uneven grid. A complete model holds 11,418 rows on +16 ns
/// grids (about 4 GB in memory while parsing), so default tests check the
/// non-square table logic on small tables and the full round trip is ignored.
#[cfg(test)]
mod uneven_format_tests {
    use super::*;

    fn uneven_pair() -> (InputManifest, ReferenceProfile) {
        pair(
            "input-manifest-r2-calibration-uneven-grid.json",
            super::super::uneven_grid::POLICY_BYTES,
        )
    }

    fn refined_pair() -> (InputManifest, ReferenceProfile) {
        pair(
            "input-manifest-r2-calibration-uneven-refined.json",
            super::super::uneven_grid::REFINED_POLICY_BYTES,
        )
    }

    fn pair(manifest: &str, policy: &[u8]) -> (InputManifest, ReferenceProfile) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
        let read = |name: &str| std::fs::read(root.join(name)).unwrap();
        let inputs = super::super::parse_inputs(&read(manifest)).unwrap();
        let base_inputs =
            super::super::parse_inputs(&read("input-manifest-r2-calibration-fine-grid.json"))
                .unwrap();
        let base = super::super::parse_profile(
            &read("reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),
            &base_inputs,
        )
        .unwrap();
        let profile =
            super::super::uneven_grid::parse(policy, &inputs, &base_inputs, &base).unwrap();
        (inputs, profile)
    }

    fn hash(value: usize) -> Sha256 {
        Sha256::try_new(format!("{value:064x}"), "synthetic model hash").unwrap()
    }

    fn flat_row(case: &Case, grid: &[f64], value: f64) -> TableRow {
        TableRow {
            case_id: case.id().clone(),
            raw_sha256: hash(7),
            supply_current_a: Curve::with_jumps(
                grid.iter()
                    .map(|t| Point::try_new(*t, value).unwrap())
                    .collect(),
            )
            .unwrap(),
            endpoints: Endpoints::try_new(value, value).unwrap(),
        }
    }

    fn record(inputs: &InputManifest, profile: &ReferenceProfile) -> ModelRecord {
        let all = events::cases(inputs, CaseKind::Calibration).unwrap();
        let mut tables = Vec::new();
        for event in inputs.events() {
            let event_cases = all
                .iter()
                .filter(|case| case.id().event() == event.id())
                .collect::<Vec<_>>();
            let grid = profile.event_grid(event.id()).unwrap().time_grid_s();
            let (slew_axis_s, load_axis_f) =
                case_axes(&event_cases, inputs.calibration_grid(), event.cell());
            tables.push(EventTable {
                event_id: event.id(),
                time_grid_s: grid.to_vec(),
                slew_axis_s,
                load_axis_f,
                rows: event_cases
                    .iter()
                    .map(|case| {
                        let value = 1e-9
                            * (1.0
                                + f64::from(case.id().slew_index()) * 100.0
                                + f64::from(case.id().load_index()));
                        flat_row(case, grid, value)
                    })
                    .collect(),
            });
        }
        ModelRecord {
            format_version: new_model_format_version(inputs, profile).unwrap(),
            discontinuous: true,
            input_manifest_sha256: inputs.original_bytes_sha256().clone(),
            source_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256: profile.profile_sha256().clone(),
            tool_sha256: inputs.ngspice().executable_sha256().clone(),
            events: tables,
        }
    }

    #[test]
    fn format_5_belongs_only_to_the_uneven_grid_and_its_manifest() {
        let (inputs, profile) = uneven_pair();
        assert_eq!(new_model_format_version(&inputs, &profile).unwrap(), 5);
        assert!(supports_format_version(5, &inputs, &profile).unwrap());
        for version in [1, 2, 3, 4] {
            assert!(!supports_format_version(version, &inputs, &profile).unwrap());
        }
        assert_eq!(grid_for_format(5), CalibrationGrid::UnevenFactorTwo);
        // Every row keeps at least its 3 x 3 byte allowance.
        assert!(model_byte_cap(CalibrationGrid::UnevenFactorTwo) / 11_418 >= MODEL_BYTE_CAP / 756);
        assert_eq!(
            model_total_point_cap(CalibrationGrid::UnevenFactorTwo),
            MODEL_GRID_POINT_CAP * 11_418
        );
        let (fine_inputs, fine_profile) = {
            let root =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
            let inputs = super::super::parse_inputs(
                &std::fs::read(root.join("input-manifest-r2-calibration-fine-grid.json")).unwrap(),
            )
            .unwrap();
            let profile = super::super::parse_profile(
                &std::fs::read(
                    root.join("reference-profile-r2-calibration-fine-grid-provisional.json"),
                )
                .unwrap(),
                &inputs,
            )
            .unwrap();
            (inputs, profile)
        };
        assert!(!supports_format_version(5, &fine_inputs, &fine_profile).unwrap());
        let mut tables = record(&inputs, &profile);
        tables.events.truncate(0);
        tables.input_manifest_sha256 = fine_inputs.original_bytes_sha256().clone();
        tables.source_sha256 = tables.input_manifest_sha256.clone();
        assert!(validate_record_shape_only(&tables).is_err());
    }

    #[test]
    fn format_6_belongs_only_to_the_refined_grid_and_its_manifest() {
        let (inputs, profile) = refined_pair();
        assert_eq!(new_model_format_version(&inputs, &profile).unwrap(), 6);
        assert!(supports_format_version(6, &inputs, &profile).unwrap());
        for version in [1, 2, 3, 4, 5] {
            assert!(!supports_format_version(version, &inputs, &profile).unwrap());
        }
        let (uneven_inputs, uneven_profile) = uneven_pair();
        assert!(!supports_format_version(6, &uneven_inputs, &uneven_profile).unwrap());
        assert_eq!(grid_for_format(6), CalibrationGrid::UnevenRefined);
        assert!(uneven_format(5) && uneven_format(6) && !uneven_format(4));
        // Every row keeps at least its 3 x 3 byte allowance.
        assert!(model_byte_cap(CalibrationGrid::UnevenRefined) / 31_872 >= MODEL_BYTE_CAP / 756);
        assert_eq!(
            model_total_point_cap(CalibrationGrid::UnevenRefined),
            MODEL_GRID_POINT_CAP * 31_872
        );
        // Format 6 binds the refined manifest only.
        let mut tables = record(&inputs, &profile);
        tables.events.truncate(0);
        tables.input_manifest_sha256 = uneven_inputs.original_bytes_sha256().clone();
        tables.source_sha256 = tables.input_manifest_sha256.clone();
        assert!(validate_record_shape_only(&tables)
            .unwrap_err()
            .to_string()
            .contains("exact input manifest"));
    }

    /// Format 7 is the refined grid's rows with the run-consistent
    /// lobe-aligned blend: only the refined manifest, never chosen by default,
    /// and its blend routes non-inverters to `quantile::blend_aligned_runs` and
    /// inverters to the aligned phase blend, where format 6 keeps its own.
    #[test]
    fn format_7_is_the_refined_grid_with_the_aligned_blend() {
        use super::refined_model_format_version;
        let (inputs, profile) = refined_pair();
        assert_eq!(new_model_format_version(&inputs, &profile).unwrap(), 6);
        assert_eq!(refined_model_format_version(false), 6);
        assert_eq!(refined_model_format_version(true), 7);
        assert!(supports_format_version(7, &inputs, &profile).unwrap());
        let (uneven_inputs, uneven_profile) = uneven_pair();
        assert!(!supports_format_version(7, &uneven_inputs, &uneven_profile).unwrap());
        assert_eq!(grid_for_format(7), CalibrationGrid::UnevenRefined);
        assert!(uneven_format(7));
        let mut tables = record(&inputs, &profile);
        tables.format_version = 7;
        tables.events.truncate(0);
        tables.input_manifest_sha256 = uneven_inputs.original_bytes_sha256().clone();
        tables.source_sha256 = tables.input_manifest_sha256.clone();
        assert!(validate_record_shape_only(&tables)
            .unwrap_err()
            .to_string()
            .contains("exact input manifest"));

        // Two-lobe rows on a 1 ps grid whose first lobe holds a different share.
        // Both lobes sit after the input ramp, inside one inverter phase.
        let grid: Vec<f64> = (-400..=600).map(|k| f64::from(k) * 1e-12).collect();
        let row = |event: u16, dip: f64| {
            let id = EventId::try_new(event).unwrap();
            let current = |t: f64| {
                if (100e-12..200e-12).contains(&t) {
                    -dip
                } else if (300e-12..400e-12).contains(&t) {
                    1e-3
                } else {
                    0.0
                }
            };
            TableRow {
                case_id: CaseId::try_new(id, CaseKind::Calibration, 0, 0).unwrap(),
                raw_sha256: hash(7),
                supply_current_a: Curve::with_jumps(
                    grid.iter()
                        .map(|t| Point::try_new(*t, current(*t)).unwrap())
                        .collect(),
                )
                .unwrap(),
                endpoints: Endpoints::try_new(0.0, 0.0).unwrap(),
            }
        };
        let w = weights(0.5, 0.5).unwrap();
        let slews = [10e-12, 20e-12, 10e-12, 20e-12];
        for event in [2_u16, 0] {
            let (first, second) = (row(event, 0.116e-3), row(event, 0.110e-3));
            let rows = [&first, &second, &first, &second];
            let curves = rows.map(|row| (&row.supply_current_a, row.endpoints));
            let id = EventId::try_new(event).unwrap();
            let six = blend_rows(6, id, &rows, &grid, w, slews).unwrap();
            let seven = blend_rows(7, id, &rows, &grid, w, slews).unwrap();
            let (expected_six, expected_seven) = if event == 0 {
                (
                    phase_quantile::blend_budgeted(curves, w, slews).unwrap(),
                    phase_quantile::blend_budgeted_aligned_runs(curves, w, slews).unwrap(),
                )
            } else {
                (
                    quantile::blend(curves, w).unwrap(),
                    quantile::blend_aligned_runs(curves, w).unwrap(),
                )
            };
            assert_eq!(six, expected_six);
            assert_eq!(seven, expected_seven);
            assert_ne!(six.0, seven.0, "event {event}");
        }
    }

    /// The refined drawn set: each held-out case binds only to the geometric
    /// centre of its event's drawn cells, and only refined models predict it.
    #[test]
    fn the_refined_drawn_set_binds_to_its_drawn_cells() {
        use super::{predicts_held_out_set, validate_prediction_case_coordinate};
        use crate::cell_current::{Case, HeldOutSet};
        let (inputs, _) = refined_pair();
        let drawn = inputs
            .clone()
            .with_held_out_set(HeldOutSet::RefinedDrawn)
            .unwrap();
        let calibration = events::cases(&inputs, CaseKind::Calibration).unwrap();
        let held_out = events::cases(&drawn, CaseKind::HeldOut).unwrap();
        let quarter = events::cases(&inputs, CaseKind::HeldOut).unwrap();
        assert_eq!(held_out.len(), 336);
        for event in inputs.events() {
            let own: Vec<_> = calibration
                .iter()
                .filter(|case| case.id().event() == event.id())
                .collect();
            let (slew_axis_s, load_axis_f) =
                case_axes(&own, CalibrationGrid::UnevenRefined, event.cell());
            let table = EventTable {
                event_id: event.id(),
                time_grid_s: Vec::new(),
                slew_axis_s,
                load_axis_f,
                rows: Vec::new(),
            };
            for case in held_out
                .iter()
                .filter(|case| case.id().event() == event.id())
            {
                validate_prediction_case_coordinate(case, &table, HeldOutSet::RefinedDrawn)
                    .unwrap();
                let moved = Case::try_new(
                    case.id().clone(),
                    case.slew_s() * (1.0 + 1e-12),
                    case.load_f(),
                )
                .unwrap();
                assert!(validate_prediction_case_coordinate(
                    &moved,
                    &table,
                    HeldOutSet::RefinedDrawn
                )
                .is_err());
                assert!(
                    validate_prediction_case_coordinate(case, &table, HeldOutSet::Quarter).is_err()
                );
            }
            for case in quarter
                .iter()
                .filter(|case| case.id().event() == event.id())
            {
                assert!(validate_prediction_case_coordinate(
                    case,
                    &table,
                    HeldOutSet::RefinedDrawn
                )
                .is_err());
            }
        }
        // Only the refined models (formats 6 and 7) predict the drawn set, and
        // they predict no other.
        for format in 1..=7 {
            for set in [
                HeldOutSet::Quarter,
                HeldOutSet::OuterTwelfths,
                HeldOutSet::UnevenCellCentres,
                HeldOutSet::UnevenLowerCellCentres,
                HeldOutSet::RefinedDrawn,
            ] {
                let refined = matches!(format, 6 | 7);
                if set == HeldOutSet::RefinedDrawn || refined {
                    assert_eq!(
                        predicts_held_out_set(format, set),
                        refined && set == HeldOutSet::RefinedDrawn,
                        "{format} {set:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn refined_axis_lengths_belong_only_to_the_refined_grid() {
        use super::axis_length_supported;
        for length in [16, 23, 25, 29] {
            assert!(axis_length_supported(
                length,
                CalibrationGrid::UnevenRefined
            ));
            assert!(!axis_length_supported(
                length,
                CalibrationGrid::UnevenFactorTwo
            ));
        }
        for length in [3, 7, 11, 12, 13, 15] {
            assert!(!axis_length_supported(
                length,
                CalibrationGrid::UnevenRefined
            ));
            assert!(axis_length_supported(
                length,
                CalibrationGrid::UnevenFactorTwo
            ));
        }
        let axis: Vec<f64> = (1..=16).map(f64::from).collect();
        assert!(super::validate_axis(&axis, "axis", CalibrationGrid::UnevenRefined).is_ok());
        assert!(super::validate_axis(&axis, "axis", CalibrationGrid::UnevenFactorTwo).is_err());
        assert!(super::locate_axis(&axis, 2.5, "axis").is_ok());
    }

    #[test]
    fn row_counts_take_two_bytes_only_on_the_refined_grid() {
        for (grid, rows, width) in [
            (CalibrationGrid::UnevenRefined, 464, 2),
            (CalibrationGrid::UnevenRefined, 368, 2),
            (CalibrationGrid::UnevenFactorTwo, 165, 1),
            (CalibrationGrid::UniformSixths7x7, 49, 1),
        ] {
            let mut bytes = Vec::new();
            write_row_count(&mut bytes, grid, rows).unwrap();
            assert_eq!(bytes.len(), width);
            let mut reader = Reader::new(&bytes);
            assert_eq!(read_row_count(&mut reader, grid).unwrap(), rows);
            reader.finish().unwrap();
        }
        assert!(write_row_count(&mut Vec::new(), CalibrationGrid::UnevenFactorTwo, 464).is_err());
        assert!(write_row_count(&mut Vec::new(), CalibrationGrid::UnevenRefined, 70_000).is_err());
    }

    #[test]
    fn uneven_tables_are_slew_major_with_per_cell_load_lengths() {
        let (uneven, _) = uneven_pair();
        let (refined, _) = refined_pair();
        for (inputs, event, cell, slews, loads) in [
            (&uneven, 0, Cell::Inv1, 11, 12),
            (&uneven, 10, Cell::Mux2_2, 11, 13),
            (&uneven, 34, Cell::Clkbuf16, 11, 15),
            (&refined, 0, Cell::Inv1, 16, 23),
            (&refined, 10, Cell::Mux2_2, 16, 25),
            (&refined, 34, Cell::Clkbuf16, 16, 29),
        ] {
            let all = events::cases(inputs, CaseKind::Calibration).unwrap();
            let event_cases = all
                .iter()
                .filter(|case| case.id().event().get() == event)
                .collect::<Vec<_>>();
            let (slew_axis_s, load_axis_f) =
                case_axes(&event_cases, inputs.calibration_grid(), cell);
            assert_eq!((slew_axis_s.len(), load_axis_f.len()), (slews, loads));
            let grid = [0.0, 1.0];
            let table = EventTable {
                event_id: event_cases[0].id().event(),
                time_grid_s: grid.to_vec(),
                slew_axis_s,
                load_axis_f,
                rows: event_cases
                    .iter()
                    .map(|case| flat_row(case, &grid, 1.0))
                    .collect(),
            };
            for slew in 0..slews {
                for load in 0..loads {
                    let row = table_row(&table, slew, load).unwrap();
                    assert_eq!(
                        (row.case_id.slew_index(), row.case_id.load_index()),
                        (slew as u8, load as u8)
                    );
                    let case = event_cases[slew * loads + load];
                    assert_eq!(table.slew_axis_s[slew], case.slew_s());
                    assert_eq!(table.load_axis_f[load], case.load_f());
                }
            }
            assert!(table_row(&table, slews, 0).is_err());
            assert!(table_row(&table, 0, loads).is_err());
        }
    }

    #[test]
    #[ignore = "builds and parses a complete 31,872-row model (about 11 GB of memory in release)"]
    fn complete_refined_model_round_trips_and_returns_stored_rows() {
        let (inputs, profile) = refined_pair();
        let record = record(&inputs, &profile);
        let bytes = serialize_record(&record).unwrap();
        let model =
            Model::parse(&bytes, &model_sha256(&bytes).unwrap(), &inputs, &profile).unwrap();
        assert_eq!(model.format_version(), 6);
        assert_eq!(serialize_record(&model.record).unwrap(), bytes);
        for case in events::cases(&inputs, CaseKind::Calibration).unwrap() {
            let prediction = model.predict(&case).unwrap();
            let expected = 1e-9
                * (1.0
                    + f64::from(case.id().slew_index()) * 100.0
                    + f64::from(case.id().load_index()));
            assert_eq!(prediction.endpoints().final_a(), expected);
        }
        assert!(model.endpoint_only_midpoint_diagnostic().is_err());
    }

    #[test]
    #[ignore = "builds and parses a complete 11,418-row model (about 4 GB of memory, 20 s in release)"]
    fn complete_uneven_model_round_trips_and_returns_stored_rows() {
        let (inputs, profile) = uneven_pair();
        let record = record(&inputs, &profile);
        let bytes = serialize_record(&record).unwrap();
        let model =
            Model::parse(&bytes, &model_sha256(&bytes).unwrap(), &inputs, &profile).unwrap();
        assert_eq!(model.format_version(), 5);
        assert_eq!(serialize_record(&model.record).unwrap(), bytes);
        for case in events::cases(&inputs, CaseKind::Calibration).unwrap() {
            let prediction = model.predict(&case).unwrap();
            let expected = 1e-9
                * (1.0
                    + f64::from(case.id().slew_index()) * 100.0
                    + f64::from(case.id().load_index()));
            assert_eq!(prediction.endpoints().final_a(), expected);
        }
        // No held-out set exists for this grid yet, and the square-grid
        // midpoint diagnostic does not apply.
        let held_out = &events::cases(&inputs, CaseKind::HeldOut).unwrap()[0];
        assert!(model.predict(held_out).is_err());
        assert!(model.endpoint_only_midpoint_diagnostic().is_err());
    }
}
