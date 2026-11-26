use super::types::{
    CellMetadata, EmittedInputWaveforms, EventGrid, IncludeKind, InputManifest, ReferenceProfile,
    Sha256,
};
use super::{
    events, Bit, Case, CaseId, CaseKind, Curve, Edge, Error, Event, InputVoltage, Pin, Point,
    Result,
};
use sha2::{Digest, Sha256 as DigestSha256};
use std::fmt::Write;

/// An opaque binding between one canonical invocation and the exact bytes
/// rendered for it.  Its fields and constructor stay private to this module:
/// callers can obtain one only from `render_checked_deck`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CanonicalInvocation {
    source_sha256: Sha256,
    profile_sha256: Sha256,
    tool_sha256: Sha256,
    case_id: CaseId,
    cell: super::Cell,
    level: u8,
    emitted_inputs: EmittedInputWaveforms,
    deck_sha256: Sha256,
    nominal_event_origin_s: f64,
    // Held-out sets share case IDs, so the physical point is bound as well.
    slew_s: f64,
    load_f: f64,
}

impl CanonicalInvocation {
    /// True only for the exact physical point this deck was rendered for.
    pub(crate) fn matches_case_coordinates(&self, case: &Case) -> bool {
        self.slew_s.to_bits() == case.slew_s().to_bits()
            && self.load_f.to_bits() == case.load_f().to_bits()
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

    pub(crate) fn case_id(&self) -> &CaseId {
        &self.case_id
    }

    pub(crate) fn cell(&self) -> super::Cell {
        self.cell
    }

    pub(crate) fn level(&self) -> u8 {
        self.level
    }

    pub(crate) fn emitted_inputs(&self) -> &EmittedInputWaveforms {
        &self.emitted_inputs
    }

    pub(crate) fn deck_sha256(&self) -> &Sha256 {
        &self.deck_sha256
    }

    pub(crate) fn nominal_event_origin_s(&self) -> f64 {
        self.nominal_event_origin_s
    }
}

/// Exact rendered deck bytes plus their opaque canonical invocation proof.
/// Task 8 can write these bytes and then transfer the proof to `RunContext`.
#[derive(Debug, Clone)]
pub(crate) struct RenderedDeck {
    deck: String,
    invocation: CanonicalInvocation,
}

impl RenderedDeck {
    pub(crate) fn bytes(&self) -> &[u8] {
        self.deck.as_bytes()
    }

    pub(crate) fn text(&self) -> &str {
        &self.deck
    }

    pub(crate) fn into_invocation(self) -> CanonicalInvocation {
        self.invocation
    }

    fn into_deck(self) -> String {
        self.deck
    }
}

pub fn render_deck(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
) -> Result<String> {
    Ok(render_checked_deck(inputs, profile, case, level)?.into_deck())
}

/// Render the one canonical deck for the validated manifest, case, profile,
/// and level, and return the sole proof that may create a production
/// `RunContext` for it.
pub(crate) fn render_checked_deck(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
) -> Result<RenderedDeck> {
    profile.verify_inputs(inputs)?;
    let level_u8 = u8::try_from(level)
        .map_err(|_| Error::case("canonical invocation level must fit in u8"))?;
    profile.level(level)?;
    let waveforms = emitted_input_waveforms(inputs, profile, case, level)?;
    let deck = render_deck_with_waveforms(inputs, profile, case, level, &waveforms)?;
    if inputs.native_input_recipe().is_some() {
        verify_r2_maximum_timestep_deck(&deck, inputs, profile, case, level)?;
    }
    let event = inputs
        .events()
        .iter()
        .find(|event| event.id() == case.id().event())
        .ok_or_else(|| Error::case("case event is absent from the validated input manifest"))?;
    let origin_s = profile.event_grid(event.id())?.nominal_event_origin_s();
    let deck_sha256 = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(deck.as_bytes())),
        "canonical rendered deck sha256",
    )?;
    Ok(RenderedDeck {
        deck,
        invocation: CanonicalInvocation {
            source_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256: profile.profile_sha256().clone(),
            tool_sha256: inputs.ngspice().executable_sha256().clone(),
            case_id: case.id().clone(),
            cell: event.cell(),
            level: level_u8,
            emitted_inputs: waveforms,
            deck_sha256,
            nominal_event_origin_s: origin_s,
            slew_s: case.slew_s(),
            load_f: case.load_f(),
        },
    })
}

/// Bind R2's requested transient step cap to the exact canonical deck text.
/// The checked runner ties this deck hash to the on-disk child input before
/// and after launch; strict raw parsing separately proves every emitted gap.
pub(crate) fn verify_r2_maximum_timestep_deck(
    deck: &str,
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
) -> Result<()> {
    if inputs.format_version() != 2 || inputs.native_input_recipe().is_none() {
        return Err(Error::case(
            "R2 maximum-step deck binding requires the reviewed native input recipe",
        ));
    }
    profile.verify_inputs(inputs)?;
    let settings = profile.level(level)?;
    let grid = profile.event_grid(case.id().event())?;
    let simulation_end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
    if !simulation_end_s.is_finite() || simulation_end_s <= 0.0 {
        return Err(Error::case(
            "R2 maximum-step deck binding has an invalid simulation end",
        ));
    }
    let expected = format!(
        ".tran {} {} {} {}",
        spice_number(settings.maximum_timestep_s())?,
        spice_number(simulation_end_s)?,
        spice_number(0.0)?,
        spice_number(settings.maximum_timestep_s())?,
    );
    let transient_lines = deck
        .lines()
        .filter(|line| line.starts_with(".tran "))
        .collect::<Vec<_>>();
    if transient_lines.as_slice() != [expected.as_str()] {
        return Err(Error::case(
            "R2 maximum-step deck binding requires exactly the canonical .tran tstep tstop 0 tmax line",
        ));
    }
    Ok(())
}

