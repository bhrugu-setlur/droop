use super::types::Sha256;
use super::{
    events, Bit, Case, CaseKind, Curve, Endpoints, Error, Event, InputVoltage, Pin, Point,
    ReferenceProfile, Result, RunContext, Trace, TraceProvenance, ValidatedControls, Window,
};
use sha2::{Digest, Sha256 as DigestSha256};

const TIME_ROUNDTRIP_ULPS: f64 = 16.0;
// Native ASCII timestamps are parsed back into f64 values; binary timestamps
// already retain those values. Both use the existing bounded ULP allowance.
// This cap keeps that
// allowance negligible beside the selected native maximum timestep even when
// an otherwise valid profile uses a very large absolute time origin.
const TIME_ROUNDTRIP_MAXIMUM_TIMESTEP_FRACTION: f64 = 1.0e-9;
const PARSED_RAW_COMPONENT_DIGEST_DOMAIN: &[u8] =
    b"powerscope.cell_current.parsed_raw_proof.components";
const PARSED_RAW_COMPONENT_DIGEST_VERSION: u32 = 1;

/// The observed raw-time part of R2's composite maximum-timestep proof.  It
/// records what the strict native trace actually retained; the renderer and
/// checked source closure supply the other two source-bound parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NativeMaximumStepObservation {
    observed_maximum_gap_s: f64,
}

impl NativeMaximumStepObservation {
    pub(crate) fn observed_maximum_gap_s(&self) -> f64 {
        self.observed_maximum_gap_s
    }
}

/// Check every retained native timestamp against the requested transient
/// cap.  The only allowance is the bounded ASCII timestamp round trip already
/// used by the trace reader; this is not a numerical-model tolerance.
pub(crate) fn native_maximum_step_observation(
    native_times_s: &[f64],
    maximum_timestep_s: f64,
) -> Result<NativeMaximumStepObservation> {
    if native_times_s.len() < 2 || !maximum_timestep_s.is_finite() || maximum_timestep_s <= 0.0 {
        return Err(Error::trace(
            "NATIVE_TIME_AXIS_INVALID: maximum-step proof requires at least two finite samples and a positive cap",
        ));
    }

    let mut observed_maximum_gap_s: f64 = 0.0;
    for pair in native_times_s.windows(2) {
        let previous_s = pair[0];
        let next_s = pair[1];
        if !previous_s.is_finite() || !next_s.is_finite() {
            return Err(Error::trace(
                "NATIVE_TIME_AXIS_INVALID: raw trace timestamps must be finite",
            ));
        }
        let gap_s = next_s - previous_s;
        if gap_s == 0.0 {
            return Err(Error::trace(
                "REPEATED_NATIVE_TIME: raw trace contains a repeated native timestamp",
            ));
        }
        if !gap_s.is_finite() || gap_s < 0.0 {
            return Err(Error::trace(
                "NATIVE_TIME_AXIS_INVALID: raw trace timestamps must be strictly increasing",
            ));
        }
        if gap_s > maximum_timestep_s
            && !gap_within_roundoff(previous_s, next_s, maximum_timestep_s)
        {
            return Err(Error::trace(
                "MAXIMUM_STEP_GAP_EXCEEDED: raw trace time gap exceeds the requested maximum timestep",
            ));
        }
        observed_maximum_gap_s = observed_maximum_gap_s.max(gap_s);
    }
    Ok(NativeMaximumStepObservation {
        observed_maximum_gap_s,
    })
}

/// Opaque evidence that strict raw parsing and all trace semantic checks have
/// completed for one canonical invocation.  Only this module can construct
/// it; `types` can only verify its context/raw and exact-component bindings.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ParsedRawProof {
    raw_sha256: Sha256,
    source_sha256: Sha256,
    profile_sha256: Sha256,
    tool_sha256: Sha256,
    deck_sha256: Sha256,
    case_id: super::CaseId,
    level: u8,
    component_sha256: Sha256,
    alignment_origin_s: f64,
}

impl ParsedRawProof {
    #[allow(clippy::too_many_arguments)]
    fn after_checked_parse(
        context: &RunContext,
        raw_sha256: &Sha256,
        case_id: &super::CaseId,
        input_voltages: &[InputVoltage],
        output_voltage_v: &Curve,
        supply_current_a: &Curve,
        endpoints: Endpoints,
        alignment_origin_s: f64,
    ) -> Result<Self> {
        if !alignment_origin_s.is_finite() {
            return Err(Error::trace("parsed alignment origin is not finite"));
        }
        Ok(Self {
            alignment_origin_s,
            raw_sha256: raw_sha256.clone(),
            source_sha256: context.source_sha256().clone(),
            profile_sha256: context.profile_sha256().clone(),
            tool_sha256: context.tool_sha256().clone(),
            deck_sha256: context.deck_sha256().clone(),
            case_id: context.case_id().clone(),
            level: context.level(),
            component_sha256: parsed_trace_component_sha256(
                case_id,
                input_voltages,
                output_voltage_v,
                supply_current_a,
                endpoints,
            )?,
        })
    }

    pub(crate) fn matches_context_and_raw(
        &self,
        context: &RunContext,
        raw_sha256: &Sha256,
    ) -> bool {
        self.raw_sha256 == *raw_sha256
            && self.source_sha256 == *context.source_sha256()
            && self.profile_sha256 == *context.profile_sha256()
            && self.tool_sha256 == *context.tool_sha256()
            && self.deck_sha256 == *context.deck_sha256()
            && self.case_id == *context.case_id()
            && self.level == context.level()
    }

    pub(crate) fn matches_trace_components(
        &self,
        case_id: &super::CaseId,
        input_voltages: &[InputVoltage],
        output_voltage_v: &Curve,
        supply_current_a: &Curve,
        endpoints: Endpoints,
    ) -> Result<bool> {
        Ok(self.component_sha256
            == parsed_trace_component_sha256(
                case_id,
                input_voltages,
                output_voltage_v,
                supply_current_a,
                endpoints,
            )?)
    }

    pub(crate) fn alignment_origin_s(&self) -> f64 {
        self.alignment_origin_s
    }

    pub(crate) fn component_sha256(&self) -> &Sha256 {
        &self.component_sha256
    }
}

fn parsed_trace_component_sha256(
    case_id: &super::CaseId,
    input_voltages: &[InputVoltage],
    output_voltage_v: &Curve,
    supply_current_a: &Curve,
    endpoints: Endpoints,
) -> Result<Sha256> {
    let mut digest = DigestSha256::new();
    digest.update(PARSED_RAW_COMPONENT_DIGEST_DOMAIN);
    digest.update(PARSED_RAW_COMPONENT_DIGEST_VERSION.to_be_bytes());

    digest_component_tag(&mut digest, b"case");
    digest.update(case_id.event().get().to_be_bytes());
    digest.update([case_kind_tag(case_id.kind())]);
    digest.update([case_id.slew_index()]);
    digest.update([case_id.load_index()]);

    digest_component_tag(&mut digest, b"inputs");
    digest_collection_length(&mut digest, input_voltages.len(), "trace input voltages")?;
    for input in input_voltages {
        digest_component_tag(&mut digest, b"input_pin");
        digest_bytes(&mut digest, input.pin().as_str().as_bytes())?;
        digest_curve(&mut digest, b"input_curve", input.curve_v())?;
    }
    digest_curve(&mut digest, b"output_voltage", output_voltage_v)?;
    digest_curve(&mut digest, b"supply_current", supply_current_a)?;

    digest_component_tag(&mut digest, b"endpoints");
    digest.update(endpoints.initial_a().to_bits().to_be_bytes());
    digest.update(endpoints.final_a().to_bits().to_be_bytes());

    Sha256::try_new(
        format!("{:x}", digest.finalize()),
        "parsed raw trace component sha256",
    )
}

fn digest_curve(digest: &mut DigestSha256, name: &[u8], curve: &Curve) -> Result<()> {
    digest_component_tag(digest, name);
    digest_collection_length(digest, curve.points().len(), "trace curve points")?;
    for point in curve.points() {
        digest.update(point.t_s().to_bits().to_be_bytes());
        digest.update(point.value().to_bits().to_be_bytes());
    }
    Ok(())
}

fn digest_component_tag(digest: &mut DigestSha256, tag: &[u8]) {
    digest.update(
        u32::try_from(tag.len())
            .expect("fixed digest tags fit u32")
            .to_be_bytes(),
    );
    digest.update(tag);
}

fn digest_bytes(digest: &mut DigestSha256, bytes: &[u8]) -> Result<()> {
    digest_collection_length(digest, bytes.len(), "parsed raw component bytes")?;
    digest.update(bytes);
    Ok(())
}

fn digest_collection_length(digest: &mut DigestSha256, length: usize, field: &str) -> Result<()> {
    let length = u64::try_from(length)
        .map_err(|_| Error::trace(format!("{field} length does not fit u64")))?;
    digest.update(length.to_be_bytes());
    Ok(())
}

fn case_kind_tag(kind: CaseKind) -> u8 {
    match kind {
        CaseKind::Calibration => 0,
        CaseKind::HeldOut => 1,
        CaseKind::CalibrationInitialControl => 2,
        CaseKind::CalibrationFinalControl => 3,
        CaseKind::HeldOutInitialControl => 4,
        CaseKind::HeldOutFinalControl => 5,
        CaseKind::Pilot => 6,
        CaseKind::PilotInitialControl => 7,
        CaseKind::PilotFinalControl => 8,
    }
}

/// Explicit test-only constructor for synthetic metric fixtures.  Production
/// traces can only be created by `parse_trace`; this helper is absent from
/// non-test builds and still requires a canonical invocation-backed context.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn synthetic_trace_for_test(
    case_id: super::CaseId,
    context: RunContext,
    raw_sha256: Sha256,
    input_voltages: Vec<InputVoltage>,
    output_voltage_v: Curve,
    supply_current_a: Curve,
    endpoints: Endpoints,
) -> Result<Trace> {
    let proof = ParsedRawProof::after_checked_parse(
        &context,
        &raw_sha256,
        &case_id,
        &input_voltages,
        &output_voltage_v,
        &supply_current_a,
        endpoints,
        context.nominal_event_origin_s(),
    )?;
    Trace::from_parsed_raw(
        case_id,
        TraceProvenance::from_parsed_raw(context, raw_sha256, proof, None)?,
        input_voltages,
        output_voltage_v,
        supply_current_a,
        endpoints,
    )
}

/// Explicit test-only forged trace used to prove reference promotion rejects
/// caller-provided contexts, waveforms, and raw hashes without both opaque
/// production capabilities.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn synthetic_unproven_trace_for_test(
    case_id: super::CaseId,
    context: RunContext,
    raw_sha256: Sha256,
    input_voltages: Vec<InputVoltage>,
    output_voltage_v: Curve,
    supply_current_a: Curve,
    endpoints: Endpoints,
) -> Result<Trace> {
    Trace::unproven_for_test(
        case_id,
        TraceProvenance::unproven_for_test(context, raw_sha256),
        input_voltages,
        output_voltage_v,
        supply_current_a,
        endpoints,
    )
}

pub fn parse_trace(
    raw: &[u8],
    case: &Case,
    profile: &ReferenceProfile,
    context: &RunContext,
) -> Result<Trace> {
    parse_trace_classified(raw, case, profile, context, &mut false)
}

