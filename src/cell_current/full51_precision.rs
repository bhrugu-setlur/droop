//! User-authorized, fixed calibration precision comparisons; no general override.
use super::{events, Case, CaseKind, Error, InputManifest, ReferenceProfile, Result};
use sha2::{Digest, Sha256};

pub(crate) const COORDINATES: [(u16, u8, u8); 5] =
    [(13, 0, 1), (34, 1, 3), (34, 1, 6), (47, 6, 4), (71, 1, 1)];
pub(crate) const HALF_PROFILE_SHA256: &str =
    "2b73db2787d026006243525d986bf93bf199b8d35d8b38ad5bbb6ee74cd6ba93";
pub(crate) const CONTRACT_SHA256: &str =
    "ac35da95b6fd355fa7a8b415e252ece7d6a1c8df9c0d2c31e7a5ad392af4677c";

pub(crate) const RELATIVE_PROFILE_SHA256: &str =
    "c5fa21e8a3a51e0bcc1f9c18cb64a7209d41601448fbf76177a7d6e083695c5e";
pub(crate) const RELATIVE_CONTRACT_SHA256: &str =
    "265185baa9f2a9ac0e99ef8912886198ac7a33ecb7f147f489846f06aa8459ad";
pub(crate) const RELATIVE_THREE_QUARTER_PROFILE_SHA256: &str =
    "51a712c0c982d32309323e2da06c24d08faa65d85dc3533e1fa3c39e12a38c34";
pub(crate) const RELATIVE_THREE_QUARTER_PROFILE_BYTES: usize = 7_303_986;
pub(crate) const RELATIVE_THREE_QUARTER_CONTRACT_SHA256: &str =
    "e62191f223cf63bf8e72db46fe963ca1d9ea43c47fbcf4cf2d02b71fa7683ab7";

pub(crate) const TRUNCATION_PROFILE_SHA256: &str =
    "0cc1446a5a687f94384271d83d94880929f2ebca4835abf98fbe5a97e60cdda6";
pub(crate) const TRUNCATION_CONTRACT_SHA256: &str =
    "947b4c8ab93e44cffa08ff48bb975e08d39c86b0fed649393038639ec22ed35f";
pub(crate) const CELL_TRUNCATION_PROFILE_SHA256: &str =
    "2f4d810ea82ca1acf6b6a34aa1b97147acebfb9e9e7e83dcca3732b9e1df448d";
pub(crate) const CELL_TRUNCATION_CONTRACT_SHA256: &str =
    "dcd42860086e60b05ceeb9d0b9735c7fb0f971d59a77c2532b2001adcd4ba0b4";
pub(crate) const CLOCK_TRUNCATION_PROFILE_SHA256: &str =
    "5f0c6261367f705e9264a9a883087d82d8a10cecdc2a5c4d892386616c1ffb9d";
pub(crate) const CLOCK_TRUNCATION_CONTRACT_SHA256: &str =
    "591add0dc78dfc95f7b74c020e1ce016eb742de2d876a7b5aaa579843052026f";
pub(crate) const CLOCK_BALANCE_PROFILE_SHA256: &str =
    "2b9148cb88e670288497d800a0283ab11f0e873fc6c30b0eda9c4196831f984c";
pub(crate) const CLOCK_BALANCE_CONTRACT_SHA256: &str =
    "37dd2595252f0c85ccbb1f35b109edb182e9478b10e0381981a14ed5566ff415";
pub(crate) const CLOCK_COORDINATES: [(u16, u8, u8); 6] = [
    (13, 0, 1),
    (34, 1, 3),
    (34, 1, 6),
    (34, 3, 3),
    (47, 6, 4),
    (71, 1, 1),
];
pub(crate) const CLOCK_BALANCE_COORDINATES: [(u16, u8, u8); 7] = [
    (13, 0, 1),
    (34, 1, 3),
    (34, 1, 6),
    (34, 2, 1),
    (34, 3, 3),
    (47, 6, 4),
    (71, 1, 1),
];

pub(crate) const CLOCK_SELECTIVE_MIDPOINT_GRID_PROFILE_SHA256: &str =
    "1398399be436b28a9b1914017759b717537650ad874a04ff368e22cb87793b9e";
pub(crate) const CLOCK_SELECTIVE_MIDPOINT_GRID_CONTRACT_SHA256: &str =
    "cff88cae68ecccea6887a31f9f952ee91eff8c1e3292661d5fb68b25a5d3d5a0";
pub(crate) const CLOCK_SELECTIVE_MIDPOINT_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
    (34, 3, 1),
    (34, 1, 1),
    (34, 2, 6),
    (34, 1, 4),
    (34, 1, 6),
    (35, 0, 2),
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 5),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 3, 0),
    (34, 3, 2),
    (34, 3, 4),
    (34, 3, 3),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
];

pub(crate) const CLOCK_SELECTIVE_FINE_GRID_PROFILE_SHA256: &str =
    "e8b938fb83dea470f4575a7248a3641deb74d84517c22633443f530a03a1a093";
pub(crate) const CLOCK_SELECTIVE_FINE_GRID_CONTRACT_SHA256: &str =
    "bd6729a108aaaa435f366f5540d32a2f28a959ea1ef62b1534e6927822208fbd";

pub(crate) const CLOCK_SELECTIVE_NO_BYPASS_GRID_PROFILE_SHA256: &str =
    "6acee33d3473a633311ecdf9d43ff8fd1fd839727703ea91aeced6328142c40a";
pub(crate) const CLOCK_SELECTIVE_NO_BYPASS_GRID_CONTRACT_SHA256: &str =
    "e4fceae8f0def088548adc36a3947c481a601cf6d5026ba4830faa929fe4cf93";
pub(crate) const CLOCK_SELECTIVE_NO_BYPASS_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (34, 3, 3),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
    (34, 3, 1),
    (34, 1, 1),
    (34, 2, 6),
    (34, 1, 4),
    (34, 1, 6),
    (35, 0, 2),
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 5),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 3, 0),
    (34, 3, 2),
    (34, 3, 4),
];

pub(crate) const CLOCK_SPLIT_COARSE_NO_BYPASS_GRID_PROFILE_SHA256: &str =
    "c2f3130b88b0d2780d192d7680746e311c0d1eaca41b8ced838fd31dc098f1df";
pub(crate) const CLOCK_SPLIT_COARSE_NO_BYPASS_GRID_CONTRACT_SHA256: &str =
    "32b5513f3b926f90b8d4563cb0c71502deff1c1cd0006d0e8f25be1dcc9907da";
pub(crate) const CLOCK_SPLIT_COARSE_NO_BYPASS_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (34, 3, 1),
    (34, 1, 1),
    (34, 2, 6),
    (34, 1, 4),
    (34, 1, 6),
    (35, 0, 2),
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 5),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 3, 0),
    (34, 3, 2),
    (34, 3, 3),
    (34, 3, 4),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
];

pub(crate) const CLOCK_SPLIT_NO_BYPASS_GRID_PROFILE_SHA256: &str =
    "4cb0de25a3b24c0897f87c27e2c408494f9bbf87b9456f9cf7ce8c85c4c6b01e";
pub(crate) const CLOCK_SPLIT_NO_BYPASS_GRID_CONTRACT_SHA256: &str =
    "2163ad70000f8150201e2369b4ba62733ccdc2e8f1370a17aa5f9f930faeb701";
pub(crate) const CLOCK_SPLIT_NO_BYPASS_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (34, 1, 1),
    (34, 2, 6),
    (34, 1, 4),
    (34, 1, 6),
    (35, 0, 2),
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 5),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 3, 0),
    (34, 3, 1),
    (34, 3, 2),
    (34, 3, 3),
    (34, 3, 4),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
];

pub(crate) const CLOCK_THREE_EIGHTH_NO_BYPASS_GRID_PROFILE_SHA256: &str =
    "ee7cfcf8f8f175b675605f7e3c5356dd0b0ae4d31e8941591bcbf35e0a29572f";
pub(crate) const CLOCK_THREE_EIGHTH_NO_BYPASS_GRID_CONTRACT_SHA256: &str =
    "348e5393282f4c2df67f96dd143f67aa11751cf303923fc302181ebbd436c630";
pub(crate) const CLOCK_THREE_EIGHTH_NO_BYPASS_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (34, 2, 6),
    (34, 1, 4),
    (34, 1, 6),
    (35, 0, 2),
    (34, 1, 1),
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 5),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 3, 0),
    (34, 3, 1),
    (34, 3, 2),
    (34, 3, 3),
    (34, 3, 4),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
];

pub(crate) const CLOCK_HALF_NO_BYPASS_GRID_PROFILE_SHA256: &str =
    "a7c3ba9fabf196c4a012f698c7443b106b0d5c9de78c89ef01ab9a61cb3c9bec";
pub(crate) const CLOCK_HALF_NO_BYPASS_GRID_CONTRACT_SHA256: &str =
    "50a74dff95450b3ccb191b3926bac0e1c873ec4ef88d0bb81fa562c5e64977b1";

pub(crate) const CLOCK_MIDDLE_TRAPEZOIDAL_GRID_PROFILE_SHA256: &str =
    "f66aef6ba9d49d23217fe32fa01101351ed1a455232615168a20d9e1183aea44";
pub(crate) const CLOCK_MIDDLE_TRAPEZOIDAL_GRID_CONTRACT_SHA256: &str =
    "d66beaf3a452c17e85b5c99db4d7ca7be47d47b6fc33774068c283f72975d4b8";

pub(crate) const CLOCK_SWITCHING_TRAPEZOIDAL_GRID_PROFILE_SHA256: &str =
    "5f5957e1f127054fdb842191ace2f9f41b4387bb2c203911de6bd10ad825588c";
pub(crate) const CLOCK_SWITCHING_TRAPEZOIDAL_GRID_CONTRACT_SHA256: &str =
    "6b37236d9d3298e8539fe6e694c7d747732c355e3ca66fa8df33dc94c264735c";

pub(crate) const CLOCK_LEVEL_200K_GRID_PROFILE_SHA256: &str =
    "b17ae9f55c1a9028a289f4afdfe1674619c2ac659866c322e2339bb9c09a568c";
pub(crate) const CLOCK_LEVEL_200K_GRID_CONTRACT_SHA256: &str =
    "d9f5e4f27ae45489faec58da32d98c1c6f3c819958e53602999d60c1c6025dc3";

pub(crate) const CLOCK_LEVEL_ITERATION_GRID_PROFILE_SHA256: &str =
    "e12333fb7c40d0691744c289bd47fe4491fa7d6d0f055c1c3f409bb438edd86b";
pub(crate) const CLOCK_LEVEL_ITERATION_GRID_CONTRACT_SHA256: &str =
    "bd5ca8f79582e0d18c9b00185c8f0a1be0b3ca4f4231fc5e52b3e819fef161c4";

pub(crate) const CLOCK_BYPASS_750K_GRID_PROFILE_SHA256: &str =
    "4cdfd75490191f889c428ed79788cf1e42ed44433fd0dcdd6cce2548965d2ae6";
pub(crate) const CLOCK_BYPASS_750K_GRID_CONTRACT_SHA256: &str =
    "b02f10643a9ae99eb61c327336482cc2298c2ba063ea39bd83235b50b7f45991";

