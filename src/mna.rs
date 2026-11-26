use crate::faer_parallelism::with_faer_parallelism;
use crate::netlist::{Element, Netlist};
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::solvers::Lu;
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Par};

#[derive(Debug)]
pub enum MnaError {
    Singular(String),
    Build(String),
    ZeroResistance(String),
    InvalidConfig(String),
    InvalidCapacitance(String),
    NonFiniteEquation(String),
    InvalidNodeId(String),
    Allocation(String),
}

impl std::fmt::Display for MnaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MnaError::Singular(m) => write!(f, "matrix is singular: {m}"),
            MnaError::Build(m) => write!(f, "could not build matrix: {m}"),
            MnaError::ZeroResistance(n) => write!(
                f, "resistor {n} must be positive (spec section 1); zero or negative resistance is not a physical element"
            ),
            MnaError::InvalidConfig(message) => {
                write!(f, "invalid transient configuration: {message}")
            }
            MnaError::InvalidCapacitance(name) => {
                write!(f, "capacitor {name} must be finite, nonnegative, and grounded")
            }
            MnaError::NonFiniteEquation(context) => {
                write!(f, "non-finite equation data: {context}")
            }
            MnaError::InvalidNodeId(context) => write!(f, "invalid node ID: {context}"),
            MnaError::Allocation(context) => {
                write!(f, "could not reserve transient trace samples: {context}")
            }
        }
    }
}
impl std::error::Error for MnaError {}

pub(crate) type SparseLu = Lu<usize, f64>;
pub(crate) type StaticStamp = (Vec<Triplet<usize, usize, f64>>, Vec<f64>);

#[derive(Debug, Clone, Copy)]
pub(crate) struct MnaLayout {
    pub(crate) node_count: usize,
    pub(crate) node_unknowns: usize,
    pub(crate) dimension: usize,
}

pub(crate) fn layout(net: &Netlist) -> MnaLayout {
    let node_count = net.node_count();
    let node_unknowns = node_count.saturating_sub(1);
    let voltage_sources = net
        .elements
        .iter()
        .filter(|element| matches!(element, Element::VoltageSource { .. }))
        .count();
    MnaLayout {
        node_count,
        node_unknowns,
        dimension: node_unknowns + voltage_sources,
    }
}

pub(crate) fn node_row(node: usize) -> usize {
    debug_assert_ne!(node, 0);
    node - 1
}

pub(crate) fn validate_node_ids(net: &Netlist) -> Result<(), MnaError> {
    let node_count = net.node_count();

    for element in &net.elements {
        match element {
            Element::Resistor { name, a, b, .. } | Element::Capacitor { name, a, b, .. } => {
                validate_node_id(name, "a", *a, node_count)?;
                validate_node_id(name, "b", *b, node_count)?;
            }
            Element::CurrentSource { name, pos, neg, .. }
            | Element::PwlCurrentSource { name, pos, neg, .. }
            | Element::VoltageSource { name, pos, neg, .. } => {
                validate_node_id(name, "pos", *pos, node_count)?;
                validate_node_id(name, "neg", *neg, node_count)?;
            }
        }
    }

    Ok(())
}

fn validate_node_id(
    name: &str,
    terminal: &str,
    node: usize,
    node_count: usize,
) -> Result<(), MnaError> {
    if node >= node_count {
        return Err(MnaError::InvalidNodeId(format!(
            "element {name} terminal {terminal} references node {node}, but netlist has {node_count} nodes"
        )));
    }
    Ok(())
}

pub(crate) fn validate_rhs(rhs: &[f64], context: &str) -> Result<(), MnaError> {
    if let Some((row, value)) = rhs
        .iter()
        .copied()
        .enumerate()
        .find(|(_, value)| !value.is_finite())
    {
        return Err(MnaError::NonFiniteEquation(format!(
            "{context}: RHS row {row} is non-finite ({value})"
        )));
    }
    Ok(())
}

