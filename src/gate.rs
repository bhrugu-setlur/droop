use crate::transient::TransientTrace;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct ReferenceMetric {
    pub node: String,
    pub minimum_volts: f64,
    pub droop_volts: f64,
    pub peak_ps: f64,
}

impl ReferenceMetric {
    pub fn new(
        node: impl Into<String>,
        minimum_volts: f64,
        droop_volts: f64,
        peak_ps: f64,
    ) -> Self {
        Self {
            node: node.into(),
            minimum_volts,
            droop_volts,
            peak_ps,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeMetric {
    pub node: String,
    pub minimum_volts: f64,
    pub droop_volts: f64,
    pub peak_ps: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeComparison {
    pub reference: ReferenceMetric,
    pub measured: NodeMetric,
    pub absolute_error_volts: f64,
    pub percentage_error: Option<f64>,
    pub tolerance_volts: f64,
    pub time_error_ps: f64,
    pub gated: bool,
    pub droop_pass: bool,
    pub timing_pass: bool,
}

impl NodeComparison {
    pub fn passes(&self) -> bool {
        !self.gated || (self.droop_pass && self.timing_pass)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FixtureComparison {
    pub fixture: String,
    pub rows: Vec<NodeComparison>,
}

impl FixtureComparison {
    pub fn gated_count(&self) -> usize {
        self.rows.iter().filter(|row| row.gated).count()
    }

    pub fn ungated_count(&self) -> usize {
        self.rows.len() - self.gated_count()
    }

    pub fn passes(&self) -> bool {
        self.rows.iter().all(NodeComparison::passes)
    }

    pub fn render_report(&self) -> String {
        let mut output = format!("# fixture {}\n", self.fixture);
        for row in &self.rows {
            let percentage = row
                .percentage_error
                .map(|value| format!("{value:.3}%"))
                .unwrap_or_else(|| "n/a".into());
            let status = if row.droop_pass && row.timing_pass {
                "PASS"
            } else {
                "FAIL"
            };
            let gate = if row.gated { "gated" } else { "informational" };
            output.push_str(&format!(
                "{} ref_drop={:.6e} got_drop={:.6e} abs_err={:.6e} \
                 pct={} tol={:.6e} ref_peak_ps={:.3} got_peak_ps={:.3} \
                 time_err_ps={:.3} {} {}\n",
                row.reference.node,
                row.reference.droop_volts,
                row.measured.droop_volts,
                row.absolute_error_volts,
                percentage,
                row.tolerance_volts,
                row.reference.peak_ps,
                row.measured.peak_ps as f64,
                row.time_error_ps,
                gate,
                status,
            ));
        }

        let worst_droop = self
            .rows
            .iter()
            .filter(|row| row.gated)
            .max_by(|a, b| a.absolute_error_volts.total_cmp(&b.absolute_error_volts));
        let worst_time = self
            .rows
            .iter()
            .filter(|row| row.gated)
            .max_by(|a, b| a.time_error_ps.total_cmp(&b.time_error_ps));

        output.push_str(&format!(
            "# gated={} informational={} overall={}\n",
            self.gated_count(),
            self.ungated_count(),
            if self.passes() { "PASS" } else { "FAIL" },
        ));
        if let Some(row) = worst_droop {
            output.push_str(&format!(
                "# worst_gated_droop node={} abs_err={:.6e}\n",
                row.reference.node, row.absolute_error_volts,
            ));
        }
        if let Some(row) = worst_time {
            output.push_str(&format!(
                "# worst_gated_time node={} time_err_ps={:.3}\n",
                row.reference.node, row.time_error_ps,
            ));
        }
        output
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateError {
    EmptyReference,
    MissingNode(String),
    NonFinite(String),
    NegativeReferenceDroop(String),
}

impl fmt::Display for GateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GateError::EmptyReference => write!(formatter, "reference is empty"),
            GateError::MissingNode(node) => {
                write!(formatter, "reference node {node} is missing from the trace")
            }
            GateError::NonFinite(name) => {
                write!(formatter, "{name} must be finite")
            }
            GateError::NegativeReferenceDroop(node) => {
                write!(formatter, "reference droop for {node} must not be negative")
            }
        }
    }
}

impl std::error::Error for GateError {}

pub fn measure_node(
    trace: &TransientTrace,
    node: &str,
    rail_volts: f64,
) -> Result<NodeMetric, GateError> {
    if !rail_volts.is_finite() {
        return Err(GateError::NonFinite("rail voltage".into()));
    }
    let values = trace
        .node_trace(node)
        .ok_or_else(|| GateError::MissingNode(node.into()))?;
    let mut minimum = *values
        .first()
        .ok_or_else(|| GateError::MissingNode(node.into()))?;
    if !minimum.is_finite() {
        return Err(GateError::NonFinite(node.into()));
    }
    let mut peak_sample = 0usize;
    for (sample, value) in values.iter().copied().enumerate().skip(1) {
        if !value.is_finite() {
            return Err(GateError::NonFinite(node.into()));
        }
        if value < minimum {
            minimum = value;
            peak_sample = sample;
        }
    }
    Ok(NodeMetric {
        node: node.into(),
        minimum_volts: minimum,
        droop_volts: rail_volts - minimum,
        peak_ps: trace.time_ps(peak_sample).unwrap(),
    })
}

pub fn droop_tolerance(reference_droop: f64) -> f64 {
    (0.02 * reference_droop).max(50e-6)
}

pub fn timing_passes(measured_peak_ps: u64, reference_peak_ps: f64) -> bool {
    (measured_peak_ps as f64 - reference_peak_ps).abs() <= 1.0
}

pub fn gated_nodes(references: &[ReferenceMetric]) -> Result<Vec<bool>, GateError> {
    if references.is_empty() {
        return Err(GateError::EmptyReference);
    }
    for reference in references {
        if !reference.minimum_volts.is_finite()
            || !reference.droop_volts.is_finite()
            || !reference.peak_ps.is_finite()
        {
            return Err(GateError::NonFinite("reference metric".into()));
        }
        if reference.droop_volts < 0.0 {
            return Err(GateError::NegativeReferenceDroop(reference.node.clone()));
        }
    }
    let maximum = references
        .iter()
        .map(|reference| reference.droop_volts)
        .fold(f64::NEG_INFINITY, f64::max);
    Ok(references
        .iter()
        .map(|reference| reference.droop_volts * 10.0 >= maximum)
        .collect())
}

pub fn compare_fixture(
    fixture: &str,
    trace: &TransientTrace,
    rail_volts: f64,
    references: &[ReferenceMetric],
) -> Result<FixtureComparison, GateError> {
    let gated = gated_nodes(references)?;
    let mut rows = references
        .iter()
        .zip(gated)
        .map(|(reference, gated)| {
            let measured = measure_node(trace, &reference.node, rail_volts)?;
            let absolute_error_volts = (measured.droop_volts - reference.droop_volts).abs();
            if !absolute_error_volts.is_finite() {
                return Err(GateError::NonFinite(format!(
                    "absolute error for {}",
                    reference.node
                )));
            }
            let percentage_error = if reference.droop_volts == 0.0 {
                None
            } else {
                let percentage = (absolute_error_volts / reference.droop_volts) * 100.0;
                if !percentage.is_finite() {
                    return Err(GateError::NonFinite(format!(
                        "percentage error for {}",
                        reference.node
                    )));
                }
                Some(percentage)
            };
            let tolerance_volts = droop_tolerance(reference.droop_volts);
            if !tolerance_volts.is_finite() {
                return Err(GateError::NonFinite(format!(
                    "droop tolerance for {}",
                    reference.node
                )));
            }
            let time_error_ps = (measured.peak_ps as f64 - reference.peak_ps).abs();
            if !time_error_ps.is_finite() {
                return Err(GateError::NonFinite(format!(
                    "time error for {}",
                    reference.node
                )));
            }
            let timing_pass = timing_passes(measured.peak_ps, reference.peak_ps);
            Ok(NodeComparison {
                reference: reference.clone(),
                measured,
                absolute_error_volts,
                percentage_error,
                tolerance_volts,
                time_error_ps,
                gated,
                droop_pass: absolute_error_volts <= tolerance_volts,
                timing_pass,
            })
        })
        .collect::<Result<Vec<_>, GateError>>()?;
    rows.sort_by(|left, right| left.reference.node.cmp(&right.reference.node));
    Ok(FixtureComparison {
        fixture: fixture.into(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transient::{TransientConfig, TransientTrace};

    fn trace(values: &[f64]) -> TransientTrace {
        TransientTrace::new(
            TransientConfig::new(1, values.len() as u64 - 1).unwrap(),
            vec!["0".into(), "n1".into()],
            values.iter().map(|value| vec![0.0, *value]).collect(),
        )
    }

    #[test]
    fn earliest_equal_minimum_wins() {
        let metric = measure_node(&trace(&[1.8, 1.7, 1.7, 1.8]), "n1", 1.8).unwrap();

        assert_eq!(metric.peak_ps, 1);
        assert!((metric.droop_volts - 0.1).abs() < 1e-12);
    }

    #[test]
    fn gating_uses_reference_values_and_includes_exactly_ten_percent() {
        let references = vec![
            ReferenceMetric::new("max", 0.8, 1.0, 10.0),
            ReferenceMetric::new("edge", 1.7, 0.1, 10.0),
            ReferenceMetric::new("below", 1.701, 0.099, 10.0),
        ];

        let gated = gated_nodes(&references).unwrap();

        assert_eq!(gated, vec![true, true, false]);
    }

    #[test]
    fn droop_tolerance_switches_at_two_point_five_millivolts() {
        assert!((droop_tolerance(0.0024) - 50e-6).abs() < 1e-15);
        assert!((droop_tolerance(0.0025) - 50e-6).abs() < 1e-15);
        assert!((droop_tolerance(0.010) - 0.0002).abs() < 1e-15);
    }

    #[test]
    fn timing_uses_full_precision_and_includes_one_ps() {
        assert!(timing_passes(10, 11.0));
        assert!(!timing_passes(10, 11.000_000_1));
    }

    #[test]
    fn compare_fixture_uses_the_timing_boundary() {
        let mut values = vec![1.8; 11];
        values[10] = 1.7;
        let measured = trace(&values);

        let inclusive = compare_fixture(
            "X",
            &measured,
            1.8,
            &[ReferenceMetric::new("n1", 1.7, 0.1, 11.0)],
        )
        .unwrap();
        let beyond = compare_fixture(
            "X",
            &measured,
            1.8,
            &[ReferenceMetric::new("n1", 1.7, 0.1, 11.000_000_1)],
        )
        .unwrap();

        assert!(inclusive.rows[0].timing_pass);
        assert!(!beyond.rows[0].timing_pass);
    }

    #[test]
    fn nan_trace_sample_is_an_error() {
        let error = measure_node(&trace(&[1.8, f64::NAN]), "n1", 1.8).unwrap_err();

        assert_eq!(error, GateError::NonFinite("n1".into()));
    }

    #[test]
    fn nan_reference_metric_is_an_error() {
        let error = compare_fixture(
            "X",
            &trace(&[1.8, 1.7]),
            1.8,
            &[ReferenceMetric::new("n1", 1.7, f64::NAN, 1.0)],
        )
        .unwrap_err();

        assert_eq!(error, GateError::NonFinite("reference metric".into()));
    }

    #[test]
    fn empty_reference_is_an_error() {
        assert_eq!(gated_nodes(&[]), Err(GateError::EmptyReference));
    }

    #[test]
    fn all_negative_reference_droops_are_rejected() {
        let error = gated_nodes(&[
            ReferenceMetric::new("first", 1.9, -0.1, 0.0),
            ReferenceMetric::new("second", 1.81, -0.01, 0.0),
        ])
        .unwrap_err();

        assert_eq!(error, GateError::NegativeReferenceDroop("first".into()));
        assert_eq!(
            error.to_string(),
            "reference droop for first must not be negative"
        );
    }

    #[test]
    fn mixed_reference_droops_are_rejected_before_comparison() {
        let measured = TransientTrace::new(
            TransientConfig::new(1, 0).unwrap(),
            vec!["0".into(), "positive".into(), "negative".into()],
            vec![vec![0.0, 1.8, 1.8]],
        );
        let error = compare_fixture(
            "X",
            &measured,
            1.8,
            &[
                ReferenceMetric::new("positive", 1.7, 0.1, 0.0),
                ReferenceMetric::new("negative", 1.81, -0.01, 0.0),
            ],
        )
        .unwrap_err();

        assert_eq!(error, GateError::NegativeReferenceDroop("negative".into()));
    }

    #[test]
    fn comparisons_are_sorted_by_node_name() {
        let measured = TransientTrace::new(
            TransientConfig::new(1, 1).unwrap(),
            vec!["0".into(), "z".into(), "a".into()],
            vec![vec![0.0, 1.8, 1.8], vec![0.0, 1.7, 1.7]],
        );
        let comparison = compare_fixture(
            "X",
            &measured,
            1.8,
            &[
                ReferenceMetric::new("z", 1.7, 0.1, 1.0),
                ReferenceMetric::new("a", 1.7, 0.1, 1.0),
            ],
        )
        .unwrap();

        let names: Vec<_> = comparison
            .rows
            .iter()
            .map(|row| row.reference.node.as_str())
            .collect();
        assert_eq!(names, vec!["a", "z"]);
    }

    #[test]
    fn pass_fail_uses_unrounded_errors() {
        let reference = [ReferenceMetric::new("n1", 0.9975, 0.0025, 1.0)];
        let within = compare_fixture("X", &trace(&[1.0, 0.997_450_01]), 1.0, &reference).unwrap();
        let beyond = compare_fixture("X", &trace(&[1.0, 0.997_449_99]), 1.0, &reference).unwrap();

        assert!(within.rows[0].droop_pass);
        assert!(!beyond.rows[0].droop_pass);
    }

    #[test]
    fn percentage_error_avoids_intermediate_overflow() {
        let comparison = compare_fixture(
            "X",
            &trace(&[0.0]),
            0.0,
            &[ReferenceMetric::new("n1", 0.0, f64::MAX, 0.0)],
        )
        .unwrap();

        assert_eq!(comparison.rows[0].absolute_error_volts, f64::MAX);
        assert_eq!(comparison.rows[0].percentage_error, Some(100.0));
    }

    #[test]
    fn nonfinite_percentage_error_is_rejected() {
        let error = compare_fixture(
            "X",
            &trace(&[0.0]),
            f64::MAX,
            &[ReferenceMetric::new("n1", 0.0, f64::MIN_POSITIVE, 0.0)],
        )
        .unwrap_err();

        assert_eq!(
            error,
            GateError::NonFinite("percentage error for n1".into())
        );
    }

    #[test]
    fn nonfinite_absolute_error_is_rejected() {
        let error = compare_fixture(
            "X",
            &trace(&[-f64::MAX]),
            f64::MAX,
            &[ReferenceMetric::new("n1", 0.0, 0.1, 0.0)],
        )
        .unwrap_err();

        assert_eq!(error, GateError::NonFinite("absolute error for n1".into()));
    }

    #[test]
    fn report_is_stable_and_formats_all_fields() {
        let measured = trace(&[1.8, 1.7]);
        let references = vec![ReferenceMetric::new("n1", 1.7, 0.1, 1.0)];
        let comparison = compare_fixture("X", &measured, 1.8, &references).unwrap();
        let first = comparison.render_report();
        let second = comparison.render_report();

        assert_eq!(first, second);
        assert!(first.contains("ref_drop=1.000000e-1"));
        assert!(first.contains("got_drop=1.000000e-1"));
        assert!(first.contains("abs_err="));
        assert!(first.contains("pct=0.000%"));
        assert!(first.contains("tol=2.000000e-3"));
        assert!(first.contains("ref_peak_ps=1.000"));
        assert!(first.contains("got_peak_ps=1.000"));
        assert!(first.contains("time_err_ps=0.000"));
        assert!(first.contains("gated PASS"));
        assert!(first.contains("# gated=1 informational=0 overall=PASS"));
    }

    #[test]
    fn zero_reference_droop_prints_na_percentage() {
        let measured = trace(&[1.8, 1.8]);
        let references = vec![ReferenceMetric::new("n1", 1.8, 0.0, 0.0)];
        let report = compare_fixture("X", &measured, 1.8, &references)
            .unwrap()
            .render_report();

        assert!(report.contains("pct=n/a"));
    }

    #[test]
    fn ungated_failure_is_informational() {
        let measured = TransientTrace::new(
            TransientConfig::new(1, 2).unwrap(),
            vec!["0".into(), "max".into(), "small".into()],
            vec![
                vec![0.0, 1.8, 1.8],
                vec![0.0, 1.7, 1.8],
                vec![0.0, 1.7, 1.0],
            ],
        );
        let references = vec![
            ReferenceMetric::new("max", 1.7, 0.1, 1.0),
            ReferenceMetric::new("small", 1.795, 0.005, 0.0),
        ];
        let comparison = compare_fixture("X", &measured, 1.8, &references).unwrap();

        let small = comparison
            .rows
            .iter()
            .find(|row| row.reference.node == "small")
            .unwrap();
        assert!(!small.gated);
        assert!(!small.droop_pass);
        assert!(!small.timing_pass);
        assert_eq!(comparison.gated_count(), 1);
        assert_eq!(comparison.ungated_count(), 1);
        assert!(comparison.passes());

        let report = comparison.render_report();
        let small_line = report
            .lines()
            .find(|line| line.starts_with("small "))
            .unwrap();
        assert!(small_line.ends_with("informational FAIL"));
    }

    #[test]
    fn missing_reference_node_is_an_error() {
        let error = compare_fixture(
            "X",
            &trace(&[1.8, 1.7]),
            1.8,
            &[ReferenceMetric::new("missing", 1.7, 0.1, 1.0)],
        )
        .unwrap_err();

        assert_eq!(error, GateError::MissingNode("missing".into()));
    }
}
