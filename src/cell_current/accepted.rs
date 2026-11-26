//! Read-only access to the accepted cell-current model (`34d48aab`) for
//! whole-chip estimates such as `src/bin/cpu_droop.rs`.
//!
//! The library is read from its assembly folder (`summary.json` plus ordered
//! chunks), checked against the accepted identity, and parsed with the refined
//! manifest and profile rebuilt from committed fixtures, as the model tests do.
//! Curves are available at any slew and load inside each event's calibrated
//! axes; the held-out acceptance supports the model only at its tested points.

use super::model::Model;
use super::types::Sha256;
use super::{parse_inputs, parse_profile, uneven_grid, Error, EventId, Result};
use sha2::{Digest, Sha256 as DigestSha256};
use std::path::Path;

/// SHA-256 of the accepted model library (promoted November 10, 2026).
pub const ACCEPTED_MODEL_SHA256: &str =
    "34d48aab3d368452573ddc7c3e896345eff35f7c656a1be352108642c0d42764";

const MANIFEST: &[u8] =
    include_bytes!("../../fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json");
const BASE_MANIFEST: &[u8] =
    include_bytes!("../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json");
const BASE_PROFILE: &[u8] = include_bytes!(
    "../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-nand-baseline-provisional.json"
);

pub struct AcceptedModel {
    model: Model,
}

impl AcceptedModel {
    /// Load the accepted model from its assembly folder.
    pub fn load(folder: &Path) -> Result<Self> {
        let read = |path: &Path| {
            std::fs::read(path)
                .map_err(|error| Error::input(format!("{}: {error}", path.display())))
        };
        let summary: serde_json::Value =
            serde_json::from_slice(&read(&folder.join("summary.json"))?)
                .map_err(|error| Error::input(format!("model summary is not JSON: {error}")))?;
        let chunks = summary["library"]["chunks"]
            .as_array()
            .ok_or_else(|| Error::input("model summary lists no chunks"))?;
        let mut bytes = Vec::new();
        for chunk in chunks {
            let path = chunk["path"]
                .as_str()
                .ok_or_else(|| Error::input("model chunk path is missing"))?;
            bytes.extend(read(&folder.join(path))?);
        }
        let digest = format!("{:x}", DigestSha256::digest(&bytes));
        if digest != ACCEPTED_MODEL_SHA256 {
            return Err(Error::input(format!(
                "model library is {digest}, not the accepted {ACCEPTED_MODEL_SHA256}"
            )));
        }
        let inputs = parse_inputs(MANIFEST)?;
        let base_inputs = parse_inputs(BASE_MANIFEST)?;
        let base = parse_profile(BASE_PROFILE, &base_inputs)?;
        let refined = uneven_grid::parse(
            uneven_grid::REFINED_POLICY_BYTES,
            &inputs,
            &base_inputs,
            &base,
        )?;
        let model = Model::parse(
            &bytes,
            &Sha256::try_new(digest, "accepted model")?,
            &inputs,
            &refined,
        )?;
        Ok(Self { model })
    }

    /// Signed supply current (A) against time from the input's 50% crossing (s),
    /// or an error when the slew or load lies outside the event's calibrated axes.
    pub fn curve(&self, event: u16, slew_s: f64, load_f: f64) -> Result<Vec<(f64, f64)>> {
        let curve = self
            .model
            .curve_in_range(EventId::try_new(event)?, slew_s, load_f)?;
        Ok(curve
            .points()
            .iter()
            .map(|point| (point.t_s(), point.value()))
            .collect())
    }
}
