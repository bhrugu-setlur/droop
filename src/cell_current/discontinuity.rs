//! Explicit one-sided current representation. See the revision-1 development
//! contract; this module never edits a raw trace or changes voltage stimulus.

use super::{Curve, Error, Point, Result, Window};

mod corner_steps;
#[cfg(test)]
pub(crate) use corner_steps::prototype as corner_step_prototype;
mod feature_timing;
#[cfg(test)]
pub(crate) mod finite_corner_prototype;
mod finite_corners;
pub(crate) mod subfeatures;

pub(crate) const CURRENT_LIMIT_A: f64 = 1e-6;
pub(crate) const TIME_LIMIT_S: f64 = 1e-13;
const ESTIMATION_WIDTH_S: f64 = 1e-15;
const RECONSTRUCTION_LIMIT_C: f64 = 1e-19;
const MAX_JUMPS: usize = 64;

#[derive(Clone, Copy)]
enum StepPolicy {
    Original,
    Aggregate,
    ClusterEdges,
    SupplementalTiming,
    WideFeatures,
    FeatureCrossings,
    Subfeatures,
    FiniteCorners,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Jump {
    pub(crate) time_s: f64,
    pub(crate) left_a: f64,
    pub(crate) right_a: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct RawExcursion {
    pub(crate) start_s: f64,
    pub(crate) end_s: f64,
    pub(crate) estimation_time_s: f64,
    pub(crate) estimated_amplitude_a: f64,
    /// Independently resolved timing only; the original classification is retained.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) crossing_time_s: Option<f64>,
    /// A single prescribed corner band was overlapped but could not contain the
    /// complete detected cluster. All raw samples were retained.
    #[serde(skip_serializing_if = "is_false")]
    pub(crate) retained_corner_overrun: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Reconstruction {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) raw_excursions: Option<Vec<RawExcursion>>,
    pub(crate) jumps: Vec<Jump>,
    pub(crate) absolute_residual_charge_c: f64,
    pub(crate) signed_residual_charge_c: f64,
    pub(crate) maximum_residual_current_a: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Comparison {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) prescribed_corner_pairs_s: Option<Vec<[f64; 2]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) raw_excursion_timing: Option<RawExcursionTiming>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) subfeature_timing: Option<subfeatures::SubfeatureTiming>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mixed: Option<MixedComparison>,
    pub(crate) maximum_smooth_difference_a: f64,
    pub(crate) maximum_jump_limit_difference_a: f64,
    pub(crate) maximum_jump_amplitude_difference_a: f64,
    pub(crate) maximum_jump_time_difference_s: f64,
    pub(crate) original_maximum_difference_a: f64,
    pub(crate) original_maximum_within_budget: bool,
}

/// Revision 8 preserves every raw sample while retaining independently detected
/// timing landmarks. These are not reconstructed jumps or jump-limit checks.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct RawExcursionTiming {
    pub(crate) matched_estimation_times_s: Vec<[f64; 2]>,
    pub(crate) matched_anchor_times_s: Vec<[f64; 2]>,
    pub(crate) unmatched_estimation_times_s: [Vec<f64>; 2],
    pub(crate) maximum_estimation_time_difference_s: f64,
    pub(crate) maximum_applied_time_difference_s: f64,
}

/// These diagnostics describe the pair comparison only. Unmatched features
/// retain raw knots; their jump amplitude/time checks are not performed.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct MixedComparison {
    pub(crate) matched_jump_times_s: Vec<[f64; 2]>,
    pub(crate) unmatched_raw_jump_times_s: [Vec<f64>; 2],
    pub(crate) pair_reconstruction: [Reconstruction; 2],
    /// Coarse/fine time pairs added for jumps classified at one level only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) unmatched_jump_alignment_s: Option<Vec<[f64; 2]>>,
}

/// All residual charge is integrated against the raw piecewise-linear curve;
/// cancellation and numerical overshoot cannot disappear from the charge gate.
pub(crate) fn reconstruct(raw: &Curve, window: Window) -> Result<(Curve, Reconstruction)> {
    reconstruct_impl(raw, window, false, &[], false, StepPolicy::Original, false)
}

pub(crate) fn reconstruct_with_local_slopes(
    raw: &Curve,
    window: Window,
) -> Result<(Curve, Reconstruction)> {
    reconstruct_impl(raw, window, true, &[], false, StepPolicy::Original, false)
}

/// Revision 4 uses independently prescribed input corners only when the entire
/// detected cluster fits the original fixed-width reconstruction band.
pub(crate) fn reconstruct_at_input_corners(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    reconstruct_with_corner_policy(raw, window, corners, false, StepPolicy::Original, false)
}

/// Revision 5 leaves unresolved finite excursions in the complete raw curve;
/// they receive no jump band and remain subject to the smooth-current bound.
pub(crate) fn reconstruct_with_raw_excursions(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    reconstruct_with_corner_policy(raw, window, corners, true, StepPolicy::Original, false)
}

/// Revision 7 also detects a monotone fast change split across small raw steps.
/// Existing candidates retain their original grouping and estimation policy.
pub(crate) fn reconstruct_with_aggregate_steps(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    reconstruct_with_corner_policy(raw, window, corners, true, StepPolicy::Aggregate, false)
}

/// Revision 9 extrapolates from the same half-femtosecond stencil spacing
/// outside the detected cluster edges. The reconstructed band stays fixed.
pub(crate) fn reconstruct_with_cluster_edges(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    reconstruct_with_corner_policy(raw, window, corners, true, StepPolicy::ClusterEdges, false)
}

/// Additional landmarks do not reconstruct a band or remove a raw sample.
/// Keep the resolved-jump classifier and its refusals exactly as revision 9.
pub(crate) fn reconstruct_with_supplemental_timing(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    supplemental_timing(raw, window, corners, false, false, false)
}

/// Revision 12 keeps every revision 10 landmark and adds one for each fast
/// change wider than the jump support, which revision 10 refused outright.
pub(crate) fn reconstruct_with_wide_feature_landmarks(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    supplemental_timing(raw, window, corners, true, false, false)
}

pub(crate) fn reconstruct_with_feature_crossings(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    supplemental_timing(raw, window, corners, true, true, false)
}

/// Recovery policy retains finite corner overruns without creating jump bands.
pub(crate) fn reconstruct_with_finite_corners(
    raw: &Curve,
    window: Window,
    corners: &[f64],
) -> Result<(Curve, Reconstruction)> {
    supplemental_timing(raw, window, corners, true, true, true)
}

fn supplemental_timing(
    raw: &Curve,
    window: Window,
    corners: &[f64],
    wide_feature_landmarks: bool,
    feature_crossings: bool,
    finite_corners: bool,
) -> Result<(Curve, Reconstruction)> {
    let (curve, mut report) = reconstruct_with_corner_policy(
        raw,
        window,
        corners,
        true,
        if finite_corners {
            StepPolicy::FiniteCorners
        } else {
            StepPolicy::ClusterEdges
        },
        wide_feature_landmarks,
    )?;
    let half = ESTIMATION_WIDTH_S / 2.0;
    let mut existing: Vec<_> = report
        .jumps
        .iter()
        .map(|jump| (jump.time_s - half, jump.time_s + half))
        .chain(
            report
                .raw_excursions
                .iter()
                .flatten()
                .map(|r| (r.start_s, r.end_s)),
        )
        .collect();
    existing.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A per-trace detection floor must be below the pair's error budget.
    // Half that budget detects independently significant smaller increments;
    // the complete pair comparison still enforces the full original budget.
    let groups = incremental_groups(raw, window, &existing, CURRENT_LIMIT_A / 2.0, true)?;
    let excursions = report
        .raw_excursions
        .as_mut()
        .expect("revision 9 retains raw excursions");
    for (start, end) in groups {
        // These optional raw landmarks need the same narrow, interior support.
        // Unqualified smaller features remain raw without a timing landmark.
        if end - start > ESTIMATION_WIDTH_S {
            continue;
        }
        // A supplemental landmark is optional: ambiguous prescribed-corner
        // support leaves this smaller feature raw and unanchored. The original
        // resolved-jump classifier above still rejects its own invalid bands.
        let Ok(time_s) = cluster_time(start, end, corners) else {
            continue;
        };
        let left = raw.value_at(start - half)?;
        let right = raw.value_at(end + half)?;
        let left_a = left
            + (left - raw.value_at(start - ESTIMATION_WIDTH_S)?)
                * ((time_s - (start - half)) / half);
        let right_a = right
            - (raw.value_at(end + ESTIMATION_WIDTH_S)? - right) * (((end + half) - time_s) / half);
        let amplitude = right_a - left_a;
        if !amplitude.is_finite() {
            return Err(Error::numeric(
                "nonfinite supplemental raw timing amplitude",
            ));
        }
        if amplitude == 0.0 || amplitude.abs() > CURRENT_LIMIT_A {
            continue;
        }
        excursions.push(RawExcursion {
            retained_corner_overrun: false,
            crossing_time_s: None,
            start_s: start,
            end_s: end,
            estimation_time_s: time_s,
            estimated_amplitude_a: amplitude,
        });
    }
    excursions.sort_by(|a, b| a.estimation_time_s.total_cmp(&b.estimation_time_s));
    if feature_crossings {
        feature_timing::retime(raw, corners, &mut report)?;
    }
    Ok((curve, report))
}

fn reconstruct_with_corner_policy(
    raw: &Curve,
    window: Window,
    corners: &[f64],
    retain_raw_excursions: bool,
    step_policy: StepPolicy,
    wide_feature_landmarks: bool,
) -> Result<(Curve, Reconstruction)> {
    if corners
        .iter()
        .any(|t| !t.is_finite() || *t <= window.start_s() || *t >= window.end_s())
        || corners.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(Error::case(
            "input corner anchors are not finite, ordered interior times",
        ));
    }
    reconstruct_impl(
        raw,
        window,
        true,
        corners,
        retain_raw_excursions,
        step_policy,
        wide_feature_landmarks,
    )
}

fn cluster_time(start: f64, end: f64, corners: &[f64]) -> Result<f64> {
    let half = ESTIMATION_WIDTH_S / 2.0;
    let mut associated = corners
        .iter()
        .copied()
        .filter(|corner| start <= corner + half && end >= corner - half);
    let Some(corner) = associated.next() else {
        return Ok(start + (end - start) / 2.0);
    };
    if associated.next().is_some() || start < corner - half || end > corner + half {
        return Err(Error::case(
            "current cluster cannot fit one input corner band",
        ));
    }
    Ok(corner)
}

/// A fast change wider than the jump support is timed at the single prescribed
/// input corner inside it, or at its own midpoint when it has none. Two corners
/// inside one feature leave its cause ambiguous and are refused.
fn wide_feature_time(start: f64, end: f64, corners: &[f64]) -> Result<f64> {
    let mut inside = corners.iter().filter(|c| (start..=end).contains(c));
    match (inside.next(), inside.next()) {
        (Some(corner), None) => Ok(*corner),
        (Some(_), Some(_)) => Err(Error::case(
            "wide current feature spans more than one input corner",
        )),
        _ => Ok(start + (end - start) / 2.0),
    }
}