// Only completed waveform numerical checks are recoverable. Structural parsing,
// source provenance, alignment, coverage and timestep failures stay fatal.
pub(crate) fn parse_trace_classified(
    raw: &[u8],
    case: &Case,
    profile: &ReferenceProfile,
    context: &RunContext,
    numerical_failure: &mut bool,
) -> Result<Trace> {
    *numerical_failure = false;
    let grid = validate_context(case, profile, context)?;
    let event = events::catalogue()
        .into_iter()
        .find(|event| event.id() == case.id().event())
        .ok_or_else(|| Error::trace("case event is absent from the canonical Task 2 catalogue"))?;
    let expected_vectors = expected_vectors(&event);
    let parse_raw = if profile.binary_native_raw() {
        parse_binary_raw
    } else {
        parse_ascii_raw
    };
    let parsed = parse_raw(
        raw,
        &expected_vectors,
        profile.trace_limits(),
        &profile.ngspice_command_header(),
    )?;
    let maximum_timestep_s = profile
        .level(context.level() as usize)?
        .maximum_timestep_s();
    let native_maximum_step_observation = validate_retained_native_times(
        &parsed.times_s,
        context,
        grid.nominal_event_origin_s() + grid.analysis_window().start_s(),
        grid.nominal_event_origin_s() + grid.analysis_window().end_s(),
        maximum_timestep_s,
    )?;
    let event_inputs = event.before();
    validate_emitted_inputs(
        &parsed.times_s,
        &parsed.columns[3..],
        &event,
        context,
        profile,
    )?;
    let changed_input_index = event_inputs
        .iter()
        .position(|(pin, _)| *pin == event.changed())
        .expect("canonical events include their changed pin");
    let origin_s = match case.id().kind() {
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
            let crossing_s = measurement_crossing_s(
                &parsed.times_s,
                &parsed.columns[3 + changed_input_index],
                event.edge(),
                context.nominal_event_origin_s(),
                maximum_timestep_s,
            )?;
            let delta_s = (crossing_s - context.nominal_event_origin_s()).abs();
            if delta_s > maximum_timestep_s {
                return Err(Error::trace(
                    "observed input 50% crossing does not match the declared deck origin",
                ));
            }
            crossing_s
        }
        CaseKind::CalibrationInitialControl
        | CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::PilotInitialControl
        | CaseKind::PilotFinalControl => context.nominal_event_origin_s(),
    };
    let shifted_times_s = parsed
        .times_s
        .iter()
        .map(|time_s| align_time_s(*time_s, origin_s, grid.analysis_window()))
        .collect::<Result<Vec<_>>>()?;
    let supply_current_a = curve_from_columns(&shifted_times_s, &parsed.columns[1], true)?;
    let output_voltage_v = curve_from_columns(&shifted_times_s, &parsed.columns[2], false)?;
    let input_voltages = event_inputs
        .iter()
        .enumerate()
        .map(|(index, (pin, _))| {
            InputVoltage::try_new(
                *pin,
                curve_from_columns(&shifted_times_s, &parsed.columns[3 + index], false)?,
            )
        })
        .collect::<Result<Vec<_>>>()?;

    ensure_coverage(&supply_current_a, grid.analysis_window(), "supply current")?;
    ensure_coverage(&output_voltage_v, grid.analysis_window(), "output voltage")?;
    for input in &input_voltages {
        ensure_coverage(input.curve_v(), grid.analysis_window(), "input voltage")?;
    }
    let preparation_after = matches!(
        case.id().kind(),
        CaseKind::CalibrationFinalControl
            | CaseKind::HeldOutFinalControl
            | CaseKind::PilotFinalControl
    );
    validate_inputs_at_window(
        &input_voltages,
        &event,
        grid.preparation_settling_window(),
        preparation_after,
        profile,
    )?;
    validate_settling(
        &supply_current_a,
        &output_voltage_v,
        grid.preparation_settling_window(),
        events::expected_output(&event, preparation_after)?,
        profile,
    )
    .map_err(|error| {
        *numerical_failure = true;
        error
    })?;
    let endpoints = match case.id().kind() {
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
            validate_inputs_at_window(
                &input_voltages,
                &event,
                profile.final_control_recipe().settling_window(),
                true,
                profile,
            )?;
            let initial_a = validate_settling(
                &supply_current_a,
                &output_voltage_v,
                profile.initial_control_recipe().settling_window(),
                events::expected_output(&event, false)?,
                profile,
            )
            .map_err(|error| {
                *numerical_failure = true;
                error
            })?;
            let final_a = validate_settling(
                &supply_current_a,
                &output_voltage_v,
                profile.final_control_recipe().settling_window(),
                events::expected_output(&event, true)?,
                profile,
            )
            .map_err(|error| {
                *numerical_failure = true;
                error
            })?;
            Endpoints::try_new(initial_a, final_a)?
        }
        CaseKind::CalibrationInitialControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::PilotInitialControl => {
            let recipe = profile.initial_control_recipe();
            if !recipe.require_fixed_inputs() {
                return Err(Error::trace(
                    "static control recipe does not require fixed measured inputs",
                ));
            }
            validate_inputs_at_window(
                &input_voltages,
                &event,
                grid.analysis_window(),
                false,
                profile,
            )?;
            let endpoint_a = validate_settling(
                &supply_current_a,
                &output_voltage_v,
                recipe.settling_window(),
                events::expected_output(&event, false)?,
                profile,
            )
            .map_err(|error| {
                *numerical_failure = true;
                error
            })?;
            Endpoints::try_new(endpoint_a, endpoint_a)?
        }
        CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::PilotFinalControl => {
            let recipe = profile.final_control_recipe();
            if !recipe.require_fixed_inputs() {
                return Err(Error::trace(
                    "static control recipe does not require fixed measured inputs",
                ));
            }
            validate_inputs_at_window(
                &input_voltages,
                &event,
                grid.analysis_window(),
                true,
                profile,
            )?;
            let endpoint_a = validate_settling(
                &supply_current_a,
                &output_voltage_v,
                recipe.settling_window(),
                events::expected_output(&event, true)?,
                profile,
            )
            .map_err(|error| {
                *numerical_failure = true;
                error
            })?;
            Endpoints::try_new(endpoint_a, endpoint_a)?
        }
    };
    let raw_sha256 = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(raw)),
        "trace raw sha256",
    )?;
    let parsed_raw_proof = ParsedRawProof::after_checked_parse(
        context,
        &raw_sha256,
        case.id(),
        &input_voltages,
        &output_voltage_v,
        &supply_current_a,
        endpoints,
        origin_s,
    )?;
    Trace::from_parsed_raw(
        case.id().clone(),
        TraceProvenance::from_parsed_raw(
            context.clone(),
            raw_sha256,
            parsed_raw_proof,
            Some(native_maximum_step_observation),
        )?,
        input_voltages,
        output_voltage_v,
        supply_current_a,
        endpoints,
    )
}

pub fn check_controls(
    reference: &Trace,
    initial: &Trace,
    final_control: &Trace,
    profile: &ReferenceProfile,
) -> Result<ValidatedControls> {
    let reference_id = reference.case_id();
    let initial_id = initial.case_id();
    let final_id = final_control.case_id();
    let expected_initial_kind = match reference_id.kind() {
        CaseKind::Calibration => CaseKind::CalibrationInitialControl,
        CaseKind::HeldOut => CaseKind::HeldOutInitialControl,
        CaseKind::Pilot => CaseKind::PilotInitialControl,
        _ => {
            return Err(Error::trace(
                "control validation requires an event reference trace",
            ))
        }
    };
    let expected_final_kind = match reference_id.kind() {
        CaseKind::Calibration => CaseKind::CalibrationFinalControl,
        CaseKind::HeldOut => CaseKind::HeldOutFinalControl,
        CaseKind::Pilot => CaseKind::PilotFinalControl,
        _ => unreachable!("event reference kind was checked"),
    };
    if initial_id.kind() != expected_initial_kind || final_id.kind() != expected_final_kind {
        return Err(Error::trace(
            "control trace kinds do not match the reference phase",
        ));
    }
    for candidate in [initial_id, final_id] {
        if candidate.event() != reference_id.event()
            || candidate.slew_index() != reference_id.slew_index()
            || candidate.load_index() != reference_id.load_index()
        {
            return Err(Error::trace(
                "control trace axis/id does not match the reference trace",
            ));
        }
    }
    let reference_context = reference.provenance().context();
    for control in [initial, final_control] {
        let control_context = control.provenance().context();
        if control_context.source_sha256() != reference_context.source_sha256()
            || control_context.tool_sha256() != reference_context.tool_sha256()
        {
            return Err(Error::trace(
                "control source/tool identity does not match the reference trace",
            ));
        }
    }
    let level = verify_trace_context(reference, profile)?;
    if verify_trace_context(initial, profile)? != level
        || verify_trace_context(final_control, profile)? != level
    {
        return Err(Error::trace(
            "control trace level does not match the reference level",
        ));
    }
    let settings = profile.level(level as usize)?;
    require_agreement(
        reference.endpoints().initial_a(),
        initial.endpoints().initial_a(),
        settings.control_agreement_current_a(),
        "initial control current",
    )?;
    require_agreement(
        reference.endpoints().final_a(),
        final_control.endpoints().final_a(),
        settings.control_agreement_current_a(),
        "final control current",
    )?;
    require_agreement(
        time_weighted_mean(
            reference.output_voltage_v(),
            profile.initial_control_recipe().settling_window(),
        )?,
        time_weighted_mean(
            initial.output_voltage_v(),
            profile.initial_control_recipe().settling_window(),
        )?,
        settings.control_agreement_voltage_v(),
        "initial control output voltage",
    )?;
    require_agreement(
        time_weighted_mean(
            reference.output_voltage_v(),
            profile.final_control_recipe().settling_window(),
        )?,
        time_weighted_mean(
            final_control.output_voltage_v(),
            profile.final_control_recipe().settling_window(),
        )?,
        settings.control_agreement_voltage_v(),
        "final control output voltage",
    )?;
    Ok(ValidatedControls::new(
        reference.clone(),
        initial.clone(),
        final_control.clone(),
    ))
}

/// Recheck the semantic facts that a parsed trace must retain before another
/// module can promote it to a reference.  Raw ASCII grammar and native-sample
/// retention stay owned by `parse_trace`; this boundary prevents a
/// crate-private constructed `Trace` from bypassing input truth, settling, or
/// stored endpoint validation.
pub(crate) fn validate_reference_trace(trace: &Trace, profile: &ReferenceProfile) -> Result<()> {
    let context = trace.provenance().context();
    if !trace.provenance().has_parsed_raw_proof() {
        return Err(Error::trace(
            "reference trace is missing its parsed raw proof",
        ));
    }
    let grid = profile.event_grid(trace.case_id().event())?;
    verify_trace_context(trace, profile)?;
    let event = events::catalogue()
        .into_iter()
        .find(|event| event.id() == trace.case_id().event())
        .ok_or_else(|| Error::trace("trace event is absent from the canonical Task 2 catalogue"))?;

    ensure_coverage(
        trace.supply_current_a(),
        grid.analysis_window(),
        "reference supply current",
    )?;
    ensure_coverage(
        trace.output_voltage_v(),
        grid.analysis_window(),
        "reference output voltage",
    )?;
    validate_trace_input_provenance(trace, &event, context, profile)?;

    let preparation_after = matches!(
        trace.case_id().kind(),
        CaseKind::CalibrationFinalControl
            | CaseKind::HeldOutFinalControl
            | CaseKind::PilotFinalControl
    );
    validate_inputs_at_window(
        trace.input_voltages(),
        &event,
        grid.preparation_settling_window(),
        preparation_after,
        profile,
    )?;
    validate_settling(
        trace.supply_current_a(),
        trace.output_voltage_v(),
        grid.preparation_settling_window(),
        events::expected_output(&event, preparation_after)?,
        profile,
    )?;

    let expected_endpoints = match trace.case_id().kind() {
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
            validate_inputs_at_window(
                trace.input_voltages(),
                &event,
                profile.final_control_recipe().settling_window(),
                true,
                profile,
            )?;
            Endpoints::try_new(
                validate_settling(
                    trace.supply_current_a(),
                    trace.output_voltage_v(),
                    profile.initial_control_recipe().settling_window(),
                    events::expected_output(&event, false)?,
                    profile,
                )?,
                validate_settling(
                    trace.supply_current_a(),
                    trace.output_voltage_v(),
                    profile.final_control_recipe().settling_window(),
                    events::expected_output(&event, true)?,
                    profile,
                )?,
            )?
        }
        CaseKind::CalibrationInitialControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::PilotInitialControl => {
            let recipe = profile.initial_control_recipe();
            if !recipe.require_fixed_inputs() {
                return Err(Error::trace(
                    "static control recipe does not require fixed measured inputs",
                ));
            }
            validate_inputs_at_window(
                trace.input_voltages(),
                &event,
                grid.analysis_window(),
                false,
                profile,
            )?;
            let endpoint_a = validate_settling(
                trace.supply_current_a(),
                trace.output_voltage_v(),
                recipe.settling_window(),
                events::expected_output(&event, false)?,
                profile,
            )?;
            Endpoints::try_new(endpoint_a, endpoint_a)?
        }
        CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::PilotFinalControl => {
            let recipe = profile.final_control_recipe();
            if !recipe.require_fixed_inputs() {
                return Err(Error::trace(
                    "static control recipe does not require fixed measured inputs",
                ));
            }
            validate_inputs_at_window(
                trace.input_voltages(),
                &event,
                grid.analysis_window(),
                true,
                profile,
            )?;
            let endpoint_a = validate_settling(
                trace.supply_current_a(),
                trace.output_voltage_v(),
                recipe.settling_window(),
                events::expected_output(&event, true)?,
                profile,
            )?;
            Endpoints::try_new(endpoint_a, endpoint_a)?
        }
    };
    if trace.endpoints() != expected_endpoints {
        return Err(Error::trace(
            "trace endpoint currents do not match its validated settling windows",
        ));
    }
    Ok(())
}

fn validate_trace_input_provenance(
    trace: &Trace,
    event: &Event,
    context: &RunContext,
    profile: &ReferenceProfile,
) -> Result<()> {
    if trace.input_voltages().len() != event.before().len()
        || context.emitted_inputs().inputs().len() != event.before().len()
    {
        return Err(Error::trace(
            "reference trace inputs do not match the event input count",
        ));
    }
    let origin_s = trace.provenance().alignment_origin_s().ok_or_else(|| {
        Error::trace("reference input provenance is missing its parsed alignment origin")
    })?;
    let tolerance_v = profile.signal_floors().noise_voltage_v();
    for (pin, _) in event.before() {
        let observed = trace
            .input_voltages()
            .iter()
            .find(|input| input.pin() == *pin)
            .ok_or_else(|| Error::trace("reference trace is missing an event input"))?;
        let emitted = context
            .emitted_inputs()
            .inputs()
            .iter()
            .find(|input| input.pin() == *pin)
            .ok_or_else(|| Error::trace("run context is missing an emitted event input"))?;
        ensure_coverage(
            observed.curve_v(),
            profile.event_grid(event.id())?.analysis_window(),
            "reference input voltage",
        )?;
        // Compare on the same measured time axis used by the parser. Adding
        // the nominal origin back can move an otherwise valid boundary sample
        // outside its source when the observed crossing differs by one ULP.
        let window = profile.event_grid(event.id())?.analysis_window();
        let aligned_emitted = Curve::new(
            emitted
                .curve_v()
                .points()
                .iter()
                .map(|point| {
                    Point::try_new(align_time_s(point.t_s(), origin_s, window)?, point.value())
                })
                .collect::<Result<Vec<_>>>()?,
        )?;
        for point in observed.curve_v().points() {
            let aligned_s = align_time_s(point.t_s(), 0.0, window)?;
            let expected_v = aligned_emitted.value_at(aligned_s).map_err(|_| {
                Error::trace("reference input sample lies outside its emitted source waveform")
            })?;
            if (point.value() - expected_v).abs() > tolerance_v {
                return Err(Error::trace(
                    "reference input sample does not match its emitted source waveform",
                ));
            }
        }
    }
    Ok(())
}

