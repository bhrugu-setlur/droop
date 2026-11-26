use super::types::{
    validate_positive_finite, Bit, CalibrationGrid, Case, CaseId, CaseKind, Cell, CellMetadata,
    Edge, Error, Event, EventId, HeldOutSet, InputManifest, InputMove, InvocationInventory,
    InvocationKey, InvocationPhase, Pin, Result,
};

pub fn catalogue() -> Vec<Event> {
    let mut events = Vec::with_capacity(84);
    let mut next_id = 0_u16;
    for cell in Cell::ALL {
        let cell_pins = logical_pins(cell);
        for changed in cell_pins.iter().copied() {
            let other_pins = cell_pins
                .iter()
                .copied()
                .filter(|pin| *pin != changed)
                .collect::<Vec<_>>();
            for edge in [Edge::Rise, Edge::Fall] {
                for assignment_index in 0..(1_usize << other_pins.len()) {
                    let assignment = assignment_bits(other_pins.len(), assignment_index);
                    let mut before = Vec::with_capacity(cell_pins.len());
                    let mut other_index = 0;
                    for pin in cell_pins.iter().copied() {
                        if pin == changed {
                            before.push((pin, before_bit(edge)));
                        } else {
                            before.push((pin, assignment[other_index]));
                            other_index += 1;
                        }
                    }
                    let q_values = if cell == Cell::Edfxtp1 {
                        [Some(Bit::Low), Some(Bit::High)]
                    } else {
                        [None, None]
                    };
                    let q_count = if cell == Cell::Edfxtp1 { 2 } else { 1 };
                    for q_before in q_values.into_iter().take(q_count) {
                        events.push(
                            Event::new(
                                EventId::try_new(next_id).expect("catalogue event id is bounded"),
                                cell,
                                changed,
                                edge,
                                before.clone(),
                                q_before,
                            )
                            .expect("catalogue event is valid"),
                        );
                        next_id += 1;
                    }
                }
            }
        }
    }
    events
}

pub fn expected_output(event: &Event, after: bool) -> Result<Bit> {
    validate_event_shape(event)?;
    let value = |pin| event_value(event, pin, after).expect("validated event pin");
    Ok(match event.cell() {
        Cell::Inv1 => invert(value(Pin::A)),
        Cell::Nand2_1 => invert(and(value(Pin::A), value(Pin::B))),
        Cell::Mux2_2 => {
            if value(Pin::S) == Bit::High {
                value(Pin::A1)
            } else {
                value(Pin::A0)
            }
        }
        Cell::Clkbuf16 => value(Pin::A),
        Cell::Edfxtp1 => {
            if after
                && event.changed() == Pin::Clk
                && event.edge() == Edge::Rise
                && value(Pin::De) == Bit::High
            {
                value(Pin::D)
            } else {
                event.q_before().expect("validated storage Q")
            }
        }
    })
}

/// Events of the calibration-only design pilot
/// (`docs/development/uneven-grid-design.md`).
pub(crate) const PILOT_EVENTS: [u16; 5] = [1, 3, 5, 12, 42];
/// Ladder points at ratio sqrt(2) from each legal minimum: 10 ps to 320 ps,
/// and 0.5 fF to 32 fF on the current cells.
const PILOT_SLEW_STEPS: usize = 11;
const PILOT_LOAD_STEPS: usize = 13;

/// Cells of the calibration-only settling probe: every event of each, at the
/// pilot axes' minimum slew and minimum load.
pub(crate) const SETTLING_PROBE_CELLS: [Cell; 2] = [Cell::Mux2_2, Cell::Edfxtp1];

/// Canonical cases of one kind on the input manifest's calibration grid. For
/// pilot kinds, every coordinate of both fixed pilot designs (the uneven-grid
/// pilot and the settling probe), on the shared pilot axes; each design's run
/// uses only its own pinned list. On the uneven manifest, pilot kinds are the
/// interior probe's conditions, then the closer-slew pilot's inventory, then
/// the closer-load pilot's. On the refined manifest they are the refined
/// probe's conditions.
pub fn cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if kind.is_pilot() {
        if inputs.calibration_grid() == CalibrationGrid::UnevenRefined {
            return refined_probe_cases(inputs, kind);
        }
        if inputs.calibration_grid() == CalibrationGrid::UnevenFactorTwo {
            let mut cases = interior_probe_cases(inputs, kind)?;
            cases.extend(closer_slew_cases(inputs, kind)?);
            cases.extend(closer_load_cases(inputs, kind)?);
            return Ok(cases);
        }
        let mut cases = pilot_cases(inputs, kind)?;
        for case in settling_probe_cases(inputs, kind)? {
            if !cases.iter().any(|known| known.id() == case.id()) {
                cases.push(case);
            }
        }
        return Ok(cases);
    }
    let grid = inputs.calibration_grid();
    let mut cases = Vec::new();
    for event in catalogue() {
        let (slew_count, load_count) = case_grid_shape(kind, grid, event.cell())?;
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let set = inputs.held_out_set();
        let (slews, loads) = if is_uneven_calibration(kind, grid) {
            if grid == CalibrationGrid::UnevenRefined {
                refined_axes(metadata)?
            } else {
                uneven_axes(metadata)?
            }
        } else if set.is_refined() {
            refined_held_out_axes(metadata, event.id())?
        } else {
            (
                axis_values(metadata, kind, set, true, slew_count, "legal_slew")?,
                axis_values(metadata, kind, set, false, load_count, "legal_load")?,
            )
        };
        if slews.len() != slew_count || loads.len() != load_count {
            return Err(Error::case(format!(
                "{:?} axes do not match the grid's declared shape",
                event.cell()
            )));
        }
        for slew_index in 0..slew_count {
            for load_index in 0..load_count {
                let id = CaseId::try_new(event.id(), kind, slew_index as u8, load_index as u8)?;
                cases.push(Case::try_new(id, slews[slew_index], loads[load_index])?);
            }
        }
    }
    Ok(cases)
}

/// Pilot axes for one cell. Slew: the ladder, then the grid center and
/// maximum. Load: the ladder, then the two heaviest uniform-sixths loads.
fn pilot_axes(metadata: &CellMetadata) -> Result<(Vec<f64>, Vec<f64>)> {
    let ladder = |minimum: f64, steps: usize| {
        (0..steps)
            .map(|k| minimum * 2f64.powf(k as f64 / 2.0))
            .collect::<Vec<_>>()
    };
    let (slew_min, slew_max) = (
        metadata.legal_slew().minimum_s(),
        metadata.legal_slew().maximum_s(),
    );
    let (load_min, load_max) = (
        metadata.legal_load().minimum_f(),
        metadata.legal_load().maximum_f(),
    );
    let mut slews = ladder(slew_min, PILOT_SLEW_STEPS);
    slews.extend([midpoint(slew_min, slew_max, "pilot slew")?, slew_max]);
    let load_center = midpoint(load_min, load_max, "pilot load")?;
    let quarter = [
        midpoint(load_min, load_center, "pilot load")?,
        midpoint(load_center, load_max, "pilot load")?,
    ];
    let sixths = sixths_axis(load_min, load_center, load_max, quarter, "pilot load")?;
    let mut loads = ladder(load_min, PILOT_LOAD_STEPS);
    loads.extend([sixths[5], sixths[6]]);
    for axis in [&slews, &loads] {
        if axis.iter().any(|value| !value.is_finite())
            || axis.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(Error::numeric("pilot axes must be finite and increasing"));
        }
    }
    Ok((slews, loads))
}

/// The fixed pilot conditions, 29 per pilot event in this order: the slew
/// ladder at minimum load, the rest of the load ladder at minimum slew, then
/// the two heaviest loads at minimum, center and maximum slew.
fn pilot_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if inputs.calibration_grid() != CalibrationGrid::UniformSixths7x7 {
        return Err(Error::case(
            "the pilot requires the uniform-sixths manifest",
        ));
    }
    let heavy = [PILOT_LOAD_STEPS as u8, PILOT_LOAD_STEPS as u8 + 1];
    let indices = (0..PILOT_SLEW_STEPS as u8)
        .map(|slew| (slew, 0))
        .chain((1..PILOT_LOAD_STEPS as u8).map(|load| (0, load)))
        .chain(
            [0, PILOT_SLEW_STEPS as u8, PILOT_SLEW_STEPS as u8 + 1]
                .into_iter()
                .flat_map(|slew| heavy.map(|load| (slew, load))),
        )
        .collect::<Vec<_>>();
    let mut cases = Vec::new();
    for event in catalogue()
        .into_iter()
        .filter(|event| PILOT_EVENTS.contains(&event.id().get()))
    {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let (slews, loads) = pilot_axes(metadata)?;
        for (slew_index, load_index) in &indices {
            let id = CaseId::try_new(event.id(), kind, *slew_index, *load_index)?;
            cases.push(Case::try_new(
                id,
                slews[usize::from(*slew_index)],
                loads[usize::from(*load_index)],
            )?);
        }
    }
    Ok(cases)
}

/// The uneven-grid pilot's fixed conditions for one pilot kind.
pub(crate) fn uneven_grid_pilot_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    pilot_cases(inputs, kind)
}

/// Events of the settling probe, in catalogue order.
pub(crate) fn settling_probe_events() -> Vec<u16> {
    catalogue()
        .into_iter()
        .filter(|event| SETTLING_PROBE_CELLS.contains(&event.cell()))
        .map(|event| event.id().get())
        .collect()
}

/// The settling probe's fixed conditions for one pilot kind: one per probe
/// event, at the pilot axes' minimum slew and minimum load.
pub(crate) fn settling_probe_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if !kind.is_pilot() || inputs.calibration_grid() != CalibrationGrid::UniformSixths7x7 {
        return Err(Error::case(
            "the settling probe requires pilot kinds and the uniform-sixths manifest",
        ));
    }
    let mut cases = Vec::new();
    for event in catalogue()
        .into_iter()
        .filter(|event| SETTLING_PROBE_CELLS.contains(&event.cell()))
    {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let (slews, loads) = pilot_axes(metadata)?;
        let id = CaseId::try_new(event.id(), kind, 0, 0)?;
        cases.push(Case::try_new(id, slews[0], loads[0])?);
    }
    Ok(cases)
}

/// Every settling-probe request in order, as for the pilot.
pub(crate) fn settling_probe_invocation_keys(inputs: &InputManifest) -> Result<Vec<InvocationKey>> {
    design_invocation_keys(settling_probe_cases(inputs, CaseKind::Pilot)?)
}

/// Every interior-probe request in order, as for the pilot.
#[cfg(test)]
pub(crate) fn interior_probe_invocation_keys(inputs: &InputManifest) -> Result<Vec<InvocationKey>> {
    design_invocation_keys(interior_probe_cases(inputs, CaseKind::Pilot)?)
}

/// Every off-grid request on the uneven or refined manifest, in the order of
/// `cases`. A run selects its listed conditions from these.
pub(crate) fn off_grid_invocation_keys(inputs: &InputManifest) -> Result<Vec<InvocationKey>> {
    design_invocation_keys(cases(inputs, CaseKind::Pilot)?)
}

/// Every pilot request in order: per condition, the switching case and both
/// controls at the three levels. Pilot keys belong to the calibration phase.
pub(crate) fn pilot_invocation_keys(inputs: &InputManifest) -> Result<Vec<InvocationKey>> {
    design_invocation_keys(pilot_cases(inputs, CaseKind::Pilot)?)
}

fn design_invocation_keys(conditions: Vec<Case>) -> Result<Vec<InvocationKey>> {
    let mut keys = Vec::new();
    for case in conditions {
        for kind in [
            CaseKind::Pilot,
            CaseKind::PilotInitialControl,
            CaseKind::PilotFinalControl,
        ] {
            for level in 0..3 {
                keys.push(InvocationKey::try_new(
                    InvocationPhase::Calibration,
                    case.id().event(),
                    case.id().slew_index(),
                    case.id().load_index(),
                    kind,
                    level,
                )?);
            }
        }
    }
    Ok(keys)
}

/// The phase inventory on the original 3 x 3 calibration grid.
pub fn invocation_inventory(phase: InvocationPhase) -> Result<InvocationInventory> {
    invocation_inventory_for_grid(phase, CalibrationGrid::Legacy3x3)
}

