//! Revision 15: align the end of a current step at a prescribed input corner.
//!
//! An ideal input corner gives the supply current a step. Every level places
//! it at the same corner, but the simulator resolves it over a sub-attosecond
//! raw interval whose width differs between levels. When only one level
//! reconstructs it as a jump, the comparison keeps both levels raw there, and
//! two near-vertical raw lines of different widths differ by much of the step
//! at one instant. The step's end in each level then becomes a fixed landmark
//! paired like the corner itself. No raw sample, limit or check changes.
use super::*;

/// Both levels' prescribed corners plus, for every jump at a prescribed corner
/// that only one level resolved, the end of that step in each level. The step
/// is the unique largest raw interval inside the corner's jump band changing
/// in the jump's direction by more than the current limit, and it must end
/// after its corner. Otherwise nothing is added and revision 14 stands.
pub(super) fn corners_with_step_ends(
    raw: [&Curve; 2],
    jumps: [&[Jump]; 2],
    pairs: &[(usize, usize)],
    corners: [&[f64]; 2],
) -> Result<[Vec<f64>; 2]> {
    let mut out = [corners[0].to_vec(), corners[1].to_vec()];
    if corners[0].len() != corners[1].len() {
        return Ok(out); // The comparison refuses this corner topology itself.
    }
    let mut aligned = Vec::new();
    for side in 0..2 {
        for (index, jump) in jumps[side].iter().enumerate() {
            let matched = pairs
                .iter()
                .any(|(i, j)| if side == 0 { *i == index } else { *j == index });
            let Some(k) = corners[side].iter().position(|c| *c == jump.time_s) else {
                continue;
            };
            if matched || aligned.contains(&k) {
                continue;
            }
            let direction = (jump.right_a - jump.left_a).signum();
            if let (Some(left), Some(right)) = (
                step_end(raw[0], corners[0][k], direction)?,
                step_end(raw[1], corners[1][k], direction)?,
            ) {
                out[0].push(left);
                out[1].push(right);
                aligned.push(k);
            }
        }
    }
    for times in &mut out {
        times.sort_by(f64::total_cmp);
    }
    Ok(out)
}

fn step_end(raw: &Curve, corner: f64, direction: f64) -> Result<Option<f64>> {
    let half = ESTIMATION_WIDTH_S / 2.0;
    let points = raw.points();
    let lo = points.partition_point(|p| p.t_s() < corner - half);
    let hi = points.partition_point(|p| p.t_s() <= corner + half);
    let mut best: Option<(f64, f64)> = None;
    let mut tied = false;
    for pair in points[lo..hi].windows(2) {
        let change = (pair[1].value() - pair[0].value()) * direction;
        if !change.is_finite() {
            return Err(Error::numeric("nonfinite corner step change"));
        }
        match best {
            _ if change <= CURRENT_LIMIT_A => {}
            Some((largest, _)) if change < largest => {}
            Some((largest, _)) if change == largest => tied = true,
            _ => {
                best = Some((change, pair[1].t_s()));
                tied = false;
            }
        }
    }
    Ok(match best {
        Some((_, end)) if !tied && end > corner => Some(end),
        _ => None,
    })
}

/// Opt-in offline prototype for replays; never compiled into the runner.
#[cfg(test)]
pub(crate) mod prototype {
    use std::cell::Cell;

    thread_local! {
        static ENABLED: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) struct Reset(bool);

    impl Drop for Reset {
        fn drop(&mut self) {
            ENABLED.with(|flag| flag.set(self.0));
        }
    }

    pub(crate) fn enable() -> Reset {
        Reset(ENABLED.with(|flag| flag.replace(true)))
    }

