use crate::faer_parallelism::with_faer_parallelism as with_shared_faer_parallelism;
use crate::openroad_spice::{StaticNodeId, StaticPdn, GROUND_NODE};
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::solvers::{Llt, Lu, SymbolicLlt, SymbolicLu};
use faer::sparse::{SparseColMat, Triplet};
use faer::{Mat, Par, Side};
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::time::Instant;

#[cfg(test)]
use std::cell::Cell;

const RESIDUAL_SAFETY_FACTOR: f64 = 64.0;
const MINIMUM_SCALE_AMPS: f64 = 1e-30;
const MAX_REMAINING_ERROR_VOLTS: f64 = 1e-6;

#[cfg(test)]
thread_local! {
    static BINDING_FACTORIZATION_CALLS: Cell<usize> = const { Cell::new(0) };
}

/// The two binding faer factorizations evaluated for fixture C.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReducedFactorization {
    Lu,
    Cholesky,
}

/// Backend names accepted by the benchmark-only reuse preflight.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReducedDcBenchmarkMethod {
    FaerCholesky,
    FaerLu,
}

/// Auditable proof that a benchmark candidate reused one symbolic analysis.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReducedDcReusePreflight {
    pub canonical_sparsity_fingerprint: String,
    pub symbolic_builds: usize,
    pub numeric_factorizations: usize,
    pub symbolic_reuse: bool,
}

/// The full-node solution and numerical evidence for a reduced static solve.
#[derive(Debug, Clone, PartialEq)]
pub struct ReducedDcResult {
    pub voltages: Vec<f64>,
    pub unknowns: usize,
    pub matrix_nonzeros: usize,
    pub max_abs_residual: f64,
    pub componentwise_backward_error: f64,
    pub max_abs_error_estimate: f64,
    pub assemble_seconds: f64,
    pub factor_seconds: f64,
    pub solve_seconds: f64,
}

/// Fresh numerical evidence and derived limits for a reconstructed result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ReducedDcNumericalValidation {
    pub max_abs_residual: f64,
    pub componentwise_backward_error: f64,
    pub max_abs_error_estimate: f64,
    pub componentwise_limit: f64,
    pub absolute_residual_limit: f64,
    pub remaining_error_limit_volts: f64,
}

/// Numerical facts emitted by the monitored binding benchmark child and
/// rechecked by the parent without performing another factorization.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReducedDcMonitoredDiagnostics {
    pub max_matrix_row_width: usize,
    pub max_abs_residual: f64,
    pub componentwise_backward_error: f64,
    pub max_abs_error_estimate: f64,
    pub source_current_amps: f64,
    pub current_balance_amps: f64,
    pub source_power_watts: f64,
    pub signed_sink_power_watts: f64,
    pub resistor_loss_watts: f64,
    pub power_balance_watts: f64,
}

#[cfg(test)]
pub(crate) fn reset_binding_factorization_call_count_for_test() {
    BINDING_FACTORIZATION_CALLS.with(|calls| calls.set(0));
}

#[cfg(test)]
pub(crate) fn binding_factorization_call_count_for_test() -> usize {
    BINDING_FACTORIZATION_CALLS.with(|calls| calls.get())
}

#[cfg(test)]
fn record_binding_factorization_call_for_test() {
    BINDING_FACTORIZATION_CALLS.with(|calls| calls.set(calls.get().saturating_add(1)));
}

/// Errors that reject an untrustworthy reduced static solve.
#[derive(Debug, Clone, PartialEq)]
pub enum ReducedDcError {
    MissingNode { node: StaticNodeId, context: String },
    InvalidInput(String),
    DisconnectedUnknown { node: StaticNodeId },
    MatrixBuild(String),
    Factorization(String),
    NonFiniteSolution { node: StaticNodeId, value: f64 },
    NumericalInvariant(String),
    InvalidThreadCount(usize),
    Parallelism(String),
}

impl fmt::Display for ReducedDcError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingNode { node, context } => {
                write!(formatter, "missing node {node} while {context}")
            }
            Self::InvalidInput(message) => write!(formatter, "invalid reduced DC input: {message}"),
            Self::DisconnectedUnknown { node } => write!(
                formatter,
                "unknown node {node} has no resistor path to a fixed-voltage node"
            ),
            Self::MatrixBuild(message) => {
                write!(formatter, "could not build reduced matrix: {message}")
            }
            Self::Factorization(message) => {
                write!(formatter, "reduced factorization failed: {message}")
            }
            Self::NonFiniteSolution { node, value } => {
                write!(
                    formatter,
                    "reduced solution at node {node} is non-finite ({value})"
                )
            }
            Self::NumericalInvariant(message) => {
                write!(formatter, "reduced numerical invariant failed: {message}")
            }
            Self::InvalidThreadCount(threads) => {
                write!(
                    formatter,
                    "reduced solve thread count must be positive, got {threads}"
                )
            }
            Self::Parallelism(message) => {
                write!(formatter, "could not set faer parallelism: {message}")
            }
        }
    }
}

impl std::error::Error for ReducedDcError {}

/// Extra measurements used only by the separate benchmark binary and harness.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub struct ReducedDcTelemetry {
    pub symbolic_seconds: f64,
    pub numeric_factor_seconds: f64,
    pub max_row_nonzeros: usize,
    pub componentwise_limit: f64,
    pub absolute_residual_limit: f64,
    pub remaining_error_limit_volts: f64,
    pub symbolic_builds: usize,
    pub numeric_factor_builds: usize,
    pub solve_calls: usize,
    pub source_current_amps: f64,
    pub load_current_amps: f64,
    pub absolute_load_current_amps: f64,
    pub current_balance_amps: f64,
    pub source_power_watts: f64,
    pub signed_sink_power_watts: f64,
    pub resistor_loss_watts: f64,
    pub power_balance_watts: f64,
}

/// Binding result paired with benchmark-only detail.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
pub struct ReducedDcBenchmarkResult {
    pub result: ReducedDcResult,
    pub telemetry: ReducedDcTelemetry,
}

#[derive(Debug, Clone, PartialEq)]
struct MatrixEntry {
    row: usize,
    column: usize,
    value: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct CanonicalMatrix {
    dimension: usize,
    entries: Vec<MatrixEntry>,
    row_widths: Vec<usize>,
}

impl CanonicalMatrix {
    fn from_accumulator(
        dimension: usize,
        entries: BTreeMap<(usize, usize), f64>,
    ) -> Result<Self, ReducedDcError> {
        let mut canonical_entries = Vec::with_capacity(entries.len());
        let mut row_widths = vec![0usize; dimension];

        for ((row, column), value) in entries {
            if row >= dimension || column >= dimension {
                return Err(ReducedDcError::MatrixBuild(format!(
                    "entry ({row}, {column}) lies outside {dimension} by {dimension} system"
                )));
            }
            if !value.is_finite() {
                return Err(ReducedDcError::MatrixBuild(format!(
                    "entry ({row}, {column}) is non-finite ({value})"
                )));
            }
            if value != 0.0 {
                canonical_entries.push(MatrixEntry { row, column, value });
                row_widths[row] = row_widths[row].checked_add(1).ok_or_else(|| {
                    ReducedDcError::MatrixBuild("matrix row width overflowed".to_owned())
                })?;
            }
        }

        Ok(Self {
            dimension,
            entries: canonical_entries,
            row_widths,
        })
    }

    #[cfg(test)]
    fn value(&self, row: usize, column: usize) -> f64 {
        self.entries
            .iter()
            .find(|entry| entry.row == row && entry.column == column)
            .map_or(0.0, |entry| entry.value)
    }

    #[cfg(test)]
    fn pattern(&self) -> Vec<(usize, usize)> {
        self.entries
            .iter()
            .map(|entry| (entry.row, entry.column))
            .collect()
    }

    fn max_row_nonzeros(&self) -> usize {
        self.row_widths.iter().copied().max().unwrap_or(0)
    }

    fn to_faer(&self) -> Result<SparseColMat<usize, f64>, ReducedDcError> {
        let triplets: Vec<_> = self
            .entries
            .iter()
            .map(|entry| Triplet::new(entry.row, entry.column, entry.value))
            .collect();
        SparseColMat::<usize, f64>::try_new_from_triplets(self.dimension, self.dimension, &triplets)
            .map_err(|error| ReducedDcError::MatrixBuild(format!("{error:?}")))
    }