#[derive(Debug)]
struct ParsedRaw {
    times_s: Vec<f64>,
    columns: Vec<Vec<f64>>,
}

fn validate_context<'a>(
    case: &Case,
    profile: &'a ReferenceProfile,
    context: &RunContext,
) -> Result<&'a super::EventGrid> {
    validate_canonical_invocation(context, case.id(), profile)?;
    if context.case_id() != case.id() {
        return Err(Error::trace(
            "run context case id does not match the trace case",
        ));
    }
    if !context
        .canonical_invocation()
        .is_some_and(|invocation| invocation.matches_case_coordinates(case))
    {
        return Err(Error::trace(
            "run context slew/load coordinates do not match the trace case",
        ));
    }
    if context.profile_sha256() != profile.profile_sha256() {
        return Err(Error::trace(
            "run context profile hash does not match the profile",
        ));
    }
    if context.source_sha256() != profile.input_manifest_sha256() {
        return Err(Error::trace(
            "run context source hash does not match the profile input identity",
        ));
    }
    let grid = profile.event_grid(case.id().event())?;
    if context.nominal_event_origin_s().to_bits() != grid.nominal_event_origin_s().to_bits() {
        return Err(Error::trace(
            "run context nominal event origin does not match the profile event grid",
        ));
    }
    profile.level(context.level() as usize)?;
    Ok(grid)
}

fn verify_trace_context(trace: &Trace, profile: &ReferenceProfile) -> Result<u8> {
    let context = trace.provenance().context();
    validate_canonical_invocation(context, trace.case_id(), profile)?;
    if context.profile_sha256() != profile.profile_sha256() {
        return Err(Error::trace(
            "trace profile hash does not match the profile",
        ));
    }
    if context.source_sha256() != profile.input_manifest_sha256() {
        return Err(Error::trace(
            "trace source hash does not match the profile input identity",
        ));
    }
    if context.case_id() != trace.case_id() {
        return Err(Error::trace("trace case id does not match its provenance"));
    }
    let grid = profile.event_grid(trace.case_id().event())?;
    if context.nominal_event_origin_s().to_bits() != grid.nominal_event_origin_s().to_bits() {
        return Err(Error::trace(
            "trace origin does not match the profile event grid",
        ));
    }
    profile.level(context.level() as usize)?;
    Ok(context.level())
}

/// Recheck the opaque deck proof before either parsing or refinement accepts a
/// context.  This is intentionally redundant with `RunContext` construction:
/// it makes later promotion fail closed if a future crate-internal change ever
/// substitutes caller-provided deck/input claims.
fn validate_canonical_invocation(
    context: &RunContext,
    case_id: &super::CaseId,
    profile: &ReferenceProfile,
) -> Result<()> {
    let invocation = context.canonical_invocation().ok_or_else(|| {
        Error::trace("run context is missing the canonical deck/invocation proof")
    })?;
    if invocation.case_id() != case_id
        || invocation.case_id() != context.case_id()
        || invocation.level() != context.level()
        || invocation.source_sha256() != context.source_sha256()
        || invocation.profile_sha256() != context.profile_sha256()
        || invocation.tool_sha256() != context.tool_sha256()
        || invocation.deck_sha256() != context.deck_sha256()
        || invocation.emitted_inputs() != context.emitted_inputs()
        || invocation.nominal_event_origin_s().to_bits()
            != context.nominal_event_origin_s().to_bits()
    {
        return Err(Error::trace(
            "run context no longer matches its canonical deck/invocation proof",
        ));
    }
    if invocation.profile_sha256() != profile.profile_sha256()
        || invocation.source_sha256() != profile.input_manifest_sha256()
    {
        return Err(Error::trace(
            "canonical deck/invocation proof does not match the reference profile identity",
        ));
    }
    Ok(())
}

fn expected_vectors(event: &Event) -> Vec<(String, &'static str)> {
    let mut vectors = vec![
        ("time".into(), "time"),
        ("i(v_vpwr)".into(), "current"),
        ("v(out)".into(), "voltage"),
    ];
    vectors.extend(event.before().iter().map(|(pin, _)| {
        (
            format!("v({})", pin.as_str().to_ascii_lowercase()),
            "voltage",
        )
    }));
    vectors
}

fn parse_ascii_raw(
    raw: &[u8],
    expected_vectors: &[(String, &'static str)],
    limits: super::TraceLimits,
    expected_command: &str,
) -> Result<ParsedRaw> {
    if raw.len() > limits.raw_byte_cap() {
        return Err(Error::trace("raw trace exceeds the configured byte cap"));
    }
    if raw
        .iter()
        .any(|byte| !matches!(*byte, b'\t' | b'\n' | b' '..=b'~'))
    {
        return Err(Error::trace("raw trace is not strict native ASCII text"));
    }
    if !raw.ends_with(b"\n") {
        return Err(Error::trace(
            "raw trace does not end with the native ASCII writer newline",
        ));
    }
    let text = std::str::from_utf8(raw).map_err(|_| Error::trace("raw trace is not UTF-8"))?;
    let mut lines = text.lines();
    let (variable_count, point_count) =
        parse_raw_header(&mut lines, expected_vectors, limits, expected_command)?;
    required_exact_line(&mut lines, "Values:")?;
    let mut columns = (0..variable_count)
        .map(|_| Vec::with_capacity(point_count))
        .collect::<Vec<_>>();
    for expected_index in 0..point_count {
        let line = next_line(&mut lines, "raw trace point")?;
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if fields.len() != 2
            || parse_decimal_usize(fields[0], "raw trace point index")? != expected_index
        {
            return Err(Error::trace("raw trace point indices are not contiguous"));
        }
        columns[0].push(parse_ascii_f64(fields[1], "raw trace time")?);
        for column in columns.iter_mut().skip(1) {
            let value_line = next_line(&mut lines, "raw trace vector value")?;
            let fields = value_line.split_ascii_whitespace().collect::<Vec<_>>();
            if fields.len() != 1 {
                return Err(Error::trace("raw trace vector values must have one number"));
            }
            column.push(parse_ascii_f64(fields[0], "raw trace vector value")?);
        }
        required_exact_line(&mut lines, "")?;
    }
    if lines.next().is_some() {
        return Err(Error::trace(
            "raw trace has trailing plot, binary, or data content",
        ));
    }
    finish_raw_columns(columns)
}

/// The pinned native executable writes real IEEE-754 doubles in sample-major,
/// little-endian order. The exact profile selects this grammar; never infer it
/// from untrusted bytes or accept another encoding as a fallback.
fn parse_binary_raw(
    raw: &[u8],
    expected_vectors: &[(String, &'static str)],
    limits: super::TraceLimits,
    expected_command: &str,
) -> Result<ParsedRaw> {
    if raw.len() > limits.raw_byte_cap() {
        return Err(Error::trace("raw trace exceeds the configured byte cap"));
    }
    const MARKER: &[u8] = b"\nBinary:\n";
    // Bound the header search before parsing counts or allocating columns.
    let header_end = raw[..raw.len().min(16 * 1024)]
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or_else(|| Error::trace("binary raw trace lacks its bounded native header"))?
        + 1;
    let header = &raw[..header_end];
    if header
        .iter()
        .any(|byte| !matches!(*byte, b'\t' | b'\n' | b' '..=b'~'))
    {
        return Err(Error::trace(
            "binary raw header is not strict native ASCII text",
        ));
    }
    let text =
        std::str::from_utf8(header).map_err(|_| Error::trace("invalid binary raw header"))?;
    let mut lines = text.lines();
    let (variable_count, point_count) =
        parse_raw_header(&mut lines, expected_vectors, limits, expected_command)?;
    if lines.next().is_some() {
        return Err(Error::trace("binary raw header has extra content"));
    }
    let payload = &raw[header_end + MARKER.len() - 1..];
    let expected_len = point_count
        .checked_mul(variable_count)
        .and_then(|n| n.checked_mul(8))
        .ok_or_else(|| Error::trace("binary raw dimensions overflow"))?;
    if payload.len() != expected_len {
        return Err(Error::trace(
            "binary raw payload has truncated or trailing content",
        ));
    }
    let mut columns = (0..variable_count)
        .map(|_| Vec::with_capacity(point_count))
        .collect::<Vec<_>>();
    for row in payload.chunks_exact(variable_count * 8) {
        for (column, bytes) in columns.iter_mut().zip(row.chunks_exact(8)) {
            let value = f64::from_le_bytes(bytes.try_into().expect("eight-byte binary value"));
            if !value.is_finite() {
                return Err(Error::trace("binary raw value is not finite"));
            }
            column.push(value);
        }
    }
    finish_raw_columns(columns)
}

fn parse_raw_header(
    lines: &mut std::str::Lines<'_>,
    expected_vectors: &[(String, &'static str)],
    limits: super::TraceLimits,
    expected_command: &str,
) -> Result<(usize, usize)> {
    required_header_value(lines, "Title: ")?;
    required_header_value(lines, "Date: ")?;
    if required_header_value(lines, "Command: ")? != expected_command {
        return Err(Error::trace(
            "raw trace command header does not match the validated ngspice generator",
        ));
    }
    required_exact_line(lines, "Plotname: Transient Analysis")?;
    required_exact_line(lines, "Flags: real")?;
    let variable_count = required_header_usize(lines, "No. Variables: ")?;
    if variable_count != expected_vectors.len() {
        return Err(Error::trace("raw trace has the wrong vector count"));
    }
    let point_count = required_header_usize(lines, "No. Points: ")?;
    if point_count < 2 || point_count > limits.maximum_samples() {
        return Err(Error::trace(
            "raw trace point count is outside its configured bound",
        ));
    }
    required_exact_line(lines, "Variables:")?;
    for (index, (expected_name, expected_type)) in expected_vectors.iter().enumerate() {
        let line = next_line(lines, "raw trace variable")?;
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if fields.len() != 3
            || parse_decimal_usize(fields[0], "raw trace variable index")? != index
            || fields[1] != expected_name
            || fields[2] != *expected_type
        {
            return Err(Error::trace(
                "raw trace vectors do not match the expected names/types",
            ));
        }
    }
    Ok((variable_count, point_count))
}

fn finish_raw_columns(columns: Vec<Vec<f64>>) -> Result<ParsedRaw> {
    for pair in columns[0].windows(2) {
        if pair[0] == pair[1] {
            return Err(Error::trace(
                "REPEATED_NATIVE_TIME: raw trace contains a repeated native timestamp",
            ));
        }
        if pair[0] > pair[1] {
            return Err(Error::trace("raw trace times must be strictly increasing"));
        }
    }
    let times_s = columns[0].clone();
    Ok(ParsedRaw { times_s, columns })
}

fn required_header_value<'a>(lines: &mut std::str::Lines<'a>, prefix: &str) -> Result<&'a str> {
    let line = next_line(lines, prefix)?;
    let value = line
        .strip_prefix(prefix)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Error::trace(format!("raw trace requires {prefix}")))?;
    Ok(value)
}

fn required_header_usize(lines: &mut std::str::Lines<'_>, prefix: &str) -> Result<usize> {
    let value = required_header_value(lines, prefix)?;
    parse_decimal_usize(value, prefix)
}

fn required_exact_line(lines: &mut std::str::Lines<'_>, expected: &str) -> Result<()> {
    if next_line(lines, expected)? == expected {
        Ok(())
    } else {
        Err(Error::trace(format!("raw trace requires {expected}")))
    }
}

fn next_line<'a>(lines: &mut std::str::Lines<'a>, field: &str) -> Result<&'a str> {
    lines
        .next()
        .ok_or_else(|| Error::trace(format!("raw trace is truncated before {field}")))
}

fn parse_decimal_usize(value: &str, field: &str) -> Result<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::trace(format!("{field} must be decimal digits")));
    }
    value
        .parse::<usize>()
        .map_err(|_| Error::trace(format!("{field} overflows usize")))
}

fn parse_ascii_f64(value: &str, field: &str) -> Result<f64> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return Err(Error::trace(format!(
            "{field} is not a strict ASCII decimal"
        )));
    }
    let parsed = value
        .parse::<f64>()
        .map_err(|_| Error::trace(format!("{field} is not a decimal number")))?;
    if parsed.is_finite() {
        Ok(parsed)
    } else {
        Err(Error::trace(format!("{field} is not finite")))
    }
}

fn curve_from_columns(times_s: &[f64], values: &[f64], negate: bool) -> Result<Curve> {
    if times_s.len() != values.len() {
        return Err(Error::trace(
            "raw trace vector length does not match its time vector",
        ));
    }
    let points = times_s
        .iter()
        .zip(values)
        .map(|(time_s, value)| {
            let value = if negate { -*value } else { *value };
            Point::try_new(*time_s, value)
        })
        .collect::<Result<Vec<_>>>()?;
    Curve::new(points)
}