pub(crate) fn stamp_static(net: &Netlist, layout: MnaLayout) -> Result<StaticStamp, MnaError> {
    validate_node_ids(net)?;
    let mut triplets = Vec::new();
    let mut rhs = vec![0.0; layout.dimension];
    let mut voltage_source_index = 0usize;

    for element in &net.elements {
        match element {
            Element::Resistor { name, a, b, ohms } => {
                if !ohms.is_finite() || *ohms <= 0.0 {
                    return Err(MnaError::ZeroResistance(name.clone()));
                }
                let conductance = 1.0 / ohms;
                if !conductance.is_finite() {
                    return Err(MnaError::NonFiniteEquation(format!(
                        "resistor {name} produces non-finite conductance"
                    )));
                }
                if *a != 0 {
                    triplets.push(Triplet::new(node_row(*a), node_row(*a), conductance));
                }
                if *b != 0 {
                    triplets.push(Triplet::new(node_row(*b), node_row(*b), conductance));
                }
                if *a != 0 && *b != 0 {
                    triplets.push(Triplet::new(node_row(*a), node_row(*b), -conductance));
                    triplets.push(Triplet::new(node_row(*b), node_row(*a), -conductance));
                }
            }
            Element::VoltageSource {
                name,
                pos,
                neg,
                volts,
            } => {
                if !volts.is_finite() {
                    return Err(MnaError::NonFiniteEquation(format!(
                        "voltage source {name} has a non-finite voltage"
                    )));
                }
                let branch = layout.node_unknowns + voltage_source_index;
                voltage_source_index += 1;
                if *pos != 0 {
                    triplets.push(Triplet::new(node_row(*pos), branch, 1.0));
                    triplets.push(Triplet::new(branch, node_row(*pos), 1.0));
                }
                if *neg != 0 {
                    triplets.push(Triplet::new(node_row(*neg), branch, -1.0));
                    triplets.push(Triplet::new(branch, node_row(*neg), -1.0));
                }
                rhs[branch] = *volts;
            }
            Element::Capacitor { .. }
            | Element::CurrentSource { .. }
            | Element::PwlCurrentSource { .. } => {}
        }
    }

    validate_rhs(&rhs, "static stamp")?;
    Ok((triplets, rhs))
}

/// Source currents at one instant, as used by the DC solve: PULSE and PWL
/// sources both contribute their value at `time_seconds`.
pub(crate) fn stamp_current_rhs(
    net: &Netlist,
    time_seconds: f64,
    layout: MnaLayout,
    rhs: &mut [f64],
) -> Result<(), MnaError> {
    debug_assert_eq!(rhs.len(), layout.dimension);
    for element in &net.elements {
        match element {
            Element::CurrentSource {
                name,
                pos,
                neg,
                pulse,
            } => add_source_current(name, *pos, *neg, pulse.at(time_seconds), rhs)?,
            Element::PwlCurrentSource {
                name,
                pos,
                neg,
                waveform,
            } => add_source_current(name, *pos, *neg, waveform.at(time_seconds), rhs)?,
            _ => {}
        }
    }
    Ok(())
}

/// Source currents for the backward-Euler step from `start_seconds` to
/// `end_seconds`. PULSE sources keep their end-of-step sample, exactly as
/// before PWL support existed. PWL sources use their exact mean current over
/// the step, so each step removes the waveform's charge exactly even when the
/// waveform changes faster than one step.
pub(crate) fn stamp_step_current_rhs(
    net: &Netlist,
    start_seconds: f64,
    end_seconds: f64,
    layout: MnaLayout,
    rhs: &mut [f64],
) -> Result<(), MnaError> {
    debug_assert_eq!(rhs.len(), layout.dimension);
    for element in &net.elements {
        match element {
            Element::CurrentSource {
                name,
                pos,
                neg,
                pulse,
            } => add_source_current(name, *pos, *neg, pulse.at(end_seconds), rhs)?,
            Element::PwlCurrentSource {
                name,
                pos,
                neg,
                waveform,
            } => add_source_current(
                name,
                *pos,
                *neg,
                waveform.mean(start_seconds, end_seconds),
                rhs,
            )?,
            _ => {}
        }
    }
    Ok(())
}

fn add_source_current(
    name: &str,
    pos: usize,
    neg: usize,
    current: f64,
    rhs: &mut [f64],
) -> Result<(), MnaError> {
    if !current.is_finite() {
        return Err(MnaError::NonFiniteEquation(format!(
            "current source {name} sampled a non-finite current"
        )));
    }
    if pos != 0 {
        let row = node_row(pos);
        rhs[row] -= current;
        if !rhs[row].is_finite() {
            return Err(MnaError::NonFiniteEquation(format!(
                "current source {name} makes RHS row {row} non-finite"
            )));
        }
    }
    if neg != 0 {
        let row = node_row(neg);
        rhs[row] += current;
        if !rhs[row].is_finite() {
            return Err(MnaError::NonFiniteEquation(format!(
                "current source {name} makes RHS row {row} non-finite"
            )));
        }
    }
    Ok(())
}

