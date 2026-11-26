use std::cmp::Ordering;

pub(crate) mod averaged;
pub(crate) mod proposed_acceptance;

use super::evidence::{
    Availability, CaseMetricCheckValues, CaseMetricChecks, CaseMetricValues, CaseMetrics,
    CaseOutcome, CaseResult, EvidenceHash, FailureCode, InclusiveCheck, TimingClassification,
};
use super::types::{
    validate_finite, AcceptanceContract, CaseId, CaseKind, EffectiveSettingsEvidence, Error,
    NoiseThresholdEquality, Prediction, Result, Sha256,
};
use super::{Curve, Endpoints, ReferenceProfile, Trace, ValidatedControls, Window};

const SUPPLY_VOLTAGE_V: f64 = 1.8;

/// Activity quantiles are deliberately unavailable when a current curve has
/// no excess activity.  The later acceptance contract decides whether a
/// nonzero activity level is quiescent, active, or unresolved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ActivityTiming {
    Unavailable,
    Available { t10_s: f64, t50_s: f64, t90_s: f64 },
}

/// Activity compared with the profile-owned charge floor.  Equality remains
/// distinct until an acceptance contract supplies its reviewed policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActivityRelation {
    Below,
    Equal,
    Above,
}

/// The physical quantities that later contract classification needs for every
/// retained refinement level.  This preserves the checked profile relation
/// while deferring the Task 10 equality and baseline-factor decisions.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ActivityEvidence {
    relation: ActivityRelation,
    activity_charge_c: f64,
    baseline_charge_c: f64,
    timing: ActivityTiming,
}

/// Exact physical measurements from one retained piecewise-linear current
/// trace.  Times are relative to the measured input 50% crossing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Measurements {
    window: Window,
    total_signed_energy_j: f64,
    initial_endpoint_a: f64,
    final_endpoint_a: f64,
    signed_excess_energy_j: f64,
    activity_charge_c: f64,
    maximum_absolute_excess_current_a: f64,
    peak_current_a: f64,
    peak_time_s: f64,
    activity_timing: ActivityTiming,
}

impl Measurements {
    pub(crate) fn window(&self) -> Window {
        self.window
    }

    pub(crate) fn total_signed_energy_j(&self) -> f64 {
        self.total_signed_energy_j
    }

    pub(crate) fn initial_endpoint_a(&self) -> f64 {
        self.initial_endpoint_a
    }

    pub(crate) fn final_endpoint_a(&self) -> f64 {
        self.final_endpoint_a
    }

    pub(crate) fn signed_excess_energy_j(&self) -> f64 {
        self.signed_excess_energy_j
    }

    pub(crate) fn activity_charge_c(&self) -> f64 {
        self.activity_charge_c
    }

    pub(crate) fn maximum_absolute_excess_current_a(&self) -> f64 {
        self.maximum_absolute_excess_current_a
    }

    pub(crate) fn peak_current_a(&self) -> f64 {
        self.peak_current_a
    }

    pub(crate) fn peak_time_s(&self) -> f64 {
        self.peak_time_s
    }

    pub(crate) fn activity_timing(&self) -> ActivityTiming {
        self.activity_timing
    }
}

/// Measure a parsed reference or static-control trace over its profile-owned
/// relative analysis window.
pub(crate) fn measure(trace: &Trace, profile: &ReferenceProfile) -> Result<Measurements> {
    let window = validate_trace_for_profile(trace, profile)?;
    let mut measurements = measure_curve(trace.supply_current_a(), trace.endpoints(), window)?;
    if measurements.activity_charge_c() < profile.signal_floors().charge_floor_c() {
        measurements.activity_timing = ActivityTiming::Unavailable;
    }
    Ok(measurements)
}

/// Test-only direct sibling use of the production-visible parsed-trace
/// constructor.  This exercises the same visibility boundary a future
/// `cell_current` consumer would have when replaying a parsed provenance.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn replay_proven_trace_from_sibling_for_test(
    case_id: CaseId,
    provenance: super::TraceProvenance,
    input_voltages: Vec<super::InputVoltage>,
    output_voltage_v: Curve,
    supply_current_a: Curve,
    endpoints: Endpoints,
) -> Result<Trace> {
    Trace::from_parsed_raw(
        case_id,
        provenance,
        input_voltages,
        output_voltage_v,
        supply_current_a,
        endpoints,
    )
}

/// Stable, read-only provenance retained for every level and static control
/// consumed by a validated reference.  It is copied only after the supplied
/// trace has passed the profile/context checks.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct TraceIdentity {
    case_id: CaseId,
    source_sha256: Sha256,
    profile_sha256: Sha256,
    tool_sha256: Sha256,
    deck_sha256: Sha256,
    raw_sha256: Sha256,
    level: u8,
    effective_settings: EffectiveSettingsEvidence,
}

