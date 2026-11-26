//! Pure curve comparison under the limits approved in principle September 25.
//! This development report is neither a validated native reference nor an
//! acceptance capability. The legacy coordinator and CLI refusal remain intact.

use super::{absolute_current_difference, measure_curve, ActivityTiming};
use crate::cell_current::types::{validate_finite, AcceptancePrecisionRule};
use crate::cell_current::{Curve, Endpoints, Result, Window};

const CHARGE_FLOOR_C: f64 = 0.1e-15;
const NOISE_FLOOR_C: f64 = 0.02e-15;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub(crate) struct Check {
    pub error: f64,
    pub allowance: f64,
    pub passed: bool,
}

impl Check {
    fn new(error: f64, allowance: f64) -> Result<Self> {
        validate_finite(error, "proposed acceptance error")?;
        validate_finite(allowance, "proposed acceptance allowance")?;
        if error < 0.0 || allowance <= 0.0 {
            return Err(crate::cell_current::Error::numeric(
                "metric errors must be nonnegative and allowances positive",
            ));
        }
        Ok(Self {
            error,
            allowance,
            passed: error <= allowance,
        })
    }
}

fn timing_points(m: &super::Measurements) -> Result<[f64; 3]> {
    match m.activity_timing() {
        ActivityTiming::Available {
            t10_s,
            t50_s,
            t90_s,
        } => Ok([t10_s, t50_s, t90_s]),
        ActivityTiming::Unavailable => Err(crate::cell_current::Error::numeric(
            "active representation has no physical activity timing",
        )),
    }
}