/// The phase inventory for a manifest's calibration grid. Readiness and
/// acceptance inventories are identical for every grid.
pub(crate) fn invocation_inventory_for_grid(
    phase: InvocationPhase,
    grid: CalibrationGrid,
) -> Result<InvocationInventory> {
    InvocationInventory::try_new(phase, expected_invocation_keys(phase, grid)?)
}

/// Accept only one exact canonical inventory. A calibration inventory's size
/// selects its grid; its complete ordered keys must then match that grid.
pub fn validate_invocation_inventory(
    phase: InvocationPhase,
    keys: &[InvocationKey],
) -> Result<InvocationInventory> {
    let inventory = InvocationInventory::try_new(phase, keys.to_vec())?;
    let grid = inventory
        .calibration_grid()
        .unwrap_or(CalibrationGrid::Legacy3x3);
    let expected = expected_invocation_keys(phase, grid)?;
    if inventory.keys() != expected.as_slice() {
        let mismatch = inventory
            .keys()
            .iter()
            .zip(expected.iter())
            .position(|(actual, expected)| actual != expected)
            .unwrap_or(inventory.keys().len());
        return Err(Error::case(format!(
            "{phase:?} invocation inventory does not match the exact ordered inventory at index {mismatch}"
        )));
    }
    Ok(inventory)
}

pub fn prepare(event: &Event, settle_s: f64) -> Result<Vec<InputMove>> {
    validate_event_shape(event)?;
    let mut builder = MoveBuilder::new(settle_s)?;
    let target = target_inputs(event, false);
    if event.cell() == Cell::Edfxtp1 {
        prepare_storage(
            &mut builder,
            &target,
            event.q_before().expect("validated storage Q"),
        )?;
    } else {
        prepare_combinational(&mut builder, &target)?;
    }
    let from = value_in_target(&target, event.changed()).expect("validated event pin");
    builder.add(event.changed(), from, after_bit(event.edge()))?;
    Ok(builder.finish())
}

pub fn prepare_control(event: &Event, kind: CaseKind, settle_s: f64) -> Result<Vec<InputMove>> {
    validate_event_shape(event)?;
    let after = match kind {
        CaseKind::CalibrationInitialControl
        | CaseKind::HeldOutInitialControl
        | CaseKind::PilotInitialControl => false,
        CaseKind::CalibrationFinalControl
        | CaseKind::HeldOutFinalControl
        | CaseKind::PilotFinalControl => true,
        CaseKind::Calibration | CaseKind::HeldOut | CaseKind::Pilot => {
            return Err(Error::case("event cases do not use control preparation"))
        }
    };
    let mut builder = MoveBuilder::new(settle_s)?;
    let target = target_inputs(event, after);
    if event.cell() == Cell::Edfxtp1 {
        let q_target = if after {
            expected_output(event, true)?
        } else {
            event.q_before().expect("validated storage Q")
        };
        prepare_storage(&mut builder, &target, q_target)?;
    } else {
        prepare_combinational(&mut builder, &target)?;
    }
    Ok(builder.finish())
}

fn logical_pins(cell: Cell) -> &'static [Pin] {
    match cell {
        Cell::Inv1 | Cell::Clkbuf16 => &[Pin::A],
        Cell::Nand2_1 => &[Pin::A, Pin::B],
        Cell::Mux2_2 => &[Pin::A0, Pin::A1, Pin::S],
        Cell::Edfxtp1 => &[Pin::Clk, Pin::D, Pin::De],
    }
}

fn expected_invocation_keys(
    phase: InvocationPhase,
    grid: CalibrationGrid,
) -> Result<Vec<InvocationKey>> {
    let square = |slews: u8, loads: u8| -> Vec<(u8, u8)> {
        (0..slews)
            .flat_map(|slew| (0..loads).map(move |load| (slew, load)))
            .collect()
    };
    let calibration_kinds = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ];
    let held_out_kinds = [
        CaseKind::HeldOut,
        CaseKind::HeldOutInitialControl,
        CaseKind::HeldOutFinalControl,
    ];
    let mut keys = Vec::new();
    for event in catalogue() {
        let (indices, kinds) = match phase {
            InvocationPhase::Readiness => (vec![(1, 1)], calibration_kinds),
            InvocationPhase::Calibration => {
                let (slews, loads) = grid.shape(event.cell());
                (square(slews as u8, loads as u8), calibration_kinds)
            }
            InvocationPhase::Acceptance => (square(2, 2), held_out_kinds),
        };
        for (slew_index, load_index) in indices {
            for kind in kinds {
                for level in 0..3 {
                    keys.push(InvocationKey::try_new(
                        phase,
                        event.id(),
                        slew_index,
                        load_index,
                        kind,
                        level,
                    )?);
                }
            }
        }
    }
    Ok(keys)
}

fn assignment_bits(width: usize, index: usize) -> Vec<Bit> {
    (0..width)
        .map(|position| {
            if index & (1 << (width - 1 - position)) == 0 {
                Bit::Low
            } else {
                Bit::High
            }
        })
        .collect()
}

fn before_bit(edge: Edge) -> Bit {
    match edge {
        Edge::Rise => Bit::Low,
        Edge::Fall => Bit::High,
    }
}

fn after_bit(edge: Edge) -> Bit {
    match edge {
        Edge::Rise => Bit::High,
        Edge::Fall => Bit::Low,
    }
}

fn invert(bit: Bit) -> Bit {
    match bit {
        Bit::Low => Bit::High,
        Bit::High => Bit::Low,
    }
}

fn and(left: Bit, right: Bit) -> Bit {
    if left == Bit::High && right == Bit::High {
        Bit::High
    } else {
        Bit::Low
    }
}

fn validate_event_shape(event: &Event) -> Result<()> {
    let pins = logical_pins(event.cell());
    if !pins.contains(&event.changed()) {
        return Err(Error::case(format!(
            "event changed pin {:?} is not an input of {:?}",
            event.changed(),
            event.cell()
        )));
    }
    if event.before().len() != pins.len()
        || event
            .before()
            .iter()
            .map(|(pin, _)| *pin)
            .ne(pins.iter().copied())
    {
        return Err(Error::case(format!(
            "event for {:?} must list exactly its logical input pins in canonical order",
            event.cell()
        )));
    }
    if event_before(event, event.changed(), false) != before_bit(event.edge()) {
        return Err(Error::case(
            "event changed pin does not match its declared edge",
        ));
    }
    if event.cell() == Cell::Edfxtp1 {
        if event.q_before().is_none() {
            return Err(Error::case("storage event must include q_before"));
        }
    } else if event.q_before().is_some() {
        return Err(Error::case("combinational event must not include q_before"));
    }
    Ok(())
}

fn event_value(event: &Event, pin: Pin, after: bool) -> Option<Bit> {
    event.before().iter().find_map(|(candidate, bit)| {
        if *candidate == pin {
            Some(if after && pin == event.changed() {
                after_bit(event.edge())
            } else {
                *bit
            })
        } else {
            None
        }
    })
}

fn event_before(event: &Event, pin: Pin, _after: bool) -> Bit {
    event
        .before()
        .iter()
        .find_map(|(candidate, bit)| (*candidate == pin).then_some(*bit))
        .expect("validated event pin")
}

fn target_inputs(event: &Event, after: bool) -> Vec<(Pin, Bit)> {
    event
        .before()
        .iter()
        .map(|(pin, bit)| {
            (
                *pin,
                if after && *pin == event.changed() {
                    after_bit(event.edge())
                } else {
                    *bit
                },
            )
        })
        .collect()
}

fn value_in_target(target: &[(Pin, Bit)], pin: Pin) -> Option<Bit> {
    target
        .iter()
        .find_map(|(candidate, bit)| (*candidate == pin).then_some(*bit))
}

fn case_grid_shape(kind: CaseKind, grid: CalibrationGrid, cell: Cell) -> Result<(usize, usize)> {
    match kind {
        CaseKind::Calibration
        | CaseKind::CalibrationInitialControl
        | CaseKind::CalibrationFinalControl => Ok(grid.shape(cell)),
        CaseKind::HeldOut | CaseKind::HeldOutInitialControl | CaseKind::HeldOutFinalControl => {
            Ok((2, 2))
        }
        CaseKind::Pilot | CaseKind::PilotInitialControl | CaseKind::PilotFinalControl => Err(
            Error::case("pilot cases come from the fixed pilot list, not a grid"),
        ),
    }
}

fn axis_values(
    metadata: &CellMetadata,
    kind: CaseKind,
    set: HeldOutSet,
    slew: bool,
    count: usize,
    field: &str,
) -> Result<Vec<f64>> {
    let (minimum, maximum) = if slew {
        (
            metadata.legal_slew().minimum_s(),
            metadata.legal_slew().maximum_s(),
        )
    } else {
        (
            metadata.legal_load().minimum_f(),
            metadata.legal_load().maximum_f(),
        )
    };
    let center = midpoint(minimum, maximum, field)?;
    let held_out = [
        midpoint(minimum, center, field)?,
        midpoint(center, maximum, field)?,
    ];
    match (count, set) {
        (3, _) => Ok(vec![minimum, center, maximum]),
        (2, HeldOutSet::Quarter) => Ok(held_out.to_vec()),
        (2, HeldOutSet::OuterTwelfths) => outer_twelfths(minimum, center, maximum, held_out, field),
        (2, HeldOutSet::UnevenCellCentres) => uneven_cell_centres(
            minimum,
            center,
            maximum,
            held_out,
            slew,
            UNEVEN_HELD_OUT_LADDER_CELL,
            3,
            field,
        ),
        (2, HeldOutSet::UnevenLowerCellCentres) => uneven_cell_centres(
            minimum,
            center,
            maximum,
            held_out,
            slew,
            UNEVEN_LOWER_HELD_OUT_LADDER_CELL,
            2,
            field,
        ),
        (7, _) => sixths_axis(minimum, center, maximum, held_out, field),
        (2, HeldOutSet::RefinedDrawn) => Err(Error::case(
            "the refined drawn set's coordinates are each event's own",
        )),
        _ => Err(Error::case(format!("unsupported case grid for {kind:?}"))),
    }
}

/// Uniform sixths of [minimum, maximum]. The endpoints and the midpoint reuse
/// the exact legacy values; each other point is minimum + k(maximum-minimum)/6.
/// The held-out quarter points must lie strictly between 1/6 and 1/3 and between
/// 2/3 and 5/6, so no calibration coordinate can coincide with a held-out one.
fn sixths_axis(
    minimum: f64,
    center: f64,
    maximum: f64,
    held_out: [f64; 2],
    field: &str,
) -> Result<Vec<f64>> {
    let span = maximum - minimum;
    if !span.is_finite() || span <= 0.0 {
        return Err(Error::numeric(format!("{field} span is not positive")));
    }
    let sixth = |k: f64| minimum + span * k / 6.0;
    let axis = vec![
        minimum,
        sixth(1.0),
        sixth(2.0),
        center,
        sixth(4.0),
        sixth(5.0),
        maximum,
    ];
    if axis.iter().any(|value| !value.is_finite()) || axis.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(Error::numeric(format!(
            "{field} sixths are not strictly increasing"
        )));
    }
    if !(axis[1] < held_out[0] && held_out[0] < axis[2])
        || !(axis[4] < held_out[1] && held_out[1] < axis[5])
    {
        return Err(Error::numeric(format!(
            "{field} held-out coordinates are not strictly inside their sixths"
        )));
    }
    Ok(axis)
}

/// Factor-2 ladder ranges measured by the uneven-grid pilot on every cell:
/// 10 to 320 ps and 0.5 to 32 fF (full-calibration-sizing.md).
const UNEVEN_SLEW_DOUBLINGS: u32 = 5;
const UNEVEN_LOAD_DOUBLINGS: u32 = 6;

fn is_uneven_calibration(kind: CaseKind, grid: CalibrationGrid) -> bool {
    matches!(
        grid,
        CalibrationGrid::UnevenFactorTwo | CalibrationGrid::UnevenRefined
    ) && matches!(
        kind,
        CaseKind::Calibration
            | CaseKind::CalibrationInitialControl
            | CaseKind::CalibrationFinalControl
    )
}

