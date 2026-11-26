// tests/dc_vs_ngspice.rs
use droop::{mna::solve_dc_at, parse::parse};
use std::collections::BTreeMap;

/// A DC solve has no timestep and so no discretization error: both tools solve
/// the same linear system exactly. The gate's 2% budget exists for backward
/// Euler and does not apply here. Anything looser than this would hide a
/// stamping sign error.
const TOL_VOLTS: f64 = 1e-9;

fn reference(tag: &str) -> BTreeMap<String, f64> {
    let txt = std::fs::read_to_string("fixtures/dc/dc-reference.txt")
        .expect("run fixtures/dc/generate_dc.py first");
    txt.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.len() == 3 && f[0] == tag).then(|| (f[1].to_string(), f[2].parse().unwrap()))
        })
        .collect()
}

fn check(tag: &str, path: &str, t: f64) -> (usize, f64, String) {
    let net = parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let v = solve_dc_at(&net, t).unwrap();
    let refs = reference(tag);
    assert!(!refs.is_empty(), "no reference rows for fixture {tag}");
    let (mut worst, mut worst_node) = (0.0f64, String::new());
    let mut report = String::new();
    for (node, expected) in &refs {
        let id = net
            .node_id(node)
            .unwrap_or_else(|| panic!("{node} missing from {path}"));
        let err = (v[id] - expected).abs();
        report += &format!(
            "{tag} {node:<8} ref={expected:.12e} got={:.12e} err={err:.3e}\n",
            v[id]
        );
        if err > worst {
            worst = err;
            worst_node = node.clone();
        }
    }
    (
        refs.len(),
        worst,
        report + &format!("{tag} worst {worst:.3e} V at {worst_node}\n"),
    )
}

#[test]
fn dc_solve_matches_ngspice_on_both_synthetic_fixtures() {
    let (na, wa, ra) = check("A", "fixtures/a_single_node.cir", 400e-12);
    let (nb, wb, rb) = check("B", "fixtures/b_mesh10x10.cir", 400e-12);

    std::fs::create_dir_all("docs/benchmarks/results").unwrap();
    std::fs::write("docs/benchmarks/results/2026-08-20-dc-cross-check.txt",
        format!("# PowerScope DC cross-check against ngspice 47\n\
                 # Constant-current limit, sources evaluated on the pulse plateau (t=400 ps).\n\
                 # Tolerance {TOL_VOLTS:.0e} V absolute -- a DC solve has no discretization error.\n\
                 # fixture A: {na} nodes, fixture B: {nb} nodes\n#\n{ra}{rb}")).unwrap();

    assert!(
        wa < TOL_VOLTS,
        "fixture A worst error {wa:.3e} V exceeds {TOL_VOLTS:.0e}"
    );
    assert!(
        wb < TOL_VOLTS,
        "fixture B worst error {wb:.3e} V exceeds {TOL_VOLTS:.0e}"
    );
}