pub(crate) const CLOCK_BYPASS_500K_GRID_PROFILE_SHA256: &str =
    "abdbe8594a0bd57e996ce30a42ad19d0a67573f156a4d6685362d7a522f4d9b8";
pub(crate) const CLOCK_BYPASS_500K_GRID_CONTRACT_SHA256: &str =
    "739ffbcf64eeb89ed62a91b2ae26a60b07f45cd59ed57c07c4b010ff977f723c";

pub(crate) const CLOCK_BYPASS_200K_GRID_PROFILE_SHA256: &str =
    "6c0243117e906ec04470932edd492d008d9fd14f4e7d0a9b7bb2d0295590ba5b";
pub(crate) const CLOCK_BYPASS_200K_GRID_CONTRACT_SHA256: &str =
    "4db5c96561e6aeaa6e70ac1842528d19bab452243cf2884fb73c12b2da37e028";

pub(crate) const CLOCK_BYPASS_ITERATION_GRID_PROFILE_SHA256: &str =
    "f05358fcfee401b6923fec9fe56400eee220f4a87b40b628aff92a5bda78610f";
pub(crate) const CLOCK_BYPASS_ITERATION_GRID_CONTRACT_SHA256: &str =
    "bdf01ddc0fef52e7ce32a65f5f61be5561c8ceeafb86c4e45440496d364443fa";

pub(crate) const CLOCK_NO_BYPASS_GRID_PROFILE_SHA256: &str =
    "10460d70623526c18dab581d427651ad6b2aa27d345019f992bd5220cec19c02";
pub(crate) const CLOCK_NO_BYPASS_GRID_CONTRACT_SHA256: &str =
    "8c26ecf7adfed94d6d05e62245747fd28f11d11bba43ae995536a83396721ba9";

pub(crate) const CLOCK_ITERATION_GRID_PROFILE_SHA256: &str =
    "72e829c2774bbe2a1bc67f31013670881073519bd0d34cb0b809fbe748195537";
pub(crate) const CLOCK_ITERATION_GRID_CONTRACT_SHA256: &str =
    "f08d9cbe15bc63680623a25fd600a3f5a020d569bd0ec1d692741f3cbb2f070f";

pub(crate) const CLOCK_EULER_GRID_PROFILE_SHA256: &str =
    "ea316ce55e47965a50669096970c86abf0bbaa3a0bf5374c04ee17b89f3c5f5a";
pub(crate) const CLOCK_EULER_GRID_CONTRACT_SHA256: &str =
    "e8dc671f591a6f24ec9d1565fc57fa9c01d12876f86911ab9c7bb81482f11584";

pub(crate) const CLOCK_FIRST_ORDER_GRID_PROFILE_SHA256: &str =
    "b74653990fe4d84647cb352ff94b1c15867adb2814c0affddf1d4e5176ba07dc";
pub(crate) const CLOCK_FIRST_ORDER_GRID_CONTRACT_SHA256: &str =
    "c6061c26a8eec80d18caf711517576aaa349df62b162db82111b9979b97d22b1";

pub(crate) const CLOCK_CHARGE_GRID_PROFILE_SHA256: &str =
    "0a0e3436d07ea26ca91bd7c35f94cbaaf00ba314426c1544e6b35a8cea7cba1f";
pub(crate) const CLOCK_CHARGE_GRID_CONTRACT_SHA256: &str =
    "0a1032f03c8a1b0be72bee7b351d2bf0f68003c321583785aee87a60a027e660";

pub(crate) const CLOCK_QUARTER_GRID_PROFILE_SHA256: &str =
    "4de23c9b3f34746a2c3d3bd4db22b00443b21f9a0bc729ca480cb00b06bae470";
pub(crate) const CLOCK_QUARTER_GRID_CONTRACT_SHA256: &str =
    "871eb2f621c025ec489325197d56c38ff4d0fe45e2762ba64cb80b2ec08c852a";
pub(crate) const CLOCK_QUARTER_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 1),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 4),
    (34, 1, 5),
    (34, 1, 6),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 2, 6),
    (34, 3, 0),
    (34, 3, 1),
    (34, 3, 2),
    (34, 3, 3),
    (34, 3, 4),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 2),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
];

