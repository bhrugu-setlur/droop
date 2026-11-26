use droop::{
    gate::{compare_fixture, FixtureComparison, ReferenceMetric},
    netlist::{Element, Netlist},
    parse::parse,
    transient::{TransientSolver, GATE_CONFIG},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const REFERENCE_PATH: &str = "fixtures/gate-reference.txt";
const NGSPICE_VERSION: &str = "47";
const A_PATH: &str = "fixtures/a_single_node.cir";
const B_PATH: &str = "fixtures/b_mesh10x10.cir";
const EVIDENCE_PATH: &str = "docs/benchmarks/results/2026-08-24-transient-cross-check.txt";

const A_SHA256: &str = "6d4ca1eb85fd2002e9b0062379a64eb00800b258d01877effd24974e7e6a2e6a";
const B_SHA256: &str = "a62ffb6e47adb00b5dc86440793440d0463322e4bc5601920a19aaef02aab3c7";
const REFERENCE_SHA256: &str = "f72c115a8a1ad8a5f2ed59ca83d4c3d12ed94abda99f3199b67ba654c4cdd88c";
const C_KEYS: [&str; 4] = [
    "total_power_W",
    "worstcase_IR_V",
    "average_IR_V",
    "percentage_drop",
];

static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

type DiagnosticResult<T> = Result<T, String>;

#[derive(Debug, Clone)]
struct ComputedHashes {
    fixture_a: Option<String>,
    fixture_b: Option<String>,
    reference: Option<String>,
}

#[derive(Debug, Clone)]
struct VerifiedInputs {
    fixture_a: String,
    fixture_b: String,
    reference: String,
}

#[derive(Debug, Clone)]
struct FrozenInputFailure {
    computed: ComputedHashes,
    errors: Vec<String>,
}

#[derive(Debug)]
struct References {
    a: Vec<ReferenceMetric>,
    b: Vec<ReferenceMetric>,
    c: BTreeMap<String, f64>,
}

#[derive(Debug)]
enum FixtureOutcome {
    Compared(FixtureComparison),
    Diagnostic(String),
}

impl FixtureOutcome {
    fn counts(&self) -> String {
        match self {
            Self::Compared(comparison) => format!(
                "nodes={} gated={}",
                comparison.rows.len(),
                comparison.gated_count(),
            ),
            Self::Diagnostic(_) => "nodes=unavailable gated=unavailable".into(),
        }
    }

    fn render(&self, tag: &str) -> String {
        match self {
            Self::Compared(comparison) => comparison.render_report(),
            Self::Diagnostic(error) => {
                format!("# fixture {tag}\n# diagnostic_error={error}\n")
            }
        }
    }
}

fn sha256(path: &str) -> DiagnosticResult<String> {
    let bytes = fs::read(path).map_err(|error| format!("could not read {path}: {error}"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn hash_or_error(path: &str, label: &str, errors: &mut Vec<String>) -> Option<String> {
    match sha256(path) {
        Ok(hash) => Some(hash),
        Err(error) => {
            errors.push(format!("could not compute {label} SHA-256: {error}"));
            None
        }
    }
}

fn check_declared_hash(
    label: &str,
    computed: Option<&str>,
    declared: &str,
    errors: &mut Vec<String>,
) {
    if let Some(computed) = computed {
        if computed != declared {
            errors.push(format!(
                "{label} SHA-256 does not match its frozen declaration"
            ));
        }
    }
}

fn verify_frozen_inputs() -> Result<VerifiedInputs, FrozenInputFailure> {
    let mut errors = Vec::new();
    let computed = ComputedHashes {
        fixture_a: hash_or_error(A_PATH, "fixture A", &mut errors),
        fixture_b: hash_or_error(B_PATH, "fixture B", &mut errors),
        reference: hash_or_error(REFERENCE_PATH, "reference", &mut errors),
    };

    check_declared_hash(
        "fixture A",
        computed.fixture_a.as_deref(),
        A_SHA256,
        &mut errors,
    );
    check_declared_hash(
        "fixture B",
        computed.fixture_b.as_deref(),
        B_SHA256,
        &mut errors,
    );
    check_declared_hash(
        "reference",
        computed.reference.as_deref(),
        REFERENCE_SHA256,
        &mut errors,
    );

    let verified = match (
        computed.fixture_a.as_ref(),
        computed.fixture_b.as_ref(),
        computed.reference.as_ref(),
    ) {
        (Some(fixture_a), Some(fixture_b), Some(reference)) => Some(VerifiedInputs {
            fixture_a: fixture_a.clone(),
            fixture_b: fixture_b.clone(),
            reference: reference.clone(),
        }),
        _ => None,
    };

    match (errors.is_empty(), verified) {
        (true, Some(verified)) => Ok(verified),
        (true, None) => Err(FrozenInputFailure {
            computed,
            errors: vec!["could not compute all frozen input hashes".into()],
        }),
        (false, _) => Err(FrozenInputFailure { computed, errors }),
    }
}

fn exact_frozen_header() -> String {
    format!("# FROZEN 2026-08-20. Produced by ngspice {NGSPICE_VERSION} from the frozen netlists.")
}

fn expected_a_nodes() -> BTreeSet<String> {
    ["n1".to_owned()].into_iter().collect()
}

fn expected_b_nodes() -> BTreeSet<String> {
    let mut nodes = BTreeSet::new();
    for row in 0..10 {
        for column in 0..10 {
            nodes.insert(format!("n{row}_{column}"));
        }
    }
    nodes
}

fn expected_c_keys() -> BTreeSet<String> {
    C_KEYS.iter().map(|key| (*key).to_owned()).collect()
}

fn parse_finite_number(field: &str, label: &str, line: &str) -> DiagnosticResult<f64> {
    let value = field
        .parse::<f64>()
        .map_err(|error| format!("bad {label} in `{line}`: {error}"))?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(format!("non-finite {label} in `{line}`"))
    }
}

fn parse_metric_row(
    fixture: &str,
    fields: &[&str],
    line_number: usize,
    line: &str,
    nodes: &mut BTreeSet<String>,
    metrics: &mut Vec<ReferenceMetric>,
) -> DiagnosticResult<()> {
    if fields.len() != 5 {
        return Err(format!(
            "fixture {fixture} reference row must have exactly five fields at line {line_number}: {line}"
        ));
    }
    let minimum_volts = parse_finite_number(fields[2], "minimum voltage", line)?;
    let droop_volts = parse_finite_number(fields[3], "droop voltage", line)?;
    let peak_seconds = parse_finite_number(fields[4], "peak time", line)?;
    let peak_ps = peak_seconds * 1e12;
    if !peak_ps.is_finite() {
        return Err(format!("non-finite peak time in picoseconds in `{line}`"));
    }
    if (1.8 - minimum_volts - droop_volts).abs() > 1e-9 {
        return Err(format!(
            "reference rail, minimum, and droop columns disagree: {line}"
        ));
    }

    let node = fields[1].to_owned();
    if !nodes.insert(node.clone()) {
        return Err(format!(
            "duplicate A/B node name `{node}` in fixture {fixture}"
        ));
    }
    metrics.push(ReferenceMetric::new(
        node,
        minimum_volts,
        droop_volts,
        peak_ps,
    ));
    Ok(())
}

fn parse_c_row(
    fields: &[&str],
    line_number: usize,
    line: &str,
    values: &mut BTreeMap<String, f64>,
) -> DiagnosticResult<()> {
    if fields.len() != 3 {
        return Err(format!(
            "fixture C reference row must have exactly three fields at line {line_number}: {line}"
        ));
    }
    let key = fields[1];
    if !C_KEYS.contains(&key) {
        return Err(format!(
            "unknown fixture C key `{key}` at line {line_number}"
        ));
    }
    let value = parse_finite_number(fields[2], "fixture C value", line)?;
    if values.insert(key.to_owned(), value).is_some() {
        return Err(format!(
            "duplicate fixture C key `{key}` at line {line_number}"
        ));
    }
    Ok(())
}

fn validate_exact_set(
    label: &str,
    actual: &BTreeSet<String>,
    expected: BTreeSet<String>,
) -> DiagnosticResult<()> {
    if actual == &expected {
        Ok(())
    } else {
        Err(format!(
            "{label} does not match frozen coverage: expected {expected:?}, got {actual:?}"
        ))
    }
}

fn parse_references(text: &str) -> DiagnosticResult<References> {
    let header = exact_frozen_header();
    if !text.lines().any(|line| line == header) {
        return Err(format!(
            "reference lacks exact frozen header line: {header}"
        ));
    }

    let mut a = Vec::new();
    let mut b = Vec::new();
    let mut a_nodes = BTreeSet::new();
    let mut b_nodes = BTreeSet::new();
    let mut c = BTreeMap::new();

    for (index, raw_line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields = line.split_whitespace().collect::<Vec<_>>();
        match fields[0] {
            "A" => parse_metric_row("A", &fields, line_number, line, &mut a_nodes, &mut a)?,
            "B" => parse_metric_row("B", &fields, line_number, line, &mut b_nodes, &mut b)?,
            "C" => parse_c_row(&fields, line_number, line, &mut c)?,
            tag => {
                return Err(format!(
                    "unknown reference row tag `{tag}` at line {line_number}: {line}"
                ))
            }
        }
    }

    validate_exact_set("fixture A node set", &a_nodes, expected_a_nodes())?;
    validate_exact_set("fixture B node set", &b_nodes, expected_b_nodes())?;
    let c_keys = c.keys().cloned().collect::<BTreeSet<_>>();
    validate_exact_set("fixture C key set", &c_keys, expected_c_keys())?;

    Ok(References { a, b, c })
}

fn load_references() -> DiagnosticResult<References> {
    let text = fs::read_to_string(REFERENCE_PATH)
        .map_err(|error| format!("could not read {REFERENCE_PATH}: {error}"))?;
    parse_references(&text)
}

fn rail_voltage(net: &Netlist) -> DiagnosticResult<f64> {
    let sources = net
        .elements
        .iter()
        .filter_map(|element| match element {
            Element::VoltageSource {
                pos, neg, volts, ..
            } => Some((*pos, *neg, *volts)),
            _ => None,
        })
        .collect::<Vec<_>>();
    if sources.len() != 1 {
        return Err(format!(
            "fixture must have exactly one voltage source, found {}",
            sources.len()
        ));
    }
    let (pos, neg, volts) = sources[0];
    if pos == 0 {
        return Err("supply positive terminal must not be ground".into());
    }
    if neg != 0 {
        return Err("supply negative terminal must be ground".into());
    }
    if volts != 1.8 {
        return Err(format!("fixture rail must be exactly 1.8 V, got {volts}"));
    }
    Ok(volts)
}

fn run_fixture(
    tag: &str,
    path: &str,
    references: &[ReferenceMetric],
) -> DiagnosticResult<FixtureComparison> {
    let source = fs::read_to_string(path)
        .map_err(|error| format!("fixture {tag} could not read {path}: {error}"))?;
    let net = parse(&source).map_err(|error| format!("fixture {tag} parse failed: {error}"))?;
    let rail = rail_voltage(&net).map_err(|error| format!("fixture {tag}: {error}"))?;
    let trace = TransientSolver::new(&net, GATE_CONFIG)
        .map_err(|error| format!("fixture {tag} solver setup failed: {error}"))?
        .run()
        .map_err(|error| format!("fixture {tag} transient solve failed: {error}"))?;

    if trace.sample_count() != 1501 {
        return Err(format!(
            "fixture {tag} must produce 1501 samples, got {}",
            trace.sample_count()
        ));
    }
    let initial = trace
        .sample(0)
        .ok_or_else(|| format!("fixture {tag} trace has no initial sample"))?;
    for reference in references {
        let node = net.node_id(&reference.node).ok_or_else(|| {
            format!(
                "fixture {tag} reference node {} is missing from {path}",
                reference.node
            )
        })?;
        let initial_voltage = initial.get(node).ok_or_else(|| {
            format!(
                "fixture {tag} initial sample is missing reference node {}",
                reference.node
            )
        })?;
        if (*initial_voltage - rail).abs() > 1e-12 {
            return Err(format!(
                "fixture {tag} reference node {} does not start at the rail",
                reference.node
            ));
        }
    }

    compare_fixture(tag, &trace, rail, references)
        .map_err(|error| format!("fixture {tag} comparison failed: {error}"))
}

fn fixture_outcome(result: DiagnosticResult<FixtureComparison>) -> FixtureOutcome {
    match result {
        Ok(comparison) => FixtureOutcome::Compared(comparison),
        Err(error) => FixtureOutcome::Diagnostic(error),
    }
}

fn evidence_preamble() -> String {
    format!(
        "# PowerScope day-3 transient cross-check\n\
         # crate=powerscope {}\n\
         # reference=ngspice {NGSPICE_VERSION}\n\
         # method=backward-euler step_ps={} stop_ps={} window_ps=0..={}\n\
         # droop_tolerance=max(0.02*reference,5.000000e-05V)\n\
         # peak_time_tolerance_ps=1.000 gated_threshold=reference*10>=fixture_max\n",
        env!("CARGO_PKG_VERSION"),
        GATE_CONFIG.step_ps,
        GATE_CONFIG.stop_ps,
        GATE_CONFIG.stop_ps,
    )
}

fn evidence(
    verified: &VerifiedInputs,
    a: Option<&FixtureOutcome>,
    b: Option<&FixtureOutcome>,
    diagnostics: &[String],
) -> String {
    let mut report = evidence_preamble();
    report.push_str("# input_status=verified\n");
    let a_counts = a
        .map(FixtureOutcome::counts)
        .unwrap_or_else(|| "nodes=unavailable gated=unavailable".into());
    let b_counts = b
        .map(FixtureOutcome::counts)
        .unwrap_or_else(|| "nodes=unavailable gated=unavailable".into());
    report.push_str(&format!(
        "# fixture_A_sha256={} {a_counts}\n",
        verified.fixture_a,
    ));
    report.push_str(&format!(
        "# fixture_B_sha256={} {b_counts}\n",
        verified.fixture_b,
    ));
    report.push_str(&format!("# reference_sha256={}\n", verified.reference));
    for diagnostic in diagnostics {
        report.push_str(&format!("# diagnostic_error={diagnostic}\n"));
    }
    if let Some(a) = a {
        report.push_str(&a.render("A"));
    }
    if let Some(b) = b {
        report.push_str(&b.render("B"));
    }
    report
}

fn computed_hash(hash: Option<&String>) -> &str {
    hash.map(String::as_str).unwrap_or("<unavailable>")
}

fn unverified_evidence(failure: &FrozenInputFailure) -> String {
    let mut report = evidence_preamble();
    report.push_str("# input_status=unverified\n");
    report.push_str(&format!(
        "# computed_fixture_A_sha256={}\n",
        computed_hash(failure.computed.fixture_a.as_ref())
    ));
    report.push_str(&format!(
        "# computed_fixture_B_sha256={}\n",
        computed_hash(failure.computed.fixture_b.as_ref())
    ));
    report.push_str(&format!(
        "# computed_reference_sha256={}\n",
        computed_hash(failure.computed.reference.as_ref())
    ));
    for error in &failure.errors {
        report.push_str(&format!("# diagnostic_error={error}\n"));
    }
    report
}

fn comparison_or_error<'a>(
    fixture: &str,
    outcome: &'a FixtureOutcome,
) -> DiagnosticResult<&'a FixtureComparison> {
    match outcome {
        FixtureOutcome::Compared(comparison) => Ok(comparison),
        FixtureOutcome::Diagnostic(error) => {
            Err(format!("fixture {fixture} did not compare: {error}"))
        }
    }
}

fn validate_comparisons(a: &FixtureOutcome, b: &FixtureOutcome) -> DiagnosticResult<()> {
    let a = comparison_or_error("A", a)?;
    let b = comparison_or_error("B", b)?;

    if a.rows.len() != 1 {
        return Err(format!(
            "fixture A must have one comparison row, got {}",
            a.rows.len()
        ));
    }
    if a.gated_count() != 1 {
        return Err(format!(
            "fixture A must have one gated row, got {}",
            a.gated_count()
        ));
    }
    if b.rows.len() != 100 {
        return Err(format!(
            "fixture B must have 100 comparison rows, got {}",
            b.rows.len()
        ));
    }
    if b.gated_count() != 49 {
        return Err(format!(
            "fixture B must have 49 gated rows, got {}",
            b.gated_count()
        ));
    }
    if !a.passes() || !b.passes() {
        return Err("one or more gated comparison rows failed".into());
    }
    Ok(())
}

fn create_unique_temp_file(destination: &Path) -> DiagnosticResult<(PathBuf, fs::File)> {
    let parent = destination
        .parent()
        .ok_or_else(|| "evidence destination has no parent directory".to_owned())?;
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "evidence destination has no UTF-8 filename".to_owned())?;

    for _ in 0..1024 {
        let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), sequence));
        match OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("could not create temporary evidence file: {error}")),
        }
    }

    Err("could not allocate a unique temporary evidence file".into())
}