pub(crate) fn factor(
    layout: MnaLayout,
    triplets: &[Triplet<usize, usize, f64>],
) -> Result<Option<SparseLu>, MnaError> {
    if layout.dimension == 0 {
        return Ok(None);
    }
    let matrix = SparseColMat::<usize, f64>::try_new_from_triplets(
        layout.dimension,
        layout.dimension,
        triplets,
    )
    .map_err(|error| MnaError::Build(format!("{error:?}")))?;
    with_faer_parallelism(Par::Seq, || matrix.sp_lu())
        .map(Some)
        .map_err(|error| MnaError::Singular(format!("{error:?}")))
}

pub(crate) fn solve_factored(
    layout: MnaLayout,
    factor: Option<&SparseLu>,
    rhs: &[f64],
) -> Result<Vec<f64>, MnaError> {
    if layout.dimension == 0 {
        return Ok(vec![0.0; layout.node_count]);
    }
    let dense_rhs = Mat::from_fn(layout.dimension, 1, |row, _| rhs[row]);
    let solution = with_faer_parallelism(Par::Seq, || {
        factor
            .expect("non-empty MNA system must have a factorization")
            .solve(&dense_rhs)
    });

    for row in 0..layout.dimension {
        let value = solution[(row, 0)];
        if !value.is_finite() {
            if row < layout.node_unknowns {
                let node = row + 1;
                return Err(MnaError::Singular(format!(
                    "numerically singular (node {node} came out non-finite)"
                )));
            }
            return Err(MnaError::NonFiniteEquation(format!(
                "solution unknown {row} is non-finite ({value})"
            )));
        }
    }

    let mut voltages = vec![0.0; layout.node_count];
    for node in 1..layout.node_count {
        voltages[node] = solution[(node_row(node), 0)];
    }
    Ok(voltages)
}