fn validate_emitted_inputs(
    native_times_s: &[f64],
    input_columns: &[Vec<f64>],
    event: &Event,
    context: &RunContext,
    profile: &ReferenceProfile,
) -> Result<()> {
    let emitted = context.emitted_inputs();
    if emitted.case_id() != context.case_id() {
        return Err(Error::trace(
            "run context emitted inputs do not match its trace case",
        ));
    }
    if input_columns.len() != event.before().len() || emitted.inputs().len() != event.before().len()
    {
        return Err(Error::trace(
            "raw trace input vectors do not match the emitted input count",
        ));
    }
    let tolerance_v = profile.signal_floors().noise_voltage_v();
    let maximum_timestep_s = profile
        .level(context.level() as usize)?
        .maximum_timestep_s();
    for (((expected_pin, _), emitted_input), raw_values_v) in event
        .before()
        .iter()
        .zip(emitted.inputs())
        .zip(input_columns)
    {
        if emitted_input.pin() != *expected_pin || raw_values_v.len() != native_times_s.len() {
            return Err(Error::trace(
                "raw trace input vectors do not match the emitted input ordering",
            ));
        }
        for (time_s, actual_v) in native_times_s.iter().zip(raw_values_v) {
            let expected_v =
                emitted_input_value_at(emitted_input.curve_v(), *time_s, maximum_timestep_s)
                    .map_err(|_| {
                        Error::trace(
                            "raw trace input sample lies outside its emitted source waveform",
                        )
                    })?;
            if (expected_v - *actual_v).abs() > tolerance_v {
                return Err(Error::trace(
                    "raw trace input sample does not match its emitted source waveform",
                ));
            }
        }
    }
    Ok(())
}

fn emitted_input_value_at(curve: &Curve, time_s: f64, maximum_timestep_s: f64) -> Result<f64> {
    let first_s = curve
        .points()
        .first()
        .expect("validated source curve")
        .t_s();
    let last_s = curve.points().last().expect("validated source curve").t_s();
    // ngspice can retain the requested stop time one ULP beyond the source's
    // last knot. Apply the existing timestep-capped timestamp allowance only
    // to the source lookup; retained times and all numerical gates stay exact.
    let source_time_s = if time_s < first_s
        && timestamps_match_within_roundoff(time_s, first_s, maximum_timestep_s)
    {
        first_s
    } else if time_s > last_s
        && timestamps_match_within_roundoff(time_s, last_s, maximum_timestep_s)
    {
        last_s
    } else {
        time_s
    };
    curve.value_at(source_time_s)
}

fn validate_retained_native_times(
    native_times_s: &[f64],
    context: &RunContext,
    native_start_s: f64,
    native_end_s: f64,
    maximum_timestep_s: f64,
) -> Result<NativeMaximumStepObservation> {
    if !native_start_s.is_finite()
        || !native_end_s.is_finite()
        || native_start_s >= native_end_s
        || !maximum_timestep_s.is_finite()
        || maximum_timestep_s <= 0.0
    {
        return Err(Error::trace(
            "reference profile has invalid native trace coverage bounds",
        ));
    }
    let observation = native_maximum_step_observation(native_times_s, maximum_timestep_s)?;
    for input in context.emitted_inputs().inputs() {
        for point in input.curve_v().points() {
            if point.t_s() >= native_start_s
                && point.t_s() <= native_end_s
                && !contains_time_within_roundoff(native_times_s, point.t_s(), maximum_timestep_s)
            {
                return Err(Error::trace(
                    "raw trace is missing an in-range emitted input waveform breakpoint",
                ));
            }
        }
    }
    Ok(observation)
}

fn contains_time_within_roundoff(times_s: &[f64], target_s: f64, maximum_timestep_s: f64) -> bool {
    match times_s.binary_search_by(|time_s| time_s.total_cmp(&target_s)) {
        Ok(_) => true,
        Err(index) => {
            times_s.get(index).is_some_and(|time_s| {
                timestamps_match_within_roundoff(*time_s, target_s, maximum_timestep_s)
            }) || index
                .checked_sub(1)
                .and_then(|previous| times_s.get(previous))
                .is_some_and(|time_s| {
                    timestamps_match_within_roundoff(*time_s, target_s, maximum_timestep_s)
                })
        }
    }
}

fn gap_within_roundoff(previous_s: f64, next_s: f64, maximum_timestep_s: f64) -> bool {
    if !previous_s.is_finite()
        || !next_s.is_finite()
        || !maximum_timestep_s.is_finite()
        || maximum_timestep_s <= 0.0
    {
        return false;
    }
    let Some(roundoff_s) = timestamp_roundtrip_tolerance_s(previous_s, next_s, maximum_timestep_s)
    else {
        return false;
    };
    let maximum_gap_s = maximum_timestep_s + roundoff_s;
    if !maximum_gap_s.is_finite() {
        return false;
    }
    next_s - previous_s <= maximum_gap_s
}

fn timestamps_match_within_roundoff(left_s: f64, right_s: f64, maximum_timestep_s: f64) -> bool {
    let Some(roundoff_s) = timestamp_roundtrip_tolerance_s(left_s, right_s, maximum_timestep_s)
    else {
        return false;
    };
    let difference_s = (left_s - right_s).abs();
    difference_s.is_finite() && difference_s <= roundoff_s
}

fn timestamp_roundtrip_tolerance_s(
    left_s: f64,
    right_s: f64,
    maximum_timestep_s: f64,
) -> Option<f64> {
    if !left_s.is_finite()
        || !right_s.is_finite()
        || !maximum_timestep_s.is_finite()
        || maximum_timestep_s <= 0.0
    {
        return None;
    }
    let scale_s = left_s
        .abs()
        .max(right_s.abs())
        .max(maximum_timestep_s)
        .max(f64::MIN_POSITIVE);
    let ulp_allowance_s = TIME_ROUNDTRIP_ULPS * f64::EPSILON * scale_s;
    let timestep_cap_s = TIME_ROUNDTRIP_MAXIMUM_TIMESTEP_FRACTION * maximum_timestep_s;
    if !ulp_allowance_s.is_finite()
        || !timestep_cap_s.is_finite()
        || ulp_allowance_s <= 0.0
        || timestep_cap_s <= 0.0
    {
        return None;
    }
    Some(ulp_allowance_s.min(timestep_cap_s))
}

fn measurement_crossing_s(
    times_s: &[f64],
    values_v: &[f64],
    edge: super::Edge,
    nominal_event_origin_s: f64,
    maximum_timestep_s: f64,
) -> Result<f64> {
    if times_s.len() != values_v.len() || times_s.len() < 2 {
        return Err(Error::trace("input trace cannot establish a 50% crossing"));
    }
    let target_v = 0.9;
    let mut crossings = Vec::new();
    for (index, values) in values_v.windows(2).enumerate() {
        let direction = match (
            values[0] < target_v,
            values[1] > target_v,
            values[0] > target_v,
            values[1] < target_v,
        ) {
            (true, true, _, _) => Some(super::Edge::Rise),
            (_, _, true, true) => Some(super::Edge::Fall),
            _ => None,
        };
        if let Some(direction) = direction {
            let fraction = (target_v - values[0]) / (values[1] - values[0]);
            let crossing_s = times_s[index] + fraction * (times_s[index + 1] - times_s[index]);
            if !crossing_s.is_finite() {
                return Err(Error::trace("input 50% crossing is not finite"));
            }
            crossings.push((crossing_s, direction));
        }
    }
    for (index, value_v) in values_v.iter().enumerate() {
        if *value_v != target_v {
            continue;
        }
        let before = values_v[..index]
            .iter()
            .rev()
            .find(|value| **value != target_v);
        let after = values_v[index + 1..]
            .iter()
            .find(|value| **value != target_v);
        let direction = match (before, after) {
            (Some(before), Some(after)) if *before < target_v && *after > target_v => {
                Some(super::Edge::Rise)
            }
            (Some(before), Some(after)) if *before > target_v && *after < target_v => {
                Some(super::Edge::Fall)
            }
            _ => None,
        };
        if let Some(direction) = direction {
            crossings.push((times_s[index], direction));
        }
    }
    crossings.sort_by(|left, right| left.0.total_cmp(&right.0));
    crossings.dedup_by(|left, right| left.0.to_bits() == right.0.to_bits());
    let matching = crossings
        .into_iter()
        .filter(|(crossing_s, direction)| {
            *direction == edge && (*crossing_s - nominal_event_origin_s).abs() <= maximum_timestep_s
        })
        .map(|(crossing_s, _)| crossing_s)
        .collect::<Vec<_>>();
    if matching.len() != 1 {
        return Err(Error::trace(
            "measured input must have exactly one correctly directed 50% crossing at the declared origin",
        ));
    }
    Ok(matching[0])
}

fn align_time_s(time_s: f64, origin_s: f64, window: Window) -> Result<f64> {
    let aligned_s = time_s - origin_s;
    if !aligned_s.is_finite() {
        return Err(Error::trace("trace time alignment is not finite"));
    }

    // The profile owns these exact relative boundaries.  Subtracting two
    // independently parsed decimal timestamps can land a few ULPs beside one
    // of them, even when the raw trace reached the intended endpoint.  Snap
    // only such boundary roundoff; all other sample times remain unchanged.
    if within_roundoff(aligned_s, window.start_s()) {
        Ok(window.start_s())
    } else if within_roundoff(aligned_s, window.end_s()) {
        Ok(window.end_s())
    } else {
        Ok(aligned_s)
    }
}

fn within_roundoff(left: f64, right: f64) -> bool {
    let scale = left.abs().max(right.abs()).max(f64::MIN_POSITIVE);
    (left - right).abs() <= TIME_ROUNDTRIP_ULPS * f64::EPSILON * scale
}

fn ensure_coverage(curve: &Curve, window: Window, label: &str) -> Result<()> {
    let first = curve
        .points()
        .first()
        .expect("validated curves always have at least two points");
    let last = curve
        .points()
        .last()
        .expect("validated curves always have at least two points");
    if first.t_s() > window.start_s() || last.t_s() < window.end_s() {
        return Err(Error::trace(format!(
            "{label} does not cover its required window: [{}, {}] versus [{}, {}]",
            first.t_s(),
            last.t_s(),
            window.start_s(),
            window.end_s(),
        )));
    }
    Ok(())
}

fn validate_inputs_at_window(
    inputs: &[InputVoltage],
    event: &Event,
    window: Window,
    after: bool,
    profile: &ReferenceProfile,
) -> Result<()> {
    for (pin, _) in event.before() {
        let input = inputs
            .iter()
            .find(|input| input.pin() == *pin)
            .ok_or_else(|| Error::trace("trace is missing an expected input vector"))?;
        validate_logic_settling(
            input.curve_v(),
            window,
            expected_bit(event, *pin, after),
            profile,
            "input voltage",
        )?;
    }
    Ok(())
}

fn validate_settling(
    supply_current_a: &Curve,
    output_voltage_v: &Curve,
    window: Window,
    output_bit: Bit,
    profile: &ReferenceProfile,
) -> Result<f64> {
    ensure_coverage(supply_current_a, window, "supply current")?;
    ensure_coverage(output_voltage_v, window, "output voltage")?;
    validate_spread_and_drift(
        supply_current_a,
        window,
        profile.settling_limits().maximum_current_spread_a(),
        profile.settling_limits().maximum_current_drift_a(),
        "supply current",
    )?;
    validate_logic_settling(
        output_voltage_v,
        window,
        output_bit,
        profile,
        "output voltage",
    )?;
    time_weighted_mean(supply_current_a, window)
}

fn validate_logic_settling(
    curve: &Curve,
    window: Window,
    bit: Bit,
    profile: &ReferenceProfile,
    label: &str,
) -> Result<()> {
    ensure_coverage(curve, window, label)?;
    validate_spread_and_drift(
        curve,
        window,
        profile.settling_limits().maximum_voltage_spread_v(),
        profile.settling_limits().maximum_voltage_drift_v(),
        label,
    )?;
    for value in values_in_window(curve, window)? {
        let valid = match bit {
            Bit::Low => value <= profile.settling_limits().maximum_low_output_v(),
            Bit::High => value >= profile.settling_limits().minimum_high_output_v(),
        };
        if !valid {
            return Err(Error::trace(format!(
                "{label} does not match expected logic value"
            )));
        }
    }
    Ok(())
}

fn validate_spread_and_drift(
    curve: &Curve,
    window: Window,
    maximum_spread: f64,
    maximum_drift: f64,
    label: &str,
) -> Result<()> {
    let values = values_in_window(curve, window)?;
    let minimum = values.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if maximum - minimum > maximum_spread {
        return Err(Error::trace(format!(
            "{label} spread exceeds its settling limit"
        )));
    }
    let drift = (curve.value_at(window.end_s())? - curve.value_at(window.start_s())?).abs();
    if drift > maximum_drift {
        return Err(Error::trace(format!(
            "{label} drift exceeds its settling limit"
        )));
    }
    Ok(())
}

fn values_in_window(curve: &Curve, window: Window) -> Result<Vec<f64>> {
    ensure_coverage(curve, window, "curve")?;
    let mut values = vec![
        curve.value_at(window.start_s())?,
        curve.value_at(window.end_s())?,
    ];
    values.extend(
        curve
            .points()
            .iter()
            .filter(|point| point.t_s() > window.start_s() && point.t_s() < window.end_s())
            .map(Point::value),
    );
    Ok(values)
}

