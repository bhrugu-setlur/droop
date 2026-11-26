
#[cfg(test)]
pub(crate) fn diagnostic_cluster_groups(raw: &Curve, window: Window) -> serde_json::Value {
    let mut groups: Vec<(f64,f64)> = Vec::new();
    let mut candidates = Vec::new();
    for pair in raw.points().windows(2) {
        let (start,end)=(pair[0].t_s(),pair[1].t_s());
        if end < window.start_s() || start > window.end_s() {continue;}
        if end-start<=ESTIMATION_WIDTH_S && (pair[1].value()-pair[0].value()).abs()>CURRENT_LIMIT_A && exceeds_smooth_continuation(raw,pair,window).unwrap() {
            candidates.push((start,end,pair[0].value(),pair[1].value()));
            match groups.last_mut(){Some(group) if start-group.1<=TIME_LIMIT_S=>group.1=end,_=>groups.push((start,end))}
        }
    }
    let extra=aggregate_step_groups(raw,window,&groups).unwrap();
    serde_json::json!({"original_groups":groups,"aggregate_groups":extra,"qualifying_raw_intervals":candidates})
}