    fn multiply(&self, vector: &[f64]) -> Result<Vec<f64>, ReducedDcError> {
        if vector.len() != self.dimension {
            return Err(ReducedDcError::InvalidInput(format!(
                "matrix-vector product needs {} entries, got {}",
                self.dimension,
                vector.len()
            )));
        }
        let mut output = vec![0.0; self.dimension];
        for entry in &self.entries {
            let value = entry.value * vector[entry.column];
            if !value.is_finite() {
                return Err(ReducedDcError::NumericalInvariant(format!(
                    "matrix-vector product entry ({}, {}) is non-finite",
                    entry.row, entry.column
                )));
            }
            output[entry.row] += value;
            if !output[entry.row].is_finite() {
                return Err(ReducedDcError::NumericalInvariant(format!(
                    "matrix-vector product row {} is non-finite",
                    entry.row
                )));
            }
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct AssemblyDiagnostics {
    load_current_amps: f64,
    absolute_load_current_amps: f64,
}

#[derive(Debug, Clone)]
struct ReducedSystem {
    unknown_node_ids: Vec<StaticNodeId>,
    unknown_index_by_node: Vec<Option<usize>>,
    fixed_voltages: BTreeMap<StaticNodeId, f64>,
    matrix: CanonicalMatrix,
    rhs: Vec<f64>,
    diagnostics: AssemblyDiagnostics,
}

impl ReducedSystem {
    fn assemble(pdn: &StaticPdn) -> Result<Self, ReducedDcError> {
        if pdn.node_names.first().map(String::as_str) != Some("0") {
            return Err(ReducedDcError::InvalidInput(
                "node zero must be the ground node named `0`".to_owned(),
            ));
        }
        let node_count = pdn.node_names.len();
        let mut fixed_voltages: BTreeMap<StaticNodeId, f64> = BTreeMap::new();
        fixed_voltages.insert(GROUND_NODE, 0.0);

        for source in &pdn.fixed_voltages {
            validate_node(
                node_count,
                source.node,
                &format!("reading source {}", source.name),
            )?;
            if !source.volts.is_finite() {
                return Err(ReducedDcError::InvalidInput(format!(
                    "fixed source {} has non-finite voltage {}",
                    source.name, source.volts
                )));
            }
            match fixed_voltages.get(&source.node).copied() {
                Some(existing) if existing.to_bits() != source.volts.to_bits() => {
                    return Err(ReducedDcError::InvalidInput(format!(
                        "fixed node {} has conflicting voltages {existing} and {}",
                        source.node, source.volts
                    )));
                }
                Some(_) => {}
                None => {
                    fixed_voltages.insert(source.node, source.volts);
                }
            }
        }

        let unknown_node_ids: Vec<_> = (0..node_count)
            .filter(|node| !fixed_voltages.contains_key(node))
            .collect();
        let mut unknown_index_by_node = vec![None; node_count];
        for (index, node) in unknown_node_ids.iter().copied().enumerate() {
            unknown_index_by_node[node] = Some(index);
        }

        let adjacency = resistor_adjacency(pdn, node_count)?;
        ensure_unknowns_reach_fixed(&unknown_node_ids, &fixed_voltages, &adjacency)?;

        let mut accumulator = BTreeMap::new();
        let mut rhs = vec![0.0; unknown_node_ids.len()];
        for resistor in &pdn.resistors {
            validate_resistor(
                resistor.name.as_str(),
                resistor.a,
                resistor.b,
                resistor.ohms,
                resistor.conductance_siemens,
                node_count,
            )?;
            if resistor.a == resistor.b {
                continue;
            }
            let a_unknown = unknown_index_by_node[resistor.a];
            let b_unknown = unknown_index_by_node[resistor.b];
            match (a_unknown, b_unknown) {
                (Some(a), Some(b)) => {
                    add_matrix_entry(&mut accumulator, a, a, resistor.conductance_siemens)?;
                    add_matrix_entry(&mut accumulator, b, b, resistor.conductance_siemens)?;
                    add_matrix_entry(&mut accumulator, a, b, -resistor.conductance_siemens)?;
                    add_matrix_entry(&mut accumulator, b, a, -resistor.conductance_siemens)?;
                }
                (Some(unknown), None) => {
                    let fixed = fixed_voltages.get(&resistor.b).copied().ok_or_else(|| {
                        ReducedDcError::MissingNode {
                            node: resistor.b,
                            context: format!("stamping resistor {}", resistor.name),
                        }
                    })?;
                    add_matrix_entry(
                        &mut accumulator,
                        unknown,
                        unknown,
                        resistor.conductance_siemens,
                    )?;
                    add_rhs(&mut rhs, unknown, resistor.conductance_siemens * fixed)?;
                }
                (None, Some(unknown)) => {
                    let fixed = fixed_voltages.get(&resistor.a).copied().ok_or_else(|| {
                        ReducedDcError::MissingNode {
                            node: resistor.a,
                            context: format!("stamping resistor {}", resistor.name),
                        }
                    })?;
                    add_matrix_entry(
                        &mut accumulator,
                        unknown,
                        unknown,
                        resistor.conductance_siemens,
                    )?;
                    add_rhs(&mut rhs, unknown, resistor.conductance_siemens * fixed)?;
                }
                (None, None) => {}
            }
        }

        let mut diagnostics = AssemblyDiagnostics::default();
        for sink in &pdn.sinks {
            validate_node(
                node_count,
                sink.node,
                &format!("reading sink {}", sink.name),
            )?;
            if !sink.current_amps.is_finite() {
                return Err(ReducedDcError::InvalidInput(format!(
                    "sink {} has non-finite current {}",
                    sink.name, sink.current_amps
                )));
            }
            diagnostics.load_current_amps += sink.current_amps;
            diagnostics.absolute_load_current_amps += sink.current_amps.abs();
            if !diagnostics.load_current_amps.is_finite()
                || !diagnostics.absolute_load_current_amps.is_finite()
            {
                return Err(ReducedDcError::InvalidInput(
                    "sink-current diagnostics are non-finite".to_owned(),
                ));
            }
            if let Some(unknown) = unknown_index_by_node[sink.node] {
                add_rhs(&mut rhs, unknown, -sink.current_amps)?;
            }
        }

        let matrix = CanonicalMatrix::from_accumulator(unknown_node_ids.len(), accumulator)?;
        ensure_finite_vector(&rhs, "reduced right-hand side")?;

        Ok(Self {
            unknown_node_ids,
            unknown_index_by_node,
            fixed_voltages,
            matrix,
            rhs,
            diagnostics,
        })
    }

    fn restore_voltages(
        &self,
        node_count: usize,
        unknown_solution: &[f64],
    ) -> Result<Vec<f64>, ReducedDcError> {
        if unknown_solution.len() != self.unknown_node_ids.len() {
            return Err(ReducedDcError::InvalidInput(format!(
                "expected {} unknown voltages, got {}",
                self.unknown_node_ids.len(),
                unknown_solution.len()
            )));
        }
        ensure_finite_vector(unknown_solution, "reduced solution")?;
        let mut voltages = vec![0.0; node_count];
        for (node, voltage) in &self.fixed_voltages {
            voltages[*node] = *voltage;
        }
        for (node, unknown) in self.unknown_index_by_node.iter().enumerate() {
            if let Some(index) = unknown {
                voltages[node] = unknown_solution[*index];
            }
        }
        for (node, voltage) in voltages.iter().copied().enumerate() {
            if !voltage.is_finite() {
                return Err(ReducedDcError::NonFiniteSolution {
                    node,
                    value: voltage,
                });
            }
        }
        Ok(voltages)
    }

    fn unknown_solution_from_full(
        &self,
        pdn: &StaticPdn,
        voltages: &[f64],
    ) -> Result<Vec<f64>, ReducedDcError> {
        if voltages.len() != pdn.node_names.len() {
            return Err(ReducedDcError::InvalidInput(format!(
                "full voltage vector has {} entries for {} parsed nodes",
                voltages.len(),
                pdn.node_names.len()
            )));
        }
        ensure_finite_vector(voltages, "reconstructed full voltage vector")?;
        for (node, fixed) in &self.fixed_voltages {
            let actual = voltages[*node];
            if actual.to_bits() != fixed.to_bits() {
                return Err(ReducedDcError::NumericalInvariant(format!(
                    "reconstructed fixed node {node} is {actual}, expected {fixed}"
                )));
            }
        }
        Ok(self
            .unknown_node_ids
            .iter()
            .map(|node| voltages[*node])
            .collect())
    }

    fn solved_diagnostics(
        &self,
        pdn: &StaticPdn,
        voltages: &[f64],
        max_abs_residual_amps: f64,
    ) -> Result<SolvedDiagnostics, ReducedDcError> {
        if voltages.len() != pdn.node_names.len() {
            return Err(ReducedDcError::InvalidInput(
                "full voltage vector does not match the parsed node count".to_owned(),
            ));
        }
        ensure_finite_vector(voltages, "solved diagnostic voltages")?;
        if !max_abs_residual_amps.is_finite() || max_abs_residual_amps < 0.0 {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "diagnostic residual bound is invalid ({max_abs_residual_amps})"
            )));
        }
        // Summing every unknown-node KCL residual bounds the source/load
        // mismatch. Multiplying that current envelope by the largest solved
        // node voltage gives the corresponding power envelope.
        let residual_current_allowance = max_abs_residual_amps * self.unknown_node_ids.len() as f64;
        if !residual_current_allowance.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(
                "diagnostic current residual allowance is non-finite".to_owned(),
            ));
        }
        let maximum_abs_voltage = voltages
            .iter()
            .copied()
            .map(f64::abs)
            .fold(0.0_f64, f64::max);
        let residual_power_allowance = residual_current_allowance * maximum_abs_voltage;
        if !residual_power_allowance.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(
                "diagnostic power residual allowance is non-finite".to_owned(),
            ));
        }
        let mut source_currents: BTreeMap<StaticNodeId, DiagnosticAccumulator> = self
            .fixed_voltages
            .keys()
            .copied()
            .map(|node| (node, DiagnosticAccumulator::default()))
            .collect();
        let mut resistor_loss_watts = DiagnosticAccumulator::default();
        for resistor in &pdn.resistors {
            let voltage_delta = voltages[resistor.a] - voltages[resistor.b];
            if !voltage_delta.is_finite() {
                return Err(ReducedDcError::NumericalInvariant(format!(
                    "resistor {} voltage difference is non-finite",
                    resistor.name
                )));
            }
            let conductance = resistor.conductance_siemens;
            let current_from_a = conductance * voltage_delta;
            if !current_from_a.is_finite() {
                return Err(ReducedDcError::NumericalInvariant(format!(
                    "resistor {} fixed-node current is non-finite",
                    resistor.name
                )));
            }
            if let Some(current) = source_currents.get_mut(&resistor.a) {
                current.add("source current", current_from_a)?;
            }
            if let Some(current) = source_currents.get_mut(&resistor.b) {
                current.add("source current", -current_from_a)?;
            }
            resistor_loss_watts
                .add("resistor loss", conductance * voltage_delta * voltage_delta)?;
        }

        let mut signed_load_current_amps = DiagnosticAccumulator::default();
        let mut signed_sink_power_watts = DiagnosticAccumulator::default();
        for sink in &pdn.sinks {
            signed_load_current_amps.add("signed load current", sink.current_amps)?;
            signed_sink_power_watts
                .add("signed sink power", sink.current_amps * voltages[sink.node])?;
            if let Some(current) = source_currents.get_mut(&sink.node) {
                current.add("fixed-node sink current", sink.current_amps)?;
            }
        }

        let mut source_current_amps = DiagnosticAccumulator::default();
        let mut source_power_watts = DiagnosticAccumulator::default();
        let mut source_current_scale_amps = 0.0_f64;
        let mut source_power_scale_watts = 0.0_f64;
        let mut source_current_terms = 0usize;
        for (node, current) in source_currents {
            let rail_voltage =
                *self
                    .fixed_voltages
                    .get(&node)
                    .ok_or_else(|| ReducedDcError::MissingNode {
                        node,
                        context: "reporting fixed-node diagnostics".to_owned(),
                    })?;
            source_current_amps.add("source current", current.sum)?;
            source_power_watts.add("source power", rail_voltage * current.sum)?;
            source_current_scale_amps += current.absolute_sum;
            source_power_scale_watts += rail_voltage.abs() * current.absolute_sum;
            if !source_current_scale_amps.is_finite() || !source_power_scale_watts.is_finite() {
                return Err(ReducedDcError::NumericalInvariant(
                    "source diagnostic scale is non-finite".to_owned(),
                ));
            }
            source_current_terms =
                source_current_terms
                    .checked_add(current.terms)
                    .ok_or_else(|| {
                        ReducedDcError::NumericalInvariant(
                            "source diagnostic term count overflowed".to_owned(),
                        )
                    })?;
        }

        let current_balance_amps = source_current_amps.sum - signed_load_current_amps.sum;
        let power_balance_watts =
            source_power_watts.sum - signed_sink_power_watts.sum - resistor_loss_watts.sum;
        if !current_balance_amps.is_finite() || !power_balance_watts.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(
                "current or power balance diagnostic is non-finite".to_owned(),
            ));
        }
        let current_terms = source_current_terms
            .checked_add(signed_load_current_amps.terms)
            .ok_or_else(|| {
                ReducedDcError::NumericalInvariant(
                    "current-balance diagnostic term count overflowed".to_owned(),
                )
            })?;
        validate_diagnostic_balance(
            "current balance",
            current_balance_amps,
            source_current_scale_amps + signed_load_current_amps.absolute_sum,
            current_terms,
            residual_current_allowance,
            "A",
        )?;
        let power_terms = source_current_terms
            .checked_add(signed_sink_power_watts.terms)
            .and_then(|count| count.checked_add(resistor_loss_watts.terms))
            .ok_or_else(|| {
                ReducedDcError::NumericalInvariant(
                    "power-balance diagnostic term count overflowed".to_owned(),
                )
            })?;
        validate_diagnostic_balance(
            "power balance",
            power_balance_watts,
            source_power_scale_watts
                + signed_sink_power_watts.absolute_sum
                + resistor_loss_watts.absolute_sum,
            power_terms,
            residual_power_allowance,
            "W",
        )?;
        Ok(SolvedDiagnostics {
            source_current_amps: source_current_amps.sum,
            current_balance_amps,
            source_power_watts: source_power_watts.sum,
            signed_sink_power_watts: signed_sink_power_watts.sum,
            resistor_loss_watts: resistor_loss_watts.sum,
            power_balance_watts,
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct SolvedDiagnostics {
    source_current_amps: f64,
    current_balance_amps: f64,
    source_power_watts: f64,
    signed_sink_power_watts: f64,
    resistor_loss_watts: f64,
    power_balance_watts: f64,
}

#[derive(Debug, Default, Clone, Copy)]
struct DiagnosticAccumulator {
    sum: f64,
    correction: f64,
    absolute_sum: f64,
    terms: usize,
}

impl DiagnosticAccumulator {
    fn add(&mut self, label: &str, value: f64) -> Result<(), ReducedDcError> {
        if !value.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{label} term is non-finite ({value})"
            )));
        }
        let corrected = value - self.correction;
        let next = self.sum + corrected;
        if !corrected.is_finite() || !next.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{label} accumulation is non-finite"
            )));
        }
        self.correction = (next - self.sum) - corrected;
        if !self.correction.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{label} compensation is non-finite"
            )));
        }
        self.sum = next;
        self.absolute_sum += value.abs();
        if !self.absolute_sum.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{label} absolute scale is non-finite"
            )));
        }
        self.terms = self.terms.checked_add(1).ok_or_else(|| {
            ReducedDcError::NumericalInvariant(format!("{label} term count overflowed"))
        })?;
        Ok(())
    }
}