/// Bound both reconstruction and grid timing changes before their temporary
/// dense curves are released. A changed quiet/active class is invalid.
pub(super) fn representation_timing_residual(
    raw: &Curve,
    represented: &Curve,
    sampled: &Curve,
    endpoints: Endpoints,
    window: Window,
) -> Result<Option<[f64; 3]>> {
    let measurements = [
        measure_curve(raw, endpoints, window)?,
        measure_curve(represented, endpoints, window)?,
        measure_curve(sampled, endpoints, window)?,
    ];
    let active = measurements[0].activity_charge_c() > NOISE_FLOOR_C;
    if measurements
        .iter()
        .any(|m| (m.activity_charge_c() > NOISE_FLOOR_C) != active)
    {
        return Err(crate::cell_current::Error::case(
            "reference reconstruction changes the timing-noise class",
        ));
    }
    if !active {
        return Ok(None);
    }
    let times = measurements
        .iter()
        .map(timing_points)
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(std::array::from_fn(|i| {
        (times[0][i] - times[1][i])
            .abs()
            .max((times[0][i] - times[2][i]).abs())
    })))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReferenceTimingClass {
    Quiet,
    Active,
    BaselineDominated,
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct PrecisionPair {
    pub integrated_shape_c: Check,
    pub total_energy_j: Check,
    pub excess_energy_j: Check,
    pub averaged_current_a: Check,
    pub initial_endpoint_a: Check,
    pub final_endpoint_a: Check,
    pub timing_s: Option<[Check; 3]>,
}

impl PrecisionPair {
    fn passed(&self) -> bool {
        [
            self.integrated_shape_c,
            self.total_energy_j,
            self.excess_energy_j,
            self.averaged_current_a,
            self.initial_endpoint_a,
            self.final_endpoint_a,
        ]
        .iter()
        .all(|c| c.passed)
            && self
                .timing_s
                .as_ref()
                .is_none_or(|checks| checks.iter().all(|c| c.passed))
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ReferencePrecision {
    pub event_pairs: [PrecisionPair; 2],
    pub static_control_activity_c: [Check; 6],
    /// False only under the scaled raw rule, where these checks are reported
    /// but do not gate; omitted (true) for the frozen rule's records.
    #[serde(skip_serializing_if = "is_true")]
    pub static_control_activity_gated: bool,
    /// The finest-reference scale behind scaled ceilings; omitted when fixed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<PrecisionScale>,
    pub timing_classes: [ReferenceTimingClass; 3],
    pub timing_classification_valid: bool,
    pub all_checks_pass: bool,
}

fn is_true(value: &bool) -> bool {
    *value
}

/// Only this module can construct the additional acceptance precision proof.
/// Neither a profile parse nor the old refinement route supplies this type.
pub(crate) struct PrecisionValidatedReference {
    reference: super::ValidatedReference,
    precision: ReferencePrecision,
}

impl PrecisionValidatedReference {
    pub(crate) fn finest_trace(&self) -> &super::Trace {
        self.reference.finest_trace()
    }
    pub(crate) fn precision(&self) -> &ReferencePrecision {
        &self.precision
    }
    pub(crate) fn diagnostics(&self) -> super::ReferenceDiagnostics {
        self.reference.calibration_diagnostics()
    }
}

pub(crate) struct ReferenceAssessment {
    precision: ReferencePrecision,
    validated: Option<PrecisionValidatedReference>,
}

impl ReferenceAssessment {
    pub(crate) fn precision(&self) -> &ReferencePrecision {
        &self.precision
    }
    pub(crate) fn into_validated(self) -> Result<PrecisionValidatedReference> {
        self.validated.ok_or_else(|| {
            crate::cell_current::Error::case(
                "held-out reference exceeds its acceptance precision budgets",
            )
        })
    }
}

/// Retains the failed precision numbers as well as successful opaque proofs.
/// The legacy structural, control, one-sided and raw checks remain mandatory.
pub(crate) fn assess_reference(
    levels: &[super::Trace; 3],
    controls: &[super::ValidatedControls; 3],
    profile: &super::ReferenceProfile,
) -> Result<ReferenceAssessment> {
    if !profile.proposed_acceptance_reference()
        || levels
            .iter()
            .any(|t| t.case_id().kind() != super::CaseKind::HeldOut)
    {
        return Err(crate::cell_current::Error::case(
            "acceptance precision requires its separate held-out profile and roles",
        ));
    }
    assess_levels(levels, controls, profile)
}

/// Pre-check replay only: the same assessment for a calibration node, under
/// `ReferenceProfile::with_held_out_gates`.
#[cfg(test)]
pub(crate) fn assess_calibration_node(
    levels: &[super::Trace; 3],
    controls: &[super::ValidatedControls; 3],
    profile: &super::ReferenceProfile,
) -> Result<ReferenceAssessment> {
    if !profile.held_out_reference_checks()
        || profile.proposed_acceptance_reference()
        || levels
            .iter()
            .any(|t| t.case_id().kind() != super::CaseKind::Calibration)
    {
        return Err(crate::cell_current::Error::case(
            "the pre-check replay takes calibration traces under held-out gates",
        ));
    }
    assess_levels(levels, controls, profile)
}

fn assess_levels(
    levels: &[super::Trace; 3],
    controls: &[super::ValidatedControls; 3],
    profile: &super::ReferenceProfile,
) -> Result<ReferenceAssessment> {
    let reference =
        super::check_refinement_recording(levels, controls, profile, false, &mut Vec::new())?;
    let precision = match profile.acceptance_precision_rule() {
        AcceptancePrecisionRule::Fixed => reference_precision(&reference)?,
        AcceptancePrecisionRule::ScaledRawDifferences => scaled_raw_precision(&reference)?,
    };
    let validated = precision
        .all_checks_pass
        .then(|| PrecisionValidatedReference {
            reference,
            precision: precision.clone(),
        });
    Ok(ReferenceAssessment {
        precision,
        validated,
    })
}

/// Reference precision ceilings. `FIXED` is the frozen policy: ten times
/// tighter than the smallest allowance `compare_curves` can ever apply.
/// `scaled` is the proposed per-condition rule: one tenth of the allowance
/// the prediction for that same condition is graded against. Every scaled
/// ceiling is at least the fixed one, so it can only admit more references.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub(crate) struct Ceilings {
    pub shape_c: f64,
    pub energy_j: f64,
    pub averaged_current_a: f64,
    pub initial_endpoint_a: f64,
    pub final_endpoint_a: f64,
    pub timing_s: f64,
    pub control_activity_c: f64,
}

impl Ceilings {
    pub(crate) const FIXED: Self = Self {
        shape_c: 2e-18,
        energy_j: 1.8e-18,
        averaged_current_a: 1e-6,
        initial_endpoint_a: 1e-10,
        final_endpoint_a: 1e-10,
        timing_s: 2e-12,
        control_activity_c: 2e-18,
    };

    /// Mirrors each allowance in `compare_curves`. Static-control activity
    /// adds directly to the reference's shape error, so it shares that ceiling.
    pub(crate) fn scaled(scale: &PrecisionScale) -> Result<Self> {
        // Each allowance is its floor times a factor of at least one, so the
        // fixed ceiling is reproduced exactly at every floor.
        let fixed = Self::FIXED;
        let charge = (scale.activity_c / CHARGE_FLOOR_C).max(1.0);
        let endpoint = |current: f64| (0.1 * current.abs() / 1e-9).max(1.0);
        let ceilings = Self {
            shape_c: fixed.shape_c * charge,
            energy_j: fixed.energy_j * charge,
            averaged_current_a: fixed.averaged_current_a
                * (0.2 * scale.peak_excess_a / 10e-6).max(1.0),
            initial_endpoint_a: fixed.initial_endpoint_a * endpoint(scale.initial_a),
            final_endpoint_a: fixed.final_endpoint_a * endpoint(scale.final_a),
            timing_s: fixed.timing_s * (0.1 * scale.timing_span_s / 20e-12).max(1.0),
            control_activity_c: fixed.control_activity_c * charge,
        };
        for value in [
            ceilings.shape_c,
            ceilings.energy_j,
            ceilings.averaged_current_a,
            ceilings.initial_endpoint_a,
            ceilings.final_endpoint_a,
            ceilings.timing_s,
            ceilings.control_activity_c,
        ] {
            validate_finite(value, "scaled reference precision ceiling")?;
        }
        Ok(ceilings)
    }
}

/// The finest-reference quantities that set `compare_curves` allowances.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub(crate) struct PrecisionScale {
    pub activity_c: f64,
    pub peak_excess_a: f64,
    pub initial_a: f64,
    pub final_a: f64,
    /// t90 - t10 of an active reference; zero when timing is unavailable.
    pub timing_span_s: f64,
}

impl PrecisionScale {
    /// Uses the finest raw trace, the same curve predictions are graded against.
    pub(crate) fn of_finest(reference: &super::ValidatedReference) -> Result<Self> {
        let trace = reference.finest_trace();
        let endpoints = trace.endpoints();
        let curve = trace.supply_current_a();
        // Measured without a profile charge floor, exactly as compare_curves.
        let measurements =
            measure_curve(curve, endpoints, reference.finest_measurements().window())?;
        // A curve compared with itself yields only its own averaged peak.
        let peaks =
            super::averaged::continuous_peaks(curve, curve, endpoints, measurements.window())?;
        let timing_span_s = match measurements.activity_timing() {
            ActivityTiming::Available { t10_s, t90_s, .. } => t90_s - t10_s,
            ActivityTiming::Unavailable => 0.0,
        };
        Ok(Self {
            activity_c: measurements.activity_charge_c(),
            peak_excess_a: peaks.reference_peak_excess_a,
            initial_a: endpoints.initial_a(),
            final_a: endpoints.final_a(),
            timing_span_s,
        })
    }
}

/// Whether the raw-to-reconstructed/resampled representation residuals are
/// added to the adjacent raw-level differences. The frozen policy counts
/// them. Predictions are graded against the raw finest curve, so the proposed
/// policy excludes them; the residuals are still required and checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Residuals {
    Counted,
    Excluded,
}

/// One complete precision rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PrecisionRule {
    pub ceilings: Ceilings,
    pub residuals: Residuals,
    pub gate_static_control_activity: bool,
    pub scale: Option<PrecisionScale>,
}