impl TraceIdentity {
    fn from_trace(trace: &Trace) -> Self {
        let context = trace.provenance().context();
        Self {
            case_id: trace.case_id().clone(),
            source_sha256: context.source_sha256().clone(),
            profile_sha256: context.profile_sha256().clone(),
            tool_sha256: context.tool_sha256().clone(),
            deck_sha256: context.deck_sha256().clone(),
            raw_sha256: trace.provenance().raw_sha256().clone(),
            level: context.level(),
            effective_settings: context.effective_settings().clone(),
        }
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn source_sha256(&self) -> &Sha256 {
        &self.source_sha256
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.profile_sha256
    }

    pub(crate) fn tool_sha256(&self) -> &Sha256 {
        &self.tool_sha256
    }

    pub(crate) fn deck_sha256(&self) -> &Sha256 {
        &self.deck_sha256
    }

    pub(crate) fn raw_sha256(&self) -> &Sha256 {
        &self.raw_sha256
    }

    pub(crate) fn level(&self) -> u8 {
        self.level
    }

    pub(crate) fn effective_settings(&self) -> &EffectiveSettingsEvidence {
        &self.effective_settings
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum CurrentComparisonBasis {
    RawFullWindow,
    OneSided,
    MixedRawAndOneSided,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct EventConvergence {
    #[serde(skip_serializing_if = "Option::is_none")]
    current_comparison_basis: Option<CurrentComparisonBasis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    discontinuous: Option<super::discontinuity::Comparison>,
    maximum_current_difference_a: f64,
    integrated_absolute_current_difference_c: f64,
    total_signed_energy_difference_j: f64,
    initial_endpoint_difference_a: f64,
    final_endpoint_difference_a: f64,
    timing_bound_s: f64,
    timing_difference_s: Option<[f64; 3]>,
}

impl EventConvergence {
    pub(crate) fn maximum_current_difference_a(&self) -> f64 {
        self.maximum_current_difference_a
    }

    pub(crate) fn integrated_absolute_current_difference_c(&self) -> f64 {
        self.integrated_absolute_current_difference_c
    }

    pub(crate) fn total_signed_energy_difference_j(&self) -> f64 {
        self.total_signed_energy_difference_j
    }

    pub(crate) fn initial_endpoint_difference_a(&self) -> f64 {
        self.initial_endpoint_difference_a
    }

    pub(crate) fn final_endpoint_difference_a(&self) -> f64 {
        self.final_endpoint_difference_a
    }

    pub(crate) fn timing_bound_s(&self) -> f64 {
        self.timing_bound_s
    }

    pub(crate) fn timing_difference_s(&self) -> Option<[f64; 3]> {
        self.timing_difference_s
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub(crate) struct ControlConvergence {
    maximum_current_difference_a: f64,
    integrated_absolute_current_difference_c: f64,
    total_signed_energy_difference_j: f64,
    initial_endpoint_difference_a: f64,
    final_endpoint_difference_a: f64,
}

impl ControlConvergence {
    pub(crate) fn maximum_current_difference_a(&self) -> f64 {
        self.maximum_current_difference_a
    }

    pub(crate) fn integrated_absolute_current_difference_c(&self) -> f64 {
        self.integrated_absolute_current_difference_c
    }

    pub(crate) fn total_signed_energy_difference_j(&self) -> f64 {
        self.total_signed_energy_difference_j
    }

    pub(crate) fn initial_endpoint_difference_a(&self) -> f64 {
        self.initial_endpoint_difference_a
    }

    pub(crate) fn final_endpoint_difference_a(&self) -> f64 {
        self.final_endpoint_difference_a
    }
}

/// An opaque finest reference produced only after all three event levels and
/// their matching controls have been checked.  Coarser records stay as
/// provenance and numerical-convergence evidence; comparison never falls
/// back to them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValidatedReference {
    finest: Trace,
    discontinuous_signatures: Vec<SignatureDiagnostics>,
    event_measurements: [Measurements; 3],
    initial_control_measurements: [Measurements; 3],
    final_control_measurements: [Measurements; 3],
    event_activity: [ActivityEvidence; 3],
    initial_control_activity: [ActivityEvidence; 3],
    final_control_activity: [ActivityEvidence; 3],
    activity_charge_floor_c: f64,
    event_identities: [TraceIdentity; 3],
    initial_control_identities: [TraceIdentity; 3],
    final_control_identities: [TraceIdentity; 3],
    event_convergence: [EventConvergence; 2],
    initial_control_convergence: [ControlConvergence; 2],
    final_control_convergence: [ControlConvergence; 2],
}

/// Portable proof details retained after calibration releases dense traces.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct ReferenceDiagnostics {
    pub(crate) event_identities: [TraceIdentity; 3],
    pub(crate) initial_control_identities: [TraceIdentity; 3],
    pub(crate) final_control_identities: [TraceIdentity; 3],
    pub(crate) event_convergence: [EventConvergence; 2],
    pub(crate) discontinuous_signatures: Vec<SignatureDiagnostics>,
    pub(crate) initial_control_convergence: [ControlConvergence; 2],
    pub(crate) final_control_convergence: [ControlConvergence; 2],
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct SignatureDiagnostics {
    reconstruction: super::discontinuity::Reconstruction,
    maximum_resampling_difference_a: f64,
    original_maximum_resampling_difference_a: f64,
    original_resampling_within_budget: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    acceptance_timing_residual_s: Option<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    acceptance_shape_residual_c: Option<f64>,
}

impl ValidatedReference {
    pub(crate) fn calibration_diagnostics(&self) -> ReferenceDiagnostics {
        ReferenceDiagnostics {
            event_identities: self.event_identities.clone(),
            initial_control_identities: self.initial_control_identities.clone(),
            final_control_identities: self.final_control_identities.clone(),
            event_convergence: self.event_convergence.clone(),
            discontinuous_signatures: self.discontinuous_signatures.clone(),
            initial_control_convergence: self.initial_control_convergence.clone(),
            final_control_convergence: self.final_control_convergence.clone(),
        }
    }

    pub(crate) fn discontinuous_signatures(&self) -> &[SignatureDiagnostics] {
        &self.discontinuous_signatures
    }

    pub(crate) fn finest_trace(&self) -> &Trace {
        &self.finest
    }

    pub(crate) fn finest_measurements(&self) -> &Measurements {
        &self.event_measurements[2]
    }

    pub(crate) fn event_activity_relation(&self) -> ActivityRelation {
        self.event_activity[2].relation
    }

    pub(crate) fn case_id(&self) -> &CaseId {
        self.finest.case_id()
    }

    pub(crate) fn event_identities(&self) -> &[TraceIdentity; 3] {
        &self.event_identities
    }

    pub(crate) fn initial_control_identities(&self) -> &[TraceIdentity; 3] {
        &self.initial_control_identities
    }

    pub(crate) fn final_control_identities(&self) -> &[TraceIdentity; 3] {
        &self.final_control_identities
    }

    pub(crate) fn event_convergence(&self) -> &[EventConvergence; 2] {
        &self.event_convergence
    }

    pub(crate) fn initial_control_convergence(&self) -> &[ControlConvergence; 2] {
        &self.initial_control_convergence
    }

    pub(crate) fn final_control_convergence(&self) -> &[ControlConvergence; 2] {
        &self.final_control_convergence
    }
}

/// Require the three ordered native event levels and every matching static
/// control before a finest-level trace can be used as a reference.
pub(crate) fn check_refinement(
    levels: &[Trace; 3],
    controls: &[ValidatedControls; 3],
    profile: &ReferenceProfile,
) -> Result<ValidatedReference> {
    if profile.proposed_acceptance_reference() {
        return Err(Error::case(
            "held-out profile requires its separate acceptance precision checks",
        ));
    }
    check_refinement_recording(levels, controls, profile, false, &mut Vec::new())
}

pub(crate) fn check_refinement_collect(
    levels: &[Trace; 3],
    controls: &[ValidatedControls; 3],
    profile: &ReferenceProfile,
) -> (Result<ValidatedReference>, Vec<(String, Error)>) {
    if profile.proposed_acceptance_reference() {
        let error =
            Error::case("held-out profile requires its separate acceptance precision checks");
        return (Err(error.clone()), vec![("prerequisites".into(), error)]);
    }
    let mut failures = Vec::new();
    let result = check_refinement_recording(levels, controls, profile, true, &mut failures);
    if let Err(error) = &result {
        if failures.is_empty() {
            failures.push(("prerequisites".into(), error.clone()));
        }
    }
    (result, failures)
}

fn record_refinement_check<T>(
    result: Result<T>,
    label: &str,
    collect: bool,
    failures: &mut Vec<(String, Error)>,
) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if collect => {
            failures.push((label.into(), error));
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn check_refinement_recording(
    levels: &[Trace; 3],
    controls: &[ValidatedControls; 3],
    profile: &ReferenceProfile,
    collect: bool,
    failures: &mut Vec<(String, Error)>,
) -> Result<ValidatedReference> {
    let first_case = levels[0].case_id().clone();
    // Pilot references are validated like calibration ones; model resampling
    // and construction stay calibration-only.
    if !matches!(
        first_case.kind(),
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot
    ) {
        return Err(Error::case(
            "reference refinement requires an event-reference case",
        ));
    }
    let first_context = levels[0].provenance().context();
    let mut event_measurements = Vec::with_capacity(3);
    let mut initial_control_measurements = Vec::with_capacity(3);
    let mut final_control_measurements = Vec::with_capacity(3);
    let mut event_identities = Vec::with_capacity(3);
    let mut initial_control_identities = Vec::with_capacity(3);
    let mut final_control_identities = Vec::with_capacity(3);

    for (expected_level, (trace, validated_controls)) in levels.iter().zip(controls).enumerate() {
        super::trace::validate_reference_trace(trace, profile)?;
        let window = validate_trace_for_profile(trace, profile)?;
        let context = trace.provenance().context();
        if context.level() != expected_level as u8 {
            return Err(Error::case(
                "reference refinement levels must be exactly ordered 0, 1, and 2",
            ));
        }
        if trace.case_id() != &first_case
            || context.source_sha256() != first_context.source_sha256()
            || context.profile_sha256() != first_context.profile_sha256()
            || context.tool_sha256() != first_context.tool_sha256()
        {
            return Err(Error::case(
                "reference refinement traces do not share case/source/profile/tool identity",
            ));
        }
        if validated_controls.reference() != trace {
            return Err(Error::case(
                "validated controls do not retain the supplied reference trace",
            ));
        }
        let recomputed_controls = super::trace::check_controls(
            validated_controls.reference(),
            validated_controls.initial(),
            validated_controls.final_control(),
            profile,
        )?;
        if &recomputed_controls != validated_controls {
            return Err(Error::case(
                "validated controls do not match their checked trace records",
            ));
        }
        for control in [
            validated_controls.initial(),
            validated_controls.final_control(),
        ] {
            super::trace::validate_reference_trace(control, profile)?;
            let control_window = validate_trace_for_profile(control, profile)?;
            if control_window != window
                || control.provenance().context().level() != expected_level as u8
            {
                return Err(Error::case(
                    "control trace window or level does not match its reference level",
                ));
            }
        }
        event_measurements.push(measure(trace, profile)?);
        initial_control_measurements.push(measure(validated_controls.initial(), profile)?);
        final_control_measurements.push(measure(validated_controls.final_control(), profile)?);
        event_identities.push(TraceIdentity::from_trace(trace));
        initial_control_identities.push(TraceIdentity::from_trace(validated_controls.initial()));
        final_control_identities.push(TraceIdentity::from_trace(
            validated_controls.final_control(),
        ));
    }

    let event_measurements: [Measurements; 3] = event_measurements
        .try_into()
        .map_err(|_| Error::case("reference refinement requires three event measurements"))?;
    let initial_control_measurements: [Measurements; 3] =
        initial_control_measurements.try_into().map_err(|_| {
            Error::case("reference refinement requires three initial control measurements")
        })?;
    let final_control_measurements: [Measurements; 3] =
        final_control_measurements.try_into().map_err(|_| {
            Error::case("reference refinement requires three final control measurements")
        })?;
    let event_identities: [TraceIdentity; 3] = event_identities
        .try_into()
        .map_err(|_| Error::case("reference refinement requires three event identities"))?;
    let initial_control_identities: [TraceIdentity; 3] =
        initial_control_identities.try_into().map_err(|_| {
            Error::case("reference refinement requires three initial control identities")
        })?;
    let final_control_identities: [TraceIdentity; 3] = final_control_identities
        .try_into()
        .map_err(|_| Error::case("reference refinement requires three final control identities"))?;

    let event_activity: [ActivityEvidence; 3] = event_measurements
        .iter()
        .map(|measurements| {
            activity_evidence(measurements, profile.signal_floors().charge_floor_c())
        })
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| Error::case("reference refinement requires three event activity records"))?;
    let control_limit_c = profile.static_control_quiescence_charge_c();
    let initial_control_activity: [ActivityEvidence; 3] = initial_control_measurements
        .iter()
        .map(|measurements| activity_evidence(measurements, control_limit_c))
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| {
            Error::case("reference refinement requires three initial control activity records")
        })?;
    let final_control_activity: [ActivityEvidence; 3] = final_control_measurements
        .iter()
        .map(|measurements| activity_evidence(measurements, control_limit_c))
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| {
            Error::case("reference refinement requires three final control activity records")
        })?;
    let limit_name = profile.static_control_limit_name();
    require_consistent_activity_relation(&event_activity, "event", "charge-floor")?;
    require_consistent_activity_relation(&initial_control_activity, "initial control", limit_name)?;
    require_consistent_activity_relation(&final_control_activity, "final control", limit_name)?;
    require_quiescent_static_controls(&initial_control_activity, "initial", limit_name)?;
    require_quiescent_static_controls(&final_control_activity, "final", limit_name)?;

    // Invocation identity is the canonical case role plus refinement level,
    // not the content hash of its deck.  Two levels with identical validated
    // settings may render identical bytes, while their invocation records
    // remain distinct and each context carries its renderer-issued proof.
    let mut invocation_keys = std::collections::BTreeSet::new();
    for identity in event_identities
        .iter()
        .chain(initial_control_identities.iter())
        .chain(final_control_identities.iter())
    {
        if !invocation_keys.insert((identity.case_id().clone(), identity.level())) {
            return Err(Error::case(
                "reference refinement invocation keys repeat a case role and level",
            ));
        }
    }

    let mut discontinuous_signatures = Vec::new();
    for trace in levels {
        if profile.discontinuous_current() {
            discontinuous_signatures.push(discontinuous_signature(trace, profile)?.1);
        } else {
            validate_resampling(trace, profile)?;
        }
    }
    let event_convergence = [
        record_refinement_check(
            check_event_pair(
                &levels[0],
                &event_measurements[0],
                &levels[1],
                &event_measurements[1],
                event_activity[0],
                event_activity[1],
                profile,
                1,
            ),
            "event levels 0/1",
            collect,
            failures,
        )?,
        record_refinement_check(
            check_event_pair(
                &levels[1],
                &event_measurements[1],
                &levels[2],
                &event_measurements[2],
                event_activity[1],
                event_activity[2],
                profile,
                2,
            ),
            "event levels 1/2",
            collect,
            failures,
        )?,
    ];
    let initial_control_convergence = [
        record_refinement_check(
            check_control_pair(
                controls[0].initial(),
                &initial_control_measurements[0],
                initial_control_activity[0],
                controls[1].initial(),
                &initial_control_measurements[1],
                initial_control_activity[1],
                profile,
            ),
            "initial control levels 0/1",
            collect,
            failures,
        )?,
        record_refinement_check(
            check_control_pair(
                controls[1].initial(),
                &initial_control_measurements[1],
                initial_control_activity[1],
                controls[2].initial(),
                &initial_control_measurements[2],
                initial_control_activity[2],
                profile,
            ),
            "initial control levels 1/2",
            collect,
            failures,
        )?,
    ];
    let final_control_convergence = [
        record_refinement_check(
            check_control_pair(
                controls[0].final_control(),
                &final_control_measurements[0],
                final_control_activity[0],
                controls[1].final_control(),
                &final_control_measurements[1],
                final_control_activity[1],
                profile,
            ),
            "final control levels 0/1",
            collect,
            failures,
        )?,
        record_refinement_check(
            check_control_pair(
                controls[1].final_control(),
                &final_control_measurements[1],
                final_control_activity[1],
                controls[2].final_control(),
                &final_control_measurements[2],
                final_control_activity[2],
                profile,
            ),
            "final control levels 1/2",
            collect,
            failures,
        )?,
    ];

    if let Some((_, error)) = failures.first() {
        return Err(error.clone());
    }
    let event_convergence = event_convergence.map(|value| value.expect("all event checks passed"));
    let initial_control_convergence =
        initial_control_convergence.map(|value| value.expect("all initial control checks passed"));
    let final_control_convergence =
        final_control_convergence.map(|value| value.expect("all final control checks passed"));

    Ok(ValidatedReference {
        discontinuous_signatures,
        finest: levels[2].clone(),
        event_measurements,
        initial_control_measurements,
        final_control_measurements,
        event_activity,
        initial_control_activity,
        final_control_activity,
        activity_charge_floor_c: profile.signal_floors().charge_floor_c(),
        event_identities,
        initial_control_identities,
        final_control_identities,
        event_convergence,
        initial_control_convergence,
        final_control_convergence,
    })
}

/// Compare a model prediction against the finest checked native reference.
/// Coarser traces are intentionally unavailable here: they establish the
/// reference's numerical validity but can never substitute for level 2.
pub(crate) fn compare(
    prediction: &Prediction,
    reference: &ValidatedReference,
    contract: &AcceptanceContract,
) -> Result<CaseResult> {
    // Task 10's legacy acceptance record has no jump/residual fields. Fail
    // closed until its separately reviewed acceptance amendment binds them.
    if !reference.discontinuous_signatures.is_empty() {
        return Err(Error::case(
            "discontinuous current requires an explicit revised acceptance contract",
        ));
    }
    validate_comparison_identities(prediction, reference, contract)?;
    validate_contract_refinement_bounds(reference, contract)?;

    let timing = match classify_reference_levels(reference, contract) {
        Ok(timing) => timing,
        Err(_) => return invalid_reference_comparison(reference),
    };
    if timing == TimingClassification::Unresolved {
        return invalid_reference_comparison(reference);
    }

    let reference_measurements = reference.finest_measurements();
    let mut prediction_measurements = match measure_curve(
        prediction.supply_current_a(),
        prediction.endpoints(),
        reference_measurements.window(),
    ) {
        Ok(measurements) => measurements,
        Err(_) => return unavailable_comparison(reference),
    };
    if apply_prediction_timing_policy(&mut prediction_measurements, contract).is_err() {
        return unavailable_comparison_with_timing(reference, timing);
    }

    let difference = match curve_difference(
        prediction.supply_current_a(),
        reference.finest_trace().supply_current_a(),
        reference_measurements.window(),
    ) {
        Ok(difference) => difference,
        Err(_) => return unavailable_comparison_with_timing(reference, timing),
    };
    let metric_values = match comparison_metric_values(
        reference_measurements,
        &prediction_measurements,
        difference,
        timing,
        contract,
    ) {
        Ok(values) => values,
        Err(_) => return unavailable_comparison_with_timing(reference, timing),
    };
    let checks = comparison_checks(&metric_values, contract)?;
    let timing_is_missing_for_active_reference = timing == TimingClassification::Active
        && matches!(
            prediction_measurements.activity_timing(),
            ActivityTiming::Unavailable
        );
    let all_applicable_checks_pass = comparison_checks_pass(&metric_values, contract, timing)?;
    let outcome = if timing_is_missing_for_active_reference || !all_applicable_checks_pass {
        CaseOutcome::Fail
    } else {
        CaseOutcome::Pass
    };
    let failure_code = match outcome {
        CaseOutcome::Pass => FailureCode::None,
        CaseOutcome::Fail => FailureCode::ModelLimitExceeded,
        CaseOutcome::Invalid => unreachable!("unavailable comparisons return above"),
    };
    CaseResult::try_new(
        reference.case_id().clone(),
        true,
        outcome,
        failure_code,
        CaseMetrics::try_new(metric_values)?,
        checks,
        timing,
        Availability::value(evidence_hash(
            reference.event_identities()[2].raw_sha256(),
            "finest reference raw sha256",
        )?),
        // Task 6 Predictions are in-memory metric data.  Task 9's immutable
        // prediction index owns the portable prediction-byte hash.
        Availability::unavailable(),
    )
}

fn validate_comparison_identities(
    prediction: &Prediction,
    reference: &ValidatedReference,
    contract: &AcceptanceContract,
) -> Result<()> {
    let finest = &reference.event_identities()[2];
    if prediction.case_id() != reference.case_id()
        || prediction.input_manifest_sha256() != contract.input_manifest_sha256()
        || prediction.profile_sha256() != contract.profile_sha256()
        || prediction.model_sha256() != contract.model_sha256()
        || prediction.source_sha256() != contract.source_sha256()
    {
        return Err(Error::case(
            "prediction identity does not match the checked acceptance contract",
        ));
    }
    if finest.case_id() != reference.case_id()
        || finest.source_sha256() != contract.source_sha256()
        || finest.source_sha256() != contract.input_manifest_sha256()
        || finest.profile_sha256() != contract.profile_sha256()
        || finest.tool_sha256() != contract.tool_sha256()
    {
        return Err(Error::case(
            "finest reference identity does not match the checked acceptance contract",
        ));
    }
    for identity in reference.event_identities() {
        if identity.source_sha256() != finest.source_sha256()
            || identity.profile_sha256() != finest.profile_sha256()
            || identity.tool_sha256() != finest.tool_sha256()
        {
            return Err(Error::case(
                "validated reference no longer has one source/profile/tool identity",
            ));
        }
    }
    Ok(())
}

fn validate_contract_refinement_bounds(
    reference: &ValidatedReference,
    contract: &AcceptanceContract,
) -> Result<()> {
    let refined = reference.event_convergence();
    let expected = contract.refinement_timing_bounds();
    if refined[0].timing_bound_s().to_bits() != expected.level_zero_to_one_s().to_bits()
        || refined[1].timing_bound_s().to_bits() != expected.level_one_to_two_s().to_bits()
    {
        return Err(Error::case(
            "acceptance contract timing convergence bounds do not match the checked finer levels",
        ));
    }
    Ok(())
}

fn classify_reference_levels(
    reference: &ValidatedReference,
    contract: &AcceptanceContract,
) -> Result<TimingClassification> {
    if reference.activity_charge_floor_c.to_bits() != contract.timing_noise_floor_c().to_bits() {
        return Err(Error::case(
            "acceptance timing noise floor does not match the checked reference profile",
        ));
    }
    let classifications = reference
        .event_activity
        .iter()
        .map(|activity| classify_reference_timing(*activity, contract))
        .collect::<Result<Vec<_>>>()?;
    if classifications
        .iter()
        .skip(1)
        .any(|classification| *classification != classifications[0])
    {
        return Err(Error::case(
            "retained reference levels have inconsistent contract timing classifications",
        ));
    }
    Ok(classifications[2])
}

fn classify_reference_timing(
    activity: ActivityEvidence,
    contract: &AcceptanceContract,
) -> Result<TimingClassification> {
    if activity.relation == ActivityRelation::Below
        || (activity.relation == ActivityRelation::Equal
            && contract.noise_threshold_equality()
                == NoiseThresholdEquality::AtThresholdIsQuiescent)
    {
        return Ok(TimingClassification::Quiescent);
    }
    let baseline_requirement_c = multiply_finite(
        contract.baseline_factor(),
        activity.baseline_charge_c,
        "reference timing baseline requirement",
    )?;
    if activity.activity_charge_c <= baseline_requirement_c {
        return Ok(TimingClassification::Unresolved);
    }
    match activity.timing {
        ActivityTiming::Available { .. } => Ok(TimingClassification::Active),
        ActivityTiming::Unavailable => Ok(TimingClassification::Unresolved),
    }
}

/// Apply the Task 10-owned threshold policy to a model prediction before the
/// active-reference timing comparison.  This is a classification step only:
/// physical timing errors remain strict once both curves are active.
fn apply_prediction_timing_policy(
    measurements: &mut Measurements,
    contract: &AcceptanceContract,
) -> Result<()> {
    let activity_charge_c = measurements.activity_charge_c();
    validate_finite(activity_charge_c, "prediction activity charge")?;
    let quiescent = activity_charge_c < contract.timing_noise_floor_c()
        || (activity_charge_c == contract.timing_noise_floor_c()
            && contract.noise_threshold_equality()
                == NoiseThresholdEquality::AtThresholdIsQuiescent);
    if quiescent {
        measurements.activity_timing = ActivityTiming::Unavailable;
    }
    Ok(())
}

fn comparison_metric_values(
    reference: &Measurements,
    prediction: &Measurements,
    difference: CurveDifference,
    timing: TimingClassification,
    contract: &AcceptanceContract,
) -> Result<CaseMetricValues> {
    let charge_normalizer_c = reference.activity_charge_c().max(contract.charge_floor_c());
    validate_positive_duration(charge_normalizer_c, "comparison charge normalizer")?;
    let energy_normalizer_j = multiply_finite(
        SUPPLY_VOLTAGE_V,
        charge_normalizer_c,
        "comparison energy normalizer",
    )?;
    let current_normalizer_a = reference
        .maximum_absolute_excess_current_a()
        .max(contract.current_floor_a());
    validate_positive_duration(current_normalizer_a, "comparison current normalizer")?;

    let total_signed_energy_error_j =
        (prediction.total_signed_energy_j() - reference.total_signed_energy_j()).abs();
    let initial_endpoint_error_a =
        (prediction.initial_endpoint_a() - reference.initial_endpoint_a()).abs();
    let final_endpoint_error_a =
        (prediction.final_endpoint_a() - reference.final_endpoint_a()).abs();
    let signed_excess_energy_error_j =
        (prediction.signed_excess_energy_j() - reference.signed_excess_energy_j()).abs();
    let peak_current_error_a = (prediction.peak_current_a() - reference.peak_current_a()).abs();
    let peak_time_error_s = (prediction.peak_time_s() - reference.peak_time_s()).abs();
    for (field, value) in [
        ("total signed energy error", total_signed_energy_error_j),
        ("initial endpoint error", initial_endpoint_error_a),
        ("final endpoint error", final_endpoint_error_a),
        ("signed excess energy error", signed_excess_energy_error_j),
        (
            "integrated absolute current error",
            difference.integrated_absolute_current_c,
        ),
        (
            "maximum absolute current error",
            difference.maximum_absolute_current_a,
        ),
        ("peak current error", peak_current_error_a),
        ("peak time error", peak_time_error_s),
    ] {
        validate_finite(value, field)?;
    }
    let (t10_error_s, t50_error_s, t90_error_s) = match (
        timing,
        reference.activity_timing(),
        prediction.activity_timing(),
    ) {
        (
            TimingClassification::Active,
            ActivityTiming::Available {
                t10_s: r10,
                t50_s: r50,
                t90_s: r90,
            },
            ActivityTiming::Available {
                t10_s: p10,
                t50_s: p50,
                t90_s: p90,
            },
        ) => (
            Availability::value((p10 - r10).abs()),
            Availability::value((p50 - r50).abs()),
            Availability::value((p90 - r90).abs()),
        ),
        (
            TimingClassification::Active,
            ActivityTiming::Available { .. },
            ActivityTiming::Unavailable,
        )
        | (TimingClassification::Quiescent, _, _)
        | (TimingClassification::Unresolved, _, _) => (
            Availability::unavailable(),
            Availability::unavailable(),
            Availability::unavailable(),
        ),
        _ => {
            return Err(Error::numeric(
                "comparison timing availability does not match the reference classification",
            ))
        }
    };
    Ok(CaseMetricValues {
        total_signed_energy_error_j: Availability::value(total_signed_energy_error_j),
        total_signed_energy_error_normalized: Availability::value(
            total_signed_energy_error_j / energy_normalizer_j,
        ),
        initial_endpoint_error_a: Availability::value(initial_endpoint_error_a),
        final_endpoint_error_a: Availability::value(final_endpoint_error_a),
        signed_excess_energy_error_j: Availability::value(signed_excess_energy_error_j),
        signed_excess_energy_error_normalized: Availability::value(
            signed_excess_energy_error_j / energy_normalizer_j,
        ),
        integrated_absolute_current_error_c: Availability::value(
            difference.integrated_absolute_current_c,
        ),
        integrated_absolute_current_error_normalized: Availability::value(
            difference.integrated_absolute_current_c / charge_normalizer_c,
        ),
        maximum_absolute_current_error_a: Availability::value(
            difference.maximum_absolute_current_a,
        ),
        maximum_absolute_current_error_normalized: Availability::value(
            difference.maximum_absolute_current_a / current_normalizer_a,
        ),
        t10_error_s,
        t50_error_s,
        t90_error_s,
        peak_current_error_a: Availability::value(peak_current_error_a),
        peak_time_error_s: Availability::value(peak_time_error_s),
    })
}

fn comparison_checks(
    values: &CaseMetricValues,
    contract: &AcceptanceContract,
) -> Result<CaseMetricChecks> {
    let limits = contract.metric_limits();
    Ok(CaseMetricChecks::try_new(CaseMetricCheckValues {
        total_signed_energy_error_j: inclusive_for(
            &values.total_signed_energy_error_j,
            limits.total_signed_energy_error_j(),
            "total signed energy error",
        )?,
        total_signed_energy_error_normalized: inclusive_for(
            &values.total_signed_energy_error_normalized,
            limits.total_signed_energy_error_normalized(),
            "normalized total signed energy error",
        )?,
        initial_endpoint_error_a: inclusive_for(
            &values.initial_endpoint_error_a,
            limits.initial_endpoint_error_a(),
            "initial endpoint error",
        )?,
        final_endpoint_error_a: inclusive_for(
            &values.final_endpoint_error_a,
            limits.final_endpoint_error_a(),
            "final endpoint error",
        )?,
        signed_excess_energy_error_j: inclusive_for(
            &values.signed_excess_energy_error_j,
            limits.signed_excess_energy_error_j(),
            "signed excess energy error",
        )?,
        signed_excess_energy_error_normalized: inclusive_for(
            &values.signed_excess_energy_error_normalized,
            limits.signed_excess_energy_error_normalized(),
            "normalized signed excess energy error",
        )?,
        integrated_absolute_current_error_c: inclusive_for(
            &values.integrated_absolute_current_error_c,
            limits.integrated_absolute_current_error_c(),
            "integrated absolute current error",
        )?,
        integrated_absolute_current_error_normalized: inclusive_for(
            &values.integrated_absolute_current_error_normalized,
            limits.integrated_absolute_current_error_normalized(),
            "normalized integrated absolute current error",
        )?,
        maximum_absolute_current_error_a: inclusive_for(
            &values.maximum_absolute_current_error_a,
            limits.maximum_absolute_current_error_a(),
            "maximum absolute current error",
        )?,
        maximum_absolute_current_error_normalized: inclusive_for(
            &values.maximum_absolute_current_error_normalized,
            limits.maximum_absolute_current_error_normalized(),
            "normalized maximum absolute current error",
        )?,
        t10_error_s: inclusive_for(&values.t10_error_s, limits.t10_error_s(), "t10 error")?,
        t50_error_s: inclusive_for(&values.t50_error_s, limits.t50_error_s(), "t50 error")?,
        t90_error_s: inclusive_for(&values.t90_error_s, limits.t90_error_s(), "t90 error")?,
    })?)
}

fn inclusive_for(value: &Availability<f64>, limit: f64, field: &str) -> Result<InclusiveCheck> {
    match value {
        Availability::Unavailable => Ok(InclusiveCheck::unavailable()),
        Availability::Value(value) => InclusiveCheck::try_new(*value, limit, field),
    }
}

fn comparison_checks_pass(
    values: &CaseMetricValues,
    contract: &AcceptanceContract,
    timing: TimingClassification,
) -> Result<bool> {
    let limits = contract.metric_limits();
    let non_timing = [
        (
            &values.total_signed_energy_error_j,
            limits.total_signed_energy_error_j(),
        ),
        (
            &values.total_signed_energy_error_normalized,
            limits.total_signed_energy_error_normalized(),
        ),
        (
            &values.initial_endpoint_error_a,
            limits.initial_endpoint_error_a(),
        ),
        (
            &values.final_endpoint_error_a,
            limits.final_endpoint_error_a(),
        ),
        (
            &values.signed_excess_energy_error_j,
            limits.signed_excess_energy_error_j(),
        ),
        (
            &values.signed_excess_energy_error_normalized,
            limits.signed_excess_energy_error_normalized(),
        ),
        (
            &values.integrated_absolute_current_error_c,
            limits.integrated_absolute_current_error_c(),
        ),
        (
            &values.integrated_absolute_current_error_normalized,
            limits.integrated_absolute_current_error_normalized(),
        ),
        (
            &values.maximum_absolute_current_error_a,
            limits.maximum_absolute_current_error_a(),
        ),
        (
            &values.maximum_absolute_current_error_normalized,
            limits.maximum_absolute_current_error_normalized(),
        ),
    ];
    let mut passes = true;
    for (value, limit) in non_timing {
        let Availability::Value(value) = value else {
            return Err(Error::numeric(
                "comparison non-timing metric is unexpectedly unavailable",
            ));
        };
        validate_finite(*value, "comparison metric")?;
        passes &= *value <= limit;
    }
    if timing == TimingClassification::Active {
        for (value, limit) in [
            (&values.t10_error_s, limits.t10_error_s()),
            (&values.t50_error_s, limits.t50_error_s()),
            (&values.t90_error_s, limits.t90_error_s()),
        ] {
            let Availability::Value(value) = value else {
                return Ok(false);
            };
            validate_finite(*value, "comparison timing metric")?;
            passes &= *value <= limit;
        }
    }
    Ok(passes)
}

fn unavailable_comparison(reference: &ValidatedReference) -> Result<CaseResult> {
    unavailable_comparison_with_timing(reference, TimingClassification::Unresolved)
}

fn unavailable_comparison_with_timing(
    reference: &ValidatedReference,
    timing: TimingClassification,
) -> Result<CaseResult> {
    CaseResult::try_new(
        reference.case_id().clone(),
        true,
        CaseOutcome::Invalid,
        FailureCode::MetricsUnavailable,
        CaseMetrics::unavailable(),
        CaseMetricChecks::unavailable(),
        timing,
        Availability::value(evidence_hash(
            reference.event_identities()[2].raw_sha256(),
            "finest reference raw sha256",
        )?),
        Availability::unavailable(),
    )
}

/// A retained reference which cannot meet the contract's own classification
/// prerequisites is not a valid reference with missing prediction metrics.
/// Preserve the actual finest raw identity for diagnosis, but keep all metric
/// and timing claims explicitly unavailable.
fn invalid_reference_comparison(reference: &ValidatedReference) -> Result<CaseResult> {
    CaseResult::try_new(
        reference.case_id().clone(),
        false,
        CaseOutcome::Invalid,
        FailureCode::ReferenceInvalid,
        CaseMetrics::unavailable(),
        CaseMetricChecks::unavailable(),
        TimingClassification::Unavailable,
        Availability::value(evidence_hash(
            reference.event_identities()[2].raw_sha256(),
            "finest reference raw sha256",
        )?),
        Availability::unavailable(),
    )
}

fn evidence_hash(hash: &Sha256, field: &str) -> Result<EvidenceHash> {
    EvidenceHash::try_new(hash.as_str().to_owned(), field)
}

/// Aggregate only the exact ordered expected case list.  Any malformed
/// completeness shape is INVALID; otherwise INVALID outranks FAIL outranks
/// PASS.
pub(crate) fn aggregate(rows: &[CaseResult], expected: &[CaseId]) -> super::Outcome {
    let expected_has_duplicate_id = {
        let mut seen = std::collections::BTreeSet::new();
        expected.iter().any(|case_id| !seen.insert(case_id))
    };
    if expected.is_empty()
        || rows.len() != expected.len()
        || expected_has_duplicate_id
        || rows
            .iter()
            .zip(expected)
            .any(|(row, expected_id)| row.case_id() != expected_id)
    {
        return super::Outcome::Invalid;
    }
    if rows.iter().any(|row| row.outcome() == CaseOutcome::Invalid) {
        super::Outcome::Invalid
    } else if rows.iter().any(|row| row.outcome() == CaseOutcome::Fail) {
        super::Outcome::Fail
    } else {
        super::Outcome::Pass
    }
}

fn activity_evidence(measurements: &Measurements, charge_floor_c: f64) -> Result<ActivityEvidence> {
    let activity_charge_c = measurements.activity_charge_c();
    validate_finite(activity_charge_c, "reference activity charge")?;
    let relation = if activity_charge_c < charge_floor_c {
        ActivityRelation::Below
    } else if activity_charge_c == charge_floor_c {
        ActivityRelation::Equal
    } else {
        ActivityRelation::Above
    };
    let duration_s = measurements.window().end_s() - measurements.window().start_s();
    validate_positive_duration(duration_s, "reference activity window duration")?;
    let endpoint_difference_a =
        (measurements.final_endpoint_a() - measurements.initial_endpoint_a()).abs();
    validate_finite(
        endpoint_difference_a,
        "reference baseline endpoint difference",
    )?;
    let baseline_charge_c = multiply_finite(
        endpoint_difference_a,
        duration_s,
        "reference activity baseline charge",
    )?;
    Ok(ActivityEvidence {
        relation,
        activity_charge_c,
        baseline_charge_c,
        timing: measurements.activity_timing(),
    })
}

fn require_consistent_activity_relation(
    activity: &[ActivityEvidence; 3],
    role: &str,
    limit_name: &str,
) -> Result<()> {
    if activity
        .iter()
        .skip(1)
        .any(|candidate| candidate.relation != activity[0].relation)
    {
        return Err(Error::case(format!(
            "{role} refinement changes its {limit_name} activity relation"
        )));
    }
    Ok(())
}

/// Static controls are proven quiescent only strictly below their frozen
/// limit, the charge floor unless the policy sets one for its window.  Equality
/// remains a Task 10 policy boundary for events, but cannot yet establish a
/// static endpoint control as quiet.
fn require_quiescent_static_controls(
    activity: &[ActivityEvidence; 3],
    endpoint: &str,
    limit_name: &str,
) -> Result<()> {
    if activity
        .iter()
        .any(|candidate| candidate.relation != ActivityRelation::Below)
    {
        return Err(Error::case(format!(
            "{endpoint} static controls are not strictly below the {limit_name} quiescence threshold"
        )));
    }
    Ok(())
}

fn check_event_pair(
    coarse: &Trace,
    coarse_measurements: &Measurements,
    fine: &Trace,
    fine_measurements: &Measurements,
    coarse_activity: ActivityEvidence,
    fine_activity: ActivityEvidence,
    profile: &ReferenceProfile,
    finer_level: usize,
) -> Result<EventConvergence> {
    let difference = curve_difference(
        coarse.supply_current_a(),
        fine.supply_current_a(),
        coarse_measurements.window(),
    )?;
    let discontinuous = check_event_current_representation(
        coarse.supply_current_a(),
        fine.supply_current_a(),
        coarse_measurements.window(),
        difference.maximum_absolute_current_a,
        profile,
        [
            &input_corner_times(coarse, profile)?,
            &input_corner_times(fine, profile)?,
        ],
    )?;
    let current_comparison_basis =
        profile
            .raw_current_comparison_first()
            .then_some(match discontinuous.as_ref() {
                Some(report) if report.mixed.is_some() => {
                    CurrentComparisonBasis::MixedRawAndOneSided
                }
                Some(_) => CurrentComparisonBasis::OneSided,
                None => CurrentComparisonBasis::RawFullWindow,
            });
    let total_signed_energy_difference_j = (coarse_measurements.total_signed_energy_j()
        - fine_measurements.total_signed_energy_j())
    .abs();
    let initial_endpoint_difference_a =
        (coarse_measurements.initial_endpoint_a() - fine_measurements.initial_endpoint_a()).abs();
    let final_endpoint_difference_a =
        (coarse_measurements.final_endpoint_a() - fine_measurements.final_endpoint_a()).abs();
    for (field, value, limit) in [
        (
            "event refinement maximum current difference",
            discontinuous
                .as_ref()
                .map_or(difference.maximum_absolute_current_a, |report| {
                    report.maximum_smooth_difference_a
                }),
            profile
                .event_numerical_budgets()
                .maximum_current_difference_a(),
        ),
        (
            "event refinement integrated current difference",
            difference.integrated_absolute_current_c,
            profile
                .event_numerical_budgets()
                .integrated_current_difference_c(),
        ),
        (
            "event refinement total energy difference",
            total_signed_energy_difference_j,
            profile
                .event_numerical_budgets()
                .total_energy_difference_j(),
        ),
        (
            "event refinement initial endpoint difference",
            initial_endpoint_difference_a,
            profile
                .event_numerical_budgets()
                .maximum_current_difference_a(),
        ),
        (
            "event refinement final endpoint difference",
            final_endpoint_difference_a,
            profile
                .event_numerical_budgets()
                .maximum_current_difference_a(),
        ),
    ] {
        require_inclusive(value, limit, field)?;
    }

    let maximum_timestep_s = if profile.held_out_reference_checks() {
        super::acceptance_reference::ADJACENT_TIMING_BOUND_S
    } else {
        profile.level(finer_level)?.maximum_timestep_s()
    };
    if coarse_activity.relation != fine_activity.relation {
        return Err(Error::case(
            "event refinement changes its charge-floor activity relation",
        ));
    }
    let timing_difference_s = match (
        coarse_activity.relation,
        coarse_activity.timing,
        fine_activity.timing,
    ) {
        (ActivityRelation::Below, _, _) => None,
        (
            ActivityRelation::Equal | ActivityRelation::Above,
            ActivityTiming::Available {
                t10_s: coarse_t10_s,
                t50_s: coarse_t50_s,
                t90_s: coarse_t90_s,
            },
            ActivityTiming::Available {
                t10_s: fine_t10_s,
                t50_s: fine_t50_s,
                t90_s: fine_t90_s,
            },
        ) => {
            let values = [
                (coarse_t10_s - fine_t10_s).abs(),
                (coarse_t50_s - fine_t50_s).abs(),
                (coarse_t90_s - fine_t90_s).abs(),
            ];
            for value in values {
                require_inclusive(
                    value,
                    maximum_timestep_s,
                    "event refinement timing difference",
                )?;
            }
            Some(values)
        }
        (ActivityRelation::Equal | ActivityRelation::Above, _, _) => {
            return Err(Error::case(
                "equal-or-above event refinement requires physical timing at both levels",
            ))
        }
    };

    Ok(EventConvergence {
        current_comparison_basis,
        discontinuous,
        maximum_current_difference_a: difference.maximum_absolute_current_a,
        integrated_absolute_current_difference_c: difference.integrated_absolute_current_c,
        total_signed_energy_difference_j,
        initial_endpoint_difference_a,
        final_endpoint_difference_a,
        timing_bound_s: maximum_timestep_s,
        timing_difference_s,
    })
}

/// Revision 3 retains the original raw maximum when it passes. This choice
/// only changes the current-comparison route: all integrated, endpoint, timing,
/// control and independent signature-reconstruction checks remain mandatory.
fn check_event_current_representation(
    coarse: &Curve,
    fine: &Curve,
    window: Window,
    raw_maximum_a: f64,
    profile: &ReferenceProfile,
    corners: [&[f64]; 2],
) -> Result<Option<super::discontinuity::Comparison>> {
    if !profile.discontinuous_current()
        || (profile.raw_current_comparison_first()
            && raw_maximum_a
                <= profile
                    .event_numerical_budgets()
                    .maximum_current_difference_a())
    {
        return Ok(None);
    }
    if profile.corner_step_ends() {
        if !profile.isolated_crossing_timing() {
            return Err(Error::case(
                "corner step-end comparison extends isolated-crossing timing only",
            ));
        }
        return super::discontinuity::compare_with_corner_step_ends(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.isolated_crossing_timing() {
        return super::discontinuity::compare_with_isolated_crossings(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.finite_corner_retention() {
        return super::discontinuity::compare_with_finite_corners(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.subfeature_timing() {
        return super::discontinuity::compare_with_subfeatures(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.feature_crossing_timing() {
        return super::discontinuity::compare_with_feature_crossings(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.wide_feature_alignment() {
        return super::discontinuity::compare_with_wide_feature_alignment(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.unmatched_jump_alignment() {
        return super::discontinuity::compare_with_unmatched_alignment(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.supplemental_raw_timing() {
        return super::discontinuity::compare_with_supplemental_timing(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.cluster_edge_estimation() {
        return super::discontinuity::compare_with_cluster_edges(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.raw_excursion_timing() {
        return super::discontinuity::compare_with_raw_excursion_timing(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.aggregate_current_steps() {
        return super::discontinuity::compare_with_aggregate_steps(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    if profile.mixed_current_comparison() {
        return super::discontinuity::compare_preserving_unmatched(
            coarse,
            fine,
            window,
            raw_maximum_a,
            corners,
        )
        .map(Some);
    }
    let a = reconstruct_current(coarse, window, profile, corners[0])?.0;
    let b = reconstruct_current(fine, window, profile, corners[1])?.0;
    super::discontinuity::compare(&a, &b, window, raw_maximum_a).map(Some)
}

fn check_control_pair(
    coarse: &Trace,
    coarse_measurements: &Measurements,
    coarse_activity: ActivityEvidence,
    fine: &Trace,
    fine_measurements: &Measurements,
    fine_activity: ActivityEvidence,
    profile: &ReferenceProfile,
) -> Result<ControlConvergence> {
    if coarse_activity.relation != fine_activity.relation {
        return Err(Error::case(format!(
            "control refinement changes its {} activity relation",
            profile.static_control_limit_name()
        )));
    }
    let difference = curve_difference(
        coarse.supply_current_a(),
        fine.supply_current_a(),
        coarse_measurements.window(),
    )?;
    let total_signed_energy_difference_j = (coarse_measurements.total_signed_energy_j()
        - fine_measurements.total_signed_energy_j())
    .abs();
    let initial_endpoint_difference_a =
        (coarse_measurements.initial_endpoint_a() - fine_measurements.initial_endpoint_a()).abs();
    let final_endpoint_difference_a =
        (coarse_measurements.final_endpoint_a() - fine_measurements.final_endpoint_a()).abs();
    let budgets = profile.control_numerical_budgets();
    for (field, value, limit) in [
        (
            "control refinement maximum current difference",
            difference.maximum_absolute_current_a,
            budgets.maximum_current_difference_a(),
        ),
        (
            "control refinement integrated current difference",
            difference.integrated_absolute_current_c,
            budgets.integrated_current_difference_c(),
        ),
        (
            "control refinement total energy difference",
            total_signed_energy_difference_j,
            budgets.total_energy_difference_j(),
        ),
        (
            "control refinement initial endpoint difference",
            initial_endpoint_difference_a,
            budgets.initial_endpoint_difference_a(),
        ),
        (
            "control refinement final endpoint difference",
            final_endpoint_difference_a,
            budgets.final_endpoint_difference_a(),
        ),
    ] {
        require_inclusive(value, limit, field)?;
    }
    Ok(ControlConvergence {
        maximum_current_difference_a: difference.maximum_absolute_current_a,
        integrated_absolute_current_difference_c: difference.integrated_absolute_current_c,
        total_signed_energy_difference_j,
        initial_endpoint_difference_a,
        final_endpoint_difference_a,
    })
}

/// Rebuild the profile-owned signature curve from the finest checked native
/// trace and recheck the resampling budget before another module stores it.
/// The returned curve is deliberately detached from the native trace: Task 7
/// retains only this checked table data while the complete native evidence
/// remains in `ValidatedReference`.
pub(crate) fn resample_finest_current(
    reference: &ValidatedReference,
    profile: &ReferenceProfile,
) -> Result<Curve> {
    let expected = if profile.interior_probe() {
        CaseKind::Pilot
    } else {
        CaseKind::Calibration
    };
    if reference.case_id().kind() != expected {
        return Err(Error::case(
            "model resampling accepts calibration references only",
        ));
    }
    checked_resampled_current(reference.finest_trace(), profile)
}

/// Read-only pilot design analysis: a validated pilot reference resampled
/// exactly like a calibration model row. Pilot rows never enter a model.
#[cfg(test)]
pub(crate) fn resample_finest_pilot_current(
    reference: &ValidatedReference,
    profile: &ReferenceProfile,
) -> Result<Curve> {
    if reference.case_id().kind() != CaseKind::Pilot || !profile.pilot_reference() {
        return Err(Error::case(
            "pilot resampling accepts pilot references on the pilot profile only",
        ));
    }
    checked_resampled_current(reference.finest_trace(), profile)
}

fn validate_resampling(trace: &Trace, profile: &ReferenceProfile) -> Result<()> {
    checked_resampled_current(trace, profile).map(|_| ())
}

fn checked_resampled_current(trace: &Trace, profile: &ReferenceProfile) -> Result<Curve> {
    if profile.discontinuous_current() {
        return discontinuous_signature(trace, profile).map(|(curve, _)| curve);
    }
    let grid = profile.event_grid(trace.case_id().event())?;
    let resampled = Curve::new(
        grid.time_grid_s()
            .iter()
            .map(|time_s| {
                super::Point::try_new(*time_s, trace.supply_current_a().value_at(*time_s)?)
            })
            .collect::<Result<Vec<_>>>()?,
    )?;
    let difference =
        curve_difference(trace.supply_current_a(), &resampled, grid.analysis_window())?;
    require_inclusive(
        difference.maximum_absolute_current_a,
        profile
            .event_numerical_budgets()
            .resampling_current_difference_a(),
        "event resampling maximum current difference",
    )?;
    Ok(resampled)
}

fn input_corner_times(trace: &Trace, profile: &ReferenceProfile) -> Result<Vec<f64>> {
    if !profile.input_corner_anchoring() {
        return Ok(Vec::new());
    }
    aligned_input_corners(
        trace.provenance().context().emitted_inputs(),
        trace.provenance().alignment_origin_s(),
        profile
            .event_grid(trace.case_id().event())?
            .analysis_window(),
    )
}

fn aligned_input_corners(
    emitted: &super::types::EmittedInputWaveforms,
    origin: Option<f64>,
    window: Window,
) -> Result<Vec<f64>> {
    let origin = origin.filter(|origin| origin.is_finite()).ok_or_else(|| {
        Error::case("input corner anchoring requires the measured alignment origin")
    })?;
    let mut corners = Vec::new();
    for input in emitted.inputs() {
        for points in input.curve_v().points().windows(3) {
            // Only stationary/ramp transitions: collinear breakpoint guards
            // and interior ramp samples must not manufacture source corners.
            let left_flat = points[0].value() == points[1].value();
            let right_flat = points[1].value() == points[2].value();
            if left_flat != right_flat {
                let time = points[1].t_s() - origin;
                if !time.is_finite() {
                    return Err(Error::case("nonfinite aligned input corner"));
                }
                if time > window.start_s() && time < window.end_s() {
                    corners.push(time);
                }
            }
        }
    }
    corners.sort_by(f64::total_cmp);
    corners.dedup();
    Ok(corners)
}

fn reconstruct_current(
    raw: &Curve,
    window: Window,
    profile: &ReferenceProfile,
    corners: &[f64],
) -> Result<(Curve, super::discontinuity::Reconstruction)> {
    if profile.finite_corner_retention() {
        super::discontinuity::reconstruct_with_finite_corners(raw, window, corners)
    } else if profile.feature_crossing_timing() {
        super::discontinuity::reconstruct_with_feature_crossings(raw, window, corners)
    } else if profile.wide_feature_alignment() {
        super::discontinuity::reconstruct_with_wide_feature_landmarks(raw, window, corners)
    } else if profile.supplemental_raw_timing() {
        super::discontinuity::reconstruct_with_supplemental_timing(raw, window, corners)
    } else if profile.cluster_edge_estimation() {
        super::discontinuity::reconstruct_with_cluster_edges(raw, window, corners)
    } else if profile.aggregate_current_steps() {
        super::discontinuity::reconstruct_with_aggregate_steps(raw, window, corners)
    } else if profile.retain_raw_excursions() {
        super::discontinuity::reconstruct_with_raw_excursions(raw, window, corners)
    } else if profile.input_corner_anchoring() {
        super::discontinuity::reconstruct_at_input_corners(raw, window, corners)
    } else if profile.discontinuous_local_slopes() {
        super::discontinuity::reconstruct_with_local_slopes(raw, window)
    } else {
        super::discontinuity::reconstruct(raw, window)
    }
}

fn discontinuous_signature(
    trace: &Trace,
    profile: &ReferenceProfile,
) -> Result<(Curve, SignatureDiagnostics)> {
    discontinuous_signature_with(trace, profile, profile.records_row_residuals())
}

/// `acceptance_residuals` is the profile's own setting except in the opt-in
/// calibration precision diagnostic, which forces it on.
fn discontinuous_signature_with(
    trace: &Trace,
    profile: &ReferenceProfile,
    acceptance_residuals: bool,
) -> Result<(Curve, SignatureDiagnostics)> {
    let grid = profile.event_grid(trace.case_id().event())?;
    let raw = trace.supply_current_a();
    let (represented, reconstruction) = reconstruct_current(
        raw,
        grid.analysis_window(),
        profile,
        &input_corner_times(trace, profile)?,
    )?;
    let sampled = super::discontinuity::resample(
        &represented,
        grid.time_grid_s(),
        super::model::MODEL_GRID_POINT_CAP,
    )?;
    let maximum_resampling_difference_a =
        curve_difference(&represented, &sampled, grid.analysis_window())?
            .maximum_absolute_current_a;
    let original = Curve::new(
        grid.time_grid_s()
            .iter()
            .map(|t| super::Point::try_new(*t, raw.value_at(*t)?))
            .collect::<Result<_>>()?,
    )?;
    let original_maximum_resampling_difference_a =
        curve_difference(raw, &original, grid.analysis_window())?.maximum_absolute_current_a;
    let acceptance_timing_residual_s = if acceptance_residuals {
        proposed_acceptance::representation_timing_residual(
            raw,
            &represented,
            &sampled,
            trace.endpoints(),
            grid.analysis_window(),
        )?
    } else {
        None
    };
    let acceptance_shape_residual_c = if acceptance_residuals {
        Some(
            curve_difference(raw, &represented, grid.analysis_window())?
                .integrated_absolute_current_c
                .max(
                    curve_difference(raw, &sampled, grid.analysis_window())?
                        .integrated_absolute_current_c,
                ),
        )
    } else {
        None
    };
    Ok((
        sampled,
        SignatureDiagnostics {
            acceptance_timing_residual_s,
            acceptance_shape_residual_c,
            reconstruction,
            maximum_resampling_difference_a,
            original_maximum_resampling_difference_a,
            original_resampling_within_budget: original_maximum_resampling_difference_a
                <= profile
                    .event_numerical_budgets()
                    .resampling_current_difference_a(),
        },
    ))
}

/// Opt-in retained-trace inspection. Each level is inspected even when an
/// earlier level cannot form a signature; no validation decision is changed.
#[cfg(test)]
pub(crate) fn saved_trace_diagnostics(
    levels: &[Trace],
    profile: &ReferenceProfile,
) -> Result<serde_json::Value> {
    let mut signatures = Vec::new();
    for (level, trace) in levels.iter().enumerate() {
        super::discontinuity::replay_diagnostics::take();
        let result = discontinuous_signature(trace, profile);
        let (signature, error) = match result {
            Ok((_, report)) => (Some(report), None),
            Err(error) => (None, Some(error.to_string())),
        };
        signatures.push(serde_json::json!({
            "level": level, "signature": signature, "error": error,
            "corners_s": input_corner_times(trace, profile)?,
            "details": super::discontinuity::replay_diagnostics::take(),
        }));
    }
    let window = profile
        .event_grid(levels[0].case_id().event())?
        .analysis_window();
    let mut raw_pairs = Vec::new();
    for (level, pair) in levels.windows(2).enumerate() {
        let difference = curve_difference(
            pair[0].supply_current_a(),
            pair[1].supply_current_a(),
            window,
        )?;
        raw_pairs.push(serde_json::json!({
            "levels": [level, level + 1],
            "maximum_absolute_current_a": difference.maximum_absolute_current_a,
            "integrated_absolute_current_c": difference.integrated_absolute_current_c,
        }));
    }
    Ok(serde_json::json!({"signatures": signatures, "raw_pairs": raw_pairs}))
}

#[derive(Debug, Clone, Copy)]
struct CurveDifference {
    integrated_absolute_current_c: f64,
    maximum_absolute_current_a: f64,
}

fn curve_difference(left: &Curve, right: &Curve, window: Window) -> Result<CurveDifference> {
    curve_difference_with(left, right, window, abs_linear_area)
}

fn curve_difference_with(
    left: &Curve,
    right: &Curve,
    window: Window,
    area: fn(f64, f64, f64, f64) -> Result<f64>,
) -> Result<CurveDifference> {
    ensure_coverage(left, window, "left current curve")?;
    ensure_coverage(right, window, "right current curve")?;
    let mut knots = curve_knots(left, window);
    knots.extend(curve_knots(right, window));
    sort_and_deduplicate_knots(&mut knots);
    let mut integrated_absolute_current_c = CompensatedSum::default();
    let mut maximum_absolute_current_a = 0.0_f64;
    for pair in knots.windows(2) {
        let start_s = pair[0];
        let end_s = pair[1];
        let start_a = left.value_at(start_s)? - right.value_at(start_s)?;
        let end_a = left.left_limit_at(end_s)? - right.left_limit_at(end_s)?;
        integrated_absolute_current_c.add(
            area(start_s, start_a, end_s, end_a)?,
            "integrated absolute current difference",
        )?;
        maximum_absolute_current_a = maximum_absolute_current_a
            .max(start_a.abs())
            .max(end_a.abs());
        validate_finite(
            maximum_absolute_current_a,
            "maximum absolute current difference",
        )?;
    }
    Ok(CurveDifference {
        integrated_absolute_current_c: integrated_absolute_current_c.value(),
        maximum_absolute_current_a,
    })
}

/// Return the checked peak and integrated absolute difference of two current
/// curves. The calculation uses every relevant breakpoint and analytically
/// splits an interior zero crossing before integrating its absolute area.
pub(crate) fn absolute_current_difference(
    left: &Curve,
    right: &Curve,
    window: Window,
) -> Result<(f64, f64)> {
    let difference = curve_difference(left, right, window)?;
    Ok((
        difference.maximum_absolute_current_a,
        difference.integrated_absolute_current_c,
    ))
}

/// `absolute_current_difference` for a model fill's record of its stored row
/// against the blend it averages. A sign change whose crossing rounds onto a
/// segment end is taken at that end, where the far lobe has no width. Every
/// comparison and check keeps the strict `absolute_current_difference`.
pub(crate) fn fill_representation_difference(
    left: &Curve,
    right: &Curve,
    window: Window,
) -> Result<(f64, f64)> {
    let difference = curve_difference_with(left, right, window, end_rounded_abs_linear_area)?;
    Ok((
        difference.maximum_absolute_current_a,
        difference.integrated_absolute_current_c,
    ))
}

/// `abs_linear_area`, except that a zero crossing whose fraction of the
/// segment rounds to 0 or 1 lies at that end.
fn end_rounded_abs_linear_area(t0_s: f64, y0: f64, t1_s: f64, y1: f64) -> Result<f64> {
    if (y0 < 0.0 && y1 > 0.0) || (y0 > 0.0 && y1 < 0.0) {
        let fraction = -y0 / (y1 - y0);
        if fraction >= 1.0 {
            return abs_linear_area(t0_s, y0, t1_s, 0.0);
        }
        if fraction <= 0.0 {
            return abs_linear_area(t0_s, 0.0, t1_s, y1);
        }
    }
    abs_linear_area(t0_s, y0, t1_s, y1)
}

fn require_inclusive(value: f64, limit: f64, field: &str) -> Result<()> {
    validate_finite(value, &format!("{field} value"))?;
    validate_finite(limit, &format!("{field} limit"))?;
    if value > limit {
        return Err(Error::case(format!("{field} exceeds its inclusive budget")));
    }
    Ok(())
}

fn validate_trace_for_profile(trace: &Trace, profile: &ReferenceProfile) -> Result<Window> {
    let context = trace.provenance().context();
    if context.profile_sha256() != profile.profile_sha256() {
        return Err(Error::trace(
            "metric trace profile hash does not match the reference profile",
        ));
    }
    if context.source_sha256() != profile.input_manifest_sha256() {
        return Err(Error::trace(
            "metric trace source hash does not match the reference profile input identity",
        ));
    }
    if context.case_id() != trace.case_id() {
        return Err(Error::trace(
            "metric trace case id does not match its run context",
        ));
    }
    let grid = profile.event_grid(trace.case_id().event())?;
    if context.nominal_event_origin_s().to_bits() != grid.nominal_event_origin_s().to_bits() {
        return Err(Error::trace(
            "metric trace origin does not match its profile event grid",
        ));
    }
    let expected = profile.level(context.level() as usize)?;
    let observed = context.effective_settings();
    let expected_method = super::process::calibration_method_for_invocation(
        profile,
        context.level() as usize,
        context
            .canonical_invocation()
            .map(|invocation| invocation.cell()),
        Some(context.case_id().kind()),
    )?;
    let expected_relative = super::process::calibration_relative_tolerance_for_invocation(
        profile,
        context.level() as usize,
        context
            .canonical_invocation()
            .map(|invocation| invocation.cell()),
        Some(context.case_id().kind()),
    )?;
    if observed.integration_method() != expected_method
        || observed.maximum_timestep_s().to_bits() != expected.maximum_timestep_s().to_bits()
        || observed.relative_tolerance().to_bits() != expected_relative.to_bits()
        || observed.absolute_tolerance_a().to_bits() != expected.absolute_tolerance_a().to_bits()
    {
        return Err(Error::trace(
            "metric trace effective settings do not match the selected profile level",
        ));
    }
    ensure_coverage(
        trace.supply_current_a(),
        grid.analysis_window(),
        "metric supply current",
    )?;
    Ok(grid.analysis_window())
}

fn measure_curve(curve: &Curve, endpoints: Endpoints, window: Window) -> Result<Measurements> {
    ensure_coverage(curve, window, "metric current curve")?;
    let knots = curve_knots(curve, window);
    let mut total_signed_charge_c = CompensatedSum::default();
    let mut signed_excess_charge_c = CompensatedSum::default();
    let mut activity_charge_c = CompensatedSum::default();
    let mut absolute_segments = Vec::with_capacity(knots.len().saturating_sub(1));
    let mut maximum_absolute_excess_current_a = 0.0_f64;
    let mut peak_current_a = f64::NEG_INFINITY;
    let mut peak_time_s = window.start_s();

    for time_s in &knots {
        for current_a in [curve.left_limit_at(*time_s)?, curve.value_at(*time_s)?] {
            validate_finite(current_a, "metric current")?;
            if current_a > peak_current_a {
                peak_current_a = current_a;
                peak_time_s = *time_s;
            }
        }
    }

    for pair in knots.windows(2) {
        let start_s = pair[0];
        let end_s = pair[1];
        let duration_s = end_s - start_s;
        validate_positive_duration(duration_s, "metric segment duration")?;
        let current_start_a = curve.value_at(start_s)?;
        let current_end_a = curve.left_limit_at(end_s)?;
        let signed_area_c = 0.5 * (current_start_a + current_end_a) * duration_s;
        total_signed_charge_c.add(signed_area_c, "total signed current integral")?;

        let baseline_a = baseline_for_interval(start_s, endpoints);
        let excess_start_a = current_start_a - baseline_a;
        let excess_end_a = current_end_a - baseline_a;
        validate_finite(excess_start_a, "metric excess start current")?;
        validate_finite(excess_end_a, "metric excess end current")?;
        let excess_area_c = 0.5 * (excess_start_a + excess_end_a) * duration_s;
        signed_excess_charge_c.add(excess_area_c, "signed excess current integral")?;
        maximum_absolute_excess_current_a = maximum_absolute_excess_current_a
            .max(excess_start_a.abs())
            .max(excess_end_a.abs());
        validate_finite(
            maximum_absolute_excess_current_a,
            "maximum absolute excess current",
        )?;
        let (first, second) = split_absolute_segment(start_s, excess_start_a, end_s, excess_end_a)?;
        activity_charge_c.add(first.area_c, "absolute excess current integral")?;
        absolute_segments.push(first);
        if let Some(second) = second {
            activity_charge_c.add(second.area_c, "absolute excess current integral")?;
            absolute_segments.push(second);
        }
    }

    let total_signed_energy_j = multiply_finite(
        SUPPLY_VOLTAGE_V,
        total_signed_charge_c.value(),
        "total signed energy",
    )?;
    let signed_excess_energy_j = multiply_finite(
        SUPPLY_VOLTAGE_V,
        signed_excess_charge_c.value(),
        "signed excess energy",
    )?;
    let activity_charge_c = activity_charge_c.value();
    if activity_charge_c < 0.0 {
        return Err(Error::numeric(
            "absolute excess current integral must not be negative",
        ));
    }
    let activity_timing = if activity_charge_c == 0.0 {
        ActivityTiming::Unavailable
    } else {
        ActivityTiming::Available {
            t10_s: quantile_time(&absolute_segments, activity_charge_c * 0.1)?,
            t50_s: quantile_time(&absolute_segments, activity_charge_c * 0.5)?,
            t90_s: quantile_time(&absolute_segments, activity_charge_c * 0.9)?,
        }
    };

    validate_finite(peak_current_a, "metric peak current")?;
    validate_finite(peak_time_s, "metric peak time")?;
    Ok(Measurements {
        window,
        total_signed_energy_j,
        initial_endpoint_a: endpoints.initial_a(),
        final_endpoint_a: endpoints.final_a(),
        signed_excess_energy_j,
        activity_charge_c,
        maximum_absolute_excess_current_a,
        peak_current_a,
        peak_time_s,
        activity_timing,
    })
}

#[derive(Debug, Clone, Copy)]
struct AbsoluteSegment {
    start_s: f64,
    duration_s: f64,
    start_a: f64,
    end_a: f64,
    area_c: f64,
}

fn absolute_segment_from_duration(
    start_s: f64,
    duration_s: f64,
    start_a: f64,
    end_a: f64,
) -> Result<AbsoluteSegment> {
    validate_finite(start_s, "activity segment start time")?;
    validate_positive_duration(duration_s, "activity segment duration")?;
    Ok(AbsoluteSegment {
        start_s,
        duration_s,
        start_a,
        end_a,
        // Use a local origin so a valid sub-segment remains measurable even
        // when its absolute timestamp rounds to the preceding knot.
        area_c: abs_linear_area(0.0, start_a, duration_s, end_a)?,
    })
}

fn split_absolute_segment(
    start_s: f64,
    start_a: f64,
    end_s: f64,
    end_a: f64,
) -> Result<(AbsoluteSegment, Option<AbsoluteSegment>)> {
    let duration_s = end_s - start_s;
    validate_positive_duration(duration_s, "metric segment duration")?;
    if !((start_a < 0.0 && end_a > 0.0) || (start_a > 0.0 && end_a < 0.0)) {
        return Ok((
            absolute_segment_from_duration(start_s, duration_s, start_a, end_a)?,
            None,
        ));
    }

    let fraction = -start_a / (end_a - start_a);
    validate_finite(fraction, "metric zero-crossing fraction")?;
    if !(0.0 < fraction && fraction < 1.0) {
        return Err(Error::numeric(
            "metric zero crossing is outside the segment",
        ));
    }
    let left_duration_s = duration_s * fraction;
    let right_duration_s = duration_s - left_duration_s;
    validate_finite(left_duration_s, "metric zero-crossing left duration")?;
    validate_finite(right_duration_s, "metric zero-crossing right duration")?;
    if left_duration_s == 0.0 {
        return Ok((
            absolute_segment_from_duration(start_s, duration_s, 0.0, end_a)?,
            None,
        ));
    }
    if right_duration_s == 0.0 {
        return Ok((
            absolute_segment_from_duration(start_s, duration_s, start_a, 0.0)?,
            None,
        ));
    }
    let crossing_s = start_s + left_duration_s;
    validate_finite(crossing_s, "metric zero crossing time")?;
    Ok((
        absolute_segment_from_duration(start_s, left_duration_s, start_a, 0.0)?,
        Some(absolute_segment_from_duration(
            crossing_s,
            right_duration_s,
            0.0,
            end_a,
        )?),
    ))
}

fn quantile_time(segments: &[AbsoluteSegment], target_c: f64) -> Result<f64> {
    validate_finite(target_c, "activity timing target")?;
    if target_c <= 0.0 {
        return segments
            .first()
            .map(|segment| segment.start_s)
            .ok_or_else(|| Error::numeric("activity timing has no segments"));
    }
    let mut accumulated_c = CompensatedSum::default();
    for segment in segments {
        let before_c = accumulated_c.value();
        accumulated_c.add(segment.area_c, "activity timing accumulated charge")?;
        let after_c = accumulated_c.value();
        if target_c <= after_c {
            let within_segment_c = (target_c - before_c).max(0.0);
            return time_at_absolute_area(*segment, within_segment_c);
        }
    }
    Err(Error::numeric(
        "activity timing target exceeds the accumulated activity charge",
    ))
}

fn time_at_absolute_area(segment: AbsoluteSegment, area_c: f64) -> Result<f64> {
    validate_finite(area_c, "activity timing segment area")?;
    if area_c < 0.0 || area_c > segment.area_c && !within_metric_roundoff(area_c, segment.area_c) {
        return Err(Error::numeric(
            "activity timing segment area is outside the segment",
        ));
    }
    let area_c = area_c.min(segment.area_c);
    if area_c == 0.0 || segment.area_c == 0.0 {
        return Ok(segment.start_s);
    }
    let duration_s = segment.duration_s;
    validate_positive_duration(duration_s, "activity timing segment duration")?;
    let start_abs_a = segment.start_a.abs();
    let end_abs_a = segment.end_a.abs();
    let slope_a_per_s = (end_abs_a - start_abs_a) / duration_s;
    validate_finite(slope_a_per_s, "activity timing absolute slope")?;
    let offset_s = if slope_a_per_s == 0.0 {
        if start_abs_a == 0.0 {
            return Ok(segment.start_s);
        }
        area_c / start_abs_a
    } else {
        let discriminant = start_abs_a.mul_add(start_abs_a, 2.0 * slope_a_per_s * area_c);
        validate_finite(discriminant, "activity timing quadratic discriminant")?;
        if discriminant < 0.0 {
            return Err(Error::numeric(
                "activity timing quadratic discriminant must not be negative",
            ));
        }
        let root = discriminant.sqrt();
        validate_finite(root, "activity timing quadratic root")?;
        (root - start_abs_a) / slope_a_per_s
    };
    validate_finite(offset_s, "activity timing segment offset")?;
    if offset_s < 0.0 || offset_s > duration_s {
        return Err(Error::numeric(
            "activity timing solution is outside the segment",
        ));
    }
    let time_s = segment.start_s + offset_s;
    validate_finite(time_s, "activity timing")?;
    Ok(time_s)
}

fn within_metric_roundoff(left: f64, right: f64) -> bool {
    let scale = left.abs().max(right.abs()).max(f64::MIN_POSITIVE);
    (left - right).abs() <= 16.0 * f64::EPSILON * scale
}

fn curve_knots(curve: &Curve, window: Window) -> Vec<f64> {
    let mut knots = Vec::with_capacity(curve.points().len() + 3);
    knots.push(window.start_s());
    knots.push(window.end_s());
    if window.start_s() < 0.0 && window.end_s() > 0.0 {
        knots.push(0.0);
    }
    knots.extend(
        curve
            .points()
            .iter()
            .map(|point| point.t_s())
            .filter(|time_s| *time_s > window.start_s() && *time_s < window.end_s()),
    );
    sort_and_deduplicate_knots(&mut knots);
    knots
}

fn sort_and_deduplicate_knots(knots: &mut Vec<f64>) {
    for knot in knots.iter_mut() {
        if *knot == 0.0 {
            *knot = 0.0;
        }
    }
    knots.sort_by(|left, right| left.total_cmp(right));
    knots.dedup_by(|left, right| left.total_cmp(right) == Ordering::Equal);
}

fn baseline_for_interval(start_s: f64, endpoints: Endpoints) -> f64 {
    if start_s < 0.0 {
        endpoints.initial_a()
    } else {
        endpoints.final_a()
    }
}

fn ensure_coverage(curve: &Curve, window: Window, label: &str) -> Result<()> {
    let first = curve
        .points()
        .first()
        .expect("validated curves always contain at least two points");
    let last = curve
        .points()
        .last()
        .expect("validated curves always contain at least two points");
    if first.t_s() > window.start_s() || last.t_s() < window.end_s() {
        return Err(Error::numeric(format!(
            "{label} does not cover its analysis window"
        )));
    }
    Ok(())
}

fn validate_positive_duration(value: f64, field: &str) -> Result<()> {
    validate_finite(value, field)?;
    if value <= 0.0 {
        return Err(Error::numeric(format!("{field} must be positive")));
    }
    Ok(())
}

fn multiply_finite(left: f64, right: f64, field: &str) -> Result<f64> {
    let value = left * right;
    validate_finite(value, field)?;
    Ok(value)
}

#[derive(Debug, Default)]
struct CompensatedSum {
    sum: f64,
    correction: f64,
}

impl CompensatedSum {
    fn add(&mut self, value: f64, field: &str) -> Result<()> {
        validate_finite(value, field)?;
        let adjusted = value - self.correction;
        validate_finite(adjusted, field)?;
        let next = self.sum + adjusted;
        validate_finite(next, field)?;
        self.correction = (next - self.sum) - adjusted;
        validate_finite(self.correction, field)?;
        self.sum = next;
        Ok(())
    }

    fn value(&self) -> f64 {
        self.sum
    }
}

pub(crate) fn abs_linear_area(t0_s: f64, y0: f64, t1_s: f64, y1: f64) -> Result<f64> {
    validate_finite(t0_s, "absolute-area start time")?;
    validate_finite(t1_s, "absolute-area end time")?;
    validate_finite(y0, "absolute-area start value")?;
    validate_finite(y1, "absolute-area end value")?;
    if t1_s <= t0_s {
        return Err(Error::numeric(
            "absolute-area segment end time must be after its start time",
        ));
    }

    let duration_s = t1_s - t0_s;
    validate_finite(duration_s, "absolute-area segment duration")?;
    let area = if (y0 < 0.0 && y1 > 0.0) || (y0 > 0.0 && y1 < 0.0) {
        let slope = y1 - y0;
        validate_finite(slope, "absolute-area segment slope")?;
        let zero_fraction = -y0 / slope;
        validate_finite(zero_fraction, "absolute-area zero-crossing fraction")?;
        if !(0.0 < zero_fraction && zero_fraction < 1.0) {
            return Err(Error::numeric(
                "absolute-area zero crossing is outside its segment",
            ));
        }
        let left_duration_s = duration_s * zero_fraction;
        let right_duration_s = duration_s - left_duration_s;
        validate_finite(left_duration_s, "absolute-area left duration")?;
        validate_finite(right_duration_s, "absolute-area right duration")?;
        let left_area = 0.5 * y0.abs() * left_duration_s;
        let right_area = 0.5 * y1.abs() * right_duration_s;
        validate_finite(left_area, "absolute-area left lobe")?;
        validate_finite(right_area, "absolute-area right lobe")?;
        left_area + right_area
    } else {
        0.5 * (y0.abs() + y1.abs()) * duration_s
    };
    validate_finite(area, "absolute-area segment")?;
    Ok(area)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{
        abs_linear_area, aggregate, check_refinement, compare, comparison_checks,
        comparison_metric_values, curve_difference, inclusive_for, measure, measure_curve,
        time_at_absolute_area, AbsoluteSegment, ActivityRelation, ActivityTiming,
    };
    use crate::cell_current::evidence::{
        Availability, CaseMetricCheckValues, CaseMetricChecks, CaseMetricValues, CaseMetrics,
        CaseOutcome, CaseResult, EvidenceHash, FailureCode, InclusiveCheck, TimingClassification,
    };
    use crate::cell_current::types::{
        AcceptanceContract, AcceptanceMetricLimits, EmittedInputWaveforms, NoiseThresholdEquality,
        ObservedSettings, Prediction, Process, RefinementTimingBounds, Sha256,
    };
    use crate::cell_current::{
        cases, check_controls, Case, CaseKind, ControlNumericalBudgets, Curve,
        EffectiveSettingsEvidence, Endpoints, EventGrid, EventNumericalBudgets, InputManifest,
        InputVoltage, IntegrationMethod, Outcome, Pin, Point, ReferenceProfile, RefinementLevel,
        RunContext, SettlingLimits, SignalFloors, StaticControlRecipe, StaticControlState, Trace,
        TraceLimits, ValidatedControls, Window,
    };

    const NS: f64 = 1.0e-9;

    #[test]
    fn input_corner_times_use_emitted_voltage_and_require_measured_origin() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::inputs::parse_inputs(
            &std::fs::read(root.join("fixtures/cell-current/input-manifest-r2-calibration.json"))
                .unwrap(),
        )
        .unwrap();
        let case = cases(&inputs, CaseKind::Calibration).unwrap().remove(0);
        let waveform = curve(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (2.0, 0.0),
            (2.5, 0.5),
            (3.0, 1.0),
            (4.0, 1.0),
            (5.0, 1.0),
        ]);
        let emitted = EmittedInputWaveforms::try_new(
            case.id().clone(),
            vec![
                InputVoltage::try_new(Pin::A, waveform.clone()).unwrap(),
                InputVoltage::try_new(Pin::B, waveform).unwrap(),
            ],
        )
        .unwrap();
        let window = Window::try_new(-2.0, 2.0).unwrap();
        assert_eq!(
            super::aligned_input_corners(&emitted, Some(2.5), window).unwrap(),
            vec![-0.5, 0.5]
        );
        assert_eq!(
            super::aligned_input_corners(&emitted, Some(2.5), Window::try_new(-0.5, 2.0).unwrap())
                .unwrap(),
            vec![0.5]
        );
        for origin in [None, Some(f64::NAN), Some(f64::INFINITY)] {
            assert!(super::aligned_input_corners(&emitted, origin, window).is_err());
        }
    }

    #[test]
    fn raw_first_current_comparison_handles_split_samples_and_keeps_failure_bounds() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let bytes = |path: &str| std::fs::read(root.join(path)).unwrap();
        let inputs = crate::cell_current::inputs::parse_inputs(&bytes(
            "fixtures/cell-current/input-manifest-r2-calibration.json",
        ))
        .unwrap();
        let profile = |name: &str| {
            crate::cell_current::inputs::parse_profile(&bytes(&format!("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-{name}-provisional.json")), &inputs).unwrap()
        };
        let old = profile("settling");
        let new = profile("raw-first");
        let window = Window::try_new(-1e-9, 1e-9).unwrap();
        let curve = |points: &[(f64, f64)]| {
            Curve::new(
                points
                    .iter()
                    .map(|&(t, v)| Point::try_new(t, v).unwrap())
                    .collect(),
            )
            .unwrap()
        };
        let coarse = curve(&[(-1e-9, 0.0), (0.0, 0.0), (1e-17, 1.1e-6), (1e-9, 1.1e-6)]);
        let split = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (5e-18, 0.55e-6),
            (1e-17, 1.1e-6),
            (1e-9, 1.1e-6),
        ]);
        let check = |a: &Curve, b: &Curve, profile: &ReferenceProfile| {
            let raw = curve_difference(a, b, window)
                .unwrap()
                .maximum_absolute_current_a;
            super::check_event_current_representation(a, b, window, raw, profile, [&[], &[]])
        };
        // Subdividing the same linear segment must not invalidate a raw pass.
        assert_eq!(
            curve_difference(&coarse, &split, window)
                .unwrap()
                .maximum_absolute_current_a,
            0.0
        );
        assert!(check(&coarse, &split, &old)
            .unwrap_err()
            .to_string()
            .contains("topology differs"));
        assert!(check(&coarse, &split, &new).unwrap().is_none());
        let zero = curve(&[(-1e-9, 0.0), (1e-9, 0.0)]);
        for (amplitude, passes) in [(1e-6, true), (1.000001e-6, false)] {
            let a = curve(&[
                (-1e-9, 0.0),
                (0.0, 0.0),
                (1e-17, amplitude),
                (1e-9, amplitude),
            ]);
            assert_eq!(check(&a, &zero, &new).is_ok(), passes);
        }
        // A larger raw mismatch still needs the complete one-sided route.
        let a = curve(&[(-1e-9, 0.0), (0.0, 0.0), (1e-17, 100e-6), (1e-9, 100e-6)]);
        for (shift, passes) in [(50e-15, true), (101e-15, false)] {
            let b = curve(&[
                (-1e-9, 0.0),
                (shift, 0.0),
                (shift + 1e-17, 100e-6),
                (1e-9, 100e-6),
            ]);
            let result = check(&a, &b, &new);
            assert_eq!(result.is_ok(), passes);
            if passes {
                assert!(result.unwrap().is_some());
            }
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum ControlBudgetField {
        MaximumCurrent,
        IntegratedCurrent,
        TotalEnergy,
        InitialEndpoint,
        FinalEndpoint,
    }

    #[test]
    fn a_static_control_limit_is_strict_and_applies_to_the_charge_it_is_given() {
        // 1 A over 2 s of a constant excess: an activity charge of exactly 2 C.
        let current = Curve::new(vec![
            Point::try_new(-1.0, 1.0).unwrap(),
            Point::try_new(1.0, 1.0).unwrap(),
        ])
        .unwrap();
        let measured = measure_curve(
            &current,
            Endpoints::try_new(0.0, 0.0).unwrap(),
            Window::try_new(-1.0, 1.0).unwrap(),
        )
        .unwrap();
        assert_eq!(measured.activity_charge_c(), 2.0);
        let evidence = |limit: f64| [super::activity_evidence(&measured, limit).unwrap(); 3];
        assert!(super::require_quiescent_static_controls(&evidence(3.0), "final", "x").is_ok());
        assert!(super::require_quiescent_static_controls(&evidence(2.0), "final", "x").is_err());
        assert!(super::require_quiescent_static_controls(&evidence(1.0), "final", "x").is_err());
    }

    #[test]
    fn one_sided_metrics_include_the_left_peak_and_acceptance_cannot_fall_back() {
        let current = Curve::with_jumps(vec![
            Point::try_new(-2.0, 3.0).unwrap(),
            Point::try_new(0.0, 3.0).unwrap(),
            Point::try_new(0.0, 1.0).unwrap(),
            Point::try_new(2.0, 1.0).unwrap(),
        ])
        .unwrap();
        let measured = measure_curve(
            &current,
            Endpoints::try_new(0.0, 0.0).unwrap(),
            Window::try_new(-2.0, 2.0).unwrap(),
        )
        .unwrap();
        assert_eq!(measured.peak_current_a(), 3.0);
        assert_eq!(measured.total_signed_energy_j(), 14.4);
        let (levels, controls, profile) = refinement_fixture();
        let mut reference = check_refinement(&levels, &controls, &profile).unwrap();
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)],
            Endpoints::try_new(1.0, 1.0).unwrap(),
        );
        reference
            .discontinuous_signatures
            .push(super::SignatureDiagnostics {
                reconstruction: crate::cell_current::discontinuity::Reconstruction {
                    raw_excursions: None,
                    jumps: vec![],
                    absolute_residual_charge_c: 0.0,
                    signed_residual_charge_c: 0.0,
                    maximum_residual_current_a: 0.0,
                },
                maximum_resampling_difference_a: 0.0,
                original_maximum_resampling_difference_a: 0.0,
                original_resampling_within_budget: true,
                acceptance_timing_residual_s: None,
                acceptance_shape_residual_c: None,
            });
        assert!(
            compare(&prediction, &reference, &contract_for(&profile, 1e-15))
                .unwrap_err()
                .to_string()
                .contains("revised acceptance contract")
        );
    }

    #[test]
    fn sibling_cannot_replay_parsed_proof_onto_changed_trace_components() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_for_inputs(&inputs);
        let case = cases(&inputs, CaseKind::Calibration)
            .expect("synthetic calibration cases")
            .into_iter()
            .find(|candidate| {
                crate::cell_current::catalogue()
                    .into_iter()
                    .find(|event| event.id() == candidate.id().event())
                    .is_some_and(|event| event.before().len() == 2)
            })
            .expect("a two-input synthetic event");
        let trace = trace_for_case(
            &inputs,
            &profile,
            &case,
            0,
            &[(-2.0 * NS, 1.0), (0.0, 2.0), (2.0 * NS, 1.0)],
            Endpoints::try_new(1.0, 1.0).unwrap(),
            hash('e'),
        );
        let change_curve = |curve: &Curve| {
            let mut points = curve.points().to_vec();
            let index = points.len() / 2;
            let point = points[index];
            points[index] = Point::try_new(point.t_s(), point.value() + 0.125).unwrap();
            Curve::new(points).unwrap()
        };

        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            trace.input_voltages().to_vec(),
            trace.output_voltage_v().clone(),
            trace.supply_current_a().clone(),
            trace.endpoints(),
        )
        .is_ok());

        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            trace.input_voltages().to_vec(),
            trace.output_voltage_v().clone(),
            change_curve(trace.supply_current_a()),
            trace.endpoints(),
        )
        .is_err());

        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            trace.input_voltages().to_vec(),
            change_curve(trace.output_voltage_v()),
            trace.supply_current_a().clone(),
            trace.endpoints(),
        )
        .is_err());

        let mut changed_input_curve = trace.input_voltages().to_vec();
        let first = changed_input_curve.first().expect("two input trace");
        changed_input_curve[0] = InputVoltage::try_new(first.pin(), change_curve(first.curve_v()))
            .expect("synthetic changed input curve");
        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            changed_input_curve,
            trace.output_voltage_v().clone(),
            trace.supply_current_a().clone(),
            trace.endpoints(),
        )
        .is_err());

        let mut changed_input_pin = trace.input_voltages().to_vec();
        assert_eq!(changed_input_pin.len(), 2);
        assert!(changed_input_pin.iter().all(|input| input.pin() != Pin::S));
        changed_input_pin[0] =
            InputVoltage::try_new(Pin::S, changed_input_pin[0].curve_v().clone())
                .expect("synthetic changed input pin");
        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            changed_input_pin,
            trace.output_voltage_v().clone(),
            trace.supply_current_a().clone(),
            trace.endpoints(),
        )
        .is_err());

        let mut reordered_inputs = trace.input_voltages().to_vec();
        reordered_inputs.reverse();
        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            reordered_inputs,
            trace.output_voltage_v().clone(),
            trace.supply_current_a().clone(),
            trace.endpoints(),
        )
        .is_err());

        assert!(super::replay_proven_trace_from_sibling_for_test(
            trace.case_id().clone(),
            trace.provenance().clone(),
            trace.input_voltages().to_vec(),
            trace.output_voltage_v().clone(),
            trace.supply_current_a().clone(),
            Endpoints::try_new(1.125, 1.0).unwrap(),
        )
        .is_err());

        let other_case = matching_case(&inputs, &case, CaseKind::CalibrationInitialControl);
        assert!(super::replay_proven_trace_from_sibling_for_test(
            other_case.id().clone(),
            trace.provenance().clone(),
            trace.input_voltages().to_vec(),
            trace.output_voltage_v().clone(),
            trace.supply_current_a().clone(),
            trace.endpoints(),
        )
        .is_err());
    }

    #[test]
    fn a_fill_record_takes_a_crossing_that_rounds_onto_a_segment_end_at_that_end() {
        // The slope rounds to -y0, so the crossing fraction is exactly 1.
        let (y0, y1) = (-1.0, 1.0e-17);
        assert_eq!(-y0 / (y1 - y0), 1.0);
        assert!(abs_linear_area(0.0, y0, 2.0, y1).is_err());
        assert_eq!(
            super::end_rounded_abs_linear_area(0.0, y0, 2.0, y1).unwrap(),
            1.0
        );
        assert_eq!(
            super::end_rounded_abs_linear_area(0.0, y1, 2.0, y0).unwrap(),
            1.0
        );
        // Elsewhere it is the strict area.
        for (start, end) in [(-1.0, 1.0), (1.0, -3.0), (2.0, 2.0), (0.0, -1.0)] {
            assert_eq!(
                super::end_rounded_abs_linear_area(0.0, start, 2.0, end).unwrap(),
                abs_linear_area(0.0, start, 2.0, end).unwrap()
            );
        }
        assert!(super::end_rounded_abs_linear_area(1.0, y0, 1.0, y1).is_err());
        // Here the fraction underflows to 0, so the crossing is at the start.
        let (start, end) = (5.0e-324, -1.0e10);
        assert_eq!(-start / (end - start), 0.0);
        assert!(abs_linear_area(0.0, start, 2.0, end).is_err());
        assert_eq!(
            super::end_rounded_abs_linear_area(0.0, start, 2.0, end).unwrap(),
            1.0e10
        );
    }

    #[test]
    fn absolute_area_splits_an_interior_zero_crossing() {
        assert_eq!(abs_linear_area(0.0, -1.0, 2.0, 1.0).unwrap(), 1.0);
        assert_eq!(abs_linear_area(0.0, 1.0, 2.0, -1.0).unwrap(), 1.0);
    }

    #[test]
    fn absolute_area_rejects_invalid_times_values_and_overflow() {
        for (start_s, start_a, end_s, end_a) in [
            (0.0, 1.0, 0.0, 1.0),
            (1.0, 1.0, 0.0, 1.0),
            (f64::NAN, 1.0, 1.0, 1.0),
            (0.0, f64::INFINITY, 1.0, 1.0),
            (0.0, f64::MAX, 2.0, f64::MAX),
        ] {
            assert!(
                abs_linear_area(start_s, start_a, end_s, end_a).is_err(),
                "invalid absolute-area primitive inputs must fail"
            );
        }
    }

    #[test]
    fn measures_triangle_charge_energy_and_analytic_quantiles() {
        let (trace, profile) = trace_with_current(
            &[(-2.0 * NS, 0.0), (0.0, 1.0), (2.0 * NS, 0.0)],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let measurements = measure(&trace, &profile).expect("triangle is measurable");

        assert_close(measurements.activity_charge_c(), 2.0 * NS);
        assert_close(measurements.total_signed_energy_j(), 3.6 * NS);
        assert_close(measurements.signed_excess_energy_j(), 3.6 * NS);
        assert_close(measurements.maximum_absolute_excess_current_a(), 1.0);
        assert_close(measurements.peak_current_a(), 1.0);
        assert_close(measurements.peak_time_s(), 0.0);
        let ActivityTiming::Available {
            t10_s,
            t50_s,
            t90_s,
        } = measurements.activity_timing()
        else {
            panic!("triangle activity must have timing");
        };
        let quantile_offset_s = (0.8_f64).sqrt() * NS;
        assert_close(t10_s, -2.0 * NS + quantile_offset_s);
        assert_close(t50_s, 0.0);
        assert_close(t90_s, 2.0 * NS - quantile_offset_s);
    }

    #[test]
    fn measures_negative_lobe_and_an_interior_sign_crossing() {
        let (trace, profile) = trace_with_current(
            &[
                (-2.0 * NS, 0.0),
                (-NS, -1.0),
                (0.0, 1.0),
                (NS, 0.0),
                (2.0 * NS, 0.0),
            ],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let measurements = measure(&trace, &profile).expect("signed lobe is measurable");

        assert_close(measurements.total_signed_energy_j(), 0.0);
        assert_close(measurements.signed_excess_energy_j(), 0.0);
        assert_close(measurements.activity_charge_c(), 1.5 * NS);
        assert_close(measurements.maximum_absolute_excess_current_a(), 1.0);
    }

    #[test]
    fn measures_a_negative_triangle_without_losing_its_sign() {
        let (trace, profile) = trace_with_current(
            &[
                (-2.0 * NS, 0.0),
                (-NS, 0.0),
                (0.0, -2.0),
                (NS, 0.0),
                (2.0 * NS, 0.0),
            ],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let measurements = measure(&trace, &profile).expect("negative triangle is measurable");

        assert_eq!(measurements.total_signed_energy_j(), -3.6 * NS);
        assert_eq!(measurements.signed_excess_energy_j(), -3.6 * NS);
        assert_eq!(measurements.activity_charge_c(), 2.0 * NS);
    }

    #[test]
    fn measurement_handles_a_baseline_crossing_near_a_pwl_endpoint() {
        let current = curve(&[
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 1.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ]);
        let measurements = measure_curve(
            &current,
            Endpoints::try_new(1.0e-7, 1.0e-7).unwrap(),
            Window::try_new(-2.0 * NS, 2.0 * NS).unwrap(),
        )
        .expect("a finite baseline crossing remains an analytic measurement");

        assert!(measurements.activity_charge_c() > 0.0);
        assert!(matches!(
            measurements.activity_timing(),
            ActivityTiming::Available { .. }
        ));
    }

    #[test]
    fn measurement_keeps_a_finite_crossing_that_rounds_to_a_timestamp_endpoint() {
        let start_s: f64 = 1.0e15;
        let end_s = f64::from_bits(start_s.to_bits() + 1);
        let current = curve(&[(start_s, -f64::MIN_POSITIVE), (end_s, 1.0)]);
        let measurements = measure_curve(
            &current,
            Endpoints::try_new(0.0, 0.0).unwrap(),
            Window::try_new(start_s, end_s).unwrap(),
        )
        .expect("a finite crossing remains measurable when its time rounds to an endpoint");

        assert!(measurements.activity_charge_c() > 0.0);
        assert!(matches!(
            measurements.activity_timing(),
            ActivityTiming::Available { .. }
        ));
    }

    #[test]
    fn measure_marks_nonzero_below_floor_reference_timing_unavailable() {
        let (trace, profile) = trace_with_current(
            &[(-2.0 * NS, 1.0e-7), (0.0, 1.0e-7), (2.0 * NS, 1.0e-7)],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let measurements = measure(&trace, &profile).expect("below-floor trace is measurable");

        assert!(measurements.activity_charge_c() < profile.signal_floors().charge_floor_c());
        assert_eq!(measurements.activity_timing(), ActivityTiming::Unavailable);
    }

    #[test]
    fn difference_uses_the_exact_union_of_breakpoints_and_crossings() {
        let reference = curve(&[(0.0, 0.0), (2.0, 2.0), (4.0, 0.0)]);
        let prediction = curve(&[(0.0, 0.0), (1.0, 1.0), (3.0, 0.0), (4.0, 0.0)]);

        let difference =
            curve_difference(&reference, &prediction, Window::try_new(0.0, 4.0).unwrap())
                .expect("overlapping piecewise-linear curves compare");

        assert_close(difference.integrated_absolute_current_c, 2.5);
        assert_close(difference.maximum_absolute_current_a, 1.5);
    }

    #[test]
    fn comparison_metric_values_use_exact_union_floors_and_analytic_timing() {
        let reference_curve = curve(&[(0.0, 0.0), (2.0, 2.0), (4.0, 0.0)]);
        let prediction_curve = curve(&[(0.0, 0.0), (1.0, 1.0), (3.0, 0.0), (4.0, 0.0)]);
        let window = Window::try_new(0.0, 4.0).unwrap();
        let endpoints = Endpoints::try_new(0.0, 0.0).unwrap();
        let reference = measure_curve(&reference_curve, endpoints, window).unwrap();
        let prediction = measure_curve(&prediction_curve, endpoints, window).unwrap();
        let difference = curve_difference(&prediction_curve, &reference_curve, window).unwrap();
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_for_inputs(&inputs);
        let values = comparison_metric_values(
            &reference,
            &prediction,
            difference,
            TimingClassification::Active,
            &contract_for(&profile, 1.0e-15),
        )
        .unwrap();

        assert_eq!(available(&values.total_signed_energy_error_j), 4.5);
        assert_close(
            available(&values.total_signed_energy_error_normalized),
            4.5 / 7.2,
        );
        assert_eq!(available(&values.initial_endpoint_error_a), 0.0);
        assert_eq!(available(&values.final_endpoint_error_a), 0.0);
        assert_eq!(available(&values.signed_excess_energy_error_j), 4.5);
        assert_close(
            available(&values.signed_excess_energy_error_normalized),
            4.5 / 7.2,
        );
        assert_eq!(available(&values.integrated_absolute_current_error_c), 2.5);
        assert_close(
            available(&values.integrated_absolute_current_error_normalized),
            2.5 / 4.0,
        );
        assert_eq!(available(&values.maximum_absolute_current_error_a), 1.5);
        assert_close(
            available(&values.maximum_absolute_current_error_normalized),
            1.5 / 2.0,
        );
        assert_close(
            available(&values.t10_error_s),
            0.894_427_190_999_915_9 - 0.547_722_557_505_166_1,
        );
        assert_close(
            available(&values.t50_error_s),
            2.0 - 1.267_949_192_431_122_8,
        );
        assert_close(
            available(&values.t90_error_s),
            3.105_572_809_000_084_3 - 2.225_403_330_758_516_6,
        );
    }

    #[test]
    fn every_metric_check_is_inclusive_at_its_exact_limit() {
        let equal = inclusive_for(&Availability::value(1.0), 1.0, "synthetic equality").unwrap();
        let above = inclusive_for(
            &Availability::value(f64::from_bits(1.0f64.to_bits() + 1)),
            1.0,
            "synthetic next-up",
        )
        .unwrap();
        let equal_json = serde_json::to_value(equal).unwrap();
        let above_json = serde_json::to_value(above).unwrap();
        assert_eq!(equal_json["passes"], true);
        assert_eq!(above_json["passes"], false);

        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_for_inputs(&inputs);
        let values = CaseMetricValues {
            total_signed_energy_error_j: Availability::value(1.0),
            total_signed_energy_error_normalized: Availability::value(1.0),
            initial_endpoint_error_a: Availability::value(1.0),
            final_endpoint_error_a: Availability::value(1.0),
            signed_excess_energy_error_j: Availability::value(1.0),
            signed_excess_energy_error_normalized: Availability::value(1.0),
            integrated_absolute_current_error_c: Availability::value(1.0),
            integrated_absolute_current_error_normalized: Availability::value(1.0),
            maximum_absolute_current_error_a: Availability::value(1.0),
            maximum_absolute_current_error_normalized: Availability::value(1.0),
            t10_error_s: Availability::value(1.0),
            t50_error_s: Availability::value(1.0),
            t90_error_s: Availability::value(1.0),
            peak_current_error_a: Availability::value(0.0),
            peak_time_error_s: Availability::value(0.0),
        };
        let limits = AcceptanceMetricLimits::try_new(
            1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        )
        .unwrap();
        let contract = AcceptanceContract::try_new(
            profile.input_manifest_sha256().clone(),
            profile.profile_sha256().clone(),
            hash('b'),
            profile.input_manifest_sha256().clone(),
            inputs.ngspice().executable_sha256().clone(),
            limits,
            RefinementTimingBounds::try_new(
                profile.level(1).unwrap().maximum_timestep_s(),
                profile.level(2).unwrap().maximum_timestep_s(),
            )
            .unwrap(),
            1.0e-6,
            1.0e-15,
            1.0e-15,
            10.0,
            NoiseThresholdEquality::AtThresholdIsQuiescent,
        )
        .unwrap();
        let checks = comparison_checks(&values, &contract).unwrap();
        let json = serde_json::to_value(checks).unwrap();
        for field in [
            "total_signed_energy_error_j",
            "total_signed_energy_error_normalized",
            "initial_endpoint_error_a",
            "final_endpoint_error_a",
            "signed_excess_energy_error_j",
            "signed_excess_energy_error_normalized",
            "integrated_absolute_current_error_c",
            "integrated_absolute_current_error_normalized",
            "maximum_absolute_current_error_a",
            "maximum_absolute_current_error_normalized",
            "t10_error_s",
            "t50_error_s",
            "t90_error_s",
        ] {
            assert_eq!(json[field]["passes"], true, "{field} equality is inclusive");
        }
    }

    #[test]
    fn quantile_plateau_uses_its_first_reaching_time() {
        let (trace, profile) = trace_with_current(
            &[
                (-2.0 * NS, 0.0),
                (-NS, 1.0),
                (0.0, 0.0),
                (0.5 * NS, 0.0),
                (1.25 * NS, 4.0 / 3.0),
                (2.0 * NS, 0.0),
            ],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let measurements = measure(&trace, &profile).expect("plateau is measurable");
        let ActivityTiming::Available { t50_s, .. } = measurements.activity_timing() else {
            panic!("two-lobe waveform must have timing");
        };

        assert_close(t50_s, 0.0);
    }

    #[test]
    fn baseline_changes_at_zero_without_a_physical_baseline_ramp() {
        let (trace, profile) = trace_with_current(
            &[
                (-2.0 * NS, 2.0),
                (0.0, 2.0),
                (1.0e-12, 4.0),
                (2.0 * NS, 4.0),
            ],
            Endpoints::try_new(2.0, 4.0).unwrap(),
        );

        let measurements = measure(&trace, &profile).expect("endpoint step is measurable");

        assert_close(measurements.signed_excess_energy_j(), -1.8e-12);
        assert_close(measurements.activity_charge_c(), 1.0e-12);
        assert_close(measurements.total_signed_energy_j(), 21.6 * NS - 1.8e-12);
    }

    #[test]
    fn quantile_roundoff_clamp_uses_local_area_at_a_large_time_offset() {
        let start_s: f64 = 1.0e15;
        let end_s = f64::from_bits(start_s.to_bits() + 1);
        let segment = AbsoluteSegment {
            start_s,
            duration_s: end_s - start_s,
            start_a: 8.0,
            end_a: 8.0,
            area_c: 1.0,
        };

        let rounded_boundary = f64::from_bits(1.0_f64.to_bits() + 1);
        assert_eq!(
            time_at_absolute_area(segment, rounded_boundary).unwrap(),
            end_s,
            "a one-ULP accumulated-area overshoot may only clamp to this local segment edge"
        );
        assert!(
            time_at_absolute_area(segment, 1.0 + 1.0e-9).is_err(),
            "a real target overshoot must not be hidden by the timestamp magnitude"
        );
    }

    #[test]
    fn refinement_requires_ordered_levels_and_the_matching_controls() {
        let (mut levels, mut controls, profile) = refinement_fixture();
        let reference = check_refinement(&levels, &controls, &profile)
            .expect("the complete ordered synthetic reference is valid");
        for level in 0..3 {
            let event = &reference.event_identities()[level];
            let initial = &reference.initial_control_identities()[level];
            let final_control = &reference.final_control_identities()[level];
            assert_eq!(event.level(), level as u8);
            assert_eq!(initial.level(), level as u8);
            assert_eq!(final_control.level(), level as u8);
            assert_eq!(
                event.effective_settings().maximum_timestep_s(),
                profile.level(level).unwrap().maximum_timestep_s()
            );
            assert_eq!(
                initial.case_id().kind(),
                CaseKind::CalibrationInitialControl
            );
            assert_eq!(
                final_control.case_id().kind(),
                CaseKind::CalibrationFinalControl
            );
            assert_ne!(event.deck_sha256(), initial.deck_sha256());
            assert_ne!(event.deck_sha256(), final_control.deck_sha256());
        }

        levels.swap(1, 2);
        assert!(check_refinement(&levels, &controls, &profile).is_err());
        levels.swap(1, 2);

        controls[2] = controls[1].clone();
        assert!(check_refinement(&levels, &controls, &profile).is_err());

        let (levels, mut controls, profile) = refinement_fixture();
        controls[1] = ValidatedControls::new(
            levels[1].clone(),
            controls[1].final_control().clone(),
            controls[1].initial().clone(),
        );
        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "an unchecked record with initial and final controls exchanged cannot substitute"
        );
    }

    #[test]
    fn refinement_rejects_a_swapped_checked_control_role() {
        let (levels, mut controls, profile) = refinement_fixture();
        controls[0] = ValidatedControls::new(
            levels[0].clone(),
            controls[0].final_control().clone(),
            controls[0].initial().clone(),
        );

        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "a checked canonical invocation cannot be reused under the opposite control role"
        );
    }

    #[test]
    fn refinement_rejects_a_forged_extra_input_transition_despite_unique_hashes() {
        let (mut levels, mut controls, profile) = refinement_fixture();
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let current = [(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)];

        for level in 0..3 {
            let forged = unproven_trace_for_case_with_emitted_inputs(
                &inputs,
                &profile,
                &reference_case,
                level as u8,
                &current,
                Endpoints::try_new(1.0, 1.0).unwrap(),
                deck_hash(level * 3),
                expected_output_for_case(&reference_case, &current),
                forged_emitted_inputs_with_extra_transition(
                    &inputs,
                    &profile,
                    &reference_case,
                    level as u8,
                ),
            );
            let initial = controls[level].initial().clone();
            let final_control = controls[level].final_control().clone();
            controls[level] = ValidatedControls::new(forged.clone(), initial, final_control);
            levels[level] = forged;
        }

        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "a caller-made extra input transition with arbitrary raw/deck hashes must not be promoted"
        );
    }

    #[test]
    fn refinement_allows_identical_content_hashes_for_distinct_level_invocations() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_with(
            &inputs,
            vec![
                -2.0 * NS,
                -1.9 * NS,
                -1.8 * NS,
                0.0,
                1.8 * NS,
                1.9 * NS,
                2.0 * NS,
            ],
            [NS; 3],
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        );
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let initial_case = matching_case(
            &inputs,
            &reference_case,
            CaseKind::CalibrationInitialControl,
        );
        let final_case = matching_case(&inputs, &reference_case, CaseKind::CalibrationFinalControl);
        let event_current = [(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)];
        let endpoints = Endpoints::try_new(1.0, 1.0).unwrap();
        let entries: [(Trace, ValidatedControls); 3] = std::array::from_fn(|level| {
            let reference = trace_for_case(
                &inputs,
                &profile,
                &reference_case,
                level as u8,
                &event_current,
                endpoints,
                deck_hash(0),
            );
            let initial = trace_for_case(
                &inputs,
                &profile,
                &initial_case,
                level as u8,
                &event_current,
                endpoints,
                deck_hash(1),
            );
            let final_control = trace_for_case(
                &inputs,
                &profile,
                &final_case,
                level as u8,
                &event_current,
                endpoints,
                deck_hash(2),
            );
            let controls = check_controls(&reference, &initial, &final_control, &profile)
                .expect("same-role synthetic invocations are otherwise valid");
            (reference, controls)
        });
        let levels = std::array::from_fn(|level| entries[level].0.clone());
        let controls = std::array::from_fn(|level| entries[level].1.clone());

        assert!(
            check_refinement(&levels, &controls, &profile).is_ok(),
            "same canonical deck bytes may serve distinct role/level invocation keys"
        );
    }

    #[test]
    fn refinement_rejects_identical_above_floor_static_control_pulses() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_for_inputs(&inputs);
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let initial_case = matching_case(
            &inputs,
            &reference_case,
            CaseKind::CalibrationInitialControl,
        );
        let final_case = matching_case(&inputs, &reference_case, CaseKind::CalibrationFinalControl);
        let event_current = [(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)];
        let active_control_current = [
            (-2.0 * NS, 1.0),
            (-1.8 * NS, 1.0),
            (0.0, 2.0),
            (1.8 * NS, 1.0),
            (2.0 * NS, 1.0),
        ];
        let endpoints = Endpoints::try_new(1.0, 1.0).unwrap();
        let entries: [(Trace, ValidatedControls); 3] = std::array::from_fn(|level| {
            let reference = trace_for_case(
                &inputs,
                &profile,
                &reference_case,
                level as u8,
                &event_current,
                endpoints,
                deck_hash(level * 3),
            );
            let initial = trace_for_case(
                &inputs,
                &profile,
                &initial_case,
                level as u8,
                &active_control_current,
                endpoints,
                deck_hash(level * 3 + 1),
            );
            let final_control = trace_for_case(
                &inputs,
                &profile,
                &final_case,
                level as u8,
                &active_control_current,
                endpoints,
                deck_hash(level * 3 + 2),
            );
            let controls = check_controls(&reference, &initial, &final_control, &profile)
                .expect("identical pulse controls satisfy only the old per-level agreement checks");
            (reference, controls)
        });
        let levels = std::array::from_fn(|level| entries[level].0.clone());
        let controls = std::array::from_fn(|level| entries[level].1.clone());

        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "static controls with equal above-floor activity are not quiescent"
        );
    }

    #[test]
    fn refinement_rejects_equal_floor_static_controls() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_with(
            &inputs,
            vec![
                -2.0 * NS,
                -1.9 * NS,
                -1.8 * NS,
                0.0,
                1.8 * NS,
                1.9 * NS,
                2.0 * NS,
            ],
            [NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.8 * NS).unwrap(),
            EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        );
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let initial_case = matching_case(
            &inputs,
            &reference_case,
            CaseKind::CalibrationInitialControl,
        );
        let final_case = matching_case(&inputs, &reference_case, CaseKind::CalibrationFinalControl);
        let event_current = [(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)];
        let equal_control_current = [
            (-2.0 * NS, 1.0),
            (-1.8 * NS, 1.0),
            (0.0, 2.0),
            (1.8 * NS, 1.0),
            (2.0 * NS, 1.0),
        ];
        let endpoints = Endpoints::try_new(1.0, 1.0).unwrap();
        let entries: [(Trace, ValidatedControls); 3] = std::array::from_fn(|level| {
            let reference = trace_for_case(
                &inputs,
                &profile,
                &reference_case,
                level as u8,
                &event_current,
                endpoints,
                deck_hash(level * 3),
            );
            let initial = trace_for_case(
                &inputs,
                &profile,
                &initial_case,
                level as u8,
                &equal_control_current,
                endpoints,
                deck_hash(level * 3 + 1),
            );
            let final_control = trace_for_case(
                &inputs,
                &profile,
                &final_case,
                level as u8,
                &equal_control_current,
                endpoints,
                deck_hash(level * 3 + 2),
            );
            let controls = check_controls(&reference, &initial, &final_control, &profile)
                .expect("equal pulse controls satisfy only the old per-level agreement checks");
            (reference, controls)
        });
        let levels = std::array::from_fn(|level| entries[level].0.clone());
        let controls = std::array::from_fn(|level| entries[level].1.clone());
        assert_eq!(
            measure(controls[0].initial(), &profile)
                .unwrap()
                .activity_charge_c()
                .to_bits(),
            profile.signal_floors().charge_floor_c().to_bits(),
            "the synthetic control is exactly at the checked charge floor"
        );

        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "equal-floor static controls are not yet proven quiescent"
        );
    }

    #[test]
    fn refinement_keeps_charge_floor_relations_distinct_and_rejects_mixed_levels() {
        let equality_current_a = 1.0e-15 / (1.8 * NS);
        let equality_points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, equality_current_a),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (mut levels, mut controls, profile) = refinement_fixture_with_event_budget(
            &equality_points,
            Endpoints::try_new(0.0, 0.0).unwrap(),
            1.0e-12,
        );

        let equal = check_refinement(&levels, &controls, &profile)
            .expect("an exact charge-floor relation is a valid checked boundary");
        assert_eq!(equal.event_activity_relation(), ActivityRelation::Equal);

        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let below_points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, equality_current_a * 0.5),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let below = trace_for_case(
            &inputs,
            &profile,
            &reference_case,
            1,
            &below_points,
            Endpoints::try_new(0.0, 0.0).unwrap(),
            deck_hash(3),
        );
        levels[1] = below.clone();
        controls[1] = check_controls(
            &below,
            controls[1].initial(),
            controls[1].final_control(),
            &profile,
        )
        .unwrap();

        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "below-floor and exact-floor activity cannot be treated as one refinement class"
        );
    }

