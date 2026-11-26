use droop::{
    mna::solve_dc_at,
    netlist::{Element, Netlist, Pulse},
    openroad_spice::{parse_openroad_spice, StaticPdn},
    reduced_dc::{
        run_reduced_dc_reuse_preflight, solve_reduced_dc_with_telemetry, ReducedDcBenchmarkMethod,
        ReducedDcBenchmarkResult, ReducedDcReusePreflight, ReducedFactorization,
    },
};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsStr,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

const FORMAT_VERSION: &str = "1";
static TEMPORARY_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BenchMethod {
    FaerCholesky,
    FaerLu,
    FullMna,
}

impl BenchMethod {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "faer-cholesky" => Ok(Self::FaerCholesky),
            "faer-lu" => Ok(Self::FaerLu),
            "full-mna" => Ok(Self::FullMna),
            _ => Err(format!(
                "unknown method `{value}`; expected faer-cholesky, faer-lu, or full-mna"
            )),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::FaerCholesky => "faer-cholesky",
            Self::FaerLu => "faer-lu",
            Self::FullMna => "full-mna",
        }
    }

    fn reduced_method(self) -> Option<ReducedDcBenchmarkMethod> {
        match self {
            Self::FaerCholesky => Some(ReducedDcBenchmarkMethod::FaerCholesky),
            Self::FaerLu => Some(ReducedDcBenchmarkMethod::FaerLu),
            Self::FullMna => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cli {
    input: PathBuf,
    method: BenchMethod,
    threads: usize,
    metrics: PathBuf,
    voltages: PathBuf,
}

fn usage() -> &'static str {
    "usage: fixture_c_bench --input <pdn.sp> --method <faer-cholesky|faer-lu|full-mna> --threads <positive> --metrics <metrics.txt> --voltages <voltages.txt>"
}

fn parse_cli<I, S>(arguments: I) -> Result<Cli, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut arguments = arguments.into_iter();
    let _program = arguments.next().ok_or_else(|| usage().to_owned())?;
    let mut input = None;
    let mut method = None;
    let mut threads = None;
    let mut metrics = None;
    let mut voltages = None;

    while let Some(flag) = arguments.next() {
        let flag = flag.as_ref();
        let value = arguments
            .next()
            .ok_or_else(|| format!("missing value for `{flag}`; {}", usage()))?;
        let value = value.as_ref();
        let slot = match flag {
            "--input" => &mut input,
            "--method" => &mut method,
            "--threads" => &mut threads,
            "--metrics" => &mut metrics,
            "--voltages" => &mut voltages,
            _ => return Err(format!("unexpected argument `{flag}`; {}", usage())),
        };
        if slot.replace(value.to_owned()).is_some() {
            return Err(format!("duplicate argument `{flag}`; {}", usage()));
        }
    }

    let method_text = method.ok_or_else(|| format!("missing `--method`; {}", usage()))?;
    let thread_text = threads.ok_or_else(|| format!("missing `--threads`; {}", usage()))?;
    let threads = thread_text
        .parse::<usize>()
        .map_err(|_| format!("`--threads` must be a positive integer, got `{thread_text}`"))?;
    if threads == 0 {
        return Err("`--threads` must be positive".to_owned());
    }
    Ok(Cli {
        input: PathBuf::from(input.ok_or_else(|| format!("missing `--input`; {}", usage()))?),
        method: BenchMethod::parse(&method_text)?,
        threads,
        metrics: PathBuf::from(metrics.ok_or_else(|| format!("missing `--metrics`; {}", usage()))?),
        voltages: PathBuf::from(
            voltages.ok_or_else(|| format!("missing `--voltages`; {}", usage()))?,
        ),
    })
}