fn time_weighted_mean(curve: &Curve, window: Window) -> Result<f64> {
    ensure_coverage(curve, window, "curve")?;
    let duration_s = window.end_s() - window.start_s();
    let mean = curve.integral(window)? / duration_s;
    if mean.is_finite() {
        Ok(mean)
    } else {
        Err(Error::trace("time-weighted mean is not finite"))
    }
}

fn require_agreement(left: f64, right: f64, tolerance: f64, label: &str) -> Result<()> {
    if !left.is_finite() || !right.is_finite() || !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(Error::trace(format!(
            "{label} agreement values are invalid"
        )));
    }
    if (left - right).abs() <= tolerance {
        Ok(())
    } else {
        Err(Error::trace(format!(
            "{label} exceeds its per-level tolerance"
        )))
    }
}

fn expected_bit(event: &Event, pin: Pin, after: bool) -> Bit {
    event
        .before()
        .iter()
        .find_map(|(candidate, bit)| {
            (*candidate == pin).then_some(if after && pin == event.changed() {
                match event.edge() {
                    super::Edge::Rise => Bit::High,
                    super::Edge::Fall => Bit::Low,
                }
            } else {
                *bit
            })
        })
        .expect("canonical event has every logical input")
}

#[cfg(test)]
mod tests {

    fn candidate54_pilot_pair() -> (
        crate::cell_current::InputManifest,
        crate::cell_current::ReferenceProfile,
        crate::cell_current::ReferenceProfile,
    ) {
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
        (inputs, base, pilot)
    }

    #[test]
    fn pilot_parser_cap_matches_its_run_limit_and_leaves_the_base_unchanged() {
        let (inputs, base, pilot) = candidate54_pilot_pair();
        let run = inputs.phase_limits().calibration().for_pilot();
        assert_eq!(
            pilot.trace_limits().raw_byte_cap() as u64,
            run.raw_byte_cap()
        );
        assert_eq!(base.trace_limits().raw_byte_cap(), 32 * 1024 * 1024);
        assert_eq!(
            pilot.trace_limits().maximum_samples(),
            base.trace_limits().maximum_samples()
        );
        // A 40 MiB raw passes the pilot's cap check and fails later on format;
        // the base still refuses it at the cap.
        let raw = vec![0_u8; 40 * 1024 * 1024];
        let message = |limits| {
            super::parse_binary_raw(&raw, &[], limits, "")
                .err()
                .unwrap()
                .to_string()
        };
        assert!(message(base.trace_limits()).contains("byte cap"));
        assert!(!message(pilot.trace_limits()).contains("byte cap"));
    }
    use super::{check_controls, native_maximum_step_observation, parse_trace, time_weighted_mean};
    use crate::cell_current::types::{
        test_reference_profile_for_inputs, CompatibilitySetting, InputManifest, ObservedSettings,
        Process, ReferenceProfile, Sha256,
    };
    use crate::cell_current::{
        cases, Case, CaseKind, Curve, EffectiveSettingsEvidence, Point, RunContext, Window,
    };
    use std::fmt::Write;

    fn encode_synthetic_binary(ascii: &[u8]) -> Vec<u8> {
        let text = std::str::from_utf8(ascii).unwrap();
        let (header, values) = text.split_once("Values:\n").unwrap();
        let mut raw = format!("{header}Binary:\n").into_bytes();
        for row in values.trim_end().split("\n\n") {
            let mut fields = row.split_whitespace();
            fields.next().unwrap(); // ASCII point index is implicit in binary.
            for number in fields {
                raw.extend_from_slice(&number.parse::<f64>().unwrap().to_le_bytes());
            }
        }
        raw
    }