fn reconstruct_impl(
    raw: &Curve,
    window: Window,
    local_slopes: bool,
    corners: &[f64],
    retain_raw_excursions: bool,
    step_policy: StepPolicy,
    wide_feature_landmarks: bool,
) -> Result<(Curve, Reconstruction)> {
    if !raw.jump_times().is_empty() {
        return Err(Error::case(
            "jump reconstruction requires a continuous raw trace",
        ));
    }
    raw.value_at(window.start_s())?;
    raw.value_at(window.end_s())?;
    let mut groups: Vec<(f64, f64)> = Vec::new();
    for pair in raw.points().windows(2) {
        let (start, end) = (pair[0].t_s(), pair[1].t_s());
        if end < window.start_s() || start > window.end_s() {
            continue;
        }
        if end - start <= ESTIMATION_WIDTH_S
            && (pair[1].value() - pair[0].value()).abs() > CURRENT_LIMIT_A
            && (!local_slopes || exceeds_smooth_continuation(raw, pair, window)?)
        {
            match groups.last_mut() {
                Some(group) if start - group.1 <= TIME_LIMIT_S => group.1 = end,
                _ => groups.push((start, end)),
            }
        }
    }
    if !matches!(step_policy, StepPolicy::Original) {
        let extra = aggregate_step_groups(raw, window, &groups)?;
        groups.extend(extra);
        groups.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    if groups.len() > MAX_JUMPS {
        return Err(Error::case("current jump count exceeds the fixed bound"));
    }
    let half = ESTIMATION_WIDTH_S / 2.0;
    let mut jumps = Vec::new();
    let mut raw_excursions = retain_raw_excursions.then(Vec::new);
    for (start, end) in groups {
        if end - start > ESTIMATION_WIDTH_S {
            // Revision 12: a fast change wider than the jump support stays raw and
            // keeps every sample. It only earns a timing landmark, so the paired
            // level can be aligned before the unchanged shape check.
            match (wide_feature_landmarks, &mut raw_excursions) {
                (true, Some(excursions)) => {
                    excursions.push(RawExcursion {
                        retained_corner_overrun: false,
                        crossing_time_s: None,
                        start_s: start,
                        end_s: end,
                        estimation_time_s: wide_feature_time(start, end, corners)?,
                        estimated_amplitude_a: raw.value_at(end)? - raw.value_at(start)?,
                    });
                    continue;
                }
                _ => return Err(Error::case("fast current cluster is not an isolated jump")),
            }
        }
        let finite_corners = matches!(step_policy, StepPolicy::FiniteCorners);
        #[cfg(test)]
        let finite_corners = finite_corners || finite_corner_prototype::enabled();
        if wide_feature_landmarks && finite_corners {
            if let Some(excursions) = &mut raw_excursions {
                if let Some(feature) = finite_corners::classify(raw, start, end, corners)? {
                    excursions.push(feature);
                    continue;
                }
            }
        }
        let time_s = cluster_time(start, end, corners).inspect_err(|_| {
            #[cfg(test)]
            replay_diagnostics::detail(serde_json::json!({
                "kind": "corner_band_refusal", "start_s": start, "end_s": end,
                "width_s": end - start,
                "nearby_corners_s": corners.iter().copied().filter(|c| (*c - start).abs() < TIME_LIMIT_S).collect::<Vec<_>>(),
                "nearby_raw_points": raw.points().iter().filter(|p| p.t_s() >= start - 2e-15 && p.t_s() <= end + 2e-15).map(|p| [p.t_s(), p.value()]).take(128).collect::<Vec<_>>(),
            }));
        })?;
        if time_s - ESTIMATION_WIDTH_S <= window.start_s()
            || time_s + ESTIMATION_WIDTH_S >= window.end_s()
            || jumps
                .last()
                .is_some_and(|previous: &Jump| time_s - previous.time_s <= 2.0 * ESTIMATION_WIDTH_S)
        {
            return Err(Error::case(
                "jump estimation bands overlap or reach a window boundary",
            ));
        }
        let (left_a, right_a) = if matches!(
            step_policy,
            StepPolicy::ClusterEdges | StepPolicy::FiniteCorners
        ) {
            // The near center-relative probe can lie in the numerical recovery
            // of a wide cluster. Reuse its independently detected outer edges;
            // never choose a stencil by comparing the resulting errors.
            if start - ESTIMATION_WIDTH_S <= window.start_s()
                || end + ESTIMATION_WIDTH_S >= window.end_s()
            {
                return Err(Error::case("cluster estimation reaches a window boundary"));
            }
            let left_time = start - half;
            let right_time = end + half;
            let left = raw.value_at(left_time)?;
            let right = raw.value_at(right_time)?;
            (
                left + (left - raw.value_at(start - ESTIMATION_WIDTH_S)?)
                    * ((time_s - left_time) / half),
                right
                    - (raw.value_at(end + ESTIMATION_WIDTH_S)? - right)
                        * ((right_time - time_s) / half),
            )
        } else {
            let left = raw.value_at(time_s - half)?;
            let right = raw.value_at(time_s + half)?;
            (
                left + (left - raw.value_at(time_s - ESTIMATION_WIDTH_S)?),
                right - (raw.value_at(time_s + ESTIMATION_WIDTH_S)? - right),
            )
        };
        if left_a.is_finite() && right_a.is_finite() && (right_a - left_a).abs() <= CURRENT_LIMIT_A
        {
            if let Some(excursions) = &mut raw_excursions {
                excursions.push(RawExcursion {
                    retained_corner_overrun: false,
                    crossing_time_s: None,
                    start_s: start,
                    end_s: end,
                    estimation_time_s: time_s,
                    estimated_amplitude_a: right_a - left_a,
                });
                // No reconstructed band is emitted: every original knot here
                // is retained by the same curve-building loop below.
                continue;
            }
        }
        if !left_a.is_finite()
            || !right_a.is_finite()
            || (right_a - left_a).abs() <= CURRENT_LIMIT_A
        {
            return Err(Error::case("fast current excursion has no resolved jump"));
        }
        jumps.push(Jump {
            time_s,
            left_a,
            right_a,
        });
    }
    reconstruct_selected(raw, window, jumps, raw_excursions)
}

/// Recover only previously unclassified, monotone changes. The two moving
/// indices visit each raw knot once; dense sampling must not cause a quadratic
/// search. Existing groups and their 100 fs neighborhoods are left unchanged.
fn aggregate_step_groups(
    raw: &Curve,
    window: Window,
    existing: &[(f64, f64)],
) -> Result<Vec<(f64, f64)>> {
    incremental_groups(raw, window, existing, CURRENT_LIMIT_A, false)
}

fn incremental_groups(
    raw: &Curve,
    window: Window,
    existing: &[(f64, f64)],
    threshold: f64,
    include_single_intervals: bool,
) -> Result<Vec<(f64, f64)>> {
    if existing.len() > MAX_JUMPS {
        return Err(Error::case("current jump count exceeds the fixed bound"));
    }
    let points = raw.points();
    let mut groups: Vec<(f64, f64)> = Vec::new();
    let mut start_index = 0;
    let mut direction = 0.0;
    for end_index in 1..points.len() {
        let delta = points[end_index].value() - points[end_index - 1].value();
        if delta != 0.0 {
            if delta.signum() != direction {
                start_index = end_index - 1;
            }
            direction = delta.signum();
        }
        while start_index < end_index
            && points[end_index].t_s() - points[start_index].t_s() > ESTIMATION_WIDTH_S
        {
            start_index += 1;
        }
        // Select the shortest suffix whose net change exceeds the same current
        // threshold. Never sum absolute changes across a reversal or a gap.
        while start_index + 1 < end_index
            && (points[end_index].value() - points[start_index + 1].value()).abs() > threshold
        {
            start_index += 1;
        }
        if end_index - start_index < 2 && !include_single_intervals {
            continue;
        }
        let pair = [points[start_index], points[end_index]];
        let (start, end) = (pair[0].t_s(), pair[1].t_s());
        if end < window.start_s()
            || start > window.end_s()
            || (pair[1].value() - pair[0].value()).abs() <= threshold
        {
            continue;
        }
        let next = existing.partition_point(|(_, finish)| *finish < start - TIME_LIMIT_S);
        if existing
            .get(next)
            .is_some_and(|(begin, _)| *begin <= end + TIME_LIMIT_S)
        {
            continue;
        }
        if include_single_intervals
            && (start - ESTIMATION_WIDTH_S <= window.start_s()
                || end + ESTIMATION_WIDTH_S >= window.end_s())
        {
            continue;
        }
        if exceeds_continuation_threshold(raw, &pair, window, threshold)? {
            match groups.last_mut() {
                Some(group) if start - group.1 <= TIME_LIMIT_S => group.1 = end,
                _ => groups.push((start, end)),
            }
            if existing.len() + groups.len() > MAX_JUMPS {
                return Err(Error::case("current jump count exceeds the fixed bound"));
            }
        }
    }
    Ok(groups)
}

// Reuse exactly the original reconstruction and full residual accounting for
// any selected subset. Unselected bands are rebuilt from the original raw knots.
fn reconstruct_selected(
    raw: &Curve,
    window: Window,
    jumps: Vec<Jump>,
    raw_excursions: Option<Vec<RawExcursion>>,
) -> Result<(Curve, Reconstruction)> {
    let half = ESTIMATION_WIDTH_S / 2.0;
    let mut points = vec![Point::try_new(
        window.start_s(),
        raw.value_at(window.start_s())?,
    )?];
    let mut jump_index = 0;
    for point in raw.points() {
        let time = point.t_s();
        if time <= window.start_s() || time >= window.end_s() {
            continue;
        }
        while jump_index < jumps.len() && time >= jumps[jump_index].time_s + half {
            append_jump(&mut points, raw, &jumps[jump_index], half)?;
            jump_index += 1;
        }
        if jump_index == jumps.len() || time < jumps[jump_index].time_s - half {
            // A raw knot equal to the just-emitted right boundary is redundant.
            if points.last().is_none_or(|previous| previous.t_s() != time) {
                points.push(*point);
            }
        }
    }
    while jump_index < jumps.len() {
        append_jump(&mut points, raw, &jumps[jump_index], half)?;
        jump_index += 1;
    }
    points.push(Point::try_new(
        window.end_s(),
        raw.value_at(window.end_s())?,
    )?);
    let curve = Curve::with_jumps(points)?;
    let (maximum_residual_current_a, absolute_residual_charge_c) =
        super::metrics::absolute_current_difference(raw, &curve, window)?;
    let signed_residual_charge_c = raw.integral(window)? - curve.integral(window)?;
    bounded(
        absolute_residual_charge_c,
        RECONSTRUCTION_LIMIT_C,
        "jump reconstruction absolute residual charge",
    )?;
    if !signed_residual_charge_c.is_finite() {
        return Err(Error::numeric(
            "nonfinite jump reconstruction signed charge",
        ));
    }
    Ok((
        curve,
        Reconstruction {
            raw_excursions,
            jumps,
            absolute_residual_charge_c,
            signed_residual_charge_c,
            maximum_residual_current_a,
        },
    ))
}

/// A steep continuous recovery must remain raw smooth data, not enlarge a jump
/// band. Both one-sided continuations must miss the observed interval increment
/// before revision 2 permits reconstruction. No current samples are filtered.
fn exceeds_smooth_continuation(raw: &Curve, pair: &[Point], window: Window) -> Result<bool> {
    exceeds_continuation_threshold(raw, pair, window, CURRENT_LIMIT_A)
}

fn exceeds_continuation_threshold(
    raw: &Curve,
    pair: &[Point],
    window: Window,
    threshold: f64,
) -> Result<bool> {
    let start = pair[0].t_s();
    let end = pair[1].t_s();
    if start - ESTIMATION_WIDTH_S <= window.start_s() || end + ESTIMATION_WIDTH_S >= window.end_s()
    {
        return Err(Error::case(
            "local current continuation reaches a window boundary",
        ));
    }
    let half = ESTIMATION_WIDTH_S / 2.0;
    let left_slope =
        (raw.value_at(start - half)? - raw.value_at(start - ESTIMATION_WIDTH_S)?) / half;
    let right_slope = (raw.value_at(end + ESTIMATION_WIDTH_S)? - raw.value_at(end + half)?) / half;
    let delta = pair[1].value() - pair[0].value();
    let left_error = (delta - left_slope * (end - start)).abs();
    let right_error = (delta - right_slope * (end - start)).abs();
    if !left_error.is_finite() || !right_error.is_finite() {
        return Err(Error::numeric("nonfinite local current continuation"));
    }
    Ok(left_error > threshold && right_error > threshold)
}

fn append_jump(points: &mut Vec<Point>, raw: &Curve, jump: &Jump, half: f64) -> Result<()> {
    for (time, value) in [
        (jump.time_s - half, raw.value_at(jump.time_s - half)?),
        (jump.time_s, jump.left_a),
        (jump.time_s, jump.right_a),
        (jump.time_s + half, raw.value_at(jump.time_s + half)?),
    ] {
        points.push(Point::try_new(time, value)?);
    }
    Ok(())
}

/// Time mapping is used only for the smooth maximum. Raw integrated/energy
/// comparisons remain in physical time at the caller.
pub(crate) fn compare(
    left: &Curve,
    right: &Curve,
    window: Window,
    original_maximum_difference_a: f64,
) -> Result<Comparison> {
    compare_impl(left, right, window, original_maximum_difference_a, None)
}

fn compare_impl(
    left: &Curve,
    right: &Curve,
    window: Window,
    original_maximum_difference_a: f64,
    prescribed_corners: Option<[&[f64]; 2]>,
) -> Result<Comparison> {
    compare_with_anchors(
        left,
        right,
        window,
        original_maximum_difference_a,
        prescribed_corners,
        None,
        &[],
    )
}

fn compare_with_anchors(
    left: &Curve,
    right: &Curve,
    window: Window,
    original_maximum_difference_a: f64,
    prescribed_corners: Option<[&[f64]; 2]>,
    raw_excursion_timing: Option<RawExcursionTiming>,
    unmatched_alignment: &[[f64; 2]],
) -> Result<Comparison> {
    let a = left.jump_times();
    let b = right.jump_times();
    if a.len() != b.len() {
        return Err(Error::case("current jump topology differs"));
    }
    let mut report = Comparison {
        prescribed_corner_pairs_s: None,
        raw_excursion_timing,
        subfeature_timing: None,
        mixed: None,
        maximum_smooth_difference_a: 0.0,
        maximum_jump_limit_difference_a: 0.0,
        maximum_jump_amplitude_difference_a: 0.0,
        maximum_jump_time_difference_s: 0.0,
        original_maximum_difference_a,
        original_maximum_within_budget: original_maximum_difference_a <= CURRENT_LIMIT_A,
    };
    for (ta, tb) in a.iter().zip(&b) {
        let al = left.left_limit_at(*ta)?;
        let ar = left.value_at(*ta)?;
        let bl = right.left_limit_at(*tb)?;
        let br = right.value_at(*tb)?;
        #[cfg(test)]
        if (al - bl).abs().max((ar - br).abs()) > CURRENT_LIMIT_A {
            replay_diagnostics::detail(serde_json::json!({
                "kind": "jump_limit_failure", "times_s": [ta, tb],
                "coarse_limits_a": [al, ar], "fine_limits_a": [bl, br],
                "maximum_limit_difference_a": (al - bl).abs().max((ar - br).abs()),
            }));
        }
        if (ar - al).signum() != (br - bl).signum() {
            return Err(Error::case("current jump direction differs"));
        }
        report.maximum_jump_time_difference_s =
            report.maximum_jump_time_difference_s.max((ta - tb).abs());
        report.maximum_jump_limit_difference_a = report
            .maximum_jump_limit_difference_a
            .max((al - bl).abs())
            .max((ar - br).abs());
        report.maximum_jump_amplitude_difference_a = report
            .maximum_jump_amplitude_difference_a
            .max(((ar - al) - (br - bl)).abs());
    }
    bounded(
        report.maximum_jump_time_difference_s,
        TIME_LIMIT_S,
        "jump timing difference",
    )?;
    bounded(
        report.maximum_jump_limit_difference_a,
        CURRENT_LIMIT_A,
        "jump one-sided current difference",
    )?;
    bounded(
        report.maximum_jump_amplitude_difference_a,
        CURRENT_LIMIT_A,
        "jump amplitude difference",
    )?;
    let mut from = vec![window.start_s()];
    from.extend(a);
    from.push(window.end_s());
    let mut to = vec![window.start_s()];
    to.extend(b);
    to.push(window.end_s());
    if let Some(corners) = prescribed_corners {
        if corners[0].len() != corners[1].len()
            || corners.iter().any(|times| {
                times
                    .iter()
                    .any(|t| !t.is_finite() || *t <= window.start_s() || *t >= window.end_s())
                    || times.windows(2).any(|p| p[0] >= p[1])
            })
        {
            return Err(Error::case("prescribed input corner topology differs"));
        }
        let paired: Vec<_> = corners[0]
            .iter()
            .zip(corners[1])
            .map(|(a, b)| [*a, *b])
            .collect();
        for pair in &paired {
            bounded(
                (pair[0] - pair[1]).abs(),
                TIME_LIMIT_S,
                "prescribed input corner timing difference",
            )?;
        }
        let mut landmarks: Vec<_> = from.into_iter().zip(to).map(|(a, b)| [a, b]).collect();
        landmarks.extend(paired.iter().copied());
        if let Some(timing) = &report.raw_excursion_timing {
            landmarks.extend(timing.matched_anchor_times_s.iter().copied());
        }
        landmarks.extend(unmatched_alignment.iter().copied());
        landmarks.sort_by(|a, b| a[0].total_cmp(&b[0]));
        landmarks.dedup();
        if landmarks
            .windows(2)
            .any(|p| p[0][0] >= p[1][0] || p[0][1] >= p[1][1])
        {
            return Err(Error::case(
                "current jump mapping crosses a prescribed input corner",
            ));
        }
        (from, to) = landmarks.into_iter().map(|p| (p[0], p[1])).unzip();
        report.prescribed_corner_pairs_s = Some(paired);
    }
    if prescribed_corners.is_none() && !unmatched_alignment.is_empty() {
        return Err(Error::case(
            "unmatched jump alignment requires prescribed corner landmarks",
        ));
    }
    let mapped = map_curve(left, &from, &to)?;
    report.maximum_smooth_difference_a =
        super::metrics::absolute_current_difference(&mapped, right, window)?.0;
    #[cfg(test)]
    if report.maximum_smooth_difference_a > CURRENT_LIMIT_A {
        replay_diagnostics::record(
            &mapped,
            right,
            window,
            report.maximum_smooth_difference_a,
            [&from, &to],
        );
    }
    bounded(
        report.maximum_smooth_difference_a,
        CURRENT_LIMIT_A,
        "smooth current difference",
    )?;
    Ok(report)
}

/// Revision 6 changes only unequal-count comparisons. Classification and each
/// individual signature remain revision 5; equal-count failures never fall back.
pub(crate) fn compare_preserving_unmatched(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::Original,
        false,
        false,
    )
}