// Retained failure conditions lead; every other clock-grid condition keeps its order.
pub(crate) const CLOCK_ITERATION_GRID_COORDINATES: [(u16, u8, u8); 101] = [
    (34, 1, 4),
    (34, 1, 6),
    (35, 0, 2),
    (34, 1, 1),
    (13, 0, 1),
    (34, 0, 0),
    (34, 0, 1),
    (34, 0, 2),
    (34, 0, 3),
    (34, 0, 4),
    (34, 0, 5),
    (34, 0, 6),
    (34, 1, 0),
    (34, 1, 2),
    (34, 1, 3),
    (34, 1, 5),
    (34, 2, 0),
    (34, 2, 1),
    (34, 2, 2),
    (34, 2, 3),
    (34, 2, 4),
    (34, 2, 5),
    (34, 2, 6),
    (34, 3, 0),
    (34, 3, 1),
    (34, 3, 2),
    (34, 3, 3),
    (34, 3, 4),
    (34, 3, 5),
    (34, 3, 6),
    (34, 4, 0),
    (34, 4, 1),
    (34, 4, 2),
    (34, 4, 3),
    (34, 4, 4),
    (34, 4, 5),
    (34, 4, 6),
    (34, 5, 0),
    (34, 5, 1),
    (34, 5, 2),
    (34, 5, 3),
    (34, 5, 4),
    (34, 5, 5),
    (34, 5, 6),
    (34, 6, 0),
    (34, 6, 1),
    (34, 6, 2),
    (34, 6, 3),
    (34, 6, 4),
    (34, 6, 5),
    (34, 6, 6),
    (35, 0, 0),
    (35, 0, 1),
    (35, 0, 3),
    (35, 0, 4),
    (35, 0, 5),
    (35, 0, 6),
    (35, 1, 0),
    (35, 1, 1),
    (35, 1, 2),
    (35, 1, 3),
    (35, 1, 4),
    (35, 1, 5),
    (35, 1, 6),
    (35, 2, 0),
    (35, 2, 1),
    (35, 2, 2),
    (35, 2, 3),
    (35, 2, 4),
    (35, 2, 5),
    (35, 2, 6),
    (35, 3, 0),
    (35, 3, 1),
    (35, 3, 2),
    (35, 3, 3),
    (35, 3, 4),
    (35, 3, 5),
    (35, 3, 6),
    (35, 4, 0),
    (35, 4, 1),
    (35, 4, 2),
    (35, 4, 3),
    (35, 4, 4),
    (35, 4, 5),
    (35, 4, 6),
    (35, 5, 0),
    (35, 5, 1),
    (35, 5, 2),
    (35, 5, 3),
    (35, 5, 4),
    (35, 5, 5),
    (35, 5, 6),
    (35, 6, 0),
    (35, 6, 1),
    (35, 6, 2),
    (35, 6, 3),
    (35, 6, 4),
    (35, 6, 5),
    (35, 6, 6),
    (47, 6, 4),
    (71, 1, 1),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arm {
    Baseline,
    VoltageHalf,
    RelativeHalf,
    RelativeThreeQuarter,
    TruncationHalf,
    CellTruncationHalf,
    ClockTruncationThreeQuarter,
    ClockTruncationFiveEighth,
    ClockQuarterGrid,
    ClockChargeGrid,
    ClockFirstOrderGrid,
    ClockEulerGrid,
    ClockIterationGrid,
    ClockNoBypassGrid,
    ClockBypassIterationGrid,
    ClockBypass200kGrid,
    ClockBypass500kGrid,
    ClockBypass750kGrid,
    ClockLevelIterationGrid,
    ClockLevel200kGrid,
    ClockSwitchingTrapezoidalGrid,
    ClockThreeEighthNoBypassGrid,
    ClockSplitNoBypassGrid,
    ClockSplitCoarseNoBypassGrid,
    ClockSelectiveNoBypassGrid,
    ClockSelectiveFineGrid,
    ClockSelectiveMidpointGrid,
    ClockHalfNoBypassGrid,
    ClockMiddleTrapezoidalGrid,
}

impl Arm {
    pub(crate) fn from_profile(hash: &str) -> Option<Self> {
        match hash {
            super::process::CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256 => Some(Self::Baseline),
            HALF_PROFILE_SHA256 => Some(Self::VoltageHalf),
            RELATIVE_PROFILE_SHA256 => Some(Self::RelativeHalf),
            RELATIVE_THREE_QUARTER_PROFILE_SHA256 => Some(Self::RelativeThreeQuarter),
            TRUNCATION_PROFILE_SHA256 => Some(Self::TruncationHalf),
            CELL_TRUNCATION_PROFILE_SHA256 => Some(Self::CellTruncationHalf),
            CLOCK_TRUNCATION_PROFILE_SHA256 => Some(Self::ClockTruncationThreeQuarter),
            CLOCK_BALANCE_PROFILE_SHA256 => Some(Self::ClockTruncationFiveEighth),
            CLOCK_QUARTER_GRID_PROFILE_SHA256 => Some(Self::ClockQuarterGrid),
            CLOCK_NO_BYPASS_GRID_PROFILE_SHA256 => Some(Self::ClockNoBypassGrid),
            CLOCK_SPLIT_NO_BYPASS_GRID_PROFILE_SHA256 => Some(Self::ClockSplitNoBypassGrid),
            CLOCK_SELECTIVE_FINE_GRID_PROFILE_SHA256 => Some(Self::ClockSelectiveFineGrid),
            CLOCK_SELECTIVE_MIDPOINT_GRID_PROFILE_SHA256 => Some(Self::ClockSelectiveMidpointGrid),
            CLOCK_SELECTIVE_NO_BYPASS_GRID_PROFILE_SHA256 => Some(Self::ClockSelectiveNoBypassGrid),
            CLOCK_SPLIT_COARSE_NO_BYPASS_GRID_PROFILE_SHA256 => {
                Some(Self::ClockSplitCoarseNoBypassGrid)
            }
            CLOCK_THREE_EIGHTH_NO_BYPASS_GRID_PROFILE_SHA256 => {
                Some(Self::ClockThreeEighthNoBypassGrid)
            }
            CLOCK_HALF_NO_BYPASS_GRID_PROFILE_SHA256 => Some(Self::ClockHalfNoBypassGrid),
            CLOCK_MIDDLE_TRAPEZOIDAL_GRID_PROFILE_SHA256 => Some(Self::ClockMiddleTrapezoidalGrid),
            CLOCK_SWITCHING_TRAPEZOIDAL_GRID_PROFILE_SHA256 => {
                Some(Self::ClockSwitchingTrapezoidalGrid)
            }
            CLOCK_LEVEL_200K_GRID_PROFILE_SHA256 => Some(Self::ClockLevel200kGrid),
            CLOCK_LEVEL_ITERATION_GRID_PROFILE_SHA256 => Some(Self::ClockLevelIterationGrid),
            CLOCK_BYPASS_750K_GRID_PROFILE_SHA256 => Some(Self::ClockBypass750kGrid),
            CLOCK_BYPASS_500K_GRID_PROFILE_SHA256 => Some(Self::ClockBypass500kGrid),
            CLOCK_BYPASS_200K_GRID_PROFILE_SHA256 => Some(Self::ClockBypass200kGrid),
            CLOCK_BYPASS_ITERATION_GRID_PROFILE_SHA256 => Some(Self::ClockBypassIterationGrid),
            CLOCK_ITERATION_GRID_PROFILE_SHA256 => Some(Self::ClockIterationGrid),
            CLOCK_EULER_GRID_PROFILE_SHA256 => Some(Self::ClockEulerGrid),
            CLOCK_FIRST_ORDER_GRID_PROFILE_SHA256 => Some(Self::ClockFirstOrderGrid),
            CLOCK_CHARGE_GRID_PROFILE_SHA256 => Some(Self::ClockChargeGrid),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::VoltageHalf => "voltage-half",
            Self::RelativeHalf => "relative-half",
            Self::RelativeThreeQuarter => "relative-three-quarter",
            Self::TruncationHalf => "truncation-half",
            Self::CellTruncationHalf => "cell-truncation-half",
            Self::ClockTruncationThreeQuarter => "clock-truncation-three-quarter",
            Self::ClockTruncationFiveEighth => "clock-truncation-five-eighth",
            Self::ClockQuarterGrid => "clock-quarter-grid",
            Self::ClockNoBypassGrid => "clock-no-bypass-grid",
            Self::ClockSplitNoBypassGrid => "clock-split-no-bypass-grid",
            Self::ClockSelectiveFineGrid => "clock-selective-fine-grid",
            Self::ClockSelectiveMidpointGrid => "clock-selective-midpoint-grid",
            Self::ClockSelectiveNoBypassGrid => "clock-selective-no-bypass-grid",
            Self::ClockSplitCoarseNoBypassGrid => "clock-split-coarse-no-bypass-grid",
            Self::ClockThreeEighthNoBypassGrid => "clock-three-eighth-no-bypass-grid",
            Self::ClockHalfNoBypassGrid => "clock-half-no-bypass-grid",
            Self::ClockMiddleTrapezoidalGrid => "clock-middle-trapezoidal-grid",
            Self::ClockSwitchingTrapezoidalGrid => "clock-switching-trapezoidal-grid",
            Self::ClockLevel200kGrid => "clock-level-200k-grid",
            Self::ClockLevelIterationGrid => "clock-level-iteration-grid",
            Self::ClockBypass750kGrid => "clock-bypass-750k-grid",
            Self::ClockBypass500kGrid => "clock-bypass-500k-grid",
            Self::ClockBypass200kGrid => "clock-bypass-200k-grid",
            Self::ClockBypassIterationGrid => "clock-bypass-iteration-grid",
            Self::ClockIterationGrid => "clock-iteration-grid",
            Self::ClockEulerGrid => "clock-euler-grid",
            Self::ClockFirstOrderGrid => "clock-first-order-grid",
            Self::ClockChargeGrid => "clock-charge-grid",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Baseline => "full51-precision-baseline-20261014-r2-2",
            Self::VoltageHalf => "full51-precision-voltage-half-20261014-r2-2",
            Self::RelativeHalf => "full51-relative-half-20261014-r2-1",
            Self::RelativeThreeQuarter => "full51-relative-three-quarter-20261014-r2-1",
            Self::TruncationHalf => "full51-truncation-half-20261014-r2-1",
            Self::CellTruncationHalf => "full51-cell-truncation-half-20261014-r2-1",
            Self::ClockTruncationThreeQuarter => {
                "full51-clock-truncation-three-quarter-20261015-r2-1"
            }
            Self::ClockTruncationFiveEighth => "full51-clock-truncation-five-eighth-20261015-r2-1",
            Self::ClockQuarterGrid => "full51-clock-quarter-grid-20261015-r2-1",
            Self::ClockNoBypassGrid => "full51-clock-no-bypass-grid-20261015-r2-1",
            Self::ClockSplitNoBypassGrid => "full51-clock-split-no-bypass-grid-20261015-r2-1",
            Self::ClockSelectiveFineGrid => "full51-clock-selective-fine-grid-20261015-r2-1",
            Self::ClockSelectiveMidpointGrid => {
                "full51-clock-selective-midpoint-grid-20261015-r2-1"
            }
            Self::ClockSelectiveNoBypassGrid => {
                "full51-clock-selective-no-bypass-grid-20261015-r2-1"
            }
            Self::ClockSplitCoarseNoBypassGrid => {
                "full51-clock-split-coarse-no-bypass-grid-20261015-r2-1"
            }
            Self::ClockThreeEighthNoBypassGrid => {
                "full51-clock-three-eighth-no-bypass-grid-20261015-r2-1"
            }
            Self::ClockHalfNoBypassGrid => "full51-clock-half-no-bypass-grid-20261015-r2-1",
            Self::ClockMiddleTrapezoidalGrid => {
                "full51-clock-middle-trapezoidal-grid-20261015-r2-1"
            }
            Self::ClockSwitchingTrapezoidalGrid => {
                "full51-clock-switching-trapezoidal-grid-20261015-r2-1"
            }
            Self::ClockLevel200kGrid => "full51-clock-level-200k-grid-20261015-r2-1",
            Self::ClockLevelIterationGrid => "full51-clock-level-iteration-grid-20261015-r2-1",
            Self::ClockBypass750kGrid => "full51-clock-bypass-750k-grid-20261015-r2-1",
            Self::ClockBypass500kGrid => "full51-clock-bypass-500k-grid-20261015-r2-1",
            Self::ClockBypass200kGrid => "full51-clock-bypass-200k-grid-20261015-r2-1",
            Self::ClockBypassIterationGrid => "full51-clock-bypass-iteration-grid-20261015-r2-1",
            Self::ClockIterationGrid => "full51-clock-iteration-grid-20261015-r2-1",
            Self::ClockEulerGrid => "full51-clock-euler-grid-20261015-r2-1",
            Self::ClockFirstOrderGrid => "full51-clock-first-order-grid-20261015-r2-1",
            Self::ClockChargeGrid => "full51-clock-charge-grid-20261015-r2-1",
        }
    }

    pub(crate) fn is_candidate(self) -> bool {
        matches!(
            self,
            Self::VoltageHalf
                | Self::RelativeHalf
                | Self::RelativeThreeQuarter
                | Self::TruncationHalf
                | Self::CellTruncationHalf
                | Self::ClockTruncationThreeQuarter
                | Self::ClockTruncationFiveEighth
                | Self::ClockQuarterGrid
                | Self::ClockChargeGrid
                | Self::ClockFirstOrderGrid
                | Self::ClockEulerGrid
                | Self::ClockIterationGrid
                | Self::ClockNoBypassGrid
                | Self::ClockBypassIterationGrid
                | Self::ClockBypass200kGrid
                | Self::ClockLevelIterationGrid
                | Self::ClockLevel200kGrid
                | Self::ClockSwitchingTrapezoidalGrid
                | Self::ClockThreeEighthNoBypassGrid
                | Self::ClockSplitNoBypassGrid
                | Self::ClockSplitCoarseNoBypassGrid
                | Self::ClockSelectiveNoBypassGrid
                | Self::ClockSelectiveFineGrid
                | Self::ClockSelectiveMidpointGrid
                | Self::ClockHalfNoBypassGrid
                | Self::ClockMiddleTrapezoidalGrid
                | Self::ClockBypass750kGrid
                | Self::ClockBypass500kGrid
        )
    }

    pub(crate) fn is_relative_candidate(self) -> bool {
        matches!(
            self,
            Self::RelativeHalf
                | Self::RelativeThreeQuarter
                | Self::TruncationHalf
                | Self::CellTruncationHalf
                | Self::ClockTruncationThreeQuarter
                | Self::ClockTruncationFiveEighth
                | Self::ClockQuarterGrid
                | Self::ClockChargeGrid
                | Self::ClockFirstOrderGrid
                | Self::ClockEulerGrid
                | Self::ClockIterationGrid
                | Self::ClockNoBypassGrid
                | Self::ClockBypassIterationGrid
                | Self::ClockBypass200kGrid
                | Self::ClockLevelIterationGrid
                | Self::ClockLevel200kGrid
                | Self::ClockSwitchingTrapezoidalGrid
                | Self::ClockThreeEighthNoBypassGrid
                | Self::ClockSplitNoBypassGrid
                | Self::ClockSplitCoarseNoBypassGrid
                | Self::ClockSelectiveNoBypassGrid
                | Self::ClockSelectiveFineGrid
                | Self::ClockSelectiveMidpointGrid
                | Self::ClockHalfNoBypassGrid
                | Self::ClockMiddleTrapezoidalGrid
                | Self::ClockBypass750kGrid
                | Self::ClockBypass500kGrid
        )
    }

    pub(crate) fn uses_completed_relative_baseline(self) -> bool {
        matches!(
            self,
            Self::TruncationHalf
                | Self::CellTruncationHalf
                | Self::ClockTruncationThreeQuarter
                | Self::ClockTruncationFiveEighth
                | Self::ClockQuarterGrid
                | Self::ClockChargeGrid
                | Self::ClockFirstOrderGrid
                | Self::ClockEulerGrid
                | Self::ClockIterationGrid
                | Self::ClockNoBypassGrid
                | Self::ClockBypassIterationGrid
                | Self::ClockBypass200kGrid
                | Self::ClockLevelIterationGrid
                | Self::ClockLevel200kGrid
                | Self::ClockSwitchingTrapezoidalGrid
                | Self::ClockThreeEighthNoBypassGrid
                | Self::ClockSplitNoBypassGrid
                | Self::ClockSplitCoarseNoBypassGrid
                | Self::ClockSelectiveNoBypassGrid
                | Self::ClockSelectiveFineGrid
                | Self::ClockSelectiveMidpointGrid
                | Self::ClockHalfNoBypassGrid
                | Self::ClockMiddleTrapezoidalGrid
                | Self::ClockBypass750kGrid
                | Self::ClockBypass500kGrid
        )
    }

    pub(crate) fn contract_sha256(self) -> &'static str {
        match self {
            Self::RelativeHalf => RELATIVE_CONTRACT_SHA256,
            Self::RelativeThreeQuarter => RELATIVE_THREE_QUARTER_CONTRACT_SHA256,
            Self::TruncationHalf => TRUNCATION_CONTRACT_SHA256,
            Self::CellTruncationHalf => CELL_TRUNCATION_CONTRACT_SHA256,
            Self::ClockTruncationThreeQuarter => CLOCK_TRUNCATION_CONTRACT_SHA256,
            Self::ClockTruncationFiveEighth => CLOCK_BALANCE_CONTRACT_SHA256,
            Self::ClockQuarterGrid => CLOCK_QUARTER_GRID_CONTRACT_SHA256,
            Self::ClockNoBypassGrid => CLOCK_NO_BYPASS_GRID_CONTRACT_SHA256,
            Self::ClockSplitNoBypassGrid => CLOCK_SPLIT_NO_BYPASS_GRID_CONTRACT_SHA256,
            Self::ClockSelectiveFineGrid => CLOCK_SELECTIVE_FINE_GRID_CONTRACT_SHA256,
            Self::ClockSelectiveMidpointGrid => CLOCK_SELECTIVE_MIDPOINT_GRID_CONTRACT_SHA256,
            Self::ClockSelectiveNoBypassGrid => CLOCK_SELECTIVE_NO_BYPASS_GRID_CONTRACT_SHA256,
            Self::ClockSplitCoarseNoBypassGrid => CLOCK_SPLIT_COARSE_NO_BYPASS_GRID_CONTRACT_SHA256,
            Self::ClockThreeEighthNoBypassGrid => CLOCK_THREE_EIGHTH_NO_BYPASS_GRID_CONTRACT_SHA256,
            Self::ClockHalfNoBypassGrid => CLOCK_HALF_NO_BYPASS_GRID_CONTRACT_SHA256,
            Self::ClockMiddleTrapezoidalGrid => CLOCK_MIDDLE_TRAPEZOIDAL_GRID_CONTRACT_SHA256,
            Self::ClockSwitchingTrapezoidalGrid => CLOCK_SWITCHING_TRAPEZOIDAL_GRID_CONTRACT_SHA256,
            Self::ClockLevel200kGrid => CLOCK_LEVEL_200K_GRID_CONTRACT_SHA256,
            Self::ClockLevelIterationGrid => CLOCK_LEVEL_ITERATION_GRID_CONTRACT_SHA256,
            Self::ClockBypass750kGrid => CLOCK_BYPASS_750K_GRID_CONTRACT_SHA256,
            Self::ClockBypass500kGrid => CLOCK_BYPASS_500K_GRID_CONTRACT_SHA256,
            Self::ClockBypass200kGrid => CLOCK_BYPASS_200K_GRID_CONTRACT_SHA256,
            Self::ClockBypassIterationGrid => CLOCK_BYPASS_ITERATION_GRID_CONTRACT_SHA256,
            Self::ClockIterationGrid => CLOCK_ITERATION_GRID_CONTRACT_SHA256,
            Self::ClockEulerGrid => CLOCK_EULER_GRID_CONTRACT_SHA256,
            Self::ClockFirstOrderGrid => CLOCK_FIRST_ORDER_GRID_CONTRACT_SHA256,
            Self::ClockChargeGrid => CLOCK_CHARGE_GRID_CONTRACT_SHA256,
            Self::Baseline | Self::VoltageHalf => CONTRACT_SHA256,
        }
    }

    pub(crate) fn is_clock_grid(self) -> bool {
        matches!(
            self,
            Self::ClockQuarterGrid
                | Self::ClockChargeGrid
                | Self::ClockFirstOrderGrid
                | Self::ClockEulerGrid
                | Self::ClockIterationGrid
                | Self::ClockNoBypassGrid
                | Self::ClockBypassIterationGrid
                | Self::ClockBypass200kGrid
                | Self::ClockLevelIterationGrid
                | Self::ClockLevel200kGrid
                | Self::ClockSwitchingTrapezoidalGrid
                | Self::ClockThreeEighthNoBypassGrid
                | Self::ClockSplitNoBypassGrid
                | Self::ClockSplitCoarseNoBypassGrid
                | Self::ClockSelectiveNoBypassGrid
                | Self::ClockSelectiveFineGrid
                | Self::ClockSelectiveMidpointGrid
                | Self::ClockHalfNoBypassGrid
                | Self::ClockMiddleTrapezoidalGrid
                | Self::ClockBypass750kGrid
                | Self::ClockBypass500kGrid
        )
    }

    pub(crate) fn matrix_sha256(self) -> &'static str {
        match self {
            Self::ClockSelectiveMidpointGrid => {
                "187df9b901f320650d7d3cbe1a5e79ef6fce722b8367f34bc7168b91f8294b4a"
            }
            Self::ClockSelectiveFineGrid => {
                "1edbf2dd985d41c88fda1758c6a3edbfe2dea77712694ec656fba06f3d5c53b8"
            }
            Self::ClockSelectiveNoBypassGrid => {
                "b286a722743588f1d17e102457f0da0a808d17f51bb4f98c7646da3b357b3d58"
            }
            Self::ClockSplitCoarseNoBypassGrid => {
                "80dcccf42299b3d521dec0d60a4a2d83fea4611338469b9885867319cb67929e"
            }
            Self::ClockSplitNoBypassGrid => {
                "d245bf70a9e35b363b58ed21d1fd47b9edf5b5c1ff323c54357efa71dec01302"
            }
            Self::ClockThreeEighthNoBypassGrid => {
                "0f0b1d3e77845007ea1cacaffef4682114e43fadecd25178d0c8c090f70df435"
            }
            Self::ClockHalfNoBypassGrid => {
                "81d94a3de8c6d15c797a6d6d56b80822f8744c79b5c8cfe64ea37566ecb99e0c"
            }
            Self::ClockMiddleTrapezoidalGrid => {
                "57156e9037a3ec89fbd33c81df8a560d4e80dfc7dbc2a7d1d5c871b581c4969d"
            }
            Self::ClockSwitchingTrapezoidalGrid => {
                "bdd6bb0ebadac18d3dc4e6a4fede818f5a7c6af5775f3d9772b2f52bde96c1a9"
            }
            Self::ClockLevel200kGrid => {
                "91956e5efa4f75c10d9f35d4d73c6139f1ace042f3c5bb890acd434d2da1d547"
            }
            Self::ClockLevelIterationGrid => {
                "cf22eca072f628f94c672c849096f1e0b677c1eaaed17774d95dfd772d86a345"
            }
            Self::ClockBypass750kGrid => {
                "d73d2e6c7e4a20905ef3e46f3748b674057eb60dd06d8e053e8c9804616887d8"
            }
            Self::ClockBypass500kGrid => {
                "5111833b9c8ef24cb764bf892fb201ce52d32d825fda1c611fac00c11354e5aa"
            }
            Self::ClockBypass200kGrid => {
                "3301bf94fa4cac3156cd1f6708a980b8e4f8802ebc038cb34ff675310416d9b5"
            }
            Self::ClockBypassIterationGrid => {
                "b42a3a94f1f0d335c956a2c83ac237df9f46394565ff554c81c03fe31c7e32a4"
            }
            Self::ClockNoBypassGrid => {
                "65f1928bfd856d19a515305c691a8faf39d152c716c636b9420f7f47899cdd61"
            }
            Self::ClockIterationGrid => {
                "087c6c5e7cc52bceca1a1165780ae1a70e759b2ad68326894f4e97f7e1bdc7ec"
            }
            Self::ClockEulerGrid => {
                "3a0bf4f11485fbf906d6551533f3c7463280e109f33530552d7c583108405aa2"
            }
            Self::ClockFirstOrderGrid => {
                "86a18b48e82a26d7bb2793099ef40e77e73d89d144c39b0c6edb3b838a1e6ecb"
            }
            Self::ClockChargeGrid => {
                "c9983524c8edf106a69873726800d13d83e7e043c3510fe112bde814bf96bc28"
            }
            Self::ClockQuarterGrid => {
                "df143901672ece2483262da0b11fee46f4a7d02f9ac5a8a7c227cd681eec808e"
            }
            Self::Baseline => "efb923bf34a31e4548bbee48894fb2a31ac2f119ab5afe423e3e1dd06633b5d1",
            Self::VoltageHalf => "5964cedc48becf96cbbbcd6fcfcd7f621e71e9395892bac92261f15cf1a0a334",
            Self::RelativeHalf => {
                "c71855529f0d190201df28f919810129dac1b5765a1d985eba280f112437f921"
            }
            Self::RelativeThreeQuarter => {
                "f99c1e17acc3de616c05529cb4645ad4f74ccf6674e6b7fc51ed9b318692b1bd"
            }
            Self::TruncationHalf => {
                "e859dfc6e1b1c2cc690c14b93fe6b41a7b8bcb58d2553244f995e10bd8565788"
            }
            Self::CellTruncationHalf => {
                "be66e7566aad3fb9b7a8034a728789ffe3d064b13cc2650709216263ff38a566"
            }
            Self::ClockTruncationThreeQuarter => {
                "2288b1396f66ffcdd4d2b0b133af4b297bd55543096afa09367122bc9a50ae94"
            }
            Self::ClockTruncationFiveEighth => {
                "32583e30e637e7fe57eb23bca65ee57c03ed682a294e1c2d6b25854774bdaf18"
            }
        }
    }

    pub(crate) fn coordinates(self) -> &'static [(u16, u8, u8)] {
        if self == Self::ClockSelectiveMidpointGrid {
            return &CLOCK_SELECTIVE_MIDPOINT_GRID_COORDINATES;
        }
        if matches!(
            self,
            Self::ClockSelectiveNoBypassGrid | Self::ClockSelectiveFineGrid
        ) {
            return &CLOCK_SELECTIVE_NO_BYPASS_GRID_COORDINATES;
        }
        if self == Self::ClockSplitCoarseNoBypassGrid {
            return &CLOCK_SPLIT_COARSE_NO_BYPASS_GRID_COORDINATES;
        }
        if self == Self::ClockSplitNoBypassGrid {
            return &CLOCK_SPLIT_NO_BYPASS_GRID_COORDINATES;
        }
        if self == Self::ClockThreeEighthNoBypassGrid {
            return &CLOCK_THREE_EIGHTH_NO_BYPASS_GRID_COORDINATES;
        }
        if matches!(
            self,
            Self::ClockIterationGrid
                | Self::ClockNoBypassGrid
                | Self::ClockBypassIterationGrid
                | Self::ClockBypass200kGrid
                | Self::ClockLevelIterationGrid
                | Self::ClockLevel200kGrid
                | Self::ClockSwitchingTrapezoidalGrid
                | Self::ClockThreeEighthNoBypassGrid
                | Self::ClockSplitNoBypassGrid
                | Self::ClockSplitCoarseNoBypassGrid
                | Self::ClockSelectiveNoBypassGrid
                | Self::ClockSelectiveFineGrid
                | Self::ClockSelectiveMidpointGrid
                | Self::ClockHalfNoBypassGrid
                | Self::ClockMiddleTrapezoidalGrid
                | Self::ClockBypass750kGrid
                | Self::ClockBypass500kGrid
        ) {
            &CLOCK_ITERATION_GRID_COORDINATES
        } else if self.is_clock_grid() {
            &CLOCK_QUARTER_GRID_COORDINATES
        } else if self == Self::ClockTruncationFiveEighth {
            &CLOCK_BALANCE_COORDINATES
        } else if self == Self::ClockTruncationThreeQuarter {
            &CLOCK_COORDINATES
        } else {
            &COORDINATES
        }
    }

    pub(crate) fn distinct_decks(self) -> usize {
        // Six static-control decks coincide across the two clock slews. They
        // remain separate fresh calls in this diagnostic; aliases are forbidden.
        if self.is_clock_grid() {
            363
        } else if self == Self::ClockTruncationFiveEighth {
            57
        } else if self == Self::ClockTruncationThreeQuarter {
            48
        } else {
            45
        }
    }
}

