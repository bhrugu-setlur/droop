use crate::openroad_spice::{Decimal, DecimalInterval, NumericRange, SpiceError, StaticPdn};
use crate::reduced_dc::{
    validate_reduced_dc_result, validate_reduced_dc_result_with_monitored_diagnostics,
    ReducedDcError, ReducedDcMonitoredDiagnostics, ReducedDcNumericalValidation, ReducedDcResult,
};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const FROZEN_REFERENCE_SHA256: &str =
    "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c";
pub const PDNSIM_CSV_HEADER: &str = "Instance,Terminal,Layer,X location,Y location,Voltage";

const FROZEN_REFERENCE_TEXT: &str = include_str!("../fixtures/gate-reference.txt");
const FROZEN_RAIL: Decimal = Decimal {
    mantissa: 18,
    exponent: -1,
};
const TWO_PERCENT: Decimal = Decimal {
    mantissa: 2,
    exponent: -2,
};
const TOP_DIFFERENCE_LIMIT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HalfOpenDecimalInterval {
    pub lower: Decimal,
    pub upper: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixtureCReference {
    pub total_power_watts: Decimal,
    pub worstcase_drop_volts: Decimal,
    pub average_drop_volts: Decimal,
    pub percentage_drop: Decimal,
    pub displayed_power_interval: HalfOpenDecimalInterval,
    pub voltage_tolerance_volts: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurrentPowerCheck {
    pub current_interval: DecimalInterval,
    pub power_interval: DecimalInterval,
    pub displayed_power_interval: HalfOpenDecimalInterval,
    pub overlaps_displayed_power: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InstanceVoltageDifference {
    pub instance: String,
    pub terminal: String,
    pub layer: String,
    pub x_dbu: u64,
    pub y_dbu: u64,
    pub pdnsim_volts: f64,
    pub droop_volts: f64,
    pub signed_difference_volts: f64,
    pub absolute_difference_volts: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DifferenceStatistics {
    pub maximum_abs_difference_volts: f64,
    pub mean_abs_difference_volts: f64,
    pub rms_abs_difference_volts: f64,
    pub p50_abs_difference_volts: f64,
    pub p90_abs_difference_volts: f64,
    pub p99_abs_difference_volts: f64,
    pub p999_abs_difference_volts: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericalValidation {
    pub componentwise_backward_error_limit: f64,
    pub absolute_residual_limit_amps: f64,
    pub remaining_error_limit_volts: f64,
    pub passes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdnsimSummary {
    pub total_power_watts: String,
    pub average_drop_volts: String,
    pub worstcase_drop_volts: String,
    pub percentage_drop: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FixtureCHarnessTelemetry {
    pub max_matrix_row_width: Option<usize>,
    pub symbolic_analysis_seconds: Option<f64>,
    pub numeric_factorization_seconds: Option<f64>,
    pub source_current_amps: Option<f64>,
    pub current_balance_amps: Option<f64>,
    pub source_power_watts: Option<f64>,
    pub signed_sink_power_watts: Option<f64>,
    pub resistor_loss_watts: Option<f64>,
    pub power_balance_watts: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FixtureCBenchmarkRow {
    pub method: String,
    pub verdict: String,
    pub median_peak_memory_bytes: Option<u64>,
    pub median_factor_plus_solve_seconds: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FixtureCReportProvenance {
    pub measured_commit_sha: Option<String>,
    pub input_hashes: BTreeMap<String, String>,
    pub tool_identities: BTreeMap<String, String>,
    pub container_identity: Option<String>,
    pub matched_physical_cell_count: Option<usize>,
    pub matched_master_names: BTreeSet<String>,
    pub pdnsim_baseline_summary: Option<PdnsimSummary>,
    pub pdnsim_export_summary: Option<PdnsimSummary>,
    pub export_workaround_csvs_identical: Option<bool>,
    pub harness_telemetry: FixtureCHarnessTelemetry,
    pub benchmark_rows: Vec<FixtureCBenchmarkRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FixtureCReport {
    pub reference: FixtureCReference,
    pub rail_volts: f64,
    pub grid_minimum_volts: f64,
    pub grid_drop_volts: f64,
    pub instance_minimum_volts: f64,
    pub boundary_minimum_volts: f64,
    pub reference_drop_volts: f64,
    pub absolute_gate_error_volts: f64,
    pub percentage_gate_error: f64,
    pub voltage_tolerance_volts: f64,
    pub gate_passes: bool,
    pub matched_row_count: usize,
    pub join_miss_count: usize,
    pub differences: DifferenceStatistics,
    pub top_differences: Vec<InstanceVoltageDifference>,
    pub current_power_check: CurrentPowerCheck,
    pub negative_current_count: usize,
    pub solved_voltage_above_rail_count: usize,
    pub maximum_voltage_above_rail_volts: f64,
    pub grid_node_count: usize,
    pub instance_terminal_node_count: usize,
    pub boundary_pin_node_count: usize,
    pub resistor_count: usize,
    pub sink_count: usize,
    pub fixed_source_count: usize,
    pub unknown_count: usize,
    pub matrix_nonzeros: usize,
    pub signed_current_amps: f64,
    pub absolute_current_amps: f64,
    pub resistance_ohms: Option<NumericRange>,
    pub conductance_siemens: Option<NumericRange>,
    pub max_abs_residual: f64,
    pub componentwise_backward_error: f64,
    pub max_abs_error_estimate: f64,
    pub numerical_validation: NumericalValidation,
    pub assemble_seconds: f64,
    pub factor_seconds: f64,
    pub solve_seconds: f64,
    pub provenance: FixtureCReportProvenance,
}

impl FixtureCReport {
    /// Adds exporter and benchmark facts without changing the binding comparison API.
    pub fn with_provenance(mut self, provenance: FixtureCReportProvenance) -> Self {
        self.provenance = provenance;
        self
    }

    pub fn render_report(&self) -> String {
        let mut output = String::new();
        output.push_str("# PowerScope fixture-C static cross-check\n");
        output.push_str("# measured_commit_sha=");
        output.push_str(
            self.provenance
                .measured_commit_sha
                .as_deref()
                .unwrap_or("NOT_RECORDED"),
        );
        output.push('\n');
        output.push_str("# frozen_reference_sha256=");
        output.push_str(FROZEN_REFERENCE_SHA256);
        output.push('\n');
        render_map(&mut output, "input_hashes", &self.provenance.input_hashes);
        render_map(
            &mut output,
            "tool_identities",
            &self.provenance.tool_identities,
        );
        output.push_str("# container_identity=");
        output.push_str(
            self.provenance
                .container_identity
                .as_deref()
                .unwrap_or("NOT_RECORDED"),
        );
        output.push('\n');
        output.push_str("# operating_point=rail_V:1.8 clock_GHz:1 activity:0.5\n");
        output.push_str("# matched_physical_cells=");
        match self.provenance.matched_physical_cell_count {
            Some(count) => output.push_str(&count.to_string()),
            None => output.push_str("NOT_RECORDED"),
        }
        output.push_str(" masters=");
        if self.provenance.matched_master_names.is_empty() {
            output.push_str("NOT_RECORDED");
        } else {
            output.push_str(
                &self
                    .provenance
                    .matched_master_names
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(","),
            );
        }
        output.push('\n');
        render_pdn_sim_summary(
            &mut output,
            "pdnsim_baseline",
            self.provenance.pdnsim_baseline_summary.as_ref(),
        );
        render_pdn_sim_summary(
            &mut output,
            "pdnsim_export",
            self.provenance.pdnsim_export_summary.as_ref(),
        );
        output.push_str("# export_workaround_csvs_identical=");
        match self.provenance.export_workaround_csvs_identical {
            Some(true) => output.push_str("PASS"),
            Some(false) => output.push_str("FAIL"),
            None => output.push_str("NOT_RECORDED"),
        }
        output.push('\n');

        output.push_str(&format!(
            "# node_counts grid={} instance_terminal={} boundary_pin={} device_counts resistors={} sinks={} fixed_sources={} matrix unknowns={} nonzeros={}\n",
            self.grid_node_count,
            self.instance_terminal_node_count,
            self.boundary_pin_node_count,
            self.resistor_count,
            self.sink_count,
            self.fixed_source_count,
            self.unknown_count,
            self.matrix_nonzeros,
        ));
        output.push_str(&format!(
            "# currents signed_A={:.9e} absolute_A={:.9e} negative_count={} current_interval_A=[{:.9e},{:.9e}] power_interval_W=[{:.9e},{:.9e}] power_interval_overlap={}\n",
            self.signed_current_amps,
            self.absolute_current_amps,
            self.negative_current_count,
            self.current_power_check.current_interval.lower.to_f64(),
            self.current_power_check.current_interval.upper.to_f64(),
            self.current_power_check.power_interval.lower.to_f64(),
            self.current_power_check.power_interval.upper.to_f64(),
            if self.current_power_check.overlaps_displayed_power { "PASS" } else { "FAIL" },
        ));
        output.push_str(&format!(
            "# resistance_ohms={} conductance_siemens={}\n",
            display_numeric_range(self.resistance_ohms),
            display_numeric_range(self.conductance_siemens),
        ));
        output.push_str(&format!(
            "# solve assemble_seconds={:.9e} factor_seconds={:.9e} solve_seconds={:.9e} symbolic_analysis_seconds={} numeric_factorization_seconds={} max_matrix_row_width={}\n",
            self.assemble_seconds,
            self.factor_seconds,
            self.solve_seconds,
            display_option_f64(self.provenance.harness_telemetry.symbolic_analysis_seconds),
            display_option_f64(self.provenance.harness_telemetry.numeric_factorization_seconds),
            display_option_usize(self.provenance.harness_telemetry.max_matrix_row_width),
        ));
        output.push_str(&format!(
            "# numerical residual_A={:.9e} absolute_residual_limit_A={:.9e} componentwise_backward_error={:.9e} componentwise_backward_error_limit={:.9e} remaining_error_V={:.9e} remaining_error_limit_V={:.9e} verdict={} source_current_A={} current_balance_A={} source_power_W={} signed_sink_power_W={} resistor_loss_W={} power_balance_W={}\n",
            self.max_abs_residual,
            self.numerical_validation.absolute_residual_limit_amps,
            self.componentwise_backward_error,
            self.numerical_validation.componentwise_backward_error_limit,
            self.max_abs_error_estimate,
            self.numerical_validation.remaining_error_limit_volts,
            if self.numerical_validation.passes {
                "PASS"
            } else {
                "FAIL"
            },
            display_option_f64(self.provenance.harness_telemetry.source_current_amps),
            display_option_f64(self.provenance.harness_telemetry.current_balance_amps),
            display_option_f64(self.provenance.harness_telemetry.source_power_watts),
            display_option_f64(self.provenance.harness_telemetry.signed_sink_power_watts),
            display_option_f64(self.provenance.harness_telemetry.resistor_loss_watts),
            display_option_f64(self.provenance.harness_telemetry.power_balance_watts),
        ));
        output.push_str(&format!(
            "# voltage_extrema rail_V={:.9e} grid_min_V={:.9e} instance_min_V={:.9e} boundary_min_V={:.9e} above_rail_count={} maximum_above_rail_V={:.9e}\n",
            self.rail_volts,
            self.grid_minimum_volts,
            self.instance_minimum_volts,
            self.boundary_minimum_volts,
            self.solved_voltage_above_rail_count,
            self.maximum_voltage_above_rail_volts,
        ));
        output.push_str(&format!(
            "# per_instance_diagnostics matched_rows={} join_misses={} max_abs_V={:.9e} mean_abs_V={:.9e} rms_abs_V={:.9e} p50_abs_V={:.9e} p90_abs_V={:.9e} p99_abs_V={:.9e} p99.9_abs_V={:.9e}\n",
            self.matched_row_count,
            self.join_miss_count,
            self.differences.maximum_abs_difference_volts,
            self.differences.mean_abs_difference_volts,
            self.differences.rms_abs_difference_volts,
            self.differences.p50_abs_difference_volts,
            self.differences.p90_abs_difference_volts,
            self.differences.p99_abs_difference_volts,
            self.differences.p999_abs_difference_volts,
        ));
        output.push_str("# top_50 rank instance terminal layer x_dbu y_dbu pdnsim_V powerscope_V signed_difference_V absolute_difference_V\n");
        for (index, row) in self.top_differences.iter().enumerate() {
            output.push_str(&format!(
                "{} {} {} {} {} {} {:.9e} {:.9e} {:.9e} {:.9e}\n",
                index + 1,
                row.instance,
                row.terminal,
                row.layer,
                row.x_dbu,
                row.y_dbu,
                row.pdnsim_volts,
                row.droop_volts,
                row.signed_difference_volts,
                row.absolute_difference_volts,
            ));
        }
        render_benchmarks(&mut output, &self.provenance.benchmark_rows);
        output.push_str(&format!(
            "# binding_gate={} reference_drop_V={:.9e} powerscope_drop_V={:.9e} absolute_error_V={:.9e} percentage_error={:.9e} tolerance_V={:.9e}\n",
            if self.gate_passes { "PASS" } else { "FAIL" },
            self.reference_drop_volts,
            self.grid_drop_volts,
            self.absolute_gate_error_volts,
            self.percentage_gate_error,
            self.voltage_tolerance_volts,
        ));
        output.push_str("# shared_extraction_caveat=PDNSim and PowerScope share OpenROAD write_pg_spice extraction; this comparison does not independently validate physical extraction.\n");
        output.push_str("# single_scalar_claim=Only the Node_* worst-drop scalar is gated; per-instance values are diagnostic because the PDNSim CSV is limited to 1 µV resolution and no per-row gate was frozen.\n");
        output.push_str("# day_5_decision=still-required\n");
        output
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixtureCError {
    FrozenReference(String),
    Decimal(String),
    Csv { line: usize, message: String },
    Rail(String),
    PowerInvariant(String),
    Solution(String),
    Join(String),
    Diagnostics(String),
}

impl fmt::Display for FixtureCError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrozenReference(message) => {
                write!(formatter, "frozen fixture-C reference: {message}")
            }
            Self::Decimal(message) => write!(formatter, "exact decimal arithmetic: {message}"),
            Self::Csv { line, message } => write!(formatter, "PDNSim CSV line {line}: {message}"),
            Self::Rail(message) => write!(formatter, "fixture-C fixed-source rail: {message}"),
            Self::PowerInvariant(message) => {
                write!(formatter, "fixture-C power interval: {message}")
            }
            Self::Solution(message) => write!(formatter, "fixture-C solved voltages: {message}"),
            Self::Join(message) => write!(formatter, "fixture-C PDNSim join: {message}"),
            Self::Diagnostics(message) => write!(formatter, "fixture-C diagnostics: {message}"),
        }
    }
}

impl std::error::Error for FixtureCError {}

#[derive(Debug, Clone, PartialEq)]
struct PdnSimCsvRow {
    instance: String,
    terminal: String,
    layer: String,
    x_dbu: u64,
    y_dbu: u64,
    voltage_volts: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct UniformRail {
    volts: f64,
    exact_decimal: Decimal,
}

pub fn compare_fixture_c(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
    pdnsim_csv: &str,
    frozen_reference_text: &str,
) -> Result<FixtureCReport, FixtureCError> {
    compare_fixture_c_with_validator(
        pdn,
        solved,
        pdnsim_csv,
        frozen_reference_text,
        validate_reduced_dc_result,
    )
}

/// Compares fixture C using diagnostics emitted by the monitored binding child.
/// The parent still reconstructs the matrix, residual, and backward error, but
/// it deliberately does not factor the full system a second time.
#[doc(hidden)]
pub fn compare_fixture_c_with_monitored_diagnostics(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
    monitored: ReducedDcMonitoredDiagnostics,
    pdnsim_csv: &str,
    frozen_reference_text: &str,
) -> Result<FixtureCReport, FixtureCError> {
    compare_fixture_c_with_validator(
        pdn,
        solved,
        pdnsim_csv,
        frozen_reference_text,
        |pdn, solved| validate_reduced_dc_result_with_monitored_diagnostics(pdn, solved, monitored),
    )
}

fn compare_fixture_c_with_validator(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
    pdnsim_csv: &str,
    frozen_reference_text: &str,
    validate_numerics: impl FnOnce(
        &StaticPdn,
        &ReducedDcResult,
    ) -> Result<ReducedDcNumericalValidation, ReducedDcError>,
) -> Result<FixtureCReport, FixtureCError> {
    let reference = parse_frozen_fixture_c_reference(frozen_reference_text)?;
    validate_solved_voltages(pdn, solved)?;
    let rail = uniform_fixed_rail(pdn)?;
    let rail_volts = rail.volts;
    let power_check =
        current_power_check(pdn, rail.exact_decimal, reference.displayed_power_interval)?;
    let dbu_per_micron = pdn.dbu_per_micron().map_err(spice_error)?;
    let csv_rows = parse_pdn_sim_csv(pdnsim_csv, dbu_per_micron)?;
    let differences = join_rows(pdn, solved, csv_rows)?;
    let absolute_differences = differences
        .iter()
        .map(|row| row.absolute_difference_volts)
        .collect::<Vec<_>>();
    let difference_statistics = difference_statistics(&absolute_differences)?;
    let reduced_numerical_validation = validate_numerics(pdn, solved).map_err(reduced_dc_error)?;

    let grid_minimum_volts = class_minimum(pdn, solved, "Node_", "grid Node_*")?;
    let instance_minimum_volts = class_minimum(pdn, solved, "ITermNode_", "instance terminal")?;
    let boundary_minimum_volts = class_minimum(pdn, solved, "BPinNode_", "boundary pin")?;
    let grid_drop_volts = rail_volts - grid_minimum_volts;
    if !grid_drop_volts.is_finite() {
        return Err(FixtureCError::Solution(
            "grid worst-drop calculation is non-finite".to_owned(),
        ));
    }

    let reference_drop_volts = reference.worstcase_drop_volts.to_f64();
    let voltage_tolerance_volts = reference.voltage_tolerance_volts.to_f64();
    if !reference_drop_volts.is_finite() || !voltage_tolerance_volts.is_finite() {
        return Err(FixtureCError::FrozenReference(
            "exact frozen gate values do not convert to finite raw voltages".to_owned(),
        ));
    }
    let absolute_gate_error_volts = (grid_drop_volts - reference_drop_volts).abs();
    if !absolute_gate_error_volts.is_finite() {
        return Err(FixtureCError::Solution(
            "binding gate absolute error is non-finite".to_owned(),
        ));
    }
    let gate_passes = scalar_gate_passes(
        grid_drop_volts,
        reference_drop_volts,
        voltage_tolerance_volts,
    );
    let percentage_gate_error = (absolute_gate_error_volts / reference_drop_volts) * 100.0;
    if !percentage_gate_error.is_finite() {
        return Err(FixtureCError::Solution(
            "binding gate percentage error is non-finite".to_owned(),
        ));
    }

    let mut solved_voltage_above_rail_count = 0usize;
    let mut maximum_voltage_above_rail_volts = 0.0_f64;
    for voltage in &solved.voltages {
        let above = *voltage - rail_volts;
        if above > 0.0 {
            solved_voltage_above_rail_count = solved_voltage_above_rail_count
                .checked_add(1)
                .ok_or_else(|| {
                    FixtureCError::Solution("above-rail voltage count overflowed".to_owned())
                })?;
            maximum_voltage_above_rail_volts = maximum_voltage_above_rail_volts.max(above);
        }
    }

    Ok(FixtureCReport {
        reference,
        rail_volts,
        grid_minimum_volts,
        grid_drop_volts,
        instance_minimum_volts,
        boundary_minimum_volts,
        reference_drop_volts,
        absolute_gate_error_volts,
        percentage_gate_error,
        voltage_tolerance_volts,
        gate_passes,
        matched_row_count: differences.len(),
        join_miss_count: 0,
        differences: difference_statistics,
        top_differences: top_differences(differences),
        current_power_check: power_check,
        negative_current_count: pdn
            .sinks
            .iter()
            .filter(|sink| sink.current_amps < 0.0)
            .count(),
        solved_voltage_above_rail_count,
        maximum_voltage_above_rail_volts,
        grid_node_count: pdn.statistics.grid_node_count,
        instance_terminal_node_count: pdn.statistics.instance_terminal_node_count,
        boundary_pin_node_count: pdn.statistics.boundary_pin_node_count,
        resistor_count: pdn.resistors.len(),
        sink_count: pdn.sinks.len(),
        fixed_source_count: pdn.fixed_voltages.len(),
        unknown_count: solved.unknowns,
        matrix_nonzeros: solved.matrix_nonzeros,
        signed_current_amps: pdn.statistics.signed_current_sum_amps,
        absolute_current_amps: pdn.statistics.absolute_current_sum_amps,
        resistance_ohms: pdn.statistics.resistance_ohms,
        conductance_siemens: pdn.statistics.conductance_siemens,
        max_abs_residual: reduced_numerical_validation.max_abs_residual,
        componentwise_backward_error: reduced_numerical_validation.componentwise_backward_error,
        max_abs_error_estimate: reduced_numerical_validation.max_abs_error_estimate,
        numerical_validation: NumericalValidation {
            componentwise_backward_error_limit: reduced_numerical_validation.componentwise_limit,
            absolute_residual_limit_amps: reduced_numerical_validation.absolute_residual_limit,
            remaining_error_limit_volts: reduced_numerical_validation.remaining_error_limit_volts,
            passes: true,
        },
        assemble_seconds: solved.assemble_seconds,
        factor_seconds: solved.factor_seconds,
        solve_seconds: solved.solve_seconds,
        provenance: FixtureCReportProvenance::default(),
    })
}

fn parse_frozen_fixture_c_reference(text: &str) -> Result<FixtureCReference, FixtureCError> {
    const C_KEYS: [&str; 4] = [
        "total_power_W",
        "worstcase_IR_V",
        "average_IR_V",
        "percentage_drop",
    ];
    const FROZEN_HEADER: &str =
        "# FROZEN 2026-08-20. Produced by ngspice 47 from the frozen netlists.";

    if !text.lines().any(|line| line == FROZEN_HEADER) {
        return Err(FixtureCError::FrozenReference(
            "does not contain the exact frozen header".to_owned(),
        ));
    }

    let mut values = BTreeMap::new();
    for (index, raw_line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.first() != Some(&"C") {
            continue;
        }
        if fields.len() != 3 {
            return Err(FixtureCError::FrozenReference(format!(
                "fixture C row must have exactly three fields at line {line_number}"
            )));
        }
        let key = fields[1];
        if !C_KEYS.contains(&key) {
            return Err(FixtureCError::FrozenReference(format!(
                "unknown fixture C key `{key}` at line {line_number}"
            )));
        }
        let value = Decimal::from_token(fields[2]).map_err(|error| {
            FixtureCError::FrozenReference(format!(
                "invalid exact decimal for fixture C `{key}` at line {line_number}: {error}"
            ))
        })?;
        if values.insert(key, value).is_some() {
            return Err(FixtureCError::FrozenReference(format!(
                "duplicate fixture C key `{key}` at line {line_number}"
            )));
        }
    }

    let actual_keys = values.keys().copied().collect::<BTreeSet<_>>();
    let expected_keys = C_KEYS.into_iter().collect::<BTreeSet<_>>();
    if actual_keys != expected_keys {
        return Err(FixtureCError::FrozenReference(format!(
            "fixture C key coverage does not match the frozen reference: expected {expected_keys:?}, got {actual_keys:?}"
        )));
    }

    let total_power_watts = required_reference_value(&values, "total_power_W")?;
    let worstcase_drop_volts = required_reference_value(&values, "worstcase_IR_V")?;
    let average_drop_volts = required_reference_value(&values, "average_IR_V")?;
    let percentage_drop = required_reference_value(&values, "percentage_drop")?;
    require_decimal_value("total_power_W", total_power_watts, "0.536")?;
    require_decimal_value("worstcase_IR_V", worstcase_drop_volts, "0.00120")?;
    require_decimal_value("average_IR_V", average_drop_volts, "0.0000882")?;
    require_decimal_value("percentage_drop", percentage_drop, "0.07")?;

    if text != FROZEN_REFERENCE_TEXT {
        return Err(FixtureCError::FrozenReference(
            "does not match the complete frozen hash-checked reference text".to_owned(),
        ));
    }

    let displayed_half_unit = total_power_watts
        .half_unit_in_last_place()
        .map_err(spice_error)?;
    let displayed_power_interval = HalfOpenDecimalInterval {
        lower: total_power_watts
            .checked_sub(displayed_half_unit)
            .map_err(spice_error)?,
        upper: total_power_watts
            .checked_add(displayed_half_unit)
            .map_err(spice_error)?,
    };
    let voltage_tolerance_volts = exact_multiply(worstcase_drop_volts, TWO_PERCENT)?;
    require_decimal_value("derived 2% tolerance", voltage_tolerance_volts, "0.000024")?;

    Ok(FixtureCReference {
        total_power_watts,
        worstcase_drop_volts,
        average_drop_volts,
        percentage_drop,
        displayed_power_interval,
        voltage_tolerance_volts,
    })
}

fn required_reference_value(
    values: &BTreeMap<&str, Decimal>,
    key: &str,
) -> Result<Decimal, FixtureCError> {
    values.get(key).copied().ok_or_else(|| {
        FixtureCError::FrozenReference(format!(
            "missing fixture C key `{key}` after coverage check"
        ))
    })
}

fn require_decimal_value(name: &str, actual: Decimal, expected: &str) -> Result<(), FixtureCError> {
    let expected = Decimal::from_token(expected).map_err(spice_error)?;
    if compare_decimal(actual, expected)? == Ordering::Equal {
        Ok(())
    } else {
        Err(FixtureCError::FrozenReference(format!(
            "fixture C `{name}` must equal the frozen exact value {expected:?}, got {actual:?}"
        )))
    }
}

fn exact_multiply(left: Decimal, right: Decimal) -> Result<Decimal, FixtureCError> {
    let mantissa = left.mantissa.checked_mul(right.mantissa).ok_or_else(|| {
        FixtureCError::Decimal("decimal mantissa multiplication overflowed".to_owned())
    })?;
    let exponent = left.exponent.checked_add(right.exponent).ok_or_else(|| {
        FixtureCError::Decimal("decimal exponent multiplication overflowed".to_owned())
    })?;
    Ok(Decimal { mantissa, exponent })
}

fn compare_decimal(left: Decimal, right: Decimal) -> Result<Ordering, FixtureCError> {
    Ok(left
        .checked_sub(right)
        .map_err(spice_error)?
        .mantissa
        .cmp(&0))
}

fn closed_intersects_half_open(
    closed: DecimalInterval,
    half_open: HalfOpenDecimalInterval,
) -> Result<bool, FixtureCError> {
    let reaches_closed_lower = compare_decimal(closed.upper, half_open.lower)? != Ordering::Less;
    let begins_before_open_upper =
        compare_decimal(closed.lower, half_open.upper)? == Ordering::Less;
    Ok(reaches_closed_lower && begins_before_open_upper)
}

fn uniform_fixed_rail(pdn: &StaticPdn) -> Result<UniformRail, FixtureCError> {
    let first = pdn.fixed_voltages.first().ok_or_else(|| {
        FixtureCError::Rail("requires at least one parsed fixed-voltage source".to_owned())
    })?;
    if !first.volts.is_finite() {
        return Err(FixtureCError::Rail(
            "fixed-source voltage must be finite".to_owned(),
        ));
    }
    for source in &pdn.fixed_voltages {
        if !source.volts.is_finite() {
            return Err(FixtureCError::Rail(format!(
                "fixed-source {} voltage must be finite",
                source.name
            )));
        }
        if compare_decimal(source.voltage_decimal, FROZEN_RAIL)? != Ordering::Equal {
            return Err(FixtureCError::Rail(format!(
                "all fixed-source voltages must equal exact decimal 1.8 V; {} has token {}",
                source.name, source.voltage_token
            )));
        }
    }
    Ok(UniformRail {
        volts: first.volts,
        exact_decimal: first.voltage_decimal,
    })
}

fn current_power_check(
    pdn: &StaticPdn,
    rail: Decimal,
    displayed_power_interval: HalfOpenDecimalInterval,
) -> Result<CurrentPowerCheck, FixtureCError> {
    if compare_decimal(pdn.statistics.signed_current_sum_decimal, Decimal::ZERO)?
        != Ordering::Greater
    {
        return Err(FixtureCError::PowerInvariant(
            "signed emitted-current total must be positive".to_owned(),
        ));
    }
    let current_interval = pdn.current_interval().map_err(spice_error)?;
    let power_interval = DecimalInterval {
        lower: exact_multiply(current_interval.lower, rail)?,
        upper: exact_multiply(current_interval.upper, rail)?,
    };
    let overlaps_displayed_power =
        closed_intersects_half_open(power_interval, displayed_power_interval)?;
    if !overlaps_displayed_power {
        return Err(FixtureCError::PowerInvariant(format!(
            "closed exported power interval [{:?}, {:?}] does not overlap displayed half-open interval [{:?}, {:?})",
            power_interval.lower,
            power_interval.upper,
            displayed_power_interval.lower,
            displayed_power_interval.upper,
        )));
    }
    Ok(CurrentPowerCheck {
        current_interval,
        power_interval,
        displayed_power_interval,
        overlaps_displayed_power,
    })
}

fn parse_pdn_sim_csv(text: &str, dbu_per_micron: u32) -> Result<Vec<PdnSimCsvRow>, FixtureCError> {
    let mut lines = text.lines();
    let header = lines.next().ok_or_else(|| FixtureCError::Csv {
        line: 1,
        message: "missing exact six-column header".to_owned(),
    })?;
    if header != PDNSIM_CSV_HEADER {
        return Err(FixtureCError::Csv {
            line: 1,
            message: format!("header must be exactly `{PDNSIM_CSV_HEADER}`"),
        });
    }

    let mut rows = Vec::new();
    let mut instance_rows = BTreeSet::new();
    for (offset, line) in lines.enumerate() {
        let line_number = offset + 2;
        let fields = line.split(',').collect::<Vec<_>>();
        if fields.len() != 6 {
            return Err(FixtureCError::Csv {
                line: line_number,
                message: "row must have exactly six columns".to_owned(),
            });
        }
        let instance = required_csv_text(fields[0], line_number, "instance")?;
        let terminal = required_csv_text(fields[1], line_number, "terminal")?;
        let layer = required_csv_layer(fields[2], line_number)?;
        let x_dbu = parse_decimal_coordinate(fields[3], dbu_per_micron, line_number, "X location")?;
        let y_dbu = parse_decimal_coordinate(fields[4], dbu_per_micron, line_number, "Y location")?;
        let voltage_volts = fields[5]
            .parse::<f64>()
            .map_err(|error| FixtureCError::Csv {
                line: line_number,
                message: format!("invalid voltage `{}`: {error}", fields[5]),
            })?;
        if !voltage_volts.is_finite() {
            return Err(FixtureCError::Csv {
                line: line_number,
                message: "non-finite voltage".to_owned(),
            });
        }
        if !instance_rows.insert((instance.clone(), terminal.clone())) {
            return Err(FixtureCError::Csv {
                line: line_number,
                message: format!("duplicate instance row `{instance}` / `{terminal}`"),
            });
        }
        rows.push(PdnSimCsvRow {
            instance,
            terminal,
            layer,
            x_dbu,
            y_dbu,
            voltage_volts,
        });
    }
    if rows.is_empty() {
        return Err(FixtureCError::Csv {
            line: 1,
            message: "must contain at least one instance voltage row".to_owned(),
        });
    }
    Ok(rows)
}

fn required_csv_text(value: &str, line: usize, label: &str) -> Result<String, FixtureCError> {
    if value.is_empty() {
        Err(FixtureCError::Csv {
            line,
            message: format!("{label} must not be empty"),
        })
    } else {
        Ok(value.to_owned())
    }
}

fn required_csv_layer(value: &str, line: usize) -> Result<String, FixtureCError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(FixtureCError::Csv {
            line,
            message: "layer must be nonempty alphanumeric text".to_owned(),
        });
    }
    Ok(value.to_owned())
}

fn parse_decimal_coordinate(
    token: &str,
    dbu_per_micron: u32,
    line: usize,
    label: &str,
) -> Result<u64, FixtureCError> {
    if token.starts_with('-') || token.starts_with('+') {
        return Err(FixtureCError::Csv {
            line,
            message: format!("{label} must be unsigned"),
        });
    }
    let (whole, fractional) = token.split_once('.').ok_or_else(|| FixtureCError::Csv {
        line,
        message: format!("{label} must have exactly four fractional digits"),
    })?;
    if whole.is_empty()
        || fractional.len() != 4
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fractional.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(FixtureCError::Csv {
            line,
            message: format!("{label} must have exactly four fractional digits"),
        });
    }
    let whole = whole.parse::<u64>().map_err(|error| FixtureCError::Csv {
        line,
        message: format!("{label} whole-micron value is out of range: {error}"),
    })?;
    let fractional = fractional
        .parse::<u64>()
        .map_err(|error| FixtureCError::Csv {
            line,
            message: format!("{label} fractional-micron value is out of range: {error}"),
        })?;
    let ten_thousandths = whole
        .checked_mul(10_000)
        .and_then(|value| value.checked_add(fractional))
        .ok_or_else(|| FixtureCError::Csv {
            line,
            message: format!("{label} decimal coordinate overflowed"),
        })?;
    let scaled = ten_thousandths
        .checked_mul(u64::from(dbu_per_micron))
        .ok_or_else(|| FixtureCError::Csv {
            line,
            message: format!("{label} DBU conversion overflowed"),
        })?;
    let remainder = scaled % 10_000;
    if remainder != 0 {
        return Err(FixtureCError::Csv {
            line,
            message: format!("{label} has nonzero DBU remainder {remainder}"),
        });
    }
    Ok(scaled / 10_000)
}

fn join_rows(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
    rows: Vec<PdnSimCsvRow>,
) -> Result<Vec<InstanceVoltageDifference>, FixtureCError> {
    rows.into_iter()
        .map(|row| {
            let node_name = format!("ITermNode_{}_{}_{}", row.layer, row.x_dbu, row.y_dbu);
            let node = pdn.node_id(&node_name).ok_or_else(|| {
                FixtureCError::Join(format!("missing PowerScope terminal `{node_name}`"))
            })?;
            let droop_volts = *solved.voltages.get(node).ok_or_else(|| {
                FixtureCError::Solution(format!(
                    "missing solved voltage for terminal `{node_name}`"
                ))
            })?;
            let signed_difference_volts = droop_volts - row.voltage_volts;
            let absolute_difference_volts = signed_difference_volts.abs();
            if !signed_difference_volts.is_finite() || !absolute_difference_volts.is_finite() {
                return Err(FixtureCError::Solution(format!(
                    "non-finite comparison difference for terminal `{node_name}`"
                )));
            }
            Ok(InstanceVoltageDifference {
                instance: row.instance,
                terminal: row.terminal,
                layer: row.layer,
                x_dbu: row.x_dbu,
                y_dbu: row.y_dbu,
                pdnsim_volts: row.voltage_volts,
                droop_volts,
                signed_difference_volts,
                absolute_difference_volts,
            })
        })
        .collect()
}

fn validate_solved_voltages(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
) -> Result<(), FixtureCError> {
    if solved.voltages.len() != pdn.node_names.len() {
        return Err(FixtureCError::Solution(format!(
            "has {} entries for {} parsed PDN nodes",
            solved.voltages.len(),
            pdn.node_names.len(),
        )));
    }
    for (node, voltage) in solved.voltages.iter().enumerate() {
        if !voltage.is_finite() {
            return Err(FixtureCError::Solution(format!(
                "node `{}` is non-finite ({voltage})",
                pdn.node_names[node]
            )));
        }
    }
    Ok(())
}

fn class_minimum(
    pdn: &StaticPdn,
    solved: &ReducedDcResult,
    prefix: &str,
    label: &str,
) -> Result<f64, FixtureCError> {
    pdn.node_names
        .iter()
        .enumerate()
        .filter(|(_, name)| name.starts_with(prefix))
        .map(|(node, _)| solved.voltages[node])
        .min_by(f64::total_cmp)
        .ok_or_else(|| FixtureCError::Solution(format!("has no {label} nodes")))
}

fn difference_statistics(values: &[f64]) -> Result<DifferenceStatistics, FixtureCError> {
    if values.is_empty() {
        return Err(FixtureCError::Diagnostics(
            "cannot calculate percentiles from an empty difference set".to_owned(),
        ));
    }
    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(FixtureCError::Diagnostics(
            "absolute differences must be finite and nonnegative".to_owned(),
        ));
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let sum = sorted.iter().sum::<f64>();
    let square_sum = sorted.iter().map(|value| value * value).sum::<f64>();
    let count = sorted.len() as f64;
    let mean_abs_difference_volts = sum / count;
    let rms_abs_difference_volts = (square_sum / count).sqrt();
    if !mean_abs_difference_volts.is_finite() || !rms_abs_difference_volts.is_finite() {
        return Err(FixtureCError::Diagnostics(
            "difference mean or RMS is non-finite".to_owned(),
        ));
    }
    Ok(DifferenceStatistics {
        maximum_abs_difference_volts: *sorted.last().expect("checked nonempty"),
        mean_abs_difference_volts,
        rms_abs_difference_volts,
        p50_abs_difference_volts: nearest_rank(&sorted, 1, 2),
        p90_abs_difference_volts: nearest_rank(&sorted, 9, 10),
        p99_abs_difference_volts: nearest_rank(&sorted, 99, 100),
        p999_abs_difference_volts: nearest_rank(&sorted, 999, 1_000),
    })
}

fn nearest_rank(sorted: &[f64], numerator: usize, denominator: usize) -> f64 {
    debug_assert!(!sorted.is_empty());
    let scaled = sorted
        .len()
        .checked_mul(numerator)
        .expect("fixture-C percentile rank cannot overflow usize");
    let rank = scaled
        .checked_add(denominator - 1)
        .expect("fixture-C percentile rank cannot overflow usize")
        / denominator;
    sorted[rank - 1]
}

fn top_differences(mut rows: Vec<InstanceVoltageDifference>) -> Vec<InstanceVoltageDifference> {
    rows.sort_by(|left, right| {
        right
            .absolute_difference_volts
            .total_cmp(&left.absolute_difference_volts)
            .then_with(|| left.instance.cmp(&right.instance))
            .then_with(|| left.terminal.cmp(&right.terminal))
            .then_with(|| left.layer.cmp(&right.layer))
            .then_with(|| left.x_dbu.cmp(&right.x_dbu))
            .then_with(|| left.y_dbu.cmp(&right.y_dbu))
    });
    rows.truncate(TOP_DIFFERENCE_LIMIT);
    rows
}

fn scalar_gate_passes(
    measured_drop_volts: f64,
    reference_drop_volts: f64,
    derived_tolerance_volts: f64,
) -> bool {
    (measured_drop_volts - reference_drop_volts).abs() <= derived_tolerance_volts
}

fn spice_error(error: SpiceError) -> FixtureCError {
    FixtureCError::Decimal(error.to_string())
}

fn reduced_dc_error(error: ReducedDcError) -> FixtureCError {
    FixtureCError::Solution(format!(
        "reconstructed reduced result failed validation: {error}"
    ))
}

fn render_map(output: &mut String, label: &str, values: &BTreeMap<String, String>) {
    if values.is_empty() {
        output.push_str(&format!("# {label}=NOT_RECORDED\n"));
        return;
    }
    for (key, value) in values {
        output.push_str(&format!("# {label}.{key}={value}\n"));
    }
}

fn render_pdn_sim_summary(output: &mut String, label: &str, summary: Option<&PdnsimSummary>) {
    match summary {
        Some(summary) => output.push_str(&format!(
            "# {label} total_power_W={} average_drop_V={} worstcase_drop_V={} percentage_drop={}\n",
            summary.total_power_watts,
            summary.average_drop_volts,
            summary.worstcase_drop_volts,
            summary.percentage_drop,
        )),
        None => output.push_str(&format!("# {label}=NOT_RECORDED\n")),
    }
}

fn render_benchmarks(output: &mut String, rows: &[FixtureCBenchmarkRow]) {
    output.push_str("# benchmark_table method verdict median_peak_memory_bytes median_factor_plus_solve_seconds\n");
    if rows.is_empty() {
        output.push_str("# benchmark_table=NOT_RECORDED\n");
        return;
    }
    let mut rows = rows.to_vec();
    rows.sort_by(|left, right| left.method.cmp(&right.method));
    for row in rows {
        output.push_str(&format!(
            "{} {} {} {}\n",
            row.method,
            row.verdict,
            row.median_peak_memory_bytes
                .map(|value| value.to_string())
                .unwrap_or_else(|| "NOT_RECORDED".to_owned()),
            display_option_f64(row.median_factor_plus_solve_seconds),
        ));
    }
}

fn display_option_f64(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.9e}"))
        .unwrap_or_else(|| "NOT_RECORDED".to_owned())
}

fn display_option_usize(value: Option<usize>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "NOT_RECORDED".to_owned())
}

fn display_numeric_range(range: Option<NumericRange>) -> String {
    range
        .map(|range| format!("[{:.9e},{:.9e}]", range.minimum, range.maximum))
        .unwrap_or_else(|| "NOT_RECORDED".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::openroad_spice::{parse_openroad_spice, Decimal, DecimalInterval, StaticPdn};
    use crate::reduced_dc::{
        binding_factorization_call_count_for_test, reset_binding_factorization_call_count_for_test,
        solve_reduced_dc, solve_reduced_dc_with_telemetry, ReducedDcMonitoredDiagnostics,
        ReducedDcResult, ReducedFactorization,
    };
    use sha2::{Digest, Sha256};

    const REFERENCE: &str = include_str!("../fixtures/gate-reference.txt");
    const CSV: &str = include_str!("../tests/fixtures/pdnsim_small.csv");

    fn decimal(token: &str) -> Decimal {
        Decimal::from_token(token).expect("hand-written exact decimal")
    }

    fn assert_decimal_value(actual: Decimal, expected: &str) {
        assert_eq!(
            compare_decimal(actual, decimal(expected)).unwrap(),
            std::cmp::Ordering::Equal
        );
    }

    fn pdn_with_dbu(dbu_per_micron: u32) -> StaticPdn {
        let dbu = u64::from(dbu_per_micron);
        let first_x = dbu / 10;
        let first_y = dbu / 5;
        let second_x = (dbu * 3) / 10;
        let second_y = (dbu * 2) / 5;
        let source = format!(
            "Rgrid_a Node_met5_0_0 ITermNode_met4_{first_x}_{first_y} R=1e-6\n\
             Rgrid_b Node_met5_1_0 ITermNode_met4_{second_x}_{second_y} R=1e-6\n\
             Rmesh Node_met5_0_0 Node_met5_1_0 R=1e-6\n\
             Rsource Node_met5_0_0 BPinNode_met5_0_0 R=4.029550033579584e-03\n\
             Iload ITermNode_met4_{first_x}_{first_y} 0 DC 2.978e-01\n\
             Vstrap BPinNode_met5_0_0 0 DC 1.8\n\
             .END\n"
        );
        let mut pdn = parse_openroad_spice(&source).expect("small fixture parses");
        pdn.attach_dbu_per_micron(dbu_per_micron)
            .expect("OpenDB provenance attaches once");
        pdn
    }

    fn result_for(pdn: &StaticPdn) -> ReducedDcResult {
        solve_reduced_dc(pdn, ReducedFactorization::Cholesky)
            .expect("the compact fixture's reduced solve succeeds")
    }

    fn placeholder_result_for(pdn: &StaticPdn) -> ReducedDcResult {
        ReducedDcResult {
            voltages: vec![1.8; pdn.node_names.len()],
            unknowns: 0,
            matrix_nonzeros: 0,
            max_abs_residual: 0.0,
            componentwise_backward_error: 0.0,
            max_abs_error_estimate: 0.0,
            assemble_seconds: 0.0,
            factor_seconds: 0.0,
            solve_seconds: 0.0,
        }
    }

    fn compare_with_drop(dbu_per_micron: u32) -> FixtureCReport {
        let pdn = pdn_with_dbu(dbu_per_micron);
        compare_fixture_c(&pdn, &result_for(&pdn), CSV, REFERENCE)
            .expect("the compact fixture compares")
    }

    #[test]
    fn parses_only_the_complete_frozen_reference_and_derives_exact_bounds() {
        let reference =
            parse_frozen_fixture_c_reference(REFERENCE).expect("frozen reference parses");

        assert_eq!(
            format!("{:x}", Sha256::digest(REFERENCE.as_bytes())),
            FROZEN_REFERENCE_SHA256
        );
        assert_decimal_value(reference.total_power_watts, "0.536");
        assert_decimal_value(reference.worstcase_drop_volts, "0.00120");
        assert_decimal_value(reference.voltage_tolerance_volts, "0.000024");
        assert_eq!(
            reference.displayed_power_interval,
            HalfOpenDecimalInterval {
                lower: decimal("0.5355"),
                upper: decimal("0.5365"),
            }
        );
    }

    #[test]
    fn frozen_reference_rejects_duplicate_missing_and_replacement_c_rows() {
        let duplicate = format!("{REFERENCE}\nC worstcase_IR_V 1.20e-03\n");
        let duplicate_error = parse_frozen_fixture_c_reference(&duplicate).unwrap_err();
        assert!(format!("{duplicate_error}").contains("duplicate fixture C key"));

        let missing = REFERENCE
            .lines()
            .filter(|line| !line.starts_with("C total_power_W"))
            .collect::<Vec<_>>()
            .join("\n");
        let missing_error = parse_frozen_fixture_c_reference(&missing).unwrap_err();
        assert!(format!("{missing_error}").contains("fixture C key coverage"));

        let replacement = REFERENCE.replacen(
            "C worstcase_IR_V    1.20e-03",
            "C worstcase_IR_V    1.19e-03",
            1,
        );
        let replacement_error = parse_frozen_fixture_c_reference(&replacement).unwrap_err();
        assert!(format!("{replacement_error}").contains("worstcase_IR_V"));
    }

    #[test]
    fn closed_exported_power_interval_uses_a_half_open_displayed_interval() {
        let displayed = HalfOpenDecimalInterval {
            lower: decimal("0.5355"),
            upper: decimal("0.5365"),
        };

        assert!(closed_intersects_half_open(
            DecimalInterval {
                lower: decimal("0.5356"),
                upper: decimal("0.5358"),
            },
            displayed,
        )
        .unwrap());
        assert!(closed_intersects_half_open(
            DecimalInterval {
                lower: decimal("0.5300"),
                upper: decimal("0.5355"),
            },
            displayed,
        )
        .unwrap());
        assert!(!closed_intersects_half_open(
            DecimalInterval {
                lower: decimal("0.5365"),
                upper: decimal("0.5370"),
            },
            displayed,
        )
        .unwrap());
        assert!(!closed_intersects_half_open(
            DecimalInterval {
                lower: decimal("0.5350"),
                upper: decimal("0.5354"),
            },
            displayed,
        )
        .unwrap());
        assert!(!closed_intersects_half_open(
            DecimalInterval {
                lower: decimal("0.5366"),
                upper: decimal("0.5370"),
            },
            displayed,
        )
        .unwrap());
    }

    #[test]
    fn emitted_current_rounding_interval_is_scaled_exactly_before_the_power_check() {
        let pdn = pdn_with_dbu(1_000);
        let reference = parse_frozen_fixture_c_reference(REFERENCE).unwrap();
        let check = current_power_check(&pdn, decimal("1.8"), reference.displayed_power_interval)
            .expect("the compact positive current overlaps the displayed power interval");

        assert_decimal_value(check.current_interval.lower, "0.29775");
        assert_decimal_value(check.current_interval.upper, "0.29785");
        assert_decimal_value(check.power_interval.lower, "0.53595");
        assert_decimal_value(check.power_interval.upper, "0.53613");
        assert!(check.overlaps_displayed_power);
    }

    #[test]
    fn parsed_current_rail_scaled_interval_keeps_lower_closed_and_upper_open() {
        let pdn = pdn_with_dbu(1_000);
        let rail = decimal("1.8");

        let lower_boundary = current_power_check(
            &pdn,
            rail,
            HalfOpenDecimalInterval {
                lower: decimal("0.53613"),
                upper: decimal("0.53614"),
            },
        )
        .expect("the exported closed upper boundary touches the displayed included lower boundary");
        assert_decimal_value(lower_boundary.power_interval.lower, "0.53595");
        assert_decimal_value(lower_boundary.power_interval.upper, "0.53613");

        let upper_boundary = current_power_check(
            &pdn,
            rail,
            HalfOpenDecimalInterval {
                lower: decimal("0.5355"),
                upper: decimal("0.53595"),
            },
        )
        .expect_err("a power interval touching only the excluded upper boundary must miss");
        assert!(format!("{upper_boundary}").contains("does not overlap"));

        let miss = current_power_check(
            &pdn,
            rail,
            HalfOpenDecimalInterval {
                lower: decimal("0.53614"),
                upper: decimal("0.5370"),
            },
        )
        .expect_err("a power interval above the parsed, rail-scaled interval must miss");
        assert!(format!("{miss}").contains("does not overlap"));
    }

    #[test]
    fn positive_grounded_current_consumes_power_and_negative_current_reduces_the_signed_sum() {
        let source = "Rgrid Node_met5_0_0 ITermNode_met4_100_200 R=1\n\
                      Rsource Node_met5_0_0 BPinNode_met5_0_0 R=1\n\
                      Ipositive ITermNode_met4_100_200 0 DC 3.000e-01\n\
                      Inegative ITermNode_met4_100_200 0 DC -2.000e-03\n\
                      Vstrap BPinNode_met5_0_0 0 DC 1.8\n\
                      .END\n";
        let pdn = parse_openroad_spice(source).unwrap();
        let interval = pdn.current_interval().unwrap();

        assert_decimal_value(pdn.statistics.signed_current_sum_decimal, "0.298");
        assert!(compare_decimal(interval.lower, Decimal::ZERO)
            .unwrap()
            .is_gt());
        assert!(
            compare_decimal(interval.upper, pdn.statistics.signed_current_sum_decimal)
                .unwrap()
                .is_gt()
        );
    }

    #[test]
    fn csv_header_coordinates_and_joins_use_open_db_provenance_at_1000_and_2000_dbu() {
        let report_1000 = compare_with_drop(1_000);
        assert_eq!(report_1000.matched_row_count, 2);
        assert_eq!(report_1000.join_miss_count, 0);
        assert!(report_1000.signed_current_amps > 0.0);
        assert!(report_1000.current_power_check.overlaps_displayed_power);
        assert!(report_1000
            .top_differences
            .iter()
            .any(|row| row.x_dbu == 100 && row.y_dbu == 200));
        assert!(report_1000
            .top_differences
            .iter()
            .any(|row| row.x_dbu == 300 && row.y_dbu == 400));

        let report_2000 = compare_with_drop(2_000);
        assert_eq!(report_2000.matched_row_count, 2);
        assert_eq!(report_2000.join_miss_count, 0);
        assert!(report_2000
            .top_differences
            .iter()
            .any(|row| row.x_dbu == 200 && row.y_dbu == 400));
        assert!(report_2000
            .top_differences
            .iter()
            .any(|row| row.x_dbu == 600 && row.y_dbu == 800));
    }

    #[test]
    fn csv_rows_sharing_one_coordinate_join_separately_at_one_microvolt_resolution() {
        let pdn = pdn_with_dbu(1_000);
        let solved = result_for(&pdn);
        let csv = "Instance,Terminal,Layer,X location,Y location,Voltage\n\
CELL_A,VPWR,met4,0.1000,0.2000,1.799001\n\
CELL_B,VPWR,met4,0.1000,0.2000,1.799000\n";

        let parsed =
            parse_pdn_sim_csv(csv, 1_000).expect("distinct instance rows may share a node");
        assert_eq!(parsed.len(), 2);
        assert_eq!((parsed[0].x_dbu, parsed[0].y_dbu), (100, 200));
        assert_eq!((parsed[1].x_dbu, parsed[1].y_dbu), (100, 200));

        let report = compare_fixture_c(&pdn, &solved, csv, REFERENCE)
            .expect("both diagnostic rows join the same solved node");
        assert_eq!(report.matched_row_count, 2);
        assert_eq!(report.join_miss_count, 0);
        assert_eq!(report.top_differences.len(), 2);

        let row_a = report
            .top_differences
            .iter()
            .find(|row| row.instance == "CELL_A")
            .expect("CELL_A remains a separate diagnostic record");
        let row_b = report
            .top_differences
            .iter()
            .find(|row| row.instance == "CELL_B")
            .expect("CELL_B remains a separate diagnostic record");
        assert_eq!(row_a.droop_volts, row_b.droop_volts);
        assert!((row_a.pdnsim_volts - row_b.pdnsim_volts - 1e-6).abs() < 1e-12);
    }

    #[test]
    fn csv_rejects_any_header_coordinate_or_voltage_that_cannot_be_joined_exactly() {
        let pdn = pdn_with_dbu(1_000);
        let solved = result_for(&pdn);

        for (label, csv, expected) in [
            (
                "wrong header",
                CSV.replacen("Instance", "Cell", 1),
                "header",
            ),
            ("short row", CSV.replacen(",1.799001", "", 1), "six columns"),
            (
                "malformed precision",
                CSV.replacen("0.1000", "0.100", 1),
                "four fractional",
            ),
            (
                "negative coordinate",
                CSV.replacen("0.1000", "-0.1000", 1),
                "unsigned",
            ),
            (
                "nonfinite voltage",
                CSV.replacen("1.799001", "NaN", 1),
                "non-finite voltage",
            ),
            (
                "missing terminal join",
                CSV.replacen("0.1000", "0.5000", 1),
                "missing PowerScope terminal",
            ),
        ] {
            let error = compare_fixture_c(&pdn, &solved, &csv, REFERENCE).unwrap_err();
            assert!(format!("{error}").contains(expected), "{label}: {error}");
        }

        let duplicate = format!("{CSV}CELL_A,VPWR,met4,0.1000,0.2000,1.799001\n");
        let error = compare_fixture_c(&pdn, &solved, &duplicate, REFERENCE).unwrap_err();
        assert!(
            format!("{error}").contains("duplicate instance row"),
            "{error}"
        );
    }

    #[test]
    fn csv_coordinate_conversion_rejects_a_nonzero_dbu_remainder_and_accepts_zero() {
        let remainder = parse_pdn_sim_csv(
            "Instance,Terminal,Layer,X location,Y location,Voltage\nCELL,VPWR,met4,0.0001,0.0000,1.8\n",
            1_500,
        )
        .unwrap_err();
        assert!(format!("{remainder}").contains("DBU remainder"));

        let zero = parse_pdn_sim_csv(
            "Instance,Terminal,Layer,X location,Y location,Voltage\nCELL,VPWR,met4,0.0000,0.0000,1.8\n",
            1_000,
        )
        .expect("zero coordinate is valid");
        assert_eq!(zero[0].x_dbu, 0);
        assert_eq!(zero[0].y_dbu, 0);
    }

    #[test]
    fn comparison_uses_only_the_attached_open_db_dbu_provenance() {
        let pdn = parse_openroad_spice(
            "Rgrid_a Node_met5_0_0 ITermNode_met4_100_200 R=1.0\n\
             Rgrid_b Node_met5_1_0 ITermNode_met4_300_400 R=1.0\n\
             Rsource Node_met5_0_0 BPinNode_met5_0_0 R=1.0\n\
             Iload ITermNode_met4_100_200 0 DC 2.978e-01\n\
             Vstrap BPinNode_met5_0_0 0 DC 1.8\n\
             .END\n",
        )
        .unwrap();
        let error =
            compare_fixture_c(&pdn, &placeholder_result_for(&pdn), CSV, REFERENCE).unwrap_err();

        assert!(format!("{error}").contains("DBU-per-micron provenance is missing"));
    }

    #[test]
    fn scalar_gate_uses_the_derived_inclusive_24_microvolt_boundary() {
        let reference = parse_frozen_fixture_c_reference(REFERENCE).unwrap();
        let expected = reference.worstcase_drop_volts.to_f64();
        let tolerance = reference.voltage_tolerance_volts.to_f64();

        assert!(scalar_gate_passes(
            expected + tolerance - 1e-12,
            expected,
            tolerance
        ));
        assert!(scalar_gate_passes(
            expected + tolerance,
            expected,
            tolerance
        ));
        assert!(!scalar_gate_passes(
            expected + tolerance + 1e-12,
            expected,
            tolerance
        ));
    }

    #[test]
    fn comparison_rejects_nonuniform_or_nonfrozen_fixed_source_rails() {
        let nonuniform = "Rgrid Node_met5_0_0 ITermNode_met4_100_200 R=1\n\
                          Rsource Node_met5_0_0 BPinNode_met5_0_0 R=1\n\
                          Iload ITermNode_met4_100_200 0 DC 2.978e-01\n\
                          V1 BPinNode_met5_0_0 0 DC 1.8\n\
                          V2 BPinNode_met5_1_0 0 DC 1.7\n\
                          .END\n";
        let mut pdn = parse_openroad_spice(nonuniform).unwrap();
        pdn.attach_dbu_per_micron(1_000).unwrap();
        let error =
            compare_fixture_c(&pdn, &placeholder_result_for(&pdn), CSV, REFERENCE).unwrap_err();
        assert!(format!("{error}").contains("exact decimal 1.8"));

        let wrong = nonuniform.replacen(
            "V1 BPinNode_met5_0_0 0 DC 1.8",
            "V1 BPinNode_met5_0_0 0 DC 1.7",
            1,
        );
        let mut wrong_pdn = parse_openroad_spice(&wrong).unwrap();
        wrong_pdn.attach_dbu_per_micron(1_000).unwrap();
        let error = compare_fixture_c(
            &wrong_pdn,
            &placeholder_result_for(&wrong_pdn),
            CSV,
            REFERENCE,
        )
        .unwrap_err();
        assert!(format!("{error}").contains("1.8"));
    }

    #[test]
    fn decimal_rail_validation_keeps_exact_source_values_after_f64_rounding() {
        // Break caught: accepting 1.8000000000000001 because it rounds to the
        // same binary f64 as 1.8 would make the exact current-power interval
        // use a substituted rail that was never parsed.
        let exact = parse_openroad_spice(
            "Vmain BPinNode_met5_0_0 0 DC 1.8\n\
             Vother BPinNode_met5_1_0 0 DC 1.80\n\
             .END\n",
        )
        .unwrap();
        assert_eq!(
            uniform_fixed_rail(&exact).unwrap().exact_decimal,
            decimal("1.8")
        );

        let rounded_collision = parse_openroad_spice(
            "Vmain BPinNode_met5_0_0 0 DC 1.8\n\
             Vother BPinNode_met5_1_0 0 DC 1.8000000000000001\n\
             .END\n",
        )
        .unwrap();
        assert_eq!(rounded_collision.fixed_voltages[1].volts, 1.8);
        let error = uniform_fixed_rail(&rounded_collision).unwrap_err();
        assert!(format!("{error}").contains("exact decimal 1.8"), "{error}");
    }

    #[test]
    fn comparison_rejects_a_decimal_rail_that_rounds_to_1_8_as_f64() {
        // Break caught: a single 1.8000000000000001 source must not be
        // accepted simply because its f64 representation is indistinguishable
        // from 1.8.
        let source = "Rgrid_a Node_met5_0_0 ITermNode_met4_100_200 R=1.0\n\
                      Rgrid_b Node_met5_1_0 ITermNode_met4_300_400 R=1.0\n\
                      Rsource Node_met5_0_0 BPinNode_met5_0_0 R=1.0\n\
                      Iload ITermNode_met4_100_200 0 DC 2.978e-01\n\
                      Vstrap BPinNode_met5_0_0 0 DC 1.8000000000000001\n\
                      .END\n";
        let mut pdn = parse_openroad_spice(source).unwrap();
        pdn.attach_dbu_per_micron(1_000).unwrap();
        assert_eq!(pdn.fixed_voltages[0].volts, 1.8);

        let error =
            compare_fixture_c(&pdn, &placeholder_result_for(&pdn), CSV, REFERENCE).unwrap_err();
        assert!(format!("{error}").contains("exact decimal 1.8"), "{error}");
    }

    #[test]
    fn comparison_rejects_nonfinite_reconstructed_numerical_evidence() {
        // Break caught: a benchmark result reconstructed with NaN numerical
        // evidence must fail before it can render a passing scalar gate row.
        let pdn = pdn_with_dbu(1_000);
        let mut solved = result_for(&pdn);
        solved.max_abs_residual = f64::NAN;

        let error = compare_fixture_c(&pdn, &solved, CSV, REFERENCE).unwrap_err();
        assert!(format!("{error}").contains("numerical"), "{error}");
    }

    #[test]
    fn comparison_rejects_remaining_error_above_the_task_two_limit() {
        // Break caught: a reconstructed remaining-voltage error above the
        // frozen one-microvolt limit cannot be reported beside a passing gate.
        let pdn = pdn_with_dbu(1_000);
        let mut solved = result_for(&pdn);
        solved.max_abs_error_estimate = 1.000_001e-6;

        let error = compare_fixture_c(&pdn, &solved, CSV, REFERENCE).unwrap_err();
        assert!(
            format!("{error}").contains("remaining voltage error"),
            "{error}"
        );
    }

    #[test]
    fn monitored_child_comparison_authenticates_numerics_without_parent_factorization() {
        let pdn = pdn_with_dbu(1_000);
        let child = solve_reduced_dc_with_telemetry(&pdn, ReducedFactorization::Cholesky, 1)
            .expect("the monitored binding child solves the compact fixture");
        let diagnostics = ReducedDcMonitoredDiagnostics {
            max_matrix_row_width: child.telemetry.max_row_nonzeros,
            max_abs_residual: child.result.max_abs_residual,
            componentwise_backward_error: child.result.componentwise_backward_error,
            max_abs_error_estimate: child.result.max_abs_error_estimate,
            source_current_amps: child.telemetry.source_current_amps,
            current_balance_amps: child.telemetry.current_balance_amps,
            source_power_watts: child.telemetry.source_power_watts,
            signed_sink_power_watts: child.telemetry.signed_sink_power_watts,
            resistor_loss_watts: child.telemetry.resistor_loss_watts,
            power_balance_watts: child.telemetry.power_balance_watts,
        };

        reset_binding_factorization_call_count_for_test();
        let report = compare_fixture_c_with_monitored_diagnostics(
            &pdn,
            &child.result,
            diagnostics,
            CSV,
            REFERENCE,
        )
        .expect("the monitored child diagnostics authenticate the reconstructed result");
        assert!(report.numerical_validation.passes);
        assert_eq!(
            binding_factorization_call_count_for_test(),
            0,
            "the parent comparison path must not factor or solve a full binding matrix"
        );

        let mut nonfinite = diagnostics;
        nonfinite.max_abs_error_estimate = f64::NAN;
        assert!(
            compare_fixture_c_with_monitored_diagnostics(
                &pdn,
                &child.result,
                nonfinite,
                CSV,
                REFERENCE,
            )
            .is_err(),
            "non-finite monitored child evidence fails before rendering a gate"
        );

        let mut over_limit = diagnostics;
        over_limit.max_abs_error_estimate = 1.000_001e-6;
        assert!(
            compare_fixture_c_with_monitored_diagnostics(
                &pdn,
                &child.result,
                over_limit,
                CSV,
                REFERENCE,
            )
            .is_err(),
            "over-limit monitored remaining-error evidence fails closed"
        );

        let mut reconstructed_mismatch = diagnostics;
        reconstructed_mismatch.max_abs_residual = f64::from_bits(
            diagnostics
                .max_abs_residual
                .to_bits()
                .checked_add(1)
                .expect("finite residual bits have a successor"),
        );
        assert!(
            compare_fixture_c_with_monitored_diagnostics(
                &pdn,
                &child.result,
                reconstructed_mismatch,
                CSV,
                REFERENCE,
            )
            .is_err(),
            "the parent recomputes residual evidence rather than trusting child fields"
        );

        let mut watt_balance_mismatch = diagnostics;
        watt_balance_mismatch.power_balance_watts = f64::from_bits(
            diagnostics
                .power_balance_watts
                .to_bits()
                .checked_add(1)
                .expect("finite watt-balance bits have a successor"),
        );
        assert!(
            compare_fixture_c_with_monitored_diagnostics(
                &pdn,
                &child.result,
                watt_balance_mismatch,
                CSV,
                REFERENCE,
            )
            .is_err(),
            "the parent recomputes watt balance rather than trusting child fields"
        );
    }

    #[test]
    fn comparison_rejects_backward_and_residual_evidence_above_task_two_limits() {
        // Break caught: a raw scalar gate cannot be trusted when either
        // reconstructed Task-2 residual verdict is outside its derived bound.
        let pdn = pdn_with_dbu(1_000);
        let mut backward = result_for(&pdn);
        backward.componentwise_backward_error = 1.0;
        let backward_error = compare_fixture_c(&pdn, &backward, CSV, REFERENCE).unwrap_err();
        assert!(
            format!("{backward_error}").contains("componentwise backward error"),
            "{backward_error}"
        );

        let mut residual = result_for(&pdn);
        residual.max_abs_residual = 1.0;
        let residual_error = compare_fixture_c(&pdn, &residual, CSV, REFERENCE).unwrap_err();
        assert!(
            format!("{residual_error}").contains("absolute residual"),
            "{residual_error}"
        );
    }

    #[test]
    fn comparison_reports_recomputed_numerical_metrics_not_fabricated_zeros() {
        // Break caught: a reconstructed result can claim finite zero residual,
        // backward-error, and remaining-error diagnostics while its supplied
        // voltage vector has a small, real nonzero residual. The fixture-C
        // report must render only the fresh Cholesky-checked evidence.
        let pdn = pdn_with_dbu(1_000);
        let mut solved = result_for(&pdn);
        let terminal = pdn.node_id("ITermNode_met4_100_200").unwrap();
        let original = solved.voltages[terminal];
        solved.voltages[terminal] += 1e-15;
        assert_ne!(solved.voltages[terminal], original);
        solved.max_abs_residual = 0.0;
        solved.componentwise_backward_error = 0.0;
        solved.max_abs_error_estimate = 0.0;

        let report = compare_fixture_c(&pdn, &solved, CSV, REFERENCE)
            .expect("the perturbation is within the frozen numerical limits");
        assert!(report.numerical_validation.passes);
        assert!(report.max_abs_residual > 0.0);
        assert!(report.componentwise_backward_error > 0.0);
        assert!(report.max_abs_error_estimate > 0.0);
        let text = report.render_report();
        assert!(text.contains(&format!("residual_A={:.9e}", report.max_abs_residual)));
        assert!(text.contains(&format!(
            "componentwise_backward_error={:.9e}",
            report.componentwise_backward_error
        )));
        assert!(text.contains(&format!(
            "remaining_error_V={:.9e}",
            report.max_abs_error_estimate
        )));
    }

    #[test]
    fn nearest_rank_percentiles_have_the_frozen_odd_and_even_convention() {
        let odd = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let even = (1..=10).map(f64::from).collect::<Vec<_>>();

        let odd_stats = difference_statistics(&odd).unwrap();
        assert_eq!(odd_stats.p50_abs_difference_volts, 3.0);
        assert_eq!(odd_stats.p90_abs_difference_volts, 5.0);
        assert_eq!(odd_stats.p99_abs_difference_volts, 5.0);
        assert_eq!(odd_stats.p999_abs_difference_volts, 5.0);

        let even_stats = difference_statistics(&even).unwrap();
        assert_eq!(even_stats.p50_abs_difference_volts, 5.0);
        assert_eq!(even_stats.p90_abs_difference_volts, 9.0);
        assert_eq!(even_stats.p99_abs_difference_volts, 10.0);
        assert_eq!(even_stats.p999_abs_difference_volts, 10.0);
    }

    #[test]
    fn difference_statistics_use_absolute_differences_for_maximum_mean_and_rms() {
        let statistics = difference_statistics(&[3.0, 4.0]).unwrap();

        assert_eq!(statistics.maximum_abs_difference_volts, 4.0);
        assert_eq!(statistics.mean_abs_difference_volts, 3.5);
        assert!((statistics.rms_abs_difference_volts - 12.5_f64.sqrt()).abs() < 1e-15);
    }

    fn difference(
        instance: &str,
        terminal: &str,
        layer: &str,
        x_dbu: u64,
        y_dbu: u64,
        absolute_difference_volts: f64,
    ) -> InstanceVoltageDifference {
        InstanceVoltageDifference {
            instance: instance.to_owned(),
            terminal: terminal.to_owned(),
            layer: layer.to_owned(),
            x_dbu,
            y_dbu,
            pdnsim_volts: 1.8,
            droop_volts: 1.8 - absolute_difference_volts,
            signed_difference_volts: -absolute_difference_volts,
            absolute_difference_volts,
        }
    }

    #[test]
    fn top_differences_sort_every_tie_breaker_and_truncate_at_fifty() {
        let ordered = top_differences(vec![
            difference("b", "VPWR", "met4", 1, 1, 1e-6),
            difference("a", "VDD", "met4", 1, 1, 1e-6),
            difference("a", "VPWR", "met5", 1, 1, 1e-6),
            difference("a", "VPWR", "met4", 2, 1, 1e-6),
            difference("a", "VPWR", "met4", 1, 2, 1e-6),
            difference("a", "VPWR", "met4", 1, 1, 1e-6),
        ]);
        assert_eq!(
            ordered
                .iter()
                .map(|row| format!(
                    "{}|{}|{}|{}|{}",
                    row.instance, row.terminal, row.layer, row.x_dbu, row.y_dbu
                ))
                .collect::<Vec<_>>(),
            vec![
                "a|VDD|met4|1|1",
                "a|VPWR|met4|1|1",
                "a|VPWR|met4|1|2",
                "a|VPWR|met4|2|1",
                "a|VPWR|met5|1|1",
                "b|VPWR|met4|1|1",
            ]
        );

        let mut rows = vec![
            difference("high_a", "VPWR", "met4", 0, 0, 2e-6),
            difference("high_b", "VPWR", "met4", 0, 0, 2e-6),
        ];
        for index in (0..53).rev() {
            rows.push(difference(
                &format!("tie_{index:02}"),
                "VPWR",
                "met4",
                0,
                0,
                1e-6,
            ));
        }
        let top = top_differences(rows);
        assert_eq!(top.len(), 50);
        assert_eq!(top[0].instance, "high_a");
        assert_eq!(top[1].instance, "high_b");
        assert_eq!(top[2].instance, "tie_00");
        assert_eq!(top[49].instance, "tie_47");
    }

    #[test]
    fn report_copies_pdn_diagnostics_and_uses_checked_numerical_evidence() {
        let report = compare_with_drop(1_000);

        assert_eq!(report.grid_node_count, 2);
        assert_eq!(report.instance_terminal_node_count, 2);
        assert_eq!(report.boundary_pin_node_count, 1);
        assert_eq!(report.resistor_count, 4);
        assert_eq!(report.sink_count, 1);
        assert_eq!(report.fixed_source_count, 1);
        assert_eq!(report.unknown_count, 4);
        assert_eq!(report.matrix_nonzeros, 10);
        assert_eq!(report.signed_current_amps, 2.978e-1);
        assert_eq!(report.absolute_current_amps, 2.978e-1);
        assert!(report.max_abs_residual.is_finite());
        assert!(report.componentwise_backward_error.is_finite());
        assert!(report.max_abs_error_estimate.is_finite());
        assert!(report.assemble_seconds.is_finite() && report.assemble_seconds >= 0.0);
        assert!(report.factor_seconds.is_finite() && report.factor_seconds >= 0.0);
        assert!(report.solve_seconds.is_finite() && report.solve_seconds >= 0.0);
        assert!(report.numerical_validation.passes);
        assert!(
            report
                .numerical_validation
                .componentwise_backward_error_limit
                > 0.0
        );
        assert!(report.numerical_validation.absolute_residual_limit_amps > 0.0);
        assert_eq!(
            report.numerical_validation.remaining_error_limit_volts,
            1e-6
        );

        let text = report.render_report();
        assert!(text.contains("node_counts grid=2 instance_terminal=2 boundary_pin=1 device_counts resistors=4 sinks=1 fixed_sources=1 matrix unknowns=4 nonzeros=10"));
        assert!(text.contains("currents signed_A=2.978000000e-1 absolute_A=2.978000000e-1"));
        assert!(text.contains("resistance_ohms=["));
        assert!(text.contains("conductance_siemens=["));
        assert!(text.contains("solve assemble_seconds="));
        assert!(text.contains("numerical residual_A="));
        assert!(text.contains("absolute_residual_limit_A="));
        assert!(text.contains("componentwise_backward_error_limit="));
        assert!(text.contains("remaining_error_limit_V=1.000000000e-6 verdict=PASS"));
    }

    #[test]
    fn stable_report_includes_comparison_values_and_later_harness_placeholders() {
        let report = compare_with_drop(1_000);
        assert!(report.gate_passes);
        let text = report.render_report();

        for expected in [
            "measured_commit_sha=NOT_RECORDED",
            "frozen_reference_sha256=f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c",
            "input_hashes=NOT_RECORDED",
            "tool_identities=NOT_RECORDED",
            "container_identity=NOT_RECORDED",
            "operating_point=rail_V:1.8 clock_GHz:1 activity:0.5",
            "power_interval_overlap=PASS",
            "source_current_A=NOT_RECORDED current_balance_A=NOT_RECORDED source_power_W=NOT_RECORDED signed_sink_power_W=NOT_RECORDED resistor_loss_W=NOT_RECORDED power_balance_W=NOT_RECORDED",
            "shared_extraction_caveat=PDNSim and PowerScope share OpenROAD write_pg_spice extraction",
            "single_scalar_claim=Only the Node_* worst-drop scalar is gated; per-instance values are diagnostic because the PDNSim CSV is limited to 1 µV resolution and no per-row gate was frozen.",
            "top_50 rank instance terminal layer x_dbu y_dbu pdnsim_V powerscope_V signed_difference_V absolute_difference_V",
            "binding_gate=PASS",
            "day_5_decision=still-required",
        ] {
            assert!(text.contains(expected), "missing `{expected}` in:\n{text}");
        }
    }
}
