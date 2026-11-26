//! Read-only access to CPU droop step 5's transistor-level curve tables
//! (written by `tools/cell_char`; see docs/development/cpu-droop-step5-design.md).
//!
//! `tables.json` lists event classes with their slew and load axes and the
//! position of their curves in `tables.bin` (little-endian f64, slew-major).
//! Every curve holds the mean supply current (A) in each step of one shared
//! step grid, timed from the changed input's 50% crossing. A query blends the
//! four surrounding grid curves bilinearly, step by step, exactly as
//! `tools/cell_char/table.py` does; an axis with one value accepts only that
//! value.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

pub const FORMAT: &str = "droop-cell-char-tables-v1";

struct Class {
    slews: Vec<f64>,
    loads: Vec<f64>,
    offset: usize,
}

pub struct CurveTables {
    start_s: f64,
    step_s: f64,
    bins: usize,
    classes: Vec<Class>,
    values: Vec<f64>,
    /// Charge (C) of every stored curve, in file order.
    totals: Vec<f64>,
}

fn axis(value: &Value, what: &str) -> Result<Vec<f64>, String> {
    let list = value
        .as_array()
        .ok_or_else(|| format!("{what} must be a list"))?;
    let axis: Vec<f64> = list
        .iter()
        .map(|x| {
            x.as_f64()
                .ok_or_else(|| format!("{what} holds a non-number"))
        })
        .collect::<Result<_, _>>()?;
    if axis.is_empty()
        || axis.iter().any(|x| !x.is_finite())
        || axis.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(format!("{what} must be finite and increasing"));
    }
    Ok(axis)
}

/// (lower index, upper index, weight of the upper) for `x` on the axis, if inside.
fn locate(axis: &[f64], x: f64) -> Option<(usize, usize, f64)> {
    if axis.len() == 1 {
        return (x == axis[0]).then_some((0, 0, 0.0));
    }
    if !(axis[0] <= x && x <= axis[axis.len() - 1]) {
        return None;
    }
    let upper = axis
        .partition_point(|&value| value <= x)
        .clamp(1, axis.len() - 1);
    let lower = upper - 1;
    Some((
        lower,
        upper,
        (x - axis[lower]) / (axis[upper] - axis[lower]),
    ))
}