#[derive(Debug, Clone, PartialEq)]
struct BenchRecord {
    method: BenchMethod,
    threads: usize,
    baseline_only: bool,
    unknowns: usize,
    matrix_nonzeros: usize,
    max_matrix_row_width: usize,
    assemble_seconds: f64,
    symbolic_analysis_seconds: f64,
    numeric_factorization_seconds: f64,
    solve_seconds: f64,
    binding_combined_factor_seconds: f64,
    max_abs_residual: f64,
    componentwise_backward_error: f64,
    max_abs_error_estimate: f64,
    source_current_amps: f64,
    current_balance_amps: f64,
    source_power_watts: f64,
    signed_sink_power_watts: f64,
    resistor_loss_watts: f64,
    power_balance_watts: f64,
    symbolic_builds: usize,
    numeric_factorizations: usize,
    symbolic_reuse: bool,
    canonical_sparsity_fingerprint: Option<String>,
    numerical_verdict: bool,
}

impl BenchRecord {
    fn reduced(
        method: BenchMethod,
        threads: usize,
        preflight: ReducedDcReusePreflight,
        primary: ReducedDcBenchmarkResult,
    ) -> Self {
        Self {
            method,
            threads,
            baseline_only: false,
            unknowns: primary.result.unknowns,
            matrix_nonzeros: primary.result.matrix_nonzeros,
            max_matrix_row_width: primary.telemetry.max_row_nonzeros,
            assemble_seconds: primary.result.assemble_seconds,
            symbolic_analysis_seconds: primary.telemetry.symbolic_seconds,
            numeric_factorization_seconds: primary.telemetry.numeric_factor_seconds,
            solve_seconds: primary.result.solve_seconds,
            binding_combined_factor_seconds: primary.result.factor_seconds,
            max_abs_residual: primary.result.max_abs_residual,
            componentwise_backward_error: primary.result.componentwise_backward_error,
            max_abs_error_estimate: primary.result.max_abs_error_estimate,
            source_current_amps: primary.telemetry.source_current_amps,
            current_balance_amps: primary.telemetry.current_balance_amps,
            source_power_watts: primary.telemetry.source_power_watts,
            signed_sink_power_watts: primary.telemetry.signed_sink_power_watts,
            resistor_loss_watts: primary.telemetry.resistor_loss_watts,
            power_balance_watts: primary.telemetry.power_balance_watts,
            symbolic_builds: preflight.symbolic_builds,
            numeric_factorizations: preflight.numeric_factorizations,
            symbolic_reuse: preflight.symbolic_reuse,
            canonical_sparsity_fingerprint: Some(preflight.canonical_sparsity_fingerprint),
            numerical_verdict: true,
        }
    }

    fn full_mna(threads: usize, elapsed_seconds: f64) -> Self {
        Self {
            method: BenchMethod::FullMna,
            threads,
            baseline_only: true,
            unknowns: 0,
            matrix_nonzeros: 0,
            max_matrix_row_width: 0,
            assemble_seconds: 0.0,
            symbolic_analysis_seconds: 0.0,
            numeric_factorization_seconds: elapsed_seconds,
            solve_seconds: 0.0,
            binding_combined_factor_seconds: elapsed_seconds,
            max_abs_residual: 0.0,
            componentwise_backward_error: 0.0,
            max_abs_error_estimate: 0.0,
            source_current_amps: 0.0,
            current_balance_amps: 0.0,
            source_power_watts: 0.0,
            signed_sink_power_watts: 0.0,
            resistor_loss_watts: 0.0,
            power_balance_watts: 0.0,
            symbolic_builds: 0,
            numeric_factorizations: 0,
            symbolic_reuse: false,
            canonical_sparsity_fingerprint: None,
            numerical_verdict: false,
        }
    }

    #[cfg(test)]
    fn reduced_for_test() -> Self {
        Self {
            method: BenchMethod::FaerCholesky,
            threads: 1,
            baseline_only: false,
            unknowns: 1,
            matrix_nonzeros: 1,
            max_matrix_row_width: 1,
            assemble_seconds: 0.0,
            symbolic_analysis_seconds: 0.0,
            numeric_factorization_seconds: 0.0,
            solve_seconds: 0.0,
            binding_combined_factor_seconds: 0.0,
            max_abs_residual: 0.0,
            componentwise_backward_error: 0.0,
            max_abs_error_estimate: 0.0,
            source_current_amps: 0.1,
            current_balance_amps: 0.0,
            source_power_watts: 0.18,
            signed_sink_power_watts: 0.175,
            resistor_loss_watts: 0.005,
            power_balance_watts: 0.0,
            symbolic_builds: 1,
            numeric_factorizations: 2,
            symbolic_reuse: true,
            canonical_sparsity_fingerprint: Some("0123456789abcdef".to_owned()),
            numerical_verdict: true,
        }
    }
}

