// Solves the CPU droop estimate's clock-edge windows on the extracted VDD grid.
//
// Usage: cpu_droop GRID_SPICE EVENTS_JSON MODEL_DIR OUT_JSON [TABLES_DIR]
//        cpu_droop charges EVENTS_JSON MODEL_DIR OUT_JSON [TABLES_DIR]
//        cpu_droop curve MODEL_DIR EVENT_ID SLEW_S LOAD_F OUT_JSON
//
// GRID_SPICE is OpenROAD's `write_pg_spice` output (resistors, supply pins and
// cell attachment nodes); its static sinks are ignored. EVENTS_JSON (format
// droop-cpu-droop-events-v1) gives a capacitance per node, the step, the window
// length, and for each clock-edge window its cell switching events:
//   [node, start_s, "m", event_id, slew_s, load_f, ...]  accepted-model curve
//   [node, start_s, "c", table_id, slew_s, load_f, ...]  step 5 curve table
//   [node, start_s, "t", charge_c, width_s, 0, ...]      rough triangle
// Any later elements (the event builder adds the cell type) are ignored.
// Each event's current (drawn from its node) is integrated exactly onto the
// time steps; outside its defined span it is zero. MODEL_DIR is the accepted
// model's assembly folder; TABLES_DIR holds step 5's curve tables (needed only
// when events use them). Every window starts from the unloaded steady state
// and is solved with backward Euler on one factorization. The `charges` form
// instead writes every event's total charge, for attributing the estimate; the
// `curve` form writes one accepted-model curve, for step 5's tool check.
// With CPU_DROOP_TRACE_NODES naming a JSON list of grid node names, each window
// also records those nodes' voltages at every step ("traces"), for step 6.

use droop::cell_current::accepted::AcceptedModel;
use droop::char_tables::CurveTables;
use droop::netlist::{Element, Netlist};
use droop::openroad_spice::parse_openroad_spice;
use droop::transient::{TransientConfig, TransientSolver};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Instant;

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("cpu_droop: {message}");
    std::process::exit(2)
}

fn number(value: &Value, what: &str) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| fail(format!("{what} must be a number")))
}

/// The grid as a Droop netlist: resistors, supply voltages and node capacitances.
fn grid_netlist(grid_text: &str, capacitance: &Value) -> (Netlist, HashMap<String, usize>) {
    let pdn = parse_openroad_spice(grid_text).unwrap_or_else(|error| fail(error));
    // The grid reader already names ground "0" as node 0, as Droop does.
    let mut net = Netlist {
        node_names: pdn.node_names.clone(),
        ..Netlist::default()
    };
    let index: HashMap<String, usize> = net
        .node_names
        .iter()
        .enumerate()
        .map(|(k, name)| (name.clone(), k))
        .collect();
    for resistor in &pdn.resistors {
        net.elements.push(Element::Resistor {
            name: resistor.name.clone(),
            a: resistor.a,
            b: resistor.b,
            ohms: resistor.ohms,
        });
    }
    for supply in &pdn.fixed_voltages {
        net.elements.push(Element::VoltageSource {
            name: supply.name.clone(),
            pos: supply.node,
            neg: 0,
            volts: supply.volts,
        });
    }
    for (name, farads) in capacitance
        .as_object()
        .unwrap_or_else(|| fail("node_capacitance_f must be an object"))
    {
        let node = *index
            .get(name)
            .unwrap_or_else(|| fail(format!("capacitance names unknown node {name}")));
        net.elements.push(Element::Capacitor {
            name: format!("Cload_{node}"),
            a: node,
            b: 0,
            farads: number(farads, "capacitance"),
        });
    }
    (net, index)
}

/// Charge (C) of a PWL curve shifted by `start`, from its first point up to each
/// of the sorted `boundaries`; zero before the first point and constant after
/// the last.
fn charge_at(points: &[(f64, f64)], start: f64, boundaries: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(boundaries.len());
    let mut segment = 0usize;
    let mut done = 0.0;
    for &boundary in boundaries {
        let t = boundary - start;
        while segment + 1 < points.len() && points[segment + 1].0 <= t {
            let ((t0, i0), (t1, i1)) = (points[segment], points[segment + 1]);
            done += (t1 - t0) * (i0 + i1) / 2.0;
            segment += 1;
        }
        let partial = if segment + 1 < points.len() && points[segment].0 < t {
            let ((t0, i0), (t1, i1)) = (points[segment], points[segment + 1]);
            let i_t = i0 + (t - t0) / (t1 - t0) * (i1 - i0);
            (t - t0) * (i0 + i_t) / 2.0
        } else {
            0.0
        };
        out.push(done + partial);
    }
    out
}