pub(crate) fn cases(inputs: &InputManifest, kind: CaseKind) -> Result<Vec<Case>> {
    cases_for_arm(inputs, kind, Arm::Baseline)
}

pub(crate) fn cases_for_arm(inputs: &InputManifest, kind: CaseKind, arm: Arm) -> Result<Vec<Case>> {
    let coordinates = arm.coordinates();
    if inputs.original_bytes_sha256().as_str()
        != "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd"
        || !matches!(
            kind,
            CaseKind::Calibration
                | CaseKind::CalibrationInitialControl
                | CaseKind::CalibrationFinalControl
        )
    {
        return Err(Error::case(
            "full51 precision requires its exact calibration inputs and roles",
        ));
    }
    let mut cases: Vec<_> = events::cases(inputs, kind)?
        .into_iter()
        .filter(|case| {
            coordinates.contains(&(
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            ))
        })
        .collect();
    if matches!(
        arm,
        Arm::ClockIterationGrid
            | Arm::ClockNoBypassGrid
            | Arm::ClockBypassIterationGrid
            | Arm::ClockBypass200kGrid
            | Arm::ClockLevelIterationGrid
            | Arm::ClockLevel200kGrid
            | Arm::ClockSwitchingTrapezoidalGrid
            | Arm::ClockThreeEighthNoBypassGrid
            | Arm::ClockSplitNoBypassGrid
            | Arm::ClockSplitCoarseNoBypassGrid
            | Arm::ClockSelectiveNoBypassGrid
            | Arm::ClockSelectiveFineGrid
            | Arm::ClockSelectiveMidpointGrid
            | Arm::ClockHalfNoBypassGrid
            | Arm::ClockMiddleTrapezoidalGrid
            | Arm::ClockBypass750kGrid
            | Arm::ClockBypass500kGrid
    ) {
        cases.sort_by_key(|case| {
            coordinates
                .iter()
                .position(|coordinate| {
                    *coordinate
                        == (
                            case.id().event().get(),
                            case.id().slew_index(),
                            case.id().load_index(),
                        )
                })
                .expect("filtered clock-grid coordinate")
        });
    }
    let actual: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case.id().event().get(),
                case.id().slew_index(),
                case.id().load_index(),
            )
        })
        .collect();
    if actual != coordinates {
        return Err(Error::case(
            "full51 precision requires its exact ordered coordinates",
        ));
    }
    Ok(cases)
}