    pub(crate) fn enabled() -> bool {
        ENABLED.with(Cell::get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Raw supply current within 2 fs of the input ramp's start corner (moved
    // to t = 0) for NAND2 event 7, slew 0, load 5 of the uneven-grid full
    // calibration: levels 1 and 2. Both step by -79.11 uA at the corner over
    // different sub-attosecond intervals, then show a ~1 uA ripple near 0.8 fs.
    const LEVEL_1: [(f64, f64); 26] = [
        (0.0, 9.291916983547041e-10),
        (2.1243983363831878e-19, -7.911162949442015e-05),
        (6.373161921925061e-19, -7.911075025940126e-05),
        (1.4870689093008808e-18, -7.911145616832243e-05),
        (3.1865743435176302e-18, -7.911204893631303e-05),
        (6.585588520673579e-18, -7.911336141518916e-05),
        (1.3383616874985477e-17, -7.911567582550387e-05),
        (2.6979673583609273e-17, -7.912040345895232e-05),
        (5.4171787000856865e-17, -7.912983887952012e-05),
        (1.085560105266296e-16, -7.914862478449569e-05),
        (2.0009608867243086e-16, -7.918003245216132e-05),
        (3.018029974050071e-16, -7.921459467175806e-05),
        (4.0625326387400524e-16, -7.924972787920031e-05),
        (5.123325533715857e-16, -7.928503910476696e-05),
        (6.1798643711502e-16, -7.931985560670272e-05),
        (7.2536999191524955e-16, -7.962266786282521e-05),
        (8.333497652661176e-16, -8.071947498759201e-05),
        (9.435130605148316e-16, -8.034930238858128e-05),
        (1.0548597765961456e-15, -8.036911701748983e-05),
        (1.168447420909817e-15, -8.038906693183821e-05),
        (1.283494919890636e-15, -8.040901753926211e-05),
        (1.4007779174902716e-15, -8.042908265963956e-05),
        (1.5197418618999007e-15, -8.044916923802145e-05),
        (1.6409842951591418e-15, -8.046935870225703e-05),
        (1.7641264942788987e-15, -8.048958446155556e-05),
        (1.8896379603574116e-15, -8.050990985946881e-05),
    ];
    const LEVEL_2: [(f64, f64); 26] = [
        (0.0, 9.291919052705101e-10),
        (2.90032683818243e-19, -7.911152371413973e-05),
        (8.700947427322788e-19, -7.911097002774565e-05),
        (2.0302188605603503e-18, -7.911167520144023e-05),
        (4.350467096216493e-18, -7.911248399045309e-05),
        (8.99096687625123e-18, -7.911419407713146e-05),
        (1.8271966436320702e-17, -7.911738549689707e-05),
        (3.68339622477372e-17, -7.912381131948048e-05),
        (7.395795387057019e-17, -7.913668332637932e-05),
        (1.4820593711623617e-16, -7.916226564511929e-05),
        (2.4347484951047543e-16, -7.919481452410738e-05),
        (3.477563612083454e-16, -7.923009681100329e-05),
        (4.521356324197293e-16, -7.926504541726452e-05),
        (5.586987266227023e-16, -7.930036333746592e-05),
        (6.645084379586517e-16, -7.933507004136419e-05),
        (7.726189290073603e-16, -8.02598807400856e-05),
        (8.811235650005054e-16, -8.051865331251901e-05),
        (9.921519786733866e-16, -8.035799204729376e-05),
        (1.1041657993751124e-15, -8.037781302625069e-05),
        (1.2186467855154512e-15, -8.039780954400179e-05),
        (1.3344397661340827e-15, -8.041776914015944e-05),
        (1.4526421716758485e-15, -8.043787852592454e-05),
        (1.572428485815588e-15, -8.04579795268226e-05),
        (1.694633780468898e-15, -8.047820947345651e-05),
        (1.8186803163000244e-15, -8.049845852479546e-05),
        (1.9452127581737217e-15, -8.051882088388179e-05),
    ];

    const WINDOW_S: f64 = 1e-14;

    // Constant before the corner; the last observed slope continues after it.
    fn curve(samples: &[(f64, f64)]) -> Curve {
        let [.., (t1, v1), (t2, v2)] = samples else {
            unreachable!()
        };
        let slope = (v2 - v1) / (t2 - t1);
        let mut points = vec![Point::try_new(-WINDOW_S, samples[0].1).unwrap()];
        points.extend(samples.iter().map(|(t, v)| Point::try_new(*t, *v).unwrap()));
        points.push(Point::try_new(WINDOW_S, v2 + slope * (WINDOW_S - t2)).unwrap());
        Curve::new(points).unwrap()
    }

    fn window() -> Window {
        Window::try_new(-WINDOW_S, WINDOW_S).unwrap()
    }

    #[test]
    fn a_corner_step_resolved_as_a_jump_at_one_level_only_is_aligned_at_its_end() {
        let (coarse, fine) = (curve(&LEVEL_1), curve(&LEVEL_2));
        let corners: [&[f64]; 2] = [&[0.0], &[0.0]];
        // The ripple joins the coarse level's step cluster, so only the fine
        // level reconstructs a jump at the corner.
        let (_, a) = reconstruct_with_finite_corners(&coarse, window(), corners[0]).unwrap();
        let (_, b) = reconstruct_with_finite_corners(&fine, window(), corners[1]).unwrap();
        assert!(a.jumps.is_empty());
        assert!(a.raw_excursions.as_ref().unwrap()[0].retained_corner_overrun);
        assert_eq!(b.jumps.len(), 1);
        assert_eq!(b.jumps[0].time_s, 0.0);
        let old = compare_with_isolated_crossings(&coarse, &fine, window(), 2e-5, corners)
            .unwrap_err()
            .to_string();
        assert!(old.contains("smooth current difference"), "{old}");
        let new = compare_with_corner_step_ends(&coarse, &fine, window(), 2e-5, corners).unwrap();
        assert!(new.maximum_smooth_difference_a <= CURRENT_LIMIT_A);
        assert_eq!(
            new.prescribed_corner_pairs_s,
            Some(vec![[0.0, 0.0], [LEVEL_1[1].0, LEVEL_2[1].0]])
        );
    }

    #[test]
    fn equal_jump_topology_is_compared_exactly_as_revision_14() {
        let fine = curve(&LEVEL_2);
        let shifted: Vec<_> = LEVEL_2.iter().map(|(t, v)| (*t, v * 1.000_001)).collect();
        let other = curve(&shifted);
        let corners: [&[f64]; 2] = [&[0.0], &[0.0]];
        assert_eq!(
            compare_with_corner_step_ends(&fine, &other, window(), 1e-7, corners).unwrap(),
            compare_with_isolated_crossings(&fine, &other, window(), 1e-7, corners).unwrap()
        );
    }

    #[test]
    fn a_step_end_needs_one_largest_interval_ending_after_its_corner() {
        let points = |samples: &[(f64, f64)]| {
            Curve::new(
                samples
                    .iter()
                    .map(|(t, v)| Point::try_new(*t, *v).unwrap())
                    .collect(),
            )
            .unwrap()
        };
        let step = points(&[(-1e-12, 0.0), (0.0, 0.0), (1e-19, -5e-6), (1e-12, -5e-6)]);
        assert_eq!(step_end(&step, 0.0, -1.0).unwrap(), Some(1e-19));
        // Wrong direction, or a change within the current limit: no landmark.
        assert_eq!(step_end(&step, 0.0, 1.0).unwrap(), None);
        let small = points(&[(-1e-12, 0.0), (0.0, 0.0), (1e-19, -1e-6), (1e-12, -1e-6)]);
        assert_eq!(step_end(&small, 0.0, -1.0).unwrap(), None);
        // Two equal largest intervals are ambiguous.
        let tied = points(&[
            (-1e-12, 0.0),
            (0.0, 0.0),
            (1e-19, -5e-6),
            (2e-19, -10e-6),
            (1e-12, -10e-6),
        ]);
        assert_eq!(step_end(&tied, 0.0, -1.0).unwrap(), None);
        // A step ending at the corner would duplicate its landmark.
        let before = points(&[(-1e-12, 0.0), (-1e-19, 0.0), (0.0, -5e-6), (1e-12, -5e-6)]);
        assert_eq!(step_end(&before, 0.0, -1.0).unwrap(), None);
        // A step outside the corner's jump band is not this corner's step.
        let late = points(&[
            (-1e-12, 0.0),
            (0.6e-15, 0.0),
            (0.7e-15, -5e-6),
            (1e-12, -5e-6),
        ]);
        assert_eq!(step_end(&late, 0.0, -1.0).unwrap(), None);
    }
}
