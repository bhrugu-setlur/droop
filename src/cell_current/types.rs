// Purpose: Defines validated cell-current records, identifiers, outcomes, and failure codes.

use super::{
    deck::CanonicalInvocation,
    trace::{NativeMaximumStepObservation, ParsedRawProof},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256 as DigestSha256};
use std::{
    fmt,
    path::{Component, Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Input(String),
    Case(String),
    Process(String),
    Trace(String),
    Numeric(String),
    Evidence(String),
    Approval(String),
}

impl Error {
    pub(crate) fn input(message: impl Into<String>) -> Self {
        Self::Input(message.into())
    }

    pub(crate) fn approval(message: impl Into<String>) -> Self {
        Self::Approval(message.into())
    }

    pub(crate) fn case(message: impl Into<String>) -> Self {
        Self::Case(message.into())
    }

    pub(crate) fn numeric(message: impl Into<String>) -> Self {
        Self::Numeric(message.into())
    }

    pub(crate) fn trace(message: impl Into<String>) -> Self {
        Self::Trace(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, message) = match self {
            Self::Input(message) => ("input", message),
            Self::Case(message) => ("case", message),
            Self::Process(message) => ("process", message),
            Self::Trace(message) => ("trace", message),
            Self::Numeric(message) => ("numeric", message),
            Self::Evidence(message) => ("evidence", message),
            Self::Approval(message) => ("approval", message),
        };
        write!(formatter, "{kind} error: {message}")
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cell {
    #[serde(rename = "sky130_fd_sc_hd__inv_1")]
    Inv1,
    #[serde(rename = "sky130_fd_sc_hd__nand2_1")]
    Nand2_1,
    #[serde(rename = "sky130_fd_sc_hd__mux2_2")]
    Mux2_2,
    #[serde(rename = "sky130_fd_sc_hd__clkbuf_16")]
    Clkbuf16,
    #[serde(rename = "sky130_fd_sc_hd__edfxtp_1")]
    Edfxtp1,
}

impl Cell {
    pub const ALL: [Self; 5] = [
        Self::Inv1,
        Self::Nand2_1,
        Self::Mux2_2,
        Self::Clkbuf16,
        Self::Edfxtp1,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inv1 => "sky130_fd_sc_hd__inv_1",
            Self::Nand2_1 => "sky130_fd_sc_hd__nand2_1",
            Self::Mux2_2 => "sky130_fd_sc_hd__mux2_2",
            Self::Clkbuf16 => "sky130_fd_sc_hd__clkbuf_16",
            Self::Edfxtp1 => "sky130_fd_sc_hd__edfxtp_1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellFunction {
    InverterNotA,
    Nand2NotAAndB,
    Mux2SelectA1WhenS,
    ClockBufferA,
    EnabledDffPosedgeClkWhenDe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pin {
    A,
    B,
    A0,
    A1,
    S,
    Clk,
    D,
    De,
}

impl Pin {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::A0 => "A0",
            Self::A1 => "A1",
            Self::S => "S",
            Self::Clk => "CLK",
            Self::D => "D",
            Self::De => "DE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bit {
    Low,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Rise,
    Fall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseKind {
    Calibration,
    HeldOut,
    CalibrationInitialControl,
    CalibrationFinalControl,
    HeldOutInitialControl,
    HeldOutFinalControl,
    /// Calibration-only design pilot at explicit coordinates off every grid.
    /// Never calibration or held-out evidence and never part of a model.
    Pilot,
    PilotInitialControl,
    PilotFinalControl,
}

impl CaseKind {
    /// Index bound for pilot coordinates; pilot cases come only from the
    /// fixed pilot lists, never from a calibration grid. The closer-load
    /// pilot's columns and load anchors reach 27.
    pub(crate) const PILOT_MAXIMUM_AXIS_LEN: usize = 32;

    pub(crate) const fn is_pilot(self) -> bool {
        matches!(
            self,
            Self::Pilot | Self::PilotInitialControl | Self::PilotFinalControl
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Process {
    #[serde(rename = "tt")]
    Typical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncludeKind {
    Include,
    Lib,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StoragePreparation {
    #[serde(rename = "r2_section_4")]
    R2Section4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Pass,
    Fail,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    Ready,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventId(u16);

impl EventId {
    pub fn try_new(value: u16) -> Result<Self> {
        if value < 84 {
            Ok(Self(value))
        } else {
            Err(Error::Case(format!("event id {value} is outside 0..84")))
        }
    }

    pub fn get(&self) -> u16 {
        self.0
    }
}

impl Serialize for EventId {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u16(self.0)
    }
}

impl<'de> Deserialize<'de> for EventId {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u16::deserialize(deserializer)?;
        Self::try_new(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    id: EventId,
    cell: Cell,
    changed: Pin,
    edge: Edge,
    before: Vec<(Pin, Bit)>,
    q_before: Option<Bit>,
}

impl Event {
    pub(crate) fn new(
        id: EventId,
        cell: Cell,
        changed: Pin,
        edge: Edge,
        before: Vec<(Pin, Bit)>,
        q_before: Option<Bit>,
    ) -> Result<Self> {
        if before.is_empty() {
            return Err(Error::input("event before values must not be empty"));
        }
        if before.len() > MAX_EVENT_PINS {
            return Err(Error::input("event before values exceed the input bound"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (pin, _) in &before {
            if !seen.insert(*pin) {
                return Err(Error::input("event before values repeat a pin"));
            }
        }
        Ok(Self {
            id,
            cell,
            changed,
            edge,
            before,
            q_before,
        })
    }

    pub fn id(&self) -> EventId {
        self.id
    }

    pub fn cell(&self) -> Cell {
        self.cell
    }

    pub fn changed(&self) -> Pin {
        self.changed
    }

    pub fn edge(&self) -> Edge {
        self.edge
    }

    pub fn before(&self) -> &[(Pin, Bit)] {
        &self.before
    }

    pub fn q_before(&self) -> Option<Bit> {
        self.q_before
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct CaseId {
    event: EventId,
    kind: CaseKind,
    slew_index: u8,
    load_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputMove {
    pin: Pin,
    at_s: f64,
    from: Bit,
    to: Bit,
}

impl InputMove {
    pub(crate) fn new(pin: Pin, at_s: f64, from: Bit, to: Bit) -> Result<Self> {
        validate_positive_finite(at_s, "input move at_s")?;
        if from == to {
            return Err(Error::case("input move must change the bit value"));
        }
        Ok(Self {
            pin,
            at_s,
            from,
            to,
        })
    }

    pub fn pin(&self) -> Pin {
        self.pin
    }

    pub fn at_s(&self) -> f64 {
        self.at_s
    }

    pub fn from(&self) -> Bit {
        self.from
    }

    pub fn to(&self) -> Bit {
        self.to
    }
}

/// Calibration slew/load grid, selected only by the exact input manifest.
/// Case indices are grid-relative: legacy index 1 and fine index 3 name the
/// same physical midpoint, so every consumer resolves IDs through the
/// manifest's canonical cases. Held-out coordinates never depend on the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CalibrationGrid {
    /// Original grid: each axis endpoint and its checked midpoint.
    Legacy3x3,
    /// Uniform sixths of each axis; retains every legacy coordinate.
    UniformSixths7x7,
    /// User-approved October 25, 2026 grid (full-calibration-sizing.md):
    /// factor-2 ladders from each axis minimum, then the uniform sixths above
    /// them. Not square: 11 slews, and 12, 13 or 15 loads by cell.
    UnevenFactorTwo,
    /// User-approved November 3, 2026 grid (uneven-grid-refined-plan.md): the
    /// uneven grid plus the geometric midpoint of each of its five factor-2
    /// slew cells and of every load cell. 16 slews, and 23, 25 or 29 loads.
    UnevenRefined,
}

impl CalibrationGrid {
    /// Largest axis of any grid (the refined grid's clock-buffer loads).
    pub(crate) const MAXIMUM_AXIS_LEN: usize = 29;
    pub(crate) const ALL: [Self; 4] = [
        Self::Legacy3x3,
        Self::UniformSixths7x7,
        Self::UnevenFactorTwo,
        Self::UnevenRefined,
    ];

    /// Slew and load point counts of one cell's axes. The uneven grid's
    /// counts follow from its rule and each cell's legal range; case
    /// generation checks the computed axes against them.
    pub(crate) const fn shape(self, cell: Cell) -> (usize, usize) {
        match self {
            Self::Legacy3x3 => (3, 3),
            Self::UniformSixths7x7 => (7, 7),
            Self::UnevenFactorTwo => (
                11,
                match cell {
                    Cell::Inv1 | Cell::Nand2_1 | Cell::Edfxtp1 => 12,
                    Cell::Mux2_2 => 13,
                    Cell::Clkbuf16 => 15,
                },
            ),
            Self::UnevenRefined => (
                16,
                match cell {
                    Cell::Inv1 | Cell::Nand2_1 | Cell::Edfxtp1 => 23,
                    Cell::Mux2_2 => 25,
                    Cell::Clkbuf16 => 29,
                },
            ),
        }
    }

    /// The common axis length of a square grid; `None` for the uneven grid.
    pub(crate) const fn square_axis_len(self) -> Option<usize> {
        match self {
            Self::Legacy3x3 => Some(3),
            Self::UniformSixths7x7 => Some(7),
            Self::UnevenFactorTwo | Self::UnevenRefined => None,
        }
    }

    pub(crate) const fn conditions_per_event(self, cell: Cell) -> usize {
        let (slews, loads) = self.shape(cell);
        slews * loads
    }

    /// Calibration conditions over the whole 84-event catalogue.
    pub(crate) fn calibration_conditions(self) -> usize {
        super::events::catalogue()
            .iter()
            .map(|event| self.conditions_per_event(event.cell()))
            .sum()
    }

    /// Every condition has three event and six control invocations
    /// (conditions x 9); tests check the named totals.
    pub(crate) const fn calibration_invocations(self) -> u64 {
        match self {
            Self::Legacy3x3 => CALIBRATION_MAX_CHILD_INVOCATIONS,
            Self::UniformSixths7x7 => FINE_GRID_CALIBRATION_MAX_CHILD_INVOCATIONS,
            Self::UnevenFactorTwo => UNEVEN_GRID_CALIBRATION_MAX_CHILD_INVOCATIONS,
            Self::UnevenRefined => UNEVEN_REFINED_CALIBRATION_MAX_CHILD_INVOCATIONS,
        }
    }

    pub(crate) fn from_calibration_invocation_count(count: usize) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|grid| grid.calibration_invocations() as usize == count)
    }
}

impl CaseId {
    pub fn try_new(event: EventId, kind: CaseKind, slew_index: u8, load_index: u8) -> Result<Self> {
        // The bound admits every supported grid; exact membership is checked
        // against the manifest's canonical inventory by each consumer.
        let maximum_index = match kind {
            CaseKind::Calibration
            | CaseKind::CalibrationInitialControl
            | CaseKind::CalibrationFinalControl => CalibrationGrid::MAXIMUM_AXIS_LEN as u8,
            CaseKind::HeldOut | CaseKind::HeldOutInitialControl | CaseKind::HeldOutFinalControl => {
                2
            }
            CaseKind::Pilot | CaseKind::PilotInitialControl | CaseKind::PilotFinalControl => {
                CaseKind::PILOT_MAXIMUM_AXIS_LEN as u8
            }
        };
        if slew_index >= maximum_index || load_index >= maximum_index {
            return Err(Error::case(format!(
                "case indices for {kind:?} must be below {maximum_index}"
            )));
        }
        Ok(Self {
            event,
            kind,
            slew_index,
            load_index,
        })
    }

    pub fn event(&self) -> EventId {
        self.event
    }

    pub fn kind(&self) -> CaseKind {
        self.kind
    }

    pub fn slew_index(&self) -> u8 {
        self.slew_index
    }

    pub fn load_index(&self) -> u8 {
        self.load_index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvocationPhase {
    Readiness,
    Calibration,
    Acceptance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct InvocationKey {
    phase: InvocationPhase,
    event: EventId,
    slew_index: u8,
    load_index: u8,
    kind: CaseKind,
    level: u8,
}

impl InvocationKey {
    pub(crate) fn try_new(
        phase: InvocationPhase,
        event: EventId,
        slew_index: u8,
        load_index: u8,
        kind: CaseKind,
        level: u8,
    ) -> Result<Self> {
        CaseId::try_new(event, kind, slew_index, load_index)?;
        if level > 2 {
            return Err(Error::case("invocation level must be one of 0, 1 or 2"));
        }
        let is_held_out = matches!(
            kind,
            CaseKind::HeldOut | CaseKind::HeldOutInitialControl | CaseKind::HeldOutFinalControl
        );
        if matches!(phase, InvocationPhase::Acceptance) != is_held_out
            || (kind.is_pilot() && phase != InvocationPhase::Calibration)
        {
            return Err(Error::case(
                "invocation case kind does not belong to its phase",
            ));
        }
        if matches!(phase, InvocationPhase::Readiness) && (slew_index != 1 || load_index != 1) {
            return Err(Error::case(
                "readiness invocations must use the calibration midpoint condition",
            ));
        }
        Ok(Self {
            phase,
            event,
            slew_index,
            load_index,
            kind,
            level,
        })
    }

    pub fn phase(&self) -> InvocationPhase {
        self.phase
    }

    pub fn event(&self) -> EventId {
        self.event
    }

    pub fn slew_index(&self) -> u8 {
        self.slew_index
    }

    pub fn load_index(&self) -> u8 {
        self.load_index
    }

    pub fn kind(&self) -> CaseKind {
        self.kind
    }

    pub fn level(&self) -> u8 {
        self.level
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationInventory {
    phase: InvocationPhase,
    keys: Vec<InvocationKey>,
}

impl InvocationInventory {
    pub(crate) fn try_new(phase: InvocationPhase, keys: Vec<InvocationKey>) -> Result<Self> {
        let count_matches = match phase {
            InvocationPhase::Readiness => keys.len() == READINESS_MAX_CHILD_INVOCATIONS as usize,
            // Either exact grid inventory; its ordered keys are checked separately.
            InvocationPhase::Calibration => {
                CalibrationGrid::from_calibration_invocation_count(keys.len()).is_some()
            }
            InvocationPhase::Acceptance => keys.len() == ACCEPTANCE_MAX_CHILD_INVOCATIONS as usize,
        };
        if !count_matches {
            let expected_count = match phase {
                InvocationPhase::Readiness => READINESS_MAX_CHILD_INVOCATIONS,
                InvocationPhase::Calibration => CALIBRATION_MAX_CHILD_INVOCATIONS,
                InvocationPhase::Acceptance => ACCEPTANCE_MAX_CHILD_INVOCATIONS,
            };
            return Err(Error::case(format!(
                "{phase:?} invocation inventory has {} keys; expected {expected_count}",
                keys.len()
            )));
        }
        if keys.iter().any(|key| key.phase != phase) {
            return Err(Error::case(
                "invocation inventory contains a key from another phase",
            ));
        }
        let mut unique = std::collections::BTreeSet::new();
        for key in &keys {
            if !unique.insert(*key) {
                return Err(Error::case("invocation inventory repeats a key"));
            }
        }
        Ok(Self { phase, keys })
    }

    pub fn phase(&self) -> InvocationPhase {
        self.phase
    }

    pub fn keys(&self) -> &[InvocationKey] {
        &self.keys
    }

    /// The calibration grid implied by an exact calibration inventory.
    pub(crate) fn calibration_grid(&self) -> Option<CalibrationGrid> {
        (self.phase == InvocationPhase::Calibration)
            .then(|| CalibrationGrid::from_calibration_invocation_count(self.keys.len()))
            .flatten()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    id: CaseId,
    slew_s: f64,
    load_f: f64,
}

impl Case {
    pub fn try_new(id: CaseId, slew_s: f64, load_f: f64) -> Result<Self> {
        validate_positive_finite(slew_s, "slew_s")?;
        validate_positive_finite(load_f, "load_f")?;
        Ok(Self { id, slew_s, load_f })
    }

    pub fn id(&self) -> &CaseId {
        &self.id
    }

    pub fn slew_s(&self) -> f64 {
        self.slew_s
    }

    pub fn load_f(&self) -> f64 {
        self.load_f
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    t_s: f64,
    value: f64,
}

impl Point {
    pub fn try_new(t_s: f64, value: f64) -> Result<Self> {
        validate_finite(t_s, "t_s")?;
        validate_finite(value, "value")?;
        Ok(Self { t_s, value })
    }

    pub fn t_s(&self) -> f64 {
        self.t_s
    }

    pub fn value(&self) -> f64 {
        self.value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    points: Vec<Point>,
}

impl Curve {
    pub fn new(points: Vec<Point>) -> Result<Self> {
        Self::try_new(points)
    }

    pub fn try_new(points: Vec<Point>) -> Result<Self> {
        if points.len() < 2 {
            return Err(Error::numeric("curve must contain at least two points"));
        }
        if points.len() > MAX_CURVE_POINTS {
            return Err(Error::numeric("curve exceeds the point bound"));
        }
        if points.windows(2).any(|pair| pair[0].t_s >= pair[1].t_s) {
            return Err(Error::numeric("curve times must be strictly increasing"));
        }
        Ok(Self { points })
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Construct a current representation with at most two ordered limits at
    /// an interior jump. Public voltage/raw constructors remain strictly timed.
    pub(crate) fn with_jumps(points: Vec<Point>) -> Result<Self> {
        if points.len() < 2
            || points.len() > MAX_CURVE_POINTS
            || points.windows(2).any(|p| p[0].t_s > p[1].t_s)
            || points.windows(3).any(|p| p[0].t_s == p[2].t_s)
            || points[0].t_s == points[1].t_s
            || points[points.len() - 2].t_s == points[points.len() - 1].t_s
        {
            return Err(Error::numeric("invalid one-sided current knot ordering"));
        }
        Ok(Self { points })
    }

    pub(crate) fn jump_times(&self) -> Vec<f64> {
        self.points
            .windows(2)
            .filter(|p| p[0].t_s == p[1].t_s)
            .map(|p| p[0].t_s)
            .collect()
    }

    /// Right-continuous value; integration uses the left limit at segment ends.
    pub fn value_at(&self, t_s: f64) -> Result<f64> {
        self.limit_at(t_s, false)
    }

    pub(crate) fn left_limit_at(&self, t_s: f64) -> Result<f64> {
        self.limit_at(t_s, true)
    }

    fn limit_at(&self, t_s: f64, left_limit: bool) -> Result<f64> {
        validate_finite(t_s, "t_s")?;
        if t_s < self.points[0].t_s || t_s > self.points[self.points.len() - 1].t_s {
            return Err(Error::numeric("curve does not cover t_s"));
        }
        let right = self.points.partition_point(|point| point.t_s <= t_s);
        if right > 0 && self.points[right - 1].t_s == t_s {
            let mut index = right - 1;
            if left_limit && index > 0 && self.points[index - 1].t_s == t_s {
                index -= 1;
            }
            return Ok(self.points[index].value);
        }
        interpolate(self.points[right - 1], self.points[right], t_s)
    }

    pub fn integral(&self, window: Window) -> Result<f64> {
        let first = self
            .points
            .first()
            .expect("validated curves always contain at least two points");
        let last = self
            .points
            .last()
            .expect("validated curves always contain at least two points");
        if window.start_s < first.t_s || window.end_s > last.t_s {
            return Err(Error::numeric("curve does not cover integration window"));
        }

        let mut integral = 0.0;
        for pair in self.points.windows(2) {
            let start_s = pair[0].t_s.max(window.start_s);
            let end_s = pair[1].t_s.min(window.end_s);
            if start_s >= end_s {
                continue;
            }

            let start_value = interpolate(pair[0], pair[1], start_s)?;
            let end_value = interpolate(pair[0], pair[1], end_s)?;
            let area = (start_value + end_value) * 0.5 * (end_s - start_s);
            validate_finite(area, "curve segment integral")?;
            integral += area;
            validate_finite(integral, "curve integral")?;
        }
        Ok(integral)
    }
}

fn interpolate(left: Point, right: Point, t_s: f64) -> Result<f64> {
    let fraction = (t_s - left.t_s) / (right.t_s - left.t_s);
    let value = left.value + (right.value - left.value) * fraction;
    validate_finite(value, "interpolated curve value")?;
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    start_s: f64,
    end_s: f64,
}

impl Window {
    pub fn try_new(start_s: f64, end_s: f64) -> Result<Self> {
        validate_finite(start_s, "start_s")?;
        validate_finite(end_s, "end_s")?;
        if start_s >= end_s {
            return Err(Error::numeric("window start_s must be before end_s"));
        }
        Ok(Self { start_s, end_s })
    }

    pub fn start_s(&self) -> f64 {
        self.start_s
    }

    pub fn end_s(&self) -> f64 {
        self.end_s
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Endpoints {
    initial_a: f64,
    final_a: f64,
}

impl Endpoints {
    pub fn try_new(initial_a: f64, final_a: f64) -> Result<Self> {
        validate_finite(initial_a, "initial_a")?;
        validate_finite(final_a, "final_a")?;
        Ok(Self { initial_a, final_a })
    }

    pub fn initial_a(&self) -> f64 {
        self.initial_a
    }

    pub fn final_a(&self) -> f64 {
        self.final_a
    }
}

pub(crate) const MAX_INPUT_BYTES: usize = 1024 * 1024;
pub(crate) const MAX_SOURCES: usize = 64;
pub(crate) const MAX_INCLUDE_RECIPE: usize = 64;
pub(crate) const MAX_INCLUDE_DEPENDENCIES: usize = 64;
pub(crate) const MAX_CELLS: usize = 5;
pub(crate) const MAX_PORTS: usize = 32;
pub(crate) const MAX_COMPATIBILITY_SETTINGS: usize = 32;
pub(crate) const MAX_EVENTS: usize = 84;
pub(crate) const MAX_EVENT_PINS: usize = 16;
pub(crate) const MAX_CURVE_POINTS: usize = 10_000_000;
/// The pilot's per-call raw limit, shared by its run limits and trace parser.
pub(crate) const PILOT_RAW_BYTE_CAP: usize = 48 * 1024 * 1024;
/// The settling probe's +48 ns window ends at a 67 ns stop time. The finest
/// level's 62.5 fs maximum step then gives about 1.12 million samples of six
/// vectors (about 54 MB); the r2-3 pilot measured 584,320 samples and
/// 28.0 MB at its 35 ns stop. Shared by the probe's run limits and parser.
pub(crate) const SETTLING_PROBE_RAW_BYTE_CAP: usize = 64 * 1024 * 1024;
pub(crate) const SETTLING_PROBE_MAXIMUM_SAMPLES: usize = 1_500_000;
pub(crate) const READINESS_MAX_CHILD_INVOCATIONS: u64 = 756;
pub(crate) const CALIBRATION_MAX_CHILD_INVOCATIONS: u64 = 6_804;
pub(crate) const FINE_GRID_CALIBRATION_MAX_CHILD_INVOCATIONS: u64 = 37_044;
/// 11,418 uneven-grid conditions x 9.
pub(crate) const UNEVEN_GRID_CALIBRATION_MAX_CHILD_INVOCATIONS: u64 = 102_762;
/// 31,872 refined-grid conditions x 9.
pub(crate) const UNEVEN_REFINED_CALIBRATION_MAX_CHILD_INVOCATIONS: u64 = 286_848;
pub(crate) const ACCEPTANCE_MAX_CHILD_INVOCATIONS: u64 = 3_024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct Sha256(String);

impl Sha256 {
    pub(crate) fn try_new(value: String, field: &str) -> Result<Self> {
        if value.len() != 64
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(Error::input(format!(
                "{field} must be 64 lowercase hexadecimal bytes"
            )));
        }
        Ok(Self(value))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A Git SHA-1 blob object identifier.  This is deliberately distinct from
/// [`Sha256`]: the former identifies the `blob <length>\0<bytes>` Git object,
/// while the latter hashes raw file bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitBlobOidSha1(String);

impl GitBlobOidSha1 {
    pub(crate) fn try_new(value: String, field: &str) -> Result<Self> {
        if value.len() != 40
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(Error::approval(format!(
                "{field} must be 40 lowercase hexadecimal bytes"
            )));
        }
        Ok(Self(value))
    }

    pub(crate) fn from_blob_bytes(bytes: &[u8]) -> Self {
        let header = format!("blob {}\0", bytes.len());
        let mut preimage = Vec::with_capacity(header.len() + bytes.len());
        preimage.extend_from_slice(header.as_bytes());
        preimage.extend_from_slice(bytes);
        let digest = sha1_digest(&preimage);
        Self(hex_lower(&digest))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The fixed R3 governance files are all regular, non-executable Git files.
/// Git records that state as mode `100644`, whose decimal representation is
/// 33188; it is not a host SHA-1 or an arbitrary Unix permission value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GitFileMode {
    RegularNonExecutable,
}

impl GitFileMode {
    pub(crate) fn try_new(value: u32, field: &str) -> Result<Self> {
        match value {
            33_188 => Ok(Self::RegularNonExecutable),
            _ => Err(Error::approval(format!(
                "{field} must be the fixed regular non-executable Git mode 33188"
            ))),
        }
    }

    pub(crate) fn as_u32(self) -> u32 {
        match self {
            Self::RegularNonExecutable => 33_188,
        }
    }
}

/// The fixed raw-byte identity of the R3 requirements document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R3SpecificationIdentity {
    relative_path: RelativePath,
    byte_len: u64,
    sha256: Sha256,
}

impl R3SpecificationIdentity {
    pub(crate) fn try_new(
        _loader_witness: &super::inputs::R3ApprovalLoaderWitness,
        relative_path: String,
        byte_len: u64,
        sha256: Sha256,
    ) -> Result<Self> {
        if byte_len == 0 || byte_len > 1024 * 1024 {
            return Err(Error::approval(
                "R3 specification identity byte_len must be positive and at most 1 MiB",
            ));
        }
        let relative_path = RelativePath::try_new(relative_path, "R3 specification identity path")
            .map_err(|error| Error::approval(error.to_string()))?;
        Ok(Self {
            relative_path,
            byte_len,
            sha256,
        })
    }

    pub(crate) fn relative_path(&self) -> &RelativePath {
        &self.relative_path
    }

    pub(crate) fn byte_len(&self) -> u64 {
        self.byte_len
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
}

/// A closed R3 binding for a tracked regular non-executable file.  The SHA-1
/// field identifies the Git blob object; the SHA-256 field is over raw bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrackedFileIdentity {
    relative_path: RelativePath,
    git_blob_oid_sha1: GitBlobOidSha1,
    file_mode: GitFileMode,
    byte_len: u64,
    sha256: Sha256,
}

impl TrackedFileIdentity {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        _loader_witness: &super::inputs::R3ApprovalLoaderWitness,
        relative_path: String,
        git_blob_oid_sha1: GitBlobOidSha1,
        file_mode: GitFileMode,
        byte_len: u64,
        sha256: Sha256,
        maximum_byte_len: u64,
        field: &str,
    ) -> Result<Self> {
        if byte_len == 0 || byte_len > maximum_byte_len {
            return Err(Error::approval(format!(
                "{field} byte_len must be positive and within its fixed byte cap"
            )));
        }
        let relative_path = RelativePath::try_new(relative_path, field)
            .map_err(|error| Error::approval(error.to_string()))?;
        Ok(Self {
            relative_path,
            git_blob_oid_sha1,
            file_mode,
            byte_len,
            sha256,
        })
    }

    pub(crate) fn relative_path(&self) -> &RelativePath {
        &self.relative_path
    }

    pub(crate) fn git_blob_oid_sha1(&self) -> &GitBlobOidSha1 {
        &self.git_blob_oid_sha1
    }

    pub(crate) fn file_mode(&self) -> GitFileMode {
        self.file_mode
    }

    pub(crate) fn byte_len(&self) -> u64 {
        self.byte_len
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
}

/// The tracked R2 manifest or profile identity, including the format version
/// read from that exact descriptor-opened JSON file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R2RuntimeInputIdentity {
    tracked_file: TrackedFileIdentity,
    format_version: u32,
}

impl R2RuntimeInputIdentity {
    pub(crate) fn try_new(
        _loader_witness: &super::inputs::R3ApprovalLoaderWitness,
        tracked_file: TrackedFileIdentity,
        format_version: u32,
    ) -> Result<Self> {
        if format_version == 0 {
            return Err(Error::approval(
                "R2 runtime input format_version must be a positive integer",
            ));
        }
        Ok(Self {
            tracked_file,
            format_version,
        })
    }

    pub(crate) fn tracked_file(&self) -> &TrackedFileIdentity {
        &self.tracked_file
    }

    pub(crate) fn format_version(&self) -> u32 {
        self.format_version
    }
}

/// The one fixed native-tool identity and six-string argv form approved by
/// R3.  Constructing this type does not open or execute the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R2NativeToolIdentity {
    absolute_path: String,
    executable_sha256: Sha256,
    version: String,
    build: String,
    argv: [String; 6],
}

impl R2NativeToolIdentity {
    pub(crate) fn try_new(
        _loader_witness: &super::inputs::R3ApprovalLoaderWitness,
        absolute_path: String,
        executable_sha256: Sha256,
        version: String,
        build: String,
        argv: [String; 6],
    ) -> Result<Self> {
        if !Path::new(&absolute_path).is_absolute()
            || absolute_path.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(Error::approval(
                "R2 native-tool absolute_path must be a non-control absolute path",
            ));
        }
        if version.is_empty()
            || build.is_empty()
            || argv.iter().any(|argument| {
                argument.is_empty() || argument.bytes().any(|byte| byte.is_ascii_control())
            })
        {
            return Err(Error::approval(
                "R2 native-tool identity contains an empty or control-character field",
            ));
        }
        Ok(Self {
            absolute_path,
            executable_sha256,
            version,
            build,
            argv,
        })
    }

    pub(crate) fn absolute_path(&self) -> &str {
        &self.absolute_path
    }

    pub(crate) fn executable_sha256(&self) -> &Sha256 {
        &self.executable_sha256
    }

    pub(crate) fn version(&self) -> &str {
        &self.version
    }

    pub(crate) fn build(&self) -> &str {
        &self.build
    }

    pub(crate) fn argv(&self) -> [&str; 6] {
        [
            self.argv[0].as_str(),
            self.argv[1].as_str(),
            self.argv[2].as_str(),
            self.argv[3].as_str(),
            self.argv[4].as_str(),
            self.argv[5].as_str(),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProceduralReviewerRole {
    ClaudeOpus,
    Codex,
    Gpt56Sol,
}

impl ProceduralReviewerRole {
    pub(crate) fn try_new(value: &str) -> Result<Self> {
        match value {
            "claude_opus" => Ok(Self::ClaudeOpus),
            "codex" => Ok(Self::Codex),
            "gpt_5_6_sol" => Ok(Self::Gpt56Sol),
            _ => Err(Error::approval(
                "R3 procedural reviewer role is outside the closed approved set",
            )),
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ClaudeOpus => "claude_opus",
            Self::Codex => "codex",
            Self::Gpt56Sol => "gpt_5_6_sol",
        }
    }
}

/// A procedural review is recorded by the approved file.  Its hash is an
/// identity claim, never a runtime authentication of the reviewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProceduralReview {
    reviewer_role: ProceduralReviewerRole,
    artifact_byte_len: u64,
    artifact_sha256: Sha256,
}

impl ProceduralReview {
    pub(crate) fn try_new(
        _loader_witness: &super::inputs::R3ApprovalLoaderWitness,
        reviewer_role: ProceduralReviewerRole,
        artifact_byte_len: u64,
        artifact_sha256: Sha256,
        verdict: &str,
    ) -> Result<Self> {
        if artifact_byte_len == 0 || artifact_byte_len > 1024 * 1024 {
            return Err(Error::approval(
                "R3 procedural review artifact_byte_len must be positive and at most 1 MiB",
            ));
        }
        if verdict != "approve" {
            return Err(Error::approval(
                "R3 procedural review verdict must be the fixed procedural approve value",
            ));
        }
        Ok(Self {
            reviewer_role,
            artifact_byte_len,
            artifact_sha256,
        })
    }

    pub(crate) fn reviewer_role(&self) -> ProceduralReviewerRole {
        self.reviewer_role
    }

    pub(crate) fn artifact_byte_len(&self) -> u64 {
        self.artifact_byte_len
    }

    pub(crate) fn artifact_sha256(&self) -> &Sha256 {
        &self.artifact_sha256
    }
}

/// The closed approval object used by the future R3 admission boundary.  It
/// intentionally has no self hash, caller-selected path/ref, or mutable
/// approval boolean.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R3RequirementsApproval {
    r3_specification: R3SpecificationIdentity,
    r2_native_recipe_specification: TrackedFileIdentity,
    r2_native_recipe_approval: TrackedFileIdentity,
    r2_input_manifest: R2RuntimeInputIdentity,
    r2_reference_profile: R2RuntimeInputIdentity,
    r2_native_tool: R2NativeToolIdentity,
    procedural_reviews: [ProceduralReview; 3],
}

impl R3RequirementsApproval {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        _loader_witness: &super::inputs::R3ApprovalLoaderWitness,
        r3_specification: R3SpecificationIdentity,
        r2_native_recipe_specification: TrackedFileIdentity,
        r2_native_recipe_approval: TrackedFileIdentity,
        r2_input_manifest: R2RuntimeInputIdentity,
        r2_reference_profile: R2RuntimeInputIdentity,
        r2_native_tool: R2NativeToolIdentity,
        procedural_reviews: [ProceduralReview; 3],
    ) -> Self {
        Self {
            r3_specification,
            r2_native_recipe_specification,
            r2_native_recipe_approval,
            r2_input_manifest,
            r2_reference_profile,
            r2_native_tool,
            procedural_reviews,
        }
    }

    pub(crate) fn r3_specification(&self) -> &R3SpecificationIdentity {
        &self.r3_specification
    }

    pub(crate) fn r2_native_recipe_specification(&self) -> &TrackedFileIdentity {
        &self.r2_native_recipe_specification
    }

    pub(crate) fn r2_native_recipe_approval(&self) -> &TrackedFileIdentity {
        &self.r2_native_recipe_approval
    }

    pub(crate) fn r2_input_manifest(&self) -> &R2RuntimeInputIdentity {
        &self.r2_input_manifest
    }

    pub(crate) fn r2_reference_profile(&self) -> &R2RuntimeInputIdentity {
        &self.r2_reference_profile
    }

    pub(crate) fn r2_native_tool(&self) -> &R2NativeToolIdentity {
        &self.r2_native_tool
    }

    pub(crate) fn procedural_reviews(&self) -> &[ProceduralReview; 3] {
        &self.procedural_reviews
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn sha1_digest(bytes: &[u8]) -> [u8; 20] {
    let bit_len = u64::try_from(bytes.len())
        .expect("supported process address spaces fit Git SHA-1 length encoding")
        .checked_mul(8)
        .expect("supported process address spaces fit Git SHA-1 bit length");
    let mut padded = Vec::with_capacity(bytes.len() + 72);
    padded.extend_from_slice(bytes);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut h0 = 0x6745_2301u32;
    let mut h1 = 0xefcd_ab89u32;
    let mut h2 = 0x98ba_dcfeu32;
    let mut h3 = 0x1032_5476u32;
    let mut h4 = 0xc3d2_e1f0u32;
    for chunk in padded.chunks_exact(64) {
        let mut words = [0u32; 80];
        for (index, word) in words[..16].iter_mut().enumerate() {
            let offset = index * 4;
            *word = u32::from_be_bytes([
                chunk[offset],
                chunk[offset + 1],
                chunk[offset + 2],
                chunk[offset + 3],
            ]);
        }
        for index in 16..80 {
            words[index] =
                (words[index - 3] ^ words[index - 8] ^ words[index - 14] ^ words[index - 16])
                    .rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (index, word) in words.iter().copied().enumerate() {
            let (function, constant) = match index {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let temporary = a
                .rotate_left(5)
                .wrapping_add(function)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temporary;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    let mut output = [0u8; 20];
    for (index, word) in [h0, h1, h2, h3, h4].iter().enumerate() {
        output[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    output
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RelativePath {
    value: String,
    path: PathBuf,
}

impl RelativePath {
    pub(crate) fn try_new(value: String, field: &str) -> Result<Self> {
        if value.is_empty()
            || value.len() > 240
            || value.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(Error::input(format!(
                "{field} must be a nonempty portable relative path"
            )));
        }
        if value.contains('\\') {
            return Err(Error::input(format!("{field} must use forward slashes")));
        }
        let segments = value.split('/').collect::<Vec<_>>();
        if segments
            .iter()
            .any(|segment| segment.is_empty() || *segment == ".")
        {
            return Err(Error::input(format!(
                "{field} must use canonical path spelling"
            )));
        }
        if segments.iter().any(|segment| {
            !segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        }) {
            return Err(Error::input(format!(
                "{field} must use safe portable path components"
            )));
        }
        let path = PathBuf::from(&value);
        if path.is_absolute()
            || path.components().any(|component| {
                matches!(
                    component,
                    Component::Prefix(_)
                        | Component::RootDir
                        | Component::CurDir
                        | Component::ParentDir
                )
            })
        {
            return Err(Error::input(format!("{field} must not escape its root")));
        }
        if path.components().count() == 0 {
            return Err(Error::input(format!("{field} must name a file")));
        }
        Ok(Self { value, path })
    }

    pub(crate) fn as_path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPath(RelativePath);

impl ReportPath {
    pub fn try_new(value: String) -> Result<Self> {
        Ok(Self(RelativePath::try_new(value, "report path")?))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn as_path(&self) -> &Path {
        self.0.as_path()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceEntry {
    relative_path: RelativePath,
    sha256: Sha256,
    upstream_url: String,
    upstream_commit: String,
    license: String,
    license_assumption: Option<LicenseAssumption>,
    include_dependencies: Vec<RelativePath>,
}

impl SourceEntry {
    pub(crate) fn new(
        relative_path: RelativePath,
        sha256: Sha256,
        upstream_url: String,
        upstream_commit: String,
        license: String,
        license_assumption: Option<LicenseAssumption>,
        include_dependencies: Vec<RelativePath>,
    ) -> Result<Self> {
        validate_https_url(&upstream_url, "source upstream_url")?;
        validate_text(&upstream_commit, "source upstream_commit", 160)?;
        validate_text(&license, "source license", 160)?;
        Ok(Self {
            relative_path,
            sha256,
            upstream_url,
            upstream_commit,
            license,
            license_assumption,
            include_dependencies,
        })
    }

    pub(crate) fn relative_path(&self) -> &RelativePath {
        &self.relative_path
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }

    pub(crate) fn upstream_commit(&self) -> &str {
        &self.upstream_commit
    }

    pub(crate) fn upstream_url(&self) -> &str {
        &self.upstream_url
    }

    pub(crate) fn license(&self) -> &str {
        &self.license
    }

    pub(crate) fn license_assumption(&self) -> Option<&LicenseAssumption> {
        self.license_assumption.as_ref()
    }

    pub(crate) fn include_dependencies(&self) -> &[RelativePath] {
        &self.include_dependencies
    }
}

/// The only non-upstream-proved license disposition admitted by the R2 native
/// recipe.  The source entry keeps `license: "unresolved"`; callers must carry
/// this separate typed basis rather than flattening it into a proved SPDX tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LicenseAssumptionBasis {
    UserAssumedWithUpstreamGeneralStatementExactBlobUnconfirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LicenseAssumptionScope {
    FiveCellCurrentValidationOnly,
}

/// Review-time state is deliberately closed.  A later operator observation is
/// separate attempt evidence and may not mutate a frozen manifest in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UpstreamIssueStatus {
    OpenNoReply,
    RepliedNonContradictory,
    Confirmed,
    Contradicted,
}

pub(crate) const R2_NATIVE_RECIPE_SPEC_SHA256: &str =
    "78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a";
pub(crate) const R2_NATIVE_RECIPE_APPROVAL_SHA256: &str =
    "46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd";

/// Decode a separately saved, bounded attempt-time upstream observation.
/// The CLI reads its bytes with a no-follow regular-file boundary before this
/// parser is reached; callers cannot supply an unchecked string tuple.
pub(crate) fn parse_native_attempt_issue_status(bytes: &[u8]) -> Result<NativeAttemptIssueStatus> {
    if bytes.len() > 64 * 1024 {
        return Err(Error::input(
            "attempt issue-status record exceeds the bounded byte limit",
        ));
    }
    let value: NativeAttemptIssueStatusDto = serde_json::from_slice(bytes)
        .map_err(|error| Error::input(format!("attempt issue-status JSON is invalid: {error}")))?;
    NativeAttemptIssueStatus::try_new(
        value.status,
        value.issue_identity,
        value.comment_identities,
        value.judgment_basis,
    )
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeAttemptIssueStatusDto {
    status: UpstreamIssueStatus,
    issue_identity: String,
    comment_identities: Vec<String>,
    judgment_basis: String,
}

/// The immutable, operator-recorded upstream observation used when a new R2
/// native attempt is admitted.  It is intentionally not part of the input
/// manifest: that manifest records the review-time snapshot, while this
/// value records one later read-only check without making a network request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NativeAttemptIssueStatus {
    status: UpstreamIssueStatus,
    issue_identity: String,
    comment_identities: Vec<String>,
    judgment_basis: String,
}

impl NativeAttemptIssueStatus {
    pub(crate) fn try_new(
        status: UpstreamIssueStatus,
        issue_identity: String,
        comment_identities: Vec<String>,
        judgment_basis: String,
    ) -> Result<Self> {
        validate_https_url(&issue_identity, "attempt issue identity")?;
        validate_text(&judgment_basis, "attempt issue judgment basis", 2_048)?;
        if judgment_basis.trim().is_empty() {
            return Err(Error::input(
                "attempt issue judgment basis must state the operator's basis",
            ));
        }
        if comment_identities.len() > 64 {
            return Err(Error::input(
                "attempt issue comment identities exceed the bounded record",
            ));
        }
        let expected_comment_prefix = format!("{issue_identity}#");
        let mut previous: Option<String> = None;
        for comment in &comment_identities {
            validate_https_url(comment, "attempt issue comment identity")?;
            if !comment.starts_with(&expected_comment_prefix) {
                return Err(Error::input(
                    "attempt issue comment identity is not anchored to its fetched issue",
                ));
            }
            if previous
                .as_deref()
                .is_some_and(|value| value >= comment.as_str())
            {
                return Err(Error::input(
                    "attempt issue comment identities must be unique and canonical-order",
                ));
            }
            previous = Some(comment.to_owned());
        }
        match status {
            UpstreamIssueStatus::OpenNoReply if !comment_identities.is_empty() => {
                return Err(Error::input(
                    "open_no_reply must not record a fetched comment identity",
                ));
            }
            UpstreamIssueStatus::OpenNoReply => {}
            UpstreamIssueStatus::RepliedNonContradictory
            | UpstreamIssueStatus::Confirmed
            | UpstreamIssueStatus::Contradicted
                if comment_identities.is_empty() =>
            {
                return Err(Error::input(
                    "a replied, confirmed, or contradicted status requires a fetched comment identity",
                ));
            }
            UpstreamIssueStatus::RepliedNonContradictory
            | UpstreamIssueStatus::Confirmed
            | UpstreamIssueStatus::Contradicted => {}
        }
        Ok(Self {
            status,
            issue_identity,
            comment_identities,
            judgment_basis,
        })
    }

    pub(crate) fn status(&self) -> UpstreamIssueStatus {
        self.status
    }

    pub(crate) fn issue_identity(&self) -> &str {
        &self.issue_identity
    }

    pub(crate) fn comment_identities(&self) -> &[String] {
        &self.comment_identities
    }

    pub(crate) fn judgment_basis(&self) -> &str {
        &self.judgment_basis
    }

    /// A contradiction is the only later issue state that stops native work.
    /// Other closed states retain the user's narrow, date-scoped assumption.
    pub(crate) fn permits_native_attempt(&self) -> bool {
        self.status != UpstreamIssueStatus::Contradicted
    }

    /// Bind a later observation to the specific issue named by the frozen
    /// R2 user assumption.  The review-time SHA field remains a historical
    /// snapshot and is deliberately not treated as a runtime network fact.
    pub(crate) fn validate_for_assumption(&self, assumption: &LicenseAssumption) -> Result<()> {
        if self.issue_identity != assumption.upstream_issue_url() {
            return Err(Error::input(
                "attempt issue identity does not match the frozen license-assumption issue",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ContradictoryUpstreamResponseAction {
    BlockFutureNativeWork,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LicenseAssumption {
    spdx_assumed: String,
    basis: LicenseAssumptionBasis,
    display: String,
    authorized_on: String,
    scope: LicenseAssumptionScope,
    upstream_redirect_comment_url: String,
    upstream_issue_url: String,
    upstream_issue_status_at_review: UpstreamIssueStatus,
    current_upstream_lib_sha256: Sha256,
    exact_blob_matches_current_upstream: bool,
    contradictory_upstream_response_action: ContradictoryUpstreamResponseAction,
}

/// The review-time code identity that a future R2 readiness record carries
/// before and after its bounded child work.  This type only accepts a clean
/// committed tree and explicitly reviewed non-build Graphify files.  Every
/// exception is a single canonical regular file plus its exact hash; a
/// directory, scratch path, cache entry, or glob cannot become an allowlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ReviewedNonBuildUntrackedFile {
    relative_path: String,
    sha256: Sha256,
}

impl ReviewedNonBuildUntrackedFile {
    pub(crate) fn try_new(relative_path: String, sha256: Sha256, field: &str) -> Result<Self> {
        Self::validate_relative_path(&relative_path, field)?;
        Ok(Self {
            relative_path,
            sha256,
        })
    }

    pub(crate) fn validate_relative_path(relative_path: &str, field: &str) -> Result<()> {
        let relative_path = RelativePath::try_new(relative_path.to_owned(), field)?;
        let components = relative_path
            .as_path()
            .components()
            .map(|component| match component {
                Component::Normal(value) => value.to_str(),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Error::input("reviewed non-build path is not valid UTF-8"))?;
        let allowed = match components.as_slice() {
            ["graphify-out", ".graphify_learning.json" | ".graphify_python" | ".vocab.txt"] => true,
            ["graphify-out", "memory", descendants @ ..]
            | ["graphify-out", "reflections", descendants @ ..] => !descendants.is_empty(),
            _ => false,
        };
        if !allowed {
            return Err(Error::input(
                "R2 reviewed non-build allowlist permits only exact Graphify files, never a directory, cache, scratch path, or source/build input",
            ));
        }
        Ok(())
    }

    pub(crate) fn relative_path(&self) -> &str {
        &self.relative_path
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NativeRecipeCodeIdentity {
    implementation_commit: String,
    measured_clean_head_before: String,
    measured_clean_head_after: String,
    reviewed_non_build_untracked_allowlist: Vec<ReviewedNonBuildUntrackedFile>,
}

impl NativeRecipeCodeIdentity {
    pub(crate) fn try_new(
        implementation_commit: String,
        measured_clean_head_before: String,
        measured_clean_head_after: String,
        tracked_changes_present: bool,
        reviewed_non_build_untracked_allowlist: Vec<ReviewedNonBuildUntrackedFile>,
    ) -> Result<Self> {
        for (field, value) in [
            ("implementation_commit", &implementation_commit),
            ("measured_clean_head_before", &measured_clean_head_before),
            ("measured_clean_head_after", &measured_clean_head_after),
        ] {
            validate_native_recipe_commit(value, field)?;
        }
        if implementation_commit != measured_clean_head_before
            || implementation_commit != measured_clean_head_after
        {
            return Err(Error::input(
                "R2 code identity requires the implementation commit and both measured clean HEAD values to match",
            ));
        }
        if tracked_changes_present {
            return Err(Error::input(
                "R2 code identity rejects a worktree with tracked changes",
            ));
        }
        if reviewed_non_build_untracked_allowlist.len() > 64 {
            return Err(Error::input(
                "R2 code identity untracked allowlist exceeds its bounded record",
            ));
        }
        let mut previous: Option<&str> = None;
        for file in &reviewed_non_build_untracked_allowlist {
            ReviewedNonBuildUntrackedFile::validate_relative_path(
                file.relative_path(),
                "R2 code identity reviewed non-build untracked path",
            )?;
            if previous.is_some_and(|value| value >= file.relative_path()) {
                return Err(Error::input(
                    "R2 code identity untracked-file allowlist must be unique and canonical-order",
                ));
            }
            previous = Some(file.relative_path());
        }
        Ok(Self {
            implementation_commit,
            measured_clean_head_before,
            measured_clean_head_after,
            reviewed_non_build_untracked_allowlist,
        })
    }

    pub(crate) fn implementation_commit(&self) -> &str {
        &self.implementation_commit
    }

    pub(crate) fn measured_clean_head_before(&self) -> &str {
        &self.measured_clean_head_before
    }

    pub(crate) fn measured_clean_head_after(&self) -> &str {
        &self.measured_clean_head_after
    }

    pub(crate) fn reviewed_non_build_untracked_allowlist(
        &self,
    ) -> &[ReviewedNonBuildUntrackedFile] {
        &self.reviewed_non_build_untracked_allowlist
    }
}

pub(crate) fn validate_native_recipe_commit(value: &str, field: &str) -> Result<()> {
    if value.len() != 40
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(Error::input(format!(
            "R2 code identity {field} must be 40 lowercase hexadecimal bytes"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NativeRecipeSourceIdentity {
    relative_path: String,
    sha256: Sha256,
    upstream_url: String,
    upstream_commit: String,
}

/// The exact, portable index of the eleven source files copied into one R2
/// run directory.  The separately reviewed Liberty file remains in the full
/// snapshot and source evidence, but is intentionally absent from this child
/// input tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StagedNativeSourceIndex {
    entries: Vec<StagedNativeSourceEntry>,
    sha256: Sha256,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StagedNativeSourceEntry {
    relative_path: String,
    sha256: Sha256,
}

impl StagedNativeSourceIndex {
    pub(crate) fn from_r2_manifest(inputs: &InputManifest) -> Result<Self> {
        if inputs.format_version() != 2 || inputs.native_input_recipe().is_none() {
            return Err(Error::input(
                "R2 staged source index requires the reviewed native input recipe",
            ));
        }
        let by_path = inputs
            .sources()
            .iter()
            .map(|source| (source.relative_path().as_str(), source))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut pending = inputs
            .include_recipe()
            .iter()
            .map(|entry| entry.relative_path().as_str().to_owned())
            .collect::<Vec<_>>();
        let mut selected = std::collections::BTreeSet::new();
        while let Some(path) = pending.pop() {
            if !selected.insert(path.clone()) {
                continue;
            }
            let source = by_path.get(path.as_str()).ok_or_else(|| {
                Error::input("R2 staged source index found an include outside the snapshot")
            })?;
            pending.extend(
                source
                    .include_dependencies()
                    .iter()
                    .map(|dependency| dependency.as_str().to_owned()),
            );
        }
        let mut entries = inputs
            .sources()
            .iter()
            .filter(|source| selected.contains(source.relative_path().as_str()))
            .map(|source| StagedNativeSourceEntry {
                relative_path: source.relative_path().as_str().to_owned(),
                sha256: source.sha256().clone(),
            })
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        if entries.len() != 11 {
            return Err(Error::input(
                "R2 staged source index must contain exactly eleven deck-reachable sources",
            ));
        }
        let mut digest = DigestSha256::new();
        digest.update(b"powerscope.cell_current.staged_native_sources.v1");
        for entry in &entries {
            hash_native_recipe_field(&mut digest, &entry.relative_path);
            hash_native_recipe_field(&mut digest, entry.sha256.as_str());
        }
        Ok(Self {
            entries,
            sha256: Sha256::try_new(
                format!("{:x}", digest.finalize()),
                "R2 staged native source index sha256",
            )?,
        })
    }

    pub(crate) fn entries(&self) -> &[StagedNativeSourceEntry] {
        &self.entries
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
}

impl StagedNativeSourceEntry {
    pub(crate) fn relative_path(&self) -> &str {
        &self.relative_path
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
}

/// R2 requires the two scoped diagnostics in every future native reference
/// deck.  Keeping this as a closed portable value prevents a later record
/// from implying that a different deck form had the same runtime proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NativeDiagnosticInheritance {
    RequiredInEveryLaterNativeReferenceDeck,
}

pub(crate) use super::review::NativeRecipeImplementationReview;

/// Static portable bindings for a later readiness package.  This deliberately
/// does not claim a native result: the code-review flag stays false until an
/// independent reviewed implementation record is supplied, per-call raw
/// diagnostic facts are added only by the future bounded runner, and the
/// staged-tree index is explicitly an expected recipe index rather than proof
/// that a child tree was created.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct NativeRecipeEvidenceBinding {
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    native_input_recipe_sha256: Sha256,
    ordered_include_recipe_sha256: Sha256,
    source_identities: Vec<NativeRecipeSourceIdentity>,
    license_assumption: LicenseAssumption,
    attempt_issue_status: NativeAttemptIssueStatus,
    expected_staged_tree_index: StagedNativeSourceIndex,
    executable_path: String,
    executable_sha256: Sha256,
    fixed_argv: [String; 5],
    diagnostic_inheritance: NativeDiagnosticInheritance,
    code_identity: NativeRecipeCodeIdentity,
    native_recipe_approved: bool,
    independent_code_review_sha256: Option<Sha256>,
    implementation_review: Option<NativeRecipeImplementationReview>,
}

impl NativeRecipeEvidenceBinding {
    #[allow(clippy::too_many_arguments)]
    fn try_new(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        attempt_issue_status: NativeAttemptIssueStatus,
        code_identity: NativeRecipeCodeIdentity,
        native_recipe_approved: bool,
        independent_code_review_sha256: Option<Sha256>,
        implementation_review: Option<NativeRecipeImplementationReview>,
    ) -> Result<Self> {
        if inputs.format_version() != 2 || inputs.native_input_recipe().is_none() {
            return Err(Error::input(
                "R2 native recipe evidence requires the reviewed schema-version-2 recipe",
            ));
        }
        profile.verify_inputs(inputs)?;
        let assumption = inputs.license_assumption().ok_or_else(|| {
            Error::input("R2 native recipe evidence requires the structured user assumption")
        })?;
        attempt_issue_status.validate_for_assumption(assumption)?;
        if !attempt_issue_status.permits_native_attempt() {
            return Err(Error::input(
                "a contradicted upstream issue status cannot produce R2 native recipe evidence",
            ));
        }
        if native_recipe_approved {
            let review_hash = independent_code_review_sha256.as_ref().ok_or_else(|| {
                Error::input(
                    "R2 native recipe evidence cannot claim approval without an independent code-review hash",
                )
            })?;
            let review = implementation_review.as_ref().ok_or_else(|| {
                Error::input(
                    "R2 native recipe evidence cannot claim approval without the complete independent implementation-review record",
                )
            })?;
            if review_hash != review.independent_code_review_sha256()
                || code_identity.implementation_commit() != review.implementation_commit()
                || code_identity.measured_clean_head_before() != review.implementation_commit()
                || code_identity.measured_clean_head_after() != review.implementation_commit()
                || code_identity.reviewed_non_build_untracked_allowlist()
                    != review.reviewed_non_build_untracked_allowlist()
            {
                return Err(Error::input(
                    "R2 native recipe evidence review record does not bind its exact clean code identity",
                ));
            }
        } else if independent_code_review_sha256.is_some() || implementation_review.is_some() {
            return Err(Error::input(
                "R2 native recipe evidence must not carry an implementation review while approval is false",
            ));
        }
        let source_identities = inputs
            .sources()
            .iter()
            .map(|source| NativeRecipeSourceIdentity {
                relative_path: source.relative_path().as_str().to_owned(),
                sha256: source.sha256().clone(),
                upstream_url: source.upstream_url().to_owned(),
                upstream_commit: source.upstream_commit().to_owned(),
            })
            .collect::<Vec<_>>();
        if source_identities.len() != 12 {
            return Err(Error::input(
                "R2 native recipe evidence requires all twelve reviewed source identities",
            ));
        }
        let expected_staged_tree_index = StagedNativeSourceIndex::from_r2_manifest(inputs)?;
        Ok(Self {
            input_manifest_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256: profile.profile_sha256().clone(),
            native_input_recipe_sha256: native_input_recipe_sha256(inputs)?,
            ordered_include_recipe_sha256: ordered_include_recipe_sha256(inputs)?,
            source_identities,
            license_assumption: assumption.clone(),
            attempt_issue_status,
            expected_staged_tree_index,
            executable_path: super::process::r2_executable_path(inputs).to_owned(),
            executable_sha256: inputs.ngspice().executable_sha256().clone(),
            fixed_argv: [
                "-n".to_owned(),
                "-D".to_owned(),
                "ngbehavior=hsa".to_owned(),
                "-b".to_owned(),
                "deck.cir".to_owned(),
            ],
            diagnostic_inheritance:
                NativeDiagnosticInheritance::RequiredInEveryLaterNativeReferenceDeck,
            code_identity,
            native_recipe_approved,
            independent_code_review_sha256,
            implementation_review,
        })
    }

    /// Construct the only production-capable R2 binding.  Approval is derived
    /// from the parsed independent-review record and the measured clean code
    /// identity; neither a command-line flag nor a fixture can assert it.
    pub(crate) fn try_new_reviewed(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        attempt_issue_status: NativeAttemptIssueStatus,
        code_identity: NativeRecipeCodeIdentity,
        review: NativeRecipeImplementationReview,
    ) -> Result<Self> {
        if code_identity.implementation_commit() != review.implementation_commit()
            || code_identity.measured_clean_head_before() != review.implementation_commit()
            || code_identity.measured_clean_head_after() != review.implementation_commit()
        {
            return Err(Error::input(
                "independent implementation review does not bind the measured clean implementation commit",
            ));
        }
        super::process::verify_r2_review_inputs(inputs, profile, &review)?;
        let independent_code_review_sha256 = review.independent_code_review_sha256().clone();
        Self::try_new(
            inputs,
            profile,
            attempt_issue_status,
            code_identity,
            true,
            Some(independent_code_review_sha256),
            Some(review),
        )
    }

    pub(crate) fn native_recipe_approved(&self) -> bool {
        self.native_recipe_approved
    }
}

fn native_input_recipe_sha256(inputs: &InputManifest) -> Result<Sha256> {
    let recipe = inputs
        .native_input_recipe()
        .ok_or_else(|| Error::input("R2 native recipe hash requires the reviewed native recipe"))?;
    let mut digest = DigestSha256::new();
    digest.update(b"powerscope.cell_current.native_input_recipe.v1");
    for value in [
        recipe.staged_source_root().as_str(),
        recipe.scale_option(),
        recipe.compatibility_command_line_key(),
        recipe.compatibility_command_line_value(),
        "direct_tt_corner_sources",
        "tt",
        recipe.model_selection_id(),
        recipe.liberty_corner(),
        "false",
    ] {
        hash_native_recipe_field(&mut digest, value);
    }
    Sha256::try_new(
        format!("{:x}", digest.finalize()),
        "R2 native input recipe sha256",
    )
}

fn ordered_include_recipe_sha256(inputs: &InputManifest) -> Result<Sha256> {
    let mut digest = DigestSha256::new();
    digest.update(b"powerscope.cell_current.ordered_include_recipe.v1");
    for entry in inputs.include_recipe() {
        hash_native_recipe_field(&mut digest, entry.relative_path().as_str());
        hash_native_recipe_field(
            &mut digest,
            match entry.directive() {
                IncludeKind::Include => "include",
                IncludeKind::Lib => "lib",
            },
        );
        hash_native_recipe_field(&mut digest, entry.section().unwrap_or(""));
    }
    Sha256::try_new(
        format!("{:x}", digest.finalize()),
        "R2 ordered include recipe sha256",
    )
}

fn hash_native_recipe_field(digest: &mut DigestSha256, value: &str) {
    digest.update(
        u64::try_from(value.len())
            .expect("bounded native recipe field fits u64")
            .to_be_bytes(),
    );
    digest.update(value.as_bytes());
}

impl LicenseAssumption {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        spdx_assumed: String,
        basis: LicenseAssumptionBasis,
        display: String,
        authorized_on: String,
        scope: LicenseAssumptionScope,
        upstream_redirect_comment_url: String,
        upstream_issue_url: String,
        upstream_issue_status_at_review: UpstreamIssueStatus,
        current_upstream_lib_sha256: Sha256,
        exact_blob_matches_current_upstream: bool,
        contradictory_upstream_response_action: ContradictoryUpstreamResponseAction,
    ) -> Result<Self> {
        validate_text(&spdx_assumed, "license_assumption.spdx_assumed", 160)?;
        validate_text(&display, "license_assumption.display", 160)?;
        validate_text(&authorized_on, "license_assumption.authorized_on", 32)?;
        validate_https_url(
            &upstream_redirect_comment_url,
            "license_assumption.upstream_redirect_comment_url",
        )?;
        validate_https_url(&upstream_issue_url, "license_assumption.upstream_issue_url")?;
        Ok(Self {
            spdx_assumed,
            basis,
            display,
            authorized_on,
            scope,
            upstream_redirect_comment_url,
            upstream_issue_url,
            upstream_issue_status_at_review,
            current_upstream_lib_sha256,
            exact_blob_matches_current_upstream,
            contradictory_upstream_response_action,
        })
    }

    pub(crate) fn spdx_assumed(&self) -> &str {
        &self.spdx_assumed
    }

    pub(crate) fn basis(&self) -> LicenseAssumptionBasis {
        self.basis
    }

    pub(crate) fn display(&self) -> &str {
        &self.display
    }

    pub(crate) fn authorized_on(&self) -> &str {
        &self.authorized_on
    }

    pub(crate) fn scope(&self) -> LicenseAssumptionScope {
        self.scope
    }

    pub(crate) fn upstream_redirect_comment_url(&self) -> &str {
        &self.upstream_redirect_comment_url
    }

    pub(crate) fn upstream_issue_url(&self) -> &str {
        &self.upstream_issue_url
    }

    pub(crate) fn upstream_issue_status_at_review(&self) -> UpstreamIssueStatus {
        self.upstream_issue_status_at_review
    }

    pub(crate) fn current_upstream_lib_sha256(&self) -> &Sha256 {
        &self.current_upstream_lib_sha256
    }

    pub(crate) fn exact_blob_matches_current_upstream(&self) -> bool {
        self.exact_blob_matches_current_upstream
    }

    pub(crate) fn contradictory_upstream_response_action(
        &self,
    ) -> ContradictoryUpstreamResponseAction {
        self.contradictory_upstream_response_action
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NativeModelSelectionKind {
    DirectTtCornerSources,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeInputRecipe {
    staged_source_root: RelativePath,
    scale_option: String,
    compatibility_command_line_key: String,
    compatibility_command_line_value: String,
    model_selection_kind: NativeModelSelectionKind,
    model_selection_process: Process,
    model_selection_id: String,
    liberty_corner: String,
    adapter_required: bool,
}

impl NativeInputRecipe {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        staged_source_root: RelativePath,
        scale_option: String,
        compatibility_command_line_key: String,
        compatibility_command_line_value: String,
        model_selection_kind: NativeModelSelectionKind,
        model_selection_process: Process,
        model_selection_id: String,
        liberty_corner: String,
        adapter_required: bool,
    ) -> Result<Self> {
        validate_text(&scale_option, "native_input_recipe.scale_option", 160)?;
        validate_identifier(
            &compatibility_command_line_key,
            "native_input_recipe compatibility command-line key",
        )?;
        validate_text(
            &compatibility_command_line_value,
            "native_input_recipe compatibility command-line value",
            160,
        )?;
        validate_identifier(
            &model_selection_id,
            "native_input_recipe model-selection id",
        )?;
        validate_text(&liberty_corner, "native_input_recipe.liberty_corner", 80)?;
        Ok(Self {
            staged_source_root,
            scale_option,
            compatibility_command_line_key,
            compatibility_command_line_value,
            model_selection_kind,
            model_selection_process,
            model_selection_id,
            liberty_corner,
            adapter_required,
        })
    }

    pub(crate) fn staged_source_root(&self) -> &RelativePath {
        &self.staged_source_root
    }

    pub(crate) fn scale_option(&self) -> &str {
        &self.scale_option
    }

    pub(crate) fn compatibility_command_line_key(&self) -> &str {
        &self.compatibility_command_line_key
    }

    pub(crate) fn compatibility_command_line_value(&self) -> &str {
        &self.compatibility_command_line_value
    }

    pub(crate) fn model_selection_kind(&self) -> NativeModelSelectionKind {
        self.model_selection_kind
    }

    pub(crate) fn model_selection_process(&self) -> Process {
        self.model_selection_process
    }

    pub(crate) fn model_selection_id(&self) -> &str {
        &self.model_selection_id
    }

    pub(crate) fn liberty_corner(&self) -> &str {
        &self.liberty_corner
    }

    pub(crate) fn adapter_required(&self) -> bool {
        self.adapter_required
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IncludeRecipeEntry {
    relative_path: RelativePath,
    directive: IncludeKind,
    section: Option<String>,
}

impl IncludeRecipeEntry {
    pub(crate) fn new(
        relative_path: RelativePath,
        directive: IncludeKind,
        section: Option<String>,
        tt_section: &str,
    ) -> Result<Self> {
        match (directive, section.as_deref()) {
            (IncludeKind::Include, None) => {}
            (IncludeKind::Include, Some(_)) => {
                return Err(Error::input(
                    ".include recipe entries must not name a section",
                ));
            }
            (IncludeKind::Lib, Some(section)) if section == tt_section => {}
            (IncludeKind::Lib, Some(_)) => {
                return Err(Error::input(".lib recipe entries must use the TT section"));
            }
            (IncludeKind::Lib, None) => {
                return Err(Error::input(".lib recipe entries must name the TT section"));
            }
        }
        Ok(Self {
            relative_path,
            directive,
            section,
        })
    }

    pub(crate) fn relative_path(&self) -> &RelativePath {
        &self.relative_path
    }

    pub(crate) fn directive(&self) -> IncludeKind {
        self.directive
    }

    pub(crate) fn section(&self) -> Option<&str> {
        self.section.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceCoordinate {
    relative_path: RelativePath,
    line: u32,
    column: u32,
}

impl SourceCoordinate {
    pub(crate) fn new(relative_path: RelativePath, line: u32, column: u32) -> Result<Self> {
        if line == 0 || column == 0 {
            return Err(Error::input("source coordinates are one-based"));
        }
        Ok(Self {
            relative_path,
            line,
            column,
        })
    }

    pub(crate) fn relative_path(&self) -> &RelativePath {
        &self.relative_path
    }

    pub(crate) fn line(&self) -> u32 {
        self.line
    }

    pub(crate) fn column(&self) -> u32 {
        self.column
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Units {
    time: UnitEvidence,
    current: UnitEvidence,
    voltage: UnitEvidence,
    capacitance: UnitEvidence,
}

impl Units {
    pub(crate) fn new(dto: dto::UnitsDto) -> Result<Self> {
        Ok(Self {
            time: UnitEvidence::new(dto.time, "units.time", TIME_UNITS)?,
            current: UnitEvidence::new(dto.current, "units.current", CURRENT_UNITS)?,
            voltage: UnitEvidence::new(dto.voltage, "units.voltage", VOLTAGE_UNITS)?,
            capacitance: UnitEvidence::new(
                dto.capacitance,
                "units.capacitance",
                CAPACITANCE_UNITS,
            )?,
        })
    }
}

const TIME_UNITS: &[(&str, f64)] = &[
    ("s", 1.0),
    ("ms", 1e-3),
    ("us", 1e-6),
    ("ns", 1e-9),
    ("ps", 1e-12),
];
const CURRENT_UNITS: &[(&str, f64)] = &[("a", 1.0), ("ma", 1e-3), ("ua", 1e-6), ("na", 1e-9)];
const VOLTAGE_UNITS: &[(&str, f64)] = &[("v", 1.0), ("mv", 1e-3)];
const CAPACITANCE_UNITS: &[(&str, f64)] = &[
    ("f", 1.0),
    ("mf", 1e-3),
    ("uf", 1e-6),
    ("nf", 1e-9),
    ("pf", 1e-12),
    ("ff", 1e-15),
];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnitEvidence {
    original_unit: String,
    si_scale: f64,
}

impl UnitEvidence {
    fn new(dto: dto::UnitEvidenceDto, field: &str, allowed: &[(&str, f64)]) -> Result<Self> {
        validate_text(&dto.original_unit, &format!("{field}.original_unit"), 16)?;
        validate_positive_finite(dto.si_scale, &format!("{field}.si_scale"))?;
        if allowed
            .iter()
            .any(|(unit, scale)| *unit == dto.original_unit && *scale == dto.si_scale)
        {
            Ok(Self {
                original_unit: dto.original_unit,
                si_scale: dto.si_scale,
            })
        } else {
            Err(Error::input(format!(
                "{field} has an unsupported original unit or SI scale"
            )))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SlewThresholds {
    low_fraction: f64,
    high_fraction: f64,
}

impl SlewThresholds {
    pub(crate) fn new(dto: dto::SlewThresholdsDto, field: &str) -> Result<Self> {
        validate_fraction(dto.low_fraction, &format!("{field}.low_fraction"))?;
        validate_fraction(dto.high_fraction, &format!("{field}.high_fraction"))?;
        if dto.low_fraction >= dto.high_fraction {
            return Err(Error::input(format!("{field} must increase")));
        }
        Ok(Self {
            low_fraction: dto.low_fraction,
            high_fraction: dto.high_fraction,
        })
    }

    pub(crate) fn low_fraction(&self) -> f64 {
        self.low_fraction
    }

    pub(crate) fn high_fraction(&self) -> f64 {
        self.high_fraction
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SlewRange {
    minimum_s: f64,
    maximum_s: f64,
}

impl SlewRange {
    pub(crate) fn new(dto: dto::SlewRangeDto) -> Result<Self> {
        validate_range(dto.minimum_s, dto.maximum_s, "legal_slew", "s")?;
        Ok(Self {
            minimum_s: dto.minimum_s,
            maximum_s: dto.maximum_s,
        })
    }

    pub(crate) fn minimum_s(&self) -> f64 {
        self.minimum_s
    }

    pub(crate) fn maximum_s(&self) -> f64 {
        self.maximum_s
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LoadRange {
    minimum_f: f64,
    maximum_f: f64,
}

impl LoadRange {
    pub(crate) fn new(dto: dto::LoadRangeDto) -> Result<Self> {
        validate_range(dto.minimum_f, dto.maximum_f, "legal_load", "f")?;
        Ok(Self {
            minimum_f: dto.minimum_f,
            maximum_f: dto.maximum_f,
        })
    }

    pub(crate) fn minimum_f(&self) -> f64 {
        self.minimum_f
    }

    pub(crate) fn maximum_f(&self) -> f64 {
        self.maximum_f
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CellMetadata {
    cell: Cell,
    subcircuit: String,
    port_order: Vec<String>,
    function: CellFunction,
    metadata_coordinates: MetadataCoordinates,
    supply_v: f64,
    temperature_c: f64,
    process: Process,
    units: Units,
    rise_slew_thresholds: SlewThresholds,
    fall_slew_thresholds: SlewThresholds,
    legal_slew: SlewRange,
    legal_load: LoadRange,
}

impl CellMetadata {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        cell: Cell,
        subcircuit: String,
        port_order: Vec<String>,
        function: CellFunction,
        metadata_coordinates: MetadataCoordinates,
        supply_v: f64,
        temperature_c: f64,
        process: Process,
        units: Units,
        rise_slew_thresholds: SlewThresholds,
        fall_slew_thresholds: SlewThresholds,
        legal_slew: SlewRange,
        legal_load: LoadRange,
    ) -> Result<Self> {
        if subcircuit != cell.as_str() {
            return Err(Error::input(
                "cell subcircuit must match its exact cell variant",
            ));
        }
        if port_order.is_empty() || port_order.len() > MAX_PORTS {
            return Err(Error::input(
                "cell port_order is empty or exceeds the input bound",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for port in &port_order {
            validate_identifier(port, "cell port")?;
            if !seen.insert(port) {
                return Err(Error::input("cell port_order repeats a port"));
            }
        }
        let expected_ports = expected_ports(cell)
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        let actual_ports = port_order
            .iter()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>();
        if actual_ports != expected_ports {
            return Err(Error::input(
                "cell port_order has the wrong required pin set",
            ));
        }
        if function != expected_function(cell) {
            return Err(Error::input(
                "cell function does not match its exact cell variant",
            ));
        }
        if supply_v != 1.8 || temperature_c != 25.0 || process != Process::Typical {
            return Err(Error::input(
                "cell metadata must use the TT 1.8 V, 25 C operating point",
            ));
        }
        Ok(Self {
            cell,
            subcircuit,
            port_order,
            function,
            metadata_coordinates,
            supply_v,
            temperature_c,
            process,
            units,
            rise_slew_thresholds,
            fall_slew_thresholds,
            legal_slew,
            legal_load,
        })
    }

    pub(crate) fn subcircuit(&self) -> &str {
        &self.subcircuit
    }

    pub(crate) fn cell(&self) -> Cell {
        self.cell
    }

    pub(crate) fn port_order(&self) -> &[String] {
        &self.port_order
    }

    pub(crate) fn supply_v(&self) -> f64 {
        self.supply_v
    }

    pub(crate) fn temperature_c(&self) -> f64 {
        self.temperature_c
    }

    pub(crate) fn rise_slew_thresholds(&self) -> SlewThresholds {
        self.rise_slew_thresholds
    }

    pub(crate) fn fall_slew_thresholds(&self) -> SlewThresholds {
        self.fall_slew_thresholds
    }

    pub(crate) fn metadata_coordinates(&self) -> &MetadataCoordinates {
        &self.metadata_coordinates
    }

    pub(crate) fn legal_slew(&self) -> SlewRange {
        self.legal_slew
    }

    pub(crate) fn legal_load(&self) -> LoadRange {
        self.legal_load
    }
}

fn expected_ports(cell: Cell) -> &'static [&'static str] {
    match cell {
        Cell::Inv1 => &["A", "VGND", "VNB", "VPB", "VPWR", "Y"],
        Cell::Nand2_1 => &["A", "B", "VGND", "VNB", "VPB", "VPWR", "Y"],
        Cell::Mux2_2 => &["A0", "A1", "S", "VGND", "VNB", "VPB", "VPWR", "X"],
        Cell::Clkbuf16 => &["A", "VGND", "VNB", "VPB", "VPWR", "X"],
        Cell::Edfxtp1 => &["CLK", "D", "DE", "VGND", "VNB", "VPB", "VPWR", "Q"],
    }
}

fn expected_function(cell: Cell) -> CellFunction {
    match cell {
        Cell::Inv1 => CellFunction::InverterNotA,
        Cell::Nand2_1 => CellFunction::Nand2NotAAndB,
        Cell::Mux2_2 => CellFunction::Mux2SelectA1WhenS,
        Cell::Clkbuf16 => CellFunction::ClockBufferA,
        Cell::Edfxtp1 => CellFunction::EnabledDffPosedgeClkWhenDe,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MetadataCoordinates {
    subcircuit: SourceCoordinate,
    port_order: SourceCoordinate,
    function: SourceCoordinate,
    supply_v: SourceCoordinate,
    temperature_c: SourceCoordinate,
    process: SourceCoordinate,
    time_unit: SourceCoordinate,
    current_unit: SourceCoordinate,
    voltage_unit: SourceCoordinate,
    capacitance_unit: SourceCoordinate,
    rise_slew_low_fraction: SourceCoordinate,
    rise_slew_high_fraction: SourceCoordinate,
    fall_slew_low_fraction: SourceCoordinate,
    fall_slew_high_fraction: SourceCoordinate,
    legal_slew_minimum_s: SourceCoordinate,
    legal_slew_maximum_s: SourceCoordinate,
    legal_load_minimum_f: SourceCoordinate,
    legal_load_maximum_f: SourceCoordinate,
}

impl MetadataCoordinates {
    pub(crate) fn new(dto: dto::MetadataCoordinatesDto) -> Result<Self> {
        Ok(Self {
            subcircuit: coordinate(dto.subcircuit)?,
            port_order: coordinate(dto.port_order)?,
            function: coordinate(dto.function)?,
            supply_v: coordinate(dto.supply_v)?,
            temperature_c: coordinate(dto.temperature_c)?,
            process: coordinate(dto.process)?,
            time_unit: coordinate(dto.time_unit)?,
            current_unit: coordinate(dto.current_unit)?,
            voltage_unit: coordinate(dto.voltage_unit)?,
            capacitance_unit: coordinate(dto.capacitance_unit)?,
            rise_slew_low_fraction: coordinate(dto.rise_slew_low_fraction)?,
            rise_slew_high_fraction: coordinate(dto.rise_slew_high_fraction)?,
            fall_slew_low_fraction: coordinate(dto.fall_slew_low_fraction)?,
            fall_slew_high_fraction: coordinate(dto.fall_slew_high_fraction)?,
            legal_slew_minimum_s: coordinate(dto.legal_slew_minimum_s)?,
            legal_slew_maximum_s: coordinate(dto.legal_slew_maximum_s)?,
            legal_load_minimum_f: coordinate(dto.legal_load_minimum_f)?,
            legal_load_maximum_f: coordinate(dto.legal_load_maximum_f)?,
        })
    }

    pub(crate) fn sources(&self) -> [&SourceCoordinate; 18] {
        [
            &self.subcircuit,
            &self.port_order,
            &self.function,
            &self.supply_v,
            &self.temperature_c,
            &self.process,
            &self.time_unit,
            &self.current_unit,
            &self.voltage_unit,
            &self.capacitance_unit,
            &self.rise_slew_low_fraction,
            &self.rise_slew_high_fraction,
            &self.fall_slew_low_fraction,
            &self.fall_slew_high_fraction,
            &self.legal_slew_minimum_s,
            &self.legal_slew_maximum_s,
            &self.legal_load_minimum_f,
            &self.legal_load_maximum_f,
        ]
    }

    pub(crate) fn subcircuit(&self) -> &SourceCoordinate {
        &self.subcircuit
    }
}

fn coordinate(dto: dto::SourceCoordinateDto) -> Result<SourceCoordinate> {
    SourceCoordinate::new(
        RelativePath::try_new(dto.relative_path, "metadata coordinate relative_path")?,
        dto.line,
        dto.column,
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct CompatibilitySetting {
    key: String,
    value: String,
}

impl CompatibilitySetting {
    pub(crate) fn new(key: String, value: String) -> Result<Self> {
        validate_identifier(&key, "ngspice compatibility key")?;
        validate_text(&value, "ngspice compatibility value", 256)?;
        Ok(Self { key, value })
    }

    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    pub(crate) fn value(&self) -> &str {
        &self.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ngspice {
    executable_sha256: Sha256,
    version: String,
    build: String,
    compatibility_settings: Vec<CompatibilitySetting>,
}

impl Ngspice {
    pub(crate) fn new(
        executable_sha256: Sha256,
        version: String,
        build: String,
        compatibility_settings: Vec<CompatibilitySetting>,
    ) -> Result<Self> {
        validate_text(&version, "ngspice version", 128)?;
        validate_text(&build, "ngspice build", 256)?;
        if compatibility_settings.is_empty()
            || compatibility_settings.len() > MAX_COMPATIBILITY_SETTINGS
        {
            return Err(Error::input(
                "ngspice compatibility_settings are empty or exceed the input bound",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for setting in &compatibility_settings {
            if !seen.insert(&setting.key) {
                return Err(Error::input("ngspice compatibility_settings repeat a key"));
            }
        }
        Ok(Self {
            executable_sha256,
            version,
            build,
            compatibility_settings,
        })
    }

    pub(crate) fn version(&self) -> &str {
        &self.version
    }

    pub(crate) fn executable_sha256(&self) -> &Sha256 {
        &self.executable_sha256
    }

    pub(crate) fn build(&self) -> &str {
        &self.build
    }

    pub(crate) fn compatibility_settings(&self) -> &[CompatibilitySetting] {
        &self.compatibility_settings
    }
}

/// Closed R3 failure stages.  These names are durable wire values, not free
/// text recovered from an error after the fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum R3ReadinessFailureStage {
    Admission,
    Reservation,
    PreChild,
    Child,
    PostChild,
    Artifact,
    Checkpoint,
    Summary,
    Recovery,
}

/// The union of the existing R2 readiness codes and the R3-only codes named
/// by the reviewed requirements.  It has no catch-all or string variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum R3ReadinessFailureCode {
    #[serde(rename = "staging")]
    Staging,
    #[serde(rename = "deck")]
    Deck,
    #[serde(rename = "process")]
    Process,
    #[serde(rename = "diagnostic")]
    Diagnostic,
    #[serde(rename = "repeated_native_time")]
    RepeatedNativeTime,
    #[serde(rename = "maximum_step_gap_exceeded")]
    MaximumStepGapExceeded,
    #[serde(rename = "trace")]
    Trace,
    #[serde(rename = "artifact")]
    Artifact,
    #[serde(rename = "cleanup")]
    Cleanup,
    #[serde(rename = "resource")]
    Resource,
    #[serde(rename = "identity")]
    Identity,
    R3RequirementsApprovalMismatch,
    R2GoverningDocumentIdentityMismatch,
    R2RuntimeInputIdentityMismatch,
    R2ManifestReadinessLimitMismatch,
    R2NativeExecutableIdentityMismatch,
    NativeSourceProvisioningMismatch,
    NativeSourceCandidateRootMismatch,
    NativeSourceProvisionedRootMismatch,
    NativeSourceSnapshotMismatch,
    UnsupportedHTreeEntryMode,
    UnsupportedGTreeEntryMode,
    GitHistoryRewriteMetadata,
    GitExecutableIdentityMismatch,
    GitAdmissionProcessFailure,
    GitAdmissionOutputMismatch,
    UnreviewedBuildInput,
    HTrackedPrivateExclusionPath,
    CleanTreeIdentityMismatch,
    RecheckWorkloadIdentityMismatch,
    ParserTimingMaximumSetMismatch,
    RecheckFeasibilityUnproved,
    FreshCargoBuildRootMismatch,
    StaleAttemptRootPrecondition,
    GraphifyPostRefreshCleanupMismatch,
    IgnoredGroupPathForceAddMismatch,
    PublicReportCrossDeviceMismatch,
    SentinelParentLifecycleMismatch,
    AttemptReservationIndeterminate,
    RetainedGovernanceArtifactIndeterminate,
    TransientStageIdentityMismatch,
    TransientStageRecheckMismatch,
    TransientStageCleanupMismatch,
    TransientStageRecoveryMismatch,
    ChildEnvironmentIdentityMismatch,
    ChildEnvironmentHardBoundaryMismatch,
    ChildEnvironmentCleanupMismatch,
    ChildEnvironmentRecoveryMismatch,
    SandboxExecutableIdentityMismatch,
    SandboxProfileIdentityMismatch,
    SandboxAllowedStageParameterMismatch,
    SandboxFdInheritanceMismatch,
    SandboxHostIdentityMismatch,
    SandboxDeprecationObservationMismatch,
    SandboxBoundaryPolicyIdentityMismatch,
    SandboxWrapperLaunchMismatch,
    SandboxProcessGroupMismatch,
    SandboxBoundaryRecheckMismatch,
    SandboxBoundaryCleanupMismatch,
    SandboxBoundaryRecoveryMismatch,
    PreflightDurabilityCleanupMismatch,
    GitHooksRootIdentityMismatch,
    GitHooksRootCleanupMismatch,
    GitEnvironmentRootIdentityMismatch,
    GitEnvironmentRootCleanupMismatch,
    PreparedPrivateReportIndeterminate,
    PreparedSummaryIndeterminate,
    PostSummaryPublicationIndeterminate,
    SummaryNameStateUncertain,
    SummaryNameConflict,
    EvidenceArtifactBudgetExhausted,
    RecoveryEntryMismatch,
    RecoveryJournalStateCombinationMismatch,
}

/// The exact readiness limits copied from the descriptor-validated R2
/// manifest.  Field order is the canonical JSON order in the R3 contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct R2ReadinessLimitsV1 {
    per_stream_byte_cap: u64,
    raw_byte_cap: u64,
    artifact_byte_cap: u64,
    attempt_byte_cap: u64,
    maximum_samples: u64,
    per_child_wall_timeout_s: u64,
    total_attempt_wall_timeout_s: u64,
    term_grace_s: u64,
    post_kill_reap_s: u64,
    maximum_child_invocations: u64,
}

impl R2ReadinessLimitsV1 {
    pub(crate) fn try_from_run_limits(limits: &RunLimits) -> Result<Self> {
        Self::try_new(
            limits.per_stream_byte_cap,
            limits.raw_byte_cap,
            limits.artifact_byte_cap,
            limits.attempt_byte_cap,
            limits.maximum_samples,
            limits.per_child_wall_timeout_s,
            limits.total_attempt_wall_timeout_s,
            limits.term_grace_s,
            limits.post_kill_reap_s,
            limits.maximum_child_invocations,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn try_new(
        per_stream_byte_cap: u64,
        raw_byte_cap: u64,
        artifact_byte_cap: u64,
        attempt_byte_cap: u64,
        maximum_samples: u64,
        per_child_wall_timeout_s: u64,
        total_attempt_wall_timeout_s: u64,
        term_grace_s: u64,
        post_kill_reap_s: u64,
        maximum_child_invocations: u64,
    ) -> Result<Self> {
        let values = [
            per_stream_byte_cap,
            raw_byte_cap,
            artifact_byte_cap,
            attempt_byte_cap,
            maximum_samples,
            per_child_wall_timeout_s,
            total_attempt_wall_timeout_s,
            term_grace_s,
            post_kill_reap_s,
            maximum_child_invocations,
        ];
        let expected = [
            1_048_576,
            1_048_576,
            1_048_576,
            1_073_741_824,
            1_000_000,
            30,
            22_680,
            2,
            10,
            756,
        ];
        if values != expected {
            return Err(Error::approval(
                "R2 readiness limits do not equal the exact ten-field R3 contract",
            ));
        }
        Ok(Self {
            per_stream_byte_cap,
            raw_byte_cap,
            artifact_byte_cap,
            attempt_byte_cap,
            maximum_samples,
            per_child_wall_timeout_s,
            total_attempt_wall_timeout_s,
            term_grace_s,
            post_kill_reap_s,
            maximum_child_invocations,
        })
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum R2ReadinessLimitsState {
    UnavailableBeforeManifest,
    ValidatedAfterManifest,
}

#[derive(Serialize)]
struct NonLabelAdmissionRefusalWire<'a> {
    format_version: u32,
    record_type: &'static str,
    outcome: &'static str,
    requested_label: &'static str,
    requested_label_sha256: &'a Sha256,
    native_call_count: u64,
    failure_stage: R3ReadinessFailureStage,
    failure_code: R3ReadinessFailureCode,
    primary_failure_detail: Option<&'a str>,
    cleanup_detail_codes: &'a [R3ReadinessFailureCode],
    r2_readiness_limits_state: R2ReadinessLimitsState,
    r2_readiness_limits: Option<&'a R2ReadinessLimitsV1>,
    measured_identity_digest_sha256: Option<&'a Sha256>,
}

/// Canonical, bounded bytes for a refusal that occurs before label ownership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NonLabelAdmissionRefusalV1 {
    canonical_bytes: Vec<u8>,
    sha256: Sha256,
}

impl NonLabelAdmissionRefusalV1 {
    pub(crate) fn try_root_failure(
        failure_stage: R3ReadinessFailureStage,
        failure_code: R3ReadinessFailureCode,
        primary_failure_detail: Option<String>,
        r2_readiness_limits: Option<R2ReadinessLimitsV1>,
        measured_identity_digest_sha256: Option<Sha256>,
    ) -> Result<Self> {
        if r3_cleanup_only_failure_code(failure_code) {
            return Err(Error::approval(
                "R3 root refusal cannot use a cleanup-only failure code",
            ));
        }
        Self::try_build(
            failure_stage,
            failure_code,
            primary_failure_detail,
            Vec::new(),
            r2_readiness_limits,
            measured_identity_digest_sha256,
        )
    }

    pub(crate) fn try_cleanup_replaced_failure(
        failure_stage: R3ReadinessFailureStage,
        original_failure_code: R3ReadinessFailureCode,
        first_cleanup_failure_code: R3ReadinessFailureCode,
        later_cleanup_detail_codes: Vec<R3ReadinessFailureCode>,
        r2_readiness_limits: Option<R2ReadinessLimitsV1>,
        measured_identity_digest_sha256: Option<Sha256>,
    ) -> Result<Self> {
        if r3_cleanup_only_failure_code(original_failure_code) {
            return Err(Error::approval(
                "R3 original refusal cannot use a cleanup-only failure code",
            ));
        }
        let Some(first_index) = r3_cleanup_failure_index(first_cleanup_failure_code) else {
            return Err(Error::approval(
                "R3 refusal first cleanup failure must use one of the fixed four cleanup codes",
            ));
        };
        if (!r3_dual_role_cleanup_failure_code(original_failure_code)
            && (original_failure_code == first_cleanup_failure_code
                || later_cleanup_detail_codes.contains(&original_failure_code)))
            || later_cleanup_detail_codes.len() > 3
            || later_cleanup_detail_codes
                .iter()
                .try_fold(first_index, |previous, code| {
                    let current = r3_cleanup_failure_index(*code)?;
                    (current > previous).then_some(current)
                })
                .is_none()
        {
            return Err(Error::approval(
                "R3 refusal cleanup replacement must differ from the original and follow fixed cleanup order",
            ));
        }
        let original_code_wire = serde_json::to_value(original_failure_code)
            .map_err(|error| {
                Error::approval(format!(
                    "R3 original failure-code serialization failed: {error}"
                ))
            })?
            .as_str()
            .ok_or_else(|| Error::approval("R3 original failure code is not a wire string"))?
            .to_owned();
        Self::try_build(
            failure_stage,
            first_cleanup_failure_code,
            Some(original_code_wire),
            later_cleanup_detail_codes,
            r2_readiness_limits,
            measured_identity_digest_sha256,
        )
    }

    fn try_build(
        failure_stage: R3ReadinessFailureStage,
        failure_code: R3ReadinessFailureCode,
        primary_failure_detail: Option<String>,
        cleanup_detail_codes: Vec<R3ReadinessFailureCode>,
        r2_readiness_limits: Option<R2ReadinessLimitsV1>,
        measured_identity_digest_sha256: Option<Sha256>,
    ) -> Result<Self> {
        if primary_failure_detail
            .as_ref()
            .is_some_and(|detail| detail.len() > 512 || detail.chars().any(char::is_control))
        {
            return Err(Error::approval(
                "R3 refusal primary_failure_detail must be at most 512 safe UTF-8 bytes",
            ));
        }
        let requested_label_sha256 = Sha256::try_new(
            hex_lower(&DigestSha256::digest(b"readiness-2")),
            "R3 requested-label SHA-256",
        )?;
        let state = if r2_readiness_limits.is_some() {
            R2ReadinessLimitsState::ValidatedAfterManifest
        } else {
            R2ReadinessLimitsState::UnavailableBeforeManifest
        };
        let wire = NonLabelAdmissionRefusalWire {
            format_version: 1,
            record_type: "powerscope.cell_current.r3.admission_refusal",
            outcome: "blocked_before_label",
            requested_label: "readiness-2",
            requested_label_sha256: &requested_label_sha256,
            native_call_count: 0,
            failure_stage,
            failure_code,
            primary_failure_detail: primary_failure_detail.as_deref(),
            cleanup_detail_codes: &cleanup_detail_codes,
            r2_readiness_limits_state: state,
            r2_readiness_limits: r2_readiness_limits.as_ref(),
            measured_identity_digest_sha256: measured_identity_digest_sha256.as_ref(),
        };
        let canonical_bytes = serde_json::to_vec(&wire).map_err(|error| {
            Error::approval(format!(
                "R3 refusal canonical serialization failed: {error}"
            ))
        })?;
        if canonical_bytes.len() > 4096 {
            return Err(Error::approval(
                "R3 refusal exceeds the exact 4 KiB canonical byte cap",
            ));
        }
        let sha256 = Sha256::try_new(
            hex_lower(&DigestSha256::digest(&canonical_bytes)),
            "R3 refusal SHA-256",
        )?;
        Ok(Self {
            canonical_bytes,
            sha256,
        })
    }

    pub(crate) fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_bytes
    }

    pub(crate) fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
}

fn r3_cleanup_failure_index(code: R3ReadinessFailureCode) -> Option<u8> {
    match code {
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch => Some(0),
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch => Some(1),
        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch => Some(2),
        R3ReadinessFailureCode::SentinelParentLifecycleMismatch => Some(3),
        _ => None,
    }
}

fn r3_cleanup_only_failure_code(code: R3ReadinessFailureCode) -> bool {
    matches!(
        code,
        R3ReadinessFailureCode::GitHooksRootCleanupMismatch
            | R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch
    )
}

fn r3_dual_role_cleanup_failure_code(code: R3ReadinessFailureCode) -> bool {
    matches!(
        code,
        R3ReadinessFailureCode::NativeSourceSnapshotMismatch
            | R3ReadinessFailureCode::SentinelParentLifecycleMismatch
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunLimits {
    per_child_wall_timeout_s: u64,
    per_child_wall_timeout_override: Option<std::time::Duration>,
    total_attempt_wall_timeout_s: u64,
    term_grace_s: u64,
    post_kill_reap_s: u64,
    per_stream_byte_cap: u64,
    raw_byte_cap: u64,
    maximum_samples: u64,
    artifact_byte_cap: u64,
    attempt_byte_cap: u64,
    maximum_child_invocations: u64,
    private_temporary_byte_cap: Option<u64>,
}

impl RunLimits {
    pub(crate) fn new(dto: dto::RunLimitsDto, phase: &str) -> Result<Self> {
        Self::new_for_grid(dto, phase, CalibrationGrid::Legacy3x3)
    }

    /// The calibration invocation ceiling must equal the manifest grid's exact
    /// inventory; readiness and acceptance inventories never depend on the grid.
    pub(crate) fn new_for_grid(
        dto: dto::RunLimitsDto,
        phase: &str,
        grid: CalibrationGrid,
    ) -> Result<Self> {
        let values = [
            ("per_child_wall_timeout_s", dto.per_child_wall_timeout_s),
            (
                "total_attempt_wall_timeout_s",
                dto.total_attempt_wall_timeout_s,
            ),
            ("term_grace_s", dto.term_grace_s),
            ("post_kill_reap_s", dto.post_kill_reap_s),
            ("per_stream_byte_cap", dto.per_stream_byte_cap),
            ("raw_byte_cap", dto.raw_byte_cap),
            ("maximum_samples", dto.maximum_samples),
            ("artifact_byte_cap", dto.artifact_byte_cap),
            ("attempt_byte_cap", dto.attempt_byte_cap),
            ("maximum_child_invocations", dto.maximum_child_invocations),
        ];
        for (name, value) in values {
            if value == 0 {
                return Err(Error::input(format!(
                    "phase_limits.{phase}.{name} must be positive"
                )));
            }
        }
        let expected_invocations = match phase {
            "readiness" => READINESS_MAX_CHILD_INVOCATIONS,
            "calibration" => grid.calibration_invocations(),
            "acceptance" => ACCEPTANCE_MAX_CHILD_INVOCATIONS,
            _ => {
                return Err(Error::input(format!(
                    "phase_limits has an unknown phase {phase}"
                )))
            }
        };
        if dto.maximum_child_invocations != expected_invocations {
            return Err(Error::input(format!(
                "phase_limits.{phase}.maximum_child_invocations must equal the exact Task 2 inventory {expected_invocations}"
            )));
        }
        if dto.total_attempt_wall_timeout_s < dto.per_child_wall_timeout_s {
            return Err(Error::input(format!(
                "phase_limits.{phase}.total_attempt_wall_timeout_s is below the per-child limit"
            )));
        }
        dto.per_stream_byte_cap
            .checked_mul(2)
            .and_then(|value| value.checked_mul(dto.maximum_child_invocations))
            .ok_or_else(|| {
                Error::input(format!(
                    "phase_limits.{phase} stream capture product overflows"
                ))
            })?;
        dto.raw_byte_cap
            .checked_mul(dto.maximum_samples)
            .ok_or_else(|| {
                Error::input(format!("phase_limits.{phase} raw data product overflows"))
            })?;
        dto.artifact_byte_cap
            .checked_mul(dto.maximum_child_invocations)
            .ok_or_else(|| {
                Error::input(format!("phase_limits.{phase} artifact product overflows"))
            })?;
        Ok(Self {
            per_child_wall_timeout_s: dto.per_child_wall_timeout_s,
            per_child_wall_timeout_override: None,
            total_attempt_wall_timeout_s: dto.total_attempt_wall_timeout_s,
            term_grace_s: dto.term_grace_s,
            post_kill_reap_s: dto.post_kill_reap_s,
            per_stream_byte_cap: dto.per_stream_byte_cap,
            raw_byte_cap: dto.raw_byte_cap,
            maximum_samples: dto.maximum_samples,
            artifact_byte_cap: dto.artifact_byte_cap,
            attempt_byte_cap: dto.attempt_byte_cap,
            maximum_child_invocations: dto.maximum_child_invocations,
            private_temporary_byte_cap: None,
        })
    }

    /// Replace the per-child limit for an exact reviewed calibration profile.
    /// The total attempt limit is unchanged and must still cover one child.
    pub(crate) fn with_per_child_wall_timeout_s(mut self, seconds: u64) -> Result<Self> {
        if seconds == 0 || seconds > self.total_attempt_wall_timeout_s {
            return Err(Error::input(
                "per-child wall timeout must be positive and within the attempt limit",
            ));
        }
        self.per_child_wall_timeout_s = seconds;
        self.per_child_wall_timeout_override = None;
        Ok(self)
    }

    pub(crate) fn with_private_temporary_byte_cap(mut self, cap: u64) -> Self {
        self.private_temporary_byte_cap = Some(cap);
        self
    }

    pub(crate) fn private_temporary_byte_cap(&self) -> Option<u64> {
        self.private_temporary_byte_cap
    }

    pub(crate) fn per_child_wall_timeout(&self) -> std::time::Duration {
        self.per_child_wall_timeout_override
            .unwrap_or_else(|| std::time::Duration::from_secs(self.per_child_wall_timeout_s))
    }

    pub(crate) fn total_attempt_wall_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.total_attempt_wall_timeout_s)
    }

    pub(crate) fn term_grace(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.term_grace_s)
    }

    pub(crate) fn post_kill_reap(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.post_kill_reap_s)
    }

    pub(crate) fn per_stream_byte_cap(&self) -> u64 {
        self.per_stream_byte_cap
    }

    /// Separate fixed resources; does not amend any manifest phase limits.
    pub(crate) fn for_preparation_diagnostic(&self) -> Self {
        let mut limits = self.clone();
        limits.per_child_wall_timeout_s = 120;
        limits.per_child_wall_timeout_override = None;
        limits.total_attempt_wall_timeout_s = 7200;
        limits.raw_byte_cap = 32 * 1024 * 1024;
        limits.attempt_byte_cap = 16 * 1024 * 1024 * 1024;
        limits.maximum_child_invocations = 216;
        limits
    }

    /// Closed qualification resources; full calibration and the 24-case probe retain theirs.
    pub(crate) fn for_preparation_qualification(&self) -> Self {
        let mut limits = self.for_preparation_diagnostic();
        limits.total_attempt_wall_timeout_s = 21600;
        limits.attempt_byte_cap = 256 * 1024 * 1024 * 1024;
        limits.maximum_child_invocations = 6174;
        limits
    }

    /// The retained qualification plus four previously missed failure conditions.
    pub(crate) fn for_source_point_qualification(&self) -> Self {
        let mut limits = self.for_preparation_qualification();
        limits.maximum_child_invocations = 6210;
        limits
    }

    /// The second promoted qualification never dispatches more than its distinct decks.
    pub(crate) fn for_source_point_quarter_qualification(&self) -> Self {
        let mut limits = self.for_source_point_qualification();
        limits.maximum_child_invocations = 2592;
        limits
    }

    /// Separately admitted one-case precision probe; no model or qualification.
    pub(crate) fn for_preparation_precision_probe(&self) -> Self {
        let mut limits = self.for_preparation_diagnostic();
        limits.total_attempt_wall_timeout_s = 1800;
        limits.attempt_byte_cap = 4 * 1024 * 1024 * 1024;
        limits.maximum_child_invocations = 9;
        limits
    }

    /// Fixed four-condition arm; resources cannot be selected by runtime flags.
    pub(crate) fn for_bounded_recovery(&self) -> Self {
        let mut limits = self.for_preparation_precision_probe();
        limits.maximum_child_invocations = 36;
        limits
    }

    pub(crate) fn for_five_case_probe(&self) -> Self {
        let mut limits = self.for_bounded_recovery();
        // 45 requests include six aliases; failure cannot authorize fresh retries.
        limits.maximum_child_invocations = 39;
        limits
    }

    pub(crate) fn for_full51_precision(&self) -> Self {
        let mut limits = self.for_bounded_recovery();
        limits.maximum_child_invocations = 45;
        limits
    }

    pub(crate) fn for_clock_truncation(&self) -> Self {
        let mut limits = self.for_full51_precision();
        limits.maximum_child_invocations = 54;
        limits
    }

    pub(crate) fn for_clock_balance(&self) -> Self {
        let mut limits = self.for_full51_precision();
        limits.maximum_child_invocations = 63;
        limits
    }

    /// One fixed full-clock-grid diagnostic, separately admitted from qualification.
    pub(crate) fn for_clock_quarter_grid(&self) -> Self {
        let mut limits = self.for_full51_precision();
        limits.maximum_child_invocations = 909;
        limits.total_attempt_wall_timeout_s = 7200;
        limits.attempt_byte_cap = 64 * 1024 * 1024 * 1024;
        limits
    }

    /// Calibration-only design pilot: at most 1,305 calls on the +16 ns
    /// window. Candidate54's largest raw file was 22.1 MB on the +8 ns
    /// window; 48 MiB covers the added tail at each level's maximum step.
    /// The first pilot stopped on one 120 s stall (typical calls took
    /// 10-48 s), so each child gets 10 minutes and the attempt 12 hours.
    pub(crate) fn for_pilot(&self) -> Self {
        let mut limits = self.for_preparation_diagnostic();
        limits.per_child_wall_timeout_s = 600;
        limits.total_attempt_wall_timeout_s = 12 * 3600;
        limits.raw_byte_cap = PILOT_RAW_BYTE_CAP as u64;
        limits.attempt_byte_cap = 64 * 1024 * 1024 * 1024;
        limits.maximum_child_invocations = 1305;
        limits
    }

    /// Calibration-only settling probe: 648 calls on the +48 ns window, each
    /// about 1.9 times a pilot call (the pilot's longest took 417 s), so
    /// 30 minutes per child and 24 hours in total. Raw and sample limits match
    /// the probe's parser limits.
    pub(crate) fn for_settling_probe(&self) -> Self {
        let mut limits = self.for_preparation_diagnostic();
        limits.per_child_wall_timeout_s = 1800;
        limits.total_attempt_wall_timeout_s = 24 * 3600;
        limits.raw_byte_cap = SETTLING_PROBE_RAW_BYTE_CAP as u64;
        limits.maximum_samples = SETTLING_PROBE_MAXIMUM_SAMPLES as u64;
        limits.attempt_byte_cap = 32 * 1024 * 1024 * 1024;
        limits.maximum_child_invocations = 648;
        limits
    }

    /// Longer native traces need a larger raw reservation and parser bound.
    /// Keep the full inventory, deadline and total storage ceiling unchanged.
    pub(crate) fn for_long_preparation_calibration(&self) -> Self {
        let mut limits = self.clone();
        limits.raw_byte_cap = 32 * 1024 * 1024;
        limits
    }

    /// Fixed proposed held-out resources, separate from the frozen manifest's
    /// legacy software-only limits. This method grants no native admission.
    pub(crate) fn for_proposed_acceptance(&self) -> Self {
        let mut limits = self.clone();
        limits.per_child_wall_timeout_s = 120;
        limits.per_child_wall_timeout_override = None;
        limits.total_attempt_wall_timeout_s = 90720;
        limits.per_stream_byte_cap = 1024 * 1024;
        limits.raw_byte_cap = 32 * 1024 * 1024;
        limits.maximum_samples = 1_000_000;
        limits.artifact_byte_cap = 1024 * 1024;
        limits.attempt_byte_cap = 128 * 1024 * 1024 * 1024;
        limits.maximum_child_invocations = 3024;
        limits.private_temporary_byte_cap = None;
        limits
    }

    /// The uneven grid's held-out run: that calibration's per-call time and
    /// raw limits, the 7 x 7 held-out run's other limits, and room for the
    /// 3,024 fresh calls plus at most 16 retried conditions' event calls
    /// (three rungs, three levels each).
    pub(crate) fn for_uneven_acceptance(&self) -> Self {
        let mut limits = self.for_proposed_acceptance();
        limits.per_child_wall_timeout_s = UNEVEN_ACCEPTANCE_CHILD_TIMEOUT_S;
        limits.raw_byte_cap = UNEVEN_ACCEPTANCE_RAW_BYTE_CAP;
        limits.attempt_byte_cap = UNEVEN_ACCEPTANCE_ATTEMPT_BYTE_CAP;
        limits.maximum_child_invocations = UNEVEN_ACCEPTANCE_MAX_CHILD_INVOCATIONS;
        limits
    }

    /// Read-only repository probes use the same bounded process containment.
    /// They are not simulator requests and cannot change native resource limits.
    pub(crate) fn for_acceptance_code_probe(&self) -> Self {
        let mut limits = self.clone();
        limits.per_child_wall_timeout_s = 5;
        limits.per_child_wall_timeout_override = None;
        limits.per_stream_byte_cap = 1024 * 1024;
        limits.private_temporary_byte_cap = Some(1024 * 1024);
        limits
    }

    pub(crate) fn raw_byte_cap(&self) -> u64 {
        self.raw_byte_cap
    }

    pub(crate) fn maximum_samples(&self) -> u64 {
        self.maximum_samples
    }

    pub(crate) fn artifact_byte_cap(&self) -> u64 {
        self.artifact_byte_cap
    }

    pub(crate) fn attempt_byte_cap(&self) -> u64 {
        self.attempt_byte_cap
    }

    pub(crate) fn maximum_child_invocations(&self) -> u64 {
        self.maximum_child_invocations
    }

    pub(crate) fn capped_per_child_wall_timeout(
        &self,
        remaining_attempt_time: std::time::Duration,
    ) -> Result<Self> {
        let timeout = self.per_child_wall_timeout().min(remaining_attempt_time);
        if timeout.is_zero() {
            return Err(Error::case(
                "remaining native attempt time cannot provide a positive child deadline",
            ));
        }
        let mut child = self.clone();
        child.per_child_wall_timeout_override = Some(timeout);
        Ok(child)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PhaseLimits {
    readiness: RunLimits,
    calibration: RunLimits,
    acceptance: RunLimits,
}

impl PhaseLimits {
    pub(crate) fn new(dto: dto::PhaseLimitsDto, grid: CalibrationGrid) -> Result<Self> {
        Ok(Self {
            readiness: RunLimits::new(dto.readiness, "readiness")?,
            calibration: RunLimits::new_for_grid(dto.calibration, "calibration", grid)?,
            acceptance: RunLimits::new(dto.acceptance, "acceptance")?,
        })
    }

    pub(crate) fn readiness(&self) -> &RunLimits {
        &self.readiness
    }

    pub(crate) fn calibration(&self) -> &RunLimits {
        &self.calibration
    }

    pub(crate) fn acceptance(&self) -> &RunLimits {
        &self.acceptance
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreparationPolicy {
    one_input_change: bool,
    stable_known_binary_inputs: bool,
    storage_preparation: StoragePreparation,
}

impl PreparationPolicy {
    pub(crate) fn new(dto: dto::PreparationPolicyDto) -> Result<Self> {
        if !dto.one_input_change || !dto.stable_known_binary_inputs {
            return Err(Error::input(
                "preparation_policy must require one input change and stable known binary inputs",
            ));
        }
        Ok(Self {
            one_input_change: dto.one_input_change,
            stable_known_binary_inputs: dto.stable_known_binary_inputs,
            storage_preparation: dto.storage_preparation,
        })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct InputSnapshot {
    root: PathBuf,
    #[cfg(test)]
    cleanup: Option<std::sync::Arc<TestSnapshotCleanup>>,
}

impl InputSnapshot {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            #[cfg(test)]
            cleanup: None,
        }
    }

    /// A snapshot that `load_inputs` created itself. Test builds remove it when
    /// the last manifest copy holding it is dropped, so test runs do not leave
    /// copies in the real source candidate. Other builds keep it, as before.
    pub(crate) fn created(root: PathBuf) -> Self {
        Self {
            #[cfg(test)]
            cleanup: Some(std::sync::Arc::new(TestSnapshotCleanup(root.clone()))),
            root,
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

impl PartialEq for InputSnapshot {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root
    }
}

impl Eq for InputSnapshot {}

#[cfg(test)]
#[derive(Debug)]
struct TestSnapshotCleanup(PathBuf);

#[cfg(test)]
impl Drop for TestSnapshotCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Held-out coordinate set. `Quarter` is the original design set (one quarter
/// and three quarters of each legal axis); it is consumed but every existing
/// route, record and contract keeps using it. `OuterTwelfths` is the
/// user-approved fresh set of October 21, 2026 (1/12 and 11/12, the centers of
/// the outer calibration cells). It is selected only explicitly, never by
/// manifest bytes, so the manifest and candidate identities are unchanged.
/// `UnevenCellCentres` is the uneven grid's set of October 28, 2026
/// (`docs/development/uneven-grid-held-out-design.md`); it requires that grid.
/// `UnevenLowerCellCentres` is the fresh set of October 30, 2026, one cell
/// lower on each axis (`docs/development/uneven-grid-lower-cells-design.md`).
/// `RefinedDrawn` is the refined grid's set of November 9, 2026: each event's
/// own two slew cells and two load cells, drawn by a fixed hash
/// (`docs/development/uneven-grid-refined-held-out-design.md`); it requires
/// the refined grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum HeldOutSet {
    #[default]
    Quarter,
    OuterTwelfths,
    UnevenCellCentres,
    UnevenLowerCellCentres,
    RefinedDrawn,
}

impl HeldOutSet {
    /// A set designed for the uneven (factor-2) grid and its model.
    pub(crate) fn is_uneven(self) -> bool {
        matches!(self, Self::UnevenCellCentres | Self::UnevenLowerCellCentres)
    }

    /// The set designed for the refined grid and its model.
    pub(crate) fn is_refined(self) -> bool {
        self == Self::RefinedDrawn
    }
}

/// The adapter identity is explicit because a direct source candidate may be
/// reviewed without requiring an adapter at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ApprovedAdapterSha256 {
    Unavailable,
    Available(Sha256),
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputManifest {
    format_version: u32,
    original_bytes_sha256: Sha256,
    design_sha256: Sha256,
    sources: Vec<SourceEntry>,
    include_recipe: Vec<IncludeRecipeEntry>,
    tt_section: String,
    native_input_recipe: Option<NativeInputRecipe>,
    cells: Vec<CellMetadata>,
    ngspice: Ngspice,
    adapter_required: bool,
    approved_adapter_sha256: ApprovedAdapterSha256,
    phase_limits: PhaseLimits,
    events: Vec<Event>,
    preparation_policy: PreparationPolicy,
    calibration_grid: CalibrationGrid,
    held_out_set: HeldOutSet,
    snapshot: Option<InputSnapshot>,
}

impl InputManifest {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        format_version: u32,
        original_bytes_sha256: Sha256,
        design_sha256: Sha256,
        sources: Vec<SourceEntry>,
        include_recipe: Vec<IncludeRecipeEntry>,
        tt_section: String,
        native_input_recipe: Option<NativeInputRecipe>,
        cells: Vec<CellMetadata>,
        ngspice: Ngspice,
        adapter_required: bool,
        approved_adapter_sha256: ApprovedAdapterSha256,
        phase_limits: PhaseLimits,
        events: Vec<Event>,
        preparation_policy: PreparationPolicy,
    ) -> Self {
        Self {
            format_version,
            original_bytes_sha256,
            design_sha256,
            sources,
            include_recipe,
            tt_section,
            native_input_recipe,
            cells,
            ngspice,
            adapter_required,
            approved_adapter_sha256,
            phase_limits,
            events,
            preparation_policy,
            calibration_grid: CalibrationGrid::Legacy3x3,
            held_out_set: HeldOutSet::Quarter,
            snapshot: None,
        }
    }

    /// Set only by manifest validation after the exact manifest hash is known.
    pub(crate) fn with_calibration_grid(mut self, calibration_grid: CalibrationGrid) -> Self {
        self.calibration_grid = calibration_grid;
        self
    }

    pub(crate) fn calibration_grid(&self) -> CalibrationGrid {
        self.calibration_grid
    }

    /// The fresh set lies between the fine grid's outer coordinates, so it
    /// requires the uniform-sixths manifest.
    pub(crate) fn with_held_out_set(mut self, held_out_set: HeldOutSet) -> Result<Self> {
        if held_out_set == HeldOutSet::OuterTwelfths
            && self.calibration_grid != CalibrationGrid::UniformSixths7x7
        {
            return Err(Error::input(
                "the outer-twelfths held-out set requires the uniform-sixths grid",
            ));
        }
        if held_out_set.is_uneven() && self.calibration_grid != CalibrationGrid::UnevenFactorTwo {
            return Err(Error::input(
                "the uneven cell-centre held-out set requires the uneven grid",
            ));
        }
        if held_out_set.is_refined() && self.calibration_grid != CalibrationGrid::UnevenRefined {
            return Err(Error::input(
                "the refined drawn held-out set requires the refined grid",
            ));
        }
        self.held_out_set = held_out_set;
        Ok(self)
    }

    pub(crate) fn held_out_set(&self) -> HeldOutSet {
        self.held_out_set
    }

    pub(crate) fn with_snapshot(mut self, snapshot: InputSnapshot) -> Self {
        self.snapshot = Some(snapshot);
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_checked_runtime(
        mut self,
        sources: Vec<SourceEntry>,
        ngspice: Ngspice,
        snapshot: InputSnapshot,
    ) -> Self {
        self.sources = sources;
        self.ngspice = ngspice;
        self.snapshot = Some(snapshot);
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_readiness_attempt_byte_cap(mut self, attempt_byte_cap: u64) -> Self {
        self.phase_limits.readiness.attempt_byte_cap = attempt_byte_cap;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_readiness_maximum_child_invocations(
        mut self,
        maximum_child_invocations: u64,
    ) -> Self {
        self.phase_limits.readiness.maximum_child_invocations = maximum_child_invocations;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_calibration_limits(
        mut self,
        maximum_child_invocations: u64,
        total_attempt_wall_timeout_s: u64,
    ) -> Self {
        self.phase_limits.calibration.maximum_child_invocations = maximum_child_invocations;
        self.phase_limits.calibration.total_attempt_wall_timeout_s = total_attempt_wall_timeout_s;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_calibration_storage_limits(
        mut self,
        artifact_bytes: u64,
        attempt_bytes: u64,
    ) -> Self {
        self.phase_limits.calibration.artifact_byte_cap = artifact_bytes;
        self.phase_limits.calibration.attempt_byte_cap = attempt_bytes;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_test_acceptance_limits(mut self, calls: u64, bytes: u64) -> Self {
        self.phase_limits.acceptance.maximum_child_invocations = calls;
        self.phase_limits.acceptance.total_attempt_wall_timeout_s = 600;
        self.phase_limits.acceptance.artifact_byte_cap = 1024 * 1024;
        self.phase_limits.acceptance.attempt_byte_cap = bytes;
        self
    }

    pub fn format_version(&self) -> u32 {
        self.format_version
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn snapshot_root(&self) -> Option<&Path> {
        self.snapshot.as_ref().map(InputSnapshot::root)
    }

    pub(crate) fn original_bytes_sha256(&self) -> &Sha256 {
        &self.original_bytes_sha256
    }

    pub(crate) fn sources(&self) -> &[SourceEntry] {
        &self.sources
    }

    pub(crate) fn include_recipe(&self) -> &[IncludeRecipeEntry] {
        &self.include_recipe
    }

    pub(crate) fn tt_section(&self) -> &str {
        &self.tt_section
    }

    pub(crate) fn native_input_recipe(&self) -> Option<&NativeInputRecipe> {
        self.native_input_recipe.as_ref()
    }

    pub(crate) fn license_assumption(&self) -> Option<&LicenseAssumption> {
        self.sources
            .iter()
            .find_map(SourceEntry::license_assumption)
    }

    pub(crate) fn cells(&self) -> &[CellMetadata] {
        &self.cells
    }

    pub(crate) fn ngspice(&self) -> &Ngspice {
        &self.ngspice
    }

    pub(crate) fn adapter_required(&self) -> bool {
        self.adapter_required
    }

    pub(crate) fn approved_adapter_sha256(&self) -> Option<&Sha256> {
        match &self.approved_adapter_sha256 {
            ApprovedAdapterSha256::Unavailable => None,
            ApprovedAdapterSha256::Available(sha256) => Some(sha256),
        }
    }

    pub(crate) fn phase_limits(&self) -> &PhaseLimits {
        &self.phase_limits
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMethod {
    Trapezoidal,
    Gear,
}

impl IntegrationMethod {
    pub(crate) fn as_spice(self) -> &'static str {
        match self {
            Self::Trapezoidal => "trap",
            Self::Gear => "gear",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefinementLevel {
    level: u8,
    maximum_timestep_s: f64,
    integration_method: IntegrationMethod,
    relative_tolerance: f64,
    absolute_tolerance_a: f64,
    control_agreement_current_a: f64,
    control_agreement_voltage_v: f64,
}

impl RefinementLevel {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        level: u8,
        maximum_timestep_s: f64,
        integration_method: IntegrationMethod,
        relative_tolerance: f64,
        absolute_tolerance_a: f64,
        control_agreement_current_a: f64,
        control_agreement_voltage_v: f64,
    ) -> Result<Self> {
        if level > 2 {
            return Err(Error::case("reference profile level must be 0, 1, or 2"));
        }
        validate_positive_finite(maximum_timestep_s, "maximum_timestep_s")?;
        validate_positive_finite(relative_tolerance, "relative_tolerance")?;
        validate_positive_finite(absolute_tolerance_a, "absolute_tolerance_a")?;
        validate_positive_finite(control_agreement_current_a, "control_agreement_current_a")?;
        validate_positive_finite(control_agreement_voltage_v, "control_agreement_voltage_v")?;
        Ok(Self {
            level,
            maximum_timestep_s,
            integration_method,
            relative_tolerance,
            absolute_tolerance_a,
            control_agreement_current_a,
            control_agreement_voltage_v,
        })
    }

    pub(crate) fn maximum_timestep_s(&self) -> f64 {
        self.maximum_timestep_s
    }

    pub(crate) fn integration_method(&self) -> IntegrationMethod {
        #[cfg(test)]
        if super::process::replay_integration_override::get().is_some() {
            return IntegrationMethod::Trapezoidal;
        }
        self.integration_method
    }

    pub(crate) fn relative_tolerance(&self) -> f64 {
        #[cfg(test)]
        if let Some(relative) = super::process::replay_relative_override::get() {
            return relative;
        }
        self.relative_tolerance
    }

    pub(crate) fn absolute_tolerance_a(&self) -> f64 {
        self.absolute_tolerance_a
    }

    pub(crate) fn control_agreement_current_a(&self) -> f64 {
        self.control_agreement_current_a
    }

    pub(crate) fn control_agreement_voltage_v(&self) -> f64 {
        self.control_agreement_voltage_v
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventGrid {
    event_id: EventId,
    nominal_event_origin_s: f64,
    analysis_window: Window,
    preparation_settle_s: f64,
    preparation_settling_window: Window,
    time_grid_s: Vec<f64>,
}

impl EventGrid {
    pub(crate) fn try_new(
        event_id: EventId,
        nominal_event_origin_s: f64,
        analysis_window: Window,
        preparation_settle_s: f64,
        preparation_settling_window: Window,
        time_grid_s: Vec<f64>,
    ) -> Result<Self> {
        validate_positive_finite(nominal_event_origin_s, "nominal_event_origin_s")?;
        validate_positive_finite(preparation_settle_s, "preparation_settle_s")?;
        if time_grid_s.len() < 2 || time_grid_s.len() > MAX_CURVE_POINTS {
            return Err(Error::case(
                "event time_grid_s must contain between two and the point bound samples",
            ));
        }
        for time_s in &time_grid_s {
            validate_finite(*time_s, "event time_grid_s")?;
        }
        if time_grid_s.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(Error::case("event time_grid_s must be strictly increasing"));
        }
        if time_grid_s.first().copied() != Some(analysis_window.start_s)
            || time_grid_s.last().copied() != Some(analysis_window.end_s)
        {
            return Err(Error::case(
                "event time_grid_s must begin and end at its analysis window",
            ));
        }
        let native_start_s = nominal_event_origin_s + analysis_window.start_s;
        validate_nonnegative_finite(native_start_s, "event native start_s")?;
        if preparation_settling_window.start_s < analysis_window.start_s
            || preparation_settling_window.end_s > 0.0
        {
            return Err(Error::case(
                "event preparation settling window must be covered and precede the event origin",
            ));
        }
        Ok(Self {
            event_id,
            nominal_event_origin_s,
            analysis_window,
            preparation_settle_s,
            preparation_settling_window,
            time_grid_s,
        })
    }

    pub(crate) fn nominal_event_origin_s(&self) -> f64 {
        self.nominal_event_origin_s
    }

    pub(crate) fn analysis_window(&self) -> Window {
        self.analysis_window
    }

    pub(crate) fn preparation_settle_s(&self) -> f64 {
        self.preparation_settle_s
    }

    pub(crate) fn preparation_settling_window(&self) -> Window {
        self.preparation_settling_window
    }

    pub(crate) fn time_grid_s(&self) -> &[f64] {
        &self.time_grid_s
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticControlState {
    Initial,
    Final,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticControlRecipe {
    state: StaticControlState,
    settling_window: Window,
    require_fixed_inputs: bool,
}

impl StaticControlRecipe {
    pub(crate) fn try_new(
        state: StaticControlState,
        settling_window: Window,
        require_fixed_inputs: bool,
    ) -> Result<Self> {
        if !require_fixed_inputs {
            return Err(Error::case(
                "static control recipes must require fixed measured inputs",
            ));
        }
        Ok(Self {
            state,
            settling_window,
            require_fixed_inputs,
        })
    }

    pub(crate) fn settling_window(&self) -> Window {
        self.settling_window
    }

    pub(crate) fn require_fixed_inputs(&self) -> bool {
        self.require_fixed_inputs
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettlingLimits {
    maximum_current_drift_a: f64,
    maximum_current_spread_a: f64,
    maximum_voltage_drift_v: f64,
    maximum_voltage_spread_v: f64,
    maximum_low_output_v: f64,
    minimum_high_output_v: f64,
}

impl SettlingLimits {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        maximum_current_drift_a: f64,
        maximum_current_spread_a: f64,
        maximum_voltage_drift_v: f64,
        maximum_voltage_spread_v: f64,
        maximum_low_output_v: f64,
        minimum_high_output_v: f64,
    ) -> Result<Self> {
        validate_positive_finite(maximum_current_drift_a, "maximum_current_drift_a")?;
        validate_positive_finite(maximum_current_spread_a, "maximum_current_spread_a")?;
        validate_positive_finite(maximum_voltage_drift_v, "maximum_voltage_drift_v")?;
        validate_positive_finite(maximum_voltage_spread_v, "maximum_voltage_spread_v")?;
        validate_finite(maximum_low_output_v, "maximum_low_output_v")?;
        validate_finite(minimum_high_output_v, "minimum_high_output_v")?;
        if maximum_low_output_v >= minimum_high_output_v {
            return Err(Error::case(
                "maximum_low_output_v must be below minimum_high_output_v",
            ));
        }
        Ok(Self {
            maximum_current_drift_a,
            maximum_current_spread_a,
            maximum_voltage_drift_v,
            maximum_voltage_spread_v,
            maximum_low_output_v,
            minimum_high_output_v,
        })
    }

    pub(crate) fn maximum_current_drift_a(&self) -> f64 {
        self.maximum_current_drift_a
    }

    pub(crate) fn maximum_current_spread_a(&self) -> f64 {
        self.maximum_current_spread_a
    }

    pub(crate) fn maximum_voltage_drift_v(&self) -> f64 {
        self.maximum_voltage_drift_v
    }

    pub(crate) fn maximum_voltage_spread_v(&self) -> f64 {
        self.maximum_voltage_spread_v
    }

    pub(crate) fn maximum_low_output_v(&self) -> f64 {
        self.maximum_low_output_v
    }

    pub(crate) fn minimum_high_output_v(&self) -> f64 {
        self.minimum_high_output_v
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceLimits {
    raw_byte_cap: usize,
    maximum_samples: usize,
}

impl TraceLimits {
    pub(crate) fn try_new(raw_byte_cap: usize, maximum_samples: usize) -> Result<Self> {
        if raw_byte_cap == 0 || maximum_samples < 2 {
            return Err(Error::case(
                "trace limits require a positive byte cap and at least two samples",
            ));
        }
        Ok(Self {
            raw_byte_cap,
            maximum_samples,
        })
    }

    pub(crate) fn raw_byte_cap(&self) -> usize {
        self.raw_byte_cap
    }

    pub(crate) fn maximum_samples(&self) -> usize {
        self.maximum_samples
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalFloors {
    noise_voltage_v: f64,
    current_floor_a: f64,
    charge_floor_c: f64,
}

impl SignalFloors {
    pub(crate) fn try_new(
        noise_voltage_v: f64,
        current_floor_a: f64,
        charge_floor_c: f64,
    ) -> Result<Self> {
        validate_positive_finite(noise_voltage_v, "noise_voltage_v")?;
        validate_positive_finite(current_floor_a, "current_floor_a")?;
        validate_positive_finite(charge_floor_c, "charge_floor_c")?;
        Ok(Self {
            noise_voltage_v,
            current_floor_a,
            charge_floor_c,
        })
    }

    pub(crate) fn noise_voltage_v(&self) -> f64 {
        self.noise_voltage_v
    }

    pub(crate) fn current_floor_a(&self) -> f64 {
        self.current_floor_a
    }

    pub(crate) fn charge_floor_c(&self) -> f64 {
        self.charge_floor_c
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EventNumericalBudgets {
    maximum_current_difference_a: f64,
    integrated_current_difference_c: f64,
    total_energy_difference_j: f64,
    resampling_current_difference_a: f64,
}

impl EventNumericalBudgets {
    pub(crate) fn try_new(
        maximum_current_difference_a: f64,
        integrated_current_difference_c: f64,
        total_energy_difference_j: f64,
        resampling_current_difference_a: f64,
    ) -> Result<Self> {
        validate_positive_finite(maximum_current_difference_a, "maximum_current_difference_a")?;
        validate_positive_finite(
            integrated_current_difference_c,
            "integrated_current_difference_c",
        )?;
        validate_positive_finite(total_energy_difference_j, "total_energy_difference_j")?;
        validate_positive_finite(
            resampling_current_difference_a,
            "resampling_current_difference_a",
        )?;
        Ok(Self {
            maximum_current_difference_a,
            integrated_current_difference_c,
            total_energy_difference_j,
            resampling_current_difference_a,
        })
    }

    pub(crate) fn maximum_current_difference_a(&self) -> f64 {
        self.maximum_current_difference_a
    }

    pub(crate) fn integrated_current_difference_c(&self) -> f64 {
        self.integrated_current_difference_c
    }

    pub(crate) fn total_energy_difference_j(&self) -> f64 {
        self.total_energy_difference_j
    }

    pub(crate) fn resampling_current_difference_a(&self) -> f64 {
        self.resampling_current_difference_a
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlNumericalBudgets {
    maximum_current_difference_a: f64,
    integrated_current_difference_c: f64,
    total_energy_difference_j: f64,
    initial_endpoint_difference_a: f64,
    final_endpoint_difference_a: f64,
}

impl ControlNumericalBudgets {
    pub(crate) fn try_new(
        maximum_current_difference_a: f64,
        integrated_current_difference_c: f64,
        total_energy_difference_j: f64,
        initial_endpoint_difference_a: f64,
        final_endpoint_difference_a: f64,
    ) -> Result<Self> {
        validate_positive_finite(maximum_current_difference_a, "maximum_current_difference_a")?;
        validate_positive_finite(
            integrated_current_difference_c,
            "integrated_current_difference_c",
        )?;
        validate_positive_finite(total_energy_difference_j, "total_energy_difference_j")?;
        validate_positive_finite(
            initial_endpoint_difference_a,
            "initial_endpoint_difference_a",
        )?;
        validate_positive_finite(final_endpoint_difference_a, "final_endpoint_difference_a")?;
        Ok(Self {
            maximum_current_difference_a,
            integrated_current_difference_c,
            total_energy_difference_j,
            initial_endpoint_difference_a,
            final_endpoint_difference_a,
        })
    }

    pub(crate) fn maximum_current_difference_a(&self) -> f64 {
        self.maximum_current_difference_a
    }

    pub(crate) fn integrated_current_difference_c(&self) -> f64 {
        self.integrated_current_difference_c
    }

    pub(crate) fn total_energy_difference_j(&self) -> f64 {
        self.total_energy_difference_j
    }

    pub(crate) fn initial_endpoint_difference_a(&self) -> f64 {
        self.initial_endpoint_difference_a
    }

    pub(crate) fn final_endpoint_difference_a(&self) -> f64 {
        self.final_endpoint_difference_a
    }
}

/// Reference-precision rule of a held-out reference policy. `Fixed` is the
/// frozen full53/full54 rule. `ScaledRawDifferences` is the rule approved on
/// October 21, 2026 for the outer-twelfths policy: one tenth of each
/// comparison allowance, raw level differences only, and no static-control
/// activity magnitude gate (control convergence budgets still apply).
pub(crate) const UNEVEN_ACCEPTANCE_CHILD_TIMEOUT_S: u64 = 600;
pub(crate) const UNEVEN_ACCEPTANCE_RAW_BYTE_CAP: u64 = 48 * 1024 * 1024;
/// Each finished call keeps its raw cap, streams, deck, temporary and
/// artifact reservation (53 MiB), so 3,168 calls with the publication credit
/// need about 165 GiB. This bounds accounting; disk use is the storage
/// estimate, checked before launch and against the fixed reserve during it.
pub(crate) const UNEVEN_ACCEPTANCE_ATTEMPT_BYTE_CAP: u64 = 168 * 1024 * 1024 * 1024;
/// Conditions retried after the uneven held-out run's main pass, at most.
pub(crate) const UNEVEN_ACCEPTANCE_MAX_RETRIED_CONDITIONS: u64 = 16;
pub(crate) const UNEVEN_ACCEPTANCE_MAX_CHILD_INVOCATIONS: u64 =
    3024 + UNEVEN_ACCEPTANCE_MAX_RETRIED_CONDITIONS * 3 * 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum AcceptancePrecisionRule {
    #[default]
    Fixed,
    ScaledRawDifferences,
}

/// One fixed rung of the uneven-grid failed-point rerun
/// (`uneven_rerun` module). It changes only switching calls of its listed
/// conditions: TRTOL and VNTOL are scaled from the calibration recipe, and
/// `switch_matrix_solver` swaps that call's KLU/SPARSE choice.
/// `corner_step_ends` selects event comparison revision 15 for its conditions;
/// `retain_raws` keeps every validated condition's raw outputs;
/// `interior_probe` runs the fixed off-grid conditions of the interior probe
/// or the closer-slew pilot, as pilot kinds, instead of calibration nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RerunRung {
    pub(crate) id: char,
    pub(crate) truncation_scale: f64,
    pub(crate) voltage_scale: f64,
    pub(crate) switch_matrix_solver: bool,
    pub(crate) corner_step_ends: bool,
    pub(crate) retain_raws: bool,
    pub(crate) interior_probe: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UnevenRerun {
    pub(crate) rung: RerunRung,
    // (event, slew index, load index) in canonical order.
    pub(crate) conditions: Vec<(u16, u8, u8)>,
}

impl UnevenRerun {
    pub(crate) fn lists(&self, case: &CaseId) -> bool {
        self.conditions
            .contains(&(case.event().get(), case.slew_index(), case.load_index()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceProfile {
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    // A separate held-out profile may inherit fixed recipes while retaining
    // its own byte identity. This never changes the original profile object.
    acceptance_base_profile_sha256: Option<Sha256>,
    // A calibration-only pilot profile likewise inherits the base recipes.
    pilot_base_profile_sha256: Option<Sha256>,
    // So does the uneven-grid calibration profile, bound to its own inputs.
    calibration_base_profile_sha256: Option<Sha256>,
    // (event, slew index, load index) a pilot design may render; empty for
    // every other profile.
    pilot_coordinates: Vec<(u16, u8, u8)>,
    // One rung of the uneven-grid failed-point rerun; `None` elsewhere.
    uneven_rerun: Option<UnevenRerun>,
    // The uneven-grid calibration profile a held-out policy derives from;
    // `None` for every other profile, including the 7 x 7 held-out policies.
    acceptance_calibration_profile_sha256: Option<Sha256>,
    // The rerun rung a held-out reference retry renders its event calls with;
    // `None` for the main pass and every other profile.
    acceptance_retry: Option<RerunRung>,
    // Meaningful only for a held-out policy; it binds both choices.
    acceptance_precision_rule: AcceptancePrecisionRule,
    acceptance_held_out_set: HeldOutSet,
    /// A limit of its own for static controls; absent, they use the charge floor.
    static_control_quiescence_charge_c: Option<f64>,
    /// Event comparison revision 15 for every held-out reference of this
    /// policy, main pass and retries: set only by the refined held-out policy.
    acceptance_corner_step_ends: bool,
    /// Set only by the test-only `with_held_out_gates`.
    calibration_under_held_out_gates: bool,
    ngspice_version: String,
    ngspice_build: String,
    event_grids: Vec<EventGrid>,
    levels: Vec<RefinementLevel>,
    initial_control_recipe: StaticControlRecipe,
    final_control_recipe: StaticControlRecipe,
    settling_limits: SettlingLimits,
    trace_limits: TraceLimits,
    signal_floors: SignalFloors,
    event_numerical_budgets: EventNumericalBudgets,
    control_numerical_budgets: ControlNumericalBudgets,
    provisional: bool,
}

impl ReferenceProfile {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        inputs: &InputManifest,
        profile_sha256: Sha256,
        event_grids: Vec<EventGrid>,
        levels: Vec<RefinementLevel>,
        initial_control_recipe: StaticControlRecipe,
        final_control_recipe: StaticControlRecipe,
        settling_limits: SettlingLimits,
        trace_limits: TraceLimits,
        signal_floors: SignalFloors,
        event_numerical_budgets: EventNumericalBudgets,
        control_numerical_budgets: ControlNumericalBudgets,
    ) -> Result<Self> {
        if event_grids.len() != inputs.events().len()
            || event_grids
                .iter()
                .zip(inputs.events())
                .any(|(grid, event)| grid.event_id != event.id())
        {
            return Err(Error::case(
                "reference profile event grids must match the ordered validated input events",
            ));
        }
        if levels.len() != 3
            || levels
                .iter()
                .enumerate()
                .any(|(index, settings)| settings.level != index as u8)
        {
            return Err(Error::case(
                "reference profile must contain exactly ordered levels 0, 1, and 2",
            ));
        }
        if initial_control_recipe.state != StaticControlState::Initial
            || final_control_recipe.state != StaticControlState::Final
        {
            return Err(Error::case(
                "reference profile static-control recipes have the wrong endpoint state",
            ));
        }
        for grid in &event_grids {
            for window in [
                initial_control_recipe.settling_window,
                final_control_recipe.settling_window,
            ] {
                if window.start_s < grid.analysis_window.start_s
                    || window.end_s > grid.analysis_window.end_s
                {
                    return Err(Error::case(
                        "static-control settling windows must be covered by every event window",
                    ));
                }
            }
        }
        let maximum_crossing_margin_s = levels
            .iter()
            .map(RefinementLevel::maximum_timestep_s)
            .max_by(|left, right| left.total_cmp(right))
            .ok_or_else(|| Error::case("reference profile is missing refinement levels"))?;
        validate_event_window_separation(
            inputs,
            &event_grids,
            initial_control_recipe.settling_window,
            final_control_recipe.settling_window,
            maximum_crossing_margin_s,
        )?;
        validate_control_budget_ceilings(signal_floors, control_numerical_budgets)?;
        Ok(Self {
            input_manifest_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256,
            acceptance_base_profile_sha256: None,
            pilot_base_profile_sha256: None,
            calibration_base_profile_sha256: None,
            pilot_coordinates: Vec::new(),
            uneven_rerun: None,
            acceptance_calibration_profile_sha256: None,
            acceptance_retry: None,
            acceptance_precision_rule: AcceptancePrecisionRule::Fixed,
            acceptance_held_out_set: HeldOutSet::Quarter,
            static_control_quiescence_charge_c: None,
            acceptance_corner_step_ends: false,
            calibration_under_held_out_gates: false,
            ngspice_version: inputs.ngspice().version().to_owned(),
            ngspice_build: inputs.ngspice().build().to_owned(),
            event_grids,
            levels,
            initial_control_recipe,
            final_control_recipe,
            settling_limits,
            trace_limits,
            signal_floors,
            event_numerical_budgets,
            control_numerical_budgets,
            provisional: true,
        })
    }

    pub(crate) fn verify_inputs(&self, inputs: &InputManifest) -> Result<()> {
        if self.input_manifest_sha256 != *inputs.original_bytes_sha256() {
            return Err(Error::case(
                "reference profile does not match the original input manifest bytes",
            ));
        }
        // A held-out policy is bound to one coordinate set; calibration
        // profiles serve either set's predictions.
        if self.proposed_acceptance_reference()
            && inputs.held_out_set() != self.acceptance_held_out_set
        {
            return Err(Error::case(
                "held-out reference policy does not match the selected held-out set",
            ));
        }
        Ok(())
    }

    pub(crate) fn acceptance_precision_rule(&self) -> AcceptancePrecisionRule {
        self.acceptance_precision_rule
    }

    /// Only the outer-twelfths policy parser selects this rule and set.
    pub(crate) fn with_outer_twelfths_scaled_raw_policy(mut self) -> Result<Self> {
        if !self.proposed_acceptance_reference()
            || self.acceptance_precision_rule != AcceptancePrecisionRule::Fixed
        {
            return Err(Error::case(
                "the outer-twelfths rule applies only to a fresh held-out policy",
            ));
        }
        self.acceptance_precision_rule = AcceptancePrecisionRule::ScaledRawDifferences;
        self.acceptance_held_out_set = HeldOutSet::OuterTwelfths;
        Ok(self)
    }

    /// The strict upper limit on a static control's activity charge. It equals
    /// the charge floor except where a held-out policy sets its own.
    pub(crate) fn static_control_quiescence_charge_c(&self) -> f64 {
        self.static_control_quiescence_charge_c
            .unwrap_or(self.signal_floors.charge_floor_c())
    }

    /// How error messages name that limit. Earlier policies keep their text.
    pub(crate) fn static_control_limit_name(&self) -> &'static str {
        if self.static_control_quiescence_charge_c.is_some() {
            "static-control"
        } else {
            "charge-floor"
        }
    }

    /// Test fixtures only: a profile with its own static-control limit.
    #[cfg(test)]
    pub(crate) fn with_static_control_limit(&self, limit_c: f64) -> Self {
        let mut profile = self.clone();
        profile.static_control_quiescence_charge_c = Some(limit_c);
        profile
    }

    pub(crate) fn input_manifest_sha256(&self) -> &Sha256 {
        &self.input_manifest_sha256
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.profile_sha256
    }

    pub(crate) fn proposed_acceptance_reference(&self) -> bool {
        self.acceptance_base_profile_sha256.is_some()
    }

    /// References take the held-out checks: a held-out policy, or calibration
    /// traces in the pre-check replay.
    pub(crate) fn held_out_reference_checks(&self) -> bool {
        self.proposed_acceptance_reference() || self.calibration_under_held_out_gates
    }

    fn settings_profile_sha256(&self) -> &str {
        self.acceptance_base_profile_sha256
            .as_ref()
            .or(self.pilot_base_profile_sha256.as_ref())
            .or(self.calibration_base_profile_sha256.as_ref())
            .unwrap_or(&self.profile_sha256)
            .as_str()
    }

    pub(crate) fn pilot_reference(&self) -> bool {
        self.pilot_base_profile_sha256.is_some()
    }

    pub(crate) fn pilot_base_profile_sha256(&self) -> Option<&Sha256> {
        self.pilot_base_profile_sha256.as_ref()
    }

    /// The uneven-grid calibration profile (`uneven_grid` module).
    pub(crate) fn uneven_calibration(&self) -> bool {
        self.calibration_base_profile_sha256.is_some()
    }

    pub(crate) fn calibration_base_profile_sha256(&self) -> Option<&Sha256> {
        self.calibration_base_profile_sha256.as_ref()
    }

    /// A held-out reference policy derived from the uneven-grid calibration.
    pub(crate) fn uneven_acceptance(&self) -> bool {
        self.acceptance_calibration_profile_sha256.is_some()
    }

    pub(crate) fn acceptance_calibration_profile_sha256(&self) -> Option<&Sha256> {
        self.acceptance_calibration_profile_sha256.as_ref()
    }

    /// The rerun rung of a held-out reference retry, if this profile is one.
    pub(crate) fn acceptance_retry(&self) -> Option<&RerunRung> {
        self.acceptance_retry.as_ref()
    }

    /// The failed-point rerun rung this uneven-grid profile renders, if any.
    pub(crate) fn uneven_rerun(&self) -> Option<&UnevenRerun> {
        self.uneven_rerun.as_ref()
    }

    /// Event comparison revision 15 (corner step-end landmarks), selected by a
    /// failed-point rerun rung or by the refined held-out policy.
    pub(crate) fn corner_step_ends(&self) -> bool {
        self.acceptance_corner_step_ends
            || self
                .uneven_rerun
                .as_ref()
                .is_some_and(|rerun| rerun.rung.corner_step_ends)
    }

    /// Reference signatures record how far the saved row lies from the raw
    /// trace. Held-out references gate on it. The interior probe keeps it,
    /// because it removes its raws and grades against rows.
    pub(crate) fn records_row_residuals(&self) -> bool {
        self.held_out_reference_checks() || self.interior_probe()
    }

    /// This rerun rung runs fixed off-grid conditions, the interior probe's or
    /// the closer-slew pilot's. They are pilot kinds, not calibration conditions.
    pub(crate) fn interior_probe(&self) -> bool {
        self.uneven_rerun
            .as_ref()
            .is_some_and(|rerun| rerun.rung.interior_probe)
    }

    /// Test only: a rerun subset on a synthetic profile, to exercise the
    /// coordinator's subset collection without the uneven-grid recipes.
    #[cfg(test)]
    pub(crate) fn with_test_uneven_rerun(mut self, rerun: UnevenRerun) -> Self {
        self.uneven_rerun = Some(rerun);
        self
    }

    /// Conditions of this pilot design; empty unless `pilot_reference()`.
    pub(crate) fn pilot_coordinates(&self) -> &[(u16, u8, u8)] {
        &self.pilot_coordinates
    }

    /// Events of this pilot design, in design order.
    pub(crate) fn pilot_events(&self) -> Vec<u16> {
        let mut events: Vec<u16> = Vec::new();
        for (event, _, _) in &self.pilot_coordinates {
            if !events.contains(event) {
                events.push(*event);
            }
        }
        events
    }

    /// Calibration-only pilot profile from the candidate54 calibration base:
    /// its own identity, the base's recipes and limits, every event window
    /// extended from +8 ns to `end_s` on the same 8 ps grid, and the
    /// final-state average over the last nanosecond. Only the separately
    /// parsed pilot policy calls this.
    pub(crate) fn for_pilot(
        &self,
        identity: Sha256,
        end_s: f64,
        coordinates: Vec<(u16, u8, u8)>,
    ) -> Result<Self> {
        self.for_pilot_design(
            identity,
            end_s,
            TraceLimits::try_new(PILOT_RAW_BYTE_CAP, self.trace_limits.maximum_samples())?,
            coordinates,
        )
    }

    /// The pilot derivation for one fixed design: its window end, parser
    /// limits (equal to its run limits) and the exact conditions it may
    /// render.
    pub(crate) fn for_pilot_design(
        &self,
        identity: Sha256,
        end_s: f64,
        trace_limits: TraceLimits,
        coordinates: Vec<(u16, u8, u8)>,
    ) -> Result<Self> {
        if self.proposed_acceptance_reference()
            || self.pilot_reference()
            || self.profile_sha256.as_str()
                != super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
            || identity == self.profile_sha256
            || !(end_s > 8e-9 && end_s <= 48e-9)
            || coordinates.is_empty()
            || coordinates.iter().any(|(event, _, _)| *event == 34)
        {
            return Err(Error::case(
                "the pilot requires the candidate54 calibration base and a longer window",
            ));
        }
        let mut profile = self.with_extended_window(end_s)?;
        // The parser limits must equal the design's run limits.
        profile.trace_limits = trace_limits;
        profile.pilot_coordinates = coordinates;
        profile.pilot_base_profile_sha256 = Some(self.profile_sha256.clone());
        profile.profile_sha256 = identity;
        Ok(profile)
    }

    /// Every event window extended from +8 ns to `end_s` on the same 8 ps grid,
    /// with the final-state average over the last nanosecond. Identities are
    /// unchanged; callers set them.
    fn with_extended_window(&self, end_s: f64) -> Result<Self> {
        const STEP_PS: i64 = 8;
        let end_ps = (end_s * 1e12).round() as i64;
        if end_ps % STEP_PS != 0 || (end_ps as f64 * 1e-12 - end_s).abs() > 1e-21 {
            return Err(Error::case("extended window must end on the 8 ps grid"));
        }
        let mut profile = self.clone();
        for grid in &mut profile.event_grids {
            let last = *grid.time_grid_s.last().unwrap();
            let before = grid.time_grid_s[grid.time_grid_s.len() - 2];
            if grid.analysis_window.end_s != 8e-9
                || last != 8e-9
                || ((last - before) * 1e12 - STEP_PS as f64).abs() > 1e-6
            {
                return Err(Error::case(
                    "extended-window base event grids must end at +8 ns on the 8 ps grid",
                ));
            }
            let mut time_grid_s = grid.time_grid_s.clone();
            for ps in (8_000 + STEP_PS..=end_ps).step_by(STEP_PS as usize) {
                time_grid_s.push(
                    format!("{ps}e-12")
                        .parse()
                        .map_err(|_| Error::case("extended time grid point is invalid"))?,
                );
            }
            *grid = EventGrid::try_new(
                grid.event_id,
                grid.nominal_event_origin_s,
                Window::try_new(grid.analysis_window.start_s, end_s)?,
                grid.preparation_settle_s,
                grid.preparation_settling_window,
                time_grid_s,
            )?;
        }
        let start_s: f64 = format!("{}e-12", end_ps - 1000)
            .parse()
            .map_err(|_| Error::case("extended settling window is invalid"))?;
        profile.final_control_recipe.settling_window = Window::try_new(start_s, end_s)?;
        Ok(profile)
    }

    /// Uneven-grid calibration profile from the candidate54 calibration base:
    /// its own identity, the base's recipes, the uneven-grid or refined-grid
    /// inputs, the
    /// pilot's -8 to +16 ns window with the final-state average over +15 to
    /// +16 ns, and parser limits equal to the run limits. Only the separately
    /// parsed uneven-grid policy calls this.
    pub(crate) fn for_uneven_calibration(
        &self,
        identity: Sha256,
        inputs: &InputManifest,
        trace_limits: TraceLimits,
    ) -> Result<Self> {
        if self.proposed_acceptance_reference()
            || self.pilot_reference()
            || self.uneven_calibration()
            || self.profile_sha256.as_str()
                != super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
            || self.input_manifest_sha256.as_str()
                != super::process::CALIBRATION_FINE_GRID_R2_INPUT_SHA256
            || !matches!(
                (
                    inputs.original_bytes_sha256().as_str(),
                    inputs.calibration_grid()
                ),
                (
                    super::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
                    CalibrationGrid::UnevenFactorTwo
                ) | (
                    super::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256,
                    CalibrationGrid::UnevenRefined
                )
            )
            || identity == self.profile_sha256
        {
            return Err(Error::case(
                "the uneven-grid calibration requires the candidate54 base and its exact inputs",
            ));
        }
        let mut profile = self.with_extended_window(16e-9)?;
        profile.trace_limits = trace_limits;
        profile.input_manifest_sha256 = inputs.original_bytes_sha256().clone();
        profile.calibration_base_profile_sha256 = Some(self.profile_sha256.clone());
        profile.profile_sha256 = identity;
        Ok(profile)
    }

    /// One rung of the failed-point rerun, from the exact uneven-grid
    /// calibration profile: the rerun policy's identity (shared by its rungs),
    /// the rung's switching recipe and the conditions it renders. Everything
    /// else, including every control recipe, check and limit, is inherited.
    /// Only the separately parsed rerun policy calls this.
    pub(crate) fn for_uneven_rerun(&self, identity: Sha256, rerun: UnevenRerun) -> Result<Self> {
        let digest = |bytes: &[u8]| format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(bytes));
        let calibration = [
            digest(super::uneven_grid::POLICY_BYTES),
            digest(super::uneven_grid::REFINED_POLICY_BYTES),
        ];
        if !self.uneven_calibration()
            || self.uneven_rerun.is_some()
            || !calibration.contains(&self.profile_sha256.as_str().to_owned())
            || identity == self.profile_sha256
            || rerun.conditions.is_empty()
        {
            return Err(Error::case(
                "the failed-point rerun requires the exact uneven-grid calibration profile",
            ));
        }
        let mut profile = self.clone();
        profile.uneven_rerun = Some(rerun);
        profile.profile_sha256 = identity;
        Ok(profile)
    }

    /// Only the separately parsed, fixed acceptance policy calls this adapter.
    /// Native admission remains a different capability. All inherited recipe
    /// selectors use the base identity; trace provenance uses the new identity.
    pub(crate) fn for_proposed_acceptance_reference(&self, identity: Sha256) -> Result<Self> {
        if self.proposed_acceptance_reference()
            || self.profile_sha256.as_str()
                != super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
            || identity == self.profile_sha256
        {
            return Err(Error::case(
                "acceptance references require the original full53 base profile",
            ));
        }
        let mut profile = self.clone();
        profile.acceptance_base_profile_sha256 = Some(self.profile_sha256.clone());
        profile.profile_sha256 = identity;
        profile.with_acceptance_reference_precision()
    }

    /// The uneven grid's held-out reference policy, from the exact uneven-grid
    /// calibration profile: its window, settling and trace limits, the same
    /// candidate54 default recipes (no coordinate overrides, as in that
    /// calibration), the 7 x 7 held-out floors and budgets and the October 21
    /// scaled raw-difference rule on the uneven cell-centre set. Recipe
    /// selectors keep resolving to candidate54, as for the calibration; the
    /// calibration identity is kept separately. Only the separately parsed
    /// uneven held-out policies call this. The refined drawn set derives from
    /// the exact refined calibration profile instead, and its policy compares
    /// every event reference by revision 15 (`corner_step_ends`).
    pub(crate) fn for_uneven_acceptance_reference(
        &self,
        identity: Sha256,
        held_out_set: HeldOutSet,
        static_control_quiescence_charge_c: Option<f64>,
    ) -> Result<Self> {
        let digest = |bytes: &[u8]| format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(bytes));
        let calibration = if held_out_set.is_refined() {
            digest(super::uneven_grid::REFINED_POLICY_BYTES)
        } else {
            digest(super::uneven_grid::POLICY_BYTES)
        };
        let base = self.calibration_base_profile_sha256.clone();
        if !self.uneven_calibration()
            || self.uneven_rerun.is_some()
            || self.pilot_reference()
            || self.proposed_acceptance_reference()
            || self.profile_sha256.as_str() != calibration
            || base.as_ref().map(Sha256::as_str)
                != Some(super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256)
            || identity == self.profile_sha256
            || !(held_out_set.is_uneven() || held_out_set.is_refined())
        {
            return Err(Error::case(
                "the uneven held-out policy requires the exact uneven-grid calibration profile",
            ));
        }
        let mut profile = self.clone();
        profile.acceptance_base_profile_sha256 = base;
        profile.calibration_base_profile_sha256 = None;
        profile.acceptance_calibration_profile_sha256 = Some(self.profile_sha256.clone());
        profile.profile_sha256 = identity;
        let mut profile = profile.with_acceptance_reference_precision()?;
        profile.acceptance_precision_rule = AcceptancePrecisionRule::ScaledRawDifferences;
        profile.acceptance_held_out_set = held_out_set;
        profile.static_control_quiescence_charge_c = static_control_quiescence_charge_c;
        profile.acceptance_corner_step_ends = held_out_set.is_refined();
        Ok(profile)
    }

    /// Pre-check replay only: this calibration profile with `held_out`'s
    /// floors, budgets, control limit and precision rule, and its stricter
    /// reference path. Recipes, case kinds and identities stay the
    /// calibration's, so calibration traces can take a held-out reference's
    /// checks.
    #[cfg(test)]
    pub(crate) fn with_held_out_gates(&self, held_out: &Self) -> Self {
        let mut profile = self.clone();
        profile.signal_floors = held_out.signal_floors;
        profile.event_numerical_budgets = held_out.event_numerical_budgets;
        profile.control_numerical_budgets = held_out.control_numerical_budgets;
        profile.static_control_quiescence_charge_c = held_out.static_control_quiescence_charge_c;
        profile.acceptance_precision_rule = held_out.acceptance_precision_rule;
        profile.acceptance_corner_step_ends = held_out.acceptance_corner_step_ends;
        profile.calibration_under_held_out_gates = true;
        profile.provisional = held_out.provisional;
        profile
    }

    /// A retry of the uneven held-out policy: the same identity, with `rung`
    /// applied to held-out event calls only. Only the uneven acceptance
    /// coordinator calls this, with the fixed rungs a, b and c.
    pub(crate) fn with_acceptance_retry(&self, rung: RerunRung) -> Result<Self> {
        if !self.uneven_acceptance()
            || self.acceptance_retry.is_some()
            || rung.corner_step_ends
            || rung.retain_raws
            || rung.interior_probe
        {
            return Err(Error::case(
                "a held-out retry applies one switching rung to the uneven held-out policy",
            ));
        }
        let mut profile = self.clone();
        profile.acceptance_retry = Some(rung);
        Ok(profile)
    }

    fn with_acceptance_reference_precision(self) -> Result<Self> {
        let mut profile = self;
        profile.signal_floors = SignalFloors::try_new(1e-6, 10e-6, 0.02e-15)?;
        profile.event_numerical_budgets =
            EventNumericalBudgets::try_new(1e-6, 2e-18, 1.8e-18, 1e-6)?;
        profile.control_numerical_budgets =
            ControlNumericalBudgets::try_new(1e-10, 2e-18, 1.8e-18, 1e-10, 1e-10)?;
        validate_control_budget_ceilings(profile.signal_floors, profile.control_numerical_budgets)?;
        profile.provisional = false;
        Ok(profile)
    }

    pub(crate) fn long_preparation_diagnostic(&self) -> bool {
        self.settings_profile_sha256() == super::process::LONG_PREPARATION_DIAGNOSTIC_PROFILE_SHA256
    }

    pub(crate) fn long_preparation_calibration(&self) -> bool {
        self.settings_profile_sha256()
            == super::process::CALIBRATION_LONG_PREPARATION_PROFILE_SHA256
            || self.edf_switching_precision()
    }

    pub(crate) fn recovery_arm(&self) -> Option<super::recovery::RecoveryArm> {
        super::recovery::RecoveryArm::from_profile_sha256(self.settings_profile_sha256())
    }

    pub(crate) fn source_point_calibration_arm(&self) -> Option<super::recovery::RecoveryArm> {
        super::recovery::RecoveryArm::from_calibration_profile_sha256(
            self.settings_profile_sha256(),
        )
    }

    pub(crate) fn source_point_calibration(&self) -> bool {
        self.source_point_calibration_arm().is_some()
    }

    pub(crate) fn cell_truncation_calibration(&self) -> bool {
        self.settings_profile_sha256() == super::process::CALIBRATION_CELL_TRUNCATION_PROFILE_SHA256
    }

    pub(crate) fn clock_truncation_calibration(&self) -> bool {
        self.settings_profile_sha256()
            == super::process::CALIBRATION_CLOCK_TRUNCATION_PROFILE_SHA256
    }

    pub(crate) fn clock_balance_calibration(&self) -> bool {
        self.settings_profile_sha256() == super::process::CALIBRATION_CLOCK_BALANCE_PROFILE_SHA256
    }

    pub(crate) fn clock_selective_midpoint_calibration(&self) -> bool {
        matches!(
            self.settings_profile_sha256(),
            super::process::CALIBRATION_CLOCK_SELECTIVE_MIDPOINT_PROFILE_SHA256
                | super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
        )
    }

    pub(crate) fn nand_baseline_calibration(&self) -> bool {
        self.settings_profile_sha256() == super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
    }

    pub(crate) fn five_case_probe(&self) -> bool {
        self.settings_profile_sha256() == super::recovery::FIVE_CASE_PROFILE_SHA256
    }

    pub(crate) fn full51_precision_arm(&self) -> Option<super::full51_precision::Arm> {
        super::full51_precision::Arm::from_profile(self.settings_profile_sha256())
    }

    /// Production promotion shares the passing arm's settings, not its admission scope.
    pub(crate) fn source_point_settings(&self) -> Option<super::recovery::RecoveryArm> {
        if let Some(arm) = self.source_point_calibration_arm() {
            Some(arm)
        } else if self.five_case_probe()
            || self
                .full51_precision_arm()
                .is_some_and(|arm| arm.is_candidate())
        {
            Some(super::recovery::RecoveryArm::MuxChargeQuarterClock125fs)
        } else {
            self.recovery_arm().filter(|arm| arm.source_point())
        }
    }

    pub(crate) fn edf_switching_precision(&self) -> bool {
        self.settings_profile_sha256()
            == super::process::CALIBRATION_LONG_PREPARATION_EDF_PRECISION_PROFILE_SHA256
            || self.source_point_calibration()
            || self.five_case_probe()
            || self
                .full51_precision_arm()
                .is_some_and(|arm| arm.is_candidate())
    }

    /// These exact profiles inherit numerical and representation policies.
    /// Its provenance/review identities always remain the original profile hash.
    pub(crate) fn policy_sha256(&self) -> &str {
        if self.long_preparation_diagnostic()
            || self.long_preparation_calibration()
            || self.recovery_arm().is_some()
        {
            super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        } else {
            self.settings_profile_sha256()
        }
    }

    pub(crate) fn ngspice_command_header(&self) -> String {
        // rawfile.c prints Spice_Build_Date here, not the manifest's compiled
        // feature list. The pinned amended executable has an empty build date;
        // exact input/profile identities keep this correction off legacy routes.
        if super::process::corrected_r2_profile(self) {
            return "ngspice-47, Build ".to_owned();
        }
        format!(
            "ngspice-{}, Build {}",
            self.ngspice_version, self.ngspice_build
        )
    }

    pub(crate) fn event_grid(&self, event_id: EventId) -> Result<&EventGrid> {
        self.event_grids
            .iter()
            .find(|grid| grid.event_id == event_id)
            .ok_or_else(|| {
                Error::case(format!(
                    "reference profile is missing event {}",
                    event_id.get()
                ))
            })
    }

    pub(crate) fn level(&self, level: usize) -> Result<&RefinementLevel> {
        self.levels
            .get(level)
            .filter(|settings| settings.level as usize == level)
            .ok_or_else(|| Error::case("reference profile level must be 0, 1, or 2"))
    }

    pub(crate) fn initial_control_recipe(&self) -> &StaticControlRecipe {
        &self.initial_control_recipe
    }

    pub(crate) fn final_control_recipe(&self) -> &StaticControlRecipe {
        &self.final_control_recipe
    }

    pub(crate) fn settling_limits(&self) -> &SettlingLimits {
        &self.settling_limits
    }

    pub(crate) fn trace_limits(&self) -> TraceLimits {
        self.trace_limits
    }

    pub(crate) fn signal_floors(&self) -> SignalFloors {
        self.signal_floors
    }

    pub(crate) fn event_numerical_budgets(&self) -> EventNumericalBudgets {
        self.event_numerical_budgets
    }

    pub(crate) fn control_numerical_budgets(&self) -> ControlNumericalBudgets {
        self.control_numerical_budgets
    }

    /// The exact guard profile separates post-preparation quiet time from move
    /// spacing/ramp width. Earlier profiles retain their original timing.
    pub(crate) fn preparation_guard_s(&self, grid: &EventGrid) -> f64 {
        if self.long_preparation_diagnostic()
            || self.long_preparation_calibration()
            || self.recovery_arm().is_some()
        {
            return 1e-8;
        }
        if matches!(
            self.policy_sha256(),
            super::process::CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
        ) {
            1e-9
        } else {
            grid.preparation_settle_s()
        }
    }

    /// Exact native format for the pinned little-endian ngspice executable.
    /// Earlier profiles continue to require their original ASCII representation.
    pub(crate) fn binary_native_raw(&self) -> bool {
        super::process::calibration_r2_input_hash(self.input_manifest_sha256.as_str())
            && matches!(self.policy_sha256(), super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256)
    }

    /// Align each jump found at only one level with its counterpart at the other.
    pub(crate) fn unmatched_jump_alignment(&self) -> bool {
        super::process::calibration_r2_input_hash(self.input_manifest_sha256.as_str())
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
            )
    }

    /// Use independently resolved half-amplitude times for paired raw features.
    pub(crate) fn feature_crossing_timing(&self) -> bool {
        super::process::calibration_r2_input_hash(self.input_manifest_sha256.as_str())
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            )
    }
    /// Preserve independently resolved crossings only for isolated raw features.
    pub(crate) fn isolated_crossing_timing(&self) -> bool {
        matches!(
            self.policy_sha256(),
            super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        )
    }

    /// Resolve distinct turning points of independently bounded raw excursions.
    pub(crate) fn subfeature_timing(&self) -> bool {
        super::process::calibration_r2_input_hash(self.input_manifest_sha256.as_str())
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            )
    }

    /// Also retain timing landmarks for fast changes wider than the jump support.
    pub(crate) fn wide_feature_alignment(&self) -> bool {
        super::process::calibration_r2_input_hash(self.input_manifest_sha256.as_str())
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn supplemental_raw_timing(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn cluster_edge_estimation(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn raw_excursion_timing(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn aggregate_current_steps(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn mixed_current_comparison(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn retain_raw_excursions(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn input_corner_anchoring(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn raw_current_comparison_first(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn discontinuous_local_slopes(&self) -> bool {
        self.discontinuous_current()
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    pub(crate) fn discontinuous_current(&self) -> bool {
        super::process::calibration_r2_input_hash(self.input_manifest_sha256.as_str())
            && matches!(
                self.policy_sha256(),
                super::process::CALIBRATION_DISCONTINUOUS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_NEWTON_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256 | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256 | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256 | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256 | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256 | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
 | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                    | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
            )
    }

    /// Only exact calibration profiles enable the fixed per-cell policy.
    /// The fixed cell policy's matrix solver: KLU for NAND and, under the
    /// exact clock-buffer KLU profile, for the clock buffer; SPARSE otherwise.
    pub(crate) fn klu_cell(&self, cell: Option<super::Cell>) -> bool {
        self.cell_numerical_policy()
            && (cell == Some(super::Cell::Nand2_1)
                || (cell == Some(super::Cell::Clkbuf16)
                    && self.policy_sha256()
                        == super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256))
    }

    pub(crate) fn cell_numerical_policy(&self) -> bool {
        matches!(
            self.policy_sha256(),
            super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        )
    }

    /// The raw-preserving corner amendment belongs only to exact profiles.
    pub(crate) fn finite_corner_retention(&self) -> bool {
        matches!(
            self.policy_sha256(),
            super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        )
    }

    pub(crate) fn is_provisional(&self) -> bool {
        self.provisional
    }
}

fn validate_event_window_separation(
    inputs: &InputManifest,
    event_grids: &[EventGrid],
    initial_window: Window,
    final_window: Window,
    maximum_crossing_margin_s: f64,
) -> Result<()> {
    validate_positive_finite(
        maximum_crossing_margin_s,
        "reference profile maximum crossing margin",
    )?;
    for (grid, event) in event_grids.iter().zip(inputs.events()) {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case("reference profile event cell is absent from metadata"))?;
        let thresholds = match event.edge() {
            Edge::Rise => metadata.rise_slew_thresholds(),
            Edge::Fall => metadata.fall_slew_thresholds(),
        };
        let threshold_span = thresholds.high_fraction() - thresholds.low_fraction();
        if !threshold_span.is_finite() || threshold_span <= 0.0 {
            return Err(Error::case(
                "reference profile event slew threshold span is not positive and finite",
            ));
        }
        let full_ramp_s = metadata.legal_slew().maximum_s() / threshold_span;
        if !full_ramp_s.is_finite() || full_ramp_s <= 0.0 {
            return Err(Error::case(
                "reference profile widest measured input ramp is not positive and finite",
            ));
        }
        let half_ramp_s = full_ramp_s / 2.0;
        if !half_ramp_s.is_finite() || half_ramp_s <= 0.0 {
            return Err(Error::case(
                "reference profile half of the widest measured input ramp is not positive and finite",
            ));
        }
        let nominal_origin_s = grid.nominal_event_origin_s();
        let earliest_ramp_start_s = nominal_origin_s - half_ramp_s;
        let latest_ramp_end_s = nominal_origin_s + half_ramp_s;
        let initial_end_s = nominal_origin_s + initial_window.end_s();
        let final_start_s = nominal_origin_s + final_window.start_s();
        let preparation_end_s = nominal_origin_s + grid.preparation_settling_window().end_s();
        let before_ramp_limit_s = earliest_ramp_start_s - maximum_crossing_margin_s;
        let after_ramp_limit_s = latest_ramp_end_s + maximum_crossing_margin_s;
        for (label, value) in [
            ("earliest measured input ramp start", earliest_ramp_start_s),
            ("latest measured input ramp end", latest_ramp_end_s),
            ("initial settling window end", initial_end_s),
            ("final settling window start", final_start_s),
            ("preparation settling window end", preparation_end_s),
            ("initial/preparation ramp boundary", before_ramp_limit_s),
            ("final ramp boundary", after_ramp_limit_s),
        ] {
            if !value.is_finite() {
                return Err(Error::case(format!(
                    "reference profile {label} is not finite"
                )));
            }
        }
        if initial_end_s >= before_ramp_limit_s {
            return Err(Error::case(
                "initial settling window must end before the widest measured input ramp and crossing margin",
            ));
        }
        if preparation_end_s >= before_ramp_limit_s {
            return Err(Error::case(
                "preparation settling window must end before the widest measured input ramp and crossing margin",
            ));
        }
        if final_start_s <= after_ramp_limit_s {
            return Err(Error::case(
                "final settling window must start after the widest measured input ramp and crossing margin",
            ));
        }
    }
    Ok(())
}

fn validate_control_budget_ceilings(
    signal_floors: SignalFloors,
    control_numerical_budgets: ControlNumericalBudgets,
) -> Result<()> {
    let current_ceiling_a = signal_floors.current_floor_a() / 10.0;
    validate_positive_finite(current_ceiling_a, "control current budget ceiling")?;
    let charge_ceiling_c = signal_floors.charge_floor_c() / 10.0;
    validate_positive_finite(charge_ceiling_c, "control charge budget ceiling")?;
    let energy_numerator_j = 1.8 * signal_floors.charge_floor_c();
    if !energy_numerator_j.is_finite() {
        return Err(Error::case(
            "control energy budget ceiling overflows from the charge floor",
        ));
    }
    let energy_ceiling_j = energy_numerator_j / 10.0;
    validate_positive_finite(energy_ceiling_j, "control energy budget ceiling")?;

    for (field, budget, ceiling) in [
        (
            "maximum current difference",
            control_numerical_budgets.maximum_current_difference_a(),
            current_ceiling_a,
        ),
        (
            "integrated current difference",
            control_numerical_budgets.integrated_current_difference_c(),
            charge_ceiling_c,
        ),
        (
            "total energy difference",
            control_numerical_budgets.total_energy_difference_j(),
            energy_ceiling_j,
        ),
        (
            "initial endpoint difference",
            control_numerical_budgets.initial_endpoint_difference_a(),
            current_ceiling_a,
        ),
        (
            "final endpoint difference",
            control_numerical_budgets.final_endpoint_difference_a(),
            current_ceiling_a,
        ),
    ] {
        if budget > ceiling {
            return Err(Error::case(format!(
                "control {field} exceeds its floor-derived ceiling"
            )));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ObservedSettings {
    operating_temperature_c: f64,
    process: Process,
    tt_section: String,
    compatibility_settings: Vec<CompatibilitySetting>,
    integration_method: IntegrationMethod,
    maximum_timestep_s: f64,
    relative_tolerance: f64,
    absolute_tolerance_a: f64,
}

impl ObservedSettings {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        operating_temperature_c: f64,
        process: Process,
        tt_section: String,
        compatibility_settings: Vec<CompatibilitySetting>,
        integration_method: IntegrationMethod,
        maximum_timestep_s: f64,
        relative_tolerance: f64,
        absolute_tolerance_a: f64,
    ) -> Result<Self> {
        validate_finite(operating_temperature_c, "observed operating_temperature_c")?;
        let tt_section = validate_observed_tt_section(tt_section)?;
        validate_observed_compatibility_settings(&compatibility_settings)?;
        validate_positive_finite(maximum_timestep_s, "observed maximum_timestep_s")?;
        validate_positive_finite(relative_tolerance, "observed relative_tolerance")?;
        validate_positive_finite(absolute_tolerance_a, "observed absolute_tolerance_a")?;
        Ok(Self {
            operating_temperature_c,
            process,
            tt_section,
            compatibility_settings,
            integration_method,
            maximum_timestep_s,
            relative_tolerance,
            absolute_tolerance_a,
        })
    }
}

fn validate_observed_tt_section(value: String) -> Result<String> {
    let mut bytes = value.bytes();
    if value.len() > 80
        || !matches!(bytes.next(), Some(byte) if byte.is_ascii_alphabetic())
        || !bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(Error::case(
            "observed TT section must use the validated portable section spelling",
        ));
    }
    Ok(value)
}

fn validate_observed_compatibility_settings(settings: &[CompatibilitySetting]) -> Result<()> {
    if settings.is_empty() || settings.len() > MAX_COMPATIBILITY_SETTINGS {
        return Err(Error::case(
            "observed compatibility settings are empty or exceed the input bound",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for setting in settings {
        if !seen.insert(setting.key.as_str()) {
            return Err(Error::case("observed compatibility settings repeat a key"));
        }
    }
    Ok(())
}

/// The part of an R2 native diagnostic that can be established before the raw
/// trace is inspected.  It deliberately has no `tt_section` or maximum-step
/// field: the Liberty corner is only characterization metadata, and the
/// maximum-step claim needs the separate deck/source/raw composite proof.
///
/// This is a portable typed record for a later per-call package, not a full
/// `EffectiveSettingsEvidence` and not a native-result claim on its own.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct DirectSourceRuntimeSettingsEvidence {
    /// Private verifier context; retained JSON keeps the existing portable facts.
    #[serde(skip)]
    invocation_context: (Option<Cell>, Option<CaseKind>),
    operating_temperature_c: f64,
    process: Process,
    direct_model_selection_id: String,
    compatibility_settings: Vec<CompatibilitySetting>,
    integration_method: IntegrationMethod,
    relative_tolerance: f64,
    absolute_tolerance_a: f64,
    diagnostic_stdout_sha256: Sha256,
    diagnostic_stderr_sha256: Sha256,
}

impl DirectSourceRuntimeSettingsEvidence {
    pub(crate) fn with_verified_invocation_context(
        mut self,
        cell: Option<Cell>,
        kind: Option<CaseKind>,
    ) -> Self {
        self.invocation_context = (cell, kind);
        self
    }

    /// Construct only after the R2 native diagnostic has been fully bound to
    /// the manifest/profile.  The native diagnostic owns parsing and the
    /// source-defined rounded-value checks; this constructor retains the
    /// resulting exact typed facts without inventing a Liberty model section
    /// or an effective maximum timestep.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_verified_r2_diagnostic(
        operating_temperature_c: f64,
        process: Process,
        direct_model_selection_id: String,
        compatibility_settings: Vec<CompatibilitySetting>,
        integration_method: IntegrationMethod,
        relative_tolerance: f64,
        absolute_tolerance_a: f64,
        diagnostic_stdout_sha256: Sha256,
        diagnostic_stderr_sha256: Sha256,
    ) -> Result<Self> {
        validate_finite(
            operating_temperature_c,
            "R2 direct diagnostic operating_temperature_c",
        )?;
        validate_identifier(
            &direct_model_selection_id,
            "R2 direct diagnostic model-selection id",
        )?;
        validate_observed_compatibility_settings(&compatibility_settings)?;
        validate_positive_finite(
            relative_tolerance,
            "R2 direct diagnostic relative_tolerance",
        )?;
        validate_positive_finite(
            absolute_tolerance_a,
            "R2 direct diagnostic absolute_tolerance_a",
        )?;
        Ok(Self {
            invocation_context: (None, None),
            operating_temperature_c,
            process,
            direct_model_selection_id,
            compatibility_settings,
            integration_method,
            relative_tolerance,
            absolute_tolerance_a,
            diagnostic_stdout_sha256,
            diagnostic_stderr_sha256,
        })
    }

    pub(crate) fn operating_temperature_c(&self) -> f64 {
        self.operating_temperature_c
    }

    pub(crate) fn process(&self) -> Process {
        self.process
    }

    pub(crate) fn legacy_tt_section(&self) -> Option<&str> {
        None
    }

    pub(crate) fn direct_model_selection_id(&self) -> Option<&str> {
        Some(&self.direct_model_selection_id)
    }

    pub(crate) fn compatibility_settings(&self) -> &[CompatibilitySetting] {
        &self.compatibility_settings
    }

    pub(crate) fn integration_method(&self) -> IntegrationMethod {
        self.integration_method
    }

    pub(crate) fn relative_tolerance(&self) -> f64 {
        self.relative_tolerance
    }

    pub(crate) fn absolute_tolerance_a(&self) -> f64 {
        self.absolute_tolerance_a
    }

    pub(crate) fn diagnostic_stdout_sha256(&self) -> &Sha256 {
        &self.diagnostic_stdout_sha256
    }

    pub(crate) fn diagnostic_stderr_sha256(&self) -> &Sha256 {
        &self.diagnostic_stderr_sha256
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EffectiveSettingsEvidence {
    operating_temperature_c: f64,
    process: Process,
    legacy_tt_section: Option<String>,
    direct_model_selection_id: Option<String>,
    compatibility_settings: Vec<CompatibilitySetting>,
    integration_method: IntegrationMethod,
    maximum_timestep_s: f64,
    relative_tolerance: f64,
    absolute_tolerance_a: f64,
    diagnostic_stdout_sha256: Sha256,
    diagnostic_stderr_sha256: Sha256,
}

impl EffectiveSettingsEvidence {
    pub(crate) fn try_new(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: u8,
        observed: ObservedSettings,
        diagnostic_stdout_sha256: Sha256,
        diagnostic_stderr_sha256: Sha256,
    ) -> Result<Self> {
        if inputs.native_input_recipe().is_some() {
            return Err(Error::case(
                "R2 direct-source settings cannot be represented as a Liberty TT section",
            ));
        }
        profile.verify_inputs(inputs)?;
        let expected_level = profile.level(usize::from(level))?;
        let first_cell = inputs
            .cells
            .first()
            .ok_or_else(|| Error::case("input manifest has no cell operating point"))?;
        if inputs.cells.iter().any(|cell| {
            cell.temperature_c != first_cell.temperature_c || cell.process != first_cell.process
        }) {
            return Err(Error::case(
                "input manifest does not have one shared operating point",
            ));
        }
        if observed.operating_temperature_c != first_cell.temperature_c {
            return Err(Error::case(
                "observed operating temperature does not match the input manifest",
            ));
        }
        if observed.process != first_cell.process {
            return Err(Error::case(
                "observed process does not match the input manifest",
            ));
        }
        if observed.tt_section != inputs.tt_section {
            return Err(Error::case(
                "observed TT section does not match the input manifest",
            ));
        }
        if !same_compatibility_settings(
            &observed.compatibility_settings,
            &inputs.ngspice.compatibility_settings,
        ) {
            return Err(Error::case(
                "observed compatibility settings do not match the input manifest",
            ));
        }
        if observed.integration_method != expected_level.integration_method {
            return Err(Error::case(
                "observed integration method does not match the reference profile level",
            ));
        }
        if observed.maximum_timestep_s != expected_level.maximum_timestep_s {
            return Err(Error::case(
                "observed maximum timestep does not match the reference profile level",
            ));
        }
        if observed.relative_tolerance != expected_level.relative_tolerance {
            return Err(Error::case(
                "observed relative tolerance does not match the reference profile level",
            ));
        }
        if observed.absolute_tolerance_a != expected_level.absolute_tolerance_a {
            return Err(Error::case(
                "observed absolute current tolerance does not match the reference profile level",
            ));
        }
        Ok(Self {
            operating_temperature_c: observed.operating_temperature_c,
            process: observed.process,
            legacy_tt_section: Some(observed.tt_section),
            direct_model_selection_id: None,
            compatibility_settings: observed.compatibility_settings,
            integration_method: observed.integration_method,
            maximum_timestep_s: observed.maximum_timestep_s,
            relative_tolerance: observed.relative_tolerance,
            absolute_tolerance_a: observed.absolute_tolerance_a,
            diagnostic_stdout_sha256,
            diagnostic_stderr_sha256,
        })
    }

    /// Join the exact R2 direct-source diagnostic to the validated profile
    /// before a canonical deck proof is consumed by `RunContext`.  R2 does
    /// not have a loaded Liberty model section, so this preserves that fact
    /// as `None` rather than inventing one from characterization metadata.
    pub(crate) fn from_verified_r2_direct_source(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: u8,
        direct: DirectSourceRuntimeSettingsEvidence,
    ) -> Result<Self> {
        let recipe = inputs.native_input_recipe().ok_or_else(|| {
            Error::case("R2 direct-source settings require the reviewed native input recipe")
        })?;
        profile.verify_inputs(inputs)?;
        let expected_level = profile.level(usize::from(level))?;
        let first_cell = inputs
            .cells
            .first()
            .ok_or_else(|| Error::case("input manifest has no cell operating point"))?;
        if inputs.cells.iter().any(|cell| {
            cell.temperature_c != first_cell.temperature_c || cell.process != first_cell.process
        }) {
            return Err(Error::case(
                "input manifest does not have one shared operating point",
            ));
        }
        if direct.operating_temperature_c() != first_cell.temperature_c {
            return Err(Error::case(
                "R2 direct diagnostic temperature does not match the input manifest",
            ));
        }
        if direct.process() != first_cell.process {
            return Err(Error::case(
                "R2 direct diagnostic process does not match the input manifest",
            ));
        }
        if direct.direct_model_selection_id() != Some(recipe.model_selection_id()) {
            return Err(Error::case(
                "R2 direct diagnostic model selection does not match the input recipe",
            ));
        }
        if !same_compatibility_settings(
            direct.compatibility_settings(),
            inputs.ngspice.compatibility_settings(),
        ) {
            return Err(Error::case(
                "R2 direct diagnostic compatibility settings do not match the input manifest",
            ));
        }
        let (cell, kind) = direct.invocation_context;
        let expected_method = super::process::calibration_method_for_invocation(
            profile,
            usize::from(level),
            cell,
            kind,
        )?;
        let expected_relative = super::process::calibration_relative_tolerance_for_invocation(
            profile,
            usize::from(level),
            cell,
            kind,
        )?;
        if direct.integration_method() != expected_method
            || direct.relative_tolerance() != expected_relative
            || direct.absolute_tolerance_a() != expected_level.absolute_tolerance_a()
        {
            return Err(Error::case(
                "R2 direct diagnostic settings do not match the reference profile level",
            ));
        }
        Ok(Self {
            operating_temperature_c: direct.operating_temperature_c(),
            process: direct.process(),
            legacy_tt_section: None,
            direct_model_selection_id: direct.direct_model_selection_id().map(ToOwned::to_owned),
            compatibility_settings: direct.compatibility_settings().to_vec(),
            integration_method: direct.integration_method(),
            maximum_timestep_s: expected_level.maximum_timestep_s(),
            relative_tolerance: direct.relative_tolerance(),
            absolute_tolerance_a: direct.absolute_tolerance_a(),
            diagnostic_stdout_sha256: direct.diagnostic_stdout_sha256().clone(),
            diagnostic_stderr_sha256: direct.diagnostic_stderr_sha256().clone(),
        })
    }

    pub(crate) fn operating_temperature_c(&self) -> f64 {
        self.operating_temperature_c
    }

    pub(crate) fn process(&self) -> Process {
        self.process
    }

    pub(crate) fn legacy_tt_section(&self) -> Option<&str> {
        self.legacy_tt_section.as_deref()
    }

    pub(crate) fn direct_model_selection_id(&self) -> Option<&str> {
        self.direct_model_selection_id.as_deref()
    }

    pub(crate) fn compatibility_settings(&self) -> &[CompatibilitySetting] {
        &self.compatibility_settings
    }

    pub(crate) fn integration_method(&self) -> IntegrationMethod {
        self.integration_method
    }

    pub(crate) fn maximum_timestep_s(&self) -> f64 {
        self.maximum_timestep_s
    }

    pub(crate) fn relative_tolerance(&self) -> f64 {
        self.relative_tolerance
    }

    pub(crate) fn absolute_tolerance_a(&self) -> f64 {
        self.absolute_tolerance_a
    }

    pub(crate) fn diagnostic_stdout_sha256(&self) -> &Sha256 {
        &self.diagnostic_stdout_sha256
    }

    pub(crate) fn diagnostic_stderr_sha256(&self) -> &Sha256 {
        &self.diagnostic_stderr_sha256
    }
}

fn same_compatibility_settings(
    observed: &[CompatibilitySetting],
    expected: &[CompatibilitySetting],
) -> bool {
    let observed = observed
        .iter()
        .map(|setting| (setting.key.as_str(), setting.value.as_str()))
        .collect::<std::collections::BTreeMap<_, _>>();
    let expected = expected
        .iter()
        .map(|setting| (setting.key.as_str(), setting.value.as_str()))
        .collect::<std::collections::BTreeMap<_, _>>();
    observed == expected
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunContext {
    canonical_invocation: Option<CanonicalInvocation>,
    source_sha256: Sha256,
    profile_sha256: Sha256,
    deck_sha256: Sha256,
    tool_sha256: Sha256,
    case_id: CaseId,
    emitted_inputs: EmittedInputWaveforms,
    level: u8,
    nominal_event_origin_s: f64,
    effective_settings: EffectiveSettingsEvidence,
}

impl RunContext {
    /// Consume the opaque proof emitted by the canonical deck renderer.
    /// Production callers cannot supply a deck hash, source waveform, origin,
    /// case, or level independently of that renderer.
    pub(crate) fn from_canonical_invocation(
        invocation: CanonicalInvocation,
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        effective_settings: EffectiveSettingsEvidence,
    ) -> Result<Self> {
        profile.verify_inputs(inputs)?;
        let level = invocation.level();
        if level > 2 {
            return Err(Error::case("canonical invocation level must be 0, 1, or 2"));
        }
        if invocation.source_sha256() != inputs.original_bytes_sha256()
            || invocation.source_sha256() != profile.input_manifest_sha256()
        {
            return Err(Error::case(
                "canonical invocation source identity does not match the validated inputs/profile",
            ));
        }
        if invocation.profile_sha256() != profile.profile_sha256() {
            return Err(Error::case(
                "canonical invocation profile identity does not match the validated profile",
            ));
        }
        if invocation.tool_sha256() != inputs.ngspice().executable_sha256() {
            return Err(Error::case(
                "canonical invocation tool identity does not match the validated input manifest",
            ));
        }
        if invocation.emitted_inputs().case_id() != invocation.case_id() {
            return Err(Error::case(
                "canonical invocation emitted inputs do not match its case id",
            ));
        }
        let event_grid = profile.event_grid(invocation.case_id().event())?;
        if invocation.nominal_event_origin_s().to_bits()
            != event_grid.nominal_event_origin_s().to_bits()
        {
            return Err(Error::case(
                "canonical invocation origin does not match the validated profile event grid",
            ));
        }
        validate_positive_finite(
            invocation.nominal_event_origin_s(),
            "canonical invocation nominal_event_origin_s",
        )?;
        let expected_level = profile.level(level as usize)?;
        let expected_method = super::process::calibration_method_for_invocation(
            profile,
            usize::from(level),
            Some(invocation.cell()),
            Some(invocation.case_id().kind()),
        )?;
        let expected_relative = super::process::calibration_relative_tolerance_for_invocation(
            profile,
            usize::from(level),
            Some(invocation.cell()),
            Some(invocation.case_id().kind()),
        )?;
        if effective_settings.integration_method() != expected_method
            || effective_settings.maximum_timestep_s() != expected_level.maximum_timestep_s()
            || effective_settings.relative_tolerance() != expected_relative
            || effective_settings.absolute_tolerance_a() != expected_level.absolute_tolerance_a()
        {
            return Err(Error::case(
                "effective settings do not match the canonical invocation level",
            ));
        }
        let source_sha256 = invocation.source_sha256().clone();
        let profile_sha256 = invocation.profile_sha256().clone();
        let deck_sha256 = invocation.deck_sha256().clone();
        let tool_sha256 = invocation.tool_sha256().clone();
        let case_id = invocation.case_id().clone();
        let emitted_inputs = invocation.emitted_inputs().clone();
        let nominal_event_origin_s = invocation.nominal_event_origin_s();
        Ok(Self {
            canonical_invocation: Some(invocation),
            source_sha256,
            profile_sha256,
            deck_sha256,
            tool_sha256,
            case_id,
            emitted_inputs,
            level,
            nominal_event_origin_s,
            effective_settings,
        })
    }

    /// Test-only forged context used by negative boundary tests.  It is
    /// intentionally absent from non-test builds, and carries no canonical
    /// renderer capability, so reference promotion must reject it.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn unproven_for_test(
        source_sha256: Sha256,
        profile_sha256: Sha256,
        deck_sha256: Sha256,
        tool_sha256: Sha256,
        case_id: CaseId,
        emitted_inputs: EmittedInputWaveforms,
        level: u8,
        nominal_event_origin_s: f64,
        effective_settings: EffectiveSettingsEvidence,
    ) -> Result<Self> {
        if level > 2 {
            return Err(Error::case("run context level must be 0, 1, or 2"));
        }
        if emitted_inputs.case_id() != &case_id {
            return Err(Error::case(
                "run context emitted inputs do not match its case id",
            ));
        }
        validate_positive_finite(nominal_event_origin_s, "nominal_event_origin_s")?;
        Ok(Self {
            canonical_invocation: None,
            source_sha256,
            profile_sha256,
            deck_sha256,
            tool_sha256,
            case_id,
            emitted_inputs,
            level,
            nominal_event_origin_s,
            effective_settings,
        })
    }

    pub(crate) fn canonical_invocation(&self) -> Option<&CanonicalInvocation> {
        self.canonical_invocation.as_ref()
    }

    pub(crate) fn source_sha256(&self) -> &Sha256 {
        &self.source_sha256
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.profile_sha256
    }

    pub(crate) fn deck_sha256(&self) -> &Sha256 {
        &self.deck_sha256
    }

    pub(crate) fn tool_sha256(&self) -> &Sha256 {
        &self.tool_sha256
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn emitted_inputs(&self) -> &EmittedInputWaveforms {
        &self.emitted_inputs
    }

    pub(crate) fn level(&self) -> u8 {
        self.level
    }

    pub(crate) fn nominal_event_origin_s(&self) -> f64 {
        self.nominal_event_origin_s
    }

    pub(crate) fn effective_settings(&self) -> &EffectiveSettingsEvidence {
        &self.effective_settings
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraceProvenance {
    context: RunContext,
    raw_sha256: Sha256,
    parsed_raw_proof: Option<ParsedRawProof>,
    native_maximum_step_observation: Option<NativeMaximumStepObservation>,
}

impl TraceProvenance {
    pub(super) fn from_parsed_raw(
        context: RunContext,
        raw_sha256: Sha256,
        parsed_raw_proof: ParsedRawProof,
        native_maximum_step_observation: Option<NativeMaximumStepObservation>,
    ) -> Result<Self> {
        if !parsed_raw_proof.matches_context_and_raw(&context, &raw_sha256) {
            return Err(Error::trace(
                "parsed raw proof does not bind its run context and raw bytes",
            ));
        }
        Ok(Self {
            context,
            raw_sha256,
            parsed_raw_proof: Some(parsed_raw_proof),
            native_maximum_step_observation,
        })
    }

    #[cfg(test)]
    pub(super) fn unproven_for_test(context: RunContext, raw_sha256: Sha256) -> Self {
        Self {
            context,
            raw_sha256,
            parsed_raw_proof: None,
            native_maximum_step_observation: None,
        }
    }

    pub(crate) fn context(&self) -> &RunContext {
        &self.context
    }

    pub(crate) fn raw_sha256(&self) -> &Sha256 {
        &self.raw_sha256
    }

    pub(crate) fn has_parsed_raw_proof(&self) -> bool {
        self.parsed_raw_proof.is_some()
    }

    pub(crate) fn alignment_origin_s(&self) -> Option<f64> {
        self.parsed_raw_proof
            .as_ref()
            .map(ParsedRawProof::alignment_origin_s)
    }

    pub(crate) fn parsed_raw_component_sha256(&self) -> Option<&Sha256> {
        self.parsed_raw_proof
            .as_ref()
            .map(ParsedRawProof::component_sha256)
    }

    pub(crate) fn native_maximum_step_observation(&self) -> Option<NativeMaximumStepObservation> {
        self.native_maximum_step_observation
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputVoltage {
    pin: Pin,
    curve_v: Curve,
}

impl InputVoltage {
    pub(crate) fn try_new(pin: Pin, curve_v: Curve) -> Result<Self> {
        Ok(Self { pin, curve_v })
    }

    pub(crate) fn pin(&self) -> Pin {
        self.pin
    }

    pub(crate) fn curve_v(&self) -> &Curve {
        &self.curve_v
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EmittedInputWaveforms {
    case_id: CaseId,
    inputs: Vec<InputVoltage>,
}

impl EmittedInputWaveforms {
    pub(crate) fn try_new(case_id: CaseId, inputs: Vec<InputVoltage>) -> Result<Self> {
        if inputs.is_empty() || inputs.len() > MAX_EVENT_PINS {
            return Err(Error::case(
                "emitted input waveforms are empty or exceed the pin bound",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for input in &inputs {
            if !seen.insert(input.pin()) {
                return Err(Error::case("emitted input waveforms repeat a pin"));
            }
        }
        Ok(Self { case_id, inputs })
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn inputs(&self) -> &[InputVoltage] {
        &self.inputs
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    case_id: CaseId,
    provenance: TraceProvenance,
    input_voltages: Vec<InputVoltage>,
    output_voltage_v: Curve,
    supply_current_a: Curve,
    endpoints: Endpoints,
}

impl Trace {
    pub(super) fn from_parsed_raw(
        case_id: CaseId,
        provenance: TraceProvenance,
        input_voltages: Vec<InputVoltage>,
        output_voltage_v: Curve,
        supply_current_a: Curve,
        endpoints: Endpoints,
    ) -> Result<Self> {
        if case_id != *provenance.context.case_id() {
            return Err(Error::trace("trace case id does not match its run context"));
        }
        if !provenance.has_parsed_raw_proof() {
            return Err(Error::trace("trace is missing its parsed raw proof"));
        }
        let parsed_raw_proof = provenance
            .parsed_raw_proof
            .as_ref()
            .expect("trace provenance with a parsed raw proof retains that proof");
        if !parsed_raw_proof.matches_trace_components(
            &case_id,
            &input_voltages,
            &output_voltage_v,
            &supply_current_a,
            endpoints,
        )? {
            return Err(Error::trace(
                "parsed raw proof does not bind exact trace components",
            ));
        }
        Self::from_components(
            case_id,
            provenance,
            input_voltages,
            output_voltage_v,
            supply_current_a,
            endpoints,
        )
    }

    #[cfg(test)]
    pub(super) fn unproven_for_test(
        case_id: CaseId,
        provenance: TraceProvenance,
        input_voltages: Vec<InputVoltage>,
        output_voltage_v: Curve,
        supply_current_a: Curve,
        endpoints: Endpoints,
    ) -> Result<Self> {
        if case_id != *provenance.context.case_id() {
            return Err(Error::trace("trace case id does not match its run context"));
        }
        Self::from_components(
            case_id,
            provenance,
            input_voltages,
            output_voltage_v,
            supply_current_a,
            endpoints,
        )
    }

    fn from_components(
        case_id: CaseId,
        provenance: TraceProvenance,
        input_voltages: Vec<InputVoltage>,
        output_voltage_v: Curve,
        supply_current_a: Curve,
        endpoints: Endpoints,
    ) -> Result<Self> {
        if input_voltages.is_empty() || input_voltages.len() > MAX_EVENT_PINS {
            return Err(Error::trace(
                "trace input voltages are empty or exceed the pin bound",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for input in &input_voltages {
            if !seen.insert(input.pin) {
                return Err(Error::trace("trace input voltages repeat a pin"));
            }
        }
        Ok(Self {
            case_id,
            provenance,
            input_voltages,
            output_voltage_v,
            supply_current_a,
            endpoints,
        })
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn provenance(&self) -> &TraceProvenance {
        &self.provenance
    }

    pub(crate) fn input_voltages(&self) -> &[InputVoltage] {
        &self.input_voltages
    }

    pub(crate) fn input_voltage_v(&self, pin: Pin) -> Result<&Curve> {
        self.input_voltages
            .iter()
            .find(|input| input.pin == pin)
            .map(InputVoltage::curve_v)
            .ok_or_else(|| Error::trace(format!("trace is missing input voltage for {pin:?}")))
    }

    pub(crate) fn output_voltage_v(&self) -> &Curve {
        &self.output_voltage_v
    }

    pub(crate) fn supply_current_a(&self) -> &Curve {
        &self.supply_current_a
    }

    pub(crate) fn endpoints(&self) -> Endpoints {
        self.endpoints
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedControls {
    reference: Trace,
    initial: Trace,
    final_control: Trace,
}

impl ValidatedControls {
    pub(crate) fn new(reference: Trace, initial: Trace, final_control: Trace) -> Self {
        Self {
            reference,
            initial,
            final_control,
        }
    }

    pub(crate) fn reference(&self) -> &Trace {
        &self.reference
    }

    pub(crate) fn initial(&self) -> &Trace {
        &self.initial
    }

    pub(crate) fn final_control(&self) -> &Trace {
        &self.final_control
    }
}

/// A model result remains separate from a native trace.  Task 6 uses it only
/// for synthetic metric comparisons; later tasks add the durable model index.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Prediction {
    case_id: CaseId,
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    model_sha256: Sha256,
    source_sha256: Sha256,
    supply_current_a: Curve,
    endpoints: Endpoints,
}

impl Prediction {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        case_id: CaseId,
        input_manifest_sha256: Sha256,
        profile_sha256: Sha256,
        model_sha256: Sha256,
        source_sha256: Sha256,
        supply_current_a: Curve,
        endpoints: Endpoints,
    ) -> Result<Self> {
        Ok(Self {
            case_id,
            input_manifest_sha256,
            profile_sha256,
            model_sha256,
            source_sha256,
            supply_current_a,
            endpoints,
        })
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn input_manifest_sha256(&self) -> &Sha256 {
        &self.input_manifest_sha256
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.profile_sha256
    }

    pub(crate) fn model_sha256(&self) -> &Sha256 {
        &self.model_sha256
    }

    pub(crate) fn source_sha256(&self) -> &Sha256 {
        &self.source_sha256
    }

    pub(crate) fn supply_current_a(&self) -> &Curve {
        &self.supply_current_a
    }

    pub(crate) fn endpoints(&self) -> Endpoints {
        self.endpoints
    }
}

/// Every Task 6 metric limit is explicit.  These are checked synthetic values
/// until Task 10 supplies the reviewed acceptance values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AcceptanceMetricLimits {
    total_signed_energy_error_j: f64,
    total_signed_energy_error_normalized: f64,
    initial_endpoint_error_a: f64,
    final_endpoint_error_a: f64,
    signed_excess_energy_error_j: f64,
    signed_excess_energy_error_normalized: f64,
    integrated_absolute_current_error_c: f64,
    integrated_absolute_current_error_normalized: f64,
    maximum_absolute_current_error_a: f64,
    maximum_absolute_current_error_normalized: f64,
    t10_error_s: f64,
    t50_error_s: f64,
    t90_error_s: f64,
}

impl AcceptanceMetricLimits {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        total_signed_energy_error_j: f64,
        total_signed_energy_error_normalized: f64,
        initial_endpoint_error_a: f64,
        final_endpoint_error_a: f64,
        signed_excess_energy_error_j: f64,
        signed_excess_energy_error_normalized: f64,
        integrated_absolute_current_error_c: f64,
        integrated_absolute_current_error_normalized: f64,
        maximum_absolute_current_error_a: f64,
        maximum_absolute_current_error_normalized: f64,
        t10_error_s: f64,
        t50_error_s: f64,
        t90_error_s: f64,
    ) -> Result<Self> {
        for (field, value) in [
            ("total_signed_energy_error_j", total_signed_energy_error_j),
            (
                "total_signed_energy_error_normalized",
                total_signed_energy_error_normalized,
            ),
            ("initial_endpoint_error_a", initial_endpoint_error_a),
            ("final_endpoint_error_a", final_endpoint_error_a),
            ("signed_excess_energy_error_j", signed_excess_energy_error_j),
            (
                "signed_excess_energy_error_normalized",
                signed_excess_energy_error_normalized,
            ),
            (
                "integrated_absolute_current_error_c",
                integrated_absolute_current_error_c,
            ),
            (
                "integrated_absolute_current_error_normalized",
                integrated_absolute_current_error_normalized,
            ),
            (
                "maximum_absolute_current_error_a",
                maximum_absolute_current_error_a,
            ),
            (
                "maximum_absolute_current_error_normalized",
                maximum_absolute_current_error_normalized,
            ),
            ("t10_error_s", t10_error_s),
            ("t50_error_s", t50_error_s),
            ("t90_error_s", t90_error_s),
        ] {
            validate_positive_finite(value, field)?;
        }
        Ok(Self {
            total_signed_energy_error_j,
            total_signed_energy_error_normalized,
            initial_endpoint_error_a,
            final_endpoint_error_a,
            signed_excess_energy_error_j,
            signed_excess_energy_error_normalized,
            integrated_absolute_current_error_c,
            integrated_absolute_current_error_normalized,
            maximum_absolute_current_error_a,
            maximum_absolute_current_error_normalized,
            t10_error_s,
            t50_error_s,
            t90_error_s,
        })
    }

    pub(crate) fn total_signed_energy_error_j(&self) -> f64 {
        self.total_signed_energy_error_j
    }

    pub(crate) fn total_signed_energy_error_normalized(&self) -> f64 {
        self.total_signed_energy_error_normalized
    }

    pub(crate) fn initial_endpoint_error_a(&self) -> f64 {
        self.initial_endpoint_error_a
    }

    pub(crate) fn final_endpoint_error_a(&self) -> f64 {
        self.final_endpoint_error_a
    }

    pub(crate) fn signed_excess_energy_error_j(&self) -> f64 {
        self.signed_excess_energy_error_j
    }

    pub(crate) fn signed_excess_energy_error_normalized(&self) -> f64 {
        self.signed_excess_energy_error_normalized
    }

    pub(crate) fn integrated_absolute_current_error_c(&self) -> f64 {
        self.integrated_absolute_current_error_c
    }

    pub(crate) fn integrated_absolute_current_error_normalized(&self) -> f64 {
        self.integrated_absolute_current_error_normalized
    }

    pub(crate) fn maximum_absolute_current_error_a(&self) -> f64 {
        self.maximum_absolute_current_error_a
    }

    pub(crate) fn maximum_absolute_current_error_normalized(&self) -> f64 {
        self.maximum_absolute_current_error_normalized
    }

    pub(crate) fn t10_error_s(&self) -> f64 {
        self.t10_error_s
    }

    pub(crate) fn t50_error_s(&self) -> f64 {
        self.t50_error_s
    }

    pub(crate) fn t90_error_s(&self) -> f64 {
        self.t90_error_s
    }
}

/// The two successive timing-convergence limits are distinct from the current,
/// charge, energy, and resampling budgets recorded in the profile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub(crate) struct RefinementTimingBounds {
    level_zero_to_one_s: f64,
    level_one_to_two_s: f64,
}

impl RefinementTimingBounds {
    pub(crate) fn try_new(level_zero_to_one_s: f64, level_one_to_two_s: f64) -> Result<Self> {
        validate_positive_finite(level_zero_to_one_s, "level_zero_to_one_s")?;
        validate_positive_finite(level_one_to_two_s, "level_one_to_two_s")?;
        Ok(Self {
            level_zero_to_one_s,
            level_one_to_two_s,
        })
    }

    pub(crate) fn level_zero_to_one_s(&self) -> f64 {
        self.level_zero_to_one_s
    }

    pub(crate) fn level_one_to_two_s(&self) -> f64 {
        self.level_one_to_two_s
    }
}

/// Task 10 controls what equality at the timing-noise threshold means.  Task
/// 6 therefore carries the decision as checked data instead of hard-coding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) enum NoiseThresholdEquality {
    AtThresholdIsQuiescent,
    AtThresholdIsActive,
}

/// Minimal metric-only acceptance data for Task 6 synthetic comparisons.  It
/// is not a disk format, approval record, or frozen real acceptance contract.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct AcceptanceContract {
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    model_sha256: Sha256,
    source_sha256: Sha256,
    tool_sha256: Sha256,
    metric_limits: AcceptanceMetricLimits,
    refinement_timing_bounds: RefinementTimingBounds,
    current_floor_a: f64,
    charge_floor_c: f64,
    timing_noise_floor_c: f64,
    baseline_factor: f64,
    noise_threshold_equality: NoiseThresholdEquality,
}

impl AcceptanceContract {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn try_new(
        input_manifest_sha256: Sha256,
        profile_sha256: Sha256,
        model_sha256: Sha256,
        source_sha256: Sha256,
        tool_sha256: Sha256,
        metric_limits: AcceptanceMetricLimits,
        refinement_timing_bounds: RefinementTimingBounds,
        current_floor_a: f64,
        charge_floor_c: f64,
        timing_noise_floor_c: f64,
        baseline_factor: f64,
        noise_threshold_equality: NoiseThresholdEquality,
    ) -> Result<Self> {
        validate_positive_finite(current_floor_a, "acceptance current_floor_a")?;
        validate_positive_finite(charge_floor_c, "acceptance charge_floor_c")?;
        validate_positive_finite(timing_noise_floor_c, "acceptance timing_noise_floor_c")?;
        validate_positive_finite(baseline_factor, "acceptance baseline_factor")?;
        if baseline_factor < 10.0 {
            return Err(Error::case(
                "acceptance baseline_factor must be at least ten",
            ));
        }
        for (pair, bound_s) in [
            (
                "level zero to one",
                refinement_timing_bounds.level_zero_to_one_s(),
            ),
            (
                "level one to two",
                refinement_timing_bounds.level_one_to_two_s(),
            ),
        ] {
            for (metric, limit_s) in [
                ("t10", metric_limits.t10_error_s()),
                ("t50", metric_limits.t50_error_s()),
                ("t90", metric_limits.t90_error_s()),
            ] {
                let maximum_bound_s = limit_s / 10.0;
                validate_finite(maximum_bound_s, "acceptance timing convergence ceiling")?;
                if bound_s > maximum_bound_s {
                    return Err(Error::case(format!(
                        "{pair} timing bound exceeds one tenth of the {metric} model limit"
                    )));
                }
            }
        }
        Ok(Self {
            input_manifest_sha256,
            profile_sha256,
            model_sha256,
            source_sha256,
            tool_sha256,
            metric_limits,
            refinement_timing_bounds,
            current_floor_a,
            charge_floor_c,
            timing_noise_floor_c,
            baseline_factor,
            noise_threshold_equality,
        })
    }

    pub(crate) fn input_manifest_sha256(&self) -> &Sha256 {
        &self.input_manifest_sha256
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.profile_sha256
    }

    pub(crate) fn model_sha256(&self) -> &Sha256 {
        &self.model_sha256
    }

    pub(crate) fn source_sha256(&self) -> &Sha256 {
        &self.source_sha256
    }

    pub(crate) fn tool_sha256(&self) -> &Sha256 {
        &self.tool_sha256
    }

    pub(crate) fn metric_limits(&self) -> &AcceptanceMetricLimits {
        &self.metric_limits
    }

    pub(crate) fn refinement_timing_bounds(&self) -> RefinementTimingBounds {
        self.refinement_timing_bounds
    }

    pub(crate) fn current_floor_a(&self) -> f64 {
        self.current_floor_a
    }

    pub(crate) fn charge_floor_c(&self) -> f64 {
        self.charge_floor_c
    }

    pub(crate) fn timing_noise_floor_c(&self) -> f64 {
        self.timing_noise_floor_c
    }

    pub(crate) fn baseline_factor(&self) -> f64 {
        self.baseline_factor
    }

    pub(crate) fn noise_threshold_equality(&self) -> NoiseThresholdEquality {
        self.noise_threshold_equality
    }
}

#[cfg(test)]
pub(crate) fn test_reference_profile_for_inputs(inputs: &InputManifest) -> ReferenceProfile {
    let analysis_window = Window::try_new(-2.0e-9, 2.0e-9).expect("valid synthetic window");
    let event_grids = inputs
        .events()
        .iter()
        .map(|event| {
            EventGrid::try_new(
                event.id(),
                4.0e-9,
                analysis_window,
                1.0e-10,
                Window::try_new(-2.0e-9, -1.9e-9).expect("valid synthetic preparation window"),
                vec![-2.0e-9, 0.0, 2.0e-9],
            )
            .expect("valid synthetic event grid")
        })
        .collect();
    let levels = (0..3)
        .map(|level| {
            RefinementLevel::try_new(
                level,
                1.0e-9,
                IntegrationMethod::Gear,
                1.0e-5,
                1.0e-12,
                1.0e-6,
                1.0e-3,
            )
            .expect("valid synthetic refinement level")
        })
        .collect();
    let initial_window = Window::try_new(-2.0e-9, -1.9e-9).expect("valid initial window");
    let final_window = Window::try_new(1.9e-9, 2.0e-9).expect("valid final window");
    let profile_hash = Sha256::try_new("a".repeat(64), "synthetic profile hash")
        .expect("valid synthetic profile hash");

    ReferenceProfile::try_new(
        inputs,
        profile_hash,
        event_grids,
        levels,
        StaticControlRecipe::try_new(StaticControlState::Initial, initial_window, true)
            .expect("valid initial control recipe"),
        StaticControlRecipe::try_new(StaticControlState::Final, final_window, true)
            .expect("valid final control recipe"),
        SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6)
            .expect("valid synthetic settling limits"),
        TraceLimits::try_new(1024 * 1024, 10_000).expect("valid synthetic trace limits"),
        SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).expect("valid synthetic signal floors"),
        EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6)
            .expect("valid synthetic event budgets"),
        ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8)
            .expect("valid synthetic control budgets"),
    )
    .expect("valid synthetic reference profile")
}

pub(crate) fn validate_finite(value: f64, field: &str) -> Result<()> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(Error::numeric(format!("{field} must be finite")))
    }
}

pub(crate) fn validate_positive_finite(value: f64, field: &str) -> Result<()> {
    validate_finite(value, field)?;
    if value > 0.0 {
        Ok(())
    } else {
        Err(Error::numeric(format!("{field} must be positive")))
    }
}

pub(crate) fn validate_nonnegative_finite(value: f64, field: &str) -> Result<()> {
    validate_finite(value, field)?;
    if value >= 0.0 {
        Ok(())
    } else {
        Err(Error::numeric(format!("{field} must be nonnegative")))
    }
}

fn validate_fraction(value: f64, field: &str) -> Result<()> {
    validate_positive_finite(value, field)?;
    if value < 1.0 {
        Ok(())
    } else {
        Err(Error::numeric(format!("{field} must be below one")))
    }
}

fn validate_range(minimum: f64, maximum: f64, field: &str, unit: &str) -> Result<()> {
    validate_positive_finite(minimum, &format!("{field}.minimum_{unit}"))?;
    validate_positive_finite(maximum, &format!("{field}.maximum_{unit}"))?;
    if minimum < maximum {
        Ok(())
    } else {
        Err(Error::numeric(format!(
            "{field} minimum must be below maximum"
        )))
    }
}

fn validate_text(value: &str, field: &str, maximum_bytes: usize) -> Result<()> {
    if value.is_empty()
        || value.len() > maximum_bytes
        || value.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(Error::input(format!(
            "{field} is empty, too long, or contains control bytes"
        )));
    }
    Ok(())
}

fn validate_identifier(value: &str, field: &str) -> Result<()> {
    validate_text(value, field, 128)?;
    if value.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'!' | b'[' | b']')
    }) {
        Ok(())
    } else {
        Err(Error::input(format!(
            "{field} contains unsupported characters"
        )))
    }
}

fn validate_https_url(value: &str, field: &str) -> Result<()> {
    validate_text(value, field, 2048)?;
    if value.starts_with("https://") {
        Ok(())
    } else {
        Err(Error::input(format!("{field} must be an https URL")))
    }
}

pub(crate) mod dto {
    use super::{
        Bit, Cell, CellFunction, ContradictoryUpstreamResponseAction, Edge, IncludeKind,
        LicenseAssumptionBasis, LicenseAssumptionScope, NativeModelSelectionKind, Pin, Process,
        StoragePreparation, UpstreamIssueStatus,
    };
    use serde::{
        de::{self, MapAccess, Visitor},
        Deserialize, Deserializer, Serialize,
    };
    use std::fmt;

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct InputManifestDto {
        pub format_version: u32,
        pub design_sha256: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub calibration_grid: Option<String>,
        pub sources: Vec<SourceEntryDto>,
        pub include_recipe: Vec<IncludeRecipeDto>,
        pub tt_section: String,
        #[serde(default)]
        pub native_input_recipe: Option<NativeInputRecipeDto>,
        pub cells: Vec<CellMetadataDto>,
        pub ngspice: NgspiceDto,
        pub adapter_required: bool,
        pub approved_adapter_sha256: AdapterSha256Dto,
        pub phase_limits: PhaseLimitsDto,
        pub events: Vec<EventDto>,
        pub preparation_policy: PreparationPolicyDto,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct SourceEntryDto {
        pub relative_path: String,
        pub sha256: String,
        pub upstream_url: String,
        pub upstream_commit: String,
        pub license: String,
        #[serde(default)]
        pub license_assumption: Option<LicenseAssumptionDto>,
        pub include_dependencies: Vec<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct LicenseAssumptionDto {
        pub spdx_assumed: String,
        pub basis: LicenseAssumptionBasis,
        pub display: String,
        pub authorized_on: String,
        pub scope: LicenseAssumptionScope,
        pub upstream_redirect_comment_url: String,
        pub upstream_issue_url: String,
        pub upstream_issue_status_at_review: UpstreamIssueStatus,
        pub current_upstream_lib_sha256: String,
        pub exact_blob_matches_current_upstream: bool,
        pub contradictory_upstream_response_action: ContradictoryUpstreamResponseAction,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct NativeInputRecipeDto {
        pub staged_source_root: String,
        pub scale_option: String,
        pub compatibility: NativeCompatibilityDto,
        pub model_selection: NativeModelSelectionDto,
        pub liberty_corner: String,
        pub adapter_required: bool,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct NativeCompatibilityDto {
        pub command_line_key: String,
        pub command_line_value: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct NativeModelSelectionDto {
        pub kind: NativeModelSelectionKind,
        pub process: Process,
        pub id: String,
    }

    // This custom map deserializer makes `section` mandatory while preserving
    // an explicit JSON null as the unavailable value.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct IncludeRecipeDto {
        pub relative_path: String,
        pub directive: IncludeKind,
        pub section: Option<String>,
    }

    enum IncludeRecipeField {
        RelativePath,
        Directive,
        Section,
    }

    impl<'de> Deserialize<'de> for IncludeRecipeField {
        fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_identifier(IncludeRecipeFieldVisitor)
        }
    }

    struct IncludeRecipeFieldVisitor;

    impl<'de> Visitor<'de> for IncludeRecipeFieldVisitor {
        type Value = IncludeRecipeField;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a supported include recipe field")
        }

        fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E>
        where
            E: de::Error,
        {
            match value {
                "relative_path" => Ok(IncludeRecipeField::RelativePath),
                "directive" => Ok(IncludeRecipeField::Directive),
                "section" => Ok(IncludeRecipeField::Section),
                _ => Err(de::Error::unknown_field(
                    value,
                    &["relative_path", "directive", "section"],
                )),
            }
        }

        fn visit_borrowed_str<E>(self, value: &'de str) -> std::result::Result<Self::Value, E>
        where
            E: de::Error,
        {
            self.visit_str(value)
        }
    }

    struct IncludeRecipeDtoVisitor;

    impl<'de> Visitor<'de> for IncludeRecipeDtoVisitor {
        type Value = IncludeRecipeDto;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a strict include recipe record")
        }

        fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut relative_path: Option<String> = None;
            let mut directive: Option<IncludeKind> = None;
            let mut section: Option<Option<String>> = None;
            while let Some(field) = map.next_key()? {
                match field {
                    IncludeRecipeField::RelativePath => {
                        if relative_path.is_some() {
                            return Err(de::Error::duplicate_field("relative_path"));
                        }
                        relative_path = Some(map.next_value()?);
                    }
                    IncludeRecipeField::Directive => {
                        if directive.is_some() {
                            return Err(de::Error::duplicate_field("directive"));
                        }
                        directive = Some(map.next_value()?);
                    }
                    IncludeRecipeField::Section => {
                        if section.is_some() {
                            return Err(de::Error::duplicate_field("section"));
                        }
                        section = Some(map.next_value()?);
                    }
                }
            }
            Ok(IncludeRecipeDto {
                relative_path: relative_path
                    .ok_or_else(|| de::Error::missing_field("relative_path"))?,
                directive: directive.ok_or_else(|| de::Error::missing_field("directive"))?,
                section: section.ok_or_else(|| de::Error::missing_field("section"))?,
            })
        }
    }

    impl<'de> Deserialize<'de> for IncludeRecipeDto {
        fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_struct(
                "IncludeRecipeDto",
                &["relative_path", "directive", "section"],
                IncludeRecipeDtoVisitor,
            )
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct CellMetadataDto {
        pub cell: Cell,
        pub subcircuit: String,
        pub port_order: Vec<String>,
        pub function: CellFunction,
        pub metadata_coordinates: MetadataCoordinatesDto,
        pub supply_v: f64,
        pub temperature_c: f64,
        pub process: Process,
        pub units: UnitsDto,
        pub rise_slew_thresholds: SlewThresholdsDto,
        pub fall_slew_thresholds: SlewThresholdsDto,
        pub legal_slew: SlewRangeDto,
        pub legal_load: LoadRangeDto,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct SourceCoordinateDto {
        pub relative_path: String,
        pub line: u32,
        pub column: u32,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct MetadataCoordinatesDto {
        pub subcircuit: SourceCoordinateDto,
        pub port_order: SourceCoordinateDto,
        pub function: SourceCoordinateDto,
        pub supply_v: SourceCoordinateDto,
        pub temperature_c: SourceCoordinateDto,
        pub process: SourceCoordinateDto,
        pub time_unit: SourceCoordinateDto,
        pub current_unit: SourceCoordinateDto,
        pub voltage_unit: SourceCoordinateDto,
        pub capacitance_unit: SourceCoordinateDto,
        pub rise_slew_low_fraction: SourceCoordinateDto,
        pub rise_slew_high_fraction: SourceCoordinateDto,
        pub fall_slew_low_fraction: SourceCoordinateDto,
        pub fall_slew_high_fraction: SourceCoordinateDto,
        pub legal_slew_minimum_s: SourceCoordinateDto,
        pub legal_slew_maximum_s: SourceCoordinateDto,
        pub legal_load_minimum_f: SourceCoordinateDto,
        pub legal_load_maximum_f: SourceCoordinateDto,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct UnitsDto {
        pub time: UnitEvidenceDto,
        pub current: UnitEvidenceDto,
        pub voltage: UnitEvidenceDto,
        pub capacitance: UnitEvidenceDto,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct UnitEvidenceDto {
        pub original_unit: String,
        pub si_scale: f64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct SlewThresholdsDto {
        pub low_fraction: f64,
        pub high_fraction: f64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct SlewRangeDto {
        pub minimum_s: f64,
        pub maximum_s: f64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct LoadRangeDto {
        pub minimum_f: f64,
        pub maximum_f: f64,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct NgspiceDto {
        pub executable_sha256: String,
        pub version: String,
        pub build: String,
        pub compatibility_settings: Vec<CompatibilitySettingDto>,
    }

    #[derive(Debug, Clone, Serialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct AdapterSha256Dto {
        pub availability: AdapterSha256Availability,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub sha256: Option<String>,
    }

    #[derive(Debug, Clone, Copy, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub(crate) enum AdapterSha256Availability {
        Available,
        Unavailable,
    }

    enum AdapterSha256Field {
        Availability,
        Sha256,
    }

    impl<'de> Deserialize<'de> for AdapterSha256Field {
        fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_identifier(AdapterSha256FieldVisitor)
        }
    }

    struct AdapterSha256FieldVisitor;

    impl<'de> Visitor<'de> for AdapterSha256FieldVisitor {
        type Value = AdapterSha256Field;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("an adapter SHA-256 availability field")
        }

        fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E>
        where
            E: de::Error,
        {
            match value {
                "availability" => Ok(AdapterSha256Field::Availability),
                "sha256" => Ok(AdapterSha256Field::Sha256),
                _ => Err(de::Error::unknown_field(value, &["availability", "sha256"])),
            }
        }

        fn visit_borrowed_str<E>(self, value: &'de str) -> std::result::Result<Self::Value, E>
        where
            E: de::Error,
        {
            self.visit_str(value)
        }
    }

    struct AdapterSha256DtoVisitor;

    impl<'de> Visitor<'de> for AdapterSha256DtoVisitor {
        type Value = AdapterSha256Dto;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a strict adapter SHA-256 availability record")
        }

        fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut availability = None;
            let mut sha256 = None;
            while let Some(field) = map.next_key()? {
                match field {
                    AdapterSha256Field::Availability => {
                        if availability.is_some() {
                            return Err(de::Error::duplicate_field("availability"));
                        }
                        availability = Some(map.next_value()?);
                    }
                    AdapterSha256Field::Sha256 => {
                        if sha256.is_some() {
                            return Err(de::Error::duplicate_field("sha256"));
                        }
                        sha256 = Some(map.next_value()?);
                    }
                }
            }
            Ok(AdapterSha256Dto {
                availability: availability
                    .ok_or_else(|| de::Error::missing_field("availability"))?,
                sha256,
            })
        }
    }

    impl<'de> Deserialize<'de> for AdapterSha256Dto {
        fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_struct(
                "AdapterSha256Dto",
                &["availability", "sha256"],
                AdapterSha256DtoVisitor,
            )
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct CompatibilitySettingDto {
        pub key: String,
        pub value: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct PhaseLimitsDto {
        pub readiness: RunLimitsDto,
        pub calibration: RunLimitsDto,
        pub acceptance: RunLimitsDto,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct RunLimitsDto {
        pub per_child_wall_timeout_s: u64,
        pub total_attempt_wall_timeout_s: u64,
        pub term_grace_s: u64,
        pub post_kill_reap_s: u64,
        pub per_stream_byte_cap: u64,
        pub raw_byte_cap: u64,
        pub maximum_samples: u64,
        pub artifact_byte_cap: u64,
        pub attempt_byte_cap: u64,
        pub maximum_child_invocations: u64,
    }

    // This custom map deserializer makes `q_before` mandatory while preserving
    // an explicit JSON null as the unavailable value.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct EventDto {
        pub id: u16,
        pub cell: Cell,
        pub changed: Pin,
        pub edge: Edge,
        pub before: Vec<PinStateDto>,
        pub q_before: Option<Bit>,
    }

    enum EventField {
        Id,
        Cell,
        Changed,
        Edge,
        Before,
        QBefore,
    }

    impl<'de> Deserialize<'de> for EventField {
        fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_identifier(EventFieldVisitor)
        }
    }

    struct EventFieldVisitor;

    impl<'de> Visitor<'de> for EventFieldVisitor {
        type Value = EventField;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a supported event field")
        }

        fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E>
        where
            E: de::Error,
        {
            match value {
                "id" => Ok(EventField::Id),
                "cell" => Ok(EventField::Cell),
                "changed" => Ok(EventField::Changed),
                "edge" => Ok(EventField::Edge),
                "before" => Ok(EventField::Before),
                "q_before" => Ok(EventField::QBefore),
                _ => Err(de::Error::unknown_field(
                    value,
                    &["id", "cell", "changed", "edge", "before", "q_before"],
                )),
            }
        }

        fn visit_borrowed_str<E>(self, value: &'de str) -> std::result::Result<Self::Value, E>
        where
            E: de::Error,
        {
            self.visit_str(value)
        }
    }

    struct EventDtoVisitor;

    impl<'de> Visitor<'de> for EventDtoVisitor {
        type Value = EventDto;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a strict event record")
        }

        fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut id: Option<u16> = None;
            let mut cell: Option<Cell> = None;
            let mut changed: Option<Pin> = None;
            let mut edge: Option<Edge> = None;
            let mut before: Option<Vec<PinStateDto>> = None;
            let mut q_before: Option<Option<Bit>> = None;
            while let Some(field) = map.next_key()? {
                match field {
                    EventField::Id => {
                        if id.is_some() {
                            return Err(de::Error::duplicate_field("id"));
                        }
                        id = Some(map.next_value()?);
                    }
                    EventField::Cell => {
                        if cell.is_some() {
                            return Err(de::Error::duplicate_field("cell"));
                        }
                        cell = Some(map.next_value()?);
                    }
                    EventField::Changed => {
                        if changed.is_some() {
                            return Err(de::Error::duplicate_field("changed"));
                        }
                        changed = Some(map.next_value()?);
                    }
                    EventField::Edge => {
                        if edge.is_some() {
                            return Err(de::Error::duplicate_field("edge"));
                        }
                        edge = Some(map.next_value()?);
                    }
                    EventField::Before => {
                        if before.is_some() {
                            return Err(de::Error::duplicate_field("before"));
                        }
                        before = Some(map.next_value()?);
                    }
                    EventField::QBefore => {
                        if q_before.is_some() {
                            return Err(de::Error::duplicate_field("q_before"));
                        }
                        q_before = Some(map.next_value()?);
                    }
                }
            }
            Ok(EventDto {
                id: id.ok_or_else(|| de::Error::missing_field("id"))?,
                cell: cell.ok_or_else(|| de::Error::missing_field("cell"))?,
                changed: changed.ok_or_else(|| de::Error::missing_field("changed"))?,
                edge: edge.ok_or_else(|| de::Error::missing_field("edge"))?,
                before: before.ok_or_else(|| de::Error::missing_field("before"))?,
                q_before: q_before.ok_or_else(|| de::Error::missing_field("q_before"))?,
            })
        }
    }

    impl<'de> Deserialize<'de> for EventDto {
        fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_struct(
                "EventDto",
                &["id", "cell", "changed", "edge", "before", "q_before"],
                EventDtoVisitor,
            )
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct PinStateDto {
        pub pin: Pin,
        pub bit: Bit,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub(crate) struct PreparationPolicyDto {
        pub one_input_change: bool,
        pub stable_known_binary_inputs: bool,
        pub storage_preparation: StoragePreparation,
    }
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