/// Check every rendered request before reserving a label or dispatching a child.
pub(crate) fn verify_decks(inputs: &InputManifest, profile: &ReferenceProfile) -> Result<()> {
    let arm = profile
        .full51_precision_arm()
        .ok_or_else(|| Error::case("full51 precision requires an exact approved arm"))?;
    let contract: &[u8] = match arm {
        Arm::ClockNoBypassGrid => include_bytes!("../../fixtures/cell-current/full51-clock-no-bypass-grid-approved-contract.json"),
        Arm::ClockLevelIterationGrid => include_bytes!("../../fixtures/cell-current/full51-clock-level-iteration-grid-approved-contract.json"),
        Arm::ClockLevel200kGrid => include_bytes!("../../fixtures/cell-current/full51-clock-level-200k-grid-approved-contract.json"),
        Arm::ClockSplitNoBypassGrid => include_bytes!("../../fixtures/cell-current/full51-clock-split-no-bypass-grid-approved-contract.json"),
        Arm::ClockSelectiveFineGrid => include_bytes!("../../fixtures/cell-current/full51-clock-selective-fine-grid-approved-contract.json"),
        Arm::ClockSelectiveMidpointGrid => include_bytes!("../../fixtures/cell-current/full51-clock-selective-midpoint-grid-approved-contract.json"),
        Arm::ClockSelectiveNoBypassGrid => include_bytes!("../../fixtures/cell-current/full51-clock-selective-no-bypass-grid-approved-contract.json"),
        Arm::ClockSplitCoarseNoBypassGrid => include_bytes!("../../fixtures/cell-current/full51-clock-split-coarse-no-bypass-grid-approved-contract.json"),
        Arm::ClockThreeEighthNoBypassGrid => include_bytes!("../../fixtures/cell-current/full51-clock-three-eighth-no-bypass-grid-approved-contract.json"),
        Arm::ClockHalfNoBypassGrid => include_bytes!("../../fixtures/cell-current/full51-clock-half-no-bypass-grid-approved-contract.json"),
        Arm::ClockMiddleTrapezoidalGrid => include_bytes!("../../fixtures/cell-current/full51-clock-middle-trapezoidal-grid-approved-contract.json"),
        Arm::ClockSwitchingTrapezoidalGrid => include_bytes!("../../fixtures/cell-current/full51-clock-switching-trapezoidal-grid-approved-contract.json"),
        Arm::ClockBypass750kGrid => include_bytes!("../../fixtures/cell-current/full51-clock-bypass-750k-grid-approved-contract.json"),
        Arm::ClockBypass500kGrid => include_bytes!("../../fixtures/cell-current/full51-clock-bypass-500k-grid-approved-contract.json"),
        Arm::ClockBypass200kGrid => include_bytes!("../../fixtures/cell-current/full51-clock-bypass-200k-grid-approved-contract.json"),
        Arm::ClockBypassIterationGrid => include_bytes!("../../fixtures/cell-current/full51-clock-bypass-iteration-grid-approved-contract.json"),
        Arm::ClockIterationGrid => include_bytes!("../../fixtures/cell-current/full51-clock-iteration-grid-approved-contract.json"),
        Arm::ClockEulerGrid => include_bytes!("../../fixtures/cell-current/full51-clock-euler-grid-approved-contract.json"),
        Arm::ClockFirstOrderGrid => include_bytes!("../../fixtures/cell-current/full51-clock-first-order-grid-approved-contract.json"),
        Arm::ClockChargeGrid => include_bytes!("../../fixtures/cell-current/full51-clock-charge-grid-approved-contract.json"),
        Arm::ClockQuarterGrid => include_bytes!("../../fixtures/cell-current/full51-clock-quarter-grid-approved-contract.json"),
        Arm::RelativeHalf => {
            include_bytes!("../../fixtures/cell-current/full51-relative-approved-contract.json")
        }
        Arm::RelativeThreeQuarter => include_bytes!(
            "../../fixtures/cell-current/full51-relative-three-quarter-approved-contract.json"
        ),
        Arm::TruncationHalf => include_bytes!(
            "../../fixtures/cell-current/full51-truncation-half-approved-contract.json"
        ),
        Arm::CellTruncationHalf => include_bytes!(
            "../../fixtures/cell-current/full51-cell-truncation-half-approved-contract.json"
        ),
        Arm::ClockTruncationThreeQuarter => include_bytes!(
            "../../fixtures/cell-current/full51-clock-truncation-three-quarter-approved-contract.json"
        ),
        Arm::ClockTruncationFiveEighth => include_bytes!(
            "../../fixtures/cell-current/full51-clock-truncation-five-eighth-approved-contract.json"
        ),
        Arm::Baseline | Arm::VoltageHalf => include_bytes!(
            "../../fixtures/cell-current/full51-precision-replacement-approved-contract.json"
        ),
    };
    let matrix: &[u8] = match arm {
        Arm::ClockSelectiveMidpointGrid => include_bytes!(
            "../../fixtures/cell-current/full51-clock-selective-midpoint-grid-deck-matrix.json"
        ),
        Arm::ClockSelectiveFineGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-selective-fine-grid-deck-matrix.json"
            )
        }
        Arm::ClockSelectiveNoBypassGrid => {
            include_bytes!("../../fixtures/cell-current/full51-clock-selective-no-bypass-grid-deck-matrix.json")
        }
        Arm::ClockSplitCoarseNoBypassGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-split-coarse-no-bypass-grid-deck-matrix.json"
            )
        }
        Arm::ClockSplitNoBypassGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-split-no-bypass-grid-deck-matrix.json"
            )
        }
        Arm::ClockThreeEighthNoBypassGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-three-eighth-no-bypass-grid-deck-matrix.json"
            )
        }
        Arm::ClockHalfNoBypassGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-half-no-bypass-grid-deck-matrix.json"
            )
        }
        Arm::ClockMiddleTrapezoidalGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-middle-trapezoidal-grid-deck-matrix.json"
            )
        }
        Arm::ClockSwitchingTrapezoidalGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-switching-trapezoidal-grid-deck-matrix.json"
            )
        }
        Arm::ClockLevel200kGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-level-200k-grid-deck-matrix.json"
            )
        }
        Arm::ClockLevelIterationGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-level-iteration-grid-deck-matrix.json"
            )
        }
        Arm::ClockBypass750kGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-bypass-750k-grid-deck-matrix.json"
            )
        }
        Arm::ClockBypass500kGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-bypass-500k-grid-deck-matrix.json"
            )
        }
        Arm::ClockBypass200kGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-bypass-200k-grid-deck-matrix.json"
            )
        }
        Arm::ClockBypassIterationGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-bypass-iteration-grid-deck-matrix.json"
            )
        }
        Arm::ClockNoBypassGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-no-bypass-grid-deck-matrix.json"
            )
        }
        Arm::ClockIterationGrid => {
            include_bytes!(
                "../../fixtures/cell-current/full51-clock-iteration-grid-deck-matrix.json"
            )
        }
        Arm::ClockEulerGrid => {
            include_bytes!("../../fixtures/cell-current/full51-clock-euler-grid-deck-matrix.json")
        }
        Arm::ClockFirstOrderGrid => include_bytes!(
            "../../fixtures/cell-current/full51-clock-first-order-grid-deck-matrix.json"
        ),
        Arm::ClockChargeGrid => {
            include_bytes!("../../fixtures/cell-current/full51-clock-charge-grid-deck-matrix.json")
        }
        Arm::ClockQuarterGrid => {
            include_bytes!("../../fixtures/cell-current/full51-clock-quarter-grid-deck-matrix.json")
        }
        Arm::Baseline => {
            include_bytes!("../../fixtures/cell-current/full51-precision-baseline-deck-matrix.json")
        }
        Arm::VoltageHalf => include_bytes!(
            "../../fixtures/cell-current/full51-precision-voltage-half-deck-matrix.json"
        ),
        Arm::RelativeHalf => {
            include_bytes!("../../fixtures/cell-current/full51-relative-deck-matrix.json")
        }
        Arm::TruncationHalf => {
            include_bytes!("../../fixtures/cell-current/full51-truncation-half-deck-matrix.json")
        }
        Arm::CellTruncationHalf => {
            include_bytes!(
                "../../fixtures/cell-current/full51-cell-truncation-half-deck-matrix.json"
            )
        }
        Arm::ClockTruncationThreeQuarter => include_bytes!(
            "../../fixtures/cell-current/full51-clock-truncation-three-quarter-deck-matrix.json"
        ),
        Arm::ClockTruncationFiveEighth => include_bytes!(
            "../../fixtures/cell-current/full51-clock-truncation-five-eighth-deck-matrix.json"
        ),
        Arm::RelativeThreeQuarter => {
            include_bytes!(
                "../../fixtures/cell-current/full51-relative-three-quarter-deck-matrix.json"
            )
        }
    };
    if format!("{:x}", Sha256::digest(contract)) != arm.contract_sha256()
        || format!("{:x}", Sha256::digest(matrix)) != arm.matrix_sha256()
    {
        return Err(Error::case(
            "full51 precision contract or matrix identity differs",
        ));
    }
    let rows: Vec<serde_json::Value> = serde_json::from_slice(matrix)
        .map_err(|_| Error::case("invalid full51 precision matrix"))?;
    if rows.len() != arm.coordinates().len() * 9 {
        return Err(Error::case(
            "full51 precision requires its exact request count",
        ));
    }
    let roles = [
        CaseKind::Calibration,
        CaseKind::CalibrationInitialControl,
        CaseKind::CalibrationFinalControl,
    ];
    let all = roles
        .map(|kind| cases_for_arm(inputs, kind, arm))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    let mut distinct = std::collections::BTreeSet::new();
    let mut ordinal = 0;
    for index in 0..arm.coordinates().len() {
        for (role, role_cases) in all.iter().enumerate() {
            let case = &role_cases[index];
            for level in 0..3 {
                let deck = super::deck::render_checked_deck(inputs, profile, case, level)?;
                let hash = format!("{:x}", Sha256::digest(deck.bytes()));
                let row = &rows[ordinal];
                if row["name"] != format!("native/call-{ordinal:04}")
                    || row["event"] != case.id().event().get()
                    || row["slew"] != case.id().slew_index()
                    || row["load"] != case.id().load_index()
                    || row["kind"]
                        != [
                            "calibration",
                            "calibration_initial_control",
                            "calibration_final_control",
                        ][role]
                    || row["level"] != level
                    || row["deck_sha256"] != hash
                {
                    return Err(Error::case(
                        "full51 precision deck differs from its approved request",
                    ));
                }
                distinct.insert(hash);
                ordinal += 1;
            }
        }
    }
    if distinct.len() != arm.distinct_decks() {
        return Err(Error::case(
            "full51 precision distinct deck inventory differs",
        ));
    }
    Ok(())
}