fn format_hex_f64(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

fn render_metrics(record: &BenchRecord) -> String {
    let mut fields = BTreeMap::new();
    fields.insert("assembly_seconds", format_hex_f64(record.assemble_seconds));
    fields.insert(
        "baseline_only",
        if record.baseline_only {
            "true"
        } else {
            "false"
        }
        .to_owned(),
    );
    fields.insert(
        "binding_combined_factor_seconds",
        format_hex_f64(record.binding_combined_factor_seconds),
    );
    fields.insert(
        "canonical_sparsity_fingerprint",
        record
            .canonical_sparsity_fingerprint
            .clone()
            .unwrap_or_else(|| "NOT_APPLICABLE".to_owned()),
    );
    fields.insert(
        "componentwise_backward_error",
        format_hex_f64(record.componentwise_backward_error),
    );
    fields.insert("format_version", FORMAT_VERSION.to_owned());
    fields.insert(
        "max_matrix_row_width",
        record.max_matrix_row_width.to_string(),
    );
    fields.insert("matrix_nonzeros", record.matrix_nonzeros.to_string());
    fields.insert(
        "max_abs_error_estimate",
        format_hex_f64(record.max_abs_error_estimate),
    );
    fields.insert("max_abs_residual", format_hex_f64(record.max_abs_residual));
    fields.insert("method", record.method.as_str().to_owned());
    fields.insert(
        "numeric_factorization_seconds",
        format_hex_f64(record.numeric_factorization_seconds),
    );
    fields.insert(
        "numeric_factorizations",
        record.numeric_factorizations.to_string(),
    );
    fields.insert(
        "current_balance_amps",
        format_hex_f64(record.current_balance_amps),
    );
    fields.insert(
        "power_balance_watts",
        format_hex_f64(record.power_balance_watts),
    );
    fields.insert(
        "numerical_verdict",
        if record.numerical_verdict {
            "PASS"
        } else {
            "NOT_APPLICABLE"
        }
        .to_owned(),
    );
    fields.insert("solve_seconds", format_hex_f64(record.solve_seconds));
    fields.insert(
        "symbolic_analysis_seconds",
        format_hex_f64(record.symbolic_analysis_seconds),
    );
    fields.insert("symbolic_builds", record.symbolic_builds.to_string());
    fields.insert(
        "symbolic_reuse",
        if record.symbolic_reuse {
            "PASS"
        } else {
            "NOT_APPLICABLE"
        }
        .to_owned(),
    );
    fields.insert(
        "resistor_loss_watts",
        format_hex_f64(record.resistor_loss_watts),
    );
    fields.insert(
        "signed_sink_power_watts",
        format_hex_f64(record.signed_sink_power_watts),
    );
    fields.insert(
        "source_current_amps",
        format_hex_f64(record.source_current_amps),
    );
    fields.insert(
        "source_power_watts",
        format_hex_f64(record.source_power_watts),
    );
    fields.insert("threads", record.threads.to_string());
    fields.insert("unknowns", record.unknowns.to_string());

    fields
        .into_iter()
        .map(|(key, value)| format!("{key}\t{value}\n"))
        .collect()
}

#[cfg(test)]
fn parse_hex_f64(field: &str, value: &str) -> Result<f64, String> {
    if value.len() != 16 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("`{field}` must be exactly 16 hexadecimal f64 bits"));
    }
    let bits = u64::from_str_radix(value, 16)
        .map_err(|_| format!("`{field}` is not hexadecimal f64 bits"))?;
    let parsed = f64::from_bits(bits);
    if !parsed.is_finite() {
        return Err(format!("`{field}` must be finite"));
    }
    Ok(parsed)
}