/// Solve the DC operating point with every current source evaluated at `t`.
///
/// Capacitors are open circuits at DC and contribute nothing. Unknowns are the
/// non-ground node voltages followed by one branch current per voltage source.
pub fn solve_dc_at(net: &Netlist, time_seconds: f64) -> Result<Vec<f64>, MnaError> {
    let layout = layout(net);
    let (triplets, mut rhs) = stamp_static(net, layout)?;
    stamp_current_rhs(net, time_seconds, layout, &mut rhs)?;
    let factor = factor(layout, &triplets)?;
    solve_factored(layout, factor.as_ref(), &rhs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlist::Pulse;
    use crate::parse::parse;

    #[test]
    fn resistive_divider_splits_the_supply() {
        // 1.8 V across two equal resistors: the midpoint sits at 0.9 V.
        let net = parse("V1 vdd 0 DC 1.8\nR1 vdd mid 1.0\nR2 mid 0 1.0\n").unwrap();
        let v = solve_dc_at(&net, 0.0).unwrap();
        let mid = net.node_id("mid").unwrap();
        assert!((v[mid] - 0.9).abs() < 1e-12, "got {}", v[mid]);
    }

    #[test]
    fn current_source_drops_voltage_across_the_series_resistance() {
        // 0.1 A drawn through 0.5 ohm is a 50 mV drop: 1.8 - 0.05 = 1.75 V.
        let net = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\n\
                         I1 n1 0 PULSE(0 0.1 0 1p 1p 1n 2n)\n",
        )
        .unwrap();
        let v = solve_dc_at(&net, 500e-12).unwrap(); // on the plateau
        let n1 = net.node_id("n1").unwrap();
        assert!((v[n1] - 1.75).abs() < 1e-12, "got {}", v[n1]);
    }

    #[test]
    fn capacitors_are_open_circuits_at_dc() {
        // Adding a capacitor must not change the DC answer at all.
        let base = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\n\
                          I1 n1 0 PULSE(0 0.1 0 1p 1p 1n 2n)\n",
        )
        .unwrap();
        let with_c = parse(
            "V1 vdd 0 DC 1.8\nR1 vdd n1 0.5\nC1 n1 0 500p\n\
                            I1 n1 0 PULSE(0 0.1 0 1p 1p 1n 2n)\n",
        )
        .unwrap();
        let a = solve_dc_at(&base, 500e-12).unwrap();
        let b = solve_dc_at(&with_c, 500e-12).unwrap();
        let n1a = base.node_id("n1").unwrap();
        let n1b = with_c.node_id("n1").unwrap();
        assert!((a[n1a] - b[n1b]).abs() < 1e-15);
    }

    #[test]
    fn ground_is_exactly_zero() {
        let net = parse("V1 vdd 0 DC 1.8\nR1 vdd 0 1.0\n").unwrap();
        assert_eq!(solve_dc_at(&net, 0.0).unwrap()[0], 0.0);
    }

    #[test]
    fn dc_fixture_a_is_unchanged_at_zero_and_peak() {
        let net = parse(&std::fs::read_to_string("fixtures/a_single_node.cir").unwrap()).unwrap();
        let n1 = net.node_id("n1").unwrap();

        assert!((solve_dc_at(&net, 0.0).unwrap()[n1] - 1.8).abs() < 1e-12);
        assert!((solve_dc_at(&net, 400e-12).unwrap()[n1] - 1.75).abs() < 1e-12);
    }

    #[test]
    fn solves_frozen_fixture_a_at_its_plateau() {
        let src = std::fs::read_to_string("fixtures/a_single_node.cir").unwrap();
        let net = parse(&src).unwrap();
        let v = solve_dc_at(&net, 400e-12).unwrap(); // plateau: 300ps..600ps
        let n1 = net.node_id("n1").unwrap();
        assert!((v[n1] - 1.75).abs() < 1e-12, "got {}", v[n1]);
    }

    #[test]
    fn negative_resistance_is_rejected() {
        // A negative resistor is not a physical element. Left unchecked it
        // still produces a *finite* number out of the linear solve -- a
        // confident, meaningless answer, which is exactly what the spec
        // (section 1: resistors are "constant, positive") forbids.
        let net = parse("V1 vdd 0 DC 1.8\nR1 vdd 0 -1.0\n").unwrap();
        match solve_dc_at(&net, 0.0) {
            Err(MnaError::ZeroResistance(_)) => {}
            other => panic!("expected MnaError::ZeroResistance for negative ohms, got {other:?}"),
        }
    }

    #[test]
    fn non_finite_resistance_is_rejected() {
        let net = Netlist {
            node_names: vec!["0".into(), "vdd".into()],
            elements: vec![
                Element::VoltageSource {
                    name: "V1".into(),
                    pos: 1,
                    neg: 0,
                    volts: 1.8,
                },
                Element::Resistor {
                    name: "R1".into(),
                    a: 1,
                    b: 0,
                    ohms: f64::NAN,
                },
            ],
        };
        assert!(matches!(
            solve_dc_at(&net, 0.0),
            Err(MnaError::ZeroResistance(_))
        ));
    }

    #[test]
    fn non_finite_current_sample_is_rejected() {
        let net = Netlist {
            node_names: vec!["0".into(), "n1".into()],
            elements: vec![
                Element::VoltageSource {
                    name: "V1".into(),
                    pos: 1,
                    neg: 0,
                    volts: 1.0,
                },
                Element::CurrentSource {
                    name: "Ibad".into(),
                    pos: 1,
                    neg: 0,
                    pulse: Pulse {
                        i_initial: f64::NAN,
                        i_peak: f64::NAN,
                        delay: 0.0,
                        rise: 1e-12,
                        fall: 1e-12,
                        width: 1e-12,
                        period: 10e-12,
                    },
                },
            ],
        };

        let error =
            solve_dc_at(&net, 0.0).expect_err("a non-finite sampled current must be rejected");
        assert!(error.to_string().contains("non-finite equation data"));
        assert!(error.to_string().contains("Ibad"));
    }

    #[test]
    fn non_finite_voltage_source_branch_unknown_is_rejected() {
        let net = parse("V1 n1 0 1\n").unwrap();
        let layout = layout(&net);
        let (triplets, mut rhs) = stamp_static(&net, layout).unwrap();
        rhs[node_row(1)] = f64::INFINITY;
        let factor = factor(layout, &triplets).unwrap();

        let error = solve_factored(layout, factor.as_ref(), &rhs)
            .expect_err("a non-finite voltage-source branch current must be rejected");
        assert!(error.to_string().contains("non-finite equation data"));
        assert!(error.to_string().contains("unknown"));
    }

    #[test]
    fn floating_island_through_capacitors_is_reported_as_singular() {
        // p-q is only reachable via Rc, and both p and q connect to ground only
        // through capacitors, which are open circuits at DC. Once the caps are
        // opened, {p, q} floats: the matrix is numerically singular even though
        // every row still has structural (symbolic) nonzeros.
        let net =
            parse("V1 vdd 0 DC 1.8\nR1 vdd 0 1.0\nRc p q 1.0\nCp p 0 1p\nCq q 0 1p\n").unwrap();
        match solve_dc_at(&net, 0.0) {
            Err(MnaError::Singular(_)) => {}
            other => panic!("expected MnaError::Singular, got {other:?}"),
        }
    }
}