/// Add a curve's mean current over each step (step k ends at sample k + 1).
fn add_step_means(points: &[(f64, f64)], start: f64, step_s: f64, means: &mut [f64]) {
    let boundaries: Vec<f64> = (0..=means.len()).map(|k| k as f64 * step_s).collect();
    let charge = charge_at(points, start, &boundaries);
    for (k, mean) in means.iter_mut().enumerate() {
        *mean += (charge[k + 1] - charge[k]) / step_s;
    }
}

fn load_tables(folder: Option<&String>) -> Option<CurveTables> {
    folder.map(|folder| CurveTables::load(Path::new(folder)).unwrap_or_else(|error| fail(error)))
}

/// The curve of a step 5 table event.
fn table_curve(tables: Option<&CurveTables>, event: &Value) -> Vec<(f64, f64)> {
    let tables = tables.unwrap_or_else(|| fail("events use curve tables; give TABLES_DIR"));
    let id = event[3].as_u64().unwrap_or_else(|| fail("table id")) as usize;
    tables
        .curve(id, number(&event[4], "slew"), number(&event[5], "load"))
        .unwrap_or_else(|error| fail(format!("table event {event}: {error}")))
}

/// Total charge of every event, window by window, in the events file's order.
fn write_charges(events_path: &str, model_dir: &str, out: &str, tables_dir: Option<&String>) {
    let events: Value =
        serde_json::from_slice(&std::fs::read(events_path).unwrap_or_else(|error| fail(error)))
            .unwrap_or_else(|error| fail(error));
    let model = AcceptedModel::load(Path::new(model_dir)).unwrap_or_else(|error| fail(error));
    let tables = load_tables(tables_dir);
    let mut windows = Vec::new();
    for window in events["windows"]
        .as_array()
        .unwrap_or_else(|| fail("windows must be a list"))
    {
        let charges: Vec<f64> = window["events"]
            .as_array()
            .unwrap_or_else(|| fail("events must be a list"))
            .iter()
            .map(|event| match event[2].as_str() {
                Some("m") => {
                    let id = event[3].as_u64().unwrap_or_else(|| fail("event id")) as u16;
                    let points = model
                        .curve(id, number(&event[4], "slew"), number(&event[5], "load"))
                        .unwrap_or_else(|error| fail(format!("model event {event}: {error}")));
                    let end = points.last().map_or(0.0, |point| point.0);
                    charge_at(&points, 0.0, &[end])[0]
                }
                Some("c") => {
                    let tables = tables
                        .as_ref()
                        .unwrap_or_else(|| fail("events use curve tables; give TABLES_DIR"));
                    let id = event[3].as_u64().unwrap_or_else(|| fail("table id")) as usize;
                    tables
                        .charge(id, number(&event[4], "slew"), number(&event[5], "load"))
                        .unwrap_or_else(|error| fail(format!("table event {event}: {error}")))
                }
                Some("t") => number(&event[3], "charge"),
                _ => fail(format!("unknown event kind in {event}")),
            })
            .collect();
        windows.push(json!({ "name": window["name"], "charges_c": charges }));
    }
    let out_value = json!({ "format": "droop-cpu-droop-charges-v1", "windows": windows });
    std::fs::write(out, serde_json::to_vec(&out_value).unwrap())
        .unwrap_or_else(|error| fail(error));
}

