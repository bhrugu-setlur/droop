#[test]
fn saved_calibration_attempt23_replay() {
    let (inputs, _) = inputs();
    let profile = parse_profile(&bytes("fixtures/cell-current/reference-profile-r2-calibration-discontinuous-excursion-timing-provisional.json"), &inputs).unwrap();
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    let owned = repository.join(".worktrees/native-calibration-excursion-timing-build/scratch/cell-current/calibration-20260912-r2-23");
    let native = repository.join(".worktrees/native-calibration-excursion-timing-build/scratch/cell-current-native-runs/calibration-20260912-r2-23");
    let root = Root::new();
    let attempt = evidence::new_attempt(&root.0, "offline-replay").unwrap();
    let mut budget = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
    let inventory = events::invocation_inventory(InvocationPhase::Calibration).unwrap();
    let mut traces = Vec::new();
    let mut checks = Vec::new();
    for (index, key) in inventory.keys().iter().enumerate().skip(2772).take(9) {
        let case = events::cases(&inputs, key.kind()).unwrap().into_iter().find(|case| case.id().event() == key.event() && case.id().slew_index() == key.slew_index() && case.id().load_index() == key.load_index()).unwrap();
        let base = r2_invocation_artifact_path(key).unwrap();
        let stdout = fs::read(owned.join(base.with_extension("stdout.txt"))).unwrap();
        let stderr = fs::read(owned.join(base.with_extension("stderr.txt"))).unwrap();
        let streams = retain_r2_diagnostic_streams(&attempt, key, &stdout, &stderr, &mut budget).unwrap();
        let direct = validate_retained_r2_diagnostics(&inputs, &profile, key, &stdout, &stderr, &streams, &attempt, &mut budget).unwrap();
        let effective = EffectiveSettingsEvidence::from_verified_r2_direct_source(&inputs, &profile, key.level(), direct).unwrap();
        let rendered = render_checked_deck(&inputs, &profile, &case, key.level() as usize).unwrap();
        let context = RunContext::from_canonical_invocation(rendered.into_invocation(), &inputs, &profile, effective).unwrap();
        let raw = fs::read(native.join(format!("call-{index:04}/trace.raw"))).unwrap();
        let trace = parse_retained_r2_trace(&raw, &case, &profile, &context, key, &attempt, &mut budget).unwrap();
        checks.push(serde_json::json!({"key":key,"reference_validation":format!("{:?}",crate::cell_current::trace::validate_reference_trace(&trace,&profile)),"measurement":format!("{:?}",crate::cell_current::metrics::measure(&trace,&profile))}));
        traces.push(trace);
    }
    let controls: [_;3] = std::array::from_fn(|level| crate::cell_current::trace::check_controls(&traces[level],&traces[3+level],&traces[6+level],&profile).unwrap());
    let levels = std::array::from_fn(|level| traces[level].clone());
    let result=crate::cell_current::metrics::check_refinement(&levels,&controls,&profile);
    let failure=result.unwrap_err().to_string();
    assert!(failure.contains("jump one-sided current difference exceeds its inclusive budget"));
    let window=profile.event_grid(levels[0].case_id().event()).unwrap().analysis_window();
    let mut reconstructions=Vec::new();
    let mut represented = Vec::new();
    let mut local_samples = Vec::new();
    for trace in &levels {
        let origin=trace.provenance().alignment_origin_s().unwrap();
        let mut corners=Vec::new();
        for input in trace.provenance().context().emitted_inputs().inputs() {
            for p in input.curve_v().points().windows(3) {
                if (p[0].value()==p[1].value()) != (p[1].value()==p[2].value()) {
                    let t=p[1].t_s()-origin;
                    if t>window.start_s() && t<window.end_s(){corners.push(t);}
                }
            }
        }
        corners.sort_by(f64::total_cmp);corners.dedup();
        let reconstructed=crate::cell_current::discontinuity::reconstruct_with_aggregate_steps(trace.supply_current_a(),window,&corners);
        local_samples.push(trace.supply_current_a().points().iter().filter(|p| p.t_s() > -0.3e-12 && p.t_s() < 0.2e-12).map(|p| (p.t_s(),p.value())).collect::<Vec<_>>());
        represented.push(reconstructed.as_ref().unwrap().clone());
        let raw_sampled=crate::cell_current::discontinuity::resample(trace.supply_current_a(),profile.event_grid(trace.case_id().event()).unwrap().time_grid_s(),crate::cell_current::model::MODEL_GRID_POINT_CAP);
        reconstructions.push(serde_json::json!({"corners":corners,"reconstruction":match reconstructed {Ok((_,r))=>serde_json::json!({"report":r}),Err(e)=>serde_json::json!({"error":e.to_string()})},"raw_adaptive_resampling":match raw_sampled {Ok(c)=>serde_json::json!({"points":c.points().len(),"error":crate::cell_current::metrics::absolute_current_difference(trace.supply_current_a(),&c,window).unwrap()}),Err(e)=>serde_json::json!({"error":e.to_string()})}}));
    }
    let pairs: Vec<_>=(0..2).map(|i|crate::cell_current::metrics::absolute_current_difference(levels[i].supply_current_a(),levels[i+1].supply_current_a(),window).unwrap()).collect();
    let curves: Vec<_>=levels.iter().zip(&represented).map(|(t,r)| serde_json::json!({"raw":t.supply_current_a().points().iter().map(|p|(p.t_s(),p.value())).collect::<Vec<_>>(),"represented":r.0.points().iter().map(|p|(p.t_s(),p.value())).collect::<Vec<_>>()})).collect();
    let record=serde_json::json!({"method":"Unchanged offline production replay of attempt 23 failed condition. No native invocation or altered acceptance limits.","curves":curves,"window":[window.start_s(),window.end_s()],"localized_raw_samples":local_samples,"checks":checks,"all_per_level_controls_passed":true,"refinement_failure":failure,"reconstructions":reconstructions,"raw_pair_errors":pairs});
    fs::write(repository.join("target/calibration-attempt23-diagnostic/production-replay.json"),serde_json::to_vec_pretty(&record).unwrap()).unwrap();
}