/// A cell type's event stride in the interior probe, about 12 events at each
/// position whatever its event count. Every position uses every event of the
/// smaller cell types.
fn interior_probe_stride(cell: Cell) -> usize {
    match cell {
        Cell::Mux2_2 => 2,
        Cell::Edfxtp1 => 4,
        Cell::Inv1 | Cell::Nand2_1 | Cell::Clkbuf16 => 1,
    }
}

/// The calibration-only fast-slew interior probe
/// (`docs/development/uneven-grid-interior-probe.md`): the geometric centre of
/// every model cell in the five factor-2 slew cells and every load cell, for
/// each cell type's events at its stride. Indices name the cell's lower nodes
/// on the uneven axes. Probe conditions never enter a model.
pub(crate) fn interior_probe_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if !kind.is_pilot() || inputs.calibration_grid() != CalibrationGrid::UnevenFactorTwo {
        return Err(Error::case(
            "the interior probe requires pilot kinds and the uneven-grid manifest",
        ));
    }
    let centres = |axis: &[f64]| -> Vec<f64> {
        axis.windows(2)
            .map(|pair| (pair[0] * pair[1]).sqrt())
            .collect()
    };
    let events = catalogue();
    let mut cases = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let (slews, loads) = uneven_axes(metadata)?;
        let (slews, loads) = (centres(&slews), centres(&loads));
        let place = events[..index]
            .iter()
            .filter(|other| other.cell() == event.cell())
            .count();
        for slew in 0..UNEVEN_SLEW_DOUBLINGS as usize {
            for (load, load_f) in loads.iter().enumerate() {
                if (place + slew + load) % interior_probe_stride(event.cell()) == 0 {
                    let id = CaseId::try_new(event.id(), kind, slew as u8, load as u8)?;
                    cases.push(Case::try_new(id, slews[slew], *load_f)?);
                }
            }
        }
    }
    Ok(cases)
}

/// The slew index of the closer-slew pilot's first anchor. Slew cell `c` has
/// its anchors at this index plus `2 c` and `2 c + 1`.
pub(crate) const CLOSER_SLEW_FIRST_ANCHOR: u8 = 5;
/// The slew index of the closer-slew pilot's node checks.
pub(crate) const CLOSER_SLEW_NODE_CHECK: u8 = 15;
/// The model slew node those checks rerun, 80 ps.
pub(crate) const CLOSER_SLEW_CHECKED_NODE: usize = 3;

/// Every condition the calibration-only closer-slew pilot can list
/// (`docs/development/uneven-grid-closer-slew-pilot.md`): at each load node,
/// the anchors `a 2^(1/4)` and `a 2^(3/4)` of each factor-2 slew cell from
/// `a`, then the checked slew node. Load indices name load nodes. The sorted
/// order is (event, slew index, load index). These never enter a model.
pub(crate) fn closer_slew_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if !kind.is_pilot() || inputs.calibration_grid() != CalibrationGrid::UnevenFactorTwo {
        return Err(Error::case(
            "the closer-slew pilot requires pilot kinds and the uneven-grid manifest",
        ));
    }
    let mut cases = Vec::new();
    for event in catalogue() {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let (slews, loads) = uneven_axes(metadata)?;
        let mut column = CLOSER_SLEW_FIRST_ANCHOR;
        for slew_s in closer_anchor_slews(&slews).chain([slews[CLOSER_SLEW_CHECKED_NODE]]) {
            for (load, load_f) in loads.iter().enumerate() {
                let id = CaseId::try_new(event.id(), kind, column, load as u8)?;
                cases.push(Case::try_new(id, slew_s, *load_f)?);
            }
            column += 1;
        }
    }
    Ok(cases)
}

/// The closer anchors `a 2^(1/4)` and `a 2^(3/4)` of each factor-2 slew cell
/// from `a`, in order. Both closer pilots use exactly these slews.
fn closer_anchor_slews(slews: &[f64]) -> impl Iterator<Item = f64> + '_ {
    (0..UNEVEN_SLEW_DOUBLINGS as usize)
        .flat_map(|cell| [0.25, 0.75].map(|fraction| slews[cell] * 2f64.powf(fraction)))
}

/// The slew index of the closer-load pilot's first anchor column. Slew cell
/// `c` has its anchors at this index plus `2 c` and `2 c + 1`, at the
/// closer-slew pilot's slews.
pub(crate) const CLOSER_LOAD_FIRST_ANCHOR: u8 = 16;
/// The slew index of the closer-load pilot's node checks, which rerun the
/// closer-slew pilot's checked slew node at the load nodes.
pub(crate) const CLOSER_LOAD_NODE_CHECK: u8 = 26;

/// Every condition the calibration-only closer-load pilot can list
/// (`docs/development/uneven-grid-closer-load-pilot.md`): at each of the
/// closer-slew pilot's anchor slews, the anchors `l r^(1/4)` and `l r^(3/4)`
/// of each load cell from `l` to `r l`, named by load index `2 k` and
/// `2 k + 1` for load cell `k`; then the checked slew node at each load node,
/// named by its load index. These never enter a model.
pub(crate) fn closer_load_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if !kind.is_pilot() || inputs.calibration_grid() != CalibrationGrid::UnevenFactorTwo {
        return Err(Error::case(
            "the closer-load pilot requires pilot kinds and the uneven-grid manifest",
        ));
    }
    let mut cases = Vec::new();
    for event in catalogue() {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let (slews, loads) = uneven_axes(metadata)?;
        let mut column = CLOSER_LOAD_FIRST_ANCHOR;
        for slew_s in closer_anchor_slews(&slews) {
            for (cell, pair) in loads.windows(2).enumerate() {
                let ratio = pair[1] / pair[0];
                for (side, fraction) in [0.25, 0.75].into_iter().enumerate() {
                    let load = u8::try_from(2 * cell + side)
                        .map_err(|_| Error::case("closer-load anchor index is too large"))?;
                    let id = CaseId::try_new(event.id(), kind, column, load)?;
                    cases.push(Case::try_new(id, slew_s, pair[0] * ratio.powf(fraction))?);
                }
            }
            column += 1;
        }
        for (load, load_f) in loads.iter().enumerate() {
            let id = CaseId::try_new(event.id(), kind, CLOSER_LOAD_NODE_CHECK, load as u8)?;
            cases.push(Case::try_new(id, slews[CLOSER_SLEW_CHECKED_NODE], *load_f)?);
        }
    }
    Ok(cases)
}

/// One cell's refined-grid axes (`docs/development/uneven-grid-refined-plan.md`):
/// the uneven axes with the geometric midpoint `sqrt(x_i x_(i+1))` of each of
/// the five factor-2 slew cells and of every load cell inserted. Uneven nodes
/// keep their exact values, and the midpoints use the interior probe's
/// formula, so the new slews are its slews.
fn refined_axes(metadata: &CellMetadata) -> Result<(Vec<f64>, Vec<f64>)> {
    let (slews, loads) = uneven_axes(metadata)?;
    let refine = |axis: &[f64], cells: usize| {
        let mut refined = Vec::with_capacity(axis.len() + cells);
        for (index, value) in axis.iter().enumerate() {
            refined.push(*value);
            if index < cells {
                refined.push((axis[index] * axis[index + 1]).sqrt());
            }
        }
        refined
    };
    Ok((
        refine(&slews, UNEVEN_SLEW_DOUBLINGS as usize),
        refine(&loads, loads.len() - 1),
    ))
}

/// The refined grid's held-out cells, one line per event
/// (`docs/development/uneven-grid-refined-held-out-design.md`). The draw is
/// recomputed by a test from the fixtures it names; only these exact bytes
/// are accepted.
pub(crate) const REFINED_HELD_OUT_POINTS_BYTES: &[u8] =
    include_bytes!("../../fixtures/cell-current/refined-held-out-points.json");
pub(crate) const REFINED_HELD_OUT_POINTS_SHA256: &str =
    "bf85878ac98f6f4e9d752900bda2a28d2df53bd2682e20eb8c3a2bcf0dea0286";

/// The refined drawn set's 336 coordinates, in the text form of
/// `UNEVEN_CELL_CENTRES_COORDINATES_SHA256`; frozen by a test.
pub(crate) const REFINED_DRAWN_COORDINATES_SHA256: &str =
    "f6ea39d5c26e9487c1d7b0baaa312f7929589ae21ec4c547b4a97bc644e543e5";

/// One event's drawn cells in the refined set: its fast and slow slew cells
/// and its light and heavy load cells, each named by its lower refined node.
pub(crate) fn refined_held_out_cells(event: EventId) -> Result<([usize; 2], [usize; 2])> {
    use sha2::Digest;
    let refuse = || Error::input("refined held-out points differ from the checked draw");
    if format!("{:x}", sha2::Sha256::digest(REFINED_HELD_OUT_POINTS_BYTES))
        != REFINED_HELD_OUT_POINTS_SHA256
    {
        return Err(refuse());
    }
    let dto: serde_json::Value =
        serde_json::from_slice(REFINED_HELD_OUT_POINTS_BYTES).map_err(|_| refuse())?;
    let point = dto["points"]
        .as_array()
        .and_then(|points| points.get(usize::from(event.get())))
        .and_then(|point| point.as_array())
        .ok_or_else(refuse)?;
    let value = |index: usize| {
        point
            .get(index)
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(refuse)
    };
    if value(0)? != usize::from(event.get()) || point.len() != 5 {
        return Err(refuse());
    }
    Ok(([value(1)?, value(2)?], [value(3)?, value(4)?]))
}

/// The geometric centre of refined cell `cell` on `axis`.
pub(crate) fn refined_cell_centre(axis: &[f64], cell: usize, field: &str) -> Result<f64> {
    let (Some(lower), Some(upper)) = (axis.get(cell), axis.get(cell + 1)) else {
        return Err(Error::case(format!(
            "{field} cell is outside the refined axis"
        )));
    };
    let centre = (lower * upper).sqrt();
    if !(lower < &centre && &centre < upper) {
        return Err(Error::numeric(format!(
            "{field} cell centre is not inside its cell"
        )));
    }
    Ok(centre)
}

/// One event's two held-out slews and two loads in the refined drawn set:
/// the geometric centres of its drawn cells, a fast then a slow slew and a
/// light then a heavy load.
fn refined_held_out_axes(metadata: &CellMetadata, event: EventId) -> Result<(Vec<f64>, Vec<f64>)> {
    let (slews, loads) = refined_axes(metadata)?;
    let ([fast, slow], [light, heavy]) = refined_held_out_cells(event)?;
    if !(fast < REFINED_PROBE_FIRST_SLOW_CELL as usize
        && (REFINED_PROBE_FIRST_SLOW_CELL as usize..slews.len() - 1).contains(&slow)
        && light < 2 * UNEVEN_LOAD_DOUBLINGS as usize
        && (2 * UNEVEN_LOAD_DOUBLINGS as usize..loads.len() - 1).contains(&heavy))
    {
        return Err(Error::case(
            "a refined held-out rectangle needs a fast and a slow slew cell and a light and a heavy load cell",
        ));
    }
    Ok((
        vec![
            refined_cell_centre(&slews, fast, "held-out slew")?,
            refined_cell_centre(&slews, slow, "held-out slew")?,
        ],
        vec![
            refined_cell_centre(&loads, light, "held-out load")?,
            refined_cell_centre(&loads, heavy, "held-out load")?,
        ],
    ))
}

/// The refined-grid indices of an uneven-grid node: slew `s` is `2 s` up to
/// the last factor-2 node and `s + 5` above it; load `l` is `2 l`.
pub(crate) fn refined_node_of_uneven(slew_index: u8, load_index: u8) -> (u8, u8) {
    let ladder = UNEVEN_SLEW_DOUBLINGS as u8;
    (
        if slew_index <= ladder {
            2 * slew_index
        } else {
            slew_index + ladder
        },
        2 * load_index,
    )
}

/// Whether a refined-grid node is new, that is, not an uneven-grid node: an
/// odd slew index inside the factor-2 slew cells, or an odd load index.
pub(crate) fn is_new_refined_node(slew_index: u8, load_index: u8) -> bool {
    (slew_index % 2 == 1 && slew_index < 2 * UNEVEN_SLEW_DOUBLINGS as u8) || load_index % 2 == 1
}