/// One accepted-model curve, as JSON points [[t_s, current_a], ...].
fn write_curve(model_dir: &str, event: &str, slew: &str, load: &str, out: &str) {
    let model = AcceptedModel::load(Path::new(model_dir)).unwrap_or_else(|error| fail(error));
    let parse = |text: &str, what: &str| -> f64 {
        text.parse()
            .unwrap_or_else(|_| fail(format!("{what} must be a number")))
    };
    let id: u16 = event
        .parse()
        .unwrap_or_else(|_| fail("EVENT_ID must be an integer"));
    let points = model
        .curve(id, parse(slew, "SLEW_S"), parse(load, "LOAD_F"))
        .unwrap_or_else(|error| fail(error));
    let out_value = json!({
        "format": "droop-accepted-curve-v1", "event": id, "slew_s": parse(slew, "SLEW_S"),
        "load_f": parse(load, "LOAD_F"), "points": points.iter().map(|(t, i)| json!([t, i])).collect::<Vec<_>>(),
    });
    std::fs::write(out, serde_json::to_vec(&out_value).unwrap())
        .unwrap_or_else(|error| fail(error));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if (args.len() == 5 || args.len() == 6) && args[1] == "charges" {
        if Path::new(&args[4]).exists() {
            fail("OUT_JSON must not exist");
        }
        write_charges(&args[2], &args[3], &args[4], args.get(5));
        return;
    }
    if args.len() == 7 && args[1] == "curve" {
        if Path::new(&args[6]).exists() {
            fail("OUT_JSON must not exist");
        }
        write_curve(&args[2], &args[3], &args[4], &args[5], &args[6]);
        return;
    }
    if args.len() != 5 && args.len() != 6 {
        fail("usage: cpu_droop GRID_SPICE EVENTS_JSON MODEL_DIR OUT_JSON [TABLES_DIR]");
    }
    if Path::new(&args[4]).exists() {
        fail("OUT_JSON must not exist");
    }
    let started = Instant::now();
    let grid_text = std::fs::read_to_string(&args[1]).unwrap_or_else(|error| fail(error));
    let events: Value =
        serde_json::from_slice(&std::fs::read(&args[2]).unwrap_or_else(|error| fail(error)))
            .unwrap_or_else(|error| fail(error));
    if events["format"] != "droop-cpu-droop-events-v1" {
        fail("events format must be droop-cpu-droop-events-v1");
    }
    let step_ps = events["step_ps"]
        .as_u64()
        .unwrap_or_else(|| fail("step_ps must be an integer"));
    let window_ps = events["window_ps"]
        .as_u64()
        .unwrap_or_else(|| fail("window_ps must be an integer"));
    let rail = number(&events["rail_v"], "rail_v");
    let step_s = step_ps as f64 * 1e-12;
    let (net, index) = grid_netlist(&grid_text, &events["node_capacitance_f"]);
    let config = TransientConfig::new(step_ps, window_ps).unwrap_or_else(|error| fail(error));
    let steps = config.sample_count() - 1;
    let solver = TransientSolver::new(&net, config).unwrap_or_else(|error| fail(error));
    let model = AcceptedModel::load(Path::new(&args[3])).unwrap_or_else(|error| fail(error));
    let tables = load_tables(args.get(5));
    let nodes = net.node_names.len();
    let traced: Vec<(String, usize)> = match std::env::var("CPU_DROOP_TRACE_NODES") {
        Ok(path) => {
            let names: Vec<String> = serde_json::from_slice(
                &std::fs::read(&path).unwrap_or_else(|error| fail(format!("{path}: {error}"))),
            )
            .unwrap_or_else(|error| fail(format!("{path}: {error}")));
            names
                .into_iter()
                .map(|name| {
                    let node = *index
                        .get(&name)
                        .unwrap_or_else(|| fail(format!("traced node {name} is not in the grid")));
                    (name, node)
                })
                .collect()
        }
        Err(_) => Vec::new(),
    };
    let windows = events["windows"]
        .as_array()
        .unwrap_or_else(|| fail("windows must be a list"));
    let solve_window = |window: &Value| -> (Value, Vec<f64>) {
        let window_started = Instant::now();
        // Ordered by node, so the charge total sums in the same order every run.
        let mut loads: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        let (mut model_events, mut table_events, mut rough_events) = (0usize, 0usize, 0usize);
        for event in window["events"]
            .as_array()
            .unwrap_or_else(|| fail("events must be a list"))
        {
            let name = event[0].as_str().unwrap_or_else(|| fail("event node"));
            let node = *index
                .get(name)
                .unwrap_or_else(|| fail(format!("event names unknown node {name}")));
            let start = number(&event[1], "event start");
            let points = match event[2].as_str() {
                Some("m") => {
                    model_events += 1;
                    let id = event[3].as_u64().unwrap_or_else(|| fail("event id")) as u16;
                    model
                        .curve(id, number(&event[4], "slew"), number(&event[5], "load"))
                        .unwrap_or_else(|error| fail(format!("model event {event}: {error}")))
                }
                Some("c") => {
                    table_events += 1;
                    table_curve(tables.as_ref(), event)
                }
                Some("t") => {
                    rough_events += 1;
                    let (charge, width) = (number(&event[3], "charge"), number(&event[4], "width"));
                    let peak = 2.0 * charge / width;
                    vec![(0.0, 0.0), (width / 2.0, peak), (width, 0.0)]
                }
                _ => fail(format!("unknown event kind in {event}")),
            };
            add_step_means(
                &points,
                start,
                step_s,
                loads.entry(node).or_insert_with(|| vec![0.0; steps]),
            );
        }
        let mut node_minimum = vec![f64::INFINITY; nodes];
        let mut lowest_by_step = Vec::with_capacity(steps + 1);
        let mut traces: Vec<Vec<f64>> = vec![Vec::with_capacity(steps + 1); traced.len()];
        let mut first = Vec::new();
        let mut last = Vec::new();
        solver
            .run_streaming_with_loads(
                |sample, currents| {
                    for (&node, means) in &loads {
                        currents[node] = means[sample - 1];
                    }
                },
                |sample, values| {
                    let mut lowest = (f64::INFINITY, 0usize);
                    for node in 1..nodes {
                        let v = values[node];
                        if v < node_minimum[node] {
                            node_minimum[node] = v;
                        }
                        if v < lowest.0 {
                            lowest = (v, node);
                        }
                    }
                    lowest_by_step.push(lowest);
                    for (trace, (_, node)) in traces.iter_mut().zip(&traced) {
                        trace.push(values[*node]);
                    }
                    if sample == 0 {
                        first = values[..nodes].to_vec();
                    }
                    if sample == steps {
                        last = values[..nodes].to_vec();
                    }
                    Ok(())
                },
            )
            .unwrap_or_else(|error| fail(error));
        let (worst_step, &(worst_v, worst_node)) = lowest_by_step
            .iter()
            .enumerate()
            .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))
            .unwrap();
        // Settling: how far the last sample still sits from the starting state.
        let final_spread = (1..nodes)
            .map(|node| (last[node] - first[node]).abs())
            .fold(0.0f64, f64::max);
        let charge: f64 = loads.values().flatten().sum::<f64>() * step_s;
        let result = json!({
            "name": window["name"],
            "model_events": model_events,
            "table_events": table_events,
            "rough_events": rough_events,
            "loaded_nodes": loads.len(),
            "charge_c": charge,
            "worst_node": net.node_names[worst_node],
            "worst_droop_v": rail - worst_v,
            "worst_time_ps": config.time_ps(worst_step).unwrap(),
            "final_spread_v": final_spread,
            "seconds": window_started.elapsed().as_secs_f64(),
            "lowest_by_step_v": lowest_by_step.iter().map(|(v, _)| *v).collect::<Vec<f64>>(),
            "traces_v": traced
                .iter()
                .map(|(name, _)| name.clone())
                .zip(traces.into_iter().map(|trace| json!(trace)))
                .collect::<serde_json::Map<String, Value>>(),
        });
        eprintln!(
            "window {} solved in {:.1} s",
            window["name"],
            window_started.elapsed().as_secs_f64()
        );
        (result, node_minimum)
    };
    // Windows are independent: worker threads share the model, the grid and its
    // factorization (one copy of each) and take windows in turn.
    let threads = std::env::var("CPU_DROOP_THREADS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let solved = std::sync::Mutex::new(vec![None; windows.len()]);
    let overall = std::sync::Mutex::new(vec![0.0f64; nodes]);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if k >= windows.len() {
                    break;
                }
                let (result, node_minimum) = solve_window(&windows[k]);
                let mut overall = overall.lock().unwrap();
                for node in 1..nodes {
                    overall[node] = overall[node].max(rail - node_minimum[node]);
                }
                solved.lock().unwrap()[k] = Some(result);
            });
        }
    });
    let results: Vec<Value> = solved
        .into_inner()
        .unwrap()
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let overall = overall.into_inner().unwrap();
    let node_droop: serde_json::Map<String, Value> = (1..nodes)
        .filter(|&node| overall[node] > 1e-6)
        .map(|node| (net.node_names[node].clone(), json!(overall[node])))
        .collect();
    let out = json!({
        "format": "droop-cpu-droop-solve-v1",
        "grid_nodes": nodes - 1,
        "grid_elements": net.elements.len(),
        "step_ps": step_ps,
        "window_ps": window_ps,
        "seconds": started.elapsed().as_secs_f64(),
        "windows": results,
        "node_max_droop_v": node_droop,
    });
    std::fs::write(&args[4], serde_json::to_vec(&out).unwrap()).unwrap_or_else(|error| fail(error));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_means_keep_the_charge_of_a_shifted_triangle() {
        // 2 fC triangle over 3 ps starting at 1.5 ps, on 1 ps steps.
        let points = [(0.0, 0.0), (1.5e-12, 4e-3 / 3.0), (3e-12, 0.0)];
        let mut means = vec![0.0; 6];
        add_step_means(&points, 1.5e-12, 1e-12, &mut means);
        let total: f64 = means.iter().sum::<f64>() * 1e-12;
        assert!((total - 2e-15).abs() < 1e-27, "{total:e}");
        assert_eq!(means[0], 0.0);
        assert!(means[1] > 0.0 && means[4] > 0.0 && means[5] == 0.0);
    }

    #[test]
    fn charge_is_zero_before_and_constant_after_the_curve() {
        let points = [(0.0, 1.0), (1.0, 1.0)];
        assert_eq!(
            charge_at(&points, 10.0, &[0.0, 10.0, 10.5, 11.0, 20.0]),
            vec![0.0, 0.0, 0.5, 1.0, 1.0]
        );
    }
}