impl PrecisionRule {
    /// The frozen full53/full54 rule.
    pub(crate) const FIXED: Self = Self {
        ceilings: Ceilings::FIXED,
        residuals: Residuals::Counted,
        gate_static_control_activity: true,
        scale: None,
    };

    /// The rule approved on October 21, 2026 for the outer-twelfths policy.
    /// Static-control activity is not gated: on calibration it was closely
    /// converged across the tested levels. Settling, the control quiescence
    /// gate and the control convergence budgets still apply.
    pub(crate) fn scaled_raw(reference: &super::ValidatedReference) -> Result<Self> {
        let scale = PrecisionScale::of_finest(reference)?;
        Ok(Self {
            ceilings: Ceilings::scaled(&scale)?,
            residuals: Residuals::Excluded,
            gate_static_control_activity: false,
            scale: Some(scale),
        })
    }
}

fn reference_precision(reference: &super::ValidatedReference) -> Result<ReferencePrecision> {
    reference_precision_with(reference, &PrecisionRule::FIXED)
}

/// The exact route used for an outer-twelfths reference and by the
/// calibration diagnostic, so the replay tests the frozen arithmetic.
pub(crate) fn scaled_raw_precision(
    reference: &super::ValidatedReference,
) -> Result<ReferencePrecision> {
    reference_precision_with(reference, &PrecisionRule::scaled_raw(reference)?)
}

fn reference_precision_with(
    reference: &super::ValidatedReference,
    rule: &PrecisionRule,
) -> Result<ReferencePrecision> {
    let (ceilings, residuals) = (&rule.ceilings, rule.residuals);
    if reference.discontinuous_signatures.len() != 3 {
        return Err(crate::cell_current::Error::case(
            "acceptance precision requires all three reconstruction records",
        ));
    }
    let mut classes = Vec::new();
    for activity in reference.event_activity {
        let threshold = NOISE_FLOOR_C.max(10.0 * activity.baseline_charge_c);
        validate_finite(threshold, "reference precision activity threshold")?;
        classes.push(if activity.activity_charge_c <= NOISE_FLOOR_C {
            ReferenceTimingClass::Quiet
        } else if activity.activity_charge_c <= threshold {
            ReferenceTimingClass::BaselineDominated
        } else {
            ReferenceTimingClass::Active
        });
    }
    let classes: [ReferenceTimingClass; 3] = classes.try_into().unwrap();
    let classification_valid = classes
        .iter()
        .all(|c| *c == classes[0] && *c != ReferenceTimingClass::BaselineDominated);
    let mut pairs = Vec::new();
    for i in 0..2 {
        let raw = &reference.event_convergence[i];
        let left = &reference.discontinuous_signatures[i];
        let right = &reference.discontinuous_signatures[i + 1];
        let residual = left.acceptance_shape_residual_c.ok_or_else(|| {
            crate::cell_current::Error::case("coarse reference lacks its representation L1 bound")
        })? + right.acceptance_shape_residual_c.ok_or_else(|| {
            crate::cell_current::Error::case("fine reference lacks its representation L1 bound")
        })?;
        validate_finite(residual, "reference precision representation residual")?;
        if residual < 0.0 {
            return Err(crate::cell_current::Error::numeric(
                "negative representation residual",
            ));
        }
        let (shape, energy) = match residuals {
            Residuals::Counted => (
                raw.integrated_absolute_current_difference_c + residual,
                raw.total_signed_energy_difference_j + 1.8 * residual,
            ),
            Residuals::Excluded => (
                raw.integrated_absolute_current_difference_c,
                raw.total_signed_energy_difference_j,
            ),
        };
        let window = reference.event_measurements[i].window();
        if window.start_s() >= 0.0 || window.end_s() <= 0.0 {
            return Err(crate::cell_current::Error::case(
                "acceptance reference window must straddle the input origin",
            ));
        }
        let baseline = raw.initial_endpoint_difference_a * (-window.start_s())
            + raw.final_endpoint_difference_a * window.end_s();
        let timing = if classes[i] == ReferenceTimingClass::Active
            && classes[i + 1] == ReferenceTimingClass::Active
        {
            let raw = raw.timing_difference_s.ok_or_else(|| {
                crate::cell_current::Error::case("active reference pair lacks timing convergence")
            })?;
            let a = left.acceptance_timing_residual_s.ok_or_else(|| {
                crate::cell_current::Error::case(
                    "active coarse reference lacks reconstruction timing",
                )
            })?;
            let b = right.acceptance_timing_residual_s.ok_or_else(|| {
                crate::cell_current::Error::case(
                    "active fine reference lacks reconstruction timing",
                )
            })?;
            let error = |i: usize| match residuals {
                Residuals::Counted => raw[i] + a[i] + b[i],
                Residuals::Excluded => raw[i],
            };
            Some([
                Check::new(error(0), ceilings.timing_s)?,
                Check::new(error(1), ceilings.timing_s)?,
                Check::new(error(2), ceilings.timing_s)?,
            ])
        } else {
            None
        };
        pairs.push(PrecisionPair {
            integrated_shape_c: Check::new(shape, ceilings.shape_c)?,
            total_energy_j: Check::new(energy, ceilings.energy_j)?,
            excess_energy_j: Check::new(energy + 1.8 * baseline, ceilings.energy_j)?,
            averaged_current_a: Check::new(
                shape / super::averaged::AVERAGE_WIDTH_S,
                ceilings.averaged_current_a,
            )?,
            initial_endpoint_a: Check::new(
                raw.initial_endpoint_difference_a,
                ceilings.initial_endpoint_a,
            )?,
            final_endpoint_a: Check::new(
                raw.final_endpoint_difference_a,
                ceilings.final_endpoint_a,
            )?,
            timing_s: timing,
        });
    }
    let controls = reference
        .initial_control_measurements
        .iter()
        .chain(reference.final_control_measurements.iter())
        .map(|m| Check::new(m.activity_charge_c(), ceilings.control_activity_c))
        .collect::<Result<Vec<_>>>()?;
    let pairs: [PrecisionPair; 2] = pairs.try_into().unwrap();
    let controls: [Check; 6] = controls.try_into().unwrap();
    let all_checks_pass = classification_valid
        && pairs.iter().all(PrecisionPair::passed)
        && (!rule.gate_static_control_activity || controls.iter().all(|c| c.passed));
    Ok(ReferencePrecision {
        event_pairs: pairs,
        static_control_activity_c: controls,
        static_control_activity_gated: rule.gate_static_control_activity,
        scale: rule.scale,
        timing_classes: classes,
        timing_classification_valid: classification_valid,
        all_checks_pass,
    })
}