/// The refined probe's first slow-slew cell, from 320 ps: below it the slew
/// cells are the refined fast cells.
pub(crate) const REFINED_PROBE_FIRST_SLOW_CELL: u8 = 2 * UNEVEN_SLEW_DOUBLINGS as u8;
/// The slew index naming the refined probe's node checks. Probe points name
/// refined slew cells 0 to 14, so no point uses it.
pub(crate) const REFINED_PROBE_NODE_CHECK: u8 = 16;
/// The refined slew node the node checks rerun, 755 ps.
pub(crate) const REFINED_PROBE_CHECKED_SLEW: usize = 12;
/// The refined load nodes they rerun: the first event of each cell type at an
/// uneven-grid node (2 fF), its last at a new node (2.83 fF).
pub(crate) const REFINED_PROBE_CHECKED_LOADS: [u8; 2] = [4, 5];

/// Every condition of the calibration-only refined model probe
/// (`docs/development/uneven-grid-refined-probe.md`), in (event, slew index,
/// load index) order. Each point sits at the geometric centre of a refined
/// model cell on both axes and is named by that cell's lower nodes. For an
/// event at place `i` in its cell type, with `L` load cells, a fast slew cell
/// `s` takes the load cells with `(i + s + l) mod L == 0` and a slow one those
/// with `(i + s + l) mod (L / 2) == 0`: ten points in each region per event.
/// Then the event's node check, if any. These never enter a model.
pub(crate) fn refined_probe_cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    if !kind.is_pilot() || inputs.calibration_grid() != CalibrationGrid::UnevenRefined {
        return Err(Error::case(
            "the refined probe requires pilot kinds and the refined-grid manifest",
        ));
    }
    let centres = |axis: &[f64]| -> Vec<f64> {
        axis.windows(2)
            .map(|pair| (pair[0] * pair[1]).sqrt())
            .collect()
    };
    let events = catalogue();
    let mut cases = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let metadata = inputs
            .cells()
            .iter()
            .find(|metadata| metadata.cell() == event.cell())
            .ok_or_else(|| Error::case(format!("missing metadata for {:?}", event.cell())))?;
        let (slews, loads) = refined_axes(metadata)?;
        let (slew_centres, load_centres) = (centres(&slews), centres(&loads));
        let load_cells = load_centres.len();
        if load_cells % 2 != 0 {
            return Err(Error::case(
                "a refined probe load axis has an odd cell count",
            ));
        }
        let same_cell = |other: &&Event| other.cell() == event.cell();
        let place = events[..index].iter().filter(same_cell).count();
        let last = !events[index + 1..].iter().any(|other| same_cell(&other));
        for (slew, slew_s) in slew_centres.iter().enumerate() {
            let stride = if slew < usize::from(REFINED_PROBE_FIRST_SLOW_CELL) {
                load_cells
            } else {
                load_cells / 2
            };
            for (load, load_f) in load_centres.iter().enumerate() {
                if (place + slew + load) % stride == 0 {
                    let id = CaseId::try_new(event.id(), kind, slew as u8, load as u8)?;
                    cases.push(Case::try_new(id, *slew_s, *load_f)?);
                }
            }
        }
        let checked_load = if place == 0 {
            Some(REFINED_PROBE_CHECKED_LOADS[0])
        } else if last {
            Some(REFINED_PROBE_CHECKED_LOADS[1])
        } else {
            None
        };
        if let Some(load) = checked_load {
            let id = CaseId::try_new(event.id(), kind, REFINED_PROBE_NODE_CHECK, load)?;
            cases.push(Case::try_new(
                id,
                slews[REFINED_PROBE_CHECKED_SLEW],
                loads[usize::from(load)],
            )?);
        }
    }
    Ok(cases)
}

/// One cell's uneven-grid slew and load axes.
fn uneven_axes(metadata: &CellMetadata) -> Result<(Vec<f64>, Vec<f64>)> {
    let slew = metadata.legal_slew();
    let load = metadata.legal_load();
    Ok((
        uneven_axis(
            slew.minimum_s(),
            slew.maximum_s(),
            UNEVEN_SLEW_DOUBLINGS,
            "legal_slew",
        )?,
        uneven_axis(
            load.minimum_f(),
            load.maximum_f(),
            UNEVEN_LOAD_DOUBLINGS,
            "legal_load",
        )?,
    ))
}

/// The minimum times 2^k for k up to `doublings`, then further doublings while
/// they stay below the first uniform sixth above that ladder, then every
/// uniform sixth above the ladder. The sixths are the 7 x 7 grid's exact
/// values, so no two neighbours are more than a factor 2 apart inside the
/// ladder range and the coarse end keeps the existing coordinates.
fn uneven_axis(minimum: f64, maximum: f64, doublings: u32, field: &str) -> Result<Vec<f64>> {
    let center = midpoint(minimum, maximum, field)?;
    let quarter = [
        midpoint(minimum, center, field)?,
        midpoint(center, maximum, field)?,
    ];
    let sixths = sixths_axis(minimum, center, maximum, quarter, field)?;
    let mut axis = (0..=doublings)
        .map(|k| minimum * f64::from(1u32 << k))
        .collect::<Vec<_>>();
    let ladder_end = axis[axis.len() - 1];
    if !(ladder_end < maximum) {
        return Err(Error::numeric(format!(
            "{field} factor-2 ladder reaches the axis maximum"
        )));
    }
    let first_sixth_above = sixths
        .iter()
        .copied()
        .find(|value| *value > ladder_end)
        .expect("the axis maximum lies above the ladder");
    while axis[axis.len() - 1] * 2.0 < first_sixth_above {
        axis.push(axis[axis.len() - 1] * 2.0);
    }
    let top = axis[axis.len() - 1];
    axis.extend(sixths.iter().copied().filter(|value| *value > top));
    if axis.iter().any(|value| !value.is_finite()) || axis.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(Error::numeric(format!(
            "{field} uneven axis is not strictly increasing"
        )));
    }
    Ok(axis)
}

/// The centers of the first and last uniform sixths. Each must lie strictly
/// inside its calibration cell, away from every quarter-point coordinate.
fn outer_twelfths(
    minimum: f64,
    center: f64,
    maximum: f64,
    quarter: [f64; 2],
    field: &str,
) -> Result<Vec<f64>> {
    let axis = sixths_axis(minimum, center, maximum, quarter, field)?;
    // Checked midpoints of the outer cells, matching the model's arithmetic.
    let values = [
        midpoint(axis[0], axis[1], field)?,
        midpoint(axis[5], axis[6], field)?,
    ];
    if !(axis[0] < values[0] && values[0] < axis[1])
        || !(axis[5] < values[1] && values[1] < axis[6])
    {
        return Err(Error::numeric(format!(
            "{field} outer-twelfths coordinates are not strictly inside their sixths"
        )));
    }
    Ok(values.to_vec())
}

/// Frozen by `events` tests for the uneven grid's held-out coordinates, in the
/// same text form as the outer-twelfths hash.
pub(crate) const UNEVEN_CELL_CENTRES_COORDINATES_SHA256: &str =
    "7ae8e6a827e448c2bac67805d50ab3482ad8f14b20fc0ff197f7c14a7f158e60";

/// The ladder cell of the uneven grid's held-out set: the factor-2 cell from
/// minimum * 2^k to minimum * 2^(k+1), the middle one of each ladder.
pub(crate) const UNEVEN_HELD_OUT_LADDER_CELL: [u32; 2] = [2, 3];

/// Frozen by `events` tests for the fresh set of October 30, one cell lower on
/// each axis (`docs/development/uneven-grid-lower-cells-design.md`).
pub(crate) const UNEVEN_LOWER_CELL_CENTRES_COORDINATES_SHA256: &str =
    "e06f6ae56115c9834c8c5a8e0d761f18290f6e57f8068f2999ae540abf65844c";

/// The ladder cell of the fresh set, one below `UNEVEN_HELD_OUT_LADDER_CELL`.
pub(crate) const UNEVEN_LOWER_HELD_OUT_LADDER_CELL: [u32; 2] = [1, 2];

/// The uneven grid's held-out coordinates on one axis
/// (`docs/development/uneven-grid-held-out-design.md`): the centre of the
/// ladder cell `ladder[0]` for slew and `ladder[1]` for load, and the centre
/// between the `sixth`/6 and (`sixth`+1)/6 nodes. Each cell must be two
/// adjacent nodes of that axis's uneven calibration grid.
#[allow(clippy::too_many_arguments)]
fn uneven_cell_centres(
    minimum: f64,
    center: f64,
    maximum: f64,
    quarter: [f64; 2],
    slew: bool,
    ladder: [u32; 2],
    sixth: usize,
    field: &str,
) -> Result<Vec<f64>> {
    let (doublings, k) = if slew {
        (UNEVEN_SLEW_DOUBLINGS, ladder[0])
    } else {
        (UNEVEN_LOAD_DOUBLINGS, ladder[1])
    };
    let axis = uneven_axis(minimum, maximum, doublings, field)?;
    let sixths = sixths_axis(minimum, center, maximum, quarter, field)?;
    let cells = [
        [
            minimum * f64::from(1u32 << k),
            minimum * f64::from(1u32 << (k + 1)),
        ],
        [sixths[sixth], sixths[sixth + 1]],
    ];
    let mut values = Vec::with_capacity(2);
    for [lower, upper] in cells {
        let adjacent = axis.windows(2).any(|pair| {
            pair[0].to_bits() == lower.to_bits() && pair[1].to_bits() == upper.to_bits()
        });
        let value = midpoint(lower, upper, field)?;
        if !adjacent || !(lower < value && value < upper) {
            return Err(Error::numeric(format!(
                "{field} held-out cell is not one calibration cell of the uneven grid"
            )));
        }
        values.push(value);
    }
    Ok(values)
}