/// The second arm cannot start until the first arm has closed and its actual
/// replay exactly matches the retained full51 results. No success bit alone is sufficient.
pub(crate) fn verify_baseline_confirmation(
    terminal: &[u8],
    replay: &[u8],
    confirmation: &[u8],
    implementation_commit: &str,
) -> Result<()> {
    fn parse(bytes: &[u8]) -> Result<serde_json::Value> {
        serde_json::from_slice::<serde_json::Value>(bytes)
            .map_err(|_| Error::approval("invalid full51 baseline evidence"))
    }
    let t = parse(terminal)?;
    let proof = parse(confirmation)?;
    if proof["passed"] != true
        || proof["producer_processes_absent"] != true
        || proof["native_calls_launched"] != 0
        || proof["baseline_terminal_sha256"] != format!("{:x}", Sha256::digest(terminal))
        || proof["strict_replay_sha256"] != format!("{:x}", Sha256::digest(replay))
        || proof["approved_contract_sha256"] != CONTRACT_SHA256
        || t["attempt_label"] != Arm::Baseline.label()
        || t["profile_sha256"] != super::process::CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256
        || t["input_manifest_sha256"]
            != "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd"
        || t["full51_precision_diagnostic_arm"] != "baseline"
        || t["expected_distinct_decks"] != 45
        || !t["native_recipe_evidence"].is_object()
        || !t["native_artifact_sha256"].is_object()
        || t["native_recipe_evidence"]["input_manifest_sha256"]
            != "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd"
        || t["native_recipe_evidence"]["profile_sha256"]
            != super::process::CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256
        || t["native_recipe_evidence"]["executable_sha256"]
            != "5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511"
        || t["native_recipe_evidence"]["code_identity"]["implementation_commit"]
            != implementation_commit
        || t["native_recipe_evidence"]["code_identity"]["measured_clean_head_before"]
            != implementation_commit
        || t["native_recipe_evidence"]["code_identity"]["measured_clean_head_after"]
            != implementation_commit
        || t["outcome"] != "FULL51_PRECISION_BLOCKED"
        || t["case_count"] != 5
        || t["validated_case_count"] != 0
        || t["returned_invocation_count"] != 45
        || t["requested_invocation_count"] != 45
        || t["launched_invocation_count"] != 45
        || t["reserved_invocation_count"] != 45
        || t["reused_invocation_count"] != 0
        || t["code_identity_failed"] != false
        || t["total_deadline_failed"] != false
        || t["measured_clean_head_at_admission"] != implementation_commit
        || t["approved_contract_sha256"] != CONTRACT_SHA256
        || t["approved_deck_matrix_sha256"] != Arm::Baseline.matrix_sha256()
    {
        return Err(Error::approval(
            "full51 baseline has not closed with its exact verified outcome",
        ));
    }
    let expected = include_bytes!(
        "../../fixtures/cell-current/full51-precision-baseline-expected-replay.jsonl"
    );
    if format!("{:x}", Sha256::digest(expected))
        != "1348aede23e2e8d2324197205aa787c412678439b6aba6025928f1c98da54c34"
    {
        return Err(Error::approval("full51 expected baseline identity differs"));
    }
    let lines = |bytes: &[u8]| {
        bytes
            .split(|b| *b == b'\n')
            .filter(|line| !line.is_empty())
            .map(parse)
            .collect::<Result<Vec<_>>>()
    };
    let actual = lines(replay)?;
    if actual.len() != 5 || actual != lines(expected)? {
        return Err(Error::approval(
            "full51 baseline replay differs from original numerical evidence",
        ));
    }
    Ok(())
}

/// The new arm compares with the actual closed r2-2 baseline, not a fabricated
/// same-build baseline. Its original bytes, approval and code identity stay fixed.
pub(crate) fn verify_retained_baseline(
    terminal: &[u8],
    replay: &[u8],
    confirmation: &[u8],
) -> Result<()> {
    if format!("{:x}", Sha256::digest(terminal))
        != "e6b88216472c5a3f23aa1372eb5a4583b790ce6c795951bb27534e89bdb33296"
    {
        return Err(Error::approval(
            "retained full51 baseline terminal identity differs",
        ));
    }
    verify_baseline_confirmation(
        terminal,
        replay,
        confirmation,
        "afa309b6756db5353ee29e5f3dd96667f93e6a0e",
    )
}

/// The truncation test compares only the exact completed three-of-five result.
/// These hashes bind actual original records, including their original approval
/// and clean code identity. Saved output never becomes a new native invocation.
pub(crate) fn verify_retained_truncation_baseline(records: &[Vec<u8>; 3]) -> Result<()> {
    let expected = [
        "f12cdc778d57069681cba01717cb4726dbec673bb4d3deedb3ca033d4d3d077d",
        "7c5b95dcb6991f927a07c9dfe9fed245983b794aaaeab81ab4bdcfc4456607f7",
        "d87d7e673720d6f0b89f69467d423268617604296121fba0e948a46d5c941688",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "retained full51 truncation baseline identity differs",
        ));
    }
    Ok(())
}

/// This exact follow-up requires the stopped qualification's genuine records.
pub(crate) fn verify_clock_truncation_prerequisite(records: &[Vec<u8>; 4]) -> Result<()> {
    let expected = [
        "96479ca711cd64a34832921a870ed79aa8ce24cefb4e0637e32d2a03f59e3a0e",
        "a06cdbd39ed4cc7d7f1196efae505d124bf9a6d767ef25bbe8927ff5f03938e9",
        "e5afc3331a2e4491734b1dcb5f7892cd4631361fe00a6553fbcb8170d21962f3",
        "2fedba734226e478c40fb149394c3f7a4213c3f40aec716996bdf8e340b1bb36",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "clock truncation requires the exact stopped qualification and timeout",
        ));
    }
    Ok(())
}

/// This exact follow-up requires the stopped qualification's genuine records.
pub(crate) fn verify_clock_balance_prerequisite(records: &[Vec<u8>; 4]) -> Result<()> {
    let expected = [
        "1ea14c64c72d80449fcbd284f3488641e235062043434e1e4b311e2574cebd15",
        "6dc3965bb8991e555330a668ebdc1f05c11cf7beda0e37c8d560858e8808667d",
        "38ae3ce06e113159f80f22eda771797a1f0761ae8012220e808389783cb9b477",
        "c29779b9440334d174ae2251c20f27ddc2955e8ad597fc5a38232c8d9fc9be8b",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "clock truncation requires the exact stopped qualification and timeout",
        ));
    }
    Ok(())
}

/// Preserve both genuine failures from the stopped clock-balance qualification.
pub(crate) fn verify_clock_quarter_grid_prerequisite(records: &[Vec<u8>; 5]) -> Result<()> {
    let expected = [
        "134d18e32481f5e5a4404943ef669ec0d30b74767bcc4e50f9a4e6c88e78049e",
        "fa87a337bca2435afef0d52f5998af6b920d6d60395a142e198c16c7f88180e6",
        "f7d0c79db8c34044d3b8b933f095d053e070eee6f811b5d8e6d93848286a885d",
        "d161770be40de2f3feaf20a9544421c52fbb04082c95da15f89b587d7a2184a8",
        "0a8a3add8fbd2bdf8ace584a65713471368484a3577ab3590ddc822de42fb878",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "clock-grid diagnostic requires both exact stopped failures and their replay",
        ));
    }
    Ok(())
}

/// Preserve the exact timeout and independent partial replay before a new recipe.
pub(crate) fn verify_clock_charge_grid_prerequisite(records: &[Vec<u8>; 4]) -> Result<()> {
    let expected = [
        "859d7fa5b157651471eae2ef5c1557762ebcc38a3da85e2917a417818d76d605",
        "b467b50e24391ccc9ae244140e34df95b2f1a561c6473a7c71631bd6f12b226c",
        "fe2588a0029017e00313db77855ebe2f52df354f3c9a96e1ae6225e432923b27",
        "ce3f03f61d53803aa724fef49b3134a7630cc1dcc180576edcc6e0ed4e6700a9",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "clock charge diagnostic requires the exact stopped clock grid and partial replay",
        ));
    }
    Ok(())
}

/// The promoted recipe requires the actual closed five-pass result and replay,
/// not a copied marker or an independently supplied success flag.
pub(crate) fn verify_cell_truncation_prerequisite(records: &[Vec<u8>; 3]) -> Result<()> {
    let expected = [
        "c088c6f6f8ce1caf7ee4415cd4ff86d69bc3f1a7dba5cbae0ba8d44972f35a8e",
        "af2f8db3bac18cd4bf60fe3e039ef31b2bd7e8bdbc2be5d795d2a5aa923a7ec0",
        "ed104d848320ef22cb820803903ccc3f77bf20d034fa181f183352d96f08259e",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "cell-scoped calibration requires its exact retained five-pass evidence",
        ));
    }
    Ok(())
}

/// Promotion requires these genuine closed six-pass records, never a success flag.
pub(crate) fn verify_clock_truncation_calibration_prerequisite(
    records: &[Vec<u8>; 3],
) -> Result<()> {
    let expected = [
        "9977d61c64d3a95a55b33380a076de60247f9bbfde77b0afc6482a6135cbb0b3",
        "9430c794dfe1f4708159b6d1f35c5461d0c05990122a157a65d1696a14713c3d",
        "6ee543a9801eae394353c05870b5043539cc456e86ea439c285c9a961d54ef4f",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "clock-scoped calibration requires its exact retained six-pass evidence",
        ));
    }
    Ok(())
}