pub(crate) fn compare_with_aggregate_steps(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::Aggregate,
        false,
        false,
    )
}

pub(crate) fn compare_with_raw_excursion_timing(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::Aggregate,
        true,
        false,
    )
}

pub(crate) fn compare_with_cluster_edges(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::ClusterEdges,
        true,
        false,
    )
}

pub(crate) fn compare_with_supplemental_timing(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::SupplementalTiming,
        true,
        false,
    )
}

/// Revision 11: revision 10 plus time alignment of each jump classified at one
/// level only. Its counterpart is the other level's largest same-direction raw
/// sample interval inside the existing jump time limit. The feature stays raw
/// and the unchanged pointwise shape check still applies after alignment.
pub(crate) fn compare_with_unmatched_alignment(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::SupplementalTiming,
        true,
        true,
    )
}

/// Revision 12: revision 11 plus timing landmarks for fast changes wider than
/// the jump support. Those features keep every raw sample; only their time is
/// aligned, and the unchanged 1 microamp shape check still decides the pair.
pub(crate) fn compare_with_wide_feature_alignment(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::WideFeatures,
        true,
        true,
    )
}

/// Revision 13 changes only the timing of paired raw features whose half-amplitude
/// crossing is independently unique at both levels. Raw samples and limits remain.
pub(crate) fn compare_with_feature_crossings(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left,
        right,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::FeatureCrossings,
        true,
        true,
    )
}

pub(crate) fn compare_with_subfeatures(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left,
        right,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::Subfeatures,
        true,
        true,
    )
}

/// Keep revision-14 subfeature timing and all limits for the recovery profile.
pub(crate) fn compare_with_finite_corners(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_policy(
        left,
        right,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::FiniteCorners,
        true,
        true,
    )
}

/// Preserve independently unique half-amplitude timing for an isolated raw step.
/// Reconstruction, raw values and all limits remain those of finite-corner recovery.
pub(crate) fn compare_with_isolated_crossings(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    #[cfg(test)]
    let corner_step_ends = corner_steps::prototype::enabled();
    #[cfg(not(test))]
    let corner_step_ends = false;
    compare_with_crossing_policy(
        left,
        right,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::FiniteCorners,
        true,
        true,
        true,
        corner_step_ends,
    )
}

/// Revision 15, used only by the failed-point rerun's comparison policy:
/// revision 14 plus the corner step-end landmarks of `corner_steps`.
pub(crate) fn compare_with_corner_step_ends(
    left: &Curve,
    right: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
) -> Result<Comparison> {
    compare_with_crossing_policy(
        left,
        right,
        window,
        raw_maximum_a,
        corners,
        StepPolicy::FiniteCorners,
        true,
        true,
        true,
        true,
    )
}

