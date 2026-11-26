// Checks Droop's grid-delivery deck against its frozen ngspice reference.
//
// The deck drives an RC mesh with saved cell supply-current curves from the
// accepted cell-current model. The rules were frozen in
// docs/development/grid-delivery-design.md before the reference was made:
// on every gated node (droop at least 10% of the largest), the peak droop and
// every 1 ps waveform sample must be within week-one's droop tolerance. Peak
// time is reported, not gated, because nodes see several similar dips.
use droop::{
    gate::{compare_fixture, ReferenceMetric},
    parse::parse,
    transient::{TransientConfig, TransientSolver},
};
use serde_json::Value;
use sha2::{Digest, Sha256};

const DECK_PATH: &str = "fixtures/grid-delivery/deck-1.cir";
const DECK_SHA256: &str = "7049eef9805d015db8b51b724e798781887084c9ec22c9cedc663c91ac11dc2c";
const REFERENCE_PATH: &str = "fixtures/grid-delivery/reference-1.json";
const RAIL_VOLTS: f64 = 1.8;
const STEP_PS: u64 = 1;
const STOP_PS: u64 = 3000;
const MESH_NODES: usize = 64;

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn number(value: &Value, what: &str) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("{what} must be a number"))
}

#[test]
fn grid_delivery_matches_the_frozen_ngspice_reference() {
    let deck = std::fs::read(DECK_PATH).expect("read the frozen deck");
    assert_eq!(sha256_hex(&deck), DECK_SHA256, "the deck is frozen");
    let reference: Value =
        serde_json::from_slice(&std::fs::read(REFERENCE_PATH).expect("read the ngspice reference"))
            .expect("the reference is JSON");
    assert_eq!(reference["format"], "droop-grid-delivery-reference-v1");
    assert_eq!(reference["deck_sha256"], DECK_SHA256);
    assert_eq!(
        reference["agreement"]["valid"], true,
        "the reference must agree with its half-step run"
    );
    let settings = &reference["settings"];
    assert_eq!(number(&settings["output_step_s"], "output step"), 1e-12);
    assert_eq!(number(&settings["stop_s"], "stop"), 3e-9);

    let net = parse(std::str::from_utf8(&deck).expect("the deck is text")).expect("parse deck");
    let config = TransientConfig::new(STEP_PS, STOP_PS).unwrap();
    let trace = TransientSolver::new(&net, config).unwrap().run().unwrap();

    let nodes = reference["nodes"].as_array().expect("reference nodes");
    assert_eq!(nodes.len(), MESH_NODES);
    let metrics: Vec<ReferenceMetric> = nodes
        .iter()
        .map(|node| {
            let minimum = number(&node["minimum_v"], "minimum");
            ReferenceMetric::new(
                node["node"].as_str().expect("node name"),
                minimum,
                RAIL_VOLTS - minimum,
                number(&node["minimum_time_s"], "minimum time") * 1e12,
            )
        })
        .collect();
    let comparison = compare_fixture("grid-delivery-1", &trace, RAIL_VOLTS, &metrics)
        .expect("compare peak droop");

    let mut report = String::from(
        "node gated ref_droop_V droop_error_V tolerance_V peak_time_error_ps \
         max_waveform_error_V at_ps pass\n",
    );
    let mut failures = Vec::new();
    let mut worst_share: f64 = 0.0;
    for row in &comparison.rows {
        let samples = nodes
            .iter()
            .find(|node| node["node"] == row.reference.node.as_str())
            .and_then(|node| node["samples_v"].as_array())
            .expect("reference samples");
        let measured = trace.node_trace(&row.reference.node).expect("Droop trace");
        assert_eq!(samples.len(), measured.len(), "same 1 ps output grid");
        let (mut waveform_error, mut at_ps) = (0.0f64, 0u64);
        for (sample, (expected, actual)) in samples.iter().zip(&measured).enumerate() {
            let error = (number(expected, "sample") - actual).abs();
            if error > waveform_error {
                waveform_error = error;
                at_ps = trace.time_ps(sample).unwrap();
            }
        }
        let pass = !row.gated || (row.droop_pass && waveform_error <= row.tolerance_volts);
        if row.gated {
            worst_share = worst_share
                .max(row.absolute_error_volts / row.tolerance_volts)
                .max(waveform_error / row.tolerance_volts);
        }
        if !pass {
            failures.push(row.reference.node.clone());
        }
        report.push_str(&format!(
            "{} {} {:.6e} {:.3e} {:.3e} {:.1} {:.3e} {} {}\n",
            row.reference.node,
            if row.gated { "yes" } else { "no" },
            row.reference.droop_volts,
            row.absolute_error_volts,
            row.tolerance_volts,
            row.time_error_ps,
            waveform_error,
            at_ps,
            if pass { "pass" } else { "FAIL" },
        ));
    }
    report.push_str(&format!(
        "gated {} of {}; largest gated error share {:.3}; outcome {}\n",
        comparison.gated_count(),
        comparison.rows.len(),
        worst_share,
        if failures.is_empty() { "PASS" } else { "FAIL" },
    ));
    println!("{report}");
    assert!(failures.is_empty(), "nodes outside tolerance: {failures:?}");
}