fn render_deck_with_waveforms(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
    waveforms: &EmittedInputWaveforms,
) -> Result<String> {
    let event = inputs
        .events()
        .iter()
        .find(|event| event.id() == case.id().event())
        .ok_or_else(|| Error::case("case event is absent from the validated input manifest"))?;
    let metadata = inputs
        .cells()
        .iter()
        .find(|metadata| metadata.cell() == event.cell())
        .ok_or_else(|| Error::case("case cell is absent from the validated metadata"))?;
    let grid = profile.event_grid(event.id())?;
    let settings = profile.level(level)?;
    let simulation_end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
    if !simulation_end_s.is_finite() || simulation_end_s <= 0.0 {
        return Err(Error::case(
            "profile simulation end is not positive and finite",
        ));
    }

    let mut deck = String::new();
    writeln!(deck, "* PowerScope controlled cell-current experiment")
        .expect("String writes are infallible");
    writeln!(
        deck,
        "* nominal_event_origin_s={}",
        spice_number(grid.nominal_event_origin_s())?
    )
    .expect("String writes are infallible");
    let native_recipe = inputs.native_input_recipe();
    if let Some(recipe) = native_recipe {
        writeln!(deck, ".option {}", recipe.scale_option()).expect("String writes are infallible");
    }
    for entry in inputs.include_recipe() {
        let source_path = match native_recipe {
            Some(recipe) => format!(
                "{}/{}",
                recipe.staged_source_root().as_str(),
                entry.relative_path().as_str()
            ),
            None => entry.relative_path().as_str().to_owned(),
        };
        match entry.directive() {
            IncludeKind::Include => {
                writeln!(deck, ".include \"{source_path}\"").expect("String writes are infallible");
            }
            IncludeKind::Lib => {
                let section = entry
                    .section()
                    .ok_or_else(|| Error::case("validated .lib recipe has no TT section"))?;
                writeln!(deck, ".lib \"{source_path}\" {section}",)
                    .expect("String writes are infallible");
            }
        }
    }
    writeln!(deck, ".temp 25").expect("String writes are infallible");
    let mut relative_tolerance = spice_number(
        super::process::calibration_relative_tolerance_for_invocation(
            profile,
            level,
            Some(event.cell()),
            Some(case.id().kind()),
        )?,
    )?;
    if !(profile.nand_baseline_calibration() && event.cell() == super::Cell::Nand2_1)
        && (profile
            .full51_precision_arm()
            .is_some_and(|arm| arm.is_relative_candidate())
            || profile.cell_truncation_calibration()
            || profile.clock_truncation_calibration()
            || profile.clock_balance_calibration()
            || profile.clock_selective_midpoint_calibration())
    {
        // The approved proposal uses Python's zero-padded exponent. Keep its
        // exact deck bytes without changing any legacy profile's formatting.
        let (mantissa, exponent) = relative_tolerance
            .rsplit_once('e')
            .ok_or_else(|| Error::case("relative precision exponent is absent"))?;
        let exponent: i32 = exponent
            .parse()
            .map_err(|_| Error::case("relative precision exponent is invalid"))?;
        relative_tolerance = format!("{mantissa}e{exponent:+03}");
    }
    writeln!(
        deck,
        ".option method={} reltol={} abstol={}",
        super::process::calibration_method_for_invocation(
            profile,
            level,
            Some(event.cell()),
            Some(case.id().kind()),
        )?
        .as_spice(),
        relative_tolerance,
        spice_number(settings.absolute_tolerance_a())?,
    )
    .expect("String writes are infallible");
    if let Some((charge_c, voltage_v, truncation)) = super::process::calibration_precision_for_case(
        profile,
        level,
        Some(event.cell()),
        Some(case.id().kind()),
        Some(case.id()),
    )? {
        writeln!(
            deck,
            ".option chgtol={} vntol={} trtol={}",
            spice_number(charge_c)?,
            spice_number(voltage_v)?,
            spice_number(truncation)?,
        )
        .expect("String writes are infallible");
    }
    if let Some(order) = super::process::calibration_order_for_invocation(
        profile,
        Some(event.cell()),
        Some(case.id().kind()),
    )? {
        writeln!(deck, ".option maxord={order}").expect("String writes are infallible");
    }
    if let Some(damping) = super::process::calibration_trapezoidal_damping(profile) {
        writeln!(deck, ".option xmu={}", spice_number(damping)?)
            .expect("String writes are infallible");
    }
    if let Some(limit) = super::process::calibration_iteration_limit_for_invocation(
        profile,
        level,
        Some(event.cell()),
        Some(case.id().kind()),
    )? {
        writeln!(deck, ".option itl4={limit}").expect("String writes are infallible");
    }
    writeln!(
        deck,
        "V_VPWR VPWR 0 DC {}",
        spice_number(metadata.supply_v())?
    )
    .expect("String writes are infallible");
    writeln!(deck, "V_VPB VPB VPWR DC 0").expect("String writes are infallible");
    writeln!(deck, "V_VGND VGND 0 DC 0").expect("String writes are infallible");
    writeln!(deck, "V_VNB VNB VGND DC 0").expect("String writes are infallible");
    for waveform in waveforms.inputs() {
        let points = waveform.curve_v().points();
        write!(
            deck,
            "V_IN_{} {} 0 ",
            waveform.pin().as_str(),
            waveform.pin().as_str()
        )
        .expect("String writes are infallible");
        if points
            .iter()
            .all(|point| point.value() == points[0].value())
        {
            writeln!(deck, "DC {}", spice_number(points[0].value())?)
                .expect("String writes are infallible");
        } else {
            write!(deck, "PWL(").expect("String writes are infallible");
            for (index, point) in points.iter().enumerate() {
                if index > 0 {
                    write!(deck, " ").expect("String writes are infallible");
                }
                write!(
                    deck,
                    "{} {}",
                    spice_number(point.t_s())?,
                    spice_number(point.value())?,
                )
                .expect("String writes are infallible");
            }
            writeln!(deck, ")").expect("String writes are infallible");
        }
    }
    let ports = metadata
        .port_order()
        .iter()
        .map(|port| instance_node(port, event))
        .collect::<Result<Vec<_>>>()?;
    writeln!(deck, "XUUT {} {}", ports.join(" "), metadata.subcircuit())
        .expect("String writes are infallible");
    writeln!(deck, "C_LOAD OUT 0 {}", spice_number(case.load_f())?)
        .expect("String writes are infallible");
    if native_recipe.is_some() {
        // The PM3 source places the diagnostic MOS models inside their device
        // subcircuits. These grounded instances therefore enter the device
        // model scope without touching VPWR, VGND, or the DUT.
        writeln!(
            deck,
            "XPOWERSCOPE_N_SCALE 0 0 0 0 sky130_fd_pr__nfet_01v8 l=1 w=1"
        )
        .expect("String writes are infallible");
        writeln!(
            deck,
            "XPOWERSCOPE_P_SCALE 0 0 0 0 sky130_fd_pr__pfet_01v8_hvt l=1 w=1"
        )
        .expect("String writes are infallible");
    }
    writeln!(
        deck,
        ".tran {} {} {} {}",
        spice_number(settings.maximum_timestep_s())?,
        spice_number(simulation_end_s)?,
        spice_number(0.0)?,
        spice_number(settings.maximum_timestep_s())?,
    )
    .expect("String writes are infallible");
    let use_klu = super::process::calibration_klu_for_case(
        profile,
        Some(event.cell()),
        Some(case.id().kind()),
        Some(case.id()),
    )?;
    #[cfg(test)]
    let use_klu = use_klu || replay_klu_override::get();
    if use_klu {
        writeln!(deck, ".option klu").expect("String writes are infallible");
    }
    writeln!(deck, ".control").expect("String writes are infallible");
    writeln!(
        deck,
        "set filetype={}",
        if profile.binary_native_raw() {
            "binary"
        } else {
            "ascii"
        }
    )
    .expect("String writes are infallible");
    writeln!(deck, "set rawfileprec=17").expect("String writes are infallible");
    if native_recipe.is_some() {
        writeln!(deck, "set altshow").expect("String writes are infallible");
    }
    let device_bypass = super::process::calibration_device_bypass_for_case(
        profile,
        level,
        Some(event.cell()),
        Some(case.id().kind()),
        Some(case.id()),
    )?;
    if let Some(enabled) = device_bypass {
        writeln!(deck, "option bypass={}", i32::from(enabled))
            .expect("String writes are infallible");
    }
    writeln!(deck, "run").expect("String writes are infallible");
    if native_recipe.is_some() {
        writeln!(deck, "echo POWERSCOPE_NATIVE_DIAGNOSTIC_BEGIN")
            .expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_VERSION").expect("String writes are infallible");
        writeln!(deck, "version -v").expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_OPTIONS").expect("String writes are infallible");
        writeln!(deck, "option").expect("String writes are infallible");
        if device_bypass.is_some() {
            // This is the front-end variable accepted by `option`; pinned
            // ngspice source separately binds its assignment to CKTbypass.
            writeln!(deck, "echo bypass = $bypass").expect("String writes are infallible");
        }
        writeln!(deck, "echo POWERSCOPE_NATIVE_COMPATIBILITY")
            .expect("String writes are infallible");
        writeln!(deck, "echo $ngbehavior").expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_SCALE").expect("String writes are infallible");
        writeln!(deck, "echo $scale").expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_N_SHOW").expect("String writes are infallible");
        writeln!(
            deck,
            "show m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8 : l w nf"
        )
        .expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_P_SHOW").expect("String writes are infallible");
        writeln!(
            deck,
            "show m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt : l w nf"
        )
        .expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_N_SHOWMOD").expect("String writes are infallible");
        writeln!(
            deck,
            "showmod m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8 : version tnom u0"
        )
        .expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_P_SHOWMOD").expect("String writes are infallible");
        writeln!(
            deck,
            "showmod m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt : version tnom u0"
        )
        .expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_NATIVE_DIAGNOSTIC_END")
            .expect("String writes are infallible");
    } else {
        writeln!(deck, "echo POWERSCOPE_OPTION_DIAGNOSTIC_BEGIN")
            .expect("String writes are infallible");
        writeln!(deck, "option").expect("String writes are infallible");
        writeln!(deck, "echo POWERSCOPE_OPTION_DIAGNOSTIC_END")
            .expect("String writes are infallible");
    }
    write!(deck, "write trace.raw time i(v_vpwr) v(out)").expect("String writes are infallible");
    for waveform in waveforms.inputs() {
        write!(deck, " v({})", waveform.pin().as_str().to_ascii_lowercase())
            .expect("String writes are infallible");
    }
    writeln!(deck).expect("String writes are infallible");
    writeln!(deck, ".endc").expect("String writes are infallible");
    writeln!(deck, ".end").expect("String writes are infallible");
    Ok(deck)
}