fn validate_diagnostic_balance(
    label: &str,
    balance: f64,
    scale: f64,
    terms: usize,
    residual_allowance: f64,
    units: &str,
) -> Result<(), ReducedDcError> {
    if !balance.is_finite()
        || !scale.is_finite()
        || scale < 0.0
        || !residual_allowance.is_finite()
        || residual_allowance < 0.0
    {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{label} has invalid diagnostics (balance {balance}, scale {scale}, residual allowance {residual_allowance})"
        )));
    }
    let operation_count = terms.checked_add(1).ok_or_else(|| {
        ReducedDcError::NumericalInvariant(format!("{label} operation count overflowed"))
    })?;
    let tolerance = RESIDUAL_SAFETY_FACTOR
        * gamma_for_k(operation_count as f64)?
        * scale.max(MINIMUM_SCALE_AMPS)
        + residual_allowance;
    if !tolerance.is_finite() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{label} tolerance is non-finite"
        )));
    }
    if balance.abs() > tolerance {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{label} {balance} {units} exceeds scale-aware tolerance {tolerance} {units}"
        )));
    }
    Ok(())
}

fn validate_node(
    node_count: usize,
    node: StaticNodeId,
    context: &str,
) -> Result<(), ReducedDcError> {
    if node >= node_count {
        return Err(ReducedDcError::MissingNode {
            node,
            context: context.to_owned(),
        });
    }
    Ok(())
}

fn validate_resistor(
    name: &str,
    a: StaticNodeId,
    b: StaticNodeId,
    ohms: f64,
    conductance_siemens: f64,
    node_count: usize,
) -> Result<(), ReducedDcError> {
    validate_node(node_count, a, &format!("reading resistor {name}"))?;
    validate_node(node_count, b, &format!("reading resistor {name}"))?;
    if !ohms.is_finite() || ohms <= 0.0 {
        return Err(ReducedDcError::InvalidInput(format!(
            "resistor {name} has nonpositive or non-finite resistance {ohms}"
        )));
    }
    if !conductance_siemens.is_finite() || conductance_siemens <= 0.0 {
        return Err(ReducedDcError::InvalidInput(format!(
            "resistor {name} has nonpositive or non-finite conductance {conductance_siemens}"
        )));
    }
    Ok(())
}

fn resistor_adjacency(
    pdn: &StaticPdn,
    node_count: usize,
) -> Result<Vec<Vec<StaticNodeId>>, ReducedDcError> {
    let mut adjacency = vec![Vec::new(); node_count];
    for resistor in &pdn.resistors {
        validate_resistor(
            resistor.name.as_str(),
            resistor.a,
            resistor.b,
            resistor.ohms,
            resistor.conductance_siemens,
            node_count,
        )?;
        if resistor.a != resistor.b {
            adjacency[resistor.a].push(resistor.b);
            adjacency[resistor.b].push(resistor.a);
        }
    }
    Ok(adjacency)
}

fn ensure_unknowns_reach_fixed(
    unknowns: &[StaticNodeId],
    fixed_voltages: &BTreeMap<StaticNodeId, f64>,
    adjacency: &[Vec<StaticNodeId>],
) -> Result<(), ReducedDcError> {
    let mut visited = vec![false; adjacency.len()];
    let mut pending = VecDeque::new();
    for node in fixed_voltages.keys().copied() {
        if node >= visited.len() {
            return Err(ReducedDcError::MissingNode {
                node,
                context: "starting fixed-node connectivity walk".to_owned(),
            });
        }
        if !visited[node] {
            visited[node] = true;
            pending.push_back(node);
        }
    }
    while let Some(node) = pending.pop_front() {
        for neighbor in adjacency[node].iter().copied() {
            if !visited[neighbor] {
                visited[neighbor] = true;
                pending.push_back(neighbor);
            }
        }
    }
    for node in unknowns {
        if !visited[*node] {
            return Err(ReducedDcError::DisconnectedUnknown { node: *node });
        }
    }
    Ok(())
}

fn add_matrix_entry(
    accumulator: &mut BTreeMap<(usize, usize), f64>,
    row: usize,
    column: usize,
    value: f64,
) -> Result<(), ReducedDcError> {
    if !value.is_finite() {
        return Err(ReducedDcError::MatrixBuild(format!(
            "attempted to stamp non-finite value {value} at ({row}, {column})"
        )));
    }
    let entry = accumulator.entry((row, column)).or_insert(0.0);
    *entry += value;
    if !entry.is_finite() {
        return Err(ReducedDcError::MatrixBuild(format!(
            "matrix entry ({row}, {column}) overflowed"
        )));
    }
    Ok(())
}

fn add_rhs(rhs: &mut [f64], row: usize, value: f64) -> Result<(), ReducedDcError> {
    let target = rhs.get_mut(row).ok_or_else(|| {
        ReducedDcError::MatrixBuild(format!("right-hand-side row {row} is out of bounds"))
    })?;
    if !value.is_finite() {
        return Err(ReducedDcError::MatrixBuild(format!(
            "right-hand-side addition at row {row} is non-finite ({value})"
        )));
    }
    *target += value;
    if !target.is_finite() {
        return Err(ReducedDcError::MatrixBuild(format!(
            "right-hand-side row {row} overflowed"
        )));
    }
    Ok(())
}

fn ensure_finite_vector(values: &[f64], context: &str) -> Result<(), ReducedDcError> {
    if let Some((index, value)) = values
        .iter()
        .copied()
        .enumerate()
        .find(|(_, value)| !value.is_finite())
    {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{context} entry {index} is non-finite ({value})"
        )));
    }
    Ok(())
}

#[derive(Debug, Default, Clone, Copy)]
struct FactorBuildCounts {
    symbolic_builds: usize,
    numeric_factor_builds: usize,
}

#[derive(Debug, Clone)]
enum FaerSymbolic {
    Lu(SymbolicLu<usize>),
    Cholesky(SymbolicLlt<usize>),
}

#[derive(Debug)]
enum FaerFactor {
    Lu(Box<Lu<usize, f64>>),
    Cholesky(Llt<usize, f64>),
}

trait ReusableFactor {
    fn solve(&mut self, rhs: &[f64]) -> Result<Vec<f64>, ReducedDcError>;
}

impl ReusableFactor for FaerFactor {
    fn solve(&mut self, rhs: &[f64]) -> Result<Vec<f64>, ReducedDcError> {
        let dense_rhs = Mat::from_fn(rhs.len(), 1, |row, _| rhs[row]);
        let solution = match self {
            Self::Lu(factor) => factor.solve(&dense_rhs),
            Self::Cholesky(factor) => factor.solve(&dense_rhs),
        };
        let values: Vec<_> = (0..rhs.len()).map(|row| solution[(row, 0)]).collect();
        ensure_finite_vector(&values, "factor solve")?;
        Ok(values)
    }
}

fn analyze_faer(
    matrix: &CanonicalMatrix,
    method: ReducedFactorization,
    counts: &mut FactorBuildCounts,
) -> Result<FaerSymbolic, ReducedDcError> {
    let sparse = matrix.to_faer()?;
    let symbolic = match method {
        ReducedFactorization::Lu => SymbolicLu::try_new(sparse.symbolic())
            .map(FaerSymbolic::Lu)
            .map_err(|error| {
                ReducedDcError::Factorization(format!("faer LU symbolic: {error:?}"))
            })?,
        ReducedFactorization::Cholesky => SymbolicLlt::try_new(sparse.symbolic(), Side::Lower)
            .map(FaerSymbolic::Cholesky)
            .map_err(|error| {
                ReducedDcError::Factorization(format!("faer Cholesky symbolic: {error:?}"))
            })?,
    };
    counts.symbolic_builds += 1;
    Ok(symbolic)
}

fn factor_faer(
    symbolic: &FaerSymbolic,
    matrix: &CanonicalMatrix,
    counts: &mut FactorBuildCounts,
) -> Result<FaerFactor, ReducedDcError> {
    #[cfg(test)]
    if matches!(symbolic, FaerSymbolic::Cholesky(_)) {
        record_binding_factorization_call_for_test();
    }
    let sparse = matrix.to_faer()?;
    let factor = match symbolic {
        FaerSymbolic::Lu(symbolic) => Lu::try_new_with_symbolic(symbolic.clone(), sparse.as_ref())
            .map(|factor| FaerFactor::Lu(Box::new(factor)))
            .map_err(|error| {
                ReducedDcError::Factorization(format!("faer LU numeric: {error:?}"))
            })?,
        FaerSymbolic::Cholesky(symbolic) => {
            Llt::try_new_with_symbolic(symbolic.clone(), sparse.as_ref(), Side::Lower)
                .map(FaerFactor::Cholesky)
                .map_err(|error| {
                    ReducedDcError::Factorization(format!("faer Cholesky numeric: {error:?}"))
                })?
        }
    };
    counts.numeric_factor_builds += 1;
    Ok(factor)
}

const PREFLIGHT_RESISTANCE_SCALE: f64 = 1.25;

fn scaled_positive_variant(pdn: &StaticPdn) -> Result<StaticPdn, ReducedDcError> {
    let mut scaled = pdn.clone();
    for resistor in &mut scaled.resistors {
        let ohms = resistor.ohms * PREFLIGHT_RESISTANCE_SCALE;
        if !ohms.is_finite() || ohms <= 0.0 {
            return Err(ReducedDcError::InvalidInput(format!(
                "reuse preflight cannot scale resistor {} to a positive finite value",
                resistor.name
            )));
        }
        let conductance_siemens = 1.0 / ohms;
        if !conductance_siemens.is_finite() || conductance_siemens <= 0.0 {
            return Err(ReducedDcError::InvalidInput(format!(
                "reuse preflight scaled conductance for resistor {} is invalid",
                resistor.name
            )));
        }
        resistor.ohms = ohms;
        resistor.conductance_siemens = conductance_siemens;
    }
    Ok(scaled)
}

