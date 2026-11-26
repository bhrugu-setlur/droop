//! Closed, user-approved calibration-49 diagnostic settings. No general override.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecoveryArm {
    Baseline,
    VoltageHalf,
    VoltageHalfClockIterations1000,
    MuxChargeHalfClock62p5fs,
    MuxChargeQuarterClock125fs,
}

pub(crate) const COORDINATES: [(u16, u8, u8); 4] = [(28, 3, 0), (34, 1, 1), (34, 2, 1), (34, 2, 2)];
pub(crate) const CONTRACT_SHA256: &str =
    "7f9c949ce0e2140048c48a9c9466f7d77a198b8b1a31799fc890f5694844fd38";
pub(crate) const MATRIX_SHA256: &str =
    "cfe2085c1c4d66f2b84ae244995a4ee74b775f4eb865bcab86c3b204c2de0efd";

// Separate user-approved scope; never widen the original four-case route.
pub(crate) const FIVE_CASE_COORDINATES: [(u16, u8, u8); 5] =
    [(28, 3, 0), (34, 1, 1), (34, 2, 1), (34, 2, 2), (35, 0, 3)];
pub(crate) const FIVE_CASE_PROFILE_SHA256: &str =
    "9c0c2b7b7ad4961c6a9e6a4de703b6f8731df796126731b9369b5c140179dde4";
pub(crate) const FIVE_CASE_CONTRACT_SHA256: &str =
    "600bb247e810fc03ca0214ec8b97bdb84a85ee9f5411dcd7b169c8a4978b1e1e";
pub(crate) const FIVE_CASE_MATRIX_SHA256: &str =
    "5859656ad441d34cce10c6fcceab4e095f997d1f28158be8b8007f157126d665";

impl RecoveryArm {
    pub(crate) fn from_profile_sha256(hash: &str) -> Option<Self> {
        match hash {
            "986ddccae5358319ef7968cbc2d8f6f49a04926c5e8950ae0e0833f22d10e1d7" => {
                Some(Self::Baseline)
            }
            "cb5aebc4a4a47b0a3a5731ff12a335d96228696370d58f7c6779f8bcce8f458c" => {
                Some(Self::VoltageHalf)
            }
            "a9412aa45df89084a9717bab5722aadde185a681ec5e38c55fe43ac057987133" => {
                Some(Self::VoltageHalfClockIterations1000)
            }
            "4641a35024244f986770229af58a105d7992e70d1d2557b5405ef977cfddf2df" => {
                Some(Self::MuxChargeHalfClock62p5fs)
            }
            "041aa6f64e0feba7dc84d59ecc35d5b29e23b9a8e52c62d43ecb82846a2c659f" => {
                Some(Self::MuxChargeQuarterClock125fs)
            }
            _ => None,
        }
    }
    pub(crate) fn from_calibration_profile_sha256(hash: &str) -> Option<Self> {
        match hash {
            super::process::CALIBRATION_SOURCE_POINT_PROFILE_SHA256 => {
                Some(Self::MuxChargeHalfClock62p5fs)
            }
            super::process::CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256
            | super::process::CALIBRATION_CELL_TRUNCATION_PROFILE_SHA256
            | super::process::CALIBRATION_CLOCK_TRUNCATION_PROFILE_SHA256
            | super::process::CALIBRATION_CLOCK_BALANCE_PROFILE_SHA256
            | super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
            | super::process::CALIBRATION_CLOCK_SELECTIVE_MIDPOINT_PROFILE_SHA256 => {
                Some(Self::MuxChargeQuarterClock125fs)
            }
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::VoltageHalf => "voltage-half",
            Self::VoltageHalfClockIterations1000 => "voltage-half-clock-iterations1000",
            Self::MuxChargeHalfClock62p5fs => "mux-charge-half-clock-62p5fs",
            Self::MuxChargeQuarterClock125fs => "mux-charge-quarter-clock-125fs",
        }
    }

    pub(crate) fn source_point(self) -> bool {
        matches!(
            self,
            Self::MuxChargeHalfClock62p5fs | Self::MuxChargeQuarterClock125fs
        )
    }

    pub(crate) fn contract_sha256(self) -> &'static str {
        if self.source_point() {
            "87835ff257e342cbab336f22697186cbb931086e2044067402cf2133ceed4baa"
        } else {
            CONTRACT_SHA256
        }
    }

    pub(crate) fn matrix_sha256(self) -> &'static str {
        if self.source_point() {
            "f05bb987a9b73fd6414295c68f4fbc279adabfbc31ea58798749703acf46f522"
        } else {
            MATRIX_SHA256
        }
    }
}