/// Require the actual seven-pass result and replay before production promotion.
pub(crate) fn verify_clock_balance_calibration_prerequisite(records: &[Vec<u8>; 3]) -> Result<()> {
    let expected = [
        "f2f6f59aa2c2012a3f620788244a1946e482dfb090f12c601b9a4db5d751bdf9",
        "7c378a90286d21d8aa808026fb642188d2dab2f3a63e6c97d53223bf3cf93ae8",
        "96ea2aadfb2ab1b670f2524303c19f7b8ea9b709ffd33b3e3e4b6893d38385c5",
    ];
    if records
        .iter()
        .zip(expected)
        .any(|(bytes, hash)| format!("{:x}", Sha256::digest(bytes)) != hash)
    {
        return Err(Error::approval(
            "clock-scoped calibration requires its exact retained seven-pass evidence",
        ));
    }
    Ok(())
}

/// Fixed genuine closed D37 records. The reader uses retained no-follow directories;
/// no caller-supplied success marker can replace any one of these bytes.
pub(crate) const CLOCK_SELECTIVE_MIDPOINT_PREREQUISITE_RECORDS: [(&str, &str, usize); 7] = [
    (".worktrees/native-clock-selective-midpoint-grid-diagnostic-build/scratch/cell-current/full51-clock-selective-midpoint-grid-20261015-r2-1/full51-precision-result.json", "ea2270968da35c07791afa6fd6bd39ef1cec9d1220df35a6dfc356e907d195cf", 445678),
    ("target/clock-selective-midpoint-grid-diagnostic-preparation-20261015/full51-clock-selective-midpoint-grid-20261015-r2-1/strict-replay.jsonl", "df124f195f92bb522ae00f7080b74c3a2613d744be12d15a4d8231fe6674a5a5", 454154),
    ("target/clock-selective-midpoint-grid-diagnostic-preparation-20261015/full51-clock-selective-midpoint-grid-20261015-r2-1/strict-replay-verification.json", "b89bf783970c335f2a1ae3fcb57f081e9bdf519f60b76f446957522917d4f6af", 8442),
    ("docs/benchmarks/results/2026-10-15-cell-current-full51-clock-selective-midpoint-grid-diagnostic/sha256.json", "f28af5bcaf999bff1c3cceee87c9db66692ebaada683a4d812ca0df05810ab69", 1418410),
    ("target/full51-clock-selective-midpoint-grid-archive-preparation-20261015/complete-result/independent-final-evidence-review.md", "54d5f922a6ae06076ed3dc77d824e13d8a2a965a8c5e1f0c76e37d1365e297ad", 2784),
    ("target/full51-clock-selective-midpoint-grid-archive-preparation-20261015/complete-result/independent-clock-grid-audit.json", "7f2cf221e52718d91d21747413529be719313046fe91cbe9980cbb09a2aa0314", 4579774),
    ("target/full51-clock-selective-midpoint-grid-archive-preparation-20261015/complete-result/final-readonly-integrity-verification.json", "b8d3baa5c5fb7e8073dfdf4fd1f2ef946775ef3c0221fb30966b923a71dd64f7", 861),
];

pub(crate) fn verify_clock_selective_midpoint_calibration_prerequisite(
    records: &[Vec<u8>; 7],
) -> Result<()> {
    if records
        .iter()
        .zip(CLOCK_SELECTIVE_MIDPOINT_PREREQUISITE_RECORDS)
        .any(|(bytes, (_, hash, size))| {
            bytes.len() != size || format!("{:x}", Sha256::digest(bytes)) != hash
        })
    {
        return Err(Error::approval(
            "midpoint calibration requires its exact sealed 101-pass evidence",
        ));
    }
    validate_clock_selective_midpoint_calibration_prerequisite(records)
}