pub(crate) fn emitted_input_waveforms(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    case: &Case,
    level: usize,
) -> Result<EmittedInputWaveforms> {
    profile.verify_inputs(inputs)?;
    profile.level(level)?;
    let event = inputs
        .events()
        .iter()
        .find(|event| event.id() == case.id().event())
        .ok_or_else(|| Error::case("case event is absent from the validated input manifest"))?;
    let canonical_case = events::cases(inputs, case.id().kind())?
        .into_iter()
        .find(|candidate| candidate.id() == case.id())
        .ok_or_else(|| Error::case("case id is absent from the canonical input grid"))?;
    if canonical_case.slew_s().to_bits() != case.slew_s().to_bits()
        || canonical_case.load_f().to_bits() != case.load_f().to_bits()
    {
        return Err(Error::case(
            "case physical slew/load values do not match the canonical input grid",
        ));
    }
    let metadata = inputs
        .cells()
        .iter()
        .find(|metadata| metadata.cell() == event.cell())
        .ok_or_else(|| Error::case("case cell is absent from the validated metadata"))?;
    let grid = profile.event_grid(event.id())?;
    let sources = input_waveforms(
        event,
        case.id().kind(),
        metadata,
        case,
        grid,
        profile.preparation_guard_s(grid),
    )?;
    let inputs = sources
        .into_iter()
        .map(|source| {
            let points = source
                .points
                .into_iter()
                .map(|point| Point::try_new(point.t_s, point.voltage_v))
                .collect::<Result<Vec<_>>>()?;
            let curve = Curve::new(points)?;
            let curve = if super::process::breakpoint_r2_profile(profile) {
                with_breakpoint_guards(curve, profile, event.cell(), case.id().kind())?
            } else {
                curve
            };
            InputVoltage::try_new(source.pin, curve)
        })
        .collect::<Result<Vec<_>>>()?;
    EmittedInputWaveforms::try_new(case.id().clone(), inputs)
}

// Collinear points preserve the source waveform while giving all refinement
// levels the same nearby breakpoints around each ramp corner. The simulator
// otherwise scales its first post-corner step with the preceding timestep.
fn with_breakpoint_guards(
    curve: Curve,
    profile: &ReferenceProfile,
    cell: super::Cell,
    kind: super::CaseKind,
) -> Result<Curve> {
    let guard_s = super::process::calibration_breakpoint_guard_for_invocation(
        profile,
        Some(cell),
        Some(kind),
    )?;
    #[cfg(test)]
    let guard_s = replay_guard_override::get().unwrap_or(guard_s);
    with_breakpoint_guard_width(curve, guard_s)
}