fn canonical_sparsity_fingerprint(matrix: &CanonicalMatrix) -> Result<String, ReducedDcError> {
    const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

    fn mix(mut hash: u64, value: u64) -> u64 {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash
    }

    let mut hash = FNV_OFFSET_BASIS;
    hash = mix(
        hash,
        u64::try_from(matrix.dimension).map_err(|_| {
            ReducedDcError::MatrixBuild("matrix dimension does not fit in fingerprint".to_owned())
        })?,
    );
    hash = mix(
        hash,
        u64::try_from(matrix.entries.len()).map_err(|_| {
            ReducedDcError::MatrixBuild("matrix entry count does not fit in fingerprint".to_owned())
        })?,
    );
    for entry in &matrix.entries {
        hash = mix(
            hash,
            u64::try_from(entry.row).map_err(|_| {
                ReducedDcError::MatrixBuild("matrix row does not fit in fingerprint".to_owned())
            })?,
        );
        hash = mix(
            hash,
            u64::try_from(entry.column).map_err(|_| {
                ReducedDcError::MatrixBuild("matrix column does not fit in fingerprint".to_owned())
            })?,
        );
    }
    Ok(format!("{hash:016x}"))
}

fn same_canonical_sparsity_pattern(left: &CanonicalMatrix, right: &CanonicalMatrix) -> bool {
    left.dimension == right.dimension
        && left.entries.len() == right.entries.len()
        && left
            .entries
            .iter()
            .zip(&right.entries)
            .all(|(left, right)| left.row == right.row && left.column == right.column)
}

fn check_reuse_preflight_counts(
    counts: FactorBuildCounts,
    canonical_sparsity_fingerprint: String,
) -> Result<ReducedDcReusePreflight, ReducedDcError> {
    if counts.symbolic_builds != 1 || counts.numeric_factor_builds != 2 {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "reuse preflight built {} symbolic and {} numeric factors instead of one symbolic and two numeric factors",
            counts.symbolic_builds, counts.numeric_factor_builds
        )));
    }
    Ok(ReducedDcReusePreflight {
        canonical_sparsity_fingerprint,
        symbolic_builds: counts.symbolic_builds,
        numeric_factorizations: counts.numeric_factor_builds,
        symbolic_reuse: true,
    })
}

fn validate_preflight_numerical_sequence(
    matrix: &CanonicalMatrix,
    rhs: &[f64],
    factor: &mut impl ReusableFactor,
) -> Result<(), ReducedDcError> {
    let outcome = run_numerical_sequence(matrix, rhs, factor)?;
    validate_numerical_metrics(&outcome.metrics)
}

/// Runs the untimed same-pattern factor-reuse check required before a reduced
/// fixture-C benchmark candidate can be considered for selection.
#[doc(hidden)]
pub fn run_reduced_dc_reuse_preflight(
    pdn: &StaticPdn,
    method: ReducedDcBenchmarkMethod,
    threads: usize,
) -> Result<ReducedDcReusePreflight, ReducedDcError> {
    if threads == 0 {
        return Err(ReducedDcError::InvalidThreadCount(threads));
    }
    let original = ReducedSystem::assemble(pdn)?;
    if original.matrix.dimension == 0 {
        return Err(ReducedDcError::InvalidInput(
            "reuse preflight requires at least one unknown node".to_owned(),
        ));
    }
    let scaled_pdn = scaled_positive_variant(pdn)?;
    let scaled = ReducedSystem::assemble(&scaled_pdn)?;
    let original_fingerprint = canonical_sparsity_fingerprint(&original.matrix)?;
    let scaled_fingerprint = canonical_sparsity_fingerprint(&scaled.matrix)?;
    if original_fingerprint != scaled_fingerprint
        || !same_canonical_sparsity_pattern(&original.matrix, &scaled.matrix)
    {
        return Err(ReducedDcError::NumericalInvariant(
            "reuse preflight scaled system changed the canonical sparsity pattern".to_owned(),
        ));
    }

    let factorization = match method {
        ReducedDcBenchmarkMethod::FaerCholesky => ReducedFactorization::Cholesky,
        ReducedDcBenchmarkMethod::FaerLu => ReducedFactorization::Lu,
    };
    with_faer_parallelism(threads, || {
        let mut counts = FactorBuildCounts::default();
        let symbolic = analyze_faer(&original.matrix, factorization, &mut counts)?;
        let mut original_factor = factor_faer(&symbolic, &original.matrix, &mut counts)?;
        validate_preflight_numerical_sequence(
            &original.matrix,
            &original.rhs,
            &mut original_factor,
        )?;
        let mut scaled_factor = factor_faer(&symbolic, &scaled.matrix, &mut counts)?;
        validate_preflight_numerical_sequence(&scaled.matrix, &scaled.rhs, &mut scaled_factor)?;
        check_reuse_preflight_counts(counts, original_fingerprint)
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NumericalMetrics {
    max_row_nonzeros: usize,
    gamma_k: f64,
    max_scale_amps: f64,
    componentwise_backward_error: f64,
    max_abs_residual: f64,
    max_abs_error_estimate: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ResidualMetrics {
    max_row_nonzeros: usize,
    gamma_k: f64,
    max_scale_amps: f64,
    componentwise_backward_error: f64,
    max_abs_residual: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct NumericalOutcome {
    solution: Vec<f64>,
    max_abs_error_estimate: f64,
    metrics: NumericalMetrics,
    solve_calls: usize,
}

fn run_numerical_sequence(
    matrix: &CanonicalMatrix,
    rhs: &[f64],
    factor: &mut impl ReusableFactor,
) -> Result<NumericalOutcome, ReducedDcError> {
    if rhs.len() != matrix.dimension {
        return Err(ReducedDcError::InvalidInput(format!(
            "numerical sequence needs {} RHS entries, got {}",
            matrix.dimension,
            rhs.len()
        )));
    }
    ensure_finite_vector(rhs, "numerical sequence RHS")?;

    let mut solution = factor.solve(rhs)?;
    let first_residual = residual(matrix, rhs, &solution)?;
    let correction = factor.solve(&first_residual)?;
    for (value, delta) in solution.iter_mut().zip(correction) {
        *value += delta;
        if !value.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(
                "refined voltage is non-finite".to_owned(),
            ));
        }
    }
    let final_residual = residual(matrix, rhs, &solution)?;
    let remaining_error = factor.solve(&final_residual)?;
    let metrics =
        compute_numerical_metrics(matrix, rhs, &solution, &final_residual, &remaining_error)?;
    let max_abs_error_estimate = metrics.max_abs_error_estimate;

    Ok(NumericalOutcome {
        solution,
        max_abs_error_estimate,
        metrics,
        solve_calls: 3,
    })
}

fn residual(
    matrix: &CanonicalMatrix,
    rhs: &[f64],
    solution: &[f64],
) -> Result<Vec<f64>, ReducedDcError> {
    let product = matrix.multiply(solution)?;
    if product.len() != rhs.len() {
        return Err(ReducedDcError::InvalidInput(
            "residual dimensions do not match".to_owned(),
        ));
    }
    let residual: Vec<_> = rhs
        .iter()
        .zip(product)
        .map(|(right, left)| right - left)
        .collect();
    ensure_finite_vector(&residual, "residual")?;
    Ok(residual)
}

fn gamma_for_k(k: f64) -> Result<f64, ReducedDcError> {
    if !k.is_finite() || k <= 0.0 {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "row-operation count k must be finite and positive, got {k}"
        )));
    }
    let product = k * f64::EPSILON;
    if !product.is_finite() || product >= 1.0 {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "k * epsilon must be below one, got {product}"
        )));
    }
    Ok(product / (1.0 - product))
}

fn compute_numerical_metrics(
    matrix: &CanonicalMatrix,
    rhs: &[f64],
    solution: &[f64],
    final_residual: &[f64],
    remaining_error: &[f64],
) -> Result<NumericalMetrics, ReducedDcError> {
    if remaining_error.len() != matrix.dimension {
        return Err(ReducedDcError::InvalidInput(
            "numerical metric vectors do not match the matrix dimension".to_owned(),
        ));
    }
    ensure_finite_vector(remaining_error, "metric error estimate")?;

    let residual_metrics = compute_residual_metrics(matrix, rhs, solution, final_residual)?;
    let max_abs_error_estimate = remaining_error
        .iter()
        .copied()
        .map(f64::abs)
        .fold(0.0_f64, f64::max);

    Ok(NumericalMetrics {
        max_row_nonzeros: residual_metrics.max_row_nonzeros,
        gamma_k: residual_metrics.gamma_k,
        max_scale_amps: residual_metrics.max_scale_amps,
        componentwise_backward_error: residual_metrics.componentwise_backward_error,
        max_abs_residual: residual_metrics.max_abs_residual,
        max_abs_error_estimate,
    })
}

fn compute_residual_metrics(
    matrix: &CanonicalMatrix,
    rhs: &[f64],
    solution: &[f64],
    final_residual: &[f64],
) -> Result<ResidualMetrics, ReducedDcError> {
    if rhs.len() != matrix.dimension
        || solution.len() != matrix.dimension
        || final_residual.len() != matrix.dimension
    {
        return Err(ReducedDcError::InvalidInput(
            "residual metric vectors do not match the matrix dimension".to_owned(),
        ));
    }
    ensure_finite_vector(rhs, "metric RHS")?;
    ensure_finite_vector(solution, "metric solution")?;
    ensure_finite_vector(final_residual, "metric residual")?;

    let mut scales: Vec<_> = rhs.iter().map(|value| value.abs()).collect();
    for entry in &matrix.entries {
        let term = entry.value.abs() * solution[entry.column].abs();
        if !term.is_finite() {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "row scale term ({}, {}) is non-finite",
                entry.row, entry.column
            )));
        }
        scales[entry.row] += term;
        if !scales[entry.row].is_finite() {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "row scale {} is non-finite",
                entry.row
            )));
        }
    }

    let mut componentwise_backward_error = 0.0_f64;
    let mut max_abs_residual = 0.0_f64;
    let mut max_scale_amps = 0.0_f64;
    for row in 0..matrix.dimension {
        let scale = scales[row];
        let denominator = scale.max(MINIMUM_SCALE_AMPS);
        let component = final_residual[row].abs() / denominator;
        componentwise_backward_error = componentwise_backward_error.max(component);
        max_abs_residual = max_abs_residual.max(final_residual[row].abs());
        max_scale_amps = max_scale_amps.max(scale);
    }
    let max_row_nonzeros = matrix.max_row_nonzeros();
    let operation_count = max_row_nonzeros.checked_add(2).ok_or_else(|| {
        ReducedDcError::NumericalInvariant("row-operation count overflowed".to_owned())
    })?;
    let gamma_k = gamma_for_k(operation_count as f64)?;

    Ok(ResidualMetrics {
        max_row_nonzeros,
        gamma_k,
        max_scale_amps,
        componentwise_backward_error,
        max_abs_residual,
    })
}