#[cfg(test)]
fn parse_nonnegative_hex_f64(field: &str, value: &str) -> Result<f64, String> {
    let parsed = parse_hex_f64(field, value)?;
    if parsed < 0.0 {
        return Err(format!("`{field}` must be nonnegative"));
    }
    Ok(parsed)
}

#[cfg(test)]
fn parse_usize_field(field: &str, value: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .map_err(|_| format!("`{field}` must be an unsigned decimal integer"))
}

#[cfg(test)]
fn parse_metrics(text: &str) -> Result<BenchRecord, String> {
    const REQUIRED_FIELDS: [&str; 26] = [
        "assembly_seconds",
        "baseline_only",
        "binding_combined_factor_seconds",
        "canonical_sparsity_fingerprint",
        "componentwise_backward_error",
        "current_balance_amps",
        "format_version",
        "max_matrix_row_width",
        "matrix_nonzeros",
        "max_abs_error_estimate",
        "max_abs_residual",
        "method",
        "numeric_factorization_seconds",
        "numeric_factorizations",
        "numerical_verdict",
        "power_balance_watts",
        "resistor_loss_watts",
        "solve_seconds",
        "signed_sink_power_watts",
        "symbolic_analysis_seconds",
        "symbolic_builds",
        "symbolic_reuse",
        "source_current_amps",
        "source_power_watts",
        "threads",
        "unknowns",
    ];
    let mut fields = BTreeMap::new();
    for (line_number, line) in text.lines().enumerate() {
        let (key, value) = line
            .split_once('\t')
            .ok_or_else(|| format!("metrics line {} is not tab-separated", line_number + 1))?;
        if key.is_empty() || value.is_empty() {
            return Err(format!(
                "metrics line {} has an empty key or value",
                line_number + 1
            ));
        }
        if fields.insert(key, value).is_some() {
            return Err(format!("metrics duplicate field `{key}`"));
        }
    }
    let allowed: std::collections::BTreeSet<_> = REQUIRED_FIELDS.iter().copied().collect();
    if let Some(unexpected) = fields.keys().find(|key| !allowed.contains(**key)) {
        return Err(format!("metrics has unexpected field `{unexpected}`"));
    }
    for field in REQUIRED_FIELDS {
        if !fields.contains_key(field) {
            return Err(format!("metrics is missing `{field}`"));
        }
    }
    let value = |field: &str| -> Result<&str, String> {
        fields
            .get(field)
            .copied()
            .ok_or_else(|| format!("metrics is missing `{field}`"))
    };
    if value("format_version")? != FORMAT_VERSION {
        return Err("unsupported metrics format version".to_owned());
    }
    let method = BenchMethod::parse(value("method")?)?;
    let baseline_only = match value("baseline_only")? {
        "true" => true,
        "false" => false,
        other => {
            return Err(format!(
                "`baseline_only` must be true or false, got `{other}`"
            ))
        }
    };
    let symbolic_reuse = match value("symbolic_reuse")? {
        "PASS" => true,
        "NOT_APPLICABLE" => false,
        other => return Err(format!("invalid symbolic-reuse verdict `{other}`")),
    };
    let numerical_verdict = match value("numerical_verdict")? {
        "PASS" => true,
        "NOT_APPLICABLE" => false,
        other => return Err(format!("invalid numerical verdict `{other}`")),
    };
    let fingerprint = match value("canonical_sparsity_fingerprint")? {
        "NOT_APPLICABLE" => None,
        fingerprint
            if fingerprint.len() == 16
                && fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            Some(fingerprint.to_owned())
        }
        other => return Err(format!("invalid canonical sparsity fingerprint `{other}`")),
    };
    let record = BenchRecord {
        method,
        threads: parse_usize_field("threads", value("threads")?)?,
        baseline_only,
        unknowns: parse_usize_field("unknowns", value("unknowns")?)?,
        matrix_nonzeros: parse_usize_field("matrix_nonzeros", value("matrix_nonzeros")?)?,
        max_matrix_row_width: parse_usize_field(
            "max_matrix_row_width",
            value("max_matrix_row_width")?,
        )?,
        assemble_seconds: parse_nonnegative_hex_f64(
            "assembly_seconds",
            value("assembly_seconds")?,
        )?,
        symbolic_analysis_seconds: parse_nonnegative_hex_f64(
            "symbolic_analysis_seconds",
            value("symbolic_analysis_seconds")?,
        )?,
        numeric_factorization_seconds: parse_nonnegative_hex_f64(
            "numeric_factorization_seconds",
            value("numeric_factorization_seconds")?,
        )?,
        solve_seconds: parse_nonnegative_hex_f64("solve_seconds", value("solve_seconds")?)?,
        binding_combined_factor_seconds: parse_nonnegative_hex_f64(
            "binding_combined_factor_seconds",
            value("binding_combined_factor_seconds")?,
        )?,
        max_abs_residual: parse_nonnegative_hex_f64(
            "max_abs_residual",
            value("max_abs_residual")?,
        )?,
        componentwise_backward_error: parse_nonnegative_hex_f64(
            "componentwise_backward_error",
            value("componentwise_backward_error")?,
        )?,
        max_abs_error_estimate: parse_nonnegative_hex_f64(
            "max_abs_error_estimate",
            value("max_abs_error_estimate")?,
        )?,
        source_current_amps: parse_hex_f64("source_current_amps", value("source_current_amps")?)?,
        current_balance_amps: parse_hex_f64(
            "current_balance_amps",
            value("current_balance_amps")?,
        )?,
        source_power_watts: parse_hex_f64("source_power_watts", value("source_power_watts")?)?,
        signed_sink_power_watts: parse_hex_f64(
            "signed_sink_power_watts",
            value("signed_sink_power_watts")?,
        )?,
        resistor_loss_watts: parse_hex_f64("resistor_loss_watts", value("resistor_loss_watts")?)?,
        power_balance_watts: parse_hex_f64("power_balance_watts", value("power_balance_watts")?)?,
        symbolic_builds: parse_usize_field("symbolic_builds", value("symbolic_builds")?)?,
        numeric_factorizations: parse_usize_field(
            "numeric_factorizations",
            value("numeric_factorizations")?,
        )?,
        symbolic_reuse,
        canonical_sparsity_fingerprint: fingerprint,
        numerical_verdict,
    };
    if record.threads == 0 {
        return Err("metrics records zero threads".to_owned());
    }
    if record.baseline_only != matches!(record.method, BenchMethod::FullMna) {
        return Err("method and baseline-only marker disagree".to_owned());
    }
    if record.baseline_only {
        if record.symbolic_reuse
            || record.numerical_verdict
            || record.canonical_sparsity_fingerprint.is_some()
        {
            return Err("full-MNA baseline carries reduced-only evidence".to_owned());
        }
    } else if !record.symbolic_reuse
        || !record.numerical_verdict
        || record.canonical_sparsity_fingerprint.is_none()
        || record.symbolic_builds != 1
        || record.numeric_factorizations != 2
    {
        return Err("reduced metrics do not prove the required reuse preflight".to_owned());
    }
    Ok(record)
}