fn with_breakpoint_guard_width(curve: Curve, guard_s: f64) -> Result<Curve> {
    let mut times = curve.points().iter().map(Point::t_s).collect::<Vec<_>>();
    for points in curve.points().windows(3) {
        let corner = points[1].t_s();
        let before = corner - guard_s;
        let after = corner + guard_s;
        if before <= points[0].t_s()
            || after >= points[2].t_s()
            || before >= corner
            || after <= corner
        {
            return Err(Error::case(
                "calibration breakpoint guards do not fit the source interval",
            ));
        }
        times.extend([before, after]);
    }
    times.sort_by(f64::total_cmp);
    Curve::new(
        times
            .into_iter()
            .map(|time| Point::try_new(time, curve.value_at(time)?))
            .collect::<Result<Vec<_>>>()?,
    )
}

/// Diagnostic matrix-solver experiment; never changes production deck emission.
#[cfg(test)]
pub(crate) mod replay_klu_override {
    use std::cell::Cell;
    thread_local! {
        static ENABLED: Cell<bool> = const { Cell::new(false) };
    }
    pub(crate) struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            ENABLED.with(|value| value.set(self.0));
        }
    }
    pub(crate) fn enable() -> Reset {
        Reset(ENABLED.with(|value| value.replace(true)))
    }
    pub(crate) fn get() -> bool {
        ENABLED.with(Cell::get)
    }
}

/// Local saved-replay experiments only; absent from every non-test runner.
#[cfg(test)]
pub(crate) mod replay_guard_override {
    use std::cell::Cell;

    thread_local! {
        static GUARD_S: Cell<Option<f64>> = const { Cell::new(None) };
    }

    pub(crate) struct Reset(Option<f64>);

    impl Drop for Reset {
        fn drop(&mut self) {
            GUARD_S.with(|value| value.set(self.0));
        }
    }

    pub(crate) fn enable(guard_s: f64) -> Reset {
        assert!(guard_s.is_finite() && guard_s > 0.0);
        Reset(GUARD_S.with(|value| value.replace(Some(guard_s))))
    }

    pub(crate) fn get() -> Option<f64> {
        GUARD_S.with(Cell::get)
    }
}

#[derive(Debug, Clone, Copy)]
struct WavePoint {
    t_s: f64,
    voltage_v: f64,
}

#[derive(Debug, Clone)]
struct InputWaveform {
    pin: Pin,
    points: Vec<WavePoint>,
}

fn input_waveforms(
    event: &Event,
    kind: CaseKind,
    metadata: &CellMetadata,
    case: &Case,
    grid: &EventGrid,
    preparation_guard_s: f64,
) -> Result<Vec<InputWaveform>> {
    let mut sources = event
        .before()
        .iter()
        .map(|(pin, _)| InputWaveform {
            pin: *pin,
            points: vec![WavePoint {
                t_s: 0.0,
                voltage_v: 0.0,
            }],
        })
        .collect::<Vec<_>>();
    let mut states = event
        .before()
        .iter()
        .map(|(pin, _)| (*pin, Bit::Low))
        .collect::<Vec<_>>();
    let mut moves = match kind {
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
            events::prepare(event, grid.preparation_settle_s())?
        }
        CaseKind::CalibrationInitialControl
        | CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::PilotInitialControl
        | CaseKind::PilotFinalControl => {
            events::prepare_control(event, kind, grid.preparation_settle_s())?
        }
    };
    let measurement_move = match kind {
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => Some(
            moves
                .pop()
                .ok_or_else(|| Error::case("event preparation is missing its measured move"))?,
        ),
        _ => None,
    };
    if let Some(input_move) = measurement_move {
        if input_move.pin() != event.changed()
            || input_move.from() != bit_before(event, event.changed())
            || input_move.to() != bit_after(event, event.changed())
        {
            return Err(Error::case(
                "event preparation did not end with the declared measured input move",
            ));
        }
    }
    // The guard ends preparation before analysis while move spacing and ramps
    // continue to use preparation_settle_s. The new exact profile increases only
    // this quiet interval; measured transitions keep their original times.
    let preparation_complete_s =
        grid.nominal_event_origin_s() + grid.analysis_window().start_s() - preparation_guard_s;
    let preparation_offset_s = match moves.last() {
        Some(last) => preparation_complete_s - last.at_s(),
        None => 0.0,
    };
    if !preparation_offset_s.is_finite() || preparation_offset_s < 0.0 {
        return Err(Error::case(
            "profile origin does not leave room for the validated preparation sequence",
        ));
    }
    for input_move in &moves {
        let source = sources
            .iter_mut()
            .find(|source| source.pin == input_move.pin())
            .ok_or_else(|| Error::case("preparation changes an undeclared logical input"))?;
        let state = states
            .iter_mut()
            .find(|(pin, _)| *pin == input_move.pin())
            .ok_or_else(|| Error::case("preparation changes an undeclared logical input"))?;
        if state.1 != input_move.from() {
            return Err(Error::case(
                "preparation source state does not match its declared input move",
            ));
        }
        let end_s = preparation_offset_s + input_move.at_s();
        let previous_s = source
            .points
            .last()
            .expect("waveforms always begin at zero")
            .t_s;
        let ramp_s = (grid.preparation_settle_s() / 10.0).min((end_s - previous_s) / 2.0);
        if !ramp_s.is_finite() || ramp_s <= 0.0 {
            return Err(Error::case(
                "preparation input move has no representable nonzero transition interval",
            ));
        }
        push_transition(
            source,
            end_s - ramp_s,
            end_s,
            bit_voltage(state.1, metadata.supply_v()),
            bit_voltage(input_move.to(), metadata.supply_v()),
        )?;
        state.1 = input_move.to();
    }
    if let Some(input_move) = measurement_move {
        let source = sources
            .iter_mut()
            .find(|source| source.pin == input_move.pin())
            .ok_or_else(|| Error::case("measured move changes an undeclared logical input"))?;
        let state = states
            .iter_mut()
            .find(|(pin, _)| *pin == input_move.pin())
            .ok_or_else(|| Error::case("measured move changes an undeclared logical input"))?;
        if state.1 != input_move.from() {
            return Err(Error::case(
                "prepared measured input does not have its declared before state",
            ));
        }
        let thresholds = match event.edge() {
            Edge::Rise => metadata.rise_slew_thresholds(),
            Edge::Fall => metadata.fall_slew_thresholds(),
        };
        let full_ramp_s = case.slew_s() / (thresholds.high_fraction() - thresholds.low_fraction());
        if !full_ramp_s.is_finite() || full_ramp_s <= 0.0 {
            return Err(Error::case(
                "full input ramp duration is not positive and finite",
            ));
        }
        let start_s = grid.nominal_event_origin_s() - full_ramp_s / 2.0;
        let end_s = grid.nominal_event_origin_s() + full_ramp_s / 2.0;
        push_transition(
            source,
            start_s,
            end_s,
            bit_voltage(state.1, metadata.supply_v()),
            bit_voltage(input_move.to(), metadata.supply_v()),
        )?;
        state.1 = input_move.to();
    }
    let expected_after = !matches!(
        kind,
        CaseKind::CalibrationInitialControl
            | CaseKind::HeldOutInitialControl
            | CaseKind::PilotInitialControl
    );
    for ((pin, state), source) in states.iter().zip(sources.iter_mut()) {
        if *state != expected_bit(event, *pin, expected_after) {
            return Err(Error::case(
                "preparation sources do not reach the event/control target state",
            ));
        }
        let end_s = grid.nominal_event_origin_s() + grid.analysis_window().end_s();
        let last = source
            .points
            .last()
            .expect("waveforms always begin at zero");
        if end_s <= last.t_s {
            return Err(Error::case(
                "profile analysis window ends before a generated input transition",
            ));
        }
        source.points.push(WavePoint {
            t_s: end_s,
            voltage_v: last.voltage_v,
        });
    }
    Ok(sources)
}