fn validate_clock_selective_midpoint_calibration_prerequisite(
    records: &[Vec<u8>; 7],
) -> Result<()> {
    use serde_json::{json, Value};
    let invalid =
        || Error::approval("midpoint calibration prerequisite is incomplete or inconsistent");
    let parse = |index: usize| -> Result<Value> {
        serde_json::from_slice(&records[index]).map_err(|_| invalid())
    };
    let terminal = parse(0)?;
    let receipt = parse(2)?;
    let seal = parse(3)?;
    let audit = parse(5)?;
    let closed = parse(6)?;
    let hash = |index: usize| format!("{:x}", Sha256::digest(&records[index]));
    let arm = Arm::ClockSelectiveMidpointGrid;
    let mut coordinates = arm.coordinates().to_vec();
    coordinates.sort_unstable();
    let coordinates_json = serde_json::to_value(&coordinates).map_err(|_| invalid())?;
    let rows = records[1]
        .split(|byte| *byte == b'\n')
        .filter(|row| !row.is_empty())
        .map(|row| serde_json::from_slice::<Value>(row).map_err(|_| invalid()))
        .collect::<Result<Vec<_>>>()?;
    let actual_coordinates: Vec<_> = rows
        .iter()
        .map(|row| json!([row["event"], row["slew"], row["load"]]))
        .collect();
    if rows.len() != 101
        || json!(actual_coordinates) != coordinates_json
        || rows
            .iter()
            .any(|row| row["state"] != "validated" || row["failures"] != json!([]))
        || receipt["passed"] != true
        || receipt["native_calls_launched"] != 0
        || receipt["strict_replay_sha256"] != hash(1)
        || receipt["verifier_sha256"]
            != "89efabfe86e51d012465252708805d87b1bdcec09b71c0fdba9c4c10b1264546"
        || receipt["conditions"] != coordinates_json
        || receipt["requested_dispatch_coordinates"] != json!(arm.coordinates())
        || receipt["state_counts"] != json!({"validated":101,"invalid":0})
    {
        return Err(invalid());
    }
    let commit = "25e28e70262262fdb453f2b6f8a57f2c70677e4d";
    let source = &terminal["native_recipe_evidence"]["code_identity"];
    if terminal["outcome"] != "FULL51_PRECISION_COMPLETE"
        || terminal["attempt_label"] != arm.label()
        || terminal["full51_precision_diagnostic_arm"] != arm.name()
        || terminal["profile_sha256"] != CLOCK_SELECTIVE_MIDPOINT_GRID_PROFILE_SHA256
        || terminal["approved_contract_sha256"] != arm.contract_sha256()
        || terminal["approved_deck_matrix_sha256"] != arm.matrix_sha256()
        || terminal["input_manifest_sha256"]
            != "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd"
        || terminal["case_count"] != 101
        || terminal["validated_case_count"] != 101
        || terminal["expected_distinct_decks"] != 363
        || [
            "requested_invocation_count",
            "reserved_invocation_count",
            "launched_invocation_count",
            "returned_invocation_count",
        ]
        .iter()
        .any(|key| terminal[*key] != 909)
        || terminal["reused_invocation_count"] != 0
        || terminal["code_identity_failed"] != false
        || terminal["total_deadline_failed"] != false
        || terminal["measured_clean_head_at_admission"] != commit
        || [
            "implementation_commit",
            "measured_clean_head_before",
            "measured_clean_head_after",
        ]
        .iter()
        .any(|key| source[*key] != commit)
        || terminal["resources"]
            != json!({"attempt_byte_cap":68719476736u64,"child_wall_timeout_s":120,
            "maximum_requests":909,"maximum_samples":1000000,"per_stream_byte_cap":1048576,
            "raw_byte_cap":33554432,"terminal_byte_cap":8388608,"total_wall_timeout_s":7200,"workers":4})
    {
        return Err(invalid());
    }
    if audit["passed"] != true
        || audit["scientific_pass"] != true
        || audit["implementation_commit"] != commit
        || audit["protocol_sha256"]
            != "40d0c50874ac211a5572bc27009fa8b94da2ff8f3162c8ef46af2e7b8afa7c3e"
        || audit["profile_sha256"] != CLOCK_SELECTIVE_MIDPOINT_GRID_PROFILE_SHA256
        || audit["matrix_sha256"] != arm.matrix_sha256()
        || audit["terminal_sha256"] != hash(0)
        || audit["strict_replay_sha256"] != hash(1)
        || audit["validated_conditions"] != 101
        || audit["complete_conditions"] != 101
        || audit["invalid_conditions"] != 0
        || audit["incomplete_conditions"] != 0
        || audit["native_calls_launched"] != 909
        || audit["fresh_calls"] != 909
        || audit["returned_proofs"] != 909
        || audit["distinct_decks"] != 363
        || audit["aliases"] != 0
        || audit["child_wall_time_compliant"] != true
        || audit["operationally_complete"] != true
        || audit["all_calls_gear_order2"] != true
        || audit["no_explicit_maxord_emitted"] != true
        || audit["protocol_followthrough_complete"] != true
        || audit["original_automatic_replay_complete"] != true
        || audit["replay_state_counts"] != json!({"validated":101,"invalid":0})
        || !audit["maximum_child_elapsed_s"]
            .as_f64()
            .is_some_and(|v| v.is_finite() && v > 0.0 && v <= 120.0)
        || !audit["elapsed_s"]
            .as_f64()
            .is_some_and(|v| v.is_finite() && v > 0.0 && v <= 7200.0)
    {
        return Err(invalid());
    }
    for (key, index) in [
        ("independent-review/independent-final-evidence-review.md", 4),
        ("independent-review/final-archive-closure-audit.json", 5),
        ("preparation/full51-clock-selective-midpoint-grid-20261015-r2-1/strict-replay.jsonl", 1),
        ("preparation/full51-clock-selective-midpoint-grid-20261015-r2-1/strict-replay-verification.json", 2),
    ] {
        if seal[key]["sha256"] != hash(index) || seal[key]["byte_len"] != records[index].len() {
            return Err(invalid());
        }
    }
    if closed["passed"] != true
        || closed["archive_seal_sha256"] != hash(3)
        || closed["outcome"] != "FULL51_PRECISION_COMPLETE"
        || closed["validated_conditions"] != 101
        || closed["measured_native_calls"] != 909
        || closed["native_calls_launched_by_verification"] != 0
        || closed["files_indexed"] != seal.as_object().ok_or_else(invalid)?.len()
        || closed["raw_removed"] != false
        || [
            "exact_inventory_verified",
            "portable_content_checked",
            "stable_file_signatures",
            "measured_build_clean",
            "owned_processes_absent",
            "frozen_helpers_unchanged",
            "all_original_evidence_retained",
        ]
        .iter()
        .any(|key| closed[*key] != true)
    {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn midpoint_closed_fixture() -> [Vec<u8>; 7] {
        use serde_json::json;
        let arm = Arm::ClockSelectiveMidpointGrid;
        let commit = "25e28e70262262fdb453f2b6f8a57f2c70677e4d";
        let mut coordinates = arm.coordinates().to_vec();
        coordinates.sort_unstable();
        let terminal = json!({
            "outcome":"FULL51_PRECISION_COMPLETE", "attempt_label":arm.label(),
            "full51_precision_diagnostic_arm":arm.name(), "profile_sha256":CLOCK_SELECTIVE_MIDPOINT_GRID_PROFILE_SHA256,
            "approved_contract_sha256":arm.contract_sha256(), "approved_deck_matrix_sha256":arm.matrix_sha256(),
            "input_manifest_sha256":"f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd",
            "case_count":101, "validated_case_count":101,"expected_distinct_decks":363,
            "requested_invocation_count":909,"reserved_invocation_count":909,"launched_invocation_count":909,"returned_invocation_count":909,
            "reused_invocation_count":0,"code_identity_failed":false,"total_deadline_failed":false,
            "measured_clean_head_at_admission":commit,
            "native_recipe_evidence":{"code_identity":{"implementation_commit":commit,"measured_clean_head_before":commit,"measured_clean_head_after":commit}},
            "resources":{"attempt_byte_cap":68719476736u64,"child_wall_timeout_s":120,"maximum_requests":909,
                "maximum_samples":1000000,"per_stream_byte_cap":1048576,"raw_byte_cap":33554432,
                "terminal_byte_cap":8388608,"total_wall_timeout_s":7200,"workers":4}
        });
        let mut records: [Vec<u8>; 7] = std::array::from_fn(|_| Vec::new());
        records[0] = serde_json::to_vec(&terminal).unwrap();
        records[1] = coordinates.iter().flat_map(|&(event,slew,load)| {
            let mut row = serde_json::to_vec(&json!({"event":event,"slew":slew,"load":load,"state":"validated","failures":[]})).unwrap();
            row.push(b'\n');row
        }).collect();
        records[2] = serde_json::to_vec(&json!({"passed":true,"native_calls_launched":0,
            "strict_replay_sha256":format!("{:x}",Sha256::digest(&records[1])),
            "verifier_sha256":"89efabfe86e51d012465252708805d87b1bdcec09b71c0fdba9c4c10b1264546",
            "conditions":coordinates,"requested_dispatch_coordinates":arm.coordinates(),"state_counts":{"validated":101,"invalid":0}})).unwrap();
        records[4] = b"Synthetic review, never genuine promotion authority".to_vec();
        records[5] = serde_json::to_vec(&json!({"passed":true,"scientific_pass":true,"implementation_commit":commit,
            "protocol_sha256":"40d0c50874ac211a5572bc27009fa8b94da2ff8f3162c8ef46af2e7b8afa7c3e",
            "profile_sha256":CLOCK_SELECTIVE_MIDPOINT_GRID_PROFILE_SHA256,"matrix_sha256":arm.matrix_sha256(),
            "terminal_sha256":format!("{:x}",Sha256::digest(&records[0])),"strict_replay_sha256":format!("{:x}",Sha256::digest(&records[1])),
            "validated_conditions":101,"complete_conditions":101,"invalid_conditions":0,"incomplete_conditions":0,
            "native_calls_launched":909,"fresh_calls":909,"returned_proofs":909,"distinct_decks":363,"aliases":0,
            "child_wall_time_compliant":true,"operationally_complete":true,"all_calls_gear_order2":true,"no_explicit_maxord_emitted":true,
            "protocol_followthrough_complete":true,"original_automatic_replay_complete":true,"replay_state_counts":{"validated":101,"invalid":0},
            "maximum_child_elapsed_s":62.0,"elapsed_s":5050.0})).unwrap();
        let mut seal = serde_json::Map::new();
        for (key,index) in [
            ("independent-review/independent-final-evidence-review.md",4),
            ("independent-review/final-archive-closure-audit.json",5),
            ("preparation/full51-clock-selective-midpoint-grid-20261015-r2-1/strict-replay.jsonl",1),
            ("preparation/full51-clock-selective-midpoint-grid-20261015-r2-1/strict-replay-verification.json",2),
        ] {
            seal.insert(key.into(),json!({"sha256":format!("{:x}",Sha256::digest(&records[index])),"byte_len":records[index].len()}));
        }
        records[3] = serde_json::to_vec(&seal).unwrap();
        records[6] = serde_json::to_vec(&json!({"passed":true,"archive_seal_sha256":format!("{:x}",Sha256::digest(&records[3])),
            "outcome":"FULL51_PRECISION_COMPLETE","validated_conditions":101,"measured_native_calls":909,
            "native_calls_launched_by_verification":0,"files_indexed":seal.len(),"raw_removed":false,
            "exact_inventory_verified":true,"portable_content_checked":true,"stable_file_signatures":true,"measured_build_clean":true,
            "owned_processes_absent":true,"frozen_helpers_unchanged":true,"all_original_evidence_retained":true})).unwrap();
        records
    }

    #[test]
    fn midpoint_promotion_requires_genuine_bytes_and_consistent_complete_resources_and_closure() {
        use serde_json::json;
        let records = midpoint_closed_fixture();
        validate_clock_selective_midpoint_calibration_prerequisite(&records).unwrap();
        // An internally consistent synthetic success still cannot satisfy exact real-evidence pins.
        assert!(verify_clock_selective_midpoint_calibration_prerequisite(&records).is_err());
        for (index, key, value) in [
            (0, "outcome", json!("FULL51_PRECISION_BLOCKED")),
            (0, "validated_case_count", json!(100)),
            (0, "returned_invocation_count", json!(908)),
            (0, "reused_invocation_count", json!(1)),
            (0, "code_identity_failed", json!(true)),
            (0, "total_deadline_failed", json!(true)),
            (0, "resources", json!({"workers":5})),
            (2, "passed", json!(false)),
            (2, "native_calls_launched", json!(1)),
            (2, "conditions", json!([])),
            (2, "state_counts", json!({"validated":100,"invalid":1})),
            (5, "scientific_pass", json!(false)),
            (5, "invalid_conditions", json!(1)),
            (5, "maximum_child_elapsed_s", json!(120.001)),
            (5, "elapsed_s", json!(7200.001)),
            (6, "archive_seal_sha256", json!("wrong")),
            (6, "owned_processes_absent", json!(false)),
            (6, "stable_file_signatures", json!(false)),
            (6, "raw_removed", json!(true)),
        ] {
            let mut changed = records.clone();
            let mut record: serde_json::Value = serde_json::from_slice(&changed[index]).unwrap();
            record[key] = value;
            changed[index] = serde_json::to_vec(&record).unwrap();
            assert!(
                validate_clock_selective_midpoint_calibration_prerequisite(&changed).is_err(),
                "{index}:{key}"
            );
        }
        for mutation in 0..3 {
            let mut changed = records.clone();
            let mut rows: Vec<serde_json::Value> = changed[1]
                .split(|b| *b == b'\n')
                .filter(|r| !r.is_empty())
                .map(|row| serde_json::from_slice(row).unwrap())
                .collect();
            match mutation {
                0 => {
                    rows[0]["state"] = json!("invalid");
                }
                1 => {
                    rows[1] = rows[0].clone();
                }
                _ => {
                    rows.swap(0, 1);
                }
            }
            changed[1] = rows
                .iter()
                .flat_map(|row| {
                    let mut b = serde_json::to_vec(row).unwrap();
                    b.push(b'\n');
                    b
                })
                .collect();
            assert!(validate_clock_selective_midpoint_calibration_prerequisite(&changed).is_err());
        }
    }

    fn baseline_terminal() -> serde_json::Value {
        serde_json::json!({
            "attempt_label":Arm::Baseline.label(), "profile_sha256":super::super::process::CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256,
            "input_manifest_sha256":"f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd",
            "full51_precision_diagnostic_arm":"baseline", "expected_distinct_decks":45,
            "native_recipe_evidence":{
                "input_manifest_sha256":"f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd",
                "profile_sha256":super::super::process::CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256,
                "executable_sha256":"5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511",
                "code_identity":{"implementation_commit":"checked", "measured_clean_head_before":"checked", "measured_clean_head_after":"checked"}
            }, "native_artifact_sha256":{},
            "outcome":"FULL51_PRECISION_BLOCKED", "case_count":5,"validated_case_count":0,
            "returned_invocation_count":45,"requested_invocation_count":45,"launched_invocation_count":45,"reserved_invocation_count":45,"reused_invocation_count":0,
            "code_identity_failed":false,"total_deadline_failed":false,"measured_clean_head_at_admission":"checked",
            "approved_contract_sha256":CONTRACT_SHA256,"approved_deck_matrix_sha256":Arm::Baseline.matrix_sha256()
        })
    }

    fn confirmation(terminal: &[u8], replay: &[u8]) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "passed":true,"producer_processes_absent":true,"native_calls_launched":0,
            "baseline_terminal_sha256":format!("{:x}",Sha256::digest(terminal)),
            "strict_replay_sha256":format!("{:x}",Sha256::digest(replay)),"approved_contract_sha256":CONTRACT_SHA256
        })).unwrap()
    }

    #[test]
    fn full51_baseline_gate_refuses_changed_numerics_even_with_matching_hashes() {
        let terminal = serde_json::to_vec(&baseline_terminal()).unwrap();
        let expected = include_bytes!(
            "../../fixtures/cell-current/full51-precision-baseline-expected-replay.jsonl"
        );
        verify_baseline_confirmation(
            &terminal,
            expected,
            &confirmation(&terminal, expected),
            "checked",
        )
        .unwrap();
        let mut rows: Vec<serde_json::Value> = expected
            .split(|b| *b == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| serde_json::from_slice(l).unwrap())
            .collect();
        rows[0]["smooth_failure_peaks"][0]["maximum_smooth_difference_a"] =
            serde_json::json!(0.9e-6);
        let changed = rows
            .iter()
            .flat_map(|r| {
                let mut b = serde_json::to_vec(r).unwrap();
                b.push(b'\n');
                b
            })
            .collect::<Vec<_>>();
        assert!(verify_baseline_confirmation(
            &terminal,
            &changed,
            &confirmation(&terminal, &changed),
            "checked"
        )
        .is_err());
        assert!(verify_baseline_confirmation(
            &terminal,
            expected,
            &confirmation(&terminal, expected),
            "other"
        )
        .is_err());
    }

    #[test]
    fn full51_baseline_gate_refuses_incomplete_failed_or_unclosed_producers() {
        let expected = include_bytes!(
            "../../fixtures/cell-current/full51-precision-baseline-expected-replay.jsonl"
        );
        for (field, value) in [
            (
                "attempt_label",
                serde_json::json!("full51-precision-baseline-20261014-r2-1"),
            ),
            ("returned_invocation_count", serde_json::json!(44)),
            ("total_deadline_failed", serde_json::json!(true)),
            ("code_identity_failed", serde_json::json!(true)),
            ("outcome", serde_json::json!("FULL51_PRECISION_COMPLETE")),
            ("reused_invocation_count", serde_json::json!(1)),
        ] {
            let mut t = baseline_terminal();
            t[field] = value;
            let bytes = serde_json::to_vec(&t).unwrap();
            assert!(
                verify_baseline_confirmation(
                    &bytes,
                    expected,
                    &confirmation(&bytes, expected),
                    "checked"
                )
                .is_err(),
                "{field}"
            );
        }
        let terminal = serde_json::to_vec(&baseline_terminal()).unwrap();
        let mut proof: serde_json::Value =
            serde_json::from_slice(&confirmation(&terminal, expected)).unwrap();
        proof["producer_processes_absent"] = serde_json::json!(false);
        assert!(verify_baseline_confirmation(
            &terminal,
            expected,
            &serde_json::to_vec(&proof).unwrap(),
            "checked"
        )
        .is_err());
        assert!(verify_baseline_confirmation(
            &terminal,
            b"",
            &confirmation(&terminal, b""),
            "checked"
        )
        .is_err());
    }
}