fn compare_with_policy(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
    step_policy: StepPolicy,
    retain_excursion_timing: bool,
    align_unmatched: bool,
) -> Result<Comparison> {
    compare_with_crossing_policy(
        left_raw,
        right_raw,
        window,
        raw_maximum_a,
        corners,
        step_policy,
        retain_excursion_timing,
        align_unmatched,
        false,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn compare_with_crossing_policy(
    left_raw: &Curve,
    right_raw: &Curve,
    window: Window,
    raw_maximum_a: f64,
    corners: [&[f64]; 2],
    step_policy: StepPolicy,
    retain_excursion_timing: bool,
    align_unmatched: bool,
    preserve_isolated_crossings: bool,
    corner_step_ends: bool,
) -> Result<Comparison> {
    #[cfg(test)]
    let step_policy = if subfeatures::replay_override::enabled() {
        StepPolicy::Subfeatures
    } else {
        step_policy
    };
    let reconstruct = match step_policy {
        StepPolicy::Original => reconstruct_with_raw_excursions,
        StepPolicy::Aggregate => reconstruct_with_aggregate_steps,
        StepPolicy::ClusterEdges => reconstruct_with_cluster_edges,
        StepPolicy::SupplementalTiming => reconstruct_with_supplemental_timing,
        StepPolicy::WideFeatures => reconstruct_with_wide_feature_landmarks,
        StepPolicy::FiniteCorners => reconstruct_with_finite_corners,
        StepPolicy::FeatureCrossings | StepPolicy::Subfeatures => {
            reconstruct_with_feature_crossings
        }
    };
    let (left, a) = reconstruct(left_raw, window, corners[0])?;
    let (right, b) = reconstruct(right_raw, window, corners[1])?;
    let prescribed_corners = (!matches!(step_policy, StepPolicy::Original)).then_some(corners);
    let excursion_timing = if retain_excursion_timing {
        Some(pair_raw_excursions(&a, &b, corners)?)
    } else {
        None
    };
    // Only paired crossings resolved independently in both reconstructions are
    // eligible. Estimation midpoints and unmatched-step anchors are not promoted.
    let crossings: Vec<_> = excursion_timing
        .iter()
        .flat_map(|t| t.matched_anchor_times_s.iter())
        .filter(|pair| {
            preserve_isolated_crossings
                && [(&a, pair[0]), (&b, pair[1])].iter().all(|(r, time)| {
                    r.raw_excursions
                        .iter()
                        .flatten()
                        .filter(|e| e.crossing_time_s == Some(*time))
                        .count()
                        == 1
                })
        })
        .copied()
        .collect();
    let compare_selected = |left: &Curve,
                            right: &Curve,
                            corners: [&[f64]; 2],
                            timing: Option<RawExcursionTiming>,
                            unmatched: &[[f64; 2]]| {
        if matches!(
            step_policy,
            StepPolicy::Subfeatures | StepPolicy::FiniteCorners
        ) {
            if crossings.is_empty() {
                subfeatures::compare(
                    left,
                    right,
                    window,
                    raw_maximum_a,
                    corners,
                    timing,
                    unmatched,
                )
            } else {
                subfeatures::compare_preserving_crossings(
                    left,
                    right,
                    window,
                    raw_maximum_a,
                    corners,
                    timing,
                    unmatched,
                    &crossings,
                )
            }
        } else {
            compare_with_anchors(
                left,
                right,
                window,
                raw_maximum_a,
                prescribed_corners.map(|_| corners),
                timing,
                unmatched,
            )
        }
    };
    if a.jumps.len() == b.jumps.len() {
        return compare_selected(&left, &right, corners, excursion_timing, &[]);
    }
    let pairs = unique_jump_pairs(&a.jumps, &b.jumps)?;
    let matched_jump_times_s = pairs
        .iter()
        .map(|(i, j)| [a.jumps[*i].time_s, b.jumps[*j].time_s])
        .collect();
    let unmatched_raw_jump_times_s = [
        a.jumps
            .iter()
            .enumerate()
            .filter(|(i, _)| !pairs.iter().any(|(p, _)| p == i))
            .map(|(_, jump)| jump.time_s)
            .collect(),
        b.jumps
            .iter()
            .enumerate()
            .filter(|(j, _)| !pairs.iter().any(|(_, p)| p == j))
            .map(|(_, jump)| jump.time_s)
            .collect(),
    ];
    let mut alignment = Vec::new();
    if align_unmatched {
        // A jump already standing at a prescribed input corner is anchored by that
        // corner pair; adding a second landmark there would cross it.
        for (i, jump) in a.jumps.iter().enumerate() {
            if !pairs.iter().any(|(p, _)| *p == i) && !corners[0].contains(&jump.time_s) {
                alignment.push([jump.time_s, unmatched_counterpart(jump, right_raw)?]);
            }
        }
        for (j, jump) in b.jumps.iter().enumerate() {
            if !pairs.iter().any(|(_, q)| *q == j) && !corners[1].contains(&jump.time_s) {
                alignment.push([unmatched_counterpart(jump, left_raw)?, jump.time_s]);
            }
        }
    }
    let (left, left_report) = reconstruct_selected(
        left_raw,
        window,
        pairs.iter().map(|(i, _)| a.jumps[*i].clone()).collect(),
        a.raw_excursions,
    )?;
    let (right, right_report) = reconstruct_selected(
        right_raw,
        window,
        pairs.iter().map(|(_, j)| b.jumps[*j].clone()).collect(),
        b.raw_excursions,
    )?;
    let stepped = if corner_step_ends {
        Some(corner_steps::corners_with_step_ends(
            [left_raw, right_raw],
            [&a.jumps, &b.jumps],
            &pairs,
            corners,
        )?)
    } else {
        None
    };
    let compared_corners = stepped
        .as_ref()
        .map_or(corners, |times| [times[0].as_slice(), times[1].as_slice()]);
    let mut result = compare_selected(
        &left,
        &right,
        compared_corners,
        excursion_timing,
        &alignment,
    )?;
    result.mixed = Some(MixedComparison {
        matched_jump_times_s,
        unmatched_raw_jump_times_s,
        pair_reconstruction: [left_report, right_report],
        unmatched_jump_alignment_s: align_unmatched.then_some(alignment),
    });
    Ok(result)
}

/// The midpoint of the other level's largest raw sample interval that changes in
/// the jump's direction and lies wholly within the jump time limit. A missing
/// or tied counterpart is refused rather than guessed.
fn unmatched_counterpart(jump: &Jump, other: &Curve) -> Result<f64> {
    let direction = (jump.right_a - jump.left_a).signum();
    let points = other.points();
    let lo = points.partition_point(|p| p.t_s() < jump.time_s - TIME_LIMIT_S);
    let hi = points.partition_point(|p| p.t_s() <= jump.time_s + TIME_LIMIT_S);
    let mut best: Option<(f64, f64)> = None;
    let mut tied = false;
    for pair in points[lo..hi].windows(2) {
        let change = (pair[1].value() - pair[0].value()) * direction;
        if !change.is_finite() {
            return Err(Error::numeric(
                "nonfinite unmatched jump counterpart change",
            ));
        }
        let midpoint = pair[0].t_s() + (pair[1].t_s() - pair[0].t_s()) / 2.0;
        match best {
            _ if change <= 0.0 => {}
            Some((largest, _)) if change < largest => {}
            Some((largest, _)) if change == largest => tied = true,
            _ => {
                best = Some((change, midpoint));
                tied = false;
            }
        }
    }
    match best {
        None => Err(Error::case(
            "unmatched current jump has no same-direction counterpart",
        )),
        Some(_) if tied => Err(Error::case(
            "unmatched current jump counterpart is ambiguous",
        )),
        Some((_, time_s)) => Ok(time_s),
    }
}

fn pair_raw_excursions(
    a: &Reconstruction,
    b: &Reconstruction,
    corners: [&[f64]; 2],
) -> Result<RawExcursionTiming> {
    let raw_a = a.raw_excursions.as_deref().unwrap_or(&[]);
    let raw_b = b.raw_excursions.as_deref().unwrap_or(&[]);
    // Match by independently classified times, before measuring waveform errors.
    // A resolved jump is a competing candidate, never a spare raw anchor.
    let as_jumps = |raw: &[RawExcursion]| {
        raw.iter()
            .map(|r| Jump {
                time_s: r.estimation_time_s,
                left_a: 0.0,
                right_a: r.estimated_amplitude_a,
            })
            .collect::<Vec<_>>()
    };
    let pairs = unique_jump_pairs(&as_jumps(raw_a), &as_jumps(raw_b))?;
    for (i, j) in &pairs {
        if a.jumps
            .iter()
            .any(|p| (p.time_s - raw_b[*j].estimation_time_s).abs() <= TIME_LIMIT_S)
            || b.jumps
                .iter()
                .any(|p| (p.time_s - raw_a[*i].estimation_time_s).abs() <= TIME_LIMIT_S)
        {
            return Err(Error::case(
                "raw excursion timing match competes with a resolved jump",
            ));
        }
    }
    let matched_estimation_times_s: Vec<_> = pairs
        .iter()
        .map(|(i, j)| [raw_a[*i].estimation_time_s, raw_b[*j].estimation_time_s])
        .collect();
    let matched_anchor_times_s: Vec<_> = pairs
        .iter()
        .map(|(i, j)| {
            let left = &raw_a[*i];
            let right = &raw_b[*j];
            let estimates = [left.estimation_time_s, right.estimation_time_s];
            // The raw interval brackets the feature, not an exact physical timestamp.
            // Overlap does not resolve a relative shift. Preserve a common time there.
            // An existing independently prescribed source corner has priority.
            let prescribed = corners[0]
                .iter()
                .zip(corners[1])
                .any(|(a, b)| estimates == [*a, *b]);
            let start = left.start_s.max(right.start_s);
            let end = left.end_s.min(right.end_s);
            if !prescribed {
                if let (Some(a), Some(b)) = (left.crossing_time_s, right.crossing_time_s) {
                    return [a, b];
                }
            }
            if !prescribed && start <= end {
                let shared = start + (end - start) / 2.0;
                [shared, shared]
            } else {
                estimates
            }
        })
        .collect();
    let max_shift = |pairs: &[[f64; 2]]| {
        pairs
            .iter()
            .map(|p| (p[0] - p[1]).abs())
            .fold(0.0, f64::max)
    };
    let maximum_estimation_time_difference_s = max_shift(&matched_estimation_times_s);
    let maximum_applied_time_difference_s = max_shift(&matched_anchor_times_s);
    bounded(
        maximum_estimation_time_difference_s,
        TIME_LIMIT_S,
        "raw excursion timing difference",
    )?;
    bounded(
        maximum_applied_time_difference_s,
        TIME_LIMIT_S,
        "raw excursion applied timing difference",
    )?;
    Ok(RawExcursionTiming {
        matched_estimation_times_s,
        matched_anchor_times_s,
        maximum_estimation_time_difference_s,
        maximum_applied_time_difference_s,
        unmatched_estimation_times_s: [
            raw_a
                .iter()
                .enumerate()
                .filter(|(i, _)| !pairs.iter().any(|(p, _)| p == i))
                .map(|(_, r)| r.estimation_time_s)
                .collect(),
            raw_b
                .iter()
                .enumerate()
                .filter(|(j, _)| !pairs.iter().any(|(_, q)| q == j))
                .map(|(_, r)| r.estimation_time_s)
                .collect(),
        ],
    })
}

fn unique_jump_pairs(a: &[Jump], b: &[Jump]) -> Result<Vec<(usize, usize)>> {
    let mut pairs = Vec::new();
    // Pair by time alone, before looking at direction or any current errors.
    // Ambiguity and opposite directions must not turn into a raw fallback.
    for (i, left) in a.iter().enumerate() {
        for (j, right) in b.iter().enumerate() {
            if (left.time_s - right.time_s).abs() <= TIME_LIMIT_S {
                if pairs.iter().any(|(p, q)| *p == i || *q == j) {
                    return Err(Error::case("current jump matching is ambiguous"));
                }
                pairs.push((i, j));
            }
        }
    }
    if pairs.windows(2).any(|p| p[0].1 >= p[1].1) {
        return Err(Error::case("current jump matching reverses time order"));
    }
    for (i, j) in &pairs {
        if (a[*i].right_a - a[*i].left_a).signum() != (b[*j].right_a - b[*j].left_a).signum() {
            return Err(Error::case("current jump direction differs"));
        }
    }
    Ok(pairs)
}

fn map_curve(curve: &Curve, from: &[f64], to: &[f64]) -> Result<Curve> {
    let map = Curve::new(
        from.iter()
            .zip(to)
            .map(|(a, b)| Point::try_new(*a, *b))
            .collect::<Result<_>>()?,
    )?;
    // A prescribed corner need not already be a raw-current knot. Include every
    // map breakpoint so composing the two linear curves remains exact.
    let mut points = curve.points().to_vec();
    for time in from {
        if curve
            .points()
            .binary_search_by(|p| p.t_s().total_cmp(time))
            .is_err()
        {
            points.push(Point::try_new(*time, curve.value_at(*time)?)?);
        }
    }
    points.sort_by(|a, b| a.t_s().total_cmp(&b.t_s()));
    Curve::with_jumps(
        points
            .iter()
            .map(|p| Point::try_new(map.value_at(p.t_s())?, p.value()))
            .collect::<Result<_>>()?,
    )
}

/// Preserve jumps and refine each smooth interval at its worst original knot.
/// No sampled peak can be lost merely because the provisional grid missed it.
pub(crate) fn resample(curve: &Curve, grid: &[f64], point_cap: usize) -> Result<Curve> {
    let mut times = grid.to_vec();
    times.extend(curve.jump_times());
    times.sort_by(f64::total_cmp);
    times.dedup();
    let mut points = Vec::new();
    for pair in times.windows(2) {
        let start = Point::try_new(pair[0], curve.value_at(pair[0])?)?;
        let end = Point::try_new(pair[1], curve.left_limit_at(pair[1])?)?;
        if points.last() != Some(&start) {
            points.push(start);
        }
        let mut intervals = vec![(start, end)];
        while let Some((a, b)) = intervals.pop() {
            let lo = curve.points().partition_point(|p| p.t_s() <= a.t_s());
            let hi = curve.points().partition_point(|p| p.t_s() < b.t_s());
            let worst = curve.points()[lo..hi]
                .iter()
                .map(|p| {
                    let value = a.value()
                        + (b.value() - a.value()) * ((p.t_s() - a.t_s()) / (b.t_s() - a.t_s()));
                    (*p, (p.value() - value).abs())
                })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((middle, error)) = worst.filter(|(_, error)| *error > CURRENT_LIMIT_A) {
                if !error.is_finite() {
                    return Err(Error::numeric("nonfinite current resampling error"));
                }
                intervals.push((middle, b));
                intervals.push((a, middle));
            } else {
                points.push(b);
            }
            if points.len() + intervals.len() > point_cap {
                return Err(Error::case(
                    "jump signature exceeds the existing model point cap",
                ));
            }
        }
    }
    let sampled = Curve::with_jumps(points)?;
    let window = Window::try_new(grid[0], grid[grid.len() - 1])?;
    bounded(
        super::metrics::absolute_current_difference(curve, &sampled, window)?.0,
        CURRENT_LIMIT_A,
        "jump signature resampling difference",
    )?;
    Ok(sampled)
}

fn bounded(value: f64, limit: f64, field: &str) -> Result<()> {
    if !value.is_finite() || value > limit {
        Err(Error::case(format!("{field} exceeds its inclusive budget")))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(points: &[(f64, f64)]) -> Curve {
        Curve::with_jumps(
            points
                .iter()
                .map(|(t, y)| Point::try_new(*t, *y).unwrap())
                .collect(),
        )
        .unwrap()
    }

    #[test]
    fn supplemental_timing_detects_small_single_and_split_features_without_reconstruction() {
        let window = Window::try_new(-10e-12, 10e-12).unwrap();
        for sign in [-1.0, 1.0] {
            for split in [false, true] {
                let mut points = vec![(-10e-12, 0.0), (0.0, 0.0)];
                if split {
                    points.push((0.05e-15, sign * 0.375e-6));
                }
                points.extend([(0.1e-15, sign * 0.75e-6), (10e-12, sign * 0.75e-6)]);
                let raw = curve(&points);
                let old = reconstruct_with_cluster_edges(&raw, window, &[]).unwrap();
                let new = reconstruct_with_supplemental_timing(&raw, window, &[]).unwrap();
                assert_eq!(new.0, raw);
                assert_eq!(new.0, old.0);
                assert_eq!(new.1.jumps, old.1.jumps);
                assert_eq!(new.1.absolute_residual_charge_c, 0.0);
                assert!(old.1.raw_excursions.unwrap().is_empty());
                let landmarks = new.1.raw_excursions.unwrap();
                assert_eq!(landmarks.len(), 1);
                assert!((landmarks[0].estimated_amplitude_a - sign * 0.75e-6).abs() < 1e-20);
                assert!(landmarks[0].end_s - landmarks[0].start_s <= ESTIMATION_WIDTH_S);
            }
        }
        for amplitude in [0.49e-6, 0.5e-6] {
            let raw = curve(&[
                (-10e-12, 0.0),
                (0.0, 0.0),
                (0.1e-15, amplitude),
                (10e-12, amplitude),
            ]);
            assert!(reconstruct_with_supplemental_timing(&raw, window, &[])
                .unwrap()
                .1
                .raw_excursions
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn supplemental_timing_aligns_independent_features_but_keeps_shape_and_missing_peak_failures() {
        let window = Window::try_new(-10e-12, 10e-12).unwrap();
        let make = |shift: f64, peak: f64| {
            curve(&[
                (-10e-12, 0.0),
                (shift, 0.0),
                (shift + 0.05e-15, peak),
                (shift + 0.6e-15, -0.72e-6),
                (10e-12, -0.72e-6),
            ])
        };
        let a = make(2e-15, -0.75e-6);
        let b = make(0.0, -1.1e-6);
        let maximum = super::super::metrics::absolute_current_difference(&a, &b, window)
            .unwrap()
            .0;
        assert!(maximum > CURRENT_LIMIT_A);
        assert!(compare_with_cluster_edges(&a, &b, window, maximum, [&[], &[]]).is_err());
        let compared =
            compare_with_supplemental_timing(&a, &b, window, maximum, [&[], &[]]).unwrap();
        assert!(compared.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
        assert_eq!(
            compared
                .raw_excursion_timing
                .unwrap()
                .matched_anchor_times_s
                .len(),
            1
        );
        let flat = curve(&[(-10e-12, 0.0), (10e-12, 0.0)]);
        for (left, right) in [
            (a.clone(), make(0.0, -3e-6)),
            (flat, b.clone()),
            (make(200e-15, -0.75e-6), b),
        ] {
            let maximum = super::super::metrics::absolute_current_difference(&left, &right, window)
                .unwrap()
                .0;
            assert!(
                compare_with_supplemental_timing(&left, &right, window, maximum, [&[], &[]])
                    .is_err()
            );
        }
    }

    #[test]
    fn supplemental_timing_leaves_unsupported_corner_and_wide_landmarks_raw() {
        let window = Window::try_new(-10e-12, 10e-12).unwrap();
        let raw = curve(&[
            (-10e-12, 0.0),
            (0.4e-15, 0.0),
            (0.8e-15, 0.75e-6),
            (10e-12, 0.75e-6),
        ]);
        let result = reconstruct_with_supplemental_timing(&raw, window, &[0.0]).unwrap();
        assert_eq!(result.0, raw);
        assert!(result.1.raw_excursions.unwrap().is_empty());
        let raw = curve(&[
            (-10e-12, 0.0),
            (0.0, 0.0),
            (0.1e-15, 0.75e-6),
            (50e-15, 0.75e-6),
            (50.1e-15, 0.0),
            (10e-12, 0.0),
        ]);
        let result = reconstruct_with_supplemental_timing(&raw, window, &[]).unwrap();
        assert_eq!(result.0, raw);
        assert!(result.1.raw_excursions.unwrap().is_empty());
    }

    #[test]
    fn supplemental_timing_keeps_smooth_data_and_existing_width_and_count_guards() {
        let window = Window::try_new(-20e-12, 20e-12).unwrap();
        let smooth = curve(&[
            (-20e-12, -20e-3),
            (-2e-15, -2e-6),
            (-1e-15, -1e-6),
            (0.0, 0.0),
            (1e-15, 1e-6),
            (2e-15, 2e-6),
            (20e-12, 20e-3),
        ]);
        assert!(reconstruct_with_supplemental_timing(&smooth, window, &[])
            .unwrap()
            .1
            .raw_excursions
            .unwrap()
            .is_empty());
        let wide = curve(&[
            (-20e-12, 0.0),
            (0.0, 0.0),
            (0.6e-15, 2e-6),
            (1.2e-15, 4e-6),
            (20e-12, 4e-6),
        ]);
        assert!(reconstruct_with_cluster_edges(&wide, window, &[]).is_err());
        assert!(reconstruct_with_supplemental_timing(&wide, window, &[]).is_err());
        let mut points = vec![(-20e-12, 0.0)];
        for i in 0..65 {
            let time = -6e-12 + i as f64 * 200e-15;
            points.extend([
                (time, i as f64 * 0.75e-6),
                (time + 0.1e-15, (i + 1) as f64 * 0.75e-6),
            ]);
        }
        points.push((20e-12, 65.0 * 0.75e-6));
        let err = reconstruct_with_supplemental_timing(&curve(&points), window, &[]).unwrap_err();
        assert!(err.to_string().contains("count exceeds"));
    }

    #[test]
    fn cluster_estimation_uses_outer_continuation_and_keeps_the_fixed_raw_band() {
        let window = Window::try_new(-10e-12, 10e-12).unwrap();
        for sign in [-1.0, 1.0] {
            let raw = curve(&[
                (-10e-12, 0.0),
                (-0.4e-15, 0.0),
                (-0.1e-15, sign * 1.5e-6),
                (0.4e-15, sign * 3.0e-6),
                (0.8e-15, sign * 2.1e-6),
                (10e-12, sign * 2.1e-6),
            ]);
            let legacy = reconstruct_with_aggregate_steps(&raw, window, &[]).unwrap();
            let (represented, report) = reconstruct_with_cluster_edges(&raw, window, &[]).unwrap();
            assert_eq!(report.jumps.len(), 1);
            let jump = &report.jumps[0];
            assert_eq!(jump.time_s, 0.0);
            assert_eq!(jump.left_a, 0.0);
            assert!((jump.right_a - sign * 2.1e-6).abs() < 1e-18);
            assert!((legacy.1.jumps[0].right_a - jump.right_a).abs() > CURRENT_LIMIT_A);
            for point in raw.points().iter().filter(|p| p.t_s().abs() >= 0.5e-15) {
                assert_eq!(represented.value_at(point.t_s()).unwrap(), point.value());
            }
            for t in [-0.5e-15, 0.5e-15] {
                assert_eq!(represented.value_at(t).unwrap(), raw.value_at(t).unwrap());
            }
            let residual =
                super::super::metrics::absolute_current_difference(&raw, &represented, window)
                    .unwrap();
            assert_eq!(residual.1, report.absolute_residual_charge_c);
            assert!(residual.1 > 0.0 && residual.1 <= RECONSTRUCTION_LIMIT_C);
            assert_eq!(
                reconstruct_with_aggregate_steps(&raw, window, &[]).unwrap(),
                legacy
            );
            let sampled = resample(&represented, &[-10e-12, 10e-12], 100).unwrap();
            assert!(
                super::super::metrics::absolute_current_difference(&represented, &sampled, window)
                    .unwrap()
                    .0
                    <= CURRENT_LIMIT_A
            );
        }
    }

    #[test]
    fn cluster_estimation_extrapolates_to_prescribed_time_and_keeps_refusals() {
        let w = Window::try_new(-10e-12, 10e-12).unwrap();
        let slope = 1e7;
        let raw = curve(&[
            (-10e-12, -10e-12 * slope),
            (-0.2e-15, -0.2e-15 * slope),
            (0.4e-15, 5e-6 + 0.4e-15 * slope),
            (10e-12, 5e-6 + 10e-12 * slope),
        ]);
        let (_, report) = reconstruct_with_cluster_edges(&raw, w, &[0.0]).unwrap();
        assert_eq!(report.jumps[0].time_s, 0.0);
        assert!(report.jumps[0].left_a.abs() < 1e-18);
        assert!((report.jumps[0].right_a - 5e-6).abs() < 1e-18);
        assert!(reconstruct_with_cluster_edges(&raw, w, &[0.1e-15, 0.2e-15]).is_err());
        let edge = curve(&[
            (-10e-12, 0.0),
            (-10e-12 + 0.5e-15, 0.0),
            (-10e-12 + 0.7e-15, 5e-6),
            (10e-12, 5e-6),
        ]);
        assert!(reconstruct_with_cluster_edges(&edge, w, &[]).is_err());
        let wide = curve(&[
            (-10e-12, 0.0),
            (0.0, 0.0),
            (0.1e-15, 5e-6),
            (10e-15, 5e-6),
            (10.1e-15, 10e-6),
            (10e-12, 10e-6),
        ]);
        assert!(reconstruct_with_cluster_edges(&wide, w, &[])
            .unwrap_err()
            .to_string()
            .contains("isolated"));
        let pulse = |a| curve(&[(-10e-12, 0.0), (0.0, 0.0), (0.1e-15, a), (10e-12, a)]);
        assert!(
            compare_with_cluster_edges(&pulse(5e-6), &pulse(6.1e-6), w, 1.1e-6, [&[], &[]])
                .is_err()
        );
        let mut many = vec![(-10e-12, 0.0)];
        for i in 0..65 {
            let t = i as f64 * 1e-12;
            let a = i as f64 * 5e-6;
            many.push((t, a));
            many.push((t + 0.1e-15, a + 5e-6));
        }
        many.push((100e-12, 65.0 * 5e-6));
        assert!(reconstruct_with_cluster_edges(
            &curve(&many),
            Window::try_new(-10e-12, 100e-12).unwrap(),
            &[]
        )
        .is_err());
        assert!(resample(&pulse(5e-6), &[-10e-12, 10e-12], 2).is_err());
    }

    #[test]
    fn cluster_estimation_preserves_unresolved_raw_excursions_and_shape_checks() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let pulse = |t, peak| {
            curve(&[
                (-1e-9, 0.0),
                (t, 0.0),
                (t + 0.1e-15, peak),
                (t + 0.2e-15, 0.5e-6),
                (1e-9, 0.5e-6),
            ])
        };
        let a = pulse(0.0, 3e-6);
        let b = pulse(50e-15, 3e-6);
        let (represented, report) = reconstruct_with_cluster_edges(&a, w, &[]).unwrap();
        assert_eq!(represented, a);
        assert!(report.jumps.is_empty());
        assert_eq!(report.raw_excursions.as_ref().unwrap().len(), 1);
        assert_eq!(report.absolute_residual_charge_c, 0.0);
        let compared = compare_with_cluster_edges(&a, &b, w, 3e-6, [&[], &[]]).unwrap();
        assert!(compared.maximum_smooth_difference_a < 0.01e-6);
        assert_eq!(
            compared
                .raw_excursion_timing
                .unwrap()
                .matched_anchor_times_s
                .len(),
            1
        );
        assert!(
            compare_with_cluster_edges(&a, &pulse(50e-15, 4.1e-6), w, 4.1e-6, [&[], &[]]).is_err()
        );
        assert!(
            compare_with_cluster_edges(&a, &pulse(101e-15, 3e-6), w, 3e-6, [&[], &[]]).is_err()
        );
        let zero = curve(&[(-1e-9, 0.0), (1e-9, 0.0)]);
        assert!(compare_with_cluster_edges(&a, &zero, w, 3e-6, [&[], &[]]).is_err());
    }

    #[test]
    fn raw_excursion_timing_aligns_retained_samples_without_hiding_shape_errors() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let pulse = |t, peak| {
            curve(&[
                (-1e-9, 0.0),
                (t, 0.0),
                (t + 0.1e-15, peak),
                (t + 0.2e-15, 0.5e-6),
                (1e-9, 0.5e-6),
            ])
        };
        let a = pulse(0.0, 3e-6);
        let b = pulse(50e-15, 3e-6);
        let raw_max = super::super::metrics::absolute_current_difference(&a, &b, w)
            .unwrap()
            .0;
        let representation = reconstruct_with_aggregate_steps(&a, w, &[]).unwrap();
        assert_eq!(representation.0, a);
        assert_eq!(representation.1.jumps.len(), 0);
        assert_eq!(representation.1.raw_excursions.as_ref().unwrap().len(), 1);
        assert!(compare_with_aggregate_steps(&a, &b, w, raw_max, [&[], &[]]).is_err());
        for (left, right) in [(&a, &b), (&b, &a)] {
            let cmp =
                compare_with_raw_excursion_timing(left, right, w, raw_max, [&[], &[]]).unwrap();
            assert!(cmp.maximum_smooth_difference_a < 0.01e-6);
            assert_eq!(
                cmp.raw_excursion_timing
                    .as_ref()
                    .unwrap()
                    .matched_estimation_times_s
                    .len(),
                1
            );
            assert!(
                (cmp.raw_excursion_timing
                    .unwrap()
                    .maximum_estimation_time_difference_s
                    - 50e-15)
                    .abs()
                    < 1e-25
            );
        }
        assert!(compare_with_raw_excursion_timing(
            &a,
            &pulse(50e-15, 4.1e-6),
            w,
            4.1e-6,
            [&[], &[]]
        )
        .is_err());
        let zero = curve(&[(-1e-9, 0.0), (1e-9, 0.0)]);
        assert!(compare_with_raw_excursion_timing(&a, &zero, w, 3e-6, [&[], &[]]).is_err());
        assert!(
            compare_with_raw_excursion_timing(&a, &pulse(101e-15, 3e-6), w, 3e-6, [&[], &[]])
                .is_err()
        );
        assert_eq!(
            reconstruct_with_aggregate_steps(&a, w, &[]).unwrap(),
            representation
        );
        assert_eq!(resample(&representation.0, &[-1e-9, 1e-9], 5).unwrap(), a);
        assert!(resample(&representation.0, &[-1e-9, 1e-9], 4).is_err());
        assert!(serde_json::to_value(
            compare_with_aggregate_steps(&a, &a, w, 0.0, [&[], &[]]).unwrap()
        )
        .unwrap()
        .get("raw_excursion_timing")
        .is_none());
        assert!(compare_with_raw_excursion_timing(
            &pulse(-20e-15, 3e-6),
            &pulse(20e-15, 3e-6),
            w,
            3e-6,
            [&[0.0], &[0.0]]
        )
        .unwrap_err()
        .to_string()
        .contains("crosses"));
    }

    #[test]
    fn raw_excursion_timing_rejects_ambiguous_opposite_and_competing_matches() {
        let report = |times: &[(f64, f64)]| Reconstruction {
            raw_excursions: Some(
                times
                    .iter()
                    .map(|(t, a)| RawExcursion {
                        retained_corner_overrun: false,
                        crossing_time_s: None,
                        start_s: *t - 0.1e-15,
                        end_s: *t + 0.1e-15,
                        estimation_time_s: *t,
                        estimated_amplitude_a: *a,
                    })
                    .collect(),
            ),
            jumps: vec![],
            absolute_residual_charge_c: 0.0,
            signed_residual_charge_c: 0.0,
            maximum_residual_current_a: 0.0,
        };
        let a = report(&[(0.0, 0.5e-6)]);
        let overlapping = report(&[(0.05e-15, 0.5e-6)]);
        let kept = pair_raw_excursions(&a, &overlapping, [&[], &[]]).unwrap();
        assert_eq!(kept.matched_estimation_times_s, vec![[0.0, 0.05e-15]]);
        assert_eq!(kept.maximum_applied_time_difference_s, 0.0);
        let common = kept.matched_anchor_times_s[0];
        assert_eq!(common[0], common[1]);
        assert!(common[0] >= -0.05e-15 && common[0] <= 0.1e-15);
        let prescribed = pair_raw_excursions(&a, &overlapping, [&[0.0], &[0.05e-15]]).unwrap();
        assert_eq!(prescribed.matched_anchor_times_s, vec![[0.0, 0.05e-15]]);
        assert_eq!(prescribed.maximum_applied_time_difference_s, 0.05e-15);

        assert_eq!(
            pair_raw_excursions(&a, &report(&[(TIME_LIMIT_S, 0.5e-6)]), [&[], &[]])
                .unwrap()
                .matched_estimation_times_s
                .len(),
            1
        );
        let unmatched =
            pair_raw_excursions(&a, &report(&[(1.01 * TIME_LIMIT_S, 0.5e-6)]), [&[], &[]]).unwrap();
        assert!(unmatched.matched_estimation_times_s.is_empty());
        assert_eq!(unmatched.unmatched_estimation_times_s[0], vec![0.0]);
        assert!(pair_raw_excursions(
            &a,
            &report(&[(-60e-15, 0.5e-6), (60e-15, 0.5e-6)]),
            [&[], &[]]
        )
        .is_err());
        assert!(pair_raw_excursions(&a, &report(&[(0.0, -0.5e-6)]), [&[], &[]]).is_err());
        let mut competing = report(&[(20e-15, 0.5e-6)]);
        competing.jumps.push(Jump {
            time_s: -90e-15,
            left_a: 0.0,
            right_a: 20e-6,
        });
        assert!(pair_raw_excursions(&a, &competing, [&[], &[]])
            .unwrap_err()
            .to_string()
            .contains("competes"));
        let extra = pair_raw_excursions(&a, &report(&[(0.0, 0.5e-6), (1e-12, 0.5e-6)]), [&[], &[]])
            .unwrap();
        assert_eq!(extra.matched_estimation_times_s, vec![[0.0, 0.0]]);
        assert_eq!(extra.unmatched_estimation_times_s, [vec![], vec![1e-12]]);
    }

    #[test]
    fn aggregate_steps_mapping_keeps_prescribed_corners_without_current_jumps() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let make = |jump_time| {
            curve(&[
                (-1e-9, 0.0),
                (-0.1e-15, 0.0),
                (0.1e-15, 5e-6),
                (jump_time, 5e-6),
                (jump_time, 25e-6),
                (1e-9, 25e-6),
            ])
        };
        let a = make(1e-12);
        let b = make(1e-12 + 0.1e-15);
        assert!(compare(&a, &b, w, 20e-6)
            .unwrap_err()
            .to_string()
            .contains("smooth current"));
        let anchored = compare_impl(&a, &b, w, 20e-6, Some([&[0.0], &[0.0]])).unwrap();
        assert_eq!(anchored.prescribed_corner_pairs_s, Some(vec![[0.0, 0.0]]));
        assert!(anchored.maximum_smooth_difference_a < CURRENT_LIMIT_A);
        assert!(compare_impl(&b, &a, w, 20e-6, Some([&[0.0], &[0.0]])).is_ok());
        assert!(compare_impl(&a, &b, w, 20e-6, Some([&[0.0], &[]])).is_err());
        assert!(
            compare_impl(&a, &b, w, 20e-6, Some([&[0.0], &[2.0 * TIME_LIMIT_S]]))
                .unwrap_err()
                .to_string()
                .contains("timing difference")
        );
        let crossed = |t| curve(&[(-1e-9, 0.0), (t, 0.0), (t, 20e-6), (1e-9, 20e-6)]);
        assert!(compare_impl(
            &crossed(-20e-15),
            &crossed(20e-15),
            w,
            20e-6,
            Some([&[0.0], &[0.0]])
        )
        .unwrap_err()
        .to_string()
        .contains("crosses"));
        assert!(serde_json::to_value(compare(&a, &a, w, 0.0).unwrap())
            .unwrap()
            .get("prescribed_corner_pairs_s")
            .is_none());
    }

    #[test]
    fn aggregate_steps_time_mapping_includes_unsampled_breakpoints() {
        let raw = curve(&[(0.0, 0.0), (2.0, 2.0)]);
        let mapped = map_curve(&raw, &[0.0, 1.0, 2.0], &[0.0, 0.5, 2.0]).unwrap();
        assert_eq!(mapped, curve(&[(0.0, 0.0), (0.5, 1.0), (2.0, 2.0)]));
        let jump = curve(&[(0.0, 0.0), (1.0, 1.0), (1.0, 2.0), (2.0, 3.0)]);
        assert_eq!(
            map_curve(&jump, &[0.0, 1.0, 2.0], &[0.0, 0.5, 2.0]).unwrap(),
            curve(&[(0.0, 0.0), (0.5, 1.0), (0.5, 2.0), (2.0, 3.0)])
        );
    }

    #[test]
    fn aggregate_steps_detect_subdivided_transitions_in_both_directions() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        for sign in [-1.0, 1.0] {
            let unsplit = curve(&[
                (-1e-9, 0.0),
                (0.0, 0.0),
                (0.1e-15, sign * 1.5e-6),
                (1e-9, sign * 1.5e-6),
            ]);
            let expected = reconstruct_with_raw_excursions(&unsplit, w, &[]).unwrap();
            for divisions in [2, 3, 100, 10_000] {
                let mut samples = vec![(-1e-9, 0.0)];
                samples.extend((0..=divisions).map(|i| {
                    let fraction = i as f64 / divisions as f64;
                    (0.1e-15 * fraction, sign * 1.5e-6 * fraction)
                }));
                samples.push((1e-9, sign * 1.5e-6));
                let raw = curve(&samples);
                assert!(reconstruct_with_raw_excursions(&raw, w, &[])
                    .unwrap()
                    .1
                    .jumps
                    .is_empty());
                let actual = reconstruct_with_aggregate_steps(&raw, w, &[]).unwrap();
                assert_eq!(actual.1.jumps.len(), 1);
                assert_eq!(actual.1.jumps[0].left_a, expected.1.jumps[0].left_a);
                assert_eq!(actual.1.jumps[0].right_a, expected.1.jumps[0].right_a);
                // Knot subdivision may change the shortest qualifying suffix,
                // but its estimate remains inside the same fixed-width feature.
                assert!(
                    (actual.1.jumps[0].time_s - expected.1.jumps[0].time_s).abs()
                        <= ESTIMATION_WIDTH_S
                );
                assert!(compare(&actual.0, &expected.0, w, 0.0).is_ok());
                assert!(actual.1.absolute_residual_charge_c <= RECONSTRUCTION_LIMIT_C);
            }
        }
    }

    #[test]
    fn aggregate_steps_preserve_existing_candidates_and_smooth_data() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let raw = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.1e-15, 20e-6),
            (0.2e-15, 21e-6),
            (0.3e-15, 22e-6),
            (1e-9, 22e-6),
        ]);
        assert_eq!(
            reconstruct_with_aggregate_steps(&raw, w, &[]).unwrap(),
            reconstruct_with_raw_excursions(&raw, w, &[]).unwrap()
        );
        let mut samples = vec![(-1e-9, -2.0)];
        samples.extend((-100..=100).map(|i| {
            let t = i as f64 * 0.1e-15;
            (t, 2e9 * t)
        }));
        samples.push((1e-9, 2.0));
        let smooth = curve(&samples);
        let (represented, report) = reconstruct_with_aggregate_steps(&smooth, w, &[]).unwrap();
        assert!(report.jumps.is_empty());
        assert_eq!(represented, smooth);
        for samples in [
            vec![
                (-1e-9, 0.0),
                (0.0, 0.0),
                (0.1e-15, 0.5e-6),
                (0.2e-15, 1e-6),
                (1e-9, 1e-6),
            ],
            vec![
                (-1e-9, 0.0),
                (0.0, 0.0),
                (0.1e-15, 0.8e-6),
                (0.2e-15, 0.0),
                (0.3e-15, 0.8e-6),
                (1e-9, 0.8e-6),
            ],
            vec![
                (-1e-9, 0.0),
                (0.0, 0.0),
                (0.1e-15, 0.8e-6),
                (2e-15, 1.6e-6),
                (1e-9, 1.6e-6),
            ],
        ] {
            let raw = curve(&samples);
            let (represented, report) = reconstruct_with_aggregate_steps(&raw, w, &[]).unwrap();
            assert!(report.jumps.is_empty());
            assert_eq!(represented, raw);
        }
    }

    #[test]
    fn aggregate_steps_keep_width_boundary_and_current_refusals() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let wide = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.1e-15, 0.75e-6),
            (0.2e-15, 1.5e-6),
            (50e-15, 1.5e-6),
            (50.1e-15, 2.25e-6),
            (50.2e-15, 3e-6),
            (1e-9, 3e-6),
        ]);
        assert!(reconstruct_with_aggregate_steps(&wide, w, &[])
            .unwrap_err()
            .to_string()
            .contains("isolated jump"));
        let edge = curve(&[
            (-1e-9, 0.0),
            (-1e-9 + 0.1e-15, 0.75e-6),
            (-1e-9 + 0.2e-15, 1.5e-6),
            (1e-9, 1.5e-6),
        ]);
        assert!(reconstruct_with_aggregate_steps(&edge, w, &[]).is_err());
        let make = |amplitude| {
            curve(&[
                (-1e-9, 0.0),
                (0.0, 0.0),
                (0.1e-15, amplitude / 2.0),
                (0.2e-15, amplitude),
                (1e-9, amplitude),
            ])
        };
        let a = make(1.5e-6);
        let b = make(3e-6);
        assert!(compare_with_aggregate_steps(&a, &b, w, 1.5e-6, [&[], &[]])
            .unwrap_err()
            .to_string()
            .contains("current difference"));
        // The same independent signature cap applies after recovering a split jump.
        let represented = reconstruct_with_aggregate_steps(&a, w, &[]).unwrap().0;
        assert!(resample(&represented, &[-1e-9, 1e-9], 2).is_err());
        let mut samples = vec![(-1e-9, 0.0)];
        for i in 0..=MAX_JUMPS {
            let t = i as f64 * 2e-12;
            let y = i as f64 * 1.5e-6;
            samples.extend([
                (t, y),
                (t + 0.1e-15, y + 0.75e-6),
                (t + 0.2e-15, y + 1.5e-6),
            ]);
        }
        samples.push((1e-9, (MAX_JUMPS + 1) as f64 * 1.5e-6));
        assert!(reconstruct_with_aggregate_steps(&curve(&samples), w, &[])
            .unwrap_err()
            .to_string()
            .contains("count exceeds"));
    }

    #[test]
    fn mixed_comparison_retains_unmatched_raw_knots_and_rejects_excess_error() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let a = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.1e-15, 1.2e-6),
            (2e-12, 1.2e-6),
            (2e-12 + 0.1e-15, 21.2e-6),
            (1e-9, 21.2e-6),
        ]);
        let b = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.1e-15, 0.6e-6),
            (0.2e-15, 1.2e-6),
            (2e-12, 1.2e-6),
            (2e-12 + 0.2e-15, 21.2e-6),
            (1e-9, 21.2e-6),
        ]);
        let old_a = reconstruct_with_raw_excursions(&a, w, &[]).unwrap();
        let old_b = reconstruct_with_raw_excursions(&b, w, &[]).unwrap();
        assert_eq!((old_a.1.jumps.len(), old_b.1.jumps.len()), (2, 1));
        let raw_max = super::super::metrics::absolute_current_difference(&a, &b, w)
            .unwrap()
            .0;
        assert!(raw_max > CURRENT_LIMIT_A);
        assert!(compare(&old_a.0, &old_b.0, w, raw_max).is_err());
        let report = compare_preserving_unmatched(&a, &b, w, raw_max, [&[], &[]]).unwrap();
        assert!(report.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
        let mixed = report.mixed.unwrap();
        assert_eq!(mixed.matched_jump_times_s.len(), 1);
        assert_eq!(
            mixed.unmatched_raw_jump_times_s,
            [vec![old_a.1.jumps[0].time_s], vec![]]
        );
        let (partial, residual) =
            reconstruct_selected(&a, w, vec![old_a.1.jumps[1].clone()], Some(vec![])).unwrap();
        for p in a.points().iter().filter(|p| p.t_s() < 1e-12) {
            assert!(partial.points().contains(p));
        }
        assert_eq!(residual, mixed.pair_reconstruction[0]);
        assert!(residual.absolute_residual_charge_c <= old_a.1.absolute_residual_charge_c);
        assert_eq!(old_a, reconstruct_with_raw_excursions(&a, w, &[]).unwrap());
        assert!(resample(&old_a.0, &[-1e-9, 1e-9], 2).is_err());
        assert!(compare_preserving_unmatched(&b, &a, w, raw_max, [&[], &[]]).is_ok());

        // A larger unmatched raw feature must fail even when the common jump
        // still matches. Its original samples cannot become residual allowance.
        let bad = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.1e-15, 4e-6),
            (0.5e-12, 1.2e-6),
            (2e-12, 1.2e-6),
            (2e-12 + 0.1e-15, 21.2e-6),
            (1e-9, 21.2e-6),
        ]);
        assert!(
            compare_preserving_unmatched(&bad, &b, w, raw_max, [&[], &[]])
                .unwrap_err()
                .to_string()
                .contains("smooth current")
        );
        // Omitted diagnostics keep all older serialization unchanged.
        assert!(
            serde_json::to_value(compare(&old_b.0, &old_b.0, w, 0.0).unwrap())
                .unwrap()
                .get("mixed")
                .is_none()
        );
    }

    #[test]
    fn unmatched_alignment_shifts_only_a_one_level_jump_and_keeps_shape_checks() {
        let w = Window::try_new(-10e-12, 10e-12).unwrap();
        let t0 = 1e-12;
        // Coarse resolves a 1.8 uA rise in 0.5 fs (a jump). Fine takes one 1.5 fs
        // interval about 1.7 fs later, so it has no jump: the CLKBUF16 pattern.
        let coarse = curve(&[
            (-10e-12, 0.0),
            (t0, 0.0),
            (t0 + 0.5e-15, 1.8e-6),
            (10e-12, 1.8e-6),
        ]);
        let fine = |rises: &[(f64, f64)]| {
            let mut points = vec![(-10e-12, 0.0)];
            let mut level = 0.0;
            for (start, rise) in rises {
                points.push((t0 + start, level));
                level += rise;
                points.push((t0 + start + 1.5e-15, level));
            }
            points.push((10e-12, level));
            curve(&points)
        };
        let raw_max = |a: &Curve, b: &Curve| {
            super::super::metrics::absolute_current_difference(a, b, w)
                .unwrap()
                .0
        };
        let shifted = fine(&[(1.2e-15, 1.8e-6)]);
        let raw = raw_max(&coarse, &shifted);
        assert!(raw > CURRENT_LIMIT_A);
        assert!(
            compare_with_supplemental_timing(&coarse, &shifted, w, raw, [&[], &[]])
                .unwrap_err()
                .to_string()
                .contains("smooth current")
        );
        let report =
            compare_with_unmatched_alignment(&coarse, &shifted, w, raw, [&[], &[]]).unwrap();
        assert!(report.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
        let mixed = report.mixed.unwrap();
        let alignment = mixed.unmatched_jump_alignment_s.unwrap();
        assert_eq!(alignment.len(), 1);
        assert_eq!(alignment[0][1], t0 + 1.2e-15 + 0.75e-15);
        // The same pair aligns in either argument order.
        assert!(compare_with_unmatched_alignment(&shifted, &coarse, w, raw, [&[], &[]]).is_ok());

        // Alignment moves timing only: a smaller counterpart still fails the shape check.
        let smaller = fine(&[(1.2e-15, 0.5e-6)]);
        assert!(compare_with_unmatched_alignment(
            &coarse,
            &smaller,
            w,
            raw_max(&coarse, &smaller),
            [&[], &[]]
        )
        .unwrap_err()
        .to_string()
        .contains("smooth current"));
        // A missing or tied counterpart is refused, not guessed.
        let flat = curve(&[(-10e-12, 0.0), (10e-12, 0.0)]);
        assert!(compare_with_unmatched_alignment(
            &coarse,
            &flat,
            w,
            raw_max(&coarse, &flat),
            [&[], &[]]
        )
        .unwrap_err()
        .to_string()
        .contains("no same-direction counterpart"));
        let tied = fine(&[(20e-15, 0.9e-6), (40e-15, 0.9e-6)]);
        assert!(compare_with_unmatched_alignment(
            &coarse,
            &tied,
            w,
            raw_max(&coarse, &tied),
            [&[], &[]]
        )
        .unwrap_err()
        .to_string()
        .contains("counterpart is ambiguous"));
        // A counterpart outside the existing 100 fs jump time limit is not used.
        let late = fine(&[(150e-15, 1.8e-6)]);
        assert!(compare_with_unmatched_alignment(
            &coarse,
            &late,
            w,
            raw_max(&coarse, &late),
            [&[], &[]]
        )
        .unwrap_err()
        .to_string()
        .contains("no same-direction counterpart"));
        // Older revisions keep serializing without the new field.
        let equal = compare_with_supplemental_timing(&coarse, &coarse, w, 0.0, [&[], &[]]).unwrap();
        assert!(!serde_json::to_string(&equal)
            .unwrap()
            .contains("unmatched_jump_alignment_s"));
    }

    #[test]
    fn wide_feature_landmarks_align_a_slow_fast_change_without_hiding_shape_errors() {
        let w = Window::try_new(-10e-12, 10e-12).unwrap();
        let t0 = 1e-12;
        // Two fast 3 uA steps 2 fs apart: each qualifies on its own, and they group into
        // one feature wider than the 1 fs jump support, which revision 10 refuses.
        let ramp = |start: f64, amplitude: f64| {
            curve(&[
                (-10e-12, 0.0),
                (t0 + start, 0.0),
                (t0 + start + 0.5e-15, amplitude / 2.0),
                (t0 + start + 2.5e-15, amplitude / 2.0),
                (t0 + start + 3.0e-15, amplitude),
                (10e-12, amplitude),
            ])
        };
        let raw_max = |a: &Curve, b: &Curve| {
            super::super::metrics::absolute_current_difference(a, b, w)
                .unwrap()
                .0
        };
        let coarse = ramp(0.0, 6e-6);
        // The paired features must not overlap, or the existing rule keeps a common
        // time instead of resolving a relative shift.
        let fine = ramp(5e-15, 6e-6);
        let raw = raw_max(&coarse, &fine);
        assert!(raw > CURRENT_LIMIT_A);
        for older in [
            compare_with_supplemental_timing(&coarse, &fine, w, raw, [&[], &[]]),
            compare_with_unmatched_alignment(&coarse, &fine, w, raw, [&[], &[]]),
        ] {
            assert!(older
                .unwrap_err()
                .to_string()
                .contains("fast current cluster is not an isolated jump"));
        }
        let report =
            compare_with_wide_feature_alignment(&coarse, &fine, w, raw, [&[], &[]]).unwrap();
        assert!(report.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
        let timing = report.raw_excursion_timing.unwrap();
        assert_eq!(timing.matched_estimation_times_s.len(), 1);
        // Every raw sample is kept: the feature is never reconstructed as a jump.
        assert!(report.mixed.is_none());

        // Alignment moves time only. A different amplitude still fails the shape check.
        let taller = ramp(5e-15, 18e-6);
        assert!(compare_with_wide_feature_alignment(
            &coarse,
            &taller,
            w,
            raw_max(&coarse, &taller),
            [&[], &[]]
        )
        .unwrap_err()
        .to_string()
        .contains("smooth current"));

        // A feature that reaches past the 100 fs matching limit stays unmatched and raw.
        let late = ramp(150e-15, 6e-6);
        assert!(compare_with_wide_feature_alignment(
            &coarse,
            &late,
            w,
            raw_max(&coarse, &late),
            [&[], &[]]
        )
        .unwrap_err()
        .to_string()
        .contains("smooth current"));

        // The landmark takes the single input corner inside the feature; two are refused.
        let inside = [t0 + 1.5e-15];
        let anchored =
            compare_with_wide_feature_alignment(&coarse, &coarse, w, 0.0, [&inside, &inside])
                .unwrap();
        assert_eq!(
            anchored
                .raw_excursion_timing
                .unwrap()
                .matched_anchor_times_s,
            vec![[inside[0], inside[0]]]
        );
        let two = [t0 + 0.6e-15, t0 + 2.6e-15];
        assert!(
            compare_with_wide_feature_alignment(&coarse, &coarse, w, 0.0, [&two, &two])
                .unwrap_err()
                .to_string()
                .contains("spans more than one input corner")
        );
    }

    #[test]
    fn mixed_comparison_matching_is_mutual_unique_and_direction_preserving() {
        let jump = |t, y| Jump {
            time_s: t,
            left_a: 0.0,
            right_a: y,
        };
        let a = [jump(0.0, 20e-6)];
        assert_eq!(
            unique_jump_pairs(&a, &[jump(TIME_LIMIT_S, 20e-6)]).unwrap(),
            vec![(0, 0)]
        );
        assert!(unique_jump_pairs(&a, &[jump(1.001 * TIME_LIMIT_S, 20e-6)])
            .unwrap()
            .is_empty());
        let ambiguous = [
            jump(-0.75 * TIME_LIMIT_S, 20e-6),
            jump(0.75 * TIME_LIMIT_S, -20e-6),
        ];
        for (left, right) in [(&a[..], &ambiguous[..]), (&ambiguous[..], &a[..])] {
            assert!(unique_jump_pairs(left, right)
                .unwrap_err()
                .to_string()
                .contains("ambiguous"));
        }
        assert!(unique_jump_pairs(&a, &[jump(0.0, -20e-6)])
            .unwrap_err()
            .to_string()
            .contains("direction"));
        assert!(unique_jump_pairs(
            &[jump(0.0, 20e-6), jump(1e-12, 20e-6)],
            &[jump(1e-12, 20e-6), jump(0.0, 20e-6)]
        )
        .unwrap_err()
        .to_string()
        .contains("order"));
    }

    #[test]
    fn mixed_comparison_keeps_equal_topology_and_classification_failures() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let step = |t, y| curve(&[(-1e-9, 0.0), (t, 0.0), (t + 0.1e-15, y), (1e-9, y)]);
        let a = step(0.0, 20e-6);
        for b in [
            step(0.0, 20e-6),
            step(0.0, 22e-6),
            step(0.0, -20e-6),
            step(2e-13, 20e-6),
        ] {
            let raw_max = super::super::metrics::absolute_current_difference(&a, &b, w)
                .unwrap()
                .0;
            let old_a = reconstruct_with_raw_excursions(&a, w, &[]).unwrap().0;
            let old_b = reconstruct_with_raw_excursions(&b, w, &[]).unwrap().0;
            assert_eq!(
                format!("{:?}", compare(&old_a, &old_b, w, raw_max)),
                format!(
                    "{:?}",
                    compare_preserving_unmatched(&a, &b, w, raw_max, [&[], &[]])
                )
            );
        }
        let wide = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.7e-15, 105e-6),
            (1.4e-15, 0.0),
            (1e-9, 0.0),
        ]);
        assert!(
            compare_preserving_unmatched(&wide, &a, w, 105e-6, [&[], &[]])
                .unwrap_err()
                .to_string()
                .contains("isolated")
        );
    }

    #[test]
    fn raw_excursions_preserve_every_sample_and_all_current_and_size_bounds() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let raw = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (1e-18, 105e-6),
            (2e-18, 0.0),
            (1e-9, 0.0),
        ]);
        assert!(reconstruct_at_input_corners(&raw, w, &[]).is_err());
        let (represented, report) = reconstruct_with_raw_excursions(&raw, w, &[]).unwrap();
        assert_eq!(represented, raw);
        assert!(report.jumps.is_empty());
        assert_eq!(report.raw_excursions.as_ref().unwrap().len(), 1);
        assert_eq!(
            report.raw_excursions.as_ref().unwrap()[0].estimated_amplitude_a,
            0.0
        );
        assert_eq!(report.absolute_residual_charge_c, 0.0);
        assert_eq!(report.maximum_residual_current_a, 0.0);
        let zero = curve(&[(-1e-9, 0.0), (1e-9, 0.0)]);
        assert!(compare(&represented, &represented, w, 0.0).is_ok());
        assert!(compare(&represented, &zero, w, 105e-6).is_err());
        let sampled = resample(&represented, &[-1e-9, 1e-9], 5).unwrap();
        assert_eq!(sampled, raw);
        assert!(resample(&represented, &[-1e-9, 1e-9], 4).is_err());
        for (net, retained) in [(CURRENT_LIMIT_A, true), (1.000001 * CURRENT_LIMIT_A, false)] {
            let excursion = curve(&[
                (-1e-9, 0.0),
                (0.0, 0.0),
                (1e-18, 105e-6),
                (2e-18, net),
                (1e-9, net),
            ]);
            let (_, report) = reconstruct_with_raw_excursions(&excursion, w, &[]).unwrap();
            assert_eq!(!report.raw_excursions.unwrap().is_empty(), retained);
            assert_eq!(report.jumps.is_empty(), retained);
        }
    }

    #[test]
    fn raw_excursions_coexist_with_resolved_jumps_and_preserve_legacy_reports() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let mixed = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (1e-18, 105e-6),
            (2e-18, 0.0),
            (1e-12, 0.0),
            (1e-12 + 1e-18, 20e-6),
            (1e-9, 20e-6),
        ]);
        let (represented, report) = reconstruct_with_raw_excursions(&mixed, w, &[]).unwrap();
        assert_eq!(report.raw_excursions.as_ref().unwrap().len(), 1);
        assert_eq!(report.jumps.len(), 1);
        assert_eq!(represented.value_at(1e-18).unwrap(), 105e-6);
        assert!(report.absolute_residual_charge_c <= RECONSTRUCTION_LIMIT_C);
        let step = curve(&[(-1e-9, 0.0), (0.0, 0.0), (1e-18, 20e-6), (1e-9, 20e-6)]);
        let old = reconstruct_at_input_corners(&step, w, &[]).unwrap();
        let new = reconstruct_with_raw_excursions(&step, w, &[]).unwrap();
        assert_eq!(old.0, new.0);
        assert_eq!(old.1.jumps, new.1.jumps);
        assert_eq!(
            old.1.absolute_residual_charge_c,
            new.1.absolute_residual_charge_c
        );
        assert!(serde_json::to_value(old.1)
            .unwrap()
            .get("raw_excursions")
            .is_none());
        assert_eq!(new.1.raw_excursions, Some(vec![]));
        // Unchanged candidate width and source-band association remain fail closed.
        let wide = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.7e-15, 105e-6),
            (1.4e-15, 0.0),
            (1e-9, 0.0),
        ]);
        assert!(reconstruct_with_raw_excursions(&wide, w, &[]).is_err());
        assert!(reconstruct_with_raw_excursions(&mixed, w, &[0.0, 1e-18]).is_err());
    }

    #[test]
    fn input_corner_anchoring_preserves_band_and_residual_limits() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let raw = curve(&[(-1e-9, 0.0), (0.0, 0.0), (0.1e-15, 10e-6), (1e-9, 10e-6)]);
        let (anchored, report) = reconstruct_at_input_corners(&raw, w, &[0.0]).unwrap();
        assert_eq!(report.jumps[0].time_s, 0.0);
        assert!(report.absolute_residual_charge_c > 0.0);
        assert!(report.absolute_residual_charge_c <= RECONSTRUCTION_LIMIT_C);
        for time in [-1e-9, -0.5e-15, 0.5e-15, 1e-9] {
            assert_eq!(
                raw.value_at(time).unwrap(),
                anchored.value_at(time).unwrap()
            );
        }
        assert_eq!(
            reconstruct_at_input_corners(&raw, w, &[5e-15]).unwrap(),
            reconstruct_with_local_slopes(&raw, w).unwrap()
        );
        for anchors in [
            vec![f64::NAN],
            vec![1e-9],
            vec![0.0, 0.0],
            vec![1e-15, 0.0],
            vec![0.0, 0.1e-15],
        ] {
            assert!(reconstruct_at_input_corners(&raw, w, &anchors).is_err());
        }
        let clipped = curve(&[
            (-1e-9, 0.0),
            (0.4e-15, 0.0),
            (0.6e-15, 10e-6),
            (1e-9, 10e-6),
        ]);
        assert!(reconstruct_with_local_slopes(&clipped, w).is_ok());
        assert!(reconstruct_at_input_corners(&clipped, w, &[0.0])
            .unwrap_err()
            .to_string()
            .contains("cannot fit"));
        let overshoot = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (0.1e-15, 0.1),
            (0.2e-15, 100e-6),
            (1e-9, 100e-6),
        ]);
        assert!(reconstruct_at_input_corners(&overshoot, w, &[0.0]).is_err());
    }

    #[test]
    fn input_corner_anchoring_removes_sampling_shift_on_curved_recovery() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let make = |end: f64| {
            let recovery = |t: f64| 20e-6 - 2e9 * t + 2e23 * t * t;
            let mut points = vec![(-1e-9, 0.0), (0.0, 0.0), (end, recovery(end))];
            for i in 25..=200 {
                let t = i as f64 * 0.01e-15;
                points.push((t, recovery(t)));
            }
            points.push((1e-9, recovery(2e-15)));
            curve(&points)
        };
        let a = make(0.01e-15);
        let b = make(0.2e-15);
        let old_a = reconstruct_with_local_slopes(&a, w).unwrap();
        let old_b = reconstruct_with_local_slopes(&b, w).unwrap();
        assert_ne!(old_a.1.jumps[0].time_s, old_b.1.jumps[0].time_s);
        assert_ne!(old_a.1.jumps[0].right_a, old_b.1.jumps[0].right_a);
        let new_a = reconstruct_at_input_corners(&a, w, &[0.0]).unwrap();
        let new_b = reconstruct_at_input_corners(&b, w, &[0.0]).unwrap();
        assert_eq!(new_a.0, new_b.0);
        assert!(compare(&new_a.0, &new_b.0, w, 20e-6).is_ok());
    }

    #[test]
    fn local_slope_classification_preserves_steep_smooth_data_across_sampling_densities() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        for step in [1e-15, 0.25e-15] {
            let mut points = vec![(-1e-9, -2.0)];
            for i in -8..=8 {
                let t = i as f64 * step;
                points.push((t, 2e9 * t));
            }
            points.push((1e-9, 2.0));
            let raw = curve(&points);
            let (represented, report) = reconstruct_with_local_slopes(&raw, w).unwrap();
            assert_eq!(represented, raw);
            assert!(report.jumps.is_empty());
            assert_eq!(report.absolute_residual_charge_c, 0.0);
            if step == 1e-15 {
                assert!(reconstruct(&raw, w).is_err());
            }
        }
    }

    #[test]
    fn local_slope_classification_rejects_missing_boundary_stencils() {
        let w = Window::try_new(0.0, 10e-15).unwrap();
        for (start, end) in [(0.9e-15, 1.4e-15), (8.6e-15, 9.1e-15)] {
            let raw = curve(&[(0.0, 0.0), (start, 0.0), (end, 10e-6), (10e-15, 10e-6)]);
            // The midpoint estimation band fits, but one continuation stencil
            // extends past the window. Revision 1 cannot catch this condition.
            assert!(reconstruct(&raw, w).is_ok());
            let error = reconstruct_with_local_slopes(&raw, w).unwrap_err();
            assert!(error
                .to_string()
                .contains("local current continuation reaches a window boundary"));
        }
    }

    #[test]
    fn local_slope_classification_keeps_a_jump_separate_from_its_fast_recovery() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let mut points = vec![(-1e-9, 0.0), (-1e-15, 0.0), (0.0, 0.0)];
        for t in [1e-18, 0.5e-15, 1.2e-15, 2e-15, 2.9e-15, 1e-9] {
            points.push((t, 10e-6 + 2e9 * (t - 1e-18)));
        }
        let raw = curve(&points);
        assert!(reconstruct(&raw, w).is_err());
        let (represented, report) = reconstruct_with_local_slopes(&raw, w).unwrap();
        assert_eq!(report.jumps.len(), 1);
        assert!(report.absolute_residual_charge_c <= RECONSTRUCTION_LIMIT_C);
        for point in raw.points().iter().filter(|p| p.t_s() > 1e-15) {
            assert_eq!(represented.value_at(point.t_s()).unwrap(), point.value());
        }
    }

    #[test]
    fn one_sided_current_has_no_fictitious_ramp_or_impulse_charge() {
        let c = curve(&[(-2.0, 0.0), (0.0, 0.0), (0.0, 2.0), (2.0, 2.0)]);
        assert_eq!(c.value_at(0.0).unwrap(), 2.0);
        assert_eq!(c.left_limit_at(0.0).unwrap(), 0.0);
        assert_eq!(c.value_at(-1.0).unwrap(), 0.0);
        assert_eq!(
            c.integral(Window::try_new(-2.0, 2.0).unwrap()).unwrap(),
            4.0
        );
        let zero = curve(&[(-2.0, 0.0), (2.0, 0.0)]);
        assert_eq!(
            super::super::metrics::absolute_current_difference(
                &c,
                &zero,
                Window::try_new(-2.0, 2.0).unwrap()
            )
            .unwrap(),
            (2.0, 4.0)
        );
        assert!(Curve::new(c.points().to_vec()).is_err());
    }

    #[test]
    fn jump_comparison_checks_timing_amplitude_topology_and_smooth_segments() {
        let window = Window::try_new(-1e-9, 1e-9).unwrap();
        let a = curve(&[(-1e-9, 0.0), (0.0, 0.0), (0.0, 100e-6), (1e-9, 100e-6)]);
        let b = curve(&[
            (-1e-9, 0.0),
            (50e-15, 0.0),
            (50e-15, 100e-6),
            (1e-9, 100e-6),
        ]);
        let result = compare(&a, &b, window, 100e-6).unwrap();
        assert!(!result.original_maximum_within_budget);
        assert_eq!(result.maximum_smooth_difference_a, 0.0);
        for points in [
            vec![
                (-1e-9, 0.0),
                (101e-15, 0.0),
                (101e-15, 100e-6),
                (1e-9, 100e-6),
            ],
            vec![(-1e-9, 0.0), (0.0, 0.0), (0.0, 102e-6), (1e-9, 102e-6)],
            vec![(-1e-9, 0.0), (1e-9, 0.0)],
            vec![
                (-1e-9, 0.0),
                (-0.5e-9, 2e-6),
                (0.0, 0.0),
                (0.0, 100e-6),
                (1e-9, 100e-6),
            ],
        ] {
            assert!(compare(&a, &curve(&points), window, 100e-6).is_err());
        }
    }

    #[test]
    fn reconstruction_accounts_for_overshoot_and_rejects_unclassified_spikes() {
        let w = Window::try_new(-1e-9, 1e-9).unwrap();
        let raw = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (1e-18, 105e-6),
            (2e-18, 100e-6),
            (1e-9, 100e-6),
        ]);
        let (represented, report) = reconstruct(&raw, w).unwrap();
        assert!(reconstruct_with_local_slopes(&raw, w).is_ok());
        assert_eq!(report.jumps.len(), 1);
        assert!(report.absolute_residual_charge_c > 0.0);
        assert!(report.maximum_residual_current_a > CURRENT_LIMIT_A);
        assert!(represented.jump_times().len() == 1);
        let spike = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (1e-18, 105e-6),
            (2e-18, 0.0),
            (1e-9, 0.0),
        ]);
        assert!(reconstruct(&spike, w).is_err());
        assert!(reconstruct_with_local_slopes(&spike, w).is_err());
        let overshoot = curve(&[
            (-1e-9, 0.0),
            (0.0, 0.0),
            (1e-16, 0.1),
            (2e-16, 100e-6),
            (1e-9, 100e-6),
        ]);
        assert!(reconstruct(&overshoot, w).is_err());
        assert!(reconstruct_with_local_slopes(&overshoot, w).is_err());
    }

    #[test]
    fn resampling_preserves_jump_and_off_grid_peak_with_a_hard_size_bound() {
        let c = curve(&[
            (-1e-9, 0.0),
            (-0.5e-9, 10e-6),
            (0.0, 0.0),
            (0.0, 100e-6),
            (1e-9, 100e-6),
        ]);
        let sampled = resample(&c, &[-1e-9, 1e-9], 20).unwrap();
        assert_eq!(sampled, c);
        assert!(resample(&c, &[-1e-9, 1e-9], 3).is_err());
    }
}

