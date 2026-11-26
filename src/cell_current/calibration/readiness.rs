use sha2::{Digest, Sha256 as DigestSha256};

use super::{Error, Result};

/// This amendment carries forward one immutable measured READY result. It
/// does not accept a caller-authored verdict or rerun readiness under changed
/// inputs. Its exact bytes bind the reviewed code, all 756 proofs and inputs.
#[derive(Debug)]
pub(crate) struct CalibrationReadiness {
    _sealed: (),
}

impl CalibrationReadiness {
    pub(crate) const SHA256: &'static str =
        "7a038443d561a68479f896731ae20d51062fb2c867bfacb1ed9104239823e8de";

    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > crate::cell_current::evidence::MAX_SUMMARY_BYTES
            || format!("{:x}", DigestSha256::digest(bytes)) != Self::SHA256
        {
            return Err(Error::Approval(
                "calibration requires the exact retained sixth R2 READY summary".into(),
            ));
        }
        Ok(Self { _sealed: () })
    }
}