fn push_transition(
    waveform: &mut InputWaveform,
    start_s: f64,
    end_s: f64,
    before_v: f64,
    after_v: f64,
) -> Result<()> {
    if !start_s.is_finite() || !end_s.is_finite() || start_s >= end_s {
        return Err(Error::case("generated input transition times are invalid"));
    }
    let previous = waveform
        .points
        .last()
        .expect("waveforms always begin at zero");
    if start_s <= previous.t_s || before_v != previous.voltage_v {
        return Err(Error::case(
            "generated input transition does not continue a stable source waveform",
        ));
    }
    waveform.points.push(WavePoint {
        t_s: start_s,
        voltage_v: before_v,
    });
    waveform.points.push(WavePoint {
        t_s: end_s,
        voltage_v: after_v,
    });
    Ok(())
}

fn bit_before(event: &Event, pin: Pin) -> Bit {
    event
        .before()
        .iter()
        .find_map(|(candidate, bit)| (*candidate == pin).then_some(*bit))
        .expect("validated event has every logical pin")
}

fn bit_after(event: &Event, pin: Pin) -> Bit {
    if pin == event.changed() {
        match event.edge() {
            Edge::Rise => Bit::High,
            Edge::Fall => Bit::Low,
        }
    } else {
        bit_before(event, pin)
    }
}

fn expected_bit(event: &Event, pin: Pin, after: bool) -> Bit {
    if after {
        bit_after(event, pin)
    } else {
        bit_before(event, pin)
    }
}

fn bit_voltage(bit: Bit, supply_v: f64) -> f64 {
    match bit {
        Bit::Low => 0.0,
        Bit::High => supply_v,
    }
}

fn instance_node(port: &str, event: &Event) -> Result<String> {
    if event.before().iter().any(|(pin, _)| pin.as_str() == port) {
        return Ok(port.to_owned());
    }
    match port {
        "VGND" | "VNB" | "VPB" | "VPWR" => Ok(port.to_owned()),
        "Y" | "X" | "Q" => Ok("OUT".into()),
        _ => Err(Error::case(format!(
            "validated cell port {port} is not a logical input, supply, well, or output"
        ))),
    }
}

fn spice_number(value: f64) -> Result<String> {
    if !value.is_finite() {
        return Err(Error::case("deck number is not finite"));
    }
    Ok(format!("{value:.17e}"))
}

#[cfg(test)]
mod tests {
    use super::{
        emitted_input_waveforms, render_checked_deck, render_deck, verify_r2_maximum_timestep_deck,
    };
    use crate::cell_current::types::{
        ControlNumericalBudgets, EventGrid, EventNumericalBudgets, InputManifest,
        IntegrationMethod, ReferenceProfile, RefinementLevel, SettlingLimits, Sha256, SignalFloors,
        StaticControlRecipe, StaticControlState, TraceLimits, Window,
    };
    use crate::cell_current::{cases, Case, CaseKind};
    use sha2::{Digest, Sha256 as DigestSha256};
    use std::{fs, path::Path};

