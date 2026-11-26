/// Explicit component diagnostic only: no Trace provenance, controls, profile
/// admission, resampling or complete calibration result is manufactured here.
#[test]
#[ignore = "reads explicitly prepared diagnostic current curves; never runs ngspice"]
fn compare_diagnostic_current_curves() {
    use crate::cell_current::{discontinuity, metrics, Curve, Point, Window};
    let request = std::env::var("POWERSCOPE_COMPONENT_REQUEST").unwrap();
    let output = std::env::var("POWERSCOPE_COMPONENT_OUTPUT").unwrap();
    let input: serde_json::Value = serde_json::from_slice(&fs::read(request).unwrap()).unwrap();
    let mut curves = HashMap::new();
    for entry in input["curves"].as_array().unwrap() {
        let points: Vec<[f64; 2]> = serde_json::from_slice(
            &fs::read(entry["path"].as_str().unwrap()).unwrap(),
        ).unwrap();
        let curve = Curve::try_new(points.into_iter().map(|p| Point::try_new(p[0],p[1]).unwrap()).collect()).unwrap();
        let corners: Vec<f64> = serde_json::from_value(entry["corners"].clone()).unwrap();
        curves.insert(entry["name"].as_str().unwrap().to_owned(), (curve,corners));
    }
    let window = Window::try_new(-8e-9,8e-9).unwrap();
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(output).unwrap();
    for pair in input["pairs"].as_array().unwrap() {
        let a=pair[0].as_str().unwrap();let b=pair[1].as_str().unwrap();
        let (left,lc)=&curves[a];let (right,rc)=&curves[b];
        discontinuity::replay_diagnostics::take();
        let raw=metrics::absolute_current_difference(left,right,window).unwrap();
        let recon: Vec<_>=[(left,lc),(right,rc)].into_iter().map(|(c,k)| {
            match discontinuity::reconstruct_with_feature_crossings(c,window,k) {
                Ok((_,r))=>serde_json::json!({"ok":true,"report":r}),
                Err(e)=>serde_json::json!({"ok":false,"error":e.to_string()}),
            }
        }).collect();
        let comparison=if raw.0<=1e-6 {serde_json::json!({"ok":true,"basis":"raw"})}
        else {match discontinuity::compare_with_subfeatures(left,right,window,raw.0,[lc,rc]) {
            Ok(r)=>serde_json::json!({"ok":true,"basis":"revision14","report":r}),
            Err(e)=>serde_json::json!({"ok":false,"error":e.to_string()}),
        }};
        let result=serde_json::json!({"mode":"current-comparator component diagnostic only","pair":[a,b],"raw_maximum_a":raw.0,"integrated_absolute_difference_c":raw.1,"reconstruction":recon,"comparison":comparison,"peaks":discontinuity::replay_diagnostics::take()});
        writeln!(out,"{result}").unwrap();
    }
}