fn render_stable_voltages(pdn: &StaticPdn, voltages: &[f64]) -> Result<String, String> {
    if pdn.node_names.len() != voltages.len() {
        return Err(format!(
            "voltage vector has {} values for {} PDN nodes",
            voltages.len(),
            pdn.node_names.len()
        ));
    }
    let mut rows = BTreeMap::new();
    for (node, voltage) in pdn.node_names.iter().zip(voltages) {
        if !voltage.is_finite() {
            return Err(format!("voltage at `{node}` is non-finite"));
        }
        if rows.insert(node.as_str(), *voltage).is_some() {
            return Err(format!("duplicate PDN node name `{node}`"));
        }
    }
    Ok(rows
        .into_iter()
        .map(|(node, voltage)| format!("{node}\t{}\n", format_hex_f64(voltage)))
        .collect())
}

fn static_pdn_as_mna_netlist(pdn: &StaticPdn) -> Result<Netlist, String> {
    let mut elements = Vec::with_capacity(
        pdn.resistors
            .len()
            .checked_add(pdn.sinks.len())
            .and_then(|count| count.checked_add(pdn.fixed_voltages.len()))
            .ok_or_else(|| "full-MNA element count overflowed".to_owned())?,
    );
    for resistor in &pdn.resistors {
        elements.push(Element::Resistor {
            name: resistor.name.clone(),
            a: resistor.a,
            b: resistor.b,
            ohms: resistor.ohms,
        });
    }
    for sink in &pdn.sinks {
        // A constant PULSE evaluates to the same DC current at t=0 and keeps
        // the existing MNA path as the baseline rather than adding a parallel
        // static-only MNA implementation to the benchmark binary.
        elements.push(Element::CurrentSource {
            name: sink.name.clone(),
            pos: sink.node,
            neg: 0,
            pulse: Pulse {
                i_initial: sink.current_amps,
                i_peak: sink.current_amps,
                delay: 0.0,
                rise: 1.0,
                fall: 1.0,
                width: 1.0,
                period: 0.0,
            },
        });
    }
    for source in &pdn.fixed_voltages {
        if source.node == 0 {
            if source.volts.to_bits() != 0.0_f64.to_bits() {
                return Err(format!(
                    "full MNA cannot represent nonzero fixed ground source `{}`",
                    source.name
                ));
            }
            continue;
        }
        elements.push(Element::VoltageSource {
            name: source.name.clone(),
            pos: source.node,
            neg: 0,
            volts: source.volts,
        });
    }
    Ok(Netlist {
        elements,
        node_names: pdn.node_names.clone(),
    })
}