    #[test]
    fn replay_relative_override_changes_only_reltol_and_resets() {
        use crate::cell_current::process::replay_relative_override;
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-guard20fs-provisional.json"), &inputs).unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let all = cases(&inputs, kind).unwrap();
            for (event, slew, load) in [
                (75, 0, 1),
                (35, 0, 3),
                (75, 0, 6),
                (32, 3, 0),
                (12, 1, 0),
                (27, 1, 0),
                (75, 0, 2),
            ] {
                let case = all
                    .iter()
                    .find(|c| {
                        c.id().event().get() == event
                            && c.id().slew_index() == slew
                            && c.id().load_index() == load
                    })
                    .unwrap();
                for level in 0..3 {
                    let before = render_checked_deck(&inputs, &profile, case, level).unwrap();
                    let after = {
                        let _reset = replay_relative_override::enable();
                        render_checked_deck(&inputs, &profile, case, level).unwrap()
                    };
                    let old = format!("reltol={}", super::spice_number(1e-5).unwrap());
                    let new = format!("reltol={}", super::spice_number(1e-6).unwrap());
                    let text = std::str::from_utf8(before.bytes()).unwrap();
                    assert_eq!(text.matches(&old).count(), 1);
                    assert_eq!(text.replace(&old, &new).as_bytes(), after.bytes());
                    assert_eq!(replay_relative_override::get(), None);
                    assert_eq!(
                        before.bytes(),
                        render_checked_deck(&inputs, &profile, case, level)
                            .unwrap()
                            .bytes()
                    );
                }
            }
        }
    }

    #[test]
    fn replay_integration_override_changes_only_method_order_and_resets() {
        use crate::cell_current::process::replay_integration_override as setting;
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-cell-policy-provisional.json"
        ), &inputs).unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for case in cases(&inputs, kind).unwrap().into_iter().filter(|c| {
                [(2, 0, 2), (5, 4, 6)].contains(&(
                    c.id().event().get(),
                    c.id().slew_index(),
                    c.id().load_index(),
                ))
            }) {
                for level in 0..3 {
                    let original = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                    for order in [1, 2] {
                        let changed = {
                            let _reset = setting::enable(order);
                            assert_eq!(setting::get(), Some(order));
                            assert_eq!(std::thread::spawn(setting::get).join().unwrap(), None);
                            render_checked_deck(&inputs, &profile, &case, level).unwrap()
                        };
                        assert_eq!(setting::get(), None);
                        let expected = original
                            .text()
                            .replace("method=gear ", "method=trap ")
                            .replace(
                                ".option itl4=",
                                &format!(".option maxord={order}\n.option itl4="),
                            );
                        assert_eq!(changed.bytes(), expected.as_bytes());
                        assert_eq!(
                            original.bytes(),
                            render_checked_deck(&inputs, &profile, &case, level)
                                .unwrap()
                                .bytes()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn replay_klu_override_changes_only_solver_and_resets() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(include_bytes!(
            "../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-recovery-charge4-provisional.json"
        ), &inputs).unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = cases(&inputs, kind)
                .unwrap()
                .into_iter()
                .find(|c| {
                    c.id().event().get() == 2
                        && c.id().slew_index() == 3
                        && c.id().load_index() == 3
                })
                .unwrap();
            for level in 0..3 {
                let original = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let changed = {
                    let _reset = super::replay_klu_override::enable();
                    assert!(super::replay_klu_override::get());
                    assert!(!std::thread::spawn(super::replay_klu_override::get)
                        .join()
                        .unwrap());
                    render_checked_deck(&inputs, &profile, &case, level).unwrap()
                };
                assert!(!super::replay_klu_override::get());
                assert_eq!(
                    original.bytes(),
                    render_checked_deck(&inputs, &profile, &case, level)
                        .unwrap()
                        .bytes()
                );
                let expected = String::from_utf8(original.bytes().to_vec())
                    .unwrap()
                    .replace(".control\n", ".option klu\n.control\n");
                assert_eq!(changed.bytes(), expected.as_bytes());
            }
        }
    }

    #[test]
    fn replay_guard_override_changes_only_knots_and_resets() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            include_bytes!("../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-iterations-1000-provisional.json"),
            &inputs,
        )
        .unwrap();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = cases(&inputs, kind)
                .unwrap()
                .into_iter()
                .find(|case| {
                    case.id().event().get() == 5
                        && case.id().slew_index() == 3
                        && case.id().load_index() == 2
                })
                .unwrap();
            for level in 0..3 {
                let original = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                let changed = {
                    let _reset = super::replay_guard_override::enable(1e-14);
                    assert_eq!(super::replay_guard_override::get(), Some(1e-14));
                    render_checked_deck(&inputs, &profile, &case, level).unwrap()
                };
                assert_eq!(super::replay_guard_override::get(), None);
                let restored = render_checked_deck(&inputs, &profile, &case, level).unwrap();
                assert_eq!(original.bytes(), restored.bytes());
                assert_ne!(original.bytes(), changed.bytes());
                let non_sources = |bytes: &[u8]| {
                    String::from_utf8(bytes.to_vec())
                        .unwrap()
                        .lines()
                        .filter(|line| !line.starts_with("V_IN_"))
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                };
                assert_eq!(non_sources(original.bytes()), non_sources(changed.bytes()));
                for (before, after) in original
                    .invocation
                    .emitted_inputs()
                    .inputs()
                    .iter()
                    .zip(changed.invocation.emitted_inputs().inputs())
                {
                    assert_eq!(before.pin(), after.pin());
                    for point in before
                        .curve_v()
                        .points()
                        .iter()
                        .chain(after.curve_v().points())
                    {
                        let a = before.curve_v().value_at(point.t_s()).unwrap();
                        let b = after.curve_v().value_at(point.t_s()).unwrap();
                        assert!((a - b).abs() < 1e-12, "input waveform changed: {a} vs {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn checked_r2_preparation_covers_the_entire_readiness_inventory() {
        for (input_bytes, profile_bytes) in [
            (
                include_bytes!("../../fixtures/cell-current/input-manifest-r2.json").as_slice(),
                include_bytes!("../../fixtures/cell-current/reference-profile-r2-provisional.json")
                    .as_slice(),
            ),
            (
                include_bytes!("../../fixtures/cell-current/input-manifest-r2-readiness.json")
                    .as_slice(),
                include_bytes!(
                    "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
                )
                .as_slice(),
            ),
            (
                include_bytes!("../../fixtures/cell-current/input-manifest-r2-readiness.json")
                    .as_slice(),
                include_bytes!(
                    "../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
                )
                .as_slice(),
            ),
        ] {
            let inputs = crate::cell_current::parse_inputs(input_bytes).unwrap();
            let profile = crate::cell_current::parse_profile(profile_bytes, &inputs).unwrap();
            let mut rendered_count = 0;
            for kind in [
                CaseKind::Calibration,
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
            ] {
                for case in cases(&inputs, kind)
                    .unwrap()
                    .into_iter()
                    .filter(|case| case.id().slew_index() == 1 && case.id().load_index() == 1)
                {
                    let event = inputs
                        .events()
                        .iter()
                        .find(|event| event.id() == case.id().event())
                        .unwrap();
                    let metadata = inputs
                        .cells()
                        .iter()
                        .find(|cell| cell.cell() == event.cell())
                        .unwrap();
                    let grid = profile.event_grid(event.id()).unwrap();
                    let deadline = grid.nominal_event_origin_s() + grid.analysis_window().start_s()
                        - grid.preparation_settle_s();
                    let thresholds = match event.edge() {
                        crate::cell_current::Edge::Rise => metadata.rise_slew_thresholds(),
                        crate::cell_current::Edge::Fall => metadata.fall_slew_thresholds(),
                    };
                    let half_ramp = case.slew_s()
                        / (thresholds.high_fraction() - thresholds.low_fraction())
                        / 2.0;
                    for level in 0..3 {
                        let rendered = render_checked_deck(&inputs, &profile, &case, level)
                            .unwrap_or_else(|error| {
                                panic!("event {} {kind:?} level {level}: {error}", event.id().get())
                            });
                        let mut measured_transitions = 0;
                        for input in rendered.invocation.emitted_inputs().inputs() {
                            for segment in input.curve_v().points().windows(2) {
                                if segment[0].value() == segment[1].value() {
                                    continue;
                                }
                                if segment[1].t_s() > deadline {
                                    assert_eq!(kind, CaseKind::Calibration);
                                    assert_eq!(input.pin(), event.changed());
                                    assert_eq!(
                                        segment[0].t_s(),
                                        grid.nominal_event_origin_s() - half_ramp
                                    );
                                    assert_eq!(
                                        segment[1].t_s(),
                                        grid.nominal_event_origin_s() + half_ramp
                                    );
                                    measured_transitions += 1;
                                }
                            }
                        }
                        assert_eq!(
                            measured_transitions,
                            usize::from(kind == CaseKind::Calibration)
                        );
                        rendered_count += 1;
                    }
                }
            }
            assert_eq!(rendered_count, 756);
        }
    }

    #[test]
    fn approved_settling_window_preserves_all_readiness_decks() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-readiness.json"
        ))
        .unwrap();
        let old_profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        let settling_profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        let mut compared = 0;
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for case in cases(&inputs, kind)
                .unwrap()
                .into_iter()
                .filter(|case| case.id().slew_index() == 1 && case.id().load_index() == 1)
            {
                for level in 0..3 {
                    assert_eq!(
                        render_checked_deck(&inputs, &old_profile, &case, level)
                            .unwrap()
                            .bytes(),
                        render_checked_deck(&inputs, &settling_profile, &case, level)
                            .unwrap()
                            .bytes()
                    );
                    compared += 1;
                }
            }
        }
        assert_eq!(compared, 756);
    }

    #[test]
    fn checked_r2_preparation_preserves_the_nine_measured_decks() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-readiness.json"
        ))
        .unwrap();
        let profile = crate::cell_current::parse_profile(
            include_bytes!(
                "../../fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
            ),
            &inputs,
        )
        .unwrap();
        let mut call = 0;
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let case = cases(&inputs, kind)
                .unwrap()
                .into_iter()
                .find(|case| {
                    case.id().event().get() == 0
                        && case.id().slew_index() == 1
                        && case.id().load_index() == 1
                })
                .unwrap();
            for level in 0..3 {
                let original = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("docs/benchmarks/results/2026-09-05-cell-current-native-readiness-r2-4/native/call-{call:04}/deck.cir"))).unwrap();
                assert_eq!(
                    render_checked_deck(&inputs, &profile, &case, level)
                        .unwrap()
                        .bytes(),
                    original
                );
                call += 1;
            }
        }
        assert_eq!(call, 9);
    }

    #[test]
    fn r2_deck_binds_scale_staged_paths_and_scoped_diagnostics() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let input_bytes = fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
            .expect("R2 input fixture exists");
        let inputs =
            crate::cell_current::parse_inputs(&input_bytes).expect("R2 input fixture parses");
        let profile_bytes =
            fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
                .expect("R2 profile fixture exists");
        let profile = crate::cell_current::parse_profile(&profile_bytes, &inputs)
            .expect("R2 profile binds the R2 input fixture");
        let case = cases(&inputs, CaseKind::Calibration)
            .expect("R2 case grid exists")
            .into_iter()
            .next()
            .expect("R2 case grid has a first calibration case");

        let deck = render_deck(&inputs, &profile, &case, 0).expect("R2 deck renders");

        assert!(deck.contains(".option scale=1.0u\n.include \"sources/pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice\"\n.include \"sources/pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice\"\n.include \"sources/pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice\"\n.include \"sources/pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice\""));
        assert!(
            deck.contains(".include \"sources/hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice\"")
        );
        assert!(deck.contains("XPOWERSCOPE_N_SCALE 0 0 0 0 sky130_fd_pr__nfet_01v8 l=1 w=1"));
        assert!(deck.contains("XPOWERSCOPE_P_SCALE 0 0 0 0 sky130_fd_pr__pfet_01v8_hvt l=1 w=1"));
        assert!(deck.contains("set altshow\nrun\necho POWERSCOPE_NATIVE_DIAGNOSTIC_BEGIN\necho POWERSCOPE_NATIVE_VERSION\nversion -v\necho POWERSCOPE_NATIVE_OPTIONS\noption\necho POWERSCOPE_NATIVE_COMPATIBILITY\necho $ngbehavior\necho POWERSCOPE_NATIVE_SCALE\necho $scale\necho POWERSCOPE_NATIVE_N_SHOW\nshow m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8 : l w nf\necho POWERSCOPE_NATIVE_P_SHOW\nshow m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt : l w nf\necho POWERSCOPE_NATIVE_N_SHOWMOD\nshowmod m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8 : version tnom u0\necho POWERSCOPE_NATIVE_P_SHOWMOD\nshowmod m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt : version tnom u0\necho POWERSCOPE_NATIVE_DIAGNOSTIC_END\nwrite trace.raw"));
    }

    #[test]
    fn r2_maximum_step_binding_requires_the_exact_canonical_tran_line() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let inputs = crate::cell_current::parse_inputs(
            &fs::read(root.join("fixtures/cell-current/input-manifest-r2.json"))
                .expect("R2 input fixture exists"),
        )
        .expect("R2 input fixture parses");
        let profile = crate::cell_current::parse_profile(
            &fs::read(root.join("fixtures/cell-current/reference-profile-r2-provisional.json"))
                .expect("R2 profile fixture exists"),
            &inputs,
        )
        .expect("R2 profile binds its manifest");
        let case = cases(&inputs, CaseKind::Calibration)
            .expect("R2 case grid exists")
            .into_iter()
            .next()
            .expect("R2 case grid has a first calibration case");
        let deck = render_deck(&inputs, &profile, &case, 0).expect("R2 deck renders");

        verify_r2_maximum_timestep_deck(&deck, &inputs, &profile, &case, 0)
            .expect("the rendered R2 deck binds the requested tmax");

        let tran = deck
            .lines()
            .find(|line| line.starts_with(".tran "))
            .expect("R2 deck contains a transient command");
        let altered = deck.replacen(tran, ".tran 1e-12 1e-9 0 2e-12", 1);
        assert!(
            verify_r2_maximum_timestep_deck(&altered, &inputs, &profile, &case, 0).is_err(),
            "a deck with a different maximum timestep must not retain the R2 proof"
        );
    }

    #[test]
    fn checked_renderer_binds_the_exact_rendered_bytes_and_hash() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let case = cases(&inputs, CaseKind::Calibration)
            .expect("canonical cases exist")
            .into_iter()
            .next()
            .expect("first canonical case exists");

        let checked =
            render_checked_deck(&inputs, &profile, &case, 0).expect("checked deck renders");
        let ordinary = render_deck(&inputs, &profile, &case, 0).expect("deck renders");
        assert_eq!(checked.text(), ordinary);
        assert_eq!(checked.bytes(), ordinary.as_bytes());

        let invocation = checked.into_invocation();
        assert_eq!(
            invocation.deck_sha256().as_str(),
            format!("{:x}", DigestSha256::digest(ordinary.as_bytes()))
        );
    }

    #[test]
    fn deck_uses_source_port_order_tt_temperature_and_full_ramp_slew() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let case = cases(&inputs, CaseKind::Calibration)
            .expect("canonical cases exist")
            .into_iter()
            .next()
            .expect("first canonical case exists");

        let deck = render_deck(&inputs, &profile, &case, 0).expect("deck renders");

        assert!(deck.contains(".temp 25"));
        assert!(deck.contains(".lib \"models.sp\" tt"));
        assert!(deck.contains("XUUT A VGND VNB VPB VPWR OUT sky130_fd_sc_hd__inv_1"));
        assert!(deck.contains("V_VPB VPB VPWR DC 0"));
        assert!(deck.contains("V_VNB VNB VGND DC 0"));
        assert!(deck.contains("write trace.raw time i(v_vpwr) v(out) v(a)"));
        assert!(deck.contains(
            "set filetype=ascii\nset rawfileprec=17\nrun\necho POWERSCOPE_OPTION_DIAGNOSTIC_BEGIN\noption\necho POWERSCOPE_OPTION_DIAGNOSTIC_END\nwrite trace.raw",
        ));
        assert!(deck.contains(&format!(
            ".tran {:.17e} {:.17e} {:.17e} {:.17e}",
            1.0e-12,
            4.0e-9 + 2.0e-9,
            0.0,
            1.0e-12,
        )));

        let full_ramp_s = case.slew_s() / (0.8 - 0.2);
        assert!(deck.contains(&format!("{:.17e}", 4.0e-9 - full_ramp_s / 2.0)));
        assert!(deck.contains(&format!("{:.17e}", 4.0e-9 + full_ramp_s / 2.0)));
    }

    #[test]
    fn deck_rejects_case_values_outside_the_canonical_input_grid() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let canonical_case = cases(&inputs, CaseKind::Calibration)
            .expect("canonical cases exist")
            .into_iter()
            .next()
            .expect("first canonical case exists");
        let altered_case = Case::try_new(
            canonical_case.id().clone(),
            canonical_case.slew_s() * 1.1,
            canonical_case.load_f(),
        )
        .expect("positive altered values are a valid raw Case");

        assert!(render_deck(&inputs, &profile, &altered_case, 0).is_err());
    }

    #[test]
    fn static_control_preparation_finishes_before_its_measurement_window() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let case = cases(&inputs, CaseKind::CalibrationFinalControl)
            .expect("canonical cases exist")
            .into_iter()
            .next()
            .expect("first final control exists");

        let emitted = emitted_input_waveforms(&inputs, &profile, &case, 0)
            .expect("validated final control waveform");
        let points = emitted.inputs()[0].curve_v().points();

        assert!(points
            .iter()
            .filter(|point| point.t_s() >= 2.0e-9)
            .all(|point| point.value() == 1.8));
    }

    #[test]
    fn preparation_guard_rejects_a_sequence_that_does_not_fit_before_analysis() {
        let inputs = crate::cell_current::inputs::test_manifest_for_events();
        let profile = profile_for(&inputs);
        let case = cases(&inputs, CaseKind::CalibrationFinalControl)
            .unwrap()
            .remove(0);
        let event = inputs
            .events()
            .iter()
            .find(|event| event.id() == case.id().event())
            .unwrap();
        let metadata = inputs
            .cells()
            .iter()
            .find(|cell| cell.cell() == event.cell())
            .unwrap();
        let grid = profile.event_grid(event.id()).unwrap();
        let excessive_guard_s = grid.nominal_event_origin_s() + grid.analysis_window().start_s();
        let error = super::input_waveforms(
            event,
            case.id().kind(),
            metadata,
            &case,
            grid,
            excessive_guard_s,
        )
        .unwrap_err();
        assert!(error
            .to_string()
            .contains("does not leave room for the validated preparation sequence"));
    }

    fn profile_for(inputs: &InputManifest) -> ReferenceProfile {
        let analysis_window = Window::try_new(-2.0e-9, 2.0e-9).expect("valid analysis window");
        let event_grids = inputs
            .events()
            .iter()
            .map(|event| {
                EventGrid::try_new(
                    event.id(),
                    4.0e-9,
                    analysis_window,
                    1.0e-10,
                    Window::try_new(-1.5e-9, -1.0e-9).expect("valid preparation window"),
                    vec![-2.0e-9, 0.0, 2.0e-9],
                )
                .expect("valid event grid")
            })
            .collect();
        let levels = (0..3)
            .map(|level| {
                RefinementLevel::try_new(
                    level,
                    1.0e-12 / (level as f64 + 1.0),
                    IntegrationMethod::Gear,
                    1.0e-5,
                    1.0e-12,
                    1.0e-6,
                    1.0e-3,
                )
                .expect("valid level")
            })
            .collect();
        let initial_window = Window::try_new(-1.5e-9, -1.0e-9).expect("valid settling window");
        let final_window = Window::try_new(1.0e-9, 1.5e-9).expect("valid settling window");

        ReferenceProfile::try_new(
            inputs,
            hash('a'),
            event_grids,
            levels,
            StaticControlRecipe::try_new(StaticControlState::Initial, initial_window, true)
                .expect("valid initial recipe"),
            StaticControlRecipe::try_new(StaticControlState::Final, final_window, true)
                .expect("valid final recipe"),
            SettlingLimits::try_new(1.0e-6, 1.0e-6, 1.0e-3, 1.0e-3, 0.2, 1.6)
                .expect("valid settling limits"),
            TraceLimits::try_new(1024 * 1024, 10_000).expect("valid trace limits"),
            SignalFloors::try_new(1.0e-6, 1.0e-6, 1.0e-15).expect("valid floors"),
            EventNumericalBudgets::try_new(1.0e-6, 1.0e-15, 1.0e-15, 1.0e-6)
                .expect("valid event budgets"),
            ControlNumericalBudgets::try_new(1.0e-8, 1.0e-17, 1.0e-17, 1.0e-8, 1.0e-8)
                .expect("valid control budgets"),
        )
        .expect("valid profile")
    }

    fn hash(character: char) -> Sha256 {
        Sha256::try_new(std::iter::repeat_n(character, 64).collect(), "test hash")
            .expect("valid test hash")
    }
}