    #[test]
    fn refinement_applies_every_named_control_budget_inclusively() {
        for field in [
            ControlBudgetField::MaximumCurrent,
            ControlBudgetField::IntegratedCurrent,
            ControlBudgetField::TotalEnergy,
            ControlBudgetField::InitialEndpoint,
            ControlBudgetField::FinalEndpoint,
        ] {
            let (levels, controls, profile) = control_budget_fixture(field, false);
            let reference = check_refinement(&levels, &controls, &profile)
                .unwrap_or_else(|error| panic!("{field:?} equality must pass: {error}"));
            let convergence = match field {
                ControlBudgetField::FinalEndpoint => reference.final_control_convergence()[0],
                _ => reference.initial_control_convergence()[0],
            };
            let (actual, limit) = match field {
                ControlBudgetField::MaximumCurrent => (
                    convergence.maximum_current_difference_a(),
                    profile
                        .control_numerical_budgets()
                        .maximum_current_difference_a(),
                ),
                ControlBudgetField::IntegratedCurrent => (
                    convergence.integrated_absolute_current_difference_c(),
                    profile
                        .control_numerical_budgets()
                        .integrated_current_difference_c(),
                ),
                ControlBudgetField::TotalEnergy => (
                    convergence.total_signed_energy_difference_j(),
                    profile
                        .control_numerical_budgets()
                        .total_energy_difference_j(),
                ),
                ControlBudgetField::InitialEndpoint => (
                    convergence.initial_endpoint_difference_a(),
                    profile
                        .control_numerical_budgets()
                        .initial_endpoint_difference_a(),
                ),
                ControlBudgetField::FinalEndpoint => (
                    convergence.final_endpoint_difference_a(),
                    profile
                        .control_numerical_budgets()
                        .final_endpoint_difference_a(),
                ),
            };
            assert_close(actual, limit);

            let (levels, controls, profile) = control_budget_fixture(field, true);
            assert!(
                check_refinement(&levels, &controls, &profile).is_err(),
                "{field:?} next-up value must fail its own named budget"
            );
        }
    }