/// Opt-in calibration diagnostic: score an already validated calibration
/// reference under both the frozen fixed ceilings and the proposed scaled
/// ceilings. Calibration profiles skip the acceptance representation
/// residuals, so they are recomputed with the same functions. Calibration
/// traces use calibration recipes and timing gates, so this is evidence
/// about the rule, not a held-out reference proof.
#[cfg(test)]
pub(crate) fn calibration_precision_diagnostic(
    mut reference: super::ValidatedReference,
    levels: &[crate::cell_current::Trace; 3],
    profile: &super::ReferenceProfile,
) -> Result<serde_json::Value> {
    if profile.proposed_acceptance_reference() || reference.discontinuous_signatures.len() != 3 {
        return Err(crate::cell_current::Error::case(
            "calibration precision diagnostic needs a discontinuous calibration reference",
        ));
    }
    for (level, trace) in levels.iter().enumerate() {
        reference.discontinuous_signatures[level] =
            super::discontinuous_signature_with(trace, profile, true)?.1;
    }
    // Calibration hides timing below its own charge floor. Measure each raw
    // level without that floor, as the acceptance comparison does.
    let timing = levels
        .iter()
        .zip(&reference.event_measurements)
        .map(|(trace, m)| {
            measure_curve(trace.supply_current_a(), trace.endpoints(), m.window())
                .map(|raw| raw.activity_timing())
        })
        .collect::<Result<Vec<_>>>()?;
    for pair in 0..2 {
        let convergence = &mut reference.event_convergence[pair];
        if convergence.timing_difference_s.is_none() {
            if let (
                ActivityTiming::Available {
                    t10_s: a10,
                    t50_s: a50,
                    t90_s: a90,
                },
                ActivityTiming::Available {
                    t10_s: b10,
                    t50_s: b50,
                    t90_s: b90,
                },
            ) = (timing[pair], timing[pair + 1])
            {
                convergence.timing_difference_s =
                    Some([(a10 - b10).abs(), (a50 - b50).abs(), (a90 - b90).abs()]);
            }
        }
    }
    let fixed = reference_precision(&reference)?;
    let approved = PrecisionRule::scaled_raw(&reference)?;
    let (scale, ceilings) = (approved.scale.unwrap(), approved.ceilings);
    let scaled = reference_precision_with(
        &reference,
        &PrecisionRule {
            residuals: Residuals::Counted,
            gate_static_control_activity: true,
            ..approved
        },
    )?;
    let scaled_raw = reference_precision_with(
        &reference,
        &PrecisionRule {
            gate_static_control_activity: true,
            ..approved
        },
    )?;
    // Exactly the route an outer-twelfths reference takes.
    let approved = scaled_raw_precision(&reference)?;
    let raw_timing: Vec<_> = reference
        .event_convergence
        .iter()
        .map(|pair| pair.timing_difference_s)
        .collect();
    Ok(serde_json::json!({
        "fixed": fixed, "scale": scale, "scaled_ceilings": ceilings, "scaled": scaled,
        "scaled_raw": scaled_raw, "approved": approved, "raw_timing_difference_s": raw_timing,
    }))
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Timing {
    QuiescentReference,
    ActiveBaselineDominatedReference,
    QuiescentPrediction,
    Available {
        t10_s: Check,
        t50_s: Check,
        t90_s: Check,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ComparisonOutcome {
    Pass,
    Mismatch,
    InvalidReference,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Comparison {
    pub accuracy_claim: &'static str,
    pub outcome: ComparisonOutcome,
    pub reference_activity_c: f64,
    pub reference_peak_excess_a: f64,
    pub total_energy_j: Check,
    pub excess_energy_j: Check,
    pub integrated_shape_c: Check,
    pub averaged_current_a: Check,
    pub averaged_current_center_s: f64,
    pub initial_endpoint_a: Check,
    pub final_endpoint_a: Check,
    pub timing: Timing,
}

/// Compare represented currents only, without conferring provenance or
/// reference precision. A native caller must separately validate the three
/// levels, matching controls, reconstruction, identities and frozen contract.
pub(crate) fn compare_curves(
    prediction: &Curve,
    prediction_endpoints: Endpoints,
    reference: &Curve,
    reference_endpoints: Endpoints,
    window: Window,
) -> Result<Comparison> {
    let r = measure_curve(reference, reference_endpoints, window)?;
    let p = measure_curve(prediction, prediction_endpoints, window)?;
    let peaks =
        super::averaged::continuous_peaks(prediction, reference, reference_endpoints, window)?;
    let (_, shape) = absolute_current_difference(prediction, reference, window)?;
    let activity = r.activity_charge_c();
    let normalizer = activity.max(CHARGE_FLOOR_C);
    let energy_allowance = 0.1 * 1.8 * normalizer;
    let total_energy_j = Check::new(
        (p.total_signed_energy_j() - r.total_signed_energy_j()).abs(),
        energy_allowance,
    )?;
    let excess_energy_j = Check::new(
        (p.signed_excess_energy_j() - r.signed_excess_energy_j()).abs(),
        energy_allowance,
    )?;
    let integrated_shape_c = Check::new(shape, 0.2 * normalizer)?;
    let averaged_current_a = Check::new(
        peaks.maximum_difference_a,
        10e-6_f64.max(0.2 * peaks.reference_peak_excess_a),
    )?;
    let endpoint = |predicted: f64, observed: f64| {
        Check::new(
            (predicted - observed).abs(),
            1e-9_f64.max(0.1 * observed.abs()),
        )
    };
    let initial_endpoint_a = endpoint(
        prediction_endpoints.initial_a(),
        reference_endpoints.initial_a(),
    )?;
    let final_endpoint_a = endpoint(
        prediction_endpoints.final_a(),
        reference_endpoints.final_a(),
    )?;
    let baseline_charge = (reference_endpoints.final_a() - reference_endpoints.initial_a()).abs()
        * (window.end_s() - window.start_s());
    validate_finite(baseline_charge, "proposed acceptance baseline charge")?;
    let threshold = NOISE_FLOOR_C.max(10.0 * baseline_charge);
    validate_finite(threshold, "proposed acceptance timing threshold")?;
    let timing = if activity <= NOISE_FLOOR_C {
        Timing::QuiescentReference
    } else if activity <= threshold {
        Timing::ActiveBaselineDominatedReference
    } else if p.activity_charge_c() <= NOISE_FLOOR_C {
        Timing::QuiescentPrediction
    } else {
        match (p.activity_timing(), r.activity_timing()) {
            (
                ActivityTiming::Available {
                    t10_s: p10,
                    t50_s: p50,
                    t90_s: p90,
                },
                ActivityTiming::Available {
                    t10_s: r10,
                    t50_s: r50,
                    t90_s: r90,
                },
            ) => {
                let limit = 20e-12_f64.max(0.1 * (r90 - r10));
                Timing::Available {
                    t10_s: Check::new((p10 - r10).abs(), limit)?,
                    t50_s: Check::new((p50 - r50).abs(), limit)?,
                    t90_s: Check::new((p90 - r90).abs(), limit)?,
                }
            }
            _ => {
                return Err(crate::cell_current::Error::numeric(
                    "active curve has no activity timing",
                ));
            }
        }
    };
    let scalar_pass = [
        total_energy_j,
        excess_energy_j,
        integrated_shape_c,
        averaged_current_a,
        initial_endpoint_a,
        final_endpoint_a,
    ]
    .iter()
    .all(|c| c.passed);
    let outcome = match timing {
        Timing::ActiveBaselineDominatedReference => ComparisonOutcome::InvalidReference,
        Timing::QuiescentPrediction => ComparisonOutcome::Mismatch,
        Timing::Available {
            t10_s,
            t50_s,
            t90_s,
        } if !(scalar_pass && t10_s.passed && t50_s.passed && t90_s.passed) => {
            ComparisonOutcome::Mismatch
        }
        _ if !scalar_pass => ComparisonOutcome::Mismatch,
        _ => ComparisonOutcome::Pass,
    };
    Ok(Comparison {
        accuracy_claim: "development_curve_comparison_only",
        outcome,
        reference_activity_c: activity,
        reference_peak_excess_a: peaks.reference_peak_excess_a,
        total_energy_j,
        excess_energy_j,
        integrated_shape_c,
        averaged_current_a,
        averaged_current_center_s: peaks.difference_center_s,
        initial_endpoint_a,
        final_endpoint_a,
        timing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cell_current::Point;

    fn window() -> Window {
        Window::try_new(-1e-9, 1e-9).unwrap()
    }
    fn endpoints(a: f64, b: f64) -> Endpoints {
        Endpoints::try_new(a, b).unwrap()
    }
    fn curve(points: &[(f64, f64)]) -> Curve {
        Curve::with_jumps(
            points
                .iter()
                .map(|&(t, y)| Point::try_new(t, y).unwrap())
                .collect(),
        )
        .unwrap()
    }
    fn zero() -> Curve {
        curve(&[(-1e-9, 0.0), (1e-9, 0.0)])
    }
    fn pulse(amplitude: f64) -> Curve {
        curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.0, amplitude),
            (100e-12, amplitude),
            (100e-12, 0.0),
            (1e-9, 0.0),
        ])
    }

    #[test]
    fn identical_active_discontinuous_currents_pass_every_gate() {
        let c = pulse(-100e-6);
        let r = compare_curves(&c, endpoints(0.0, 0.0), &c, endpoints(0.0, 0.0), window()).unwrap();
        assert_eq!(r.outcome, ComparisonOutcome::Pass);
        assert!(matches!(r.timing, Timing::Available { .. }));
        assert!(r.total_energy_j.passed && r.excess_energy_j.passed);
    }

    #[test]
    fn active_reference_with_quiet_prediction_fails_without_infinite_numbers() {
        let r = compare_curves(
            &zero(),
            endpoints(0.0, 0.0),
            &pulse(100e-6),
            endpoints(0.0, 0.0),
            window(),
        )
        .unwrap();
        assert_eq!(r.outcome, ComparisonOutcome::Mismatch);
        assert_eq!(r.timing, Timing::QuiescentPrediction);
        assert!(
            !r.total_energy_j.passed
                && !r.integrated_shape_c.passed
                && !r.averaged_current_a.passed
        );
        serde_json::to_vec(&r).unwrap();
    }

    #[test]
    fn quiet_reference_keeps_endpoint_and_shape_gates() {
        let c = curve(&[(-1e-9, 2e-9), (1e-9, 2e-9)]);
        let r = compare_curves(
            &c,
            endpoints(2e-9, 2e-9),
            &zero(),
            endpoints(0.0, 0.0),
            window(),
        )
        .unwrap();
        assert_eq!(r.timing, Timing::QuiescentReference);
        assert_eq!(r.outcome, ComparisonOutcome::Mismatch);
        assert!(!r.initial_endpoint_a.passed && !r.final_endpoint_a.passed);
        assert!(r.integrated_shape_c.passed);
    }

    #[test]
    fn active_baseline_dominated_reference_is_invalid_even_when_model_matches() {
        let c = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.0, 11e-6),
            (100e-12, 11e-6),
            (100e-12, 1e-6),
            (1e-9, 1e-6),
        ]);
        let r =
            compare_curves(&c, endpoints(0.0, 1e-6), &c, endpoints(0.0, 1e-6), window()).unwrap();
        assert_eq!(r.timing, Timing::ActiveBaselineDominatedReference);
        assert_eq!(r.outcome, ComparisonOutcome::InvalidReference);
    }

    #[test]
    fn endpoint_limits_use_absolute_reference_and_inclusive_floor() {
        let c = curve(&[(-1e-9, -10e-9), (1e-9, -10e-9)]);
        let p = curve(&[(-1e-9, -11e-9), (1e-9, -11e-9)]);
        let r = compare_curves(
            &p,
            endpoints(-11e-9, -11e-9),
            &c,
            endpoints(-10e-9, -10e-9),
            window(),
        )
        .unwrap();
        assert!(r.initial_endpoint_a.passed && r.final_endpoint_a.passed);
        assert_eq!(r.initial_endpoint_a.allowance, 1e-9);
    }

    #[test]
    fn check_equality_is_inclusive_and_nonfinite_arithmetic_is_rejected() {
        assert!(Check::new(1.0, 1.0).unwrap().passed);
        assert!(
            !Check::new(f64::from_bits(1.0f64.to_bits() + 1), 1.0)
                .unwrap()
                .passed
        );
        assert!(Check::new(f64::INFINITY, 1.0).is_err());
        assert!(Check::new(1.0, f64::NAN).is_err());
        assert!(Check::new(-1.0, 1.0).is_err());
        assert!(Check::new(0.0, 0.0).is_err());
    }

    fn reference_fixture(
        shifts: [f64; 3],
        control_noise: f64,
    ) -> (
        [super::super::Trace; 3],
        [super::super::ValidatedControls; 3],
        super::super::ReferenceProfile,
    ) {
        reference_fixture_with_ramp(shifts, control_noise, 10e-12)
    }

    fn reference_fixture_with_ramp(
        shifts: [f64; 3],
        control_noise: f64,
        ramp_s: f64,
    ) -> (
        [super::super::Trace; 3],
        [super::super::ValidatedControls; 3],
        super::super::ReferenceProfile,
    ) {
        reference_fixture_for_policy(shifts, control_noise, ramp_s, false)
    }

    fn reference_fixture_for_policy(
        shifts: [f64; 3],
        control_noise: f64,
        ramp_s: f64,
        outer_twelfths: bool,
    ) -> (
        [super::super::Trace; 3],
        [super::super::ValidatedControls; 3],
        super::super::ReferenceProfile,
    ) {
        reference_fixture_with_noises(shifts, [control_noise; 3], ramp_s, outer_twelfths)
    }

    /// `control_noise` is each level's static-control excess current, held for
    /// 100 ps, so 2.5e-7 A gives an activity charge of 2.5e-17 C.
    fn reference_fixture_with_noises(
        shifts: [f64; 3],
        control_noise: [f64; 3],
        ramp_s: f64,
        outer_twelfths: bool,
    ) -> (
        [super::super::Trace; 3],
        [super::super::ValidatedControls; 3],
        super::super::ReferenceProfile,
    ) {
        use crate::cell_current::{
            acceptance_reference, events, parse_inputs, parse_profile, types::Sha256, CaseKind,
            HeldOutSet,
        };
        let inputs = parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let base=parse_profile(include_bytes!("../../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"),&inputs).unwrap();
        let (inputs, profile) = if outer_twelfths {
            let inputs = inputs.with_held_out_set(HeldOutSet::OuterTwelfths).unwrap();
            let profile = acceptance_reference::parse_outer_twelfths(
                acceptance_reference::OUTER_TWELFTHS_POLICY_BYTES,
                &inputs,
                &base,
            )
            .unwrap();
            (inputs, profile)
        } else {
            let profile =
                acceptance_reference::parse(acceptance_reference::POLICY_BYTES, &inputs, &base)
                    .unwrap();
            (inputs, profile)
        };
        let cases = [
            CaseKind::HeldOut,
            CaseKind::HeldOutInitialControl,
            CaseKind::HeldOutFinalControl,
        ]
        .map(|kind| events::cases(&inputs, kind).unwrap().remove(0));
        let window = profile
            .event_grid(cases[0].id().event())
            .unwrap()
            .analysis_window();
        let (a, b) = (window.start_s(), window.end_s());
        let width = (b * 0.5).min(0.5e-9);
        let mut traces = Vec::new();
        let mut controls = Vec::new();
        for level in 0..3 {
            let shift = shifts[level];
            // Tests choose a resolved or unresolved synthetic edge explicitly.
            let event = [
                (a, 0.0),
                (shift, 0.0),
                (shift + ramp_s, 2e-7),
                (shift + width, 2e-7),
                (shift + width + ramp_s, 0.0),
                (b, 0.0),
            ];
            let control = [
                (a, 0.0),
                (0.0, 0.0),
                (1e-12, control_noise[level]),
                (100e-12, control_noise[level]),
                (101e-12, 0.0),
                (b, 0.0),
            ];
            let make = |case: &crate::cell_current::Case, points: &[(f64, f64)]| {
                use crate::cell_current::types::{
                    DirectSourceRuntimeSettingsEvidence, EffectiveSettingsEvidence, Process,
                    RunContext,
                };
                let cell = inputs
                    .events()
                    .iter()
                    .find(|e| e.id() == case.id().event())
                    .unwrap()
                    .cell();
                let declared = profile.level(level).unwrap();
                // Synthetic runtime facts for software verification only; the
                // R2 recipe must not be misrepresented as a Liberty TT section.
                let direct = DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
                    inputs.cells()[0].temperature_c(),
                    Process::Typical,
                    inputs
                        .native_input_recipe()
                        .unwrap()
                        .model_selection_id()
                        .to_owned(),
                    inputs.ngspice().compatibility_settings().to_vec(),
                    crate::cell_current::process::calibration_method_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(case.id().kind()),
                    )
                    .unwrap(),
                    crate::cell_current::process::calibration_relative_tolerance_for_invocation(
                        &profile,
                        level,
                        Some(cell),
                        Some(case.id().kind()),
                    )
                    .unwrap(),
                    declared.absolute_tolerance_a(),
                    Sha256::try_new("b".repeat(64), "synthetic stdout").unwrap(),
                    Sha256::try_new("c".repeat(64), "synthetic stderr").unwrap(),
                )
                .unwrap()
                .with_verified_invocation_context(Some(cell), Some(case.id().kind()));
                let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
                    &inputs,
                    &profile,
                    level as u8,
                    direct,
                )
                .unwrap();
                let rendered =
                    crate::cell_current::deck::render_checked_deck(&inputs, &profile, case, level)
                        .unwrap();
                let context = RunContext::from_canonical_invocation(
                    rendered.into_invocation(),
                    &inputs,
                    &profile,
                    effective,
                )
                .unwrap();
                let emitted = context.emitted_inputs().clone();
                let output = super::super::tests::expected_output_for_case(case, points);
                super::super::tests::trace_for_case_with_context(
                    case,
                    context,
                    points,
                    endpoints(0.0, 0.0),
                    output,
                    emitted,
                )
            };
            let event = make(&cases[0], &event);
            let initial = make(&cases[1], &control);
            let final_control = make(&cases[2], &control);
            controls.push(
                crate::cell_current::check_controls(&event, &initial, &final_control, &profile)
                    .unwrap(),
            );
            traces.push(event);
        }
        (
            traces.try_into().unwrap(),
            controls.try_into().unwrap(),
            profile,
        )
    }

    #[test]
    fn scaled_ceilings_equal_fixed_at_the_floors_and_grow_with_each_allowance() {
        let small = PrecisionScale {
            activity_c: 0.05e-15,
            peak_excess_a: 1e-6,
            initial_a: 1e-12,
            final_a: -1e-12,
            timing_span_s: 0.0,
        };
        assert_eq!(Ceilings::scaled(&small).unwrap(), Ceilings::FIXED);
        let large = PrecisionScale {
            activity_c: 100e-15,
            peak_excess_a: 1e-3,
            initial_a: -1e-6,
            final_a: 2e-6,
            timing_span_s: 1e-9,
        };
        let c = Ceilings::scaled(&large).unwrap();
        let close = |a: f64, b: f64| assert!((a - b).abs() <= 1e-12 * b, "{a} != {b}");
        // One tenth of each compare_curves allowance for this reference.
        close(c.shape_c, 0.1 * 0.2 * 100e-15);
        close(c.energy_j, 0.1 * 0.1 * 1.8 * 100e-15);
        close(c.averaged_current_a, 0.1 * 0.2 * 1e-3);
        close(c.initial_endpoint_a, 0.1 * 0.1 * 1e-6);
        close(c.final_endpoint_a, 0.1 * 0.1 * 2e-6);
        close(c.timing_s, 0.1 * 0.1 * 1e-9);
        close(c.control_activity_c, c.shape_c);
        let mut bad = large;
        bad.activity_c = f64::INFINITY;
        assert!(Ceilings::scaled(&bad).is_err());
    }

    #[test]
    fn excluded_residuals_keep_raw_level_differences_and_drop_only_representation() {
        let (levels, controls, profile) =
            reference_fixture_with_ramp([0.0, 1e-12, 1e-12], 0.0, 1e-12);
        let reference = super::super::check_refinement_recording(
            &levels,
            &controls,
            &profile,
            false,
            &mut Vec::new(),
        )
        .unwrap();
        let counted = reference_precision_with(&reference, &PrecisionRule::FIXED).unwrap();
        let excluded = reference_precision_with(
            &reference,
            &PrecisionRule {
                residuals: Residuals::Excluded,
                ..PrecisionRule::FIXED
            },
        )
        .unwrap();
        // Same verdicts as the frozen route, which fails on reconstruction timing.
        assert!(!counted.all_checks_pass);
        assert!(excluded.all_checks_pass, "{excluded:#?}");
        for (pair, (c, e)) in counted
            .event_pairs
            .iter()
            .zip(&excluded.event_pairs)
            .enumerate()
        {
            let raw = &reference.event_convergence[pair];
            assert_eq!(
                e.integrated_shape_c.error,
                raw.integrated_absolute_current_difference_c
            );
            assert!(e.integrated_shape_c.error <= c.integrated_shape_c.error);
            assert_eq!(e.initial_endpoint_a, c.initial_endpoint_a);
            assert_eq!(e.final_endpoint_a, c.final_endpoint_a);
            if let (Some(et), Some(raw_t)) = (&e.timing_s, raw.timing_difference_s) {
                assert!(et.iter().zip(raw_t).all(|(check, t)| check.error == t));
            }
        }
        assert_eq!(
            excluded.static_control_activity_c,
            counted.static_control_activity_c
        );
    }

    #[test]
    fn a_control_between_the_floor_and_its_limit_passes_only_under_that_limit() {
        use crate::cell_current::acceptance_reference::UNEVEN_LOWER_STATIC_CONTROL_LIMIT_C as LIMIT;
        let fixture = |noise| reference_fixture_with_noises([0.0; 3], noise, 10e-12, true);
        let error = |levels: &_, controls: &_, profile: &_| match assess_reference(
            levels, controls, profile,
        ) {
            Ok(_) => panic!("the reference must be refused"),
            Err(error) => error.to_string(),
        };

        // Above the event floor: refused with the floor as its limit.
        let (levels, controls, profile) = fixture([2.5e-7; 3]);
        assert!(error(&levels, &controls, &profile).contains(
            "initial static controls are not strictly below the charge-floor quiescence threshold"
        ));

        // Below the policy's limit: a valid reference, with the same event
        // timing classes and precision terms as a quiet control.
        let limited = profile.with_static_control_limit(LIMIT);
        let assessed = assess_reference(&levels, &controls, &limited).unwrap();
        assert!(assessed.precision().all_checks_pass);
        let (quiet_levels, quiet_controls, quiet_profile) = fixture([0.0; 3]);
        let quiet = assess_reference(
            &quiet_levels,
            &quiet_controls,
            &quiet_profile.with_static_control_limit(LIMIT),
        )
        .unwrap();
        let events = |assessment: &ReferenceAssessment| {
            let mut value = serde_json::to_value(assessment.precision()).unwrap();
            value
                .as_object_mut()
                .unwrap()
                .remove("static_control_activity_c");
            value
        };
        assert_eq!(events(&assessed), events(&quiet));

        // At or above the limit, or crossing it between levels: refused, naming it.
        let (levels, controls, profile) = fixture([3.1e-7; 3]);
        let profile = profile.with_static_control_limit(LIMIT);
        assert!(error(&levels, &controls, &profile).contains(
            "initial static controls are not strictly below the static-control quiescence threshold"
        ));
        let (levels, controls, profile) = fixture([2.9e-7, 2.9e-7, 3.1e-7]);
        let profile = profile.with_static_control_limit(LIMIT);
        assert!(error(&levels, &controls, &profile)
            .contains("initial control refinement changes its static-control activity relation"));
    }

    #[test]
    fn outer_twelfths_policy_applies_the_approved_rule() {
        // Control noise fails only the static-control magnitude ceiling; the
        // reconstruction ramp fails only the counted representation timing.
        for (noise, ramp) in [(50e-9, 10e-12), (0.0, 1e-12)] {
            let shifts = if ramp == 1e-12 {
                [0.0, 1e-12, 1e-12]
            } else {
                [0.0; 3]
            };
            let (levels, controls, profile) =
                reference_fixture_for_policy(shifts, noise, ramp, false);
            assert!(
                !assess_reference(&levels, &controls, &profile)
                    .unwrap()
                    .precision()
                    .all_checks_pass
            );
            let (levels, controls, profile) =
                reference_fixture_for_policy(shifts, noise, ramp, true);
            let assessment = assess_reference(&levels, &controls, &profile).unwrap();
            let precision = assessment.precision().clone();
            assert!(precision.all_checks_pass, "{precision:#?}");
            assert!(!precision.static_control_activity_gated);
            assert!(precision.scale.is_some());
            assert!(assessment.into_validated().is_ok());
        }
        // The fixed rule's records keep their exact earlier fields.
        let (levels, controls, profile) = reference_fixture([0.0; 3], 0.0);
        let fixed = serde_json::to_value(
            assess_reference(&levels, &controls, &profile)
                .unwrap()
                .precision(),
        )
        .unwrap();
        assert!(fixed.get("static_control_activity_gated").is_none());
        assert!(fixed.get("scale").is_none());
    }

    #[test]
    fn fixed_route_reports_the_frozen_ceilings() {
        let (levels, controls, profile) = reference_fixture([0.0; 3], 0.0);
        let precision = assess_reference(&levels, &controls, &profile)
            .unwrap()
            .precision()
            .clone();
        let pair = &precision.event_pairs[0];
        assert_eq!(pair.integrated_shape_c.allowance, 2e-18);
        assert_eq!(pair.total_energy_j.allowance, 1.8e-18);
        assert_eq!(pair.excess_energy_j.allowance, 1.8e-18);
        assert_eq!(pair.averaged_current_a.allowance, 1e-6);
        assert_eq!(pair.initial_endpoint_a.allowance, 1e-10);
        assert_eq!(pair.final_endpoint_a.allowance, 1e-10);
        assert!(pair
            .timing_s
            .iter()
            .flatten()
            .all(|check| check.allowance == 2e-12));
        assert!(precision
            .static_control_activity_c
            .iter()
            .all(|check| check.allowance == 2e-18));
    }

    #[test]
    fn separate_reference_precision_proof_requires_complete_checked_levels() {
        let (levels, controls, profile) = reference_fixture([0.0; 3], 0.0);
        assert!(super::super::check_refinement(&levels, &controls, &profile).is_err());
        let assessment = assess_reference(&levels, &controls, &profile).unwrap();
        assert!(assessment.precision().all_checks_pass);
        let validated = assessment.into_validated().unwrap();
        assert_eq!(validated.finest_trace(), &levels[2]);
        assert!(validated.precision().timing_classification_valid);
        assert_eq!(validated.diagnostics().event_identities.len(), 3);
        let mut reordered = levels.clone();
        reordered.swap(0, 1);
        assert!(assess_reference(&reordered, &controls, &profile).is_err());
    }

    #[test]
    fn numerical_timing_gate_uses_two_ps_instead_of_calibration_timestep() {
        let (levels, controls, profile) = reference_fixture([0.0, 1e-12, 1e-12], 0.0);
        let assessment = assess_reference(&levels, &controls, &profile).unwrap();
        assert!(
            assessment.precision().all_checks_pass,
            "{:#?}",
            assessment.precision()
        );
        let (levels, controls, profile) = reference_fixture([0.0, 3e-12, 3e-12], 0.0);
        assert!(assess_reference(&levels, &controls, &profile).is_err());
    }

    #[test]
    fn retains_failed_control_noise_numbers_without_issuing_a_precision_proof() {
        let (levels, controls, profile) = reference_fixture([0.0; 3], 50e-9);
        let assessment = assess_reference(&levels, &controls, &profile).unwrap();
        assert!(!assessment.precision().all_checks_pass);
        assert!(assessment
            .precision()
            .static_control_activity_c
            .iter()
            .all(|c| !c.passed && c.error > 2e-18));
        serde_json::to_vec(assessment.precision()).unwrap();
        assert!(assessment.into_validated().is_err());
    }

    #[test]
    fn reconstruction_timing_counts_when_adjacent_native_curves_match() {
        let (levels, controls, profile) =
            reference_fixture_with_ramp([0.0, 1e-12, 1e-12], 0.0, 1e-12);
        assert_eq!(levels[1].supply_current_a(), levels[2].supply_current_a());
        let assessment = assess_reference(&levels, &controls, &profile).unwrap();
        assert!(!assessment.precision().all_checks_pass);
        assert!(assessment.precision().event_pairs[1]
            .timing_s
            .as_ref()
            .unwrap()
            .iter()
            .any(|c| !c.passed));
        assert!(assessment.into_validated().is_err());
    }
}