fn temporary_path(target: &Path) -> Result<PathBuf, String> {
    let parent = target
        .parent()
        .ok_or_else(|| format!("output target {} has no parent directory", target.display()))?;
    let filename = target
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| format!("output target {} has no UTF-8 file name", target.display()))?;
    Ok(parent.join(format!(
        ".{filename}.tmp-{}-{}",
        process::id(),
        TEMPORARY_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed),
    )))
}

fn write_temporary_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            format!(
                "could not create temporary output {}: {error}",
                path.display()
            )
        })?;
    let result = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| {
            format!(
                "could not write temporary output {}: {error}",
                path.display()
            )
        });
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

fn write_outputs_atomically(
    metrics_target: &Path,
    metrics: &[u8],
    voltages_target: &Path,
    voltages: &[u8],
) -> Result<(), String> {
    if metrics_target == voltages_target {
        return Err("metrics and voltage targets must be different files".to_owned());
    }
    for target in [metrics_target, voltages_target] {
        if target.exists() {
            return Err(format!("refusing to overwrite output {}", target.display()));
        }
    }
    let metrics_temporary = temporary_path(metrics_target)?;
    let voltages_temporary = temporary_path(voltages_target)?;
    write_temporary_file(&metrics_temporary, metrics)?;
    if let Err(error) = write_temporary_file(&voltages_temporary, voltages) {
        let _ = fs::remove_file(&metrics_temporary);
        return Err(error);
    }

    let publish_result = (|| -> io::Result<()> {
        fs::hard_link(&voltages_temporary, voltages_target)?;
        if let Err(error) = fs::hard_link(&metrics_temporary, metrics_target) {
            let _ = fs::remove_file(voltages_target);
            return Err(error);
        }
        Ok(())
    })();
    let _ = fs::remove_file(&metrics_temporary);
    let _ = fs::remove_file(&voltages_temporary);
    publish_result
        .map_err(|error| format!("could not publish benchmark outputs atomically: {error}"))
}