/// Test-only capture of where a failing smooth comparison peaks, read by the
/// opt-in saved-trace replay. Production comparisons never consult it.
#[cfg(test)]
pub(crate) mod replay_diagnostics {
    use super::{Curve, Window};
    use std::cell::RefCell;

    thread_local! {
        static FAILURES: RefCell<Vec<serde_json::Value>> = const { RefCell::new(Vec::new()) };
    }

    pub(crate) fn record(
        mapped: &Curve,
        right: &Curve,
        window: Window,
        maximum_a: f64,
        landmarks: [&[f64]; 2],
    ) {
        let mut times: Vec<f64> = mapped
            .points()
            .iter()
            .chain(right.points())
            .map(|p| p.t_s())
            .filter(|t| *t >= window.start_s() && *t <= window.end_s())
            .collect();
        times.sort_by(f64::total_cmp);
        times.dedup();
        let peak = times
            .iter()
            .filter_map(|t| {
                Some((
                    *t,
                    (mapped.value_at(*t).ok()? - right.value_at(*t).ok()?).abs(),
                ))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        FAILURES.with(|f| {
            f.borrow_mut().push(serde_json::json!({
                "maximum_smooth_difference_a": maximum_a,
                "peak_time_s": peak.map(|p| p.0),
                "peak_knot_difference_a": peak.map(|p| p.1),
                "fine_current_at_peak_a": peak.and_then(|p| right.value_at(p.0).ok()),
                "landmarks_s": landmarks,
            }))
        });
    }

    pub(crate) fn take() -> Vec<serde_json::Value> {
        FAILURES.with(|f| std::mem::take(&mut *f.borrow_mut()))
    }

    pub(crate) fn detail(value: serde_json::Value) {
        FAILURES.with(|f| f.borrow_mut().push(value));
    }
}