impl CurveTables {
    /// Load the tables from their folder, checking `tables.bin` against its recorded hash.
    pub fn load(folder: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            std::fs::read(folder.join(name)).map_err(|error| format!("{name}: {error}"))
        };
        let index: Value = serde_json::from_slice(&read("tables.json")?)
            .map_err(|error| format!("tables.json: {error}"))?;
        if index["format"] != FORMAT {
            return Err(format!("tables.json format must be {FORMAT}"));
        }
        let bytes = read("tables.bin")?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if index["bin_sha256"] != digest.as_str() {
            return Err(format!("tables.bin is {digest}, not the recorded hash"));
        }
        if bytes.len() % 8 != 0 {
            return Err("tables.bin is not a whole number of f64 values".into());
        }
        let values: Vec<f64> = bytes
            .chunks_exact(8)
            .map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap()))
            .collect();
        let number = |key: &str| {
            index[key]
                .as_f64()
                .ok_or_else(|| format!("tables.json {key} must be a number"))
        };
        let bins = index["bins"]
            .as_u64()
            .ok_or("tables.json bins must be an integer")? as usize;
        let (start_s, step_s) = (number("start_s")?, number("step_s")?);
        if bins == 0 || !start_s.is_finite() || !(step_s > 0.0) {
            return Err("tables.json step grid is invalid".into());
        }
        let mut classes = Vec::new();
        for (k, entry) in index["classes"]
            .as_array()
            .ok_or("tables.json classes must be a list")?
            .iter()
            .enumerate()
        {
            if entry["id"].as_u64() != Some(k as u64) {
                return Err(format!("class {k} is out of order"));
            }
            let slews = axis(&entry["slews_s"], "slews_s")?;
            let loads = axis(&entry["loads_f"], "loads_f")?;
            let offset = entry["offset_values"]
                .as_u64()
                .ok_or("offset_values must be an integer")? as usize;
            if offset + slews.len() * loads.len() * bins > values.len() {
                return Err(format!("class {k} runs past the end of tables.bin"));
            }
            classes.push(Class {
                slews,
                loads,
                offset,
            });
        }
        if classes.iter().any(|class| class.offset % bins != 0) {
            return Err("a class does not start on a curve boundary".into());
        }
        let totals = values
            .chunks_exact(bins)
            .map(|curve| curve.iter().sum::<f64>() * step_s)
            .collect();
        Ok(Self {
            start_s,
            step_s,
            bins,
            classes,
            values,
            totals,
        })
    }

    fn grid_curve(&self, index: usize) -> &[f64] {
        &self.values[index * self.bins..(index + 1) * self.bins]
    }

    /// The four surrounding grid curves (by index) and their bilinear weights.
    fn corners(&self, class: usize, slew_s: f64, load_f: f64) -> Result<[(f64, usize); 4], String> {
        let entry = self
            .classes
            .get(class)
            .ok_or_else(|| format!("no curve table {class}"))?;
        let (i0, i1, u) = locate(&entry.slews, slew_s)
            .ok_or_else(|| format!("slew {slew_s:e} s is outside table {class}"))?;
        let (j0, j1, w) = locate(&entry.loads, load_f)
            .ok_or_else(|| format!("load {load_f:e} F is outside table {class}"))?;
        let index = |i: usize, j: usize| entry.offset / self.bins + i * entry.loads.len() + j;
        Ok([
            ((1.0 - u) * (1.0 - w), index(i0, j0)),
            (u * (1.0 - w), index(i1, j0)),
            ((1.0 - u) * w, index(i0, j1)),
            (u * w, index(i1, j1)),
        ])
    }

    /// Total charge (C) of the blended curve: the same blend of the grid curves' charges.
    pub fn charge(&self, class: usize, slew_s: f64, load_f: f64) -> Result<f64, String> {
        Ok(self
            .corners(class, slew_s, load_f)?
            .iter()
            .map(|(weight, index)| weight * self.totals[*index])
            .sum())
    }

    /// The blended curve as PWL points (a step function: two points per step),
    /// or an error outside the class's grid.
    pub fn curve(&self, class: usize, slew_s: f64, load_f: f64) -> Result<Vec<(f64, f64)>, String> {
        let corners = self
            .corners(class, slew_s, load_f)?
            .map(|(weight, index)| (weight, self.grid_curve(index)));
        let mut points = Vec::with_capacity(2 * self.bins);
        for k in 0..self.bins {
            let mean: f64 = corners
                .iter()
                .map(|(weight, curve)| weight * curve[k])
                .sum();
            let t0 = self.start_s + k as f64 * self.step_s;
            points.push((t0, mean));
            points.push((t0 + self.step_s, mean));
        }
        Ok(points)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the system temporary directory, removed when dropped.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("droop-char-tables-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_tables(folder: &Path, curves: &[[f64; 2]], slews: &[f64], loads: &[f64]) {
        let bytes: Vec<u8> = curves
            .iter()
            .flat_map(|curve| curve.iter().flat_map(|value| value.to_le_bytes()))
            .collect();
        std::fs::write(folder.join("tables.bin"), &bytes).unwrap();
        let index = serde_json::json!({
            "format": FORMAT, "start_s": -1e-12, "step_s": 1e-12, "bins": 2,
            "bin_sha256": format!("{:x}", Sha256::digest(&bytes)),
            "classes": [{"id": 0, "slews_s": slews, "loads_f": loads, "offset_values": 0}],
        });
        std::fs::write(folder.join("tables.json"), index.to_string()).unwrap();
    }

    #[test]
    fn blends_neighbouring_curves_and_refuses_points_outside() {
        let folder = Scratch::new("blend");
        // Slew-major: (s0, l0), (s0, l1), (s1, l0), (s1, l1).
        write_tables(
            folder.path(),
            &[[1.0, 2.0], [3.0, 4.0], [5.0, 6.0], [7.0, 8.0]],
            &[1e-11, 3e-11],
            &[0.0, 2e-15],
        );
        let tables = CurveTables::load(folder.path()).unwrap();
        let points = tables.curve(0, 2e-11, 1e-15).unwrap();
        // Centre of the cell: mean of the four corners, step by step.
        assert_eq!(points.len(), 4);
        assert!((points[0].1 - 4.0).abs() < 1e-12 && (points[2].1 - 5.0).abs() < 1e-12);
        assert_eq!((points[0].0, points[1].0), (-1e-12, 0.0));
        // A grid point returns its own curve; the upper edge is inside.
        assert_eq!(tables.curve(0, 3e-11, 2e-15).unwrap()[0].1, 7.0);
        assert!(tables.curve(0, 3.1e-11, 0.0).is_err());
        // Charge of the centre blend: means 4 and 5 over two 1 ps steps.
        assert!((tables.charge(0, 2e-11, 1e-15).unwrap() - 9e-12).abs() < 1e-24);
        assert!(tables.curve(1, 2e-11, 0.0).is_err());
    }

    #[test]
    fn charge_matches_the_blended_curve_in_a_later_class() {
        let folder = Scratch::new("charge");
        let curves: [[f64; 2]; 4] = [[9.0, 9.0], [1.0, 3.0], [5.0, 7.0], [2.0, 2.0]];
        let bytes: Vec<u8> = curves
            .iter()
            .flat_map(|curve| curve.iter().flat_map(|value| value.to_le_bytes()))
            .collect();
        std::fs::write(folder.path().join("tables.bin"), &bytes).unwrap();
        // Class 0 holds the first curve; class 1 (offset 2 values) the other three.
        let index = serde_json::json!({
            "format": FORMAT, "start_s": 0.0, "step_s": 1e-12, "bins": 2,
            "bin_sha256": format!("{:x}", Sha256::digest(&bytes)),
            "classes": [
                {"id": 0, "slews_s": [1e-11], "loads_f": [0.0], "offset_values": 0},
                {"id": 1, "slews_s": [1e-11, 2e-11, 4e-11], "loads_f": [0.0], "offset_values": 2},
            ],
        });
        std::fs::write(folder.path().join("tables.json"), index.to_string()).unwrap();
        let tables = CurveTables::load(folder.path()).unwrap();
        for slew in [1e-11, 1.3e-11, 2e-11, 3.5e-11, 4e-11] {
            let points = tables.curve(1, slew, 0.0).unwrap();
            let integral: f64 = points
                .chunks(2)
                .map(|pair| (pair[1].0 - pair[0].0) * pair[0].1)
                .sum();
            let charge = tables.charge(1, slew, 0.0).unwrap();
            assert!(
                (charge - integral).abs() < 1e-24,
                "{slew}: {charge} vs {integral}"
            );
        }
        assert!((tables.charge(0, 1e-11, 0.0).unwrap() - 18e-12).abs() < 1e-24);
    }

    #[test]
    fn single_value_axis_accepts_only_that_value_and_hash_is_checked() {
        let folder = Scratch::new("single");
        write_tables(
            folder.path(),
            &[[1.0, 1.0], [3.0, 5.0]],
            &[1e-11, 2e-11],
            &[0.0],
        );
        let tables = CurveTables::load(folder.path()).unwrap();
        assert!((tables.curve(0, 1.5e-11, 0.0).unwrap()[2].1 - 3.0).abs() < 1e-12);
        assert!(tables.curve(0, 1.5e-11, 1e-18).is_err());
        std::fs::write(folder.path().join("tables.bin"), [0u8; 32]).unwrap();
        assert!(CurveTables::load(folder.path()).is_err());
    }
}