fn validate_residual_metrics(metrics: &ResidualMetrics) -> Result<(), ReducedDcError> {
    for (name, value) in [
        ("gamma", metrics.gamma_k),
        ("maximum scale", metrics.max_scale_amps),
        (
            "componentwise backward error",
            metrics.componentwise_backward_error,
        ),
        ("maximum absolute residual", metrics.max_abs_residual),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{name} is invalid ({value})"
            )));
        }
    }
    let componentwise_limit = RESIDUAL_SAFETY_FACTOR * metrics.gamma_k;
    if metrics.componentwise_backward_error > componentwise_limit {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "componentwise backward error {} exceeds {}",
            metrics.componentwise_backward_error, componentwise_limit
        )));
    }
    let absolute_limit = componentwise_limit * metrics.max_scale_amps;
    if metrics.max_abs_residual > absolute_limit {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "absolute residual {} exceeds {}",
            metrics.max_abs_residual, absolute_limit
        )));
    }
    Ok(())
}

fn validate_numerical_metrics(metrics: &NumericalMetrics) -> Result<(), ReducedDcError> {
    validate_residual_metrics(&ResidualMetrics {
        max_row_nonzeros: metrics.max_row_nonzeros,
        gamma_k: metrics.gamma_k,
        max_scale_amps: metrics.max_scale_amps,
        componentwise_backward_error: metrics.componentwise_backward_error,
        max_abs_residual: metrics.max_abs_residual,
    })?;
    if !metrics.max_abs_error_estimate.is_finite() || metrics.max_abs_error_estimate < 0.0 {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "maximum remaining error is invalid ({})",
            metrics.max_abs_error_estimate
        )));
    }
    if metrics.max_abs_error_estimate > MAX_REMAINING_ERROR_VOLTS {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "remaining voltage error {} exceeds {}",
            metrics.max_abs_error_estimate, MAX_REMAINING_ERROR_VOLTS
        )));
    }
    Ok(())
}

/// Recreates the Task-2 numerical verdict for a result reconstructed by the
/// fixture-C benchmark harness.
pub(crate) fn validate_reduced_dc_result(
    pdn: &StaticPdn,
    result: &ReducedDcResult,
) -> Result<ReducedDcNumericalValidation, ReducedDcError> {
    let system = ReducedSystem::assemble(pdn)?;
    if result.unknowns != system.unknown_node_ids.len() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "reconstructed result reports {} unknowns, expected {}",
            result.unknowns,
            system.unknown_node_ids.len()
        )));
    }
    if result.matrix_nonzeros != system.matrix.entries.len() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "reconstructed result reports {} matrix nonzeros, expected {}",
            result.matrix_nonzeros,
            system.matrix.entries.len()
        )));
    }
    for (name, value) in [
        ("assembly seconds", result.assemble_seconds),
        ("factor seconds", result.factor_seconds),
        ("solve seconds", result.solve_seconds),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{name} is invalid ({value})"
            )));
        }
    }

    let unknown_solution = system.unknown_solution_from_full(pdn, &result.voltages)?;
    let reconstructed_residual = residual(&system.matrix, &system.rhs, &unknown_solution)?;
    let remaining_error = solve_with_binding_cholesky(&system.matrix, &reconstructed_residual)?;
    let reconstructed_metrics = compute_numerical_metrics(
        &system.matrix,
        &system.rhs,
        &unknown_solution,
        &reconstructed_residual,
        &remaining_error,
    )?;
    validate_numerical_metrics(&reconstructed_metrics)?;

    // Persisted result diagnostics remain fail-closed compatibility evidence,
    // but fixture-C reporting uses only the fresh metrics above.
    let reported_metrics = NumericalMetrics {
        max_row_nonzeros: reconstructed_metrics.max_row_nonzeros,
        gamma_k: reconstructed_metrics.gamma_k,
        max_scale_amps: reconstructed_metrics.max_scale_amps,
        componentwise_backward_error: result.componentwise_backward_error,
        max_abs_residual: result.max_abs_residual,
        max_abs_error_estimate: result.max_abs_error_estimate,
    };
    validate_numerical_metrics(&reported_metrics)?;

    let componentwise_limit = RESIDUAL_SAFETY_FACTOR * reconstructed_metrics.gamma_k;
    let absolute_residual_limit = componentwise_limit * reconstructed_metrics.max_scale_amps;
    Ok(ReducedDcNumericalValidation {
        max_abs_residual: reconstructed_metrics.max_abs_residual,
        componentwise_backward_error: reconstructed_metrics.componentwise_backward_error,
        max_abs_error_estimate: reconstructed_metrics.max_abs_error_estimate,
        componentwise_limit,
        absolute_residual_limit,
        remaining_error_limit_volts: MAX_REMAINING_ERROR_VOLTS,
    })
}

/// Rechecks a result reconstructed from the monitored binding child without
/// starting another full factorization in the parent harness. The residual and
/// backward-error facts are recomputed from the stable child voltage file;
/// the remaining-error bound is accepted only from the monitored child record
/// and must exactly match the reconstructed result record.
pub(crate) fn validate_reduced_dc_result_with_monitored_diagnostics(
    pdn: &StaticPdn,
    result: &ReducedDcResult,
    monitored: ReducedDcMonitoredDiagnostics,
) -> Result<ReducedDcNumericalValidation, ReducedDcError> {
    let system = ReducedSystem::assemble(pdn)?;
    if result.unknowns != system.unknown_node_ids.len() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "reconstructed result reports {} unknowns, expected {}",
            result.unknowns,
            system.unknown_node_ids.len()
        )));
    }
    if result.matrix_nonzeros != system.matrix.entries.len() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "reconstructed result reports {} matrix nonzeros, expected {}",
            result.matrix_nonzeros,
            system.matrix.entries.len()
        )));
    }
    for (name, value) in [
        ("assembly seconds", result.assemble_seconds),
        ("factor seconds", result.factor_seconds),
        ("solve seconds", result.solve_seconds),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(ReducedDcError::NumericalInvariant(format!(
                "{name} is invalid ({value})"
            )));
        }
    }

    let unknown_solution = system.unknown_solution_from_full(pdn, &result.voltages)?;
    let reconstructed_residual = residual(&system.matrix, &system.rhs, &unknown_solution)?;
    let reconstructed_metrics = compute_residual_metrics(
        &system.matrix,
        &system.rhs,
        &unknown_solution,
        &reconstructed_residual,
    )?;
    validate_residual_metrics(&reconstructed_metrics)?;

    if monitored.max_matrix_row_width != reconstructed_metrics.max_row_nonzeros {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "monitored row width {} does not match reconstructed row width {}",
            monitored.max_matrix_row_width, reconstructed_metrics.max_row_nonzeros
        )));
    }
    require_exact_finite_diagnostic(
        "monitored maximum absolute residual",
        monitored.max_abs_residual,
        reconstructed_metrics.max_abs_residual,
    )?;
    require_exact_finite_diagnostic(
        "monitored componentwise backward error",
        monitored.componentwise_backward_error,
        reconstructed_metrics.componentwise_backward_error,
    )?;
    require_exact_finite_diagnostic(
        "reconstructed maximum absolute residual",
        result.max_abs_residual,
        monitored.max_abs_residual,
    )?;
    require_exact_finite_diagnostic(
        "reconstructed componentwise backward error",
        result.componentwise_backward_error,
        monitored.componentwise_backward_error,
    )?;
    require_exact_finite_diagnostic(
        "reconstructed maximum remaining error",
        result.max_abs_error_estimate,
        monitored.max_abs_error_estimate,
    )?;
    if monitored.max_abs_error_estimate < 0.0 {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "monitored maximum remaining error is invalid ({})",
            monitored.max_abs_error_estimate
        )));
    }
    if monitored.max_abs_error_estimate > MAX_REMAINING_ERROR_VOLTS {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "remaining voltage error {} exceeds {}",
            monitored.max_abs_error_estimate, MAX_REMAINING_ERROR_VOLTS
        )));
    }

    let reconstructed_sources = system.solved_diagnostics(
        pdn,
        &result.voltages,
        reconstructed_metrics.max_abs_residual,
    )?;
    require_exact_finite_diagnostic(
        "monitored source current",
        monitored.source_current_amps,
        reconstructed_sources.source_current_amps,
    )?;
    require_exact_finite_diagnostic(
        "monitored current balance",
        monitored.current_balance_amps,
        reconstructed_sources.current_balance_amps,
    )?;
    require_exact_finite_diagnostic(
        "monitored source power",
        monitored.source_power_watts,
        reconstructed_sources.source_power_watts,
    )?;
    require_exact_finite_diagnostic(
        "monitored signed sink power",
        monitored.signed_sink_power_watts,
        reconstructed_sources.signed_sink_power_watts,
    )?;
    require_exact_finite_diagnostic(
        "monitored resistor loss",
        monitored.resistor_loss_watts,
        reconstructed_sources.resistor_loss_watts,
    )?;
    require_exact_finite_diagnostic(
        "monitored power balance",
        monitored.power_balance_watts,
        reconstructed_sources.power_balance_watts,
    )?;

    let componentwise_limit = RESIDUAL_SAFETY_FACTOR * reconstructed_metrics.gamma_k;
    let absolute_residual_limit = componentwise_limit * reconstructed_metrics.max_scale_amps;
    Ok(ReducedDcNumericalValidation {
        max_abs_residual: reconstructed_metrics.max_abs_residual,
        componentwise_backward_error: reconstructed_metrics.componentwise_backward_error,
        max_abs_error_estimate: monitored.max_abs_error_estimate,
        componentwise_limit,
        absolute_residual_limit,
        remaining_error_limit_volts: MAX_REMAINING_ERROR_VOLTS,
    })
}

fn require_exact_finite_diagnostic(
    label: &str,
    reported: f64,
    reconstructed: f64,
) -> Result<(), ReducedDcError> {
    if !reported.is_finite() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{label} is non-finite ({reported})"
        )));
    }
    if !reconstructed.is_finite() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{label} reconstructed a non-finite value ({reconstructed})"
        )));
    }
    if reported.to_bits() != reconstructed.to_bits() {
        return Err(ReducedDcError::NumericalInvariant(format!(
            "{label} {reported} does not match reconstructed value {reconstructed}"
        )));
    }
    Ok(())
}

/// Solves one residual RHS through the binding sequential faer Cholesky path.
///
/// Reconstructed fixture-C results do not retain a factorization, so this
/// reassembles the matrix's binding factorization rather than trusting a
/// caller-provided remaining-error scalar. The shared faer guard makes this
/// path safe with the solver's other factor/solve operations.
fn solve_with_binding_cholesky(
    matrix: &CanonicalMatrix,
    rhs: &[f64],
) -> Result<Vec<f64>, ReducedDcError> {
    if rhs.len() != matrix.dimension {
        return Err(ReducedDcError::InvalidInput(format!(
            "binding Cholesky solve needs {} RHS entries, got {}",
            matrix.dimension,
            rhs.len()
        )));
    }
    ensure_finite_vector(rhs, "binding Cholesky RHS")?;
    if matrix.dimension == 0 {
        return Ok(Vec::new());
    }

    with_faer_parallelism(1, || {
        let mut factor_counts = FactorBuildCounts::default();
        let symbolic = analyze_faer(matrix, ReducedFactorization::Cholesky, &mut factor_counts)?;
        let mut factor = factor_faer(&symbolic, matrix, &mut factor_counts)?;
        factor.solve(rhs)
    })
}