    #[test]
    fn binary_step_profile_route_keeps_input_alignment_current_sign_and_native_gap_checks() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        check_binary_profile_route("discontinuous-binary-step");
    }

    #[test]
    fn refined_step_profile_route_keeps_input_alignment_current_sign_and_native_gap_checks() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        check_binary_profile_route("discontinuous-refined-step");
    }

    #[test]
    fn backward_euler_profile_route_keeps_input_alignment_current_sign_and_native_gap_checks() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        check_binary_profile_route("discontinuous-backward-euler");
    }

    #[test]
    fn parallel_profile_route_distinguishes_numerical_failure_from_untrusted_raw() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        check_binary_profile_route("discontinuous-parallel-backward-euler");
        check_binary_profile_route("discontinuous-parallel-trapezoidal");
        check_binary_profile_route("discontinuous-parallel-damped-trapezoidal");
    }

    fn check_binary_profile_route(profile_name: &str) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::load_inputs(
            &std::fs::read(root.join("fixtures/cell-current/input-manifest-r2-calibration.json"))
                .unwrap(),
            &root.join(
                ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate",
            ),
        )
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            &std::fs::read(root.join(format!("fixtures/cell-current/reference-profile-r2-calibration-{profile_name}-provisional.json"))).unwrap(), &inputs,
        ).unwrap();
        let case = first_case(&inputs, CaseKind::Calibration);
        let grid = profile.event_grid(case.id().event()).unwrap();
        let end = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
        for level in 0..3 {
            let settings = profile.level(level).unwrap();
            // Synthetic test settings are not native evidence and are never published.
            let direct = crate::cell_current::types::DirectSourceRuntimeSettingsEvidence::from_verified_r2_diagnostic(
                25.0, Process::Typical, inputs.native_input_recipe().unwrap().model_selection_id().to_owned(),
                inputs.ngspice().compatibility_settings().to_vec(), settings.integration_method(),
                settings.relative_tolerance(), settings.absolute_tolerance_a(), hash('e'), hash('f'),
            ).unwrap();
            let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(
                &inputs,
                &profile,
                level as u8,
                direct,
            )
            .unwrap();
            let rendered =
                crate::cell_current::deck::render_checked_deck(&inputs, &profile, &case, level)
                    .unwrap();
            let emitted = rendered.clone().into_invocation().emitted_inputs().clone();
            let context = RunContext::from_canonical_invocation(
                rendered.into_invocation(),
                &inputs,
                &profile,
                effective,
            )
            .unwrap();
            let step = settings.maximum_timestep_s();
            let count = (end / step).ceil() as usize;
            let mut times: Vec<_> = (0..count).map(|i| i as f64 * step).collect();
            times.push(end);
            times.push(grid.nominal_event_origin_s());
            for input in emitted.inputs() {
                times.extend(input.curve_v().points().iter().map(|p| p.t_s()));
            }
            times.sort_by(f64::total_cmp);
            times.dedup_by(|a, b| super::within_roundoff(*a, *b));
            let ascii = String::from_utf8(raw_for_case(&inputs, &profile, &case, &times))
                .unwrap()
                .replace(
                    "ngspice-47, Build synthetic",
                    &profile.ngspice_command_header(),
                )
                .into_bytes();
            let binary = encode_synthetic_binary(&ascii);
            let trace = parse_trace(&binary, &case, &profile, &context).unwrap();
            if crate::cell_current::process::parallel_calibration(&profile) {
                let mut malformed = binary.clone();
                malformed.pop();
                let mut numerical = true;
                assert!(super::parse_trace_classified(
                    &malformed,
                    &case,
                    &profile,
                    &context,
                    &mut numerical
                )
                .is_err());
                assert!(!numerical, "a malformed payload is a hard failure");
                let mut unsettled = binary.clone();
                let payload = unsettled
                    .windows(8)
                    .position(|window| window == b"Binary:\n")
                    .unwrap()
                    + 8;
                for row in unsettled[payload..].chunks_exact_mut(8 * 4) {
                    row[16..24].copy_from_slice(&0.9_f64.to_le_bytes());
                }
                let error = super::parse_trace_classified(
                    &unsettled,
                    &case,
                    &profile,
                    &context,
                    &mut numerical,
                )
                .unwrap_err();
                assert!(numerical, "settling is a numerical failure: {error}");
                numerical = false;
                assert!(super::parse_trace_classified(
                    &ascii,
                    &case,
                    &profile,
                    &context,
                    &mut numerical
                )
                .is_err());
                assert!(!numerical, "the wrong encoding stays fatal");
            }

            assert_eq!(trace.supply_current_a().value_at(-1e-9).unwrap(), 1.0);
            assert_eq!(trace.supply_current_a().value_at(1e-9).unwrap(), 3.0);
            assert!(
                (trace
                    .input_voltage_v(crate::cell_current::Pin::A)
                    .unwrap()
                    .value_at(0.0)
                    .unwrap()
                    - 0.9)
                    .abs()
                    < 1e-8
            );
            assert!(parse_trace(&ascii, &case, &profile, &context).is_err());
            let mut missing = times.clone();
            let i = missing
                .iter()
                .position(|t| *t > grid.nominal_event_origin_s() + 1e-9)
                .unwrap();
            missing.remove(i);
            let gap_ascii = String::from_utf8(raw_for_case(&inputs, &profile, &case, &missing))
                .unwrap()
                .replace(
                    "ngspice-47, Build synthetic",
                    &profile.ngspice_command_header(),
                )
                .into_bytes();
            let error = parse_trace(
                &encode_synthetic_binary(&gap_ascii),
                &case,
                &profile,
                &context,
            )
            .unwrap_err();
            assert!(
                error.to_string().contains("MAXIMUM_STEP_GAP_EXCEEDED"),
                "{error}"
            );
        }
    }

    #[test]
    fn binary_step_raw_preserves_values_bits_order_and_encoding_separation() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let event = &crate::cell_current::events::catalogue()[0];
        let vectors = super::expected_vectors(event);
        let ascii = normal_raw();
        let raw = encode_synthetic_binary(&ascii);
        let a = super::parse_ascii_raw(
            &ascii,
            &vectors,
            profile.trace_limits(),
            &profile.ngspice_command_header(),
        )
        .unwrap();
        let b = super::parse_binary_raw(
            &raw,
            &vectors,
            profile.trace_limits(),
            &profile.ngspice_command_header(),
        )
        .unwrap();
        assert_eq!(a.times_s, b.times_s);
        for (a, b) in a.columns.iter().flatten().zip(b.columns.iter().flatten()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        assert!(raw.len() < ascii.len());
        assert!(super::parse_ascii_raw(
            &raw,
            &vectors,
            profile.trace_limits(),
            &profile.ngspice_command_header()
        )
        .is_err());
        assert!(super::parse_binary_raw(
            &ascii,
            &vectors,
            profile.trace_limits(),
            &profile.ngspice_command_header()
        )
        .is_err());
        let payload_start = raw.windows(8).position(|w| w == b"Binary:\n").unwrap() + 8;
        // The format preserves finite values, including signed zero and subnormals,
        // rather than sending them through decimal parsing or a lossy conversion.
        for value in [
            -0.0,
            f64::from_bits(1),
            -f64::from_bits(1),
            f64::MAX,
            f64::MIN,
        ] {
            let mut modified = raw.clone();
            modified[payload_start + 8..payload_start + 16].copy_from_slice(&value.to_le_bytes());
            let parsed = super::parse_binary_raw(
                &modified,
                &vectors,
                profile.trace_limits(),
                &profile.ngspice_command_header(),
            )
            .unwrap();
            assert_eq!(parsed.columns[1][0].to_bits(), value.to_bits());
        }
    }

    #[test]
    fn binary_step_raw_rejects_malformed_headers_dimensions_payload_and_times() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let vectors = super::expected_vectors(&crate::cell_current::events::catalogue()[0]);
        let raw = encode_synthetic_binary(&normal_raw());
        let start = raw.windows(8).position(|w| w == b"Binary:\n").unwrap() + 8;
        let header = std::str::from_utf8(&raw[..start]).unwrap();
        let parse = |r: &[u8]| {
            super::parse_binary_raw(
                r,
                &vectors,
                profile.trace_limits(),
                &profile.ngspice_command_header(),
            )
        };
        for (from, to) in [
            ("Flags: real", "Flags: complex"),
            ("Flags: real", "Flags: real unpadded"),
            ("Plotname: Transient Analysis", "Plotname: DC Analysis"),
            ("Command: ngspice-47, Build synthetic", "Command: other"),
            ("No. Variables: 4", "No. Variables: 0"),
            ("No. Variables: 4", "No. Variables: 5"),
            ("No. Points: 8", "No. Points: 1"),
            ("No. Points: 8", "No. Points: 999999999999999999999999999"),
            ("v(a)\tvoltage", "v(a)\tcurrent"),
            ("\t1\ti(v_vpwr)", "\t2\ti(v_vpwr)"),
            ("Binary:\n", "extra\nBinary:\n"),
            ("\n", "\r\n"),
        ] {
            assert!(header.contains(from));
            let mut bad = header.replacen(from, to, 1).into_bytes();
            bad.extend_from_slice(&raw[start..]);
            assert!(parse(&bad).is_err(), "accepted {from} -> {to}");
        }
        for n in [0, start - 1, start, raw.len() - 1, raw.len() - 8] {
            assert!(parse(&raw[..n]).is_err());
        }
        let mut extra = raw.clone();
        extra.push(0);
        assert!(parse(&extra).is_err());
        let mut big = raw.clone();
        big.resize(profile.trace_limits().raw_byte_cap() + 1, 0);
        assert!(parse(&big).is_err());
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for index in [0, 1] {
                let mut bad = raw.clone();
                bad[start + index * 8..start + (index + 1) * 8]
                    .copy_from_slice(&value.to_le_bytes());
                assert!(parse(&bad).is_err());
            }
        }
        for value in [TRACE_TIMES_S[0], TRACE_TIMES_S[0] - 1.0] {
            let mut bad = raw.clone();
            bad[start + 32..start + 40].copy_from_slice(&value.to_le_bytes());
            assert!(parse(&bad).is_err());
        }
    }

    #[test]
    fn source_endpoint_lookup_accepts_27ns_roundoff_but_rejects_real_gaps_and_voltage_changes() {
        let end: f64 = 19e-9 + 8e-9;
        let curve = Curve::new(vec![
            Point::try_new(0.0, 0.0).unwrap(),
            Point::try_new(end, 1.8).unwrap(),
        ])
        .unwrap();
        let rounded_end = f64::from_bits(end.to_bits() + 1);
        assert_eq!(
            super::emitted_input_value_at(&curve, rounded_end, 62.5e-15).unwrap(),
            1.8
        );
        assert!(super::emitted_input_value_at(&curve, end + 1e-20, 62.5e-15).is_err());
        assert!(super::emitted_input_value_at(&curve, -1e-20, 62.5e-15).is_err());
        let interior = f64::from_bits(end.to_bits() - 1);
        assert_eq!(
            super::emitted_input_value_at(&curve, interior, 62.5e-15).unwrap(),
            curve.value_at(interior).unwrap()
        );

        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::CalibrationInitialControl);
        let context = context_for(&inputs, &profile, &case);
        let end = context.emitted_inputs().inputs()[0]
            .curve_v()
            .points()
            .last()
            .unwrap()
            .t_s();
        let rounded_end = f64::from_bits(end.to_bits() + 1);
        let event = &inputs.events()[case.id().event().get() as usize];
        assert!(super::validate_emitted_inputs(
            &[rounded_end],
            &[vec![0.0]],
            event,
            &context,
            &profile
        )
        .is_ok());
        assert!(super::validate_emitted_inputs(
            &[rounded_end],
            &[vec![0.01]],
            event,
            &context,
            &profile
        )
        .is_err());
    }

    #[test]
    fn source_endpoint_lookup_keeps_timestep_cap_at_large_origins() {
        let end: f64 = 1.0;
        let curve = Curve::new(vec![
            Point::try_new(0.0, 0.0).unwrap(),
            Point::try_new(end, 1.8).unwrap(),
        ])
        .unwrap();
        let rounded_end = f64::from_bits(end.to_bits() + 1);
        assert!(super::within_roundoff(rounded_end, end));
        assert!(super::emitted_input_value_at(&curve, rounded_end, 62.5e-15).is_err());
    }

    #[test]
    fn source_endpoint_roundoff_keeps_ascii_event_and_control_traces() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = first_case(&inputs, kind);
            let context = context_for(&inputs, &profile, &case);
            let times = TRACE_TIMES_S.to_vec();
            let ascii = raw_for_case(&inputs, &profile, &case, &times);
            let end = context.emitted_inputs().inputs()[0]
                .curve_v()
                .points()
                .last()
                .unwrap()
                .t_s();
            let original_end = *times.last().unwrap();
            let rounded_end = f64::from_bits(end.to_bits() + 1);
            let rounded = String::from_utf8(ascii)
                .unwrap()
                .replace(
                    &format!("{original_end:.17e}"),
                    &format!("{rounded_end:.17e}"),
                )
                .into_bytes();
            parse_trace(&rounded, &case, &profile, &context)
                .expect("one-ULP native endpoint overrun must preserve valid input coverage");
        }
    }

    #[test]
    fn parses_strict_ascii_and_negates_supply_current_once_after_input_alignment() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let raw = raw_trace(
            &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8],
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -3.0, -3.0],
        );

        let trace = parse_trace(
            &raw,
            &case,
            &profile,
            &context_for(&inputs, &profile, &case),
        )
        .expect("synthetic transient trace parses");

        assert_eq!(trace.supply_current_a().value_at(-1.5e-9).unwrap(), 1.0);
        assert_eq!(trace.supply_current_a().value_at(1.0e-9).unwrap(), 3.0);
        assert_eq!(
            trace
                .input_voltage_v(crate::cell_current::Pin::A)
                .unwrap()
                .value_at(0.0)
                .unwrap(),
            0.9
        );
        let observed_gap_s = trace
            .provenance()
            .native_maximum_step_observation()
            .expect("parsed native trace retains its maximum-gap observation")
            .observed_maximum_gap_s();
        assert!((observed_gap_s - 1.0e-9).abs() <= 1.0e-24);
    }

    #[test]
    fn static_control_rejects_an_input_transition_in_the_measurement_window() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::CalibrationInitialControl);
        let raw = raw_trace(
            &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8],
            &[1.8, 1.8, 1.8, 1.8, 1.8, 1.8, 1.8, 1.8],
            &[-1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0],
        );

        assert!(parse_trace(
            &raw,
            &case,
            &profile,
            &context_for(&inputs, &profile, &case)
        )
        .is_err());
    }

    #[test]
    fn strict_ascii_trace_rejects_bad_headers_vectors_samples_and_trailing_data() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let context = context_for(&inputs, &profile, &case);
        let valid = normal_raw();
        let text = String::from_utf8(valid.clone()).expect("synthetic trace is UTF-8");
        let mut non_ascii = valid.clone();
        non_ascii.push(0xff);
        let malformed = vec![
            non_ascii,
            text.replacen("Plotname: Transient Analysis", "Plotname: DC Analysis", 1)
                .into_bytes(),
            text.replacen("Flags: real", "Flags: complex", 1)
                .into_bytes(),
            text.replacen(
                "Command: ngspice-47, Build synthetic",
                "Command: arbitrary embedded command",
                1,
            )
            .into_bytes(),
            text.replacen("No. Variables: 4", "No. Variables: 5", 1)
                .into_bytes(),
            text.replacen("v(a)\tvoltage", "v(a)\tcurrent", 1)
                .into_bytes(),
            text.replacen("No. Points: 8", "No. Points: 10001", 1)
                .into_bytes(),
            text.replacen("\n1\t", "\n9\t", 1).into_bytes(),
            text.replacen(
                &format!("\n1\t{:.17e}", TRACE_TIMES_S[1]),
                &format!("\n1\t{:.17e}", 2.0e-9),
                1,
            )
            .into_bytes(),
            text.replacen("\t-1.00000000000000000e0", "\tnan", 1)
                .into_bytes(),
            text.replacen("\n\n1\t", "\n1\t", 1).into_bytes(),
            text.replace('\n', "\r\n").into_bytes(),
            [valid.as_slice(), b"\n"].concat(),
            text[..text.len() - 7].as_bytes().to_vec(),
            [valid.as_slice(), b"second plot\n"].concat(),
            vec![b'x'; 1024 * 1024 + 1],
        ];

        for (index, raw) in malformed.into_iter().enumerate() {
            assert!(
                parse_trace(&raw, &case, &profile, &context).is_err(),
                "malformed synthetic trace {index} was accepted"
            );
        }
    }

    #[test]
    fn trace_rejects_wrong_origin_truth_settling_and_coverage() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let context = context_for(&inputs, &profile, &case);
        let normal = String::from_utf8(normal_raw()).expect("synthetic trace is UTF-8");
        let wrong_origin = normal
            .replacen(
                &format!("4\t{:.17e}", 4.0e-9),
                &format!("4\t{:.17e}", 4.1e-9),
                1,
            )
            .into_bytes();
        let uncovered = normal
            .replacen(
                &format!("7\t{:.17e}", 6.0e-9),
                &format!("7\t{:.17e}", 5.9e-9),
                1,
            )
            .into_bytes();
        let wrong_output = raw_trace(
            &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8],
            &[1.8, 1.8, 1.8, 1.8, 1.8, 1.8, 1.8, 1.8],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -3.0, -3.0],
        );
        let unsettled_current = raw_trace(
            &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8],
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -4.0, -3.0],
        );

        for raw in [wrong_origin, uncovered, wrong_output, unsettled_current] {
            assert!(parse_trace(&raw, &case, &profile, &context).is_err());
        }
    }

    #[test]
    fn static_control_uses_its_context_origin_without_a_crossing() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::CalibrationInitialControl);
        let trace = parse_trace(
            &initial_control_raw(-1.0),
            &case,
            &profile,
            &context_for(&inputs, &profile, &case),
        )
        .expect("static control has no measured edge to locate");

        assert_eq!(trace.supply_current_a().points()[0].t_s(), -2.0e-9);
        assert_eq!(
            trace
                .input_voltage_v(crate::cell_current::Pin::A)
                .unwrap()
                .value_at(0.0)
                .unwrap(),
            0.0
        );
    }

    #[test]
    fn reference_revalidation_preserves_the_parsed_measured_time_origin() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let context = context_for(&inputs, &profile, &case);
        for crossing_s in [4.0e-9_f64.next_down(), 4.0e-9_f64.next_up()] {
            let mut times = vec![0.0, 1.0e-9];
            times.extend(TRACE_TIMES_S);
            times[6] = crossing_s;
            let raw = raw_trace_with_inputs(
                &times,
                &[("v(a)", &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8])],
                &[1.8, 1.8, 1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
                &[-1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -3.0, -3.0],
            );
            let trace = parse_trace(&raw, &case, &profile, &context).unwrap();
            assert_eq!(trace.provenance().alignment_origin_s(), Some(crossing_s));
            assert_eq!(
                trace.input_voltages()[0].curve_v().points()[0].t_s(),
                -crossing_s
            );
            super::validate_reference_trace(&trace, &profile).unwrap();
        }
    }

    #[test]
    fn endpoint_means_are_time_weighted() {
        let curve = Curve::new(vec![
            Point::try_new(0.0, 0.0).expect("finite point"),
            Point::try_new(1.0, 2.0).expect("finite point"),
            Point::try_new(3.0, 2.0).expect("finite point"),
        ])
        .expect("ordered curve");

        let mean = time_weighted_mean(&curve, Window::try_new(0.0, 3.0).expect("valid window"))
            .expect("covered window");

        assert!((mean - 5.0 / 3.0).abs() < 1.0e-15);
    }

    #[test]
    fn control_checks_require_matching_axis_level_and_endpoint_agreement() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let reference_case = first_case(&inputs, CaseKind::Calibration);
        let initial_case = first_case(&inputs, CaseKind::CalibrationInitialControl);
        let final_case = first_case(&inputs, CaseKind::CalibrationFinalControl);
        let reference = parse_trace(
            &normal_raw(),
            &reference_case,
            &profile,
            &context_for(&inputs, &profile, &reference_case),
        )
        .expect("normal reference parses");
        let initial = parse_trace(
            &initial_control_raw(-1.0),
            &initial_case,
            &profile,
            &context_for(&inputs, &profile, &initial_case),
        )
        .expect("initial control parses");
        let final_control = parse_trace(
            &final_control_raw(-3.0),
            &final_case,
            &profile,
            &context_for(&inputs, &profile, &final_case),
        )
        .expect("final control parses");

        let validated = check_controls(&reference, &initial, &final_control, &profile)
            .expect("matching level-zero controls validate");
        assert_eq!(validated.reference().case_id(), reference_case.id());

        let mismatched_current = parse_trace(
            &final_control_raw(-3.1),
            &final_case,
            &profile,
            &context_for(&inputs, &profile, &final_case),
        )
        .expect("stable current mismatch still parses as a trace");
        assert!(check_controls(&reference, &initial, &mismatched_current, &profile).is_err());

        let level_one = parse_trace(
            &final_control_raw(-3.0),
            &final_case,
            &profile,
            &context_for_level(&inputs, &profile, &final_case, 1),
        )
        .expect("level-one static control parses");
        assert!(check_controls(&reference, &initial, &level_one, &profile).is_err());

        let different_tool = context_for_identities(
            &inputs,
            &profile,
            &final_case,
            0,
            profile.input_manifest_sha256().clone(),
            hash('f'),
        );
        assert!(
            parse_trace(
                &final_control_raw(-3.0),
                &final_case,
                &profile,
                &different_tool
            )
            .is_err(),
            "a caller-made tool identity cannot reach a parsed trace"
        );
    }

    #[test]
    fn trace_requires_context_source_to_match_the_profile_input_identity() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let context = context_for_identities(&inputs, &profile, &case, 0, hash('b'), hash('d'));

        assert!(parse_trace(&normal_raw(), &case, &profile, &context).is_err());
    }

    #[test]
    fn trace_rejects_samples_that_do_not_match_emitted_input_waveforms() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let inv_case = first_case(&inputs, CaseKind::Calibration);
        let wrong_slew = raw_trace_with_inputs(
            &[
                2.0e-9, 2.5e-9, 3.0e-9, 3.5e-9, 4.0e-9, 4.5e-9, 5.0e-9, 5.5e-9, 6.0e-9,
            ],
            &[("v(a)", &[0.0, 0.0, 0.0, 0.0, 0.9, 1.7, 1.8, 1.8, 1.8])],
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0, 0.0],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -2.5, -3.0, -3.0, -3.0],
        );
        let wrong_direction = raw_trace(
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -3.0, -3.0],
        );
        let multiple_crossings = raw_trace(
            &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 0.9, 1.8],
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -3.0, -3.0],
        );
        for raw in [wrong_slew, wrong_direction, multiple_crossings] {
            assert!(parse_trace(
                &raw,
                &inv_case,
                &profile,
                &context_for(&inputs, &profile, &inv_case),
            )
            .is_err());
        }

        let nand_event = crate::cell_current::catalogue()
            .into_iter()
            .find(|event| {
                event.cell() == crate::cell_current::Cell::Nand2_1
                    && event.changed() == crate::cell_current::Pin::A
                    && event.edge() == crate::cell_current::Edge::Rise
                    && event.before()[1].1 == crate::cell_current::Bit::Low
            })
            .expect("canonical NAND event exists");
        let nand_case = cases(&inputs, CaseKind::Calibration)
            .expect("canonical cases exist")
            .into_iter()
            .find(|case| case.id().event() == nand_event.id())
            .expect("NAND case exists");
        let unchanged_pin_excursion = raw_trace_with_inputs(
            &TRACE_TIMES_S,
            &[
                ("v(a)", &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8]),
                ("v(b)", &[0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0]),
            ],
            &[1.8; 8],
            &[-1.0; 8],
        );
        assert!(parse_trace(
            &unchanged_pin_excursion,
            &nand_case,
            &profile,
            &context_for(&inputs, &profile, &nand_case),
        )
        .is_err());
    }

    #[test]
    fn measured_crossing_ignores_earlier_preparation_crossings() {
        let crossing_s = super::measurement_crossing_s(
            &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
            &[0.0, 0.9, 1.8, 0.0, 0.9, 1.8],
            crate::cell_current::Edge::Rise,
            5.0,
            0.1,
        )
        .expect("the scheduled measured crossing is unique");

        assert_eq!(crossing_s, 5.0);
    }

    #[test]
    fn storage_trace_requires_retained_measured_input_breakpoints() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = storage_profile(&inputs);
        let case = storage_case(&inputs);
        let context = context_for(&inputs, &profile, &case);
        let times_s = storage_times_with_breakpoints(&inputs, &profile, &case);
        let valid = raw_for_case(&inputs, &profile, &case, &times_s);
        parse_trace(&valid, &case, &profile, &context)
            .expect("complete synthetic storage trace parses before deleting records");

        let emitted =
            crate::cell_current::deck::emitted_input_waveforms(&inputs, &profile, &case, 0)
                .expect("storage inputs are emitted");
        let grid = profile.event_grid(case.id().event()).unwrap();
        let native_start_s = grid.nominal_event_origin_s() + grid.analysis_window().start_s();
        let native_end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
        let missing_measured_breakpoint_s = emitted
            .inputs()
            .iter()
            .find(|input| input.pin() == crate::cell_current::Pin::D)
            .expect("storage waveform has its measured input")
            .curve_v()
            .points()
            .iter()
            .filter(|point| point.t_s() > native_start_s && point.t_s() < native_end_s)
            .map(|point| point.t_s())
            .next()
            .expect("storage measured ramp has a breakpoint inside the trace window");
        let missing_measured_records_s = times_s
            .into_iter()
            .filter(|time_s| !super::within_roundoff(*time_s, missing_measured_breakpoint_s))
            .collect::<Vec<_>>();
        let missing = raw_for_case(&inputs, &profile, &case, &missing_measured_records_s);

        let error = parse_trace(&missing, &case, &profile, &context).unwrap_err();
        assert!(error
            .to_string()
            .contains("missing an in-range emitted input waveform breakpoint"));
    }

    #[test]
    fn trace_rejects_a_gap_larger_than_its_selected_maximum_timestep() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = coarse_trace_profile(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let context = context_for(&inputs, &profile, &case);
        let times_s = coarse_times_with_breakpoints(&inputs, &profile, &case);
        let missing_regular_sample_s = 3.0e-9;
        assert!(
            times_s
                .iter()
                .any(|time_s| super::within_roundoff(*time_s, missing_regular_sample_s)),
            "synthetic trace has the regular sample used to create the oversized gap"
        );
        let oversized_gap_times_s = times_s
            .into_iter()
            .filter(|time_s| !super::within_roundoff(*time_s, missing_regular_sample_s))
            .collect::<Vec<_>>();
        let raw = raw_for_case(&inputs, &profile, &case, &oversized_gap_times_s);

        assert!(
            parse_trace(&raw, &case, &profile, &context).is_err(),
            "trace with a native time gap above the selected maximum timestep was accepted"
        );
    }

    #[test]
    fn native_time_axis_records_the_observed_cap_and_names_repeat_and_gap_failures() {
        let observation = native_maximum_step_observation(&[0.0, 1.0e-12, 2.0e-12], 1.0e-12)
            .expect("a bounded, strictly increasing native time axis is valid");
        assert_eq!(observation.observed_maximum_gap_s(), 1.0e-12);

        let repeated = native_maximum_step_observation(&[0.0, 1.0e-12, 1.0e-12], 1.0e-12)
            .expect_err("a repeated raw timestamp must not be silently coalesced");
        assert!(repeated.to_string().contains("REPEATED_NATIVE_TIME"));

        let oversized = native_maximum_step_observation(&[0.0, 2.0e-12], 1.0e-12)
            .expect_err("a raw gap above the requested cap must fail explicitly");
        assert!(oversized.to_string().contains("MAXIMUM_STEP_GAP_EXCEEDED"));
    }

    #[test]
    fn large_origin_gap_is_not_hidden_by_absolute_timestamp_roundoff() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = large_origin_profile(&inputs);
        let case = maximum_slew_case(&inputs);
        let context = context_for(&inputs, &profile, &case);
        let times_s = large_origin_times_with_breakpoints(&inputs, &profile, &case);
        let (previous_s, next_s) = times_s
            .windows(2)
            .max_by(|left, right| (left[1] - left[0]).total_cmp(&(right[1] - right[0])))
            .map(|pair| (pair[0], pair[1]))
            .expect("large-origin synthetic trace has adjacent points");
        let maximum_gap_s = next_s - previous_s;
        assert!(maximum_gap_s > 20.0e-12);
        assert!(
            !super::gap_within_roundoff(previous_s, next_s, 1.0e-12),
            "large-origin gap was accepted by timestamp roundoff"
        );
        let raw = raw_for_case(&inputs, &profile, &case, &times_s);

        assert!(
            parse_trace(&raw, &case, &profile, &context).is_err(),
            "large-origin trace accepted a material gap of {maximum_gap_s:.17e} seconds"
        );
    }

    #[test]
    fn large_origin_breakpoint_tolerance_does_not_hide_a_material_offset() {
        let origin_s: f64 = 10_000.0;
        let maximum_timestep_s = 1.0e-12;
        let displaced_s = f64::from_bits(origin_s.to_bits() + 16);
        assert!(displaced_s - origin_s > 20.0e-12);

        assert!(
            !super::contains_time_within_roundoff(&[displaced_s], origin_s, maximum_timestep_s),
            "large-origin breakpoint displacement was accepted"
        );
    }

    #[test]
    fn timestamp_roundoff_keeps_a_repeated_picosecond_grid_at_an_eighty_nanosecond_origin() {
        let maximum_timestep_s = 1.0e-12;
        let start_s = 80.0e-9;
        let times_s = (0..=6_000)
            .map(|index| start_s + index as f64 * maximum_timestep_s)
            .collect::<Vec<_>>();
        let (previous_s, next_s) = times_s
            .windows(2)
            .max_by(|left, right| (left[1] - left[0]).total_cmp(&(right[1] - right[0])))
            .map(|pair| (pair[0], pair[1]))
            .expect("repeated synthetic grid has adjacent points");
        assert!(next_s - previous_s > maximum_timestep_s);
        assert!(super::gap_within_roundoff(
            previous_s,
            next_s,
            maximum_timestep_s
        ));
    }

    #[test]
    fn preparation_settling_rejects_current_and_output_disturbances_for_event_and_controls() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = coarse_trace_profile(&inputs);
        let event_case = first_case(&inputs, CaseKind::Calibration);
        let initial_case = first_case(&inputs, CaseKind::CalibrationInitialControl);
        let final_case = first_case(&inputs, CaseKind::CalibrationFinalControl);

        for (label, case) in [
            ("event", &event_case),
            ("initial control", &initial_case),
            ("final control", &final_case),
        ] {
            let times_s = coarse_times_with_breakpoints(&inputs, &profile, case);
            let raw = raw_for_case(&inputs, &profile, case, &times_s);
            let context = context_for(&inputs, &profile, case);
            parse_trace(&raw, case, &profile, &context)
                .expect("complete synthetic trace parses before its preparation disturbance");
            let preparation_end_s = profile
                .event_grid(case.id().event())
                .unwrap()
                .nominal_event_origin_s()
                + profile
                    .event_grid(case.id().event())
                    .unwrap()
                    .preparation_settling_window()
                    .end_s();
            let point_index = times_s
                .iter()
                .position(|time_s| super::within_roundoff(*time_s, preparation_end_s))
                .expect("synthetic trace retains the preparation settling endpoint");
            let current_disturbance = replace_raw_vector_value(&raw, point_index, 1, -10.0);
            let output_disturbance = replace_raw_vector_value(&raw, point_index, 2, 0.9);

            assert!(
                parse_trace(&current_disturbance, case, &profile, &context).is_err(),
                "{label} current disturbance confined to preparation settling was accepted"
            );
            assert!(
                parse_trace(&output_disturbance, case, &profile, &context).is_err(),
                "{label} output disturbance confined to preparation settling was accepted"
            );
        }
    }

    #[test]
    fn run_context_binds_the_physical_case_coordinates() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = test_reference_profile_for_inputs(&inputs);
        let case = first_case(&inputs, CaseKind::Calibration);
        let context = context_for(&inputs, &profile, &case);
        assert!(super::validate_context(&case, &profile, &context).is_ok());
        let moved = Case::try_new(case.id().clone(), case.slew_s() * 1.1, case.load_f()).unwrap();
        let error = super::validate_context(&moved, &profile, &context).unwrap_err();
        assert!(error.to_string().contains("coordinates"), "{error}");
    }

    fn first_case(inputs: &InputManifest, kind: CaseKind) -> Case {
        cases(inputs, kind)
            .expect("canonical cases exist")
            .into_iter()
            .next()
            .expect("first canonical case exists")
    }

    fn context_for(inputs: &InputManifest, profile: &ReferenceProfile, case: &Case) -> RunContext {
        context_for_level(inputs, profile, case, 0)
    }

    fn context_for_level(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
    ) -> RunContext {
        RunContext::from_canonical_invocation(
            crate::cell_current::deck::render_checked_deck(inputs, profile, case, level as usize)
                .expect("synthetic canonical deck")
                .into_invocation(),
            inputs,
            profile,
            effective_settings_for(inputs, profile, level),
        )
        .expect("valid synthetic canonical context")
    }

    fn context_for_identities(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        level: u8,
        source_sha256: Sha256,
        tool_sha256: Sha256,
    ) -> RunContext {
        RunContext::unproven_for_test(
            source_sha256,
            profile.profile_sha256().clone(),
            hash('c'),
            tool_sha256,
            case.id().clone(),
            crate::cell_current::deck::emitted_input_waveforms(
                inputs,
                profile,
                case,
                level as usize,
            )
            .expect("validated test deck inputs"),
            level,
            profile
                .event_grid(case.id().event())
                .expect("test profile has the case event grid")
                .nominal_event_origin_s(),
            effective_settings_for(inputs, profile, level),
        )
        .expect("valid synthetic context")
    }

    fn effective_settings_for(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        level: u8,
    ) -> EffectiveSettingsEvidence {
        let expected = profile
            .level(level as usize)
            .expect("synthetic profile has the selected level");
        let observed = ObservedSettings::try_new(
            25.0,
            Process::Typical,
            "tt".into(),
            vec![
                CompatibilitySetting::new("compatibility".into(), "all".into())
                    .expect("synthetic compatibility setting is valid"),
            ],
            expected.integration_method(),
            expected.maximum_timestep_s(),
            expected.relative_tolerance(),
            expected.absolute_tolerance_a(),
        )
        .expect("synthetic observed settings are valid");
        EffectiveSettingsEvidence::try_new(inputs, profile, level, observed, hash('e'), hash('f'))
            .expect("synthetic checked settings match the profile")
    }

    fn raw_trace(input_a_v: &[f64], output_v: &[f64], source_current_a: &[f64]) -> Vec<u8> {
        raw_trace_with_inputs(
            &TRACE_TIMES_S,
            &[("v(a)", input_a_v)],
            output_v,
            source_current_a,
        )
    }

    fn raw_trace_with_inputs(
        times_s: &[f64],
        input_vectors: &[(&str, &[f64])],
        output_v: &[f64],
        source_current_a: &[f64],
    ) -> Vec<u8> {
        assert_eq!(output_v.len(), times_s.len());
        assert_eq!(source_current_a.len(), times_s.len());
        for (_, values_v) in input_vectors {
            assert_eq!(values_v.len(), times_s.len());
        }

        let mut raw = String::from(
            "Title: synthetic\nDate: synthetic\nCommand: ngspice-47, Build synthetic\nPlotname: Transient Analysis\nFlags: real\n",
        );
        writeln!(raw, "No. Variables: {}", 3 + input_vectors.len()).unwrap();
        writeln!(raw, "No. Points: {}", times_s.len()).unwrap();
        writeln!(raw, "Variables:").unwrap();
        writeln!(raw, "\t0\ttime\ttime").unwrap();
        writeln!(raw, "\t1\ti(v_vpwr)\tcurrent").unwrap();
        writeln!(raw, "\t2\tv(out)\tvoltage").unwrap();
        for (index, (name, _)) in input_vectors.iter().enumerate() {
            writeln!(raw, "\t{}\t{}\tvoltage", 3 + index, name).unwrap();
        }
        writeln!(raw, "Values:").unwrap();
        for index in 0..times_s.len() {
            writeln!(raw, "{index}\t{:.17e}", times_s[index]).unwrap();
            writeln!(raw, "\t{:.17e}", source_current_a[index]).unwrap();
            writeln!(raw, "\t{:.17e}", output_v[index]).unwrap();
            for (_, values_v) in input_vectors {
                writeln!(raw, "\t{:.17e}", values_v[index]).unwrap();
            }
            writeln!(raw).unwrap();
        }
        raw.into_bytes()
    }

    fn raw_for_case(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        times_s: &[f64],
    ) -> Vec<u8> {
        let event = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.id().event())
            .expect("synthetic case event exists");
        let emitted = crate::cell_current::deck::emitted_input_waveforms(inputs, profile, case, 0)
            .expect("synthetic inputs are emitted");
        let input_names = event
            .before()
            .iter()
            .map(|(pin, _)| format!("v({})", pin.as_str().to_ascii_lowercase()))
            .collect::<Vec<_>>();
        let input_values = emitted
            .inputs()
            .iter()
            .map(|input| {
                times_s
                    .iter()
                    .map(|time_s| input.curve_v().value_at(*time_s).unwrap())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let origin_s = profile
            .event_grid(case.id().event())
            .unwrap()
            .nominal_event_origin_s();
        let before_v = bit_voltage(crate::cell_current::expected_output(event, false).unwrap());
        let after_v = bit_voltage(crate::cell_current::expected_output(event, true).unwrap());
        let event_case = matches!(case.id().kind(), CaseKind::Calibration | CaseKind::HeldOut);
        let initial_control = matches!(
            case.id().kind(),
            CaseKind::CalibrationInitialControl | CaseKind::HeldOutInitialControl
        );
        let output_v = times_s
            .iter()
            .map(|time_s| {
                if event_case && *time_s == origin_s {
                    (before_v + after_v) / 2.0
                } else if event_case && *time_s < origin_s || initial_control {
                    before_v
                } else {
                    after_v
                }
            })
            .collect::<Vec<_>>();
        let source_current_a = times_s
            .iter()
            .map(|time_s| {
                if event_case && *time_s == origin_s {
                    -2.0
                } else if event_case && *time_s < origin_s || initial_control {
                    -1.0
                } else {
                    -3.0
                }
            })
            .collect::<Vec<_>>();
        let input_vectors = input_names
            .iter()
            .zip(input_values.iter())
            .map(|(name, values)| (name.as_str(), values.as_slice()))
            .collect::<Vec<_>>();

        raw_trace_with_inputs(times_s, &input_vectors, &output_v, &source_current_a)
    }

    fn bit_voltage(bit: crate::cell_current::Bit) -> f64 {
        match bit {
            crate::cell_current::Bit::Low => 0.0,
            crate::cell_current::Bit::High => 1.8,
        }
    }

    fn coarse_trace_profile(inputs: &InputManifest) -> ReferenceProfile {
        profile_with_windows(
            inputs,
            4.0e-9,
            Window::try_new(-2.0e-9, 2.0e-9).unwrap(),
            1.0e-10,
            Window::try_new(-1.9e-9, -1.85e-9).unwrap(),
            Window::try_new(-2.0e-9, -1.95e-9).unwrap(),
            Window::try_new(1.9e-9, 2.0e-9).unwrap(),
            1.0e-9,
            10_000,
            1024 * 1024,
        )
    }

    fn storage_profile(inputs: &InputManifest) -> ReferenceProfile {
        profile_with_windows(
            inputs,
            10.0e-9,
            Window::try_new(-4.0e-9, 2.0e-9).unwrap(),
            1.0e-9,
            Window::try_new(-9.0e-10, -8.5e-10).unwrap(),
            Window::try_new(-3.5e-9, -3.0e-9).unwrap(),
            Window::try_new(1.0e-9, 1.5e-9).unwrap(),
            1.0e-12,
            10_000,
            4 * 1024 * 1024,
        )
    }

    fn large_origin_profile(inputs: &InputManifest) -> ReferenceProfile {
        profile_with_windows(
            inputs,
            10_000.0,
            Window::try_new(-5.0e-9, 5.0e-9).unwrap(),
            1.0e-10,
            Window::try_new(-4.0e-9, -3.9e-9).unwrap(),
            Window::try_new(-4.0e-9, -3.9e-9).unwrap(),
            Window::try_new(3.9e-9, 4.0e-9).unwrap(),
            1.0e-12,
            10_000,
            1024 * 1024,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn profile_with_windows(
        inputs: &InputManifest,
        origin_s: f64,
        analysis_window: Window,
        preparation_settle_s: f64,
        preparation_window: Window,
        initial_window: Window,
        final_window: Window,
        maximum_timestep_s: f64,
        maximum_samples: usize,
        raw_byte_cap: usize,
    ) -> ReferenceProfile {
        let grids = inputs
            .events()
            .iter()
            .map(|event| {
                crate::cell_current::EventGrid::try_new(
                    event.id(),
                    origin_s,
                    analysis_window,
                    preparation_settle_s,
                    preparation_window,
                    vec![analysis_window.start_s(), 0.0, analysis_window.end_s()],
                )
                .unwrap()
            })
            .collect();
        let levels = (0..3)
            .map(|level| {
                crate::cell_current::RefinementLevel::try_new(
                    level,
                    maximum_timestep_s,
                    crate::cell_current::IntegrationMethod::Gear,
                    1.0e-5,
                    1.0e-12,
                    1.0e-6,
                    1.0e-3,
                )
                .unwrap()
            })
            .collect();
        ReferenceProfile::try_new(
            inputs,
            hash('a'),
            grids,
            levels,
            crate::cell_current::StaticControlRecipe::try_new(
                crate::cell_current::StaticControlState::Initial,
                initial_window,
                true,
            )
            .unwrap(),
            crate::cell_current::StaticControlRecipe::try_new(
                crate::cell_current::StaticControlState::Final,
                final_window,
                true,
            )
            .unwrap(),
            crate::cell_current::SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6)
                .unwrap(),
            crate::cell_current::TraceLimits::try_new(raw_byte_cap, maximum_samples).unwrap(),
            crate::cell_current::SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).unwrap(),
            crate::cell_current::EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6)
                .unwrap(),
            crate::cell_current::ControlNumericalBudgets::try_new(
                1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8,
            )
            .unwrap(),
        )
        .unwrap()
    }

    fn coarse_times_with_breakpoints(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
    ) -> Vec<f64> {
        retained_times_with_breakpoints(
            inputs,
            profile,
            case,
            vec![
                2.0e-9, 2.05e-9, 2.1e-9, 2.15e-9, 3.0e-9, 4.0e-9, 5.0e-9, 5.9e-9, 6.0e-9,
            ],
        )
    }

    fn storage_times_with_breakpoints(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
    ) -> Vec<f64> {
        let emitted = crate::cell_current::deck::emitted_input_waveforms(inputs, profile, case, 0)
            .expect("storage inputs are emitted");
        let grid = profile.event_grid(case.id().event()).unwrap();
        let start_s = grid.nominal_event_origin_s() + grid.analysis_window().start_s();
        let end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
        let mut times_s = (0..=6_000)
            .map(|index| start_s + index as f64 * 1.0e-12)
            .collect::<Vec<_>>();
        // Neighbors keep the sample gap within its cap after removing a
        // breakpoint, so the test isolates mandatory breakpoint retention.
        for point in emitted
            .inputs()
            .iter()
            .flat_map(|input| input.curve_v().points())
        {
            if point.t_s() >= start_s && point.t_s() <= end_s {
                let before_s = point.t_s() - 5.0e-13;
                let after_s = point.t_s() + 5.0e-13;
                if before_s >= start_s {
                    times_s.push(before_s);
                }
                if after_s <= end_s {
                    times_s.push(after_s);
                }
            }
        }
        retained_times_with_breakpoints(inputs, profile, case, times_s)
    }

    fn large_origin_times_with_breakpoints(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
    ) -> Vec<f64> {
        let grid = profile.event_grid(case.id().event()).unwrap();
        let start_s = grid.nominal_event_origin_s() + grid.analysis_window().start_s();
        let end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
        let mut times_s = vec![start_s];
        let mut current_s = start_s;
        loop {
            let next_s = f64::from_bits(current_s.to_bits() + 16);
            if next_s >= end_s {
                break;
            }
            times_s.push(next_s);
            current_s = next_s;
        }
        times_s.push(grid.nominal_event_origin_s());
        times_s.push(end_s);
        let emitted = crate::cell_current::deck::emitted_input_waveforms(inputs, profile, case, 0)
            .expect("synthetic inputs are emitted");
        for input in emitted.inputs() {
            for point in input.curve_v().points() {
                if point.t_s() >= start_s && point.t_s() <= end_s {
                    times_s.push(point.t_s());
                }
            }
        }
        times_s.sort_by(|left, right| left.total_cmp(right));
        times_s.dedup_by(|left, right| left.to_bits() == right.to_bits());
        times_s
    }

    fn retained_times_with_breakpoints(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        case: &Case,
        mut times_s: Vec<f64>,
    ) -> Vec<f64> {
        let grid = profile.event_grid(case.id().event()).unwrap();
        let start_s = grid.nominal_event_origin_s() + grid.analysis_window().start_s();
        let end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
        let emitted = crate::cell_current::deck::emitted_input_waveforms(inputs, profile, case, 0)
            .expect("synthetic inputs are emitted");
        for input in emitted.inputs() {
            for point in input.curve_v().points() {
                if point.t_s() >= start_s && point.t_s() <= end_s {
                    times_s.push(point.t_s());
                }
            }
        }
        times_s.sort_by(|left, right| left.total_cmp(right));
        times_s.dedup_by(|left, right| super::within_roundoff(*left, *right));
        times_s
    }

    fn storage_case(inputs: &InputManifest) -> Case {
        let event = inputs
            .events()
            .iter()
            .find(|event| {
                event.cell() == crate::cell_current::Cell::Edfxtp1
                    && event.changed() == crate::cell_current::Pin::D
                    && event.edge() == crate::cell_current::Edge::Rise
                    && event.q_before() == Some(crate::cell_current::Bit::Low)
                    && event.before()
                        == [
                            (crate::cell_current::Pin::Clk, crate::cell_current::Bit::Low),
                            (crate::cell_current::Pin::D, crate::cell_current::Bit::Low),
                            (crate::cell_current::Pin::De, crate::cell_current::Bit::Low),
                        ]
            })
            .expect("storage event with an internal clock preparation exists");
        cases(inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .find(|case| case.id().event() == event.id())
            .expect("storage calibration case exists")
    }

    fn maximum_slew_case(inputs: &InputManifest) -> Case {
        let event_id = inputs
            .events()
            .first()
            .expect("synthetic manifest has canonical events")
            .id();
        cases(inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .find(|case| case.id().event() == event_id && case.id().slew_index() == 2)
            .expect("maximum-slew calibration case exists")
    }

    fn replace_raw_vector_value(
        raw: &[u8],
        point_index: usize,
        vector_index: usize,
        replacement: f64,
    ) -> Vec<u8> {
        let text = std::str::from_utf8(raw).expect("synthetic raw is UTF-8");
        let mut lines = text
            .split_inclusive('\n')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let variable_count = lines
            .iter()
            .find_map(|line| line.strip_prefix("No. Variables: "))
            .expect("synthetic raw declares variables")
            .trim()
            .parse::<usize>()
            .expect("synthetic variable count is decimal");
        let values_start = lines
            .iter()
            .position(|line| line == "Values:\n")
            .expect("synthetic raw has a values section");
        let line_index = values_start + 1 + point_index * (variable_count + 1) + vector_index;
        assert!(lines[line_index].starts_with('\t'));
        lines[line_index] = format!("\t{replacement:.17e}\n");
        lines.concat().into_bytes()
    }

    fn normal_raw() -> Vec<u8> {
        raw_trace(
            &[0.0, 0.0, 0.0, 0.0, 0.9, 1.8, 1.8, 1.8],
            &[1.8, 1.8, 1.8, 1.8, 0.9, 0.0, 0.0, 0.0],
            &[-1.0, -1.0, -1.0, -1.0, -2.0, -3.0, -3.0, -3.0],
        )
    }

    fn initial_control_raw(source_current_a: f64) -> Vec<u8> {
        raw_trace(&[0.0; 8], &[1.8; 8], &[source_current_a; 8])
    }

    fn final_control_raw(source_current_a: f64) -> Vec<u8> {
        raw_trace(&[1.8; 8], &[0.0; 8], &[source_current_a; 8])
    }

    const MEASURED_RAMP_HALF_S: f64 = (1.0e-12 / (0.8 - 0.2)) / 2.0;
    const TRACE_TIMES_S: [f64; 8] = [
        2.0e-9,
        3.0e-9,
        3.5e-9,
        4.0e-9 - MEASURED_RAMP_HALF_S,
        4.0e-9,
        4.0e-9 + MEASURED_RAMP_HALF_S,
        5.0e-9,
        6.0e-9,
    ];

    fn hash(character: char) -> Sha256 {
        Sha256::try_new(std::iter::repeat_n(character, 64).collect(), "test hash")
            .expect("valid test hash")
    }
}