    #[test]
    fn pilot_references_are_refined_exactly_like_calibration_references() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &std::fs::read(
                root.join("fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let base = crate::cell_current::parse_profile(
            &std::fs::read(root.join(
                "fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json",
            ))
            .unwrap(),
            &inputs,
        )
        .unwrap();
        let pilot = crate::cell_current::pilot::parse(
            crate::cell_current::pilot::POLICY_BYTES,
            &inputs,
            &base,
        )
        .unwrap();
        // The same settled synthetic condition at the grid corner, once as a
        // calibration reference and once as the matching pilot reference.
        let run = |profile: &ReferenceProfile, kinds: [CaseKind; 3], end_s: f64| {
            let corner = |kind| {
                cases(&inputs, kind)
                    .unwrap()
                    .into_iter()
                    .find(|case| {
                        case.id().event().get() == 1
                            && case.id().slew_index() == 0
                            && case.id().load_index() == 0
                    })
                    .unwrap()
            };
            let roles = kinds.map(corner);
            let flat = vec![(-8e-9, -1e-9), (end_s, -1e-9)];
            let endpoints = Endpoints::try_new(-1e-9, -1e-9).unwrap();
            let mut levels = Vec::new();
            let mut controls = Vec::new();
            for level in 0..3u8 {
                let [reference, initial, final_control] = roles.each_ref().map(|case| {
                    // R2 settings evidence, as in the trace parser tests.
                    let settings = profile.level(level as usize).unwrap();
                    let direct = crate::cell_current::types::DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
                        25.0,
                        Process::Typical,
                        inputs.native_input_recipe().unwrap().model_selection_id().to_owned(),
                        inputs.ngspice().compatibility_settings().to_vec(),
                        settings.integration_method(),
                        settings.relative_tolerance(),
                        settings.absolute_tolerance_a(),
                        hash('e'),
                        hash('f'),
                    )
                    .unwrap()
                    .with_verified_invocation_context(
                        Some(crate::cell_current::Cell::Inv1),
                        Some(case.id().kind()),
                    );
                    let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
                        &inputs, profile, level, direct,
                    )
                    .unwrap();
                    let rendered = crate::cell_current::deck::render_checked_deck(
                        &inputs,
                        profile,
                        case,
                        level as usize,
                    )
                    .unwrap();
                    let context = RunContext::from_canonical_invocation(
                        rendered.into_invocation(),
                        &inputs,
                        profile,
                        effective,
                    )
                    .unwrap();
                    let emitted = context.emitted_inputs().clone();
                    let output = expected_output_for_case(case, &flat);
                    trace_for_case_with_context(case, context, &flat, endpoints, output, emitted)
                });
                controls.push(check_controls(
                    &reference,
                    &initial,
                    &final_control,
                    profile,
                ));
                levels.push(reference);
            }
            let controls = controls
                .into_iter()
                .collect::<crate::cell_current::Result<Vec<_>>>();
            controls
                .map(|controls| {
                    let levels: [Trace; 3] = levels.try_into().unwrap();
                    let controls: [ValidatedControls; 3] = controls.try_into().unwrap();
                    let (result, failures) =
                        super::check_refinement_collect(&levels, &controls, profile);
                    (
                        result.map(|_| ()).map_err(|error| error.to_string()),
                        failures
                            .into_iter()
                            .map(|(check, _)| check)
                            .collect::<Vec<_>>(),
                    )
                })
                .map_err(|error| error.to_string())
        };
        let calibration = run(
            &base,
            [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ],
            8e-9,
        );
        let pilot_result = run(
            &pilot,
            [
                CaseKind::Pilot,
                CaseKind::PilotInitialControl,
                CaseKind::PilotFinalControl,
            ],
            16e-9,
        );
        assert_eq!(calibration, pilot_result);
        assert_eq!(pilot_result, Ok((Ok(()), Vec::new())));
    }

    #[test]
    fn parallel_refinement_collection_reports_both_independent_event_pairs() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = timing_profile(&inputs);
        let zero = vec![(-2.0, 0.0), (0.0, 0.0), (2.0, 0.0)];
        let (levels, controls) = refinement_records(
            &inputs,
            &profile,
            [
                timing_landmark_curve(-0.3),
                timing_landmark_curve(0.0),
                timing_landmark_curve(0.2),
            ],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        let (result, failures) = super::check_refinement_collect(&levels, &controls, &profile);
        assert!(result.is_err());
        assert_eq!(
            failures
                .iter()
                .map(|(check, _)| check.as_str())
                .collect::<Vec<_>>(),
            ["event levels 0/1", "event levels 1/2"]
        );
        assert_eq!(
            check_refinement(&levels, &controls, &profile).unwrap_err(),
            failures[0].1
        );
    }

    #[test]
    fn refinement_uses_the_matching_finer_timestep_as_an_inclusive_timing_bound() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let dt_zero_to_one = 0.25;
        let dt_one_to_two = 0.125;
        let profile = timing_profile(&inputs);
        let zero = vec![(-2.0, 0.0), (0.0, 0.0), (2.0, 0.0)];
        let pulses = [
            timing_landmark_curve(-dt_zero_to_one),
            timing_landmark_curve(0.0),
            timing_landmark_curve(dt_one_to_two),
        ];
        let (levels, controls) = refinement_records(
            &inputs,
            &profile,
            pulses,
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        let reference = check_refinement(&levels, &controls, &profile)
            .expect("both exact finer-timestep timing differences must pass");
        assert_eq!(
            reference.event_convergence()[0].timing_bound_s(),
            dt_zero_to_one
        );
        assert_eq!(
            reference.event_convergence()[1].timing_bound_s(),
            dt_one_to_two
        );

        let bad_zero_to_one = [
            timing_landmark_curve(-next_up(dt_zero_to_one)),
            timing_landmark_curve(0.0),
            timing_landmark_curve(dt_one_to_two),
        ];
        let (levels, controls) = refinement_records(
            &inputs,
            &profile,
            bad_zero_to_one,
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "a next-up level-zero-to-one timing difference must fail"
        );

        let bad_one_to_two = [
            timing_landmark_curve(-dt_zero_to_one),
            timing_landmark_curve(0.0),
            timing_landmark_curve(next_up(dt_one_to_two)),
        ];
        let (levels, controls) = refinement_records(
            &inputs,
            &profile,
            bad_one_to_two,
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "a next-up level-one-to-two timing difference must fail"
        );
    }

    #[test]
    fn refinement_rejects_incomplete_resampling_and_event_energy_or_shape_disagreement() {
        assert!(
            measure_curve(
                &curve(&[(-0.5, 0.0), (0.5, 1.0)]),
                Endpoints::try_new(0.0, 0.0).unwrap(),
                Window::try_new(-1.0, 1.0).unwrap(),
            )
            .is_err(),
            "a current curve must cover the complete measurement window before interpolation"
        );

        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let triangle = vec![
            (-2.0 * NS, 0.0),
            (-NS, 0.0),
            (0.0, 2.0),
            (NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let zero = vec![(-2.0 * NS, 0.0), (0.0, 0.0), (2.0 * NS, 0.0)];
        let coarse_grid_profile = metric_profile_with(
            &inputs,
            vec![-2.0 * NS, 2.0 * NS],
            [1.0 * NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            EventNumericalBudgets::try_new(10.0, 10.0, 10.0, 0.5).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        );
        let (levels, controls) = refinement_records(
            &inputs,
            &coarse_grid_profile,
            [triangle.clone(), triangle.clone(), triangle.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        assert!(
            check_refinement(&levels, &controls, &coarse_grid_profile).is_err(),
            "a target grid that misses an interior native peak must fail resampling"
        );

        let energy_profile = metric_profile_with(
            &inputs,
            vec![-2.0 * NS, -1.8 * NS, 0.0, 1.8 * NS, 2.0 * NS],
            [1.0 * NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 20.0, 10.0).unwrap(),
            EventNumericalBudgets::try_new(10.0, 10.0, 1.0e-9, 10.0).unwrap(),
            ControlNumericalBudgets::try_new(2.0, 1.0, 1.0, 2.0, 2.0).unwrap(),
        );
        let constant_one = vec![(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)];
        let constant_two = vec![(-2.0 * NS, 2.0), (0.0, 2.0), (2.0 * NS, 2.0)];
        let (levels, controls) = refinement_records(
            &inputs,
            &energy_profile,
            [
                constant_one.clone(),
                constant_two.clone(),
                constant_two.clone(),
            ],
            [
                Endpoints::try_new(1.0, 1.0).unwrap(),
                Endpoints::try_new(2.0, 2.0).unwrap(),
                Endpoints::try_new(2.0, 2.0).unwrap(),
            ],
            [
                constant_one.clone(),
                constant_two.clone(),
                constant_two.clone(),
            ],
            [
                Endpoints::try_new(1.0, 1.0).unwrap(),
                Endpoints::try_new(2.0, 2.0).unwrap(),
                Endpoints::try_new(2.0, 2.0).unwrap(),
            ],
            [
                constant_one.clone(),
                constant_two.clone(),
                constant_two.clone(),
            ],
            [
                Endpoints::try_new(1.0, 1.0).unwrap(),
                Endpoints::try_new(2.0, 2.0).unwrap(),
                Endpoints::try_new(2.0, 2.0).unwrap(),
            ],
        );
        assert!(
            check_refinement(&levels, &controls, &energy_profile).is_err(),
            "an event energy mismatch must reject a reference even when its controls converge"
        );

        let shape_profile = metric_profile_with(
            &inputs,
            vec![
                -2.0 * NS,
                -NS,
                -0.75 * NS,
                0.0,
                0.25 * NS,
                NS,
                1.25 * NS,
                2.0 * NS,
            ],
            [1.0 * NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            EventNumericalBudgets::try_new(0.1, 10.0, 10.0, 0.1).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        );
        let shape_zero = vec![
            (-2.0 * NS, 0.0),
            (-NS, 0.0),
            (0.0, 2.0),
            (NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let shape_shifted = vec![
            (-2.0 * NS, 0.0),
            (-0.75 * NS, 0.0),
            (0.25 * NS, 2.0),
            (1.25 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (levels, controls) = refinement_records(
            &inputs,
            &shape_profile,
            [shape_zero, shape_shifted.clone(), shape_shifted],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        assert!(
            check_refinement(&levels, &controls, &shape_profile).is_err(),
            "equal event energy cannot hide a shape/current refinement mismatch"
        );
    }

    #[test]
    fn refinement_rejects_a_constructed_trace_with_an_unsettled_output() {
        let (mut levels, mut controls, profile) = refinement_fixture();
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let final_case = matching_case(&inputs, &reference_case, CaseKind::CalibrationFinalControl);
        let endpoints = levels[2].endpoints();
        let event_points = [(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)];
        let unsettled_output = unsettled_output_for_case(&reference_case, &event_points);
        let bad_event = trace_for_case_with_output(
            &inputs,
            &profile,
            &reference_case,
            2,
            &event_points,
            endpoints,
            deck_hash(6),
            unsettled_output.clone(),
        );
        let bad_final = trace_for_case_with_output(
            &inputs,
            &profile,
            &final_case,
            2,
            &[
                (-2.0 * NS, endpoints.final_a()),
                (0.0, endpoints.final_a()),
                (2.0 * NS, endpoints.final_a()),
            ],
            Endpoints::try_new(endpoints.final_a(), endpoints.final_a()).unwrap(),
            deck_hash(8),
            unsettled_output,
        );
        levels[2] = bad_event.clone();
        controls[2] =
            check_controls(&bad_event, controls[2].initial(), &bad_final, &profile).unwrap();

        assert!(
            check_refinement(&levels, &controls, &profile).is_err(),
            "a manually constructed unsettled output cannot become a reference"
        );
    }

    #[test]
    fn compare_binds_the_finest_reference_and_keeps_quiet_timing_unavailable() {
        let (levels, controls, profile) = refinement_fixture();
        let reference = check_refinement(&levels, &controls, &profile).unwrap();
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)],
            Endpoints::try_new(1.0, 1.0).unwrap(),
        );

        let result = compare(&prediction, &reference, &contract_for(&profile, 1.0e-15))
            .expect("matching quiet prediction compares");

        assert_eq!(result.outcome(), CaseOutcome::Pass);
        assert_eq!(result.case_id(), reference.case_id());
    }

    #[test]
    fn compare_uses_only_the_finest_checked_reference_curve() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_with(
            &inputs,
            vec![-2.0 * NS, -1.8 * NS, 0.0, 1.8 * NS, 2.0 * NS],
            [1.0 * NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            EventNumericalBudgets::try_new(10.0, 10.0, 10.0, 10.0).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        );
        let coarse = vec![
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 1.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let finest = vec![
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 2.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let zero = vec![(-2.0 * NS, 0.0), (0.0, 0.0), (2.0 * NS, 0.0)];
        let (levels, controls) = refinement_records(
            &inputs,
            &profile,
            [coarse.clone(), coarse.clone(), finest],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero.clone()],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            [zero.clone(), zero.clone(), zero],
            [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
        );
        let reference = check_refinement(&levels, &controls, &profile)
            .expect("all three source levels converge within the synthetic numerical budgets");
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &coarse,
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );
        let limits = AcceptanceMetricLimits::try_new(
            100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 0.5, 100.0, 1.0e-7, 1.0e-7,
            1.0e-7,
        )
        .unwrap();

        let result = compare(
            &prediction,
            &reference,
            &contract_for_with_limits(&profile, 1.0e-15, limits),
        )
        .expect("a complete finest-level comparison returns a case row");

        assert_eq!(result.outcome(), CaseOutcome::Fail);
        assert_eq!(result.failure_code(), FailureCode::ModelLimitExceeded);
    }

    #[test]
    fn active_reference_with_quiet_prediction_fails_instead_of_passing_on_energy() {
        let (levels, controls, profile) = refinement_fixture_with_event(
            &[
                (-2.0 * NS, 0.0),
                (-1.8 * NS, 0.0),
                (0.0, 1.0),
                (1.8 * NS, 0.0),
                (2.0 * NS, 0.0),
            ],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );
        let reference = check_refinement(&levels, &controls, &profile).unwrap();
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[(-2.0 * NS, 0.0), (0.0, 0.0), (2.0 * NS, 0.0)],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let result = compare(&prediction, &reference, &contract_for(&profile, 1.0e-15))
            .expect("active reference with quiet prediction is a complete comparison");

        assert_eq!(result.outcome(), CaseOutcome::Fail);
        assert_eq!(result.failure_code(), FailureCode::ModelLimitExceeded);
    }

    #[test]
    fn active_reference_rejects_a_nonzero_below_floor_prediction_as_quiescent() {
        let active_points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 1.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (levels, controls, profile) =
            refinement_fixture_with_event(&active_points, Endpoints::try_new(0.0, 0.0).unwrap());
        let reference = check_refinement(&levels, &controls, &profile).unwrap();
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[(-2.0 * NS, 1.0e-7), (0.0, 1.0e-7), (2.0 * NS, 1.0e-7)],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let result = compare(&prediction, &reference, &contract_for(&profile, 1.0e-15))
            .expect("a complete active-reference comparison returns a case row");

        assert_eq!(result.outcome(), CaseOutcome::Fail);
        assert_eq!(result.failure_code(), FailureCode::ModelLimitExceeded);
    }

    #[test]
    fn active_reference_applies_noise_equality_policy_to_prediction_timing() {
        let active_points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 1.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (levels, controls, profile) =
            refinement_fixture_with_event(&active_points, Endpoints::try_new(0.0, 0.0).unwrap());
        let reference = check_refinement(&levels, &controls, &profile).unwrap();
        let threshold_current_a = 1.0e-15 / (1.8 * NS);
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[
                (-2.0 * NS, 0.0),
                (-1.8 * NS, 0.0),
                (0.0, threshold_current_a),
                (1.8 * NS, 0.0),
                (2.0 * NS, 0.0),
            ],
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );
        let prediction_measurements = measure_curve(
            prediction.supply_current_a(),
            prediction.endpoints(),
            reference.finest_measurements().window(),
        )
        .unwrap();
        assert_eq!(
            prediction_measurements.activity_charge_c().to_bits(),
            profile.signal_floors().charge_floor_c().to_bits(),
        );

        let quiescent = compare(
            &prediction,
            &reference,
            &contract_for_with_policy(
                &profile,
                profile.signal_floors().charge_floor_c(),
                NoiseThresholdEquality::AtThresholdIsQuiescent,
            ),
        )
        .unwrap();
        let active = compare(
            &prediction,
            &reference,
            &contract_for_with_policy(
                &profile,
                profile.signal_floors().charge_floor_c(),
                NoiseThresholdEquality::AtThresholdIsActive,
            ),
        )
        .unwrap();

        assert_eq!(quiescent.outcome(), CaseOutcome::Fail);
        assert_eq!(quiescent.failure_code(), FailureCode::ModelLimitExceeded);
        assert_eq!(active.outcome(), CaseOutcome::Pass);
        assert_eq!(active.failure_code(), FailureCode::None);
    }

    #[test]
    fn quiet_reference_still_rejects_an_excessive_prediction_and_invalidates_undefined_math() {
        let (levels, controls, profile) = refinement_fixture();
        let reference = check_refinement(&levels, &controls, &profile).unwrap();
        let limits = AcceptanceMetricLimits::try_new(
            100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 0.5, 100.0, 1.0e-7, 1.0e-7,
            1.0e-7,
        )
        .unwrap();
        let excessive = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[(-2.0 * NS, 1.0), (0.0, 3.0), (2.0 * NS, 1.0)],
            Endpoints::try_new(1.0, 1.0).unwrap(),
        );
        let excessive_row = compare(
            &excessive,
            &reference,
            &contract_for_with_limits(&profile, 1.0e-15, limits.clone()),
        )
        .expect("a complete quiescent comparison returns a case row");
        assert_eq!(excessive_row.outcome(), CaseOutcome::Fail);
        assert_eq!(
            excessive_row.failure_code(),
            FailureCode::ModelLimitExceeded
        );

        let undefined = prediction_for(
            reference.case_id().clone(),
            &profile,
            &[(-2.0 * NS, f64::MAX), (0.0, f64::MAX), (2.0 * NS, f64::MAX)],
            Endpoints::try_new(f64::MAX, f64::MAX).unwrap(),
        );
        let undefined_row = compare(
            &undefined,
            &reference,
            &contract_for_with_limits(&profile, 1.0e-15, limits),
        )
        .expect("undefined arithmetic is represented as an invalid case row");
        assert_eq!(undefined_row.outcome(), CaseOutcome::Invalid);
        assert_eq!(
            undefined_row.failure_code(),
            FailureCode::MetricsUnavailable
        );
        let undefined_json = serde_json::to_value(undefined_row).unwrap();
        assert_eq!(undefined_json["valid_reference"], true);
        assert_eq!(undefined_json["timing"], "unresolved");
        assert_eq!(
            undefined_json["metrics"]["total_signed_energy_error_j"]["availability"],
            "unavailable"
        );
        assert_eq!(
            undefined_json["checks"]["total_signed_energy_error_j"]["state"],
            "unavailable"
        );
        assert_eq!(undefined_json["raw_sha256"]["availability"], "value");
        assert_eq!(
            undefined_json["prediction_sha256"]["availability"],
            "unavailable"
        );
    }

    #[test]
    fn comparison_rejects_a_contract_classification_change_across_retained_levels() {
        let active_points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 1.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (levels, controls, profile) =
            refinement_fixture_with_event(&active_points, Endpoints::try_new(0.0, 0.0).unwrap());
        let mut reference = check_refinement(&levels, &controls, &profile).unwrap();
        let activity_charge_c = reference.event_activity[1].activity_charge_c;
        reference.event_activity[1].baseline_charge_c = activity_charge_c / 10.0;
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &active_points,
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let result = compare(&prediction, &reference, &contract_for(&profile, 1.0e-15))
            .expect("an inconsistent reference classification is an explicit invalid row");

        assert_eq!(result.outcome(), CaseOutcome::Invalid);
        assert_eq!(result.failure_code(), FailureCode::ReferenceInvalid);
        let json = serde_json::to_value(result).unwrap();
        assert_eq!(json["valid_reference"], false);
        assert_eq!(json["timing"], "unavailable");
        assert_eq!(
            json["metrics"]["total_signed_energy_error_j"]["availability"],
            "unavailable"
        );
        assert_eq!(
            json["checks"]["total_signed_energy_error_j"]["state"],
            "unavailable"
        );
        assert_eq!(json["raw_sha256"]["availability"], "value");
        assert_eq!(json["prediction_sha256"]["availability"], "unavailable");
    }

    #[test]
    fn comparison_treats_baseline_factor_equality_as_unresolved() {
        let active_points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, 1.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (levels, controls, profile) =
            refinement_fixture_with_event(&active_points, Endpoints::try_new(0.0, 0.0).unwrap());
        let mut reference = check_refinement(&levels, &controls, &profile).unwrap();
        for activity in &mut reference.event_activity {
            activity.baseline_charge_c = activity.activity_charge_c / 10.0;
        }
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &active_points,
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let result = compare(&prediction, &reference, &contract_for(&profile, 1.0e-15))
            .expect("a baseline-boundary reference is an explicit invalid row");

        assert_eq!(result.outcome(), CaseOutcome::Invalid);
        assert_eq!(result.failure_code(), FailureCode::ReferenceInvalid);
        let json = serde_json::to_value(result).unwrap();
        assert_eq!(json["valid_reference"], false);
        assert_eq!(json["timing"], "unavailable");
        assert_eq!(
            json["metrics"]["total_signed_energy_error_j"]["availability"],
            "unavailable"
        );
        assert_eq!(
            json["checks"]["total_signed_energy_error_j"]["state"],
            "unavailable"
        );
        assert_eq!(json["raw_sha256"]["availability"], "value");
        assert_eq!(json["prediction_sha256"]["availability"], "unavailable");
    }

    #[test]
    fn comparison_uses_the_contract_noise_equality_policy_without_reclassifying_the_reference() {
        let threshold_current_a = 1.0e-15 / (1.8 * NS);
        let points = [
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, threshold_current_a),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let (levels, controls, profile) =
            refinement_fixture_with_event(&points, Endpoints::try_new(0.0, 0.0).unwrap());
        let reference = check_refinement(&levels, &controls, &profile).unwrap();
        let threshold_charge_c = reference.finest_measurements().activity_charge_c();
        assert_close(threshold_charge_c, 1.0e-15);
        let prediction = prediction_for(
            reference.case_id().clone(),
            &profile,
            &points,
            Endpoints::try_new(0.0, 0.0).unwrap(),
        );

        let quiescent = compare(
            &prediction,
            &reference,
            &contract_for_with_policy(
                &profile,
                threshold_charge_c,
                NoiseThresholdEquality::AtThresholdIsQuiescent,
            ),
        )
        .unwrap();
        let active = compare(
            &prediction,
            &reference,
            &contract_for_with_policy(
                &profile,
                threshold_charge_c,
                NoiseThresholdEquality::AtThresholdIsActive,
            ),
        )
        .unwrap();

        let quiescent_json = serde_json::to_value(quiescent).unwrap();
        assert_eq!(quiescent_json["timing"], "quiescent");
        assert_eq!(
            quiescent_json["metrics"]["t10_error_s"]["availability"],
            "unavailable"
        );
        assert_eq!(
            quiescent_json["checks"]["t10_error_s"]["state"],
            "unavailable"
        );

        let active_json = serde_json::to_value(active).unwrap();
        assert_eq!(active_json["timing"], "active");
        assert_eq!(
            active_json["metrics"]["t10_error_s"]["availability"],
            "value"
        );
        assert_eq!(active_json["checks"]["t10_error_s"]["state"], "checked");
    }

    #[test]
    fn aggregate_rejects_missing_duplicate_foreign_and_out_of_order_rows() {
        let expected = [case_id(0, 0), case_id(0, 1), case_id(0, 2)];
        let passing = expected
            .iter()
            .cloned()
            .map(passing_case_result)
            .collect::<Vec<_>>();
        assert_eq!(aggregate(&passing, &expected), Outcome::Pass);

        let mut failed = passing.clone();
        failed[1] = failing_case_result(expected[1].clone());
        assert_eq!(aggregate(&failed, &expected), Outcome::Fail);

        let mut invalid = failed.clone();
        invalid[2] = invalid_case_result(expected[2].clone());
        assert_eq!(aggregate(&invalid, &expected), Outcome::Invalid);
        assert_eq!(aggregate(&passing[..2], &expected), Outcome::Invalid);

        let mut duplicate = passing.clone();
        duplicate.insert(1, passing_case_result(expected[1].clone()));
        assert_eq!(aggregate(&duplicate, &expected), Outcome::Invalid);

        let mut foreign = passing.clone();
        foreign[2] = passing_case_result(case_id(1, 0));
        assert_eq!(aggregate(&foreign, &expected), Outcome::Invalid);

        let mut reordered = passing;
        reordered.swap(0, 1);
        assert_eq!(aggregate(&reordered, &expected), Outcome::Invalid);

        let nonadjacent_duplicate_expected = [
            expected[0].clone(),
            expected[1].clone(),
            expected[0].clone(),
        ];
        let rows_matching_that_duplicate_inventory = nonadjacent_duplicate_expected
            .iter()
            .cloned()
            .map(passing_case_result)
            .collect::<Vec<_>>();
        assert_eq!(
            aggregate(
                &rows_matching_that_duplicate_inventory,
                &nonadjacent_duplicate_expected,
            ),
            Outcome::Invalid,
        );
    }

    fn trace_with_current(
        points: &[(f64, f64)],
        endpoints: Endpoints,
    ) -> (Trace, ReferenceProfile) {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = crate::cell_current::types::test_reference_profile_for_inputs(&inputs);
        let case = cases(&inputs, CaseKind::Calibration)
            .expect("synthetic calibration cases")
            .into_iter()
            .next()
            .expect("one synthetic calibration case");
        let settings = effective_settings(&inputs, &profile);
        let context = RunContext::from_canonical_invocation(
            crate::cell_current::deck::render_checked_deck(&inputs, &profile, &case, 0)
                .expect("synthetic canonical deck")
                .into_invocation(),
            &inputs,
            &profile,
            settings,
        )
        .expect("synthetic checked context");
        let emitted = context.emitted_inputs().clone();
        let current = curve(points);
        let output = curve(
            &points
                .iter()
                .map(|(time_s, _)| (*time_s, 1.8))
                .collect::<Vec<_>>(),
        );
        let trace = crate::cell_current::trace::synthetic_trace_for_test(
            case.id().clone(),
            context,
            hash('e'),
            emitted.inputs().to_vec(),
            output,
            current,
            endpoints,
        )
        .expect("synthetic trace");
        (trace, profile)
    }

    fn metric_profile_for_inputs(inputs: &InputManifest) -> ReferenceProfile {
        metric_profile_for_inputs_with_event_budget(inputs, 1.0e-15)
    }

    fn metric_profile_for_inputs_with_event_budget(
        inputs: &InputManifest,
        event_energy_budget_j: f64,
    ) -> ReferenceProfile {
        metric_profile_with(
            inputs,
            vec![
                -2.0 * NS,
                -1.9 * NS,
                -1.8 * NS,
                0.0,
                1.8 * NS,
                1.9 * NS,
                2.0 * NS,
            ],
            [1.0 * NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            EventNumericalBudgets::try_new(
                1.0e-6,
                event_energy_budget_j,
                event_energy_budget_j,
                1.0e-6,
            )
            .unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        )
    }

    /// A deliberately large, binary-exact timing fixture.  Its units are
    /// synthetic seconds so a 1/4 or 1/8 second refinement shift is exactly
    /// representable and can be checked without a comparison tolerance.
    fn timing_profile(inputs: &InputManifest) -> ReferenceProfile {
        let analysis_window = Window::try_new(-2.0, 2.0).unwrap();
        let preparation_window = Window::try_new(-2.0, -1.25).unwrap();
        let final_window = Window::try_new(1.5, 2.0).unwrap();
        let time_grid_s = vec![
            -2.0, -1.5, -1.25, -1.0, -0.75, -0.625, -0.5, -0.25, -0.125, 0.0, 0.25, 0.375, 0.5,
            0.75, 0.875, 1.0, 1.5, 2.0,
        ];
        let event_grids = inputs
            .events()
            .iter()
            .map(|event| {
                EventGrid::try_new(
                    event.id(),
                    4.0,
                    analysis_window,
                    0.125,
                    preparation_window,
                    time_grid_s.clone(),
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        let levels = [1.0, 0.25, 0.125]
            .into_iter()
            .enumerate()
            .map(|(level, maximum_timestep_s)| {
                RefinementLevel::try_new(
                    level as u8,
                    maximum_timestep_s,
                    IntegrationMethod::Gear,
                    1.0e-5,
                    1.0e-12,
                    1.0e-6,
                    1.0e-3,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        ReferenceProfile::try_new(
            inputs,
            hash('a'),
            event_grids,
            levels,
            StaticControlRecipe::try_new(StaticControlState::Initial, preparation_window, true)
                .unwrap(),
            StaticControlRecipe::try_new(StaticControlState::Final, final_window, true).unwrap(),
            SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6).unwrap(),
            TraceLimits::try_new(1024 * 1024, 10_000).unwrap(),
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            // This fixture isolates timing convergence.  The deliberately
            // translated lobes may differ at a common resampling instant,
            // so the unrelated current/charge/energy budgets are generous.
            EventNumericalBudgets::try_new(100.0, 100.0, 200.0, 100.0).unwrap(),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8).unwrap(),
        )
        .unwrap()
    }

    fn metric_profile_with(
        inputs: &InputManifest,
        time_grid_s: Vec<f64>,
        maximum_timesteps_s: [f64; 3],
        signal_floors: SignalFloors,
        event_numerical_budgets: EventNumericalBudgets,
        control_numerical_budgets: ControlNumericalBudgets,
    ) -> ReferenceProfile {
        let analysis_window = Window::try_new(-2.0 * NS, 2.0 * NS).unwrap();
        let preparation_window = Window::try_new(-2.0 * NS, -1.9 * NS).unwrap();
        let initial_window = preparation_window;
        let final_window = Window::try_new(1.9 * NS, 2.0 * NS).unwrap();
        let event_grids = inputs
            .events()
            .iter()
            .map(|event| {
                EventGrid::try_new(
                    event.id(),
                    4.0 * NS,
                    analysis_window,
                    0.1 * NS,
                    preparation_window,
                    time_grid_s.clone(),
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        let levels = maximum_timesteps_s
            .into_iter()
            .enumerate()
            .map(|(level, maximum_timestep_s)| {
                RefinementLevel::try_new(
                    level as u8,
                    maximum_timestep_s,
                    IntegrationMethod::Gear,
                    1.0e-5,
                    1.0e-12,
                    1.0e-6,
                    1.0e-3,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .unwrap();
        ReferenceProfile::try_new(
            inputs,
            hash('a'),
            event_grids,
            levels,
            StaticControlRecipe::try_new(StaticControlState::Initial, initial_window, true)
                .unwrap(),
            StaticControlRecipe::try_new(StaticControlState::Final, final_window, true).unwrap(),
            SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6).unwrap(),
            TraceLimits::try_new(1024 * 1024, 10_000).unwrap(),
            signal_floors,
            event_numerical_budgets,
            control_numerical_budgets,
        )
        .unwrap()
    }

    fn refinement_fixture() -> ([Trace; 3], [ValidatedControls; 3], ReferenceProfile) {
        refinement_fixture_with_event(
            &[(-2.0 * NS, 1.0), (0.0, 1.0), (2.0 * NS, 1.0)],
            Endpoints::try_new(1.0, 1.0).unwrap(),
        )
    }

    fn refinement_fixture_with_event(
        event_current: &[(f64, f64)],
        event_endpoints: Endpoints,
    ) -> ([Trace; 3], [ValidatedControls; 3], ReferenceProfile) {
        refinement_fixture_with_event_budget(event_current, event_endpoints, 1.0e-15)
    }

    fn refinement_fixture_with_event_budget(
        event_current: &[(f64, f64)],
        event_endpoints: Endpoints,
        event_energy_budget_j: f64,
    ) -> ([Trace; 3], [ValidatedControls; 3], ReferenceProfile) {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = metric_profile_for_inputs_with_event_budget(&inputs, event_energy_budget_j);
        let reference_case = cases(&inputs, CaseKind::Calibration)
            .expect("synthetic calibration cases")
            .into_iter()
            .next()
            .expect("one calibration case");
        let initial_case = matching_case(
            &inputs,
            &reference_case,
            CaseKind::CalibrationInitialControl,
        );
        let final_case = matching_case(&inputs, &reference_case, CaseKind::CalibrationFinalControl);
        let initial_current = [
            (-2.0 * NS, event_endpoints.initial_a()),
            (0.0, event_endpoints.initial_a()),
            (2.0 * NS, event_endpoints.initial_a()),
        ];
        let final_current = [
            (-2.0 * NS, event_endpoints.final_a()),
            (0.0, event_endpoints.final_a()),
            (2.0 * NS, event_endpoints.final_a()),
        ];
        let initial_endpoints =
            Endpoints::try_new(event_endpoints.initial_a(), event_endpoints.initial_a()).unwrap();
        let final_endpoints =
            Endpoints::try_new(event_endpoints.final_a(), event_endpoints.final_a()).unwrap();
        let entries: [(Trace, ValidatedControls); 3] = std::array::from_fn(|level| {
            let reference = trace_for_case(
                &inputs,
                &profile,
                &reference_case,
                level as u8,
                event_current,
                event_endpoints,
                deck_hash(level * 3),
            );
            let initial = trace_for_case(
                &inputs,
                &profile,
                &initial_case,
                level as u8,
                &initial_current,
                initial_endpoints,
                deck_hash(level * 3 + 1),
            );
            let final_control = trace_for_case(
                &inputs,
                &profile,
                &final_case,
                level as u8,
                &final_current,
                final_endpoints,
                deck_hash(level * 3 + 2),
            );
            let controls = check_controls(&reference, &initial, &final_control, &profile)
                .expect("synthetic controls validate per level");
            (reference, controls)
        });
        let levels = std::array::from_fn(|index| entries[index].0.clone());
        let controls = std::array::from_fn(|index| entries[index].1.clone());
        (levels, controls, profile)
    }

    fn control_budget_fixture(
        field: ControlBudgetField,
        next_up: bool,
    ) -> ([Trace; 3], [ValidatedControls; 3], ReferenceProfile) {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let current_limit_a: f64 = 1.0e-6;
        let endpoint_limit_a: f64 = 1.0e-6;
        let integrated_limit_c: f64 = 1.0e-15;
        let energy_limit_j: f64 = 1.8e-15;
        let value_a = if next_up {
            f64::from_bits(current_limit_a.to_bits() + 1)
        } else {
            current_limit_a
        };
        let endpoint_value_a = if next_up {
            f64::from_bits(endpoint_limit_a.to_bits() + 1)
        } else {
            endpoint_limit_a
        };
        let control_budgets = ControlNumericalBudgets::try_new(
            if matches!(field, ControlBudgetField::MaximumCurrent) {
                current_limit_a
            } else {
                1.0e-5
            },
            if matches!(field, ControlBudgetField::IntegratedCurrent) {
                integrated_limit_c
            } else {
                1.0e-13
            },
            if matches!(field, ControlBudgetField::TotalEnergy) {
                energy_limit_j
            } else {
                1.8e-13
            },
            if matches!(field, ControlBudgetField::InitialEndpoint) {
                endpoint_limit_a
            } else {
                1.0e-5
            },
            if matches!(field, ControlBudgetField::FinalEndpoint) {
                endpoint_limit_a
            } else {
                1.0e-5
            },
        )
        .unwrap();
        let profile = metric_profile_with(
            &inputs,
            vec![
                -2.0 * NS,
                -1.9 * NS,
                -1.8 * NS,
                0.0,
                1.8 * NS,
                1.9 * NS,
                2.0 * NS,
            ],
            [1.0 * NS, 0.5 * NS, 0.25 * NS],
            SignalFloors::try_new(1.0e-6, 1.0e-4, 1.0e-12).unwrap(),
            EventNumericalBudgets::try_new(1.0, 1.0, 1.0, 1.0).unwrap(),
            control_budgets,
        );
        let zero = vec![(-2.0 * NS, 0.0), (0.0, 0.0), (2.0 * NS, 0.0)];
        let pulse = vec![
            (-2.0 * NS, 0.0),
            (-NS, 0.0),
            (0.0, value_a),
            (NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let initial_step = vec![
            (-2.0 * NS, endpoint_value_a),
            (-1.8 * NS, endpoint_value_a),
            (0.0, 0.0),
            (1.8 * NS, 0.0),
            (2.0 * NS, 0.0),
        ];
        let final_step = vec![
            (-2.0 * NS, 0.0),
            (-1.8 * NS, 0.0),
            (0.0, endpoint_value_a),
            (1.8 * NS, endpoint_value_a),
            (2.0 * NS, endpoint_value_a),
        ];
        let constant_initial = vec![
            (-2.0 * NS, endpoint_value_a),
            (0.0, endpoint_value_a),
            (2.0 * NS, endpoint_value_a),
        ];
        let constant_final = constant_initial.clone();
        let (
            event_points,
            event_endpoints,
            initial_points,
            initial_endpoints,
            final_points,
            final_endpoints,
        ) = match field {
            ControlBudgetField::MaximumCurrent
            | ControlBudgetField::IntegratedCurrent
            | ControlBudgetField::TotalEnergy => (
                [zero.clone(), zero.clone(), zero.clone()],
                [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
                [zero.clone(), pulse.clone(), pulse],
                [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
                [zero.clone(), zero.clone(), zero.clone()],
                [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            ),
            ControlBudgetField::InitialEndpoint => (
                [zero.clone(), initial_step.clone(), initial_step],
                [
                    Endpoints::try_new(0.0, 0.0).unwrap(),
                    Endpoints::try_new(endpoint_value_a, 0.0).unwrap(),
                    Endpoints::try_new(endpoint_value_a, 0.0).unwrap(),
                ],
                [zero.clone(), constant_initial.clone(), constant_initial],
                [
                    Endpoints::try_new(0.0, 0.0).unwrap(),
                    Endpoints::try_new(endpoint_value_a, endpoint_value_a).unwrap(),
                    Endpoints::try_new(endpoint_value_a, endpoint_value_a).unwrap(),
                ],
                [zero.clone(), zero.clone(), zero],
                [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
            ),
            ControlBudgetField::FinalEndpoint => (
                [zero.clone(), final_step.clone(), final_step],
                [
                    Endpoints::try_new(0.0, 0.0).unwrap(),
                    Endpoints::try_new(0.0, endpoint_value_a).unwrap(),
                    Endpoints::try_new(0.0, endpoint_value_a).unwrap(),
                ],
                [zero.clone(), zero.clone(), zero.clone()],
                [Endpoints::try_new(0.0, 0.0).unwrap(); 3],
                [zero.clone(), constant_final.clone(), constant_final],
                [
                    Endpoints::try_new(0.0, 0.0).unwrap(),
                    Endpoints::try_new(endpoint_value_a, endpoint_value_a).unwrap(),
                    Endpoints::try_new(endpoint_value_a, endpoint_value_a).unwrap(),
                ],
            ),
        };
        let (levels, controls) = refinement_records(
            &inputs,
            &profile,
            event_points,
            event_endpoints,
            initial_points,
            initial_endpoints,
            final_points,
            final_endpoints,
        );
        (levels, controls, profile)
    }

    #[allow(clippy::too_many_arguments)]
    fn refinement_records(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        event_points: [Vec<(f64, f64)>; 3],
        event_endpoints: [Endpoints; 3],
        initial_points: [Vec<(f64, f64)>; 3],
        initial_endpoints: [Endpoints; 3],
        final_points: [Vec<(f64, f64)>; 3],
        final_endpoints: [Endpoints; 3],
    ) -> ([Trace; 3], [ValidatedControls; 3]) {
        let reference_case = cases(inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .next()
            .unwrap();
        let initial_case =
            matching_case(inputs, &reference_case, CaseKind::CalibrationInitialControl);
        let final_case = matching_case(inputs, &reference_case, CaseKind::CalibrationFinalControl);
        let entries: [(Trace, ValidatedControls); 3] = std::array::from_fn(|level| {
            let reference = trace_for_case(
                inputs,
                profile,
                &reference_case,
                level as u8,
                &event_points[level],
                event_endpoints[level],
                deck_hash(level * 3),
            );
            let initial = trace_for_case(
                inputs,
                profile,
                &initial_case,
                level as u8,
                &initial_points[level],
                initial_endpoints[level],
                deck_hash(level * 3 + 1),
            );
            let final_control = trace_for_case(
                inputs,
                profile,
                &final_case,
                level as u8,
                &final_points[level],
                final_endpoints[level],
                deck_hash(level * 3 + 2),
            );
            let controls = check_controls(&reference, &initial, &final_control, profile).unwrap();
            (reference, controls)
        });
        (
            std::array::from_fn(|index| entries[index].0.clone()),
            std::array::from_fn(|index| entries[index].1.clone()),
        )
    }

    fn prediction_for(
        case_id: crate::cell_current::CaseId,
        profile: &ReferenceProfile,
        points: &[(f64, f64)],
        endpoints: Endpoints,
    ) -> Prediction {
        Prediction::try_new(
            case_id,
            profile.input_manifest_sha256().clone(),
            profile.profile_sha256().clone(),
            hash('b'),
            profile.input_manifest_sha256().clone(),
            curve(points),
            endpoints,
        )
        .expect("synthetic prediction")
    }

    fn contract_for(profile: &ReferenceProfile, timing_noise_floor_c: f64) -> AcceptanceContract {
        contract_for_with_policy(
            profile,
            timing_noise_floor_c,
            NoiseThresholdEquality::AtThresholdIsQuiescent,
        )
    }

    fn contract_for_with_policy(
        profile: &ReferenceProfile,
        timing_noise_floor_c: f64,
        noise_threshold_equality: NoiseThresholdEquality,
    ) -> AcceptanceContract {
        let limits = AcceptanceMetricLimits::try_new(
            100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 100.0, 1.0e-7, 1.0e-7,
            1.0e-7,
        )
        .unwrap();
        contract_for_with_limits_and_policy(
            profile,
            timing_noise_floor_c,
            limits,
            noise_threshold_equality,
        )
    }

    fn contract_for_with_limits(
        profile: &ReferenceProfile,
        timing_noise_floor_c: f64,
        limits: AcceptanceMetricLimits,
    ) -> AcceptanceContract {
        contract_for_with_limits_and_policy(
            profile,
            timing_noise_floor_c,
            limits,
            NoiseThresholdEquality::AtThresholdIsQuiescent,
        )
    }

    fn contract_for_with_limits_and_policy(
        profile: &ReferenceProfile,
        timing_noise_floor_c: f64,
        limits: AcceptanceMetricLimits,
        noise_threshold_equality: NoiseThresholdEquality,
    ) -> AcceptanceContract {
        AcceptanceContract::try_new(
            profile.input_manifest_sha256().clone(),
            profile.profile_sha256().clone(),
            hash('b'),
            profile.input_manifest_sha256().clone(),
            test_manifest_tool_sha256(),
            limits,
            RefinementTimingBounds::try_new(
                profile.level(1).unwrap().maximum_timestep_s(),
                profile.level(2).unwrap().maximum_timestep_s(),
            )
            .unwrap(),
            1.0e-6,
            1.0e-15,
            timing_noise_floor_c,
            10.0,
            noise_threshold_equality,
        )
        .expect("synthetic acceptance contract")
    }

    fn case_id(event: u16, load_index: u8) -> crate::cell_current::CaseId {
        crate::cell_current::CaseId::try_new(
            crate::cell_current::EventId::try_new(event).unwrap(),
            CaseKind::Calibration,
            0,
            load_index,
        )
        .unwrap()
    }

    fn test_manifest_tool_sha256() -> Sha256 {
        crate::cell_current::inputs::test_manifest_for_events()
            .ngspice()
            .executable_sha256()
            .clone()
    }

    fn passing_case_result(case_id: crate::cell_current::CaseId) -> CaseResult {
        case_result(case_id, CaseOutcome::Pass)
    }

    fn failing_case_result(case_id: crate::cell_current::CaseId) -> CaseResult {
        case_result(case_id, CaseOutcome::Fail)
    }

    fn invalid_case_result(case_id: crate::cell_current::CaseId) -> CaseResult {
        case_result(case_id, CaseOutcome::Invalid)
    }

    fn case_result(case_id: crate::cell_current::CaseId, outcome: CaseOutcome) -> CaseResult {
        let (metrics, checks, timing, failure_code) = match outcome {
            CaseOutcome::Pass => (
                complete_zero_metrics(),
                complete_passing_checks(),
                TimingClassification::Active,
                FailureCode::None,
            ),
            CaseOutcome::Fail => (
                complete_zero_metrics(),
                complete_passing_checks(),
                TimingClassification::Active,
                FailureCode::ModelLimitExceeded,
            ),
            CaseOutcome::Invalid => (
                CaseMetrics::unavailable(),
                CaseMetricChecks::unavailable(),
                TimingClassification::Unresolved,
                FailureCode::MetricsUnavailable,
            ),
        };
        CaseResult::try_new(
            case_id,
            true,
            outcome,
            failure_code,
            metrics,
            checks,
            timing,
            Availability::value(EvidenceHash::try_new("a".repeat(64), "raw hash").unwrap()),
            Availability::value(EvidenceHash::try_new("b".repeat(64), "prediction hash").unwrap()),
        )
        .unwrap()
    }

    fn complete_zero_metrics() -> CaseMetrics {
        let zero = Availability::value(0.0);
        CaseMetrics::try_new(CaseMetricValues {
            total_signed_energy_error_j: zero.clone(),
            total_signed_energy_error_normalized: zero.clone(),
            initial_endpoint_error_a: zero.clone(),
            final_endpoint_error_a: zero.clone(),
            signed_excess_energy_error_j: zero.clone(),
            signed_excess_energy_error_normalized: zero.clone(),
            integrated_absolute_current_error_c: zero.clone(),
            integrated_absolute_current_error_normalized: zero.clone(),
            maximum_absolute_current_error_a: zero.clone(),
            maximum_absolute_current_error_normalized: zero.clone(),
            t10_error_s: zero.clone(),
            t50_error_s: zero.clone(),
            t90_error_s: zero,
            peak_current_error_a: Availability::value(0.0),
            peak_time_error_s: Availability::value(0.0),
        })
        .unwrap()
    }

    fn complete_passing_checks() -> CaseMetricChecks {
        let check = || InclusiveCheck::try_new(0.0, 1.0, "synthetic metric").unwrap();
        CaseMetricChecks::try_new(CaseMetricCheckValues {
            total_signed_energy_error_j: check(),
            total_signed_energy_error_normalized: check(),
            initial_endpoint_error_a: check(),
            final_endpoint_error_a: check(),
            signed_excess_energy_error_j: check(),
            signed_excess_energy_error_normalized: check(),
            integrated_absolute_current_error_c: check(),
            integrated_absolute_current_error_normalized: check(),
            maximum_absolute_current_error_a: check(),
            maximum_absolute_current_error_normalized: check(),
            t10_error_s: check(),
            t50_error_s: check(),
            t90_error_s: check(),
        })
        .unwrap()
    }

    fn matching_case(inputs: &InputManifest, reference: &Case, kind: CaseKind) -> Case {
        cases(inputs, kind)
            .expect("synthetic control cases")
            .into_iter()
            .find(|candidate| {
                candidate.id().event() == reference.id().event()
                    && candidate.id().slew_index() == reference.id().slew_index()
                    && candidate.id().load_index() == reference.id().load_index()
            })
            .expect("matching control case")
    }

    fn trace_for_case(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        points: &[(f64, f64)],
        endpoints: Endpoints,
        _deck_sha256: Sha256,
    ) -> Trace {
        let output = expected_output_for_case(case, points);
        trace_for_case_with_output(
            inputs,
            profile,
            case,
            level,
            points,
            endpoints,
            _deck_sha256,
            output,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn trace_for_case_with_output(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        points: &[(f64, f64)],
        endpoints: Endpoints,
        _deck_sha256: Sha256,
        output: Curve,
    ) -> Trace {
        let rendered =
            crate::cell_current::deck::render_checked_deck(inputs, profile, case, level as usize)
                .expect("synthetic canonical deck");
        let context = RunContext::from_canonical_invocation(
            rendered.into_invocation(),
            inputs,
            profile,
            effective_settings_for_level(inputs, profile, level),
        )
        .expect("synthetic checked context");
        let emitted = context.emitted_inputs().clone();
        trace_for_case_with_context(case, context, points, endpoints, output, emitted)
    }

    #[allow(clippy::too_many_arguments)]
    fn unproven_trace_for_case_with_emitted_inputs(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        points: &[(f64, f64)],
        endpoints: Endpoints,
        deck_sha256: Sha256,
        output: Curve,
        emitted: EmittedInputWaveforms,
    ) -> Trace {
        let context = RunContext::unproven_for_test(
            profile.input_manifest_sha256().clone(),
            profile.profile_sha256().clone(),
            deck_sha256,
            inputs.ngspice().executable_sha256().clone(),
            case.id().clone(),
            emitted.clone(),
            level,
            profile
                .event_grid(case.id().event())
                .expect("profile event grid")
                .nominal_event_origin_s(),
            effective_settings_for_level(inputs, profile, level),
        )
        .expect("synthetic context");
        let origin_s = profile
            .event_grid(case.id().event())
            .expect("synthetic event grid")
            .nominal_event_origin_s();
        let input_voltages = emitted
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
                            .map(|point| Point::try_new(point.t_s() - origin_s, point.value()))
                            .collect::<crate::cell_current::Result<Vec<_>>>()?,
                    )?,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .expect("synthetic relative input waveforms");
        crate::cell_current::trace::synthetic_unproven_trace_for_test(
            case.id().clone(),
            context,
            hash('e'),
            input_voltages,
            output,
            curve(points),
            endpoints,
        )
        .expect("synthetic trace")
    }

    pub(crate) fn trace_for_case_with_context(
        case: &Case,
        context: RunContext,
        points: &[(f64, f64)],
        endpoints: Endpoints,
        output: Curve,
        emitted: EmittedInputWaveforms,
    ) -> Trace {
        let origin_s = context.nominal_event_origin_s();
        let input_voltages = emitted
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
                            .map(|point| Point::try_new(point.t_s() - origin_s, point.value()))
                            .collect::<crate::cell_current::Result<Vec<_>>>()?,
                    )?,
                )
            })
            .collect::<crate::cell_current::Result<Vec<_>>>()
            .expect("synthetic relative input waveforms");
        crate::cell_current::trace::synthetic_trace_for_test(
            case.id().clone(),
            context,
            hash('e'),
            input_voltages,
            output,
            curve(points),
            endpoints,
        )
        .expect("synthetic checked trace")
    }

    fn forged_emitted_inputs_with_extra_transition(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
    ) -> EmittedInputWaveforms {
        let emitted = crate::cell_current::deck::emitted_input_waveforms(
            inputs,
            profile,
            case,
            level as usize,
        )
        .expect("canonical synthetic emitted inputs");
        let event = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.id().event())
            .expect("synthetic case event");
        let origin_s = profile
            .event_grid(event.id())
            .expect("synthetic event grid")
            .nominal_event_origin_s();
        let mut inputs = Vec::with_capacity(emitted.inputs().len());
        for input in emitted.inputs() {
            if input.pin() != event.changed() {
                inputs.push(input.clone());
                continue;
            }
            let start_s = origin_s + 0.25 * NS;
            let middle_s = origin_s + 0.30 * NS;
            let end_s = origin_s + 0.35 * NS;
            let settled_v = input
                .curve_v()
                .value_at(start_s)
                .expect("synthetic canonical waveform covers extra transition");
            let excursion_v = if settled_v == 0.0 { 1.8 } else { 0.0 };
            let mut points = input.curve_v().points().to_vec();
            points.extend([
                Point::try_new(start_s, settled_v).unwrap(),
                Point::try_new(middle_s, excursion_v).unwrap(),
                Point::try_new(end_s, settled_v).unwrap(),
            ]);
            points.sort_by(|left, right| left.t_s().total_cmp(&right.t_s()));
            inputs.push(
                InputVoltage::try_new(
                    input.pin(),
                    Curve::new(points).expect("extra transition has strictly ordered times"),
                )
                .unwrap(),
            );
        }
        EmittedInputWaveforms::try_new(case.id().clone(), inputs)
            .expect("forged waveforms retain the event pins")
    }

    pub(crate) fn expected_output_for_case(case: &Case, points: &[(f64, f64)]) -> Curve {
        let event = crate::cell_current::catalogue()
            .into_iter()
            .find(|event| event.id() == case.id().event())
            .expect("synthetic case event");
        let before_v = bit_voltage(crate::cell_current::expected_output(&event, false).unwrap());
        let after_v = bit_voltage(crate::cell_current::expected_output(&event, true).unwrap());
        let output = match case.id().kind() {
            CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
                let mut values = points
                    .iter()
                    .map(|(time_s, _)| (*time_s, if *time_s < 0.0 { before_v } else { after_v }))
                    .collect::<Vec<_>>();
                // Keep the synthetic logic change at zero rather than
                // linearly smearing it across the complete pre-event window.
                values.push((-1.0e-15, before_v));
                values.push((0.0, after_v));
                values.sort_by(|left, right| left.0.total_cmp(&right.0));
                values.dedup_by(|left, right| left.0.to_bits() == right.0.to_bits());
                values
            }
            CaseKind::CalibrationInitialControl
            | CaseKind::HeldOutInitialControl
            | CaseKind::PilotInitialControl => points
                .iter()
                .map(|(time_s, _)| (*time_s, before_v))
                .collect::<Vec<_>>(),
            CaseKind::CalibrationFinalControl
            | CaseKind::HeldOutFinalControl
            | CaseKind::PilotFinalControl => points
                .iter()
                .map(|(time_s, _)| (*time_s, after_v))
                .collect::<Vec<_>>(),
        };
        curve(&output)
    }

    fn unsettled_output_for_case(case: &Case, points: &[(f64, f64)]) -> Curve {
        let event = crate::cell_current::catalogue()
            .into_iter()
            .find(|event| event.id() == case.id().event())
            .expect("synthetic case event");
        let before_v = bit_voltage(crate::cell_current::expected_output(&event, false).unwrap());
        let after_bit = crate::cell_current::expected_output(&event, true).unwrap();
        let (near_v, far_v) = match after_bit {
            crate::cell_current::Bit::Low => (0.1, 0.2),
            crate::cell_current::Bit::High => (1.6, 1.7),
        };
        let mut output = points
            .iter()
            .map(|(time_s, _)| {
                let value = if *time_s < 0.0 { before_v } else { near_v };
                (*time_s, value)
            })
            .collect::<Vec<_>>();
        output.push((-1.0e-15, before_v));
        output.push((0.0, near_v));
        output.push((1.9 * NS, near_v));
        output.push((2.0 * NS, far_v));
        output.sort_by(|left, right| left.0.total_cmp(&right.0));
        output.dedup_by(|left, right| left.0.to_bits() == right.0.to_bits());
        curve(&output)
    }

    fn bit_voltage(bit: crate::cell_current::Bit) -> f64 {
        match bit {
            crate::cell_current::Bit::Low => 0.0,
            crate::cell_current::Bit::High => 1.8,
        }
    }

    fn effective_settings(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> EffectiveSettingsEvidence {
        let level = profile.level(0).expect("level zero");
        let observed = ObservedSettings::try_new(
            25.0,
            Process::Typical,
            "tt".to_owned(),
            inputs.ngspice().compatibility_settings().to_vec(),
            level.integration_method(),
            level.maximum_timestep_s(),
            level.relative_tolerance(),
            level.absolute_tolerance_a(),
        )
        .expect("synthetic observed settings");
        EffectiveSettingsEvidence::try_new(inputs, profile, 0, observed, hash('f'), hash('a'))
            .expect("synthetic effective settings")
    }

    fn effective_settings_for_level(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level_number: u8,
    ) -> EffectiveSettingsEvidence {
        let level = profile
            .level(level_number as usize)
            .expect("synthetic profile level");
        let observed = ObservedSettings::try_new(
            25.0,
            Process::Typical,
            "tt".to_owned(),
            inputs.ngspice().compatibility_settings().to_vec(),
            level.integration_method(),
            level.maximum_timestep_s(),
            level.relative_tolerance(),
            level.absolute_tolerance_a(),
        )
        .expect("synthetic observed settings");
        EffectiveSettingsEvidence::try_new(
            inputs,
            profile,
            level_number,
            observed,
            hash('f'),
            hash('a'),
        )
        .expect("synthetic effective settings")
    }

    fn curve(points: &[(f64, f64)]) -> Curve {
        Curve::new(
            points
                .iter()
                .map(|(time_s, value)| Point::try_new(*time_s, *value).unwrap())
                .collect(),
        )
        .expect("synthetic ordered curve")
    }

    /// Four zero-separated triangular lobes with exact areas 1, 4, 4, and 1.
    /// Their cumulative absolute areas therefore first reach 10%, 50%, and
    /// 90% of the exact total (10 C) at offset -1/2, 0, and 1/2.
    fn timing_landmark_curve(offset_s: f64) -> Vec<(f64, f64)> {
        vec![
            (-2.0, 0.0),
            (offset_s - 0.75, 0.0),
            (offset_s - 0.625, 8.0),
            (offset_s - 0.5, 0.0),
            (offset_s - 0.25, 0.0),
            (offset_s - 0.125, 32.0),
            (offset_s, 0.0),
            (offset_s + 0.25, 0.0),
            (offset_s + 0.375, 32.0),
            (offset_s + 0.5, 0.0),
            (offset_s + 0.75, 0.0),
            (offset_s + 0.875, 8.0),
            (offset_s + 1.0, 0.0),
            (2.0, 0.0),
        ]
    }

    fn next_up(value: f64) -> f64 {
        assert!(value.is_finite() && value >= 0.0);
        f64::from_bits(value.to_bits() + 1)
    }

    fn hash(character: char) -> Sha256 {
        Sha256::try_new(character.to_string().repeat(64), "synthetic hash").unwrap()
    }

    fn deck_hash(index: usize) -> Sha256 {
        Sha256::try_new(format!("{index:064x}"), "synthetic deck hash").unwrap()
    }

    fn available(value: &Availability<f64>) -> f64 {
        match value {
            Availability::Value(value) => *value,
            Availability::Unavailable => panic!("synthetic metric was unexpectedly unavailable"),
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        // This is only accumulated floating-point evaluation error for small
        // synthetic curves; it is not a model or acceptance tolerance.
        let tolerance = 256.0 * f64::EPSILON * actual.abs().max(expected.abs()).max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected:.17e}, got {actual:.17e}, tolerance {tolerance:.17e}"
        );
    }
}