fn with_faer_parallelism<T>(
    threads: usize,
    operation: impl FnOnce() -> Result<T, ReducedDcError>,
) -> Result<T, ReducedDcError> {
    if threads == 0 {
        return Err(ReducedDcError::InvalidThreadCount(threads));
    }
    let requested = if threads == 1 {
        Par::Seq
    } else {
        Par::rayon(threads)
    };
    with_shared_faer_parallelism(requested, operation)
}

/// Solves a static PDN with the fixed-voltage reduced formulation.
///
/// The public path is deterministic and explicitly uses one faer worker. The
/// benchmark-only entry point below exposes a caller-selected worker count.
pub fn solve_reduced_dc(
    pdn: &StaticPdn,
    method: ReducedFactorization,
) -> Result<ReducedDcResult, ReducedDcError> {
    Ok(solve_reduced_dc_with_telemetry(pdn, method, 1)?.result)
}

/// Benchmark-only reduced solve with explicit faer parallelism and stage detail.
#[doc(hidden)]
pub fn solve_reduced_dc_with_telemetry(
    pdn: &StaticPdn,
    method: ReducedFactorization,
    threads: usize,
) -> Result<ReducedDcBenchmarkResult, ReducedDcError> {
    with_faer_parallelism(threads, || solve_reduced_dc_inner(pdn, method))
}