fn execute(cli: &Cli) -> Result<(), String> {
    let input = fs::read_to_string(&cli.input)
        .map_err(|error| format!("could not read {}: {error}", cli.input.display()))?;
    let pdn = parse_openroad_spice(&input)
        .map_err(|error| format!("could not parse {}: {error}", cli.input.display()))?;
    let (record, voltages) = match cli.method.reduced_method() {
        Some(preflight_method) => {
            let preflight = run_reduced_dc_reuse_preflight(&pdn, preflight_method, cli.threads)
                .map_err(|error| format!("reuse preflight failed: {error}"))?;
            let primary = match cli.method {
                BenchMethod::FaerCholesky => solve_reduced_dc_with_telemetry(
                    &pdn,
                    ReducedFactorization::Cholesky,
                    cli.threads,
                ),
                BenchMethod::FaerLu => {
                    solve_reduced_dc_with_telemetry(&pdn, ReducedFactorization::Lu, cli.threads)
                }
                BenchMethod::FullMna => unreachable!("reduced methods exclude full MNA"),
            }
            .map_err(|error| format!("primary reduced solve failed: {error}"))?;
            let voltages = primary.result.voltages.clone();
            (
                BenchRecord::reduced(cli.method, cli.threads, preflight, primary),
                voltages,
            )
        }
        None => {
            let netlist = static_pdn_as_mna_netlist(&pdn)?;
            let started = Instant::now();
            let voltages = solve_dc_at(&netlist, 0.0)
                .map_err(|error| format!("full-MNA baseline solve failed: {error}"))?;
            let record = BenchRecord::full_mna(cli.threads, started.elapsed().as_secs_f64());
            (record, voltages)
        }
    };
    let metrics = render_metrics(&record);
    let voltages = render_stable_voltages(&pdn, &voltages)?;
    write_outputs_atomically(
        &cli.metrics,
        metrics.as_bytes(),
        &cli.voltages,
        voltages.as_bytes(),
    )
}