fn write_evidence_to(destination: &Path, report: &str) -> DiagnosticResult<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| "evidence destination has no parent directory".to_owned())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("could not create evidence directory: {error}"))?;
    let (temporary, file) = create_unique_temp_file(destination)?;

    let write_result: DiagnosticResult<()> = (|| {
        let mut file = file;
        file.write_all(report.as_bytes())
            .map_err(|error| format!("could not write temporary evidence: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("could not sync temporary evidence: {error}"))?;
        drop(file);
        fs::rename(&temporary, destination)
            .map_err(|error| format!("could not atomically rename temporary evidence: {error}"))?;
        Ok(())
    })();

    match write_result {
        Ok(()) => Ok(()),
        Err(error) => match fs::remove_file(&temporary) {
            Ok(()) => Err(error),
            Err(cleanup_error) if cleanup_error.kind() == std::io::ErrorKind::NotFound => {
                Err(error)
            }
            Err(cleanup_error) => Err(format!(
                "{error}; could not clean temporary evidence file: {cleanup_error}"
            )),
        },
    }
}

fn persist_evidence(report: &str) -> DiagnosticResult<()> {
    write_evidence_to(Path::new(EVIDENCE_PATH), report)?;
    let written = fs::read_to_string(EVIDENCE_PATH)
        .map_err(|error| format!("could not read written evidence: {error}"))?;
    if written == report {
        Ok(())
    } else {
        Err("written evidence does not match the rendered report".into())
    }
}

fn validate_portable_report(report: &str) -> DiagnosticResult<()> {
    for forbidden in ["/Users/", "session", "commit="] {
        if report.contains(forbidden) {
            return Err(format!("report contains forbidden text `{forbidden}`"));
        }
    }
    Ok(())
}

fn write_report_or_panic(report: &str) {
    if let Err(error) = persist_evidence(report) {
        panic!("could not write transient diagnostic evidence: {error}");
    }
    if let Err(error) = validate_portable_report(report) {
        panic!("transient diagnostic evidence is not portable: {error}\n{report}");
    }
}

fn frozen_reference_text() -> String {
    fs::read_to_string(REFERENCE_PATH).unwrap()
}

fn rewrite_reference_line(
    text: &str,
    starts_with: &str,
    rewrite: impl FnOnce(&str) -> String,
) -> String {
    let line = text
        .lines()
        .find(|line| line.starts_with(starts_with))
        .unwrap();
    text.replacen(line, &rewrite(line), 1)
}

#[test]
fn reference_parser_rejects_duplicate_ab_node_names() {
    let text = frozen_reference_text();
    let duplicate = text.lines().find(|line| line.starts_with("B ")).unwrap();
    let error = parse_references(&format!("{text}\n{duplicate}\n")).unwrap_err();

    assert!(error.contains("duplicate"), "{error}");
}

#[test]
fn reference_parser_rejects_missing_b_nodes() {
    let text = frozen_reference_text();
    let missing = text
        .lines()
        .filter(|line| !line.starts_with("B n9_9 "))
        .collect::<Vec<_>>()
        .join("\n");
    let error = parse_references(&format!("{missing}\n")).unwrap_err();

    assert!(error.contains("fixture B node set"), "{error}");
}

#[test]
fn reference_parser_rejects_wrong_a_node_set() {
    let text = rewrite_reference_line(&frozen_reference_text(), "A n1 ", |line| {
        line.replacen("n1", "n2", 1)
    });
    let error = parse_references(&text).unwrap_err();

    assert!(error.contains("fixture A node set"), "{error}");
}

#[test]
fn reference_parser_rejects_mistyped_row_tags() {
    let text = rewrite_reference_line(&frozen_reference_text(), "A n1 ", |line| {
        line.replacen("A", "X", 1)
    });
    let error = parse_references(&text).unwrap_err();

    assert!(error.contains("unknown reference row tag"), "{error}");
}

#[test]
fn reference_parser_rejects_malformed_ab_field_counts() {
    let text = rewrite_reference_line(&frozen_reference_text(), "A n1 ", |line| {
        format!("{line} extra")
    });
    let error = parse_references(&text).unwrap_err();

    assert!(error.contains("five fields"), "{error}");
}

#[test]
fn reference_parser_requires_the_exact_frozen_header_line() {
    let text = frozen_reference_text().replacen(
        &exact_frozen_header(),
        "# FROZEN 2026-08-20. Produced by ngspice 47 from a mutable netlist.",
        1,
    );
    let error = parse_references(&text).unwrap_err();

    assert!(error.contains("exact frozen header"), "{error}");
}

#[test]
fn reference_parser_rejects_unknown_c_keys() {
    let text = rewrite_reference_line(&frozen_reference_text(), "C total_power_W ", |line| {
        line.replacen("total_power_W", "unexpected_C_key", 1)
    });
    let error = parse_references(&text).unwrap_err();

    assert!(error.contains("unknown fixture C key"), "{error}");
}

#[test]
fn reference_parser_requires_all_four_c_keys() {
    let text = frozen_reference_text()
        .lines()
        .filter(|line| !line.starts_with("C percentage_drop "))
        .collect::<Vec<_>>()
        .join("\n");
    let error = parse_references(&text).unwrap_err();

    assert!(error.contains("fixture C key set"), "{error}");
}

#[test]
fn frozen_inputs_have_the_declared_hashes_and_strict_coverage() {
    let verified = verify_frozen_inputs()
        .unwrap_or_else(|failure| panic!("{}", unverified_evidence(&failure)));
    assert_eq!(verified.fixture_a, A_SHA256);
    assert_eq!(verified.fixture_b, B_SHA256);
    assert_eq!(verified.reference, REFERENCE_SHA256);

    let references = load_references().unwrap();
    assert_eq!(references.a.len(), 1);
    assert_eq!(references.b.len(), 100);
    assert_eq!(references.c.len(), C_KEYS.len());
}

#[test]
fn unverified_evidence_labels_only_computed_hashes() {
    let failure = FrozenInputFailure {
        computed: ComputedHashes {
            fixture_a: Some("computed-a".into()),
            fixture_b: Some("computed-b".into()),
            reference: Some("computed-reference".into()),
        },
        errors: vec!["fixture A SHA-256 does not match its frozen declaration".into()],
    };
    let report = unverified_evidence(&failure);

    assert!(report.contains("computed_fixture_A_sha256=computed-a"));
    assert!(report.contains("computed_fixture_B_sha256=computed-b"));
    assert!(report.contains("computed_reference_sha256=computed-reference"));
    assert!(!report.contains(A_SHA256));
    assert!(!report.contains("expected"));
}

#[test]
fn evidence_renders_fixture_diagnostics() {
    let verified = verify_frozen_inputs().unwrap();
    let a = FixtureOutcome::Diagnostic("fixture A reference node n1 is missing".into());
    let report = evidence(
        &verified,
        Some(&a),
        None,
        &["reference structure error: missing fixture C key".into()],
    );

    assert!(report.contains("nodes=unavailable gated=unavailable"));
    assert!(report.contains("fixture A reference node n1 is missing"));
    assert!(report.contains("reference structure error: missing fixture C key"));
    assert!(report.contains(&format!("fixture_A_sha256={}", verified.fixture_a)));
    assert!(report.contains(&format!("fixture_B_sha256={}", verified.fixture_b)));
    assert!(report.contains(&format!("reference_sha256={}", verified.reference)));
}

struct TestDirectory {
    path: PathBuf,
}

impl TestDirectory {
    fn new() -> Self {
        let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "droop-transient-evidence-test-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self { path }
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn evidence_writer_renames_atomically_and_cleans_temporary_files_on_errors() {
    let directory = TestDirectory::new();
    let destination = directory.path.join("evidence.txt");
    write_evidence_to(&destination, "portable report\n").unwrap();
    assert_eq!(
        fs::read_to_string(&destination).unwrap(),
        "portable report\n"
    );

    let occupied_destination = directory.path.join("occupied");
    fs::create_dir(&occupied_destination).unwrap();
    let error =
        write_evidence_to(&occupied_destination, "will not replace a directory\n").unwrap_err();
    assert!(error.contains("rename"), "{error}");

    let names = fs::read_dir(&directory.path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<BTreeSet<_>>();
    assert!(names.contains("evidence.txt"));
    assert!(names.contains("occupied"));
    assert!(
        names.iter().all(|name| !name.ends_with(".tmp")),
        "{names:?}"
    );
}

#[test]
fn transient_solve_matches_ngspice_on_both_synthetic_fixtures() {
    let verified = match verify_frozen_inputs() {
        Ok(verified) => verified,
        Err(failure) => {
            let report = unverified_evidence(&failure);
            write_report_or_panic(&report);
            panic!("frozen input verification failed\n{report}");
        }
    };

    let references = match load_references() {
        Ok(references) => references,
        Err(error) => {
            let report = evidence(
                &verified,
                None,
                None,
                &[format!("reference structure error: {error}")],
            );
            write_report_or_panic(&report);
            panic!("reference structure validation failed\n{report}");
        }
    };
    let a = fixture_outcome(run_fixture("A", A_PATH, &references.a));
    let b = fixture_outcome(run_fixture("B", B_PATH, &references.b));
    let report = evidence(&verified, Some(&a), Some(&b), &[]);
    write_report_or_panic(&report);

    if let Err(error) = validate_comparisons(&a, &b) {
        panic!("transient comparison failed: {error}\n{report}");
    }
}