fn midpoint(left: f64, right: f64, field: &str) -> Result<f64> {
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

fn prepare_combinational(builder: &mut MoveBuilder, target: &[(Pin, Bit)]) -> Result<()> {
    for (pin, bit) in target {
        if *bit == Bit::High {
            builder.add(*pin, Bit::Low, Bit::High)?;
        }
    }
    Ok(())
}

fn prepare_storage(builder: &mut MoveBuilder, target: &[(Pin, Bit)], q_target: Bit) -> Result<()> {
    let target_clk = value_in_target(target, Pin::Clk).expect("validated clock pin");
    let target_d = value_in_target(target, Pin::D).expect("validated data pin");
    let target_de = value_in_target(target, Pin::De).expect("validated enable pin");

    // Establish CLK=0, DE=1, D=q_target, then apply one clean rising edge.
    builder.add(Pin::De, Bit::Low, Bit::High)?;
    if q_target == Bit::High {
        builder.add(Pin::D, Bit::Low, Bit::High)?;
    }
    builder.add(Pin::Clk, Bit::Low, Bit::High)?;

    if target_clk == Bit::Low {
        builder.add(Pin::Clk, Bit::High, Bit::Low)?;
    }
    if target_d != q_target {
        builder.add(Pin::D, q_target, target_d)?;
    }
    if target_de != Bit::High {
        builder.add(Pin::De, Bit::High, target_de)?;
    }
    Ok(())
}

struct MoveBuilder {
    settle_s: f64,
    moves: Vec<InputMove>,
}

impl MoveBuilder {
    fn new(settle_s: f64) -> Result<Self> {
        validate_positive_finite(settle_s, "settle_s")?;
        Ok(Self {
            settle_s,
            moves: Vec::new(),
        })
    }

    fn add(&mut self, pin: Pin, from: Bit, to: Bit) -> Result<()> {
        let at_s = match self.moves.last() {
            Some(previous) => {
                let previous_at_s = previous.at_s();
                let mut candidate = previous_at_s + self.settle_s;
                if !candidate.is_finite() || candidate <= previous_at_s {
                    return Err(Error::numeric(
                        "input move schedule overflows or collapses a settling interval",
                    ));
                }
                while candidate - previous_at_s < self.settle_s {
                    candidate = next_up(candidate).ok_or_else(|| {
                        Error::numeric("input move schedule cannot represent a settling interval")
                    })?;
                }
                candidate
            }
            None => self.settle_s,
        };
        self.moves.push(InputMove::new(pin, at_s, from, to)?);
        Ok(())
    }

    fn finish(self) -> Vec<InputMove> {
        self.moves
    }
}

fn next_up(value: f64) -> Option<f64> {
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    let next = f64::from_bits(value.to_bits().checked_add(1)?);
    next.is_finite().then_some(next)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::inputs::test_manifest_for_events;
    use super::super::types::{
        Bit, CalibrationGrid, CaseId, CaseKind, Cell, Edge, Event, EventId, InputManifest,
        InputMove, InvocationKey, InvocationPhase, Pin, ACCEPTANCE_MAX_CHILD_INVOCATIONS,
        CALIBRATION_MAX_CHILD_INVOCATIONS, READINESS_MAX_CHILD_INVOCATIONS,
    };
    use super::{
        cases, catalogue, expected_output, invocation_inventory, invocation_inventory_for_grid,
        midpoint, prepare, prepare_control, validate_invocation_inventory,
    };

    const SETTLE_S: f64 = 1.0e-12;

    fn pins(cell: Cell) -> &'static [Pin] {
        match cell {
            Cell::Inv1 | Cell::Clkbuf16 => &[Pin::A],
            Cell::Nand2_1 => &[Pin::A, Pin::B],
            Cell::Mux2_2 => &[Pin::A0, Pin::A1, Pin::S],
            Cell::Edfxtp1 => &[Pin::Clk, Pin::D, Pin::De],
        }
    }

    fn event(
        cell: Cell,
        changed: Pin,
        edge: Edge,
        before: &[(Pin, Bit)],
        q_before: Option<Bit>,
    ) -> super::super::types::Event {
        catalogue()
            .into_iter()
            .find(|candidate| {
                candidate.cell() == cell
                    && candidate.changed() == changed
                    && candidate.edge() == edge
                    && candidate.before() == before
                    && candidate.q_before() == q_before
            })
            .unwrap_or_else(|| panic!("event is absent from catalogue: {cell:?} {changed:?}"))
    }

    fn after_bit(edge: Edge) -> Bit {
        match edge {
            Edge::Rise => Bit::High,
            Edge::Fall => Bit::Low,
        }
    }

    fn assert_schedule(moves: &[InputMove]) {
        assert!(!moves.is_empty());
        for window in moves.windows(2) {
            assert!(window[1].at_s() > window[0].at_s());
            assert!(window[1].at_s() - window[0].at_s() >= SETTLE_S);
        }
        for input_move in moves {
            assert!(input_move.at_s().is_finite());
            assert!(input_move.at_s() > 0.0);
            assert_ne!(input_move.from(), input_move.to());
        }
    }

    #[test]
    fn catalogue_has_every_required_case_once() {
        let events = catalogue();
        assert_eq!(events.len(), 84);
        let ids: BTreeSet<_> = events.iter().map(|event| event.id().get()).collect();
        assert_eq!(ids.len(), 84);
        assert_eq!(ids, (0..84).collect());
    }

    #[test]
    fn catalogue_uses_explicit_cell_and_pin_order() {
        let events = catalogue();
        assert!(events
            .windows(2)
            .all(|window| window[0].id().get() + 1 == window[1].id().get()));
        for event in &events {
            assert_eq!(event.before().len(), pins(event.cell()).len());
            assert_eq!(
                event
                    .before()
                    .iter()
                    .map(|(pin, _)| *pin)
                    .collect::<Vec<_>>(),
                pins(event.cell())
            );
            let changed_before = event
                .before()
                .iter()
                .find_map(|(pin, bit)| (*pin == event.changed()).then_some(*bit))
                .unwrap();
            assert_eq!(
                changed_before,
                match event.edge() {
                    Edge::Rise => Bit::Low,
                    Edge::Fall => Bit::High,
                }
            );
            if event.cell() == Cell::Edfxtp1 {
                assert!(event.q_before().is_some());
            } else {
                assert!(event.q_before().is_none());
            }
        }
        assert_eq!(events[0].cell(), Cell::Inv1);
        assert_eq!(events[2].cell(), Cell::Nand2_1);
        assert_eq!(events[10].cell(), Cell::Mux2_2);
        assert_eq!(events[34].cell(), Cell::Clkbuf16);
        assert_eq!(events[36].cell(), Cell::Edfxtp1);
    }

    #[test]
    fn truth_handles_transitions_and_unchanged_outputs() {
        let inverter = event(Cell::Inv1, Pin::A, Edge::Rise, &[(Pin::A, Bit::Low)], None);
        assert_eq!(expected_output(&inverter, false).unwrap(), Bit::High);
        assert_eq!(expected_output(&inverter, true).unwrap(), Bit::Low);

        let nand = event(
            Cell::Nand2_1,
            Pin::A,
            Edge::Rise,
            &[(Pin::A, Bit::Low), (Pin::B, Bit::High)],
            None,
        );
        assert_eq!(expected_output(&nand, false).unwrap(), Bit::High);
        assert_eq!(expected_output(&nand, true).unwrap(), Bit::Low);

        let selector = event(
            Cell::Mux2_2,
            Pin::A1,
            Edge::Fall,
            &[
                (Pin::A0, Bit::Low),
                (Pin::A1, Bit::High),
                (Pin::S, Bit::Low),
            ],
            None,
        );
        assert_eq!(expected_output(&selector, false).unwrap(), Bit::Low);
        assert_eq!(expected_output(&selector, true).unwrap(), Bit::Low);

        let enabled_clock = event(
            Cell::Edfxtp1,
            Pin::Clk,
            Edge::Rise,
            &[
                (Pin::Clk, Bit::Low),
                (Pin::D, Bit::High),
                (Pin::De, Bit::High),
            ],
            Some(Bit::Low),
        );
        assert_eq!(expected_output(&enabled_clock, false).unwrap(), Bit::Low);
        assert_eq!(expected_output(&enabled_clock, true).unwrap(), Bit::High);

        let disabled_clock = event(
            Cell::Edfxtp1,
            Pin::Clk,
            Edge::Rise,
            &[
                (Pin::Clk, Bit::Low),
                (Pin::D, Bit::High),
                (Pin::De, Bit::Low),
            ],
            Some(Bit::Low),
        );
        assert_eq!(expected_output(&disabled_clock, false).unwrap(), Bit::Low);
        assert_eq!(expected_output(&disabled_clock, true).unwrap(), Bit::Low);

        let falling_clock = event(
            Cell::Edfxtp1,
            Pin::Clk,
            Edge::Fall,
            &[
                (Pin::Clk, Bit::High),
                (Pin::D, Bit::High),
                (Pin::De, Bit::High),
            ],
            Some(Bit::Low),
        );
        assert_eq!(expected_output(&falling_clock, false).unwrap(), Bit::Low);
        assert_eq!(expected_output(&falling_clock, true).unwrap(), Bit::Low);

        let data_change_while_high = event(
            Cell::Edfxtp1,
            Pin::D,
            Edge::Rise,
            &[
                (Pin::Clk, Bit::High),
                (Pin::D, Bit::Low),
                (Pin::De, Bit::High),
            ],
            Some(Bit::High),
        );
        assert_eq!(
            expected_output(&data_change_while_high, false).unwrap(),
            Bit::High
        );
        assert_eq!(
            expected_output(&data_change_while_high, true).unwrap(),
            Bit::High
        );
    }

    #[test]
    fn every_preparation_has_one_final_measured_transition() {
        for event in catalogue() {
            let moves = prepare(&event, SETTLE_S).unwrap();
            assert_schedule(&moves);
            let measured = moves.last().unwrap();
            assert_eq!(measured.pin(), event.changed());
            assert_eq!(measured.from(), event_before(&event, event.changed()));
            assert_eq!(measured.to(), after_bit(event.edge()));
            assert_ne!(measured.from(), measured.to());
        }
    }

    #[test]
    fn storage_preparation_is_independent_state_machine() {
        for event in catalogue()
            .into_iter()
            .filter(|event| event.cell() == Cell::Edfxtp1)
        {
            let moves = prepare(&event, SETTLE_S).unwrap();
            let measured_index = moves.len() - 1;
            let mut state = [
                (Pin::Clk, Bit::Low),
                (Pin::D, Bit::Low),
                (Pin::De, Bit::Low),
            ];
            let mut setup_clock_rises = 0;
            for input_move in &moves[..measured_index] {
                let current = state_value(&state, input_move.pin());
                assert_eq!(current, input_move.from());
                if input_move.pin() == Pin::Clk
                    && input_move.from() == Bit::Low
                    && input_move.to() == Bit::High
                {
                    setup_clock_rises += 1;
                    assert_eq!(state_value(&state, Pin::De), Bit::High);
                    assert_eq!(state_value(&state, Pin::D), event.q_before().unwrap());
                }
                set_state(&mut state, input_move.pin(), input_move.to());
            }
            assert_eq!(setup_clock_rises, 1);
            assert_eq!(
                state.iter().copied().collect::<Vec<_>>(),
                event.before().to_vec()
            );
            let measured = &moves[measured_index];
            assert_eq!(measured.from(), state_value(&state, measured.pin()));
            assert_eq!(measured.to(), after_bit(event.edge()));
            let clean_rise_index = moves[..measured_index]
                .iter()
                .position(|input_move| {
                    input_move.pin() == Pin::Clk
                        && input_move.from() == Bit::Low
                        && input_move.to() == Bit::High
                })
                .unwrap();
            assert!(moves[clean_rise_index + 1..measured_index]
                .iter()
                .all(|input_move| {
                    input_move.pin() != Pin::Clk
                        || input_move.from() != Bit::Low
                        || input_move.to() != Bit::High
                }));
        }
    }

    #[test]
    fn storage_controls_evolve_q_for_every_initial_and_final_recipe() {
        let mut changed_q_events = 0;
        let mut unchanged_q_events = 0;
        for event in catalogue()
            .into_iter()
            .filter(|event| event.cell() == Cell::Edfxtp1)
        {
            let q_before = event.q_before().unwrap();
            let q_after = expected_output(&event, true).unwrap();
            if q_after == q_before {
                unchanged_q_events += 1;
            } else {
                changed_q_events += 1;
            }
            for kind in [
                CaseKind::CalibrationInitialControl,
                CaseKind::CalibrationFinalControl,
                CaseKind::HeldOutInitialControl,
                CaseKind::HeldOutFinalControl,
            ] {
                let after = matches!(
                    kind,
                    CaseKind::CalibrationFinalControl | CaseKind::HeldOutFinalControl
                );
                let expected_q = if after { q_after } else { q_before };
                let moves = prepare_control(&event, kind, SETTLE_S).unwrap();
                assert_storage_control_state(&moves, &event, after, expected_q);
            }
        }
        assert!(changed_q_events > 0);
        assert!(unchanged_q_events > 0);
    }

    #[test]
    fn controls_cover_separate_grids_and_exact_inventory() {
        let manifest = test_manifest_for_events();
        for (kind, expected_len) in [
            (CaseKind::Calibration, 756),
            (CaseKind::HeldOut, 336),
            (CaseKind::CalibrationInitialControl, 756),
            (CaseKind::CalibrationFinalControl, 756),
            (CaseKind::HeldOutInitialControl, 336),
            (CaseKind::HeldOutFinalControl, 336),
        ] {
            let cases = cases(&manifest, kind).unwrap();
            assert_eq!(cases.len(), expected_len);
            let ids: BTreeSet<_> = cases.iter().map(|case| case.id().clone()).collect();
            assert_eq!(ids.len(), expected_len);
            assert!(cases.iter().all(|case| {
                case.slew_s().is_finite()
                    && case.slew_s() > 0.0
                    && case.load_f().is_finite()
                    && case.load_f() > 0.0
            }));
        }
        assert_eq!(84 * 3 * 3, READINESS_MAX_CHILD_INVOCATIONS as usize);
        assert_eq!(84 * 9 * 3 * 3, CALIBRATION_MAX_CHILD_INVOCATIONS as usize);
        assert_eq!(84 * 4 * 3 * 3, ACCEPTANCE_MAX_CHILD_INVOCATIONS as usize);
    }

    fn fine_and_legacy_manifests() -> (InputManifest, InputManifest) {
        let fine = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let legacy = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration.json"
        ))
        .unwrap();
        assert_eq!(fine.calibration_grid(), CalibrationGrid::UniformSixths7x7);
        assert_eq!(legacy.calibration_grid(), CalibrationGrid::Legacy3x3);
        (fine, legacy)
    }

    #[test]
    fn fine_grid_has_the_exact_4116_condition_and_37044_call_inventory() {
        let (fine, legacy) = fine_and_legacy_manifests();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let fine_cases = cases(&fine, kind).unwrap();
            assert_eq!(fine_cases.len(), 4_116);
            let ids: BTreeSet<_> = fine_cases.iter().map(|case| case.id().clone()).collect();
            assert_eq!(ids.len(), 4_116);
            assert_eq!(cases(&legacy, kind).unwrap().len(), 756);
            let retained = fine_cases
                .iter()
                .filter(|case| case.id().slew_index() % 3 == 0 && case.id().load_index() % 3 == 0)
                .count();
            assert_eq!(fine_cases.len() - retained, 3_360);
        }
        for kind in [
            CaseKind::HeldOut,
            CaseKind::HeldOutInitialControl,
            CaseKind::HeldOutFinalControl,
        ] {
            assert_eq!(cases(&fine, kind).unwrap(), cases(&legacy, kind).unwrap());
        }

        let inventory = invocation_inventory_for_grid(
            InvocationPhase::Calibration,
            CalibrationGrid::UniformSixths7x7,
        )
        .unwrap();
        assert_eq!(inventory.keys().len(), 37_044);
        for grid in [
            CalibrationGrid::Legacy3x3,
            CalibrationGrid::UniformSixths7x7,
        ] {
            assert_eq!(
                grid.calibration_invocations() as usize,
                grid.calibration_conditions() * 9
            );
        }
        assert_eq!(
            inventory.keys().len() as u64,
            crate::cell_current::types::FINE_GRID_CALIBRATION_MAX_CHILD_INVOCATIONS
        );
        assert_eq!(
            fine.phase_limits()
                .calibration()
                .maximum_child_invocations(),
            37_044
        );
        assert_eq!(
            inventory.calibration_grid(),
            Some(CalibrationGrid::UniformSixths7x7)
        );
        assert_eq!(
            validate_invocation_inventory(InvocationPhase::Calibration, inventory.keys()).unwrap(),
            inventory
        );
        // Every condition has event, initial and final control calls at three levels.
        for chunk in inventory.keys().chunks_exact(9) {
            let kinds = chunk
                .iter()
                .map(|key| (key.kind(), key.level()))
                .collect::<Vec<_>>();
            assert_eq!(
                kinds,
                [
                    CaseKind::Calibration,
                    CaseKind::CalibrationInitialControl,
                    CaseKind::CalibrationFinalControl,
                ]
                .iter()
                .flat_map(|kind| (0..3).map(move |level| (*kind, level)))
                .collect::<Vec<_>>()
            );
            assert!(chunk.iter().all(|key| key.event() == chunk[0].event()
                && key.slew_index() == chunk[0].slew_index()
                && key.load_index() == chunk[0].load_index()));
        }
        for phase in [InvocationPhase::Readiness, InvocationPhase::Acceptance] {
            assert_eq!(
                invocation_inventory_for_grid(phase, CalibrationGrid::UniformSixths7x7).unwrap(),
                invocation_inventory(phase).unwrap()
            );
        }
        let mut reordered = inventory.keys().to_vec();
        reordered.swap(0, 9);
        assert!(validate_invocation_inventory(InvocationPhase::Calibration, &reordered).is_err());
        let mut truncated = inventory.keys().to_vec();
        truncated.pop();
        assert!(validate_invocation_inventory(InvocationPhase::Calibration, &truncated).is_err());
    }

    fn event_axes(inputs: &InputManifest, event: u16) -> (Vec<f64>, Vec<f64>) {
        let event_cases = cases(inputs, CaseKind::Calibration)
            .unwrap()
            .into_iter()
            .filter(|case| case.id().event().get() == event)
            .collect::<Vec<_>>();
        let slews = event_cases
            .iter()
            .filter(|case| case.id().load_index() == 0)
            .map(|case| case.slew_s())
            .collect();
        let loads = event_cases
            .iter()
            .filter(|case| case.id().slew_index() == 0)
            .map(|case| case.load_f())
            .collect();
        (slews, loads)
    }

    #[test]
    fn uneven_grid_has_the_approved_axes_and_102762_call_inventory() {
        let uneven = crate::cell_current::parse_inputs(include_bytes!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
        ))
        .unwrap();
        let (fine, _) = fine_and_legacy_manifests();
        assert_eq!(uneven.calibration_grid(), CalibrationGrid::UnevenFactorTwo);
        assert_eq!(
            CalibrationGrid::UnevenFactorTwo.calibration_conditions(),
            11_418
        );
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let uneven_cases = cases(&uneven, kind).unwrap();
            assert_eq!(uneven_cases.len(), 11_418);
            let ids: BTreeSet<_> = uneven_cases.iter().map(|case| case.id().clone()).collect();
            assert_eq!(ids.len(), 11_418);
        }
        let bits = |axis: &[f64]| axis.iter().map(|value| value.to_bits()).collect::<Vec<_>>();
        let ladder = |minimum: f64, points: u32| {
            (0..points)
                .map(|k| minimum * f64::from(1u32 << k))
                .collect::<Vec<_>>()
        };
        // One event per cell: inverter, NAND2, MUX2, clock buffer, flip-flop.
        for (event, extra_loads, first_fine_load, load_count) in [
            (0, 0, 2, 12),
            (2, 0, 2, 12),
            (10, 0, 1, 13),
            (34, 2, 1, 15),
            (36, 0, 2, 12),
        ] {
            let (slews, loads) = event_axes(&uneven, event);
            let (fine_slews, fine_loads) = event_axes(&fine, event);
            let mut expected_slews = ladder(fine_slews[0], 6);
            expected_slews.extend_from_slice(&fine_slews[2..]);
            assert_eq!(bits(&slews), bits(&expected_slews), "event {event} slews");
            let mut expected_loads = ladder(fine_loads[0], 7 + extra_loads);
            expected_loads.extend_from_slice(&fine_loads[first_fine_load..]);
            assert_eq!(bits(&loads), bits(&expected_loads), "event {event} loads");
            assert_eq!(loads.len(), load_count);
            assert_eq!(slews.len(), 11);
            assert!((slews[5] - 320e-12).abs() < 1e-24 && (loads[6] - 32e-15).abs() < 1e-27);
            for axis in [&slews, &loads] {
                assert!(axis.windows(2).all(|pair| pair[1] / pair[0] <= 2.0 + 1e-12));
            }
        }

        let inventory = invocation_inventory_for_grid(
            InvocationPhase::Calibration,
            CalibrationGrid::UnevenFactorTwo,
        )
        .unwrap();
        assert_eq!(inventory.keys().len(), 102_762);
        assert_eq!(
            inventory.keys().len() as u64,
            CalibrationGrid::UnevenFactorTwo.calibration_invocations()
        );
        assert_eq!(
            uneven
                .phase_limits()
                .calibration()
                .maximum_child_invocations(),
            102_762
        );
        assert_eq!(
            inventory.calibration_grid(),
            Some(CalibrationGrid::UnevenFactorTwo)
        );
        assert_eq!(
            validate_invocation_inventory(InvocationPhase::Calibration, inventory.keys()).unwrap(),
            inventory
        );
        let case_keys = cases(&uneven, CaseKind::Calibration)
            .unwrap()
            .iter()
            .map(|case| {
                (
                    case.id().event(),
                    case.id().slew_index(),
                    case.id().load_index(),
                )
            })
            .collect::<Vec<_>>();
        let inventory_keys = inventory
            .keys()
            .chunks_exact(9)
            .map(|chunk| {
                (
                    chunk[0].event(),
                    chunk[0].slew_index(),
                    chunk[0].load_index(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(case_keys, inventory_keys);

        let uneven_bytes = include_str!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
        );
        let fine_bytes = include_str!(
            "../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        );
        for tampered in [
            uneven_bytes.replace("uneven_factor_two_v1", "uniform_sixths_7x7"),
            fine_bytes.replace("uniform_sixths_7x7", "uneven_factor_two_v1"),
        ] {
            assert!(crate::cell_current::parse_inputs(tampered.as_bytes()).is_err());
        }
    }

    #[test]
    fn fine_grid_keeps_legacy_coordinates_and_avoids_every_held_out_coordinate() {
        let (fine, legacy) = fine_and_legacy_manifests();
        let mut cells = BTreeSet::new();
        for kind in [
            CaseKind::Calibration,
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            let fine_cases = cases(&fine, kind).unwrap();
            let legacy_cases = cases(&legacy, kind).unwrap();
            let held_out = cases(&fine, CaseKind::HeldOut).unwrap();
            for (event_index, (event_fine, event_legacy)) in fine_cases
                .chunks_exact(49)
                .zip(legacy_cases.chunks_exact(9))
                .enumerate()
            {
                let event_held_out = &held_out[event_index * 4..event_index * 4 + 4];
                let cell = catalogue()[event_index].cell();
                cells.insert(format!("{cell:?}"));
                let slews = (0..7)
                    .map(|i| event_fine[i * 7].slew_s())
                    .collect::<Vec<_>>();
                let loads = (0..7).map(|j| event_fine[j].load_f()).collect::<Vec<_>>();
                for case in event_fine {
                    let (i, j) = (
                        case.id().slew_index() as usize,
                        case.id().load_index() as usize,
                    );
                    assert_eq!(case.slew_s().to_bits(), slews[i].to_bits());
                    assert_eq!(case.load_f().to_bits(), loads[j].to_bits());
                }
                for (axis, legacy_axis, held) in [
                    (
                        &slews,
                        (0..3)
                            .map(|i| event_legacy[i * 3].slew_s())
                            .collect::<Vec<_>>(),
                        [event_held_out[0].slew_s(), event_held_out[2].slew_s()],
                    ),
                    (
                        &loads,
                        (0..3).map(|j| event_legacy[j].load_f()).collect::<Vec<_>>(),
                        [event_held_out[0].load_f(), event_held_out[1].load_f()],
                    ),
                ] {
                    // Legacy endpoints and midpoint are retained bit for bit.
                    for (index, value) in legacy_axis.iter().enumerate() {
                        assert_eq!(axis[index * 3].to_bits(), value.to_bits());
                    }
                    let (low, high) = (axis[0], axis[6]);
                    for (k, value) in axis.iter().enumerate() {
                        let fraction = (value - low) / (high - low);
                        assert!((fraction - k as f64 / 6.0).abs() < 1e-12);
                    }
                    assert!(axis[1] < held[0] && held[0] < axis[2]);
                    assert!(axis[4] < held[1] && held[1] < axis[5]);
                    for value in axis.iter() {
                        assert!(held.iter().all(|h| h.to_bits() != value.to_bits()));
                    }
                }
            }
        }
        assert_eq!(cells.len(), 5);
        // Controls use exactly the event coordinates.
        let events = cases(&fine, CaseKind::Calibration).unwrap();
        for kind in [
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
        ] {
            for (control, event) in cases(&fine, kind).unwrap().iter().zip(&events) {
                assert_eq!(control.slew_s().to_bits(), event.slew_s().to_bits());
                assert_eq!(control.load_f().to_bits(), event.load_f().to_bits());
            }
        }
    }

    /// SHA-256 of every fine-grid calibration coordinate, one line per case:
    /// `event,slew_index,load_index,slew_s_bits,load_f_bits` in hexadecimal.
    pub(crate) const FINE_GRID_COORDINATES_SHA256: &str =
        "9a2b5b34320df1ff85dfadf1a9584956adc1ecc7395146fd723f9166612fbe84";
    use crate::cell_current::acceptance_reference::OUTER_TWELFTHS_COORDINATES_SHA256;

    fn coordinate_text(cases: &[crate::cell_current::Case]) -> String {
        cases
            .iter()
            .map(|case| {
                format!(
                    "{},{},{},{:016x},{:016x}\n",
                    case.id().event().get(),
                    case.id().slew_index(),
                    case.id().load_index(),
                    case.slew_s().to_bits(),
                    case.load_f().to_bits()
                )
            })
            .collect()
    }

    #[test]
    fn outer_twelfths_set_is_fresh_frozen_and_never_the_default() {
        use super::super::types::HeldOutSet;
        use sha2::{Digest, Sha256};
        let (fine, legacy) = fine_and_legacy_manifests();
        assert_eq!(fine.held_out_set(), HeldOutSet::Quarter);
        assert!(legacy
            .clone()
            .with_held_out_set(HeldOutSet::OuterTwelfths)
            .is_err());
        let fresh = fine
            .clone()
            .with_held_out_set(HeldOutSet::OuterTwelfths)
            .unwrap();
        assert_ne!(fresh, fine);
        assert_eq!(fresh.original_bytes_sha256(), fine.original_bytes_sha256());
        let calibration = cases(&fine, CaseKind::Calibration).unwrap();
        let quarter = cases(&fine, CaseKind::HeldOut).unwrap();
        for kind in [
            CaseKind::HeldOut,
            CaseKind::HeldOutInitialControl,
            CaseKind::HeldOutFinalControl,
        ] {
            let new = cases(&fresh, kind).unwrap();
            let old = cases(&fine, kind).unwrap();
            assert_eq!(new.len(), 336);
            for (event, (new, old)) in new.chunks_exact(4).zip(old.chunks_exact(4)).enumerate() {
                let metadata = fine
                    .cells()
                    .iter()
                    .find(|m| m.cell() == catalogue()[event].cell())
                    .unwrap();
                let (s0, s1) = (
                    metadata.legal_slew().minimum_s(),
                    metadata.legal_slew().maximum_s(),
                );
                let (l0, l1) = (
                    metadata.legal_load().minimum_f(),
                    metadata.legal_load().maximum_f(),
                );
                let grid = &calibration[event * 49..event * 49 + 49];
                for (case, previous) in new.iter().zip(old) {
                    assert_eq!(case.id(), previous.id());
                    let (i, j) = (case.id().slew_index(), case.id().load_index());
                    let slew = [s0 + (s1 - s0) / 12.0, s0 + (s1 - s0) * 11.0 / 12.0][i as usize];
                    let load = [l0 + (l1 - l0) / 12.0, l0 + (l1 - l0) * 11.0 / 12.0][j as usize];
                    // The checked cell midpoint equals k/12 up to rounding.
                    assert!((case.slew_s() - slew).abs() <= 1e-12 * slew);
                    assert!((case.load_f() - load).abs() <= 1e-12 * load);
                    let (slew, load) = (case.slew_s(), case.load_f());
                    // Strictly inside the outer calibration cells, never on a
                    // calibration or consumed quarter-point coordinate.
                    let (a, b) = if i == 0 { (0, 1) } else { (5, 6) };
                    assert!(grid[a * 7].slew_s() < slew && slew < grid[b * 7].slew_s());
                    let (a, b) = if j == 0 { (0, 1) } else { (5, 6) };
                    assert!(grid[a].load_f() < load && load < grid[b].load_f());
                    assert!(quarter
                        .iter()
                        .all(|q| q.slew_s() != slew && q.load_f() != load));
                }
            }
        }
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(coordinate_text(&cases(&fresh, CaseKind::HeldOut).unwrap()))
            ),
            OUTER_TWELFTHS_COORDINATES_SHA256
        );
    }

    #[test]
    fn uneven_cell_centre_set_matches_the_design_and_is_frozen() {
        use super::super::types::HeldOutSet;
        use sha2::{Digest, Sha256};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
        let uneven = crate::cell_current::parse_inputs(
            &std::fs::read(root.join("input-manifest-r2-calibration-uneven-grid.json")).unwrap(),
        )
        .unwrap();
        let (fine, _) = fine_and_legacy_manifests();
        assert_eq!(uneven.held_out_set(), HeldOutSet::Quarter);
        assert!(fine
            .clone()
            .with_held_out_set(HeldOutSet::UnevenCellCentres)
            .is_err());
        assert!(uneven
            .clone()
            .with_held_out_set(HeldOutSet::OuterTwelfths)
            .is_err());
        let set = uneven
            .with_held_out_set(HeldOutSet::UnevenCellCentres)
            .unwrap();
        let held_out = cases(&set, CaseKind::HeldOut).unwrap();
        let calibration = cases(&set, CaseKind::Calibration).unwrap();
        assert_eq!(held_out.len(), 336);
        // The design note's coordinates, to a femtosecond and an attofarad.
        let uniform_load = |event: u16| match event {
            0..=1 => 105.957e-15,
            2..=9 => 97.413e-15,
            10..=33 => 173.783e-15,
            34..=35 => 893.694e-15,
            _ => 100.083e-15,
        };
        for case in &held_out {
            let id = case.id();
            let slew = [60e-12, 879.1667e-12][usize::from(id.slew_index())];
            let load = [6e-15, uniform_load(id.event().get())][usize::from(id.load_index())];
            assert!((case.slew_s() - slew).abs() < 1e-15, "{id:?}");
            assert!((case.load_f() - load).abs() < 1e-18, "{id:?}");
            // Each lies strictly inside one cell of its event's grid, at its centre.
            let nodes: Vec<_> = calibration
                .iter()
                .filter(|other| other.id().event() == id.event())
                .collect();
            let axis = |values: Vec<f64>| {
                let mut values = values;
                values.sort_by(f64::total_cmp);
                values.dedup();
                values
            };
            let slews = axis(nodes.iter().map(|n| n.slew_s()).collect());
            let loads = axis(nodes.iter().map(|n| n.load_f()).collect());
            for (axis, value) in [(&slews, case.slew_s()), (&loads, case.load_f())] {
                let cell = axis
                    .windows(2)
                    .find(|pair| pair[0] < value && value < pair[1])
                    .unwrap();
                assert_eq!(value, (cell[0] + cell[1]) / 2.0);
            }
        }
        // One condition has a filled calibration node as a cell corner:
        // MUX2 event 23 at 60 ps and 6 fF, corner (23, 2, 4).
        let filled = [(23u16, 2u8, 4u8), (34, 5, 9), (34, 6, 14)];
        let adjacent: Vec<_> = held_out
            .iter()
            .filter(|case| {
                let id = case.id();
                let corners = |index: u8, ladder: u8, uniform: u8| {
                    if index == 0 {
                        [ladder, ladder + 1]
                    } else {
                        [uniform, uniform + 1]
                    }
                };
                let uniform_slew = 7;
                let uniform_load = match id.event().get() {
                    10..=33 => 9,
                    34..=35 => 11,
                    _ => 8,
                };
                let slews = corners(id.slew_index(), 2, uniform_slew);
                let loads = corners(id.load_index(), 3, uniform_load);
                filled.iter().any(|(event, slew, load)| {
                    *event == id.event().get() && slews.contains(slew) && loads.contains(load)
                })
            })
            .map(|case| case.id().clone())
            .collect();
        assert_eq!(adjacent.len(), 1);
        assert_eq!(
            (
                adjacent[0].event().get(),
                adjacent[0].slew_index(),
                adjacent[0].load_index()
            ),
            (23, 0, 0)
        );
        assert_eq!(
            format!("{:x}", Sha256::digest(coordinate_text(&held_out))),
            super::UNEVEN_CELL_CENTRES_COORDINATES_SHA256
        );
    }

    #[test]
    fn uneven_lower_cell_centre_set_matches_the_design_and_is_frozen() {
        use super::super::types::HeldOutSet;
        use sha2::{Digest, Sha256};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/cell-current");
        let inputs = crate::cell_current::parse_inputs(
            &std::fs::read(root.join("input-manifest-r2-calibration-uneven-grid.json")).unwrap(),
        )
        .unwrap();
        let (fine, _) = fine_and_legacy_manifests();
        assert!(fine
            .clone()
            .with_held_out_set(HeldOutSet::UnevenLowerCellCentres)
            .is_err());
        let lower = inputs
            .clone()
            .with_held_out_set(HeldOutSet::UnevenLowerCellCentres)
            .unwrap();
        let held_out = cases(&lower, CaseKind::HeldOut).unwrap();
        assert_eq!(held_out.len(), 336);
        let consumed: Vec<_> = [HeldOutSet::Quarter, HeldOutSet::UnevenCellCentres]
            .into_iter()
            .map(|set| {
                cases(
                    &inputs.clone().with_held_out_set(set).unwrap(),
                    CaseKind::HeldOut,
                )
                .unwrap()
            })
            .collect();
        let calibration = cases(&inputs, CaseKind::Calibration).unwrap();
        let sixths = |minimum: f64, maximum: f64, k: f64| minimum + (maximum - minimum) * k / 6.0;
        for case in &held_out {
            let id = case.id();
            let cell = catalogue()[usize::from(id.event().get())].cell();
            let metadata = lower.cells().iter().find(|c| c.cell() == cell).unwrap();
            let (low, high) = (
                metadata.legal_load().minimum_f(),
                metadata.legal_load().maximum_f(),
            );
            let slew = if id.slew_index() == 0 {
                30e-12
            } else {
                sixths(10e-12, 1.5e-9, 2.5)
            };
            let load = if id.load_index() == 0 {
                3e-15
            } else {
                sixths(low, high, 2.5)
            };
            assert!((case.slew_s() - slew).abs() <= 1e-12 * slew, "{id:?}");
            assert!((case.load_f() - load).abs() <= 1e-12 * load, "{id:?}");
            // A cell centre: never a calibration or consumed coordinate.
            let same_event = |c: &&crate::cell_current::Case| c.id().event() == id.event();
            for other in calibration.iter().filter(same_event) {
                assert!(other.slew_s() != case.slew_s() || other.load_f() != case.load_f());
            }
            for set in &consumed {
                for other in set.iter().filter(same_event) {
                    assert!(other.slew_s() != case.slew_s() && other.load_f() != case.load_f());
                }
            }
        }
        assert_eq!(
            format!("{:x}", Sha256::digest(coordinate_text(&held_out))),
            super::UNEVEN_LOWER_CELL_CENTRES_COORDINATES_SHA256
        );
    }

    #[test]
    fn fine_grid_physical_coordinates_are_frozen() {
        use sha2::{Digest, Sha256};
        let (fine, _) = fine_and_legacy_manifests();
        let mut text = String::new();
        for case in cases(&fine, CaseKind::Calibration).unwrap() {
            text.push_str(&format!(
                "{},{},{},{:016x},{:016x}\n",
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
                case.slew_s().to_bits(),
                case.load_f().to_bits()
            ));
        }
        assert_eq!(
            format!("{:x}", Sha256::digest(text.as_bytes())),
            FINE_GRID_COORDINATES_SHA256
        );
    }

    #[test]
    fn case_axes_use_endpoints_midpoint_and_adjacent_centers() {
        let manifest = test_manifest_for_events();
        let calibration = cases(&manifest, CaseKind::Calibration).unwrap();
        let held_out = cases(&manifest, CaseKind::HeldOut).unwrap();
        let calibration_first_event = &calibration[..9];
        let held_out_first_event = &held_out[..4];

        let slew_minimum = calibration_first_event[0].slew_s();
        let slew_center = calibration_first_event[3].slew_s();
        let slew_maximum = calibration_first_event[6].slew_s();
        assert_eq!(slew_center, (slew_minimum + slew_maximum) / 2.0);
        assert_eq!(
            held_out_first_event[0].slew_s(),
            (slew_minimum + slew_center) / 2.0
        );
        assert_eq!(
            held_out_first_event[2].slew_s(),
            (slew_center + slew_maximum) / 2.0
        );

        let load_minimum = calibration_first_event[0].load_f();
        let load_center = calibration_first_event[1].load_f();
        let load_maximum = calibration_first_event[2].load_f();
        assert_eq!(load_center, (load_minimum + load_maximum) / 2.0);
        assert_eq!(
            held_out_first_event[0].load_f(),
            (load_minimum + load_center) / 2.0
        );
        assert_eq!(
            held_out_first_event[1].load_f(),
            (load_center + load_maximum) / 2.0
        );
    }

    #[test]
    fn invocation_inventory_has_exact_distinct_phase_keys() {
        let readiness = invocation_inventory(InvocationPhase::Readiness).unwrap();
        let calibration = invocation_inventory(InvocationPhase::Calibration).unwrap();
        let acceptance = invocation_inventory(InvocationPhase::Acceptance).unwrap();
        assert_eq!(readiness.keys().len(), 756);
        assert_eq!(calibration.keys().len(), 6_804);
        assert_eq!(acceptance.keys().len(), 3_024);

        assert_eq!(readiness.keys()[0].phase(), InvocationPhase::Readiness);
        assert_eq!(readiness.keys()[0].event(), EventId::try_new(0).unwrap());
        assert_eq!(readiness.keys()[0].slew_index(), 1);
        assert_eq!(readiness.keys()[0].load_index(), 1);
        assert_eq!(readiness.keys()[0].kind(), CaseKind::Calibration);
        assert_eq!(readiness.keys()[0].level(), 0);
        assert!(readiness.keys().iter().all(|key| {
            key.phase() == InvocationPhase::Readiness
                && key.slew_index() == 1
                && key.load_index() == 1
                && matches!(
                    key.kind(),
                    CaseKind::Calibration
                        | CaseKind::CalibrationInitialControl
                        | CaseKind::CalibrationFinalControl
                )
        }));
        assert!(calibration.keys().iter().all(|key| {
            key.phase() == InvocationPhase::Calibration
                && matches!(
                    key.kind(),
                    CaseKind::Calibration
                        | CaseKind::CalibrationInitialControl
                        | CaseKind::CalibrationFinalControl
                )
        }));
        assert!(acceptance.keys().iter().all(|key| {
            key.phase() == InvocationPhase::Acceptance
                && matches!(
                    key.kind(),
                    CaseKind::HeldOut
                        | CaseKind::HeldOutInitialControl
                        | CaseKind::HeldOutFinalControl
                )
        }));
        assert!(calibration
            .keys()
            .iter()
            .all(|key| key.slew_index() < 3 && key.load_index() < 3));
        assert!(acceptance
            .keys()
            .iter()
            .all(|key| key.slew_index() < 2 && key.load_index() < 2));

        for inventory in [&readiness, &calibration, &acceptance] {
            let unique = inventory.keys().iter().copied().collect::<BTreeSet<_>>();
            assert_eq!(unique.len(), inventory.keys().len());
        }
        for event_id in 0..84 {
            for inventory in [&readiness, &calibration, &acceptance] {
                let per_condition = inventory
                    .keys()
                    .iter()
                    .filter(|key| key.event().get() == event_id)
                    .collect::<Vec<_>>();
                let condition_count = if inventory.phase() == InvocationPhase::Readiness {
                    1
                } else if inventory.phase() == InvocationPhase::Calibration {
                    9
                } else {
                    4
                };
                assert_eq!(per_condition.len(), condition_count * 3 * 3);
                for key in per_condition {
                    let peers = inventory.keys().iter().filter(|peer| {
                        peer.event() == key.event()
                            && peer.slew_index() == key.slew_index()
                            && peer.load_index() == key.load_index()
                    });
                    let peers = peers.collect::<Vec<_>>();
                    assert_eq!(peers.len(), 9);
                    assert_eq!(
                        peers
                            .iter()
                            .filter(|peer| peer.kind() == CaseKind::Calibration)
                            .count(),
                        if inventory.phase() == InvocationPhase::Acceptance {
                            0
                        } else {
                            3
                        }
                    );
                    assert_eq!(
                        peers
                            .iter()
                            .filter(|peer| peer.kind() == CaseKind::HeldOut)
                            .count(),
                        if inventory.phase() == InvocationPhase::Acceptance {
                            3
                        } else {
                            0
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn invocation_inventory_rejects_duplicate_missing_and_wrong_phase_keys() {
        let inventory = invocation_inventory(InvocationPhase::Calibration).unwrap();
        let mut duplicate_level = inventory.keys().to_vec();
        duplicate_level[1] = duplicate_level[0];
        let duplicate_error =
            validate_invocation_inventory(InvocationPhase::Calibration, &duplicate_level)
                .unwrap_err();
        assert!(format!("{duplicate_error:?}").contains("repeat"));

        let mut missing = inventory.keys().to_vec();
        missing.pop();
        assert!(validate_invocation_inventory(InvocationPhase::Calibration, &missing).is_err());

        let readiness = invocation_inventory(InvocationPhase::Readiness).unwrap();
        assert!(
            validate_invocation_inventory(InvocationPhase::Calibration, readiness.keys()).is_err()
        );

        let held_out = invocation_inventory(InvocationPhase::Acceptance).unwrap();
        assert!(
            validate_invocation_inventory(InvocationPhase::Calibration, held_out.keys()).is_err()
        );

        // 29 is past the largest grid axis (the refined grid's clock-buffer loads).
        let bad_level = InvocationKey::try_new(
            InvocationPhase::Calibration,
            EventId::try_new(0).unwrap(),
            29,
            0,
            CaseKind::Calibration,
            0,
        );
        assert!(bad_level.is_err());

        // Index 3 is well formed for the 7 x 7 grid but foreign to the 3 x 3 inventory.
        let mut foreign = inventory.keys().to_vec();
        foreign[0] = InvocationKey::try_new(
            InvocationPhase::Calibration,
            EventId::try_new(0).unwrap(),
            3,
            0,
            CaseKind::Calibration,
            0,
        )
        .unwrap();
        assert!(validate_invocation_inventory(InvocationPhase::Calibration, &foreign).is_err());
    }

    #[test]
    fn controls_prepare_enabled_and_unchanged_outputs_without_measured_edge() {
        let enabled_clock = event(
            Cell::Edfxtp1,
            Pin::Clk,
            Edge::Rise,
            &[
                (Pin::Clk, Bit::Low),
                (Pin::D, Bit::High),
                (Pin::De, Bit::High),
            ],
            Some(Bit::Low),
        );
        let initial = prepare_control(
            &enabled_clock,
            CaseKind::CalibrationInitialControl,
            SETTLE_S,
        )
        .unwrap();
        let final_state =
            prepare_control(&enabled_clock, CaseKind::CalibrationFinalControl, SETTLE_S).unwrap();
        assert_schedule(&initial);
        assert_schedule(&final_state);
        assert_prepared_inputs(&initial, &enabled_clock, false);
        assert_prepared_inputs(&final_state, &enabled_clock, true);

        let unchanged = event(
            Cell::Mux2_2,
            Pin::A1,
            Edge::Fall,
            &[
                (Pin::A0, Bit::Low),
                (Pin::A1, Bit::High),
                (Pin::S, Bit::Low),
            ],
            None,
        );
        for kind in [
            CaseKind::CalibrationInitialControl,
            CaseKind::CalibrationFinalControl,
            CaseKind::HeldOutInitialControl,
            CaseKind::HeldOutFinalControl,
        ] {
            let moves = prepare_control(&unchanged, kind, SETTLE_S).unwrap();
            if !moves.is_empty() {
                assert_schedule(&moves);
            }
            assert!(moves.iter().all(|input_move| {
                input_move.pin() != unchanged.changed()
                    || input_move.from() != event_before(&unchanged, unchanged.changed())
                    || input_move.to() != after_bit(unchanged.edge())
            }));
        }
    }

    #[test]
    fn malformed_events_and_moves_are_rejected() {
        let wrong_pin = Event::new(
            EventId::try_new(0).unwrap(),
            Cell::Inv1,
            Pin::B,
            Edge::Rise,
            vec![(Pin::A, Bit::Low)],
            None,
        )
        .unwrap();
        assert!(expected_output(&wrong_pin, false).is_err());

        let missing_input = Event::new(
            EventId::try_new(0).unwrap(),
            Cell::Nand2_1,
            Pin::A,
            Edge::Rise,
            vec![(Pin::A, Bit::Low)],
            None,
        )
        .unwrap();
        assert!(prepare(&missing_input, SETTLE_S).is_err());

        let extra_input = Event::new(
            EventId::try_new(0).unwrap(),
            Cell::Inv1,
            Pin::A,
            Edge::Rise,
            vec![(Pin::A, Bit::Low), (Pin::B, Bit::Low)],
            None,
        )
        .unwrap();
        assert!(expected_output(&extra_input, false).is_err());

        let incompatible_q = Event::new(
            EventId::try_new(0).unwrap(),
            Cell::Inv1,
            Pin::A,
            Edge::Rise,
            vec![(Pin::A, Bit::Low)],
            Some(Bit::Low),
        )
        .unwrap();
        assert!(expected_output(&incompatible_q, false).is_err());

        assert!(InputMove::new(Pin::A, f64::NAN, Bit::Low, Bit::High).is_err());
        assert!(InputMove::new(Pin::A, 0.0, Bit::Low, Bit::High).is_err());
        assert!(InputMove::new(Pin::A, SETTLE_S, Bit::Low, Bit::Low).is_err());
        let event_id = EventId::try_new(0).unwrap();
        assert!(CaseId::try_new(event_id, CaseKind::Calibration, 29, 0).is_err());
        assert!(CaseId::try_new(event_id, CaseKind::Calibration, 0, 29).is_err());
        assert!(CaseId::try_new(event_id, CaseKind::HeldOut, 2, 0).is_err());
    }

    #[test]
    fn midpoint_rejects_overflow_and_floating_point_collapse() {
        assert!(midpoint(f64::MAX * 0.75, f64::MAX, "slew").is_err());
        assert!(midpoint(1.0, 1.0 + f64::EPSILON / 2.0, "load").is_err());
    }

    fn event_before(event: &super::super::types::Event, pin: Pin) -> Bit {
        event
            .before()
            .iter()
            .find_map(|(candidate, bit)| (*candidate == pin).then_some(*bit))
            .unwrap()
    }

    fn state_value(state: &[(Pin, Bit); 3], pin: Pin) -> Bit {
        state
            .iter()
            .find_map(|(candidate, bit)| (*candidate == pin).then_some(*bit))
            .unwrap()
    }

    fn set_state(state: &mut [(Pin, Bit); 3], pin: Pin, bit: Bit) {
        let slot = state
            .iter_mut()
            .find(|(candidate, _)| *candidate == pin)
            .unwrap();
        slot.1 = bit;
    }

    fn assert_prepared_inputs(
        moves: &[InputMove],
        event: &super::super::types::Event,
        after: bool,
    ) {
        let mut state = [
            (Pin::Clk, Bit::Low),
            (Pin::D, Bit::Low),
            (Pin::De, Bit::Low),
        ];
        for input_move in moves {
            assert_eq!(state_value(&state, input_move.pin()), input_move.from());
            set_state(&mut state, input_move.pin(), input_move.to());
        }
        let expected = event
            .before()
            .iter()
            .map(|(pin, bit)| {
                (
                    *pin,
                    if after && *pin == event.changed() {
                        after_bit(event.edge())
                    } else {
                        *bit
                    },
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(state.as_slice(), expected.as_slice());
    }

    fn assert_storage_control_state(
        moves: &[InputMove],
        event: &super::super::types::Event,
        after: bool,
        expected_q: Bit,
    ) {
        let mut state = [
            (Pin::Clk, Bit::Low),
            (Pin::D, Bit::Low),
            (Pin::De, Bit::Low),
        ];
        let mut q = invert_bit(expected_q);
        let mut rising_edges = 0;
        for input_move in moves {
            assert_eq!(state_value(&state, input_move.pin()), input_move.from());
            if input_move.pin() == Pin::Clk
                && input_move.from() == Bit::Low
                && input_move.to() == Bit::High
            {
                rising_edges += 1;
                if state_value(&state, Pin::De) == Bit::High {
                    q = state_value(&state, Pin::D);
                }
            }
            set_state(&mut state, input_move.pin(), input_move.to());
        }
        assert_eq!(rising_edges, 1);
        assert_eq!(q, expected_q);
        let expected_inputs = event
            .before()
            .iter()
            .map(|(pin, bit)| {
                (
                    *pin,
                    if after && *pin == event.changed() {
                        after_bit(event.edge())
                    } else {
                        *bit
                    },
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(state.as_slice(), expected_inputs.as_slice());
    }

    fn invert_bit(bit: Bit) -> Bit {
        match bit {
            Bit::Low => Bit::High,
            Bit::High => Bit::Low,
        }
    }
}