fn main() {
    match parse_cli(env::args()).and_then(|cli| execute(&cli)) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("fixture_c_bench: {error}");
            process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{
        fs, process,
        sync::atomic::{AtomicU64, Ordering},
    };

    static TEMPORARY_DIRECTORY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn temporary_directory(label: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "powerscope-{label}-{}-{}",
            process::id(),
            TEMPORARY_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&directory).expect("temporary directory is new");
        directory
    }

    fn small_pdn() -> &'static str {
        "Vdd BPinNode_met5_0_0 0 DC 1.8\n\
         Rfeed BPinNode_met5_0_0 Node_met5_10_0 R=0.5\n\
         Iload Node_met5_10_0 0 DC 0.1\n\
         .END\n"
    }

    #[test]
    fn cli_accepts_exact_methods_and_rejects_unknown_or_zero_threads() {
        for method in ["faer-cholesky", "faer-lu", "full-mna"] {
            let cli = parse_cli([
                "fixture_c_bench",
                "--input",
                "network.sp",
                "--method",
                method,
                "--threads",
                "8",
                "--metrics",
                "metrics.txt",
                "--voltages",
                "voltages.txt",
            ])
            .expect("the documented method and explicit thread count parse");
            assert_eq!(cli.method.as_str(), method);
            assert_eq!(cli.threads, 8);
        }

        for retired_or_unknown in ["sprs-ldl", "other"] {
            let unknown = parse_cli([
                "fixture_c_bench",
                "--input",
                "network.sp",
                "--method",
                retired_or_unknown,
                "--threads",
                "1",
                "--metrics",
                "metrics.txt",
                "--voltages",
                "voltages.txt",
            ]);
            assert!(unknown.is_err(), "unsupported methods fail closed");
        }

        let zero_threads = parse_cli([
            "fixture_c_bench",
            "--input",
            "network.sp",
            "--method",
            "faer-cholesky",
            "--threads",
            "0",
            "--metrics",
            "metrics.txt",
            "--voltages",
            "voltages.txt",
        ]);
        assert!(zero_threads.is_err(), "zero threads fail closed");
    }

    #[test]
    fn reduced_run_writes_atomic_machine_records_and_sorted_hex_voltage_bits() {
        let directory = temporary_directory("fixture-c-bench-output");
        let input = directory.join("network.sp");
        let metrics = directory.join("metrics.txt");
        let voltages = directory.join("voltages.txt");
        fs::write(&input, small_pdn()).expect("small input is written");
        let cli = parse_cli([
            "fixture_c_bench",
            "--input",
            input.to_str().expect("temporary input is UTF-8"),
            "--method",
            "faer-cholesky",
            "--threads",
            "1",
            "--metrics",
            metrics.to_str().expect("temporary metrics path is UTF-8"),
            "--voltages",
            voltages.to_str().expect("temporary voltage path is UTF-8"),
        ])
        .expect("CLI parses");

        execute(&cli).expect("the checked reduced candidate completes");

        let voltage_text = fs::read_to_string(&voltages).expect("voltage file is atomic");
        assert_eq!(
            voltage_text,
            "0\t0000000000000000\nBPinNode_met5_0_0\t3ffccccccccccccd\nNode_met5_10_0\t3ffc000000000000\n",
            "voltage records sort by node and preserve exact f64 bits"
        );
        let voltage_hash = format!("{:x}", Sha256::digest(voltage_text.as_bytes()));
        assert_eq!(
            voltage_hash.len(),
            64,
            "only the stable voltage file is hash input"
        );

        let metrics_text = fs::read_to_string(&metrics).expect("metrics file is atomic");
        let parsed = parse_metrics(&metrics_text).expect("metrics are complete and finite");
        assert_eq!(parsed.method, BenchMethod::FaerCholesky);
        assert_eq!(parsed.unknowns, 1);
        assert_eq!(parsed.matrix_nonzeros, 1);
        assert_eq!(parsed.max_matrix_row_width, 1);
        assert!(
            (parsed.source_current_amps - 0.1).abs() <= 1e-12,
            "the child record carries the solved supply-current diagnostic"
        );
        assert!(
            parsed.current_balance_amps.abs() <= 1e-12,
            "the child record keeps the current balance in amperes"
        );
        assert!((parsed.source_power_watts - 0.18).abs() <= 1e-12);
        assert!((parsed.signed_sink_power_watts - 0.175).abs() <= 1e-12);
        assert!((parsed.resistor_loss_watts - 0.005).abs() <= 1e-12);
        assert!(
            parsed.power_balance_watts.abs() <= 1e-12,
            "the child record carries a true watt balance"
        );
        assert_eq!(parsed.symbolic_builds, 1);
        assert_eq!(parsed.numeric_factorizations, 2);
        assert!(parsed.symbolic_reuse);
        assert!(parsed.binding_combined_factor_seconds >= 0.0);
        assert!(
            fs::read_dir(&directory)
                .expect("temporary directory remains readable")
                .all(|entry| !entry
                    .expect("entry is readable")
                    .file_name()
                    .to_string_lossy()
                    .contains(".tmp-")),
            "successful output leaves no partial files"
        );

        fs::remove_dir_all(&directory).expect("temporary directory is removed");
    }

    #[test]
    fn metrics_parser_rejects_missing_duplicate_and_nonfinite_required_fields() {
        let record = BenchRecord::reduced_for_test();
        let complete = render_metrics(&record);
        assert!(
            parse_metrics(&complete).is_ok(),
            "the full record reconstructs"
        );

        let missing = complete.replacen("max_abs_residual\t", "removed\t", 1);
        assert!(
            parse_metrics(&missing).is_err(),
            "missing result evidence fails closed"
        );

        let duplicate = format!("{complete}unknowns\t1\n");
        assert!(
            parse_metrics(&duplicate).is_err(),
            "duplicate result evidence fails closed"
        );

        let nonfinite = complete.replacen(
            "max_abs_residual\t0000000000000000",
            "max_abs_residual\t7ff8000000000000",
            1,
        );
        assert!(
            parse_metrics(&nonfinite).is_err(),
            "non-finite numerical evidence fails closed"
        );
    }
}