fn solve_reduced_dc_inner(
    pdn: &StaticPdn,
    method: ReducedFactorization,
) -> Result<ReducedDcBenchmarkResult, ReducedDcError> {
    let assemble_started = Instant::now();
    let system = ReducedSystem::assemble(pdn)?;
    let assemble_seconds = assemble_started.elapsed().as_secs_f64();
    let max_row_nonzeros = system.matrix.max_row_nonzeros();

    if system.unknown_node_ids.is_empty() {
        let voltages = system.restore_voltages(pdn.node_names.len(), &[])?;
        let solved_diagnostics = system.solved_diagnostics(pdn, &voltages, 0.0)?;
        return Ok(ReducedDcBenchmarkResult {
            result: ReducedDcResult {
                voltages,
                unknowns: 0,
                matrix_nonzeros: 0,
                max_abs_residual: 0.0,
                componentwise_backward_error: 0.0,
                max_abs_error_estimate: 0.0,
                assemble_seconds,
                factor_seconds: 0.0,
                solve_seconds: 0.0,
            },
            telemetry: ReducedDcTelemetry {
                symbolic_seconds: 0.0,
                numeric_factor_seconds: 0.0,
                max_row_nonzeros,
                componentwise_limit: 0.0,
                absolute_residual_limit: 0.0,
                remaining_error_limit_volts: MAX_REMAINING_ERROR_VOLTS,
                symbolic_builds: 0,
                numeric_factor_builds: 0,
                solve_calls: 0,
                source_current_amps: solved_diagnostics.source_current_amps,
                load_current_amps: system.diagnostics.load_current_amps,
                absolute_load_current_amps: system.diagnostics.absolute_load_current_amps,
                current_balance_amps: solved_diagnostics.current_balance_amps,
                source_power_watts: solved_diagnostics.source_power_watts,
                signed_sink_power_watts: solved_diagnostics.signed_sink_power_watts,
                resistor_loss_watts: solved_diagnostics.resistor_loss_watts,
                power_balance_watts: solved_diagnostics.power_balance_watts,
            },
        });
    }

    let mut factor_counts = FactorBuildCounts::default();
    let symbolic_started = Instant::now();
    let symbolic = analyze_faer(&system.matrix, method, &mut factor_counts)?;
    let symbolic_seconds = symbolic_started.elapsed().as_secs_f64();
    let numeric_started = Instant::now();
    let mut factor = factor_faer(&symbolic, &system.matrix, &mut factor_counts)?;
    let numeric_factor_seconds = numeric_started.elapsed().as_secs_f64();
    let solve_started = Instant::now();
    let outcome = run_numerical_sequence(&system.matrix, &system.rhs, &mut factor)?;
    let solve_seconds = solve_started.elapsed().as_secs_f64();
    validate_numerical_metrics(&outcome.metrics)?;
    let voltages = system.restore_voltages(pdn.node_names.len(), &outcome.solution)?;
    let solved_diagnostics =
        system.solved_diagnostics(pdn, &voltages, outcome.metrics.max_abs_residual)?;
    let componentwise_limit = RESIDUAL_SAFETY_FACTOR * outcome.metrics.gamma_k;
    let absolute_residual_limit = componentwise_limit * outcome.metrics.max_scale_amps;

    Ok(ReducedDcBenchmarkResult {
        result: ReducedDcResult {
            voltages,
            unknowns: system.unknown_node_ids.len(),
            matrix_nonzeros: system.matrix.entries.len(),
            max_abs_residual: outcome.metrics.max_abs_residual,
            componentwise_backward_error: outcome.metrics.componentwise_backward_error,
            max_abs_error_estimate: outcome.max_abs_error_estimate,
            assemble_seconds,
            factor_seconds: symbolic_seconds + numeric_factor_seconds,
            solve_seconds,
        },
        telemetry: ReducedDcTelemetry {
            symbolic_seconds,
            numeric_factor_seconds,
            max_row_nonzeros: outcome.metrics.max_row_nonzeros,
            componentwise_limit,
            absolute_residual_limit,
            remaining_error_limit_volts: MAX_REMAINING_ERROR_VOLTS,
            symbolic_builds: factor_counts.symbolic_builds,
            numeric_factor_builds: factor_counts.numeric_factor_builds,
            solve_calls: outcome.solve_calls,
            source_current_amps: solved_diagnostics.source_current_amps,
            load_current_amps: system.diagnostics.load_current_amps,
            absolute_load_current_amps: system.diagnostics.absolute_load_current_amps,
            current_balance_amps: solved_diagnostics.current_balance_amps,
            source_power_watts: solved_diagnostics.source_power_watts,
            signed_sink_power_watts: solved_diagnostics.signed_sink_power_watts,
            resistor_loss_watts: solved_diagnostics.resistor_loss_watts,
            power_balance_watts: solved_diagnostics.power_balance_watts,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mna::solve_dc_at;
    use crate::netlist::{Element, Netlist};
    use crate::openroad_spice::{parse_openroad_spice, StaticPdn};
    use crate::parse::parse;
    use crate::transient::{TransientConfig, TransientSolver};
    use std::sync::mpsc::{channel, sync_channel};
    use std::thread;
    use std::time::Duration;

    const VDD: &str = "BPinNode_met5_0_0";
    const VAUX: &str = "BPinNode_met5_100_0";
    const U1: &str = "Node_met5_10_0";
    const U2: &str = "Node_met5_20_0";
    const ISLAND_A: &str = "Node_met5_30_0";
    const ISLAND_B: &str = "Node_met5_40_0";

    fn pdn(records: &str) -> StaticPdn {
        parse_openroad_spice(&format!("{records}\n.END\n"))
            .expect("the hand-written OpenROAD fragment parses")
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "expected {expected:.16e}, got {actual:.16e}"
        );
    }

    fn node(pdn: &StaticPdn, name: &str) -> usize {
        pdn.node_id(name)
            .unwrap_or_else(|| panic!("missing node {name}"))
    }

    #[test]
    fn binding_factorization_counter_is_local_to_the_calling_test_thread() {
        reset_binding_factorization_call_count_for_test();
        let child_count = thread::spawn(|| {
            let pdn = pdn("Vdd BPinNode_met5_0_0 0 DC 1.8\n\
                 Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=1.0\n\
                 Iload Node_met5_10_0 0 DC 0.1");
            let result = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky)
                .expect("the compact PDN solves before reconstructed validation");
            validate_reduced_dc_result(&pdn, &result)
                .expect("reconstructed validation invokes its binding factorization");
            binding_factorization_call_count_for_test()
        })
        .join()
        .expect("the concurrent reconstructed validation does not panic");

        assert_eq!(
            child_count, 2,
            "the child records both its direct solve and reconstructed-validation factorizations"
        );
        assert_eq!(
            binding_factorization_call_count_for_test(),
            0,
            "a factorization on another test thread cannot affect this test's assertion"
        );
    }

    #[test]
    fn binding_factorization_counter_observes_direct_cholesky_builds() {
        // Break caught: counting only the reconstructed-validation helper lets
        // another direct binding Cholesky build bypass the no-parent-
        // factorization assertion.
        reset_binding_factorization_call_count_for_test();
        let pdn = pdn("Vdd BPinNode_met5_0_0 0 DC 1.8\n\
             Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=1.0\n\
             Iload Node_met5_10_0 0 DC 0.1");
        let system = ReducedSystem::assemble(&pdn).expect("the compact system assembles");
        with_faer_parallelism(1, || {
            let mut counts = FactorBuildCounts::default();
            let symbolic =
                analyze_faer(&system.matrix, ReducedFactorization::Cholesky, &mut counts)
                    .expect("the direct binding Cholesky analysis succeeds");
            let _factor = factor_faer(&symbolic, &system.matrix, &mut counts)
                .expect("the direct binding Cholesky factor succeeds");
            Ok(())
        })
        .expect("the direct binding Cholesky path uses the shared faer guard");

        assert_eq!(
            binding_factorization_call_count_for_test(),
            1,
            "the common binding Cholesky factor entry must record every direct build"
        );
    }

    #[test]
    fn solved_diagnostics_report_current_and_watt_conservation() {
        // Break caught: treating an ampere difference as a power balance
        // hides rail-voltage and resistor-loss errors. Two unequal rails make
        // every energy term independently observable.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\n\
             Vaux {VAUX} 0 DC 1.2\n\
             Rhigh {VDD} {U1} R=1\n\
             Rlow {VAUX} {U1} R=1\n\
             Iload {U1} 0 DC 0.3"
        ));
        let solved = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky)
            .expect("the two-rail fixture solves");
        let diagnostics = ReducedSystem::assemble(&pdn)
            .expect("the two-rail system assembles")
            .solved_diagnostics(&pdn, &solved.voltages, solved.max_abs_residual)
            .expect("the two-rail diagnostics remain finite and balanced");

        close(diagnostics.source_current_amps, 0.3);
        close(diagnostics.current_balance_amps, 0.0);
        close(diagnostics.source_power_watts, 0.63);
        close(diagnostics.signed_sink_power_watts, 0.405);
        close(diagnostics.resistor_loss_watts, 0.225);
        close(diagnostics.power_balance_watts, 0.0);
    }

    #[test]
    fn existing_faer_paths_wait_for_reduced_parallelism_and_restore_global_state() {
        // Break caught: a reduced solve may temporarily select Rayon, but the
        // pre-existing MNA and transient faer factor/solve paths must not run
        // under that process-global setting. They must wait for the same guard
        // and the requested state must be restored afterward.
        let before = crate::faer_parallelism::current_faer_parallelism_for_test();
        let (entered_tx, entered_rx) = sync_channel(0);
        let (release_tx, release_rx) = sync_channel(0);
        let reduced = thread::spawn(move || {
            with_faer_parallelism(2, || {
                assert_eq!(faer::get_global_parallelism(), Par::rayon(2));
                entered_tx
                    .send(())
                    .expect("the test observes the requested reduced setting");
                release_rx
                    .recv()
                    .expect("the test releases the reduced setting");
                Ok::<(), ReducedDcError>(())
            })
        });
        entered_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the reduced setting is active before existing paths start");

        let (mna_tx, mna_rx) = channel();
        let (mna_boundary_tx, mna_boundary_rx) = channel();
        let (mna_proceed_tx, mna_proceed_rx) = channel();
        let mna = thread::spawn(move || {
            let net = parse("V1 vdd 0 DC 1.8\nR1 vdd n1 1.0\n")
                .expect("the MNA regression netlist parses");
            let _boundary_observer =
                crate::faer_parallelism::observe_and_pause_faer_guard_boundary_for_test(
                    mna_boundary_tx,
                    mna_proceed_rx,
                );
            mna_tx
                .send(solve_dc_at(&net, 0.0))
                .expect("the test receives the MNA result");
        });

        let (transient_tx, transient_rx) = channel();
        let (transient_boundary_tx, transient_boundary_rx) = channel();
        let (transient_proceed_tx, transient_proceed_rx) = channel();
        let transient = thread::spawn(move || {
            let net = parse("V1 vdd 0 DC 1.8\nR1 vdd n1 1.0\n")
                .expect("the transient regression netlist parses");
            let _boundary_observer =
                crate::faer_parallelism::observe_and_pause_faer_guard_boundary_for_test(
                    transient_boundary_tx,
                    transient_proceed_rx,
                );
            let result = TransientSolver::new(
                &net,
                TransientConfig {
                    step_ps: 1,
                    stop_ps: 1,
                },
            )
            .and_then(|solver| solver.run().map(|_| ()));
            transient_tx
                .send(result)
                .expect("the test receives the transient result");
        });

        assert!(
            mna_boundary_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("the MNA solve reaches the shared faer guard"),
            "MNA must observe the shared guard already held before release"
        );
        assert!(
            transient_boundary_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("the transient solve reaches the shared faer guard"),
            "transient must observe the shared guard already held before release"
        );
        mna_proceed_tx
            .send(())
            .expect("the MNA call remains paused at the guard boundary");
        transient_proceed_tx
            .send(())
            .expect("the transient call remains paused at the guard boundary");

        release_tx
            .send(())
            .expect("the reduced solve still waits for release");
        reduced
            .join()
            .expect("the reduced thread does not panic")
            .expect("the reduced guard succeeds");

        let mna_result = mna_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the MNA solve completes after the reduced guard releases");
        let transient_result = transient_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the transient solve completes after the reduced guard releases");
        mna.join().expect("the MNA thread does not panic");
        transient
            .join()
            .expect("the transient thread does not panic");

        assert!(mna_result.is_ok(), "the MNA solve remains valid");
        assert!(
            transient_result.is_ok(),
            "the transient solve remains valid"
        );
        assert_eq!(
            crate::faer_parallelism::current_faer_parallelism_for_test(),
            before,
            "the requested global parallelism is restored"
        );
    }

    #[test]
    fn fixed_rail_series_resistor_and_sink_have_the_closed_form_voltage() {
        // Break caught: reversing a grounded sink or omitting the fixed-voltage
        // RHS contribution changes the hand-derived 1.75 V result.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRseries {VDD} {U1} R=0.5\nIload {U1} 0 DC 0.1"
        ));
        let u1 = node(&pdn, U1);

        for method in [ReducedFactorization::Lu, ReducedFactorization::Cholesky] {
            let solved = solve_reduced_dc(&pdn, method).expect("the one-node grid solves");
            close(solved.voltages[u1], 1.75);
            assert_eq!(solved.voltages[node(&pdn, VDD)], 1.8);
            assert_eq!(solved.unknowns, 1);
        }
    }

    #[test]
    fn resistor_stamps_keep_unknown_and_fixed_signs() {
        // Break caught: a sign flip on either off-diagonal or on the
        // unknown-to-fixed RHS changes this literal conductance matrix.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nVaux {VAUX} 0 DC 1.2\n\
             Ruu {U1} {U2} R=2\nRuf {U1} {VDD} R=4\nRff {VDD} {VAUX} R=1"
        ));
        let system = ReducedSystem::assemble(&pdn).expect("the grid is connected");

        assert_eq!(
            system.unknown_node_ids,
            vec![node(&pdn, U1), node(&pdn, U2)]
        );
        close(system.matrix.value(0, 0), 0.75);
        close(system.matrix.value(0, 1), -0.5);
        close(system.matrix.value(1, 0), -0.5);
        close(system.matrix.value(1, 1), 0.5);
        close(system.rhs[0], 0.45);
        close(system.rhs[1], 0.0);
        assert_eq!(
            system.matrix.entries.len(),
            4,
            "fixed-to-fixed is unstamped"
        );
    }

    #[test]
    fn unknown_to_fixed_rhs_sign_mutation_fails_the_closed_form() {
        // Break caught: changing either `+g * V_fixed` contribution to
        // `-g * V_fixed` produces a negative rail contribution instead of the
        // literal +3.6 A RHS.
        for resistor in [
            format!("Rrail {U1} {VDD} R=0.5"),
            format!("Rrail {VDD} {U1} R=0.5"),
        ] {
            let pdn = pdn(&format!("Vdd {VDD} 0 DC 1.8\n{resistor}"));
            let system = ReducedSystem::assemble(&pdn).expect("the grid is connected");

            close(system.rhs[0], 3.6);
            let solved = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky).unwrap();
            close(solved.voltages[node(&pdn, U1)], 1.8);
        }
    }

    #[test]
    fn negative_sink_is_an_injection_and_is_not_clamped() {
        // Break caught: clamping a negative OpenSTA current loses the 50 mV
        // voltage rise and returns the rail instead.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRseries {VDD} {U1} R=0.5\nIinject {U1} 0 DC -0.1"
        ));
        let u1 = node(&pdn, U1);

        for method in [ReducedFactorization::Lu, ReducedFactorization::Cholesky] {
            let solved = solve_reduced_dc(&pdn, method).unwrap();
            close(solved.voltages[u1], 1.85);
        }
    }

    #[test]
    fn equal_fixed_sources_are_restored_exactly() {
        // Break caught: including a fixed node in the numerical unknown vector
        // can perturb an exact 1.8 V source through a fixed-to-fixed resistor.
        let pdn = pdn(&format!(
            "Vdd_a {VDD} 0 DC 1.8\nVdd_duplicate {VDD} 0 DC 1.8\n\
             Vaux {VAUX} 0 DC 1.8\nRfixed {VDD} {VAUX} R=0.25\n\
             Rbranch {VDD} {U1} R=1"
        ));
        let solved = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky).unwrap();

        assert_eq!(solved.voltages[node(&pdn, VDD)], 1.8);
        assert_eq!(solved.voltages[node(&pdn, VAUX)], 1.8);
        assert_eq!(solved.voltages[0], 0.0);
    }

    #[test]
    fn disconnected_unknown_is_rejected_before_factorization() {
        // Break caught: allowing an island to reach sparse factorization turns
        // a topology error into a backend-dependent singularity.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRisland {ISLAND_A} {ISLAND_B} R=1"
        ));

        assert!(matches!(
            ReducedSystem::assemble(&pdn),
            Err(ReducedDcError::DisconnectedUnknown { .. })
        ));
    }

    #[test]
    fn fixed_node_sink_is_diagnostic_only_for_unknown_equations() {
        // Break caught: subtracting a fixed-node sink from an unknown RHS
        // invents droop on an otherwise unloaded branch.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRbranch {VDD} {U1} R=1\nIfixed {VDD} 0 DC 0.1"
        ));
        let system = ReducedSystem::assemble(&pdn).unwrap();
        let solved = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky).unwrap();

        close(system.rhs[0], 1.8);
        close(system.diagnostics.load_current_amps, 0.1);
        close(solved.voltages[node(&pdn, U1)], 1.8);
    }

    fn reusable_faer_symbolic_is_used_once(method: ReducedFactorization) {
        with_faer_parallelism(1, || {
            let first = pdn(&format!(
                "Vdd {VDD} 0 DC 1.8\nRseries {VDD} {U1} R=0.5\nIload {U1} 0 DC 0.1"
            ));
            let second = pdn(&format!(
                "Vdd {VDD} 0 DC 1.8\nRseries {VDD} {U1} R=1.0\nIload {U1} 0 DC 0.1"
            ));
            let first_system = ReducedSystem::assemble(&first).unwrap();
            let second_system = ReducedSystem::assemble(&second).unwrap();
            assert_eq!(
                first_system.matrix.pattern(),
                second_system.matrix.pattern()
            );

            let mut counts = FactorBuildCounts::default();
            let symbolic = analyze_faer(&first_system.matrix, method, &mut counts).unwrap();
            let mut first_factor =
                factor_faer(&symbolic, &first_system.matrix, &mut counts).unwrap();
            let first_solution = first_factor.solve(&first_system.rhs).unwrap();
            let mut second_factor =
                factor_faer(&symbolic, &second_system.matrix, &mut counts).unwrap();
            let second_solution = second_factor.solve(&second_system.rhs).unwrap();

            close(first_solution[0], 1.75);
            close(second_solution[0], 1.7);
            assert_eq!(counts.symbolic_builds, 1);
            assert_eq!(counts.numeric_factor_builds, 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn faer_lu_reuses_one_symbolic_analysis_for_two_numeric_factors() {
        reusable_faer_symbolic_is_used_once(ReducedFactorization::Lu);
    }

    #[test]
    fn faer_cholesky_reuses_one_symbolic_analysis_for_two_numeric_factors() {
        reusable_faer_symbolic_is_used_once(ReducedFactorization::Cholesky);
    }

    fn assert_reuse_preflight(method: ReducedDcBenchmarkMethod) {
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRfeed {VDD} {U1} R=0.5\nRmesh {U1} {U2} R=0.5\nIload {U2} 0 DC 0.1"
        ));

        let preflight =
            run_reduced_dc_reuse_preflight(&pdn, method, 1).expect("reuse preflight passes");

        assert!(
            !preflight.canonical_sparsity_fingerprint.is_empty(),
            "the preflight records the shared canonical sparsity pattern"
        );
        assert_eq!(preflight.symbolic_builds, 1);
        assert_eq!(preflight.numeric_factorizations, 2);
        assert!(preflight.symbolic_reuse);
    }

    #[test]
    fn faer_lu_reuse_preflight_checks_two_numeric_builds_with_one_symbolic_build() {
        assert_reuse_preflight(ReducedDcBenchmarkMethod::FaerLu);
    }

    #[test]
    fn faer_cholesky_reuse_preflight_checks_two_numeric_builds_with_one_symbolic_build() {
        assert_reuse_preflight(ReducedDcBenchmarkMethod::FaerCholesky);
    }

    struct ScriptedFactor {
        answers: Vec<Vec<f64>>,
        calls: usize,
    }

    impl ReusableFactor for ScriptedFactor {
        fn solve(&mut self, _rhs: &[f64]) -> Result<Vec<f64>, ReducedDcError> {
            let answer = self.answers.get(self.calls).cloned().ok_or_else(|| {
                ReducedDcError::Factorization("scripted factor exhausted".to_owned())
            })?;
            self.calls += 1;
            Ok(answer)
        }
    }

    #[test]
    fn fixed_numerical_sequence_applies_one_refinement_and_leaves_error_unapplied() {
        // Break caught: a second refinement would alter 0.75 V to 0.875 V;
        // omitting the final error solve would make the call count two.
        let matrix = CanonicalMatrix {
            dimension: 1,
            entries: vec![MatrixEntry {
                row: 0,
                column: 0,
                value: 1.0,
            }],
            row_widths: vec![1],
        };
        let mut factor = ScriptedFactor {
            answers: vec![vec![0.5], vec![0.25], vec![0.125]],
            calls: 0,
        };

        let outcome = run_numerical_sequence(&matrix, &[1.0], &mut factor).unwrap();
        close(outcome.solution[0], 0.75);
        close(outcome.max_abs_error_estimate, 0.125);
        assert_eq!(factor.calls, 3);
    }

    #[test]
    fn scale_uses_the_one_e_minus_thirty_ampere_floor() {
        // Break caught: dividing a zero scale by zero hides a nonzero residual.
        let matrix = CanonicalMatrix {
            dimension: 1,
            entries: Vec::new(),
            row_widths: vec![0],
        };
        let metrics = compute_numerical_metrics(&matrix, &[0.0], &[0.0], &[1e-30], &[0.0])
            .expect("finite numerical inputs are measurable");

        close(metrics.componentwise_backward_error, 1.0);
    }

    #[test]
    fn gamma_rejects_k_times_epsilon_at_or_above_one() {
        // Break caught: accepting this denominator makes gamma undefined or
        // negative, so an ill-formed bound can pass a solver.
        assert!(matches!(
            gamma_for_k(1.0 / f64::EPSILON),
            Err(ReducedDcError::NumericalInvariant(_))
        ));
    }

    #[test]
    fn componentwise_bound_is_inclusive_at_sixty_four_gamma() {
        // Break caught: using `<` instead of `<=` rejects the frozen boundary.
        let gamma = gamma_for_k(4.0).unwrap();
        let limit = 64.0 * gamma;
        let metrics = NumericalMetrics {
            max_row_nonzeros: 2,
            gamma_k: gamma,
            max_scale_amps: 1.0,
            componentwise_backward_error: limit,
            max_abs_residual: 0.0,
            max_abs_error_estimate: 0.0,
        };

        validate_numerical_metrics(&metrics).expect("the inclusive limit passes");
        let rejected = NumericalMetrics {
            componentwise_backward_error: limit * 2.0,
            ..metrics
        };
        assert!(matches!(
            validate_numerical_metrics(&rejected),
            Err(ReducedDcError::NumericalInvariant(_))
        ));
    }

    #[test]
    fn absolute_residual_bound_scales_with_the_assembled_row_scale() {
        // Break caught: a bare current threshold rejects a valid large-scale
        // row even though its derived residual bound passes.
        let gamma = gamma_for_k(4.0).unwrap();
        let limit = 64.0 * gamma * 1e6;
        let metrics = NumericalMetrics {
            max_row_nonzeros: 2,
            gamma_k: gamma,
            max_scale_amps: 1e6,
            componentwise_backward_error: 0.0,
            max_abs_residual: limit,
            max_abs_error_estimate: 0.0,
        };

        validate_numerical_metrics(&metrics).expect("the scaled inclusive limit passes");
        let rejected = NumericalMetrics {
            max_abs_residual: limit * 2.0,
            ..metrics
        };
        assert!(matches!(
            validate_numerical_metrics(&rejected),
            Err(ReducedDcError::NumericalInvariant(_))
        ));
    }

    #[test]
    fn wide_conductance_residual_uses_scale_aware_acceptance() {
        // Break caught: judging 1 nA residual against an unscaled absolute
        // threshold rejects this 1 MA-equation row despite tiny relative error.
        let matrix = CanonicalMatrix {
            dimension: 1,
            entries: vec![MatrixEntry {
                row: 0,
                column: 0,
                value: 1e6,
            }],
            row_widths: vec![1],
        };
        let metrics = compute_numerical_metrics(&matrix, &[1e6], &[1.0], &[1e-9], &[0.0]).unwrap();

        assert!(metrics.max_scale_amps > 1e6);
        validate_numerical_metrics(&metrics).expect("the scale-aware bound passes");
    }

    #[test]
    fn remaining_voltage_error_limit_is_inclusive_at_one_microvolt() {
        // Break caught: applying the error estimate or using a strict inequality
        // changes the frozen one-microvolt numerical acceptance boundary.
        let gamma = gamma_for_k(4.0).unwrap();
        let metrics = NumericalMetrics {
            max_row_nonzeros: 2,
            gamma_k: gamma,
            max_scale_amps: 1.0,
            componentwise_backward_error: 0.0,
            max_abs_residual: 0.0,
            max_abs_error_estimate: 1e-6,
        };

        validate_numerical_metrics(&metrics).expect("one microvolt is inclusive");
        let rejected = NumericalMetrics {
            max_abs_error_estimate: 1.000_001e-6,
            ..metrics
        };
        assert!(matches!(
            validate_numerical_metrics(&rejected),
            Err(ReducedDcError::NumericalInvariant(_))
        ));
    }

    #[test]
    fn reconstructed_results_recheck_the_task_two_numerical_verdict() {
        // Break caught: a result reconstructed from a benchmark record can
        // carry invalid, nonfinite, or over-limit numerical evidence even
        // though the original solver checked it before serializing the record.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRseries {VDD} {U1} R=0.5\nIload {U1} 0 DC 0.1"
        ));
        let solved = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky).unwrap();
        let validation = validate_reduced_dc_result(&pdn, &solved).unwrap();
        assert!(validation.componentwise_limit > 0.0);
        assert!(validation.absolute_residual_limit > 0.0);
        assert_eq!(validation.remaining_error_limit_volts, 1e-6);

        let mut nonfinite = solved.clone();
        nonfinite.max_abs_residual = f64::NAN;
        assert!(matches!(
            validate_reduced_dc_result(&pdn, &nonfinite),
            Err(ReducedDcError::NumericalInvariant(_))
        ));

        let mut remaining = solved.clone();
        remaining.max_abs_error_estimate = 1.000_001e-6;
        assert!(matches!(
            validate_reduced_dc_result(&pdn, &remaining),
            Err(ReducedDcError::NumericalInvariant(_))
        ));

        let mut backward = solved.clone();
        backward.componentwise_backward_error = validation.componentwise_limit * 2.0;
        assert!(matches!(
            validate_reduced_dc_result(&pdn, &backward),
            Err(ReducedDcError::NumericalInvariant(_))
        ));

        let mut residual = solved;
        residual.max_abs_residual = validation.absolute_residual_limit * 2.0;
        assert!(matches!(
            validate_reduced_dc_result(&pdn, &residual),
            Err(ReducedDcError::NumericalInvariant(_))
        ));
    }

    #[test]
    fn reconstructed_validation_returns_cholesky_recomputed_metrics_not_stored_zeros() {
        // Break caught: report-facing numerical evidence must come from a
        // fresh Cholesky residual/error solve, not mutable diagnostics carried
        // by a reconstructed ReducedDcResult.
        let pdn = pdn(&format!(
            "Vdd {VDD} 0 DC 1.8\nRseries {VDD} {U1} R=0.5\nIload {U1} 0 DC 0.1"
        ));
        let mut solved = solve_reduced_dc(&pdn, ReducedFactorization::Cholesky).unwrap();
        let u1 = node(&pdn, U1);
        let original = solved.voltages[u1];
        solved.voltages[u1] += 1e-15;
        assert_ne!(solved.voltages[u1], original);
        solved.max_abs_residual = 0.0;
        solved.componentwise_backward_error = 0.0;
        solved.max_abs_error_estimate = 0.0;

        let checked = validate_reduced_dc_result(&pdn, &solved).unwrap();
        assert!(checked.max_abs_residual > 0.0);
        assert!(checked.componentwise_backward_error > 0.0);
        assert!(checked.max_abs_error_estimate > 0.0);
    }

    fn openroad_node(node: usize) -> String {
        format!("Node_met5_{}_0", node * 10)
    }

    fn mna_input_for_frozen_dc_fixture(source: &str) -> String {
        source
            .lines()
            .map(|line| {
                let fields: Vec<_> = line.split_whitespace().collect();
                if fields.len() == 5
                    && fields[0].starts_with('I')
                    && fields[3].eq_ignore_ascii_case("DC")
                {
                    format!(
                        "{} {} {} PULSE(0 {} 0 1p 1p 1n 2n)",
                        fields[0], fields[1], fields[2], fields[4]
                    )
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn reduced_from_frozen_dc_fixture(source: &str) -> (Netlist, StaticPdn) {
        // The day-2/day-3 general parser deliberately supports PULSE only.
        // Preserve the frozen DC current values by representing each as a
        // long pulse and sample it during the plateau below.
        let net = parse(&mna_input_for_frozen_dc_fixture(source))
            .expect("the frozen DC fixture converts to the existing PULSE parser");
        let mut records = String::new();

        for element in &net.elements {
            match element {
                Element::Resistor {
                    name, a, b, ohms, ..
                } => {
                    records.push_str(&format!(
                        "{name} {} {} R={ohms:.17e}\n",
                        openroad_node(*a),
                        openroad_node(*b)
                    ));
                }
                Element::CurrentSource {
                    name,
                    pos,
                    neg,
                    pulse,
                } => {
                    assert_eq!(*neg, 0, "frozen DC currents are grounded");
                    records.push_str(&format!(
                        "{name} {} 0 DC {:.17e}\n",
                        openroad_node(*pos),
                        pulse.at(2e-12)
                    ));
                }
                Element::VoltageSource {
                    name,
                    pos,
                    neg,
                    volts,
                } => {
                    assert_eq!(*neg, 0, "frozen DC sources are grounded");
                    records.push_str(&format!(
                        "{name} {} 0 DC {volts:.17e}\n",
                        openroad_node(*pos)
                    ));
                }
                Element::Capacitor { .. } => {}
                Element::PwlCurrentSource { name, .. } => {
                    panic!("frozen DC fixtures have no PWL source, found {name}")
                }
            }
        }

        (net, pdn(&records))
    }

    fn faer_cross_checks_frozen_static_fixture(source: &str) {
        let (net, pdn) = reduced_from_frozen_dc_fixture(source);
        let expected = solve_dc_at(&net, 2e-12)
            .expect("the existing MNA static solve reaches the converted DC plateau");

        for method in [ReducedFactorization::Lu, ReducedFactorization::Cholesky] {
            let reduced = solve_reduced_dc(&pdn, method).expect("the reduced static solve passes");
            for (original_node, expected_voltage) in expected.iter().copied().enumerate() {
                let reduced_node = if original_node == 0 {
                    0
                } else {
                    node(&pdn, &openroad_node(original_node))
                };
                assert!(
                    (reduced.voltages[reduced_node] - expected_voltage).abs() <= 1e-9,
                    "{method:?}, original node {original_node}: expected {expected_voltage:.16e}, got {:.16e}",
                    reduced.voltages[reduced_node]
                );
            }
        }
    }

    #[test]
    fn faer_methods_match_existing_mna_on_frozen_fixture_a_static_limit() {
        faer_cross_checks_frozen_static_fixture(include_str!(
            "../fixtures/dc/a_single_node_dc.cir"
        ));
    }

    #[test]
    fn faer_methods_match_existing_mna_on_frozen_fixture_b_static_limit() {
        faer_cross_checks_frozen_static_fixture(include_str!("../fixtures/dc/b_mesh10x10_dc.cir"));
    }
}
