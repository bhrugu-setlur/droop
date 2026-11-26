//! Closed candidate-specific protocol data. Parsing grants no launch authority.

use crate::cell_current::types::Sha256;
use crate::cell_current::{events, Case, CaseKind, Error, HeldOutSet, InputManifest, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256 as DigestSha256};

pub(super) const METRICS: &[u8] =
    include_bytes!("../../../fixtures/cell-current/acceptance-r2-full53-metrics-proposed.json");
pub(super) const RESOURCES: &[u8] =
    include_bytes!("../../../fixtures/cell-current/acceptance-r2-full53-resources-proposed.json");
pub(super) const CALIBRATION_SEAL: &str =
    "8d867489adf2b194f309ad6f8f5f49efc397ed48a09320ae840aa130dcc27423";
pub(super) const CALIBRATION_SUMMARY: &str =
    "43e7987301300678b92674128c5786744959f7b55d690fee7cab08c4daf1f57a";
pub(super) const PREDICTION_INDEX: &str =
    "f16ff8ed23e2d20de1b5be215853d9b294c07584d51ae1f563679540439fde99";
pub(super) const STORAGE_ESTIMATE: u64 = 84_161_728_919;
pub(super) const REQUIRED_FREE: u64 = 134_832_527_971;
pub(super) const FIXED_RESERVE: u64 = 8 * 1024 * 1024 * 1024;
pub(super) const FULL54_RESOURCES: &[u8] =
    include_bytes!("../../../fixtures/cell-current/acceptance-r2-full54-resources-proposed.json");
pub(super) const FULL54_CALIBRATION_SEAL: &str =
    "5f9b21d8739372f8bb941493d4b7bdb2016769c8db5b55ea895f140261ba0e2b";
pub(super) const FULL54_CALIBRATION_SUMMARY: &str =
    "83a72fe8d333d393ad9ece9a121852887db3b1bfd134f168a045f7b9d912d86a";
pub(super) const FULL54_PREDICTION_INDEX: &str =
    "5d1ae8132885f143ef56e23fa76ee261583d85265738c85b9207fd5cf35f6619";
pub(super) const FULL54_DECK_INDEX: &str =
    "e85e5d5d47ab928f9dd179ef9432a3e1a4764375316d4b4ad6e351a8ad257fe6";
pub(super) const FULL54_STORAGE_ESTIMATE: u64 = 84_161_711_193;
/// The approved fresh outer-twelfths set for candidate54 (amendment of
/// October 21, 2026). Its predictions were saved before any reference.
pub(super) const OUTER_TWELFTHS_FORMAT: &str =
    "powerscope-native-full54-outer-twelfths-acceptance-contract-v1";
pub(super) const OUTER_TWELFTHS_SET: &str = "outer_twelfths_cell_centers";
pub(super) const OUTER_TWELFTHS_RESOURCES: &[u8] = include_bytes!(
    "../../../fixtures/cell-current/acceptance-r2-full54-outer-twelfths-resources-proposed.json"
);
pub(super) const OUTER_TWELFTHS_PREDICTION_INDEX: &str =
    "0e511e5e3ba71cc6528943da7e104d73027224a8eb4a1789e06cd91a012cf3cf";
/// All 3,024 outer-twelfths decks, from `prepare-acceptance54-outer-twelfths`.
pub(super) const OUTER_TWELFTHS_DECK_INDEX: &str =
    "566af585cde568c6742482e1198a9f953fccaaa4a1767ff896a6bd333cc17aec";
pub(super) const OUTER_TWELFTHS_STORAGE_ESTIMATE: u64 = 84_161_838_660;
pub(super) const OUTER_TWELFTHS_REQUIRED_FREE: u64 = 134_832_692_582;
/// Labels of earlier candidate54 attempts. The fresh run never reuses them,
/// even if their scratch prefixes are later archived or moved.
const CONSUMED_LABELS: &[&str] = &[
    "acceptance-20261020-r2-full54-1",
    super::recovery::ATTEMPT,
    super::recovery::OUTER_PRIOR_ATTEMPT,
];
/// The uneven grid's held-out run (`uneven-grid-held-out-design.md`): the
/// assembled model, its saved predictions on the cell-centre set and the
/// main calibration's summary, read through `--calibration-archive`.
pub(super) const UNEVEN_FORMAT: &str = "powerscope-native-uneven-grid-acceptance-contract-v1";
pub(super) const UNEVEN_SET: &str = "uneven_cell_centres";
pub(super) const UNEVEN_RESOURCES: &[u8] = include_bytes!(
    "../../../fixtures/cell-current/acceptance-r2-uneven-grid-resources-proposed.json"
);
pub(super) const UNEVEN_CALIBRATION_SUMMARY: &str =
    "a4ca9acf23db7af067fa59b466f3a8b0dbde02e6c009d096cfe80a6d618d5e94";
pub(super) const UNEVEN_PREDICTION_INDEX: &str =
    "ddcde94827c3e2db89b2157bfbb3b2d849c4d6d13adba542f03364e518ef0d78";
/// All 3,024 main-pass decks and the 3,024 possible retry event decks, from
/// `prepare-acceptance-uneven`.
pub(super) const UNEVEN_DECK_INDEX: &str =
    "1216db3b10c20c4746a7ca2be1b9c66d357dc470f2379c80dfcd42745a80fb98";
pub(super) const UNEVEN_STORAGE_ESTIMATE: u64 = 107_423_334_434;
pub(super) const UNEVEN_REQUIRED_FREE: u64 = 116_013_269_026;
pub(super) const UNEVEN_RETRIES: &str =
    "failed_reference_retries_of_the_reference_policy_only_no_resume_no_aliases";
/// The fresh set's run (`uneven-grid-lower-cells-design.md`). The model,
/// calibration, retries and call limits are the October 28 run's.
pub(super) const UNEVEN_LOWER_FORMAT: &str =
    "powerscope-native-uneven-lower-cells-acceptance-contract-v1";
pub(super) const UNEVEN_LOWER_RESOURCES: &[u8] = include_bytes!(
    "../../../fixtures/cell-current/acceptance-r2-uneven-lower-cells-resources-proposed.json"
);
pub(super) const UNEVEN_LOWER_PREDICTION_INDEX: &str =
    "72fa4a02bdc439b54a1e6e33431cec72c4ddf0f5c4a08a49831305b3dd7558b7";
/// All 3,024 main-pass decks and the 3,024 possible retry event decks, from
/// `prepare-acceptance-uneven-lower`.
pub(super) const UNEVEN_LOWER_DECK_INDEX: &str =
    "5b95ff0a4ae485957baa30e94cab25399cf3a38ebaaa6519d49d4abe7b0c6142";
/// The same arithmetic as October 28, with this set's measured predictions.
pub(super) const UNEVEN_LOWER_STORAGE_ESTIMATE: u64 = 107_423_869_757;
pub(super) const UNEVEN_LOWER_REQUIRED_FREE: u64 = 116_013_804_349;
/// The October 28 run. It is finished and its label stays consumed.
const UNEVEN_CONSUMED_ATTEMPT: &str = "acceptance-20261028-r2-uneven-1";
/// The October 30 run, finished; its label stays consumed too.
const UNEVEN_LOWER_CONSUMED_ATTEMPT: &str = "acceptance-20261030-r2-uneven-lower-1";
/// The refined grid's drawn set (`uneven-grid-refined-held-out-design.md`):
/// the format 7 refined model, its own calibration profile and inputs, the
/// same retries, call limits and storage arithmetic with the refined runs'
/// largest raw.
pub(super) const REFINED_FORMAT: &str = "powerscope-native-refined-drawn-acceptance-contract-v1";
pub(super) const REFINED_RESOURCES: &[u8] = include_bytes!(
    "../../../fixtures/cell-current/acceptance-r2-refined-drawn-resources-proposed.json"
);
/// The 336 saved predictions of model `34d48aab` (`uneven_held_out_prediction_preparation`
/// with the refined set).
pub(super) const REFINED_PREDICTION_INDEX: &str =
    "1c9de33e3f83a131a5ba477d0b6f97a3f5ba1ee727c1b84ed5332badd9a2a93a";
/// All 3,024 main-pass decks and the 3,024 possible retry event decks, from
/// `prepare-acceptance-refined`.
pub(super) const REFINED_DECK_INDEX: &str =
    "e783a0b82daea98a8b656e643a26717f1b08698d522ccab744d5c25bba7b449d";
/// October's arithmetic with the refined runs' largest raw and these
/// predictions' 130,167,978 bytes.
pub(super) const REFINED_STORAGE_ESTIMATE: u64 = 108_419_143_274;
pub(super) const REFINED_REQUIRED_FREE: u64 = 117_009_077_866;

/// The fixed identities of one uneven-grid held-out run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UnevenRoute {
    pub format: &'static str,
    pub set: HeldOutSet,
    pub set_name: &'static str,
    pub catalogue_name: &'static str,
    pub coordinates_sha256: &'static str,
    pub resources: &'static [u8],
    pub prediction_index: &'static str,
    pub deck_index: &'static str,
    pub storage_estimate: u64,
    pub required_free: u64,
    /// The calibration inputs, profile, model and assembly summary it binds.
    pub inputs_sha256: &'static str,
    pub calibration_policy: &'static [u8],
    pub candidate: &'static str,
    pub assembly_summary: &'static str,
    /// Earlier runs' labels this route never reuses.
    pub consumed_labels: &'static [&'static str],
}

pub(super) const UNEVEN_ROUTE: UnevenRoute = UnevenRoute {
    format: UNEVEN_FORMAT,
    set: HeldOutSet::UnevenCellCentres,
    set_name: UNEVEN_SET,
    catalogue_name: "uneven-cell-centres",
    coordinates_sha256: events::UNEVEN_CELL_CENTRES_COORDINATES_SHA256,
    resources: UNEVEN_RESOURCES,
    prediction_index: UNEVEN_PREDICTION_INDEX,
    deck_index: UNEVEN_DECK_INDEX,
    storage_estimate: UNEVEN_STORAGE_ESTIMATE,
    required_free: UNEVEN_REQUIRED_FREE,
    inputs_sha256: crate::cell_current::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
    calibration_policy: crate::cell_current::uneven_grid::POLICY_BYTES,
    candidate: crate::cell_current::acceptance_reference::UNEVEN_CANDIDATE_SHA256,
    assembly_summary: crate::cell_current::acceptance_reference::UNEVEN_ASSEMBLY_SUMMARY_SHA256,
    consumed_labels: &[],
};

pub(super) const UNEVEN_LOWER_ROUTE: UnevenRoute = UnevenRoute {
    format: UNEVEN_LOWER_FORMAT,
    set: HeldOutSet::UnevenLowerCellCentres,
    set_name: "uneven_lower_cell_centres",
    catalogue_name: "uneven-lower-cell-centres",
    coordinates_sha256: events::UNEVEN_LOWER_CELL_CENTRES_COORDINATES_SHA256,
    resources: UNEVEN_LOWER_RESOURCES,
    prediction_index: UNEVEN_LOWER_PREDICTION_INDEX,
    deck_index: UNEVEN_LOWER_DECK_INDEX,
    storage_estimate: UNEVEN_LOWER_STORAGE_ESTIMATE,
    required_free: UNEVEN_LOWER_REQUIRED_FREE,
    inputs_sha256: crate::cell_current::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
    calibration_policy: crate::cell_current::uneven_grid::POLICY_BYTES,
    candidate: crate::cell_current::acceptance_reference::UNEVEN_CANDIDATE_SHA256,
    assembly_summary: crate::cell_current::acceptance_reference::UNEVEN_ASSEMBLY_SUMMARY_SHA256,
    consumed_labels: &[UNEVEN_CONSUMED_ATTEMPT],
};

pub(super) const REFINED_ROUTE: UnevenRoute = UnevenRoute {
    format: REFINED_FORMAT,
    set: HeldOutSet::RefinedDrawn,
    set_name: "refined_drawn",
    catalogue_name: "refined-drawn",
    coordinates_sha256: events::REFINED_DRAWN_COORDINATES_SHA256,
    resources: REFINED_RESOURCES,
    prediction_index: REFINED_PREDICTION_INDEX,
    deck_index: REFINED_DECK_INDEX,
    storage_estimate: REFINED_STORAGE_ESTIMATE,
    required_free: REFINED_REQUIRED_FREE,
    inputs_sha256: crate::cell_current::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256,
    calibration_policy: crate::cell_current::uneven_grid::REFINED_POLICY_BYTES,
    candidate: crate::cell_current::acceptance_reference::REFINED_CANDIDATE_SHA256,
    assembly_summary: crate::cell_current::acceptance_reference::REFINED_ASSEMBLY_SUMMARY_SHA256,
    consumed_labels: &[UNEVEN_CONSUMED_ATTEMPT, UNEVEN_LOWER_CONSUMED_ATTEMPT],
};

/// Every uneven-grid route, for lookup by set or contract format.
const UNEVEN_ROUTES: [&UnevenRoute; 3] = [&UNEVEN_ROUTE, &UNEVEN_LOWER_ROUTE, &REFINED_ROUTE];

impl UnevenRoute {
    pub(super) fn for_set(set: HeldOutSet) -> Option<&'static Self> {
        UNEVEN_ROUTES.into_iter().find(|route| route.set == set)
    }

    /// The route for the refined grid's model (format 7) rather than the
    /// factor-2 grid's.
    pub(super) fn is_refined(&self) -> bool {
        self.set.is_refined()
    }

    pub(super) fn policy(&self) -> &'static [u8] {
        crate::cell_current::acceptance_reference::uneven_policy_bytes(self.set)
            .expect("each uneven route names an uneven set")
    }

    /// The (event, slew index, load index) conditions reported apart.
    pub(super) fn fill_adjacent(&self) -> &'static [(u16, u8, u8)] {
        use crate::cell_current::acceptance_reference as policy;
        match self.set {
            HeldOutSet::UnevenCellCentres => &policy::UNEVEN_FILL_ADJACENT,
            HeldOutSet::RefinedDrawn => &policy::REFINED_FILL_ADJACENT,
            _ => &policy::UNEVEN_LOWER_FILL_ADJACENT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Condition {
    pub event: u16,
    pub slew_index: u8,
    pub load_index: u8,
}

impl From<&Case> for Condition {
    fn from(case: &Case) -> Self {
        Self {
            event: case.id().event().get(),
            slew_index: case.id().slew_index(),
            load_index: case.id().load_index(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Build {
    pub implementation_commit: String,
    pub build_record_sha256: String,
    pub build_inputs_sha256: String,
    pub executable_sha256: String,
    pub executable_byte_len: u64,
    pub code_review_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fields {
    pub format: String,
    pub attempt_label: String,
    pub input_manifest_sha256: String,
    pub calibration_profile_sha256: String,
    pub reference_policy_sha256: String,
    pub candidate_sha256: String,
    pub calibration_archive_seal_sha256: String,
    pub calibration_summary_sha256: String,
    pub prediction_index_sha256: String,
    pub metrics_policy_sha256: String,
    pub resource_policy_sha256: String,
    pub deck_index_sha256: String,
    pub native_tool_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governing_records_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infrastructure_recovery_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub infrastructure_recovery_user_approval_sha256: Option<String>,
    /// Present only for the outer-twelfths contract. Case IDs are shared
    /// between held-out sets, so the set and its coordinates are bound here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_out_set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_out_coordinates_sha256: Option<String>,
    pub build: Build,
    pub conditions: Vec<Condition>,
    pub expected_fresh_calls: u64,
    pub retry_resume_and_aliases: String,
    pub storage_estimate_bytes: u64,
    pub required_free_bytes: u64,
}

/// The original bytes stay authoritative; parsing does not imply review,
/// authenticated user consent, measured build identity, or source readiness.
pub(super) struct Contract {
    fields: Fields,
    bytes: Vec<u8>,
    sha256: Sha256,
}

pub(super) fn digest(bytes: &[u8]) -> Sha256 {
    Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "acceptance content hash",
    )
    .expect("SHA-256 has the required encoding")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Full53,
    Full54,
    OuterTwelfths,
    Uneven,
}

impl Contract {
    pub fn parse(bytes: &[u8], inputs: &InputManifest) -> Result<Self> {
        Self::parse_bound(bytes, inputs, Kind::Full53)
    }

    pub(super) fn parse_full54(bytes: &[u8], inputs: &InputManifest) -> Result<Self> {
        Self::parse_bound(bytes, inputs, Kind::Full54)
    }

    /// Inputs must already select the outer-twelfths held-out set.
    pub(super) fn parse_outer_twelfths(bytes: &[u8], inputs: &InputManifest) -> Result<Self> {
        Self::parse_bound(bytes, inputs, Kind::OuterTwelfths)
    }

    /// Select by the closed format field; every kind is then fully checked.
    pub(super) fn parse_candidate54(bytes: &[u8], inputs: &InputManifest) -> Result<Self> {
        match Self::declared_set(bytes)? {
            HeldOutSet::OuterTwelfths => Self::parse_outer_twelfths(bytes, inputs),
            HeldOutSet::UnevenCellCentres | HeldOutSet::UnevenLowerCellCentres => {
                Self::parse_bound(bytes, inputs, Kind::Uneven)
            }
            HeldOutSet::Quarter => Self::parse_full54(bytes, inputs),
            HeldOutSet::RefinedDrawn => Self::parse_bound(bytes, inputs, Kind::Uneven),
        }
    }

    pub(super) fn declares_outer_twelfths(bytes: &[u8]) -> Result<bool> {
        Ok(Self::declared_set(bytes)? == HeldOutSet::OuterTwelfths)
    }

    /// The held-out set a contract's closed format names, before parsing.
    pub(super) fn declared_set(bytes: &[u8]) -> Result<HeldOutSet> {
        if bytes.len() > 128 * 1024 {
            return Err(Error::approval(
                "native acceptance contract exceeds 128 KiB",
            ));
        }
        let value: serde_json::Value = serde_json::from_slice(bytes)
            .map_err(|_| Error::approval("invalid closed native acceptance contract"))?;
        Ok(
            if value["format"] == OUTER_TWELFTHS_FORMAT
                || value["format"] == super::recovery::OUTER_FORMAT
            {
                HeldOutSet::OuterTwelfths
            } else if value["format"] == UNEVEN_FORMAT {
                HeldOutSet::UnevenCellCentres
            } else if value["format"] == UNEVEN_LOWER_FORMAT {
                HeldOutSet::UnevenLowerCellCentres
            } else if value["format"] == REFINED_FORMAT {
                HeldOutSet::RefinedDrawn
            } else {
                HeldOutSet::Quarter
            },
        )
    }

    fn parse_bound(bytes: &[u8], inputs: &InputManifest, kind: Kind) -> Result<Self> {
        if bytes.len() > 128 * 1024 {
            return Err(Error::approval(
                "native acceptance contract exceeds 128 KiB",
            ));
        }
        let fields: Fields = serde_json::from_slice(bytes)
            .map_err(|_| Error::approval("invalid closed native acceptance contract"))?;
        if kind == Kind::Uneven {
            return Self::parse_uneven(bytes, fields, inputs);
        }
        let full54 = kind != Kind::Full53;
        let fresh = kind == Kind::OuterTwelfths;
        let (set, coordinates) = if fresh {
            (
                Some(OUTER_TWELFTHS_SET),
                Some(super::super::acceptance_reference::OUTER_TWELFTHS_COORDINATES_SHA256),
            )
        } else {
            (None, None)
        };
        if fields.held_out_set.as_deref() != set
            || fields.held_out_coordinates_sha256.as_deref() != coordinates
            || inputs.held_out_set()
                != if fresh {
                    crate::cell_current::HeldOutSet::OuterTwelfths
                } else {
                    crate::cell_current::HeldOutSet::Quarter
                }
        {
            return Err(Error::approval(
                "native acceptance contract does not bind its held-out coordinate set",
            ));
        }
        if full54 {
            Sha256::try_new(
                fields.governing_records_sha256.clone().ok_or_else(|| {
                    Error::approval("candidate54 contract must bind every governing record")
                })?,
                "governing records sha256",
            )?;
        } else if fields.governing_records_sha256.is_some()
            || fields.infrastructure_recovery_sha256.is_some()
            || fields
                .infrastructure_recovery_user_approval_sha256
                .is_some()
        {
            return Err(Error::approval(
                "legacy candidate53 contract cannot acquire new authority fields",
            ));
        }
        let recovering = (kind == Kind::Full54 && fields.format == super::recovery::FORMAT)
            || (fresh && fields.format == super::recovery::OUTER_FORMAT);
        let (record, attempt) = if fresh {
            (
                super::recovery::OUTER_RECORD,
                super::recovery::OUTER_ATTEMPT,
            )
        } else {
            (super::recovery::RECORD, super::recovery::ATTEMPT)
        };
        if recovering {
            Sha256::try_new(
                fields
                    .infrastructure_recovery_user_approval_sha256
                    .clone()
                    .ok_or_else(|| {
                        Error::approval("recovery must bind the actual full user approval export")
                    })?,
                "recovery full user approval export",
            )?;
            if fields.infrastructure_recovery_sha256.as_deref() != Some(digest(record).as_str())
                || fields.attempt_label != attempt
            {
                return Err(Error::approval("infrastructure recovery does not bind its one fixed attempt and evidence record"));
            }
        } else if fields.infrastructure_recovery_sha256.is_some()
            || fields
                .infrastructure_recovery_user_approval_sha256
                .is_some()
        {
            return Err(Error::approval(
                "an original acceptance contract cannot acquire recovery permission",
            ));
        }
        let (format, policy, candidate, seal, summary, predictions, resources, estimate) = if fresh
        {
            (
                if recovering {
                    super::recovery::OUTER_FORMAT
                } else {
                    OUTER_TWELFTHS_FORMAT
                },
                super::super::acceptance_reference::OUTER_TWELFTHS_POLICY_BYTES,
                super::super::acceptance_reference::FULL54_CANDIDATE_SHA256,
                FULL54_CALIBRATION_SEAL,
                FULL54_CALIBRATION_SUMMARY,
                OUTER_TWELFTHS_PREDICTION_INDEX,
                OUTER_TWELFTHS_RESOURCES,
                OUTER_TWELFTHS_STORAGE_ESTIMATE,
            )
        } else if full54 {
            (
                if recovering {
                    super::recovery::FORMAT
                } else {
                    "powerscope-native-full54-acceptance-contract-v1"
                },
                super::super::acceptance_reference::FULL54_POLICY_BYTES,
                super::super::acceptance_reference::FULL54_CANDIDATE_SHA256,
                FULL54_CALIBRATION_SEAL,
                FULL54_CALIBRATION_SUMMARY,
                FULL54_PREDICTION_INDEX,
                FULL54_RESOURCES,
                FULL54_STORAGE_ESTIMATE,
            )
        } else {
            (
                "powerscope-native-full53-acceptance-contract-v1",
                super::super::acceptance_reference::POLICY_BYTES,
                super::super::acceptance_reference::CANDIDATE_SHA256,
                CALIBRATION_SEAL,
                CALIBRATION_SUMMARY,
                PREDICTION_INDEX,
                RESOURCES,
                STORAGE_ESTIMATE,
            )
        };
        if fields.format != format
            || fields.input_manifest_sha256 != super::super::acceptance_reference::INPUTS_SHA256
            || fields.input_manifest_sha256 != inputs.original_bytes_sha256().as_str()
            || fields.calibration_profile_sha256
                != super::super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256
            || fields.reference_policy_sha256 != digest(policy).as_str()
            || fields.candidate_sha256 != candidate
            || fields.calibration_archive_seal_sha256 != seal
            || fields.calibration_summary_sha256 != summary
            || fields.prediction_index_sha256 != predictions
            || fields.metrics_policy_sha256 != digest(METRICS).as_str()
            || fields.resource_policy_sha256 != digest(resources).as_str()
            || (kind == Kind::Full54 && fields.deck_index_sha256 != FULL54_DECK_INDEX)
            || (fresh && fields.deck_index_sha256 != OUTER_TWELFTHS_DECK_INDEX)
            || fields.native_tool_sha256 != inputs.ngspice().executable_sha256().as_str()
            || fields.expected_fresh_calls != 3024
            || fields.retry_resume_and_aliases != "forbidden"
            || fields.storage_estimate_bytes != estimate
            || fields.required_free_bytes
                < if fresh {
                    OUTER_TWELFTHS_REQUIRED_FREE
                } else {
                    REQUIRED_FREE
                }
        {
            return Err(Error::approval("native acceptance contract changes its candidate scope, identity, limits or storage floor"));
        }
        Self::check_label_conditions_and_build(&fields, inputs, fresh)?;
        Ok(Self {
            fields,
            bytes: bytes.to_vec(),
            sha256: digest(bytes),
        })
    }

    /// The uneven grid's contract: a new format, its own identities and
    /// resources, and the same label, condition and build rules.
    fn parse_uneven(bytes: &[u8], fields: Fields, inputs: &InputManifest) -> Result<Self> {
        let route = UnevenRoute::for_set(inputs.held_out_set()).ok_or_else(|| {
            Error::approval("native acceptance contract does not bind its held-out coordinate set")
        })?;
        if fields.held_out_set.as_deref() != Some(route.set_name)
            || fields.held_out_coordinates_sha256.as_deref() != Some(route.coordinates_sha256)
        {
            return Err(Error::approval(
                "native acceptance contract does not bind its held-out coordinate set",
            ));
        }
        Sha256::try_new(
            fields.governing_records_sha256.clone().ok_or_else(|| {
                Error::approval("the uneven-grid contract must bind every governing record")
            })?,
            "governing records sha256",
        )?;
        if fields.format != route.format
            || fields.infrastructure_recovery_sha256.is_some()
            || fields
                .infrastructure_recovery_user_approval_sha256
                .is_some()
            || fields.input_manifest_sha256 != route.inputs_sha256
            || fields.input_manifest_sha256 != inputs.original_bytes_sha256().as_str()
            || fields.calibration_profile_sha256 != digest(route.calibration_policy).as_str()
            || fields.reference_policy_sha256 != digest(route.policy()).as_str()
            || fields.candidate_sha256 != route.candidate
            || fields.calibration_archive_seal_sha256 != UNEVEN_CALIBRATION_SUMMARY
            || fields.calibration_summary_sha256 != route.assembly_summary
            || fields.prediction_index_sha256 != route.prediction_index
            || fields.metrics_policy_sha256 != digest(METRICS).as_str()
            || fields.resource_policy_sha256 != digest(route.resources).as_str()
            || fields.deck_index_sha256 != route.deck_index
            || fields.native_tool_sha256 != inputs.ngspice().executable_sha256().as_str()
            || fields.expected_fresh_calls != 3024
            || fields.retry_resume_and_aliases != UNEVEN_RETRIES
            || fields.storage_estimate_bytes != route.storage_estimate
            || fields.required_free_bytes < route.required_free
        {
            return Err(Error::approval("native acceptance contract changes its candidate scope, identity, limits or storage floor"));
        }
        // The outer-twelfths recovery label is consumed too, and so are the
        // earlier uneven runs' labels for each later route.
        if fields.attempt_label == super::recovery::OUTER_ATTEMPT
            || route
                .consumed_labels
                .contains(&fields.attempt_label.as_str())
        {
            return Err(Error::approval("invalid one-use native acceptance label"));
        }
        Self::check_label_conditions_and_build(&fields, inputs, true)?;
        Ok(Self {
            fields,
            bytes: bytes.to_vec(),
            sha256: digest(bytes),
        })
    }

    fn check_label_conditions_and_build(
        fields: &Fields,
        inputs: &InputManifest,
        fresh: bool,
    ) -> Result<()> {
        if fields.attempt_label.len() > 80
            || !fields.attempt_label.starts_with("acceptance-")
            || !fields
                .attempt_label
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || fields.attempt_label == "acceptance-"
            || (fresh && CONSUMED_LABELS.contains(&fields.attempt_label.as_str()))
        {
            return Err(Error::approval("invalid one-use native acceptance label"));
        }
        let expected = events::cases(inputs, CaseKind::HeldOut)?
            .iter()
            .map(Condition::from)
            .collect::<Vec<_>>();
        if expected.len() != 336 || fields.conditions != expected {
            return Err(Error::approval(
                "native acceptance contract requires all 336 canonical conditions in order",
            ));
        }
        for (name, value) in [
            ("deck_index_sha256", &fields.deck_index_sha256),
            ("build_record_sha256", &fields.build.build_record_sha256),
            ("build_inputs_sha256", &fields.build.build_inputs_sha256),
            ("executable_sha256", &fields.build.executable_sha256),
            ("code_review_sha256", &fields.build.code_review_sha256),
        ] {
            Sha256::try_new(value.clone(), name)?;
        }
        if fields.build.implementation_commit.len() != 40
            || !fields
                .build
                .implementation_commit
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            || fields.build.executable_byte_len == 0
            || fields.build.executable_byte_len > 64 * 1024 * 1024
        {
            return Err(Error::approval(
                "invalid reviewed native acceptance build identity",
            ));
        }
        Ok(())
    }

    pub fn fields(&self) -> &Fields {
        &self.fields
    }
    pub fn sha256(&self) -> &Sha256 {
        &self.sha256
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub(super) fn is_uneven(&self) -> bool {
        self.uneven_route().is_some()
    }

    /// The uneven-grid run this contract's closed format names, if any.
    pub(super) fn uneven_route(&self) -> Option<&'static UnevenRoute> {
        UNEVEN_ROUTES
            .into_iter()
            .find(|route| route.format == self.fields.format)
    }

    /// True for the original fresh contract and its one fixed recovery.
    pub(super) fn is_outer_twelfths(&self) -> bool {
        self.fields.format == OUTER_TWELFTHS_FORMAT
            || self.fields.format == super::recovery::OUTER_FORMAT
    }

    pub(super) fn is_recovery(&self) -> bool {
        self.fields.format == super::recovery::FORMAT
            || self.fields.format == super::recovery::OUTER_FORMAT
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn fixture() -> (InputManifest, Fields) {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-fine-grid.json"
        ))
        .unwrap();
        let fields = Fields {
            format: "powerscope-native-full53-acceptance-contract-v1".into(),
            attempt_label: "acceptance-software-test-only".into(),
            input_manifest_sha256: inputs.original_bytes_sha256().as_str().into(),
            calibration_profile_sha256:
                crate::cell_current::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256.into(),
            reference_policy_sha256: digest(
                crate::cell_current::acceptance_reference::POLICY_BYTES,
            )
            .as_str()
            .into(),
            candidate_sha256: crate::cell_current::acceptance_reference::CANDIDATE_SHA256.into(),
            calibration_archive_seal_sha256: CALIBRATION_SEAL.into(),
            calibration_summary_sha256: CALIBRATION_SUMMARY.into(),
            prediction_index_sha256: PREDICTION_INDEX.into(),
            metrics_policy_sha256: digest(METRICS).as_str().into(),
            resource_policy_sha256: digest(RESOURCES).as_str().into(),
            deck_index_sha256: "1".repeat(64),
            native_tool_sha256: inputs.ngspice().executable_sha256().as_str().into(),
            governing_records_sha256: None,
            infrastructure_recovery_sha256: None,
            infrastructure_recovery_user_approval_sha256: None,
            held_out_set: None,
            held_out_coordinates_sha256: None,
            build: Build {
                implementation_commit: "1".repeat(40),
                build_record_sha256: "2".repeat(64),
                build_inputs_sha256: "3".repeat(64),
                executable_sha256: "4".repeat(64),
                executable_byte_len: 1024,
                code_review_sha256: "5".repeat(64),
            },
            conditions: events::cases(&inputs, CaseKind::HeldOut)
                .unwrap()
                .iter()
                .map(Condition::from)
                .collect(),
            expected_fresh_calls: 3024,
            retry_resume_and_aliases: "forbidden".into(),
            storage_estimate_bytes: STORAGE_ESTIMATE,
            required_free_bytes: REQUIRED_FREE,
        };
        (inputs, fields)
    }

    pub(in crate::cell_current::native_acceptance) fn full54_fixture() -> (InputManifest, Fields) {
        let (inputs, mut f) = fixture();
        f.format = "powerscope-native-full54-acceptance-contract-v1".into();
        f.reference_policy_sha256 =
            digest(crate::cell_current::acceptance_reference::FULL54_POLICY_BYTES)
                .as_str()
                .into();
        f.candidate_sha256 =
            crate::cell_current::acceptance_reference::FULL54_CANDIDATE_SHA256.into();
        f.calibration_archive_seal_sha256 = FULL54_CALIBRATION_SEAL.into();
        f.calibration_summary_sha256 = FULL54_CALIBRATION_SUMMARY.into();
        f.prediction_index_sha256 = FULL54_PREDICTION_INDEX.into();
        f.resource_policy_sha256 = digest(FULL54_RESOURCES).as_str().into();
        f.deck_index_sha256 = FULL54_DECK_INDEX.into();
        f.storage_estimate_bytes = FULL54_STORAGE_ESTIMATE;
        f.governing_records_sha256 = Some("9".repeat(64));
        (inputs, f)
    }

    pub(in crate::cell_current::native_acceptance) fn outer_twelfths_fixture(
    ) -> (InputManifest, Fields) {
        let (inputs, mut f) = full54_fixture();
        let inputs = inputs
            .with_held_out_set(crate::cell_current::HeldOutSet::OuterTwelfths)
            .unwrap();
        f.format = OUTER_TWELFTHS_FORMAT.into();
        f.reference_policy_sha256 =
            digest(crate::cell_current::acceptance_reference::OUTER_TWELFTHS_POLICY_BYTES)
                .as_str()
                .into();
        f.prediction_index_sha256 = OUTER_TWELFTHS_PREDICTION_INDEX.into();
        f.resource_policy_sha256 = digest(OUTER_TWELFTHS_RESOURCES).as_str().into();
        f.deck_index_sha256 = OUTER_TWELFTHS_DECK_INDEX.into();
        f.storage_estimate_bytes = OUTER_TWELFTHS_STORAGE_ESTIMATE;
        f.required_free_bytes = OUTER_TWELFTHS_REQUIRED_FREE;
        f.held_out_set = Some(OUTER_TWELFTHS_SET.into());
        f.held_out_coordinates_sha256 = Some(
            crate::cell_current::acceptance_reference::OUTER_TWELFTHS_COORDINATES_SHA256.into(),
        );
        (inputs, f)
    }

    pub(in crate::cell_current::native_acceptance) fn uneven_fixture() -> (InputManifest, Fields) {
        uneven_route_fixture(&UNEVEN_ROUTE)
    }

    fn uneven_route_fixture(route: &UnevenRoute) -> (InputManifest, Fields) {
        let (_, mut f) = full54_fixture();
        let manifest: &[u8] = if route.is_refined() {
            include_bytes!(
                "../../../fixtures/cell-current/input-manifest-r2-calibration-uneven-refined.json"
            )
        } else {
            include_bytes!(
                "../../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
            )
        };
        let inputs = crate::cell_current::parse_inputs(manifest)
            .unwrap()
            .with_held_out_set(route.set)
            .unwrap();
        f.format = route.format.into();
        f.attempt_label = "acceptance-software-test-only-uneven".into();
        f.input_manifest_sha256 = inputs.original_bytes_sha256().as_str().into();
        f.calibration_profile_sha256 = digest(route.calibration_policy).as_str().into();
        f.reference_policy_sha256 = digest(route.policy()).as_str().into();
        f.candidate_sha256 = route.candidate.into();
        f.calibration_archive_seal_sha256 = UNEVEN_CALIBRATION_SUMMARY.into();
        f.calibration_summary_sha256 = route.assembly_summary.into();
        f.prediction_index_sha256 = route.prediction_index.into();
        f.resource_policy_sha256 = digest(route.resources).as_str().into();
        f.deck_index_sha256 = route.deck_index.into();
        f.native_tool_sha256 = inputs.ngspice().executable_sha256().as_str().into();
        f.retry_resume_and_aliases = UNEVEN_RETRIES.into();
        f.storage_estimate_bytes = route.storage_estimate;
        f.required_free_bytes = route.required_free;
        f.held_out_set = Some(route.set_name.into());
        f.held_out_coordinates_sha256 = Some(route.coordinates_sha256.into());
        f.conditions = events::cases(&inputs, CaseKind::HeldOut)
            .unwrap()
            .iter()
            .map(Condition::from)
            .collect();
        (inputs, f)
    }

    /// The refined drawn set's contract binds the refined inputs, calibration,
    /// model and set, refuses every earlier uneven run's label and every other
    /// route's identities, and cannot run on the factor-2 grid's inputs.
    #[test]
    fn refined_contract_binds_its_grid_model_and_set_and_never_an_earlier_run() {
        let (inputs, fields) = uneven_route_fixture(&REFINED_ROUTE);
        assert_ne!(REFINED_ROUTE.prediction_index, "0".repeat(64));
        assert_ne!(REFINED_ROUTE.deck_index, "0".repeat(64));
        assert_eq!(
            REFINED_ROUTE.required_free,
            REFINED_ROUTE.storage_estimate + 8 * 1024 * 1024 * 1024
        );
        let resources: serde_json::Value = serde_json::from_slice(REFINED_ROUTE.resources).unwrap();
        assert_eq!(resources["held_out_set"], REFINED_ROUTE.set_name);
        assert_eq!(
            resources["storage_estimate_bytes"],
            REFINED_ROUTE.storage_estimate
        );
        assert_eq!(
            resources["required_free_bytes"],
            REFINED_ROUTE.required_free
        );
        let mib = 1024_u64 * 1024;
        let predictions = resources["planning_saved_prediction_bytes"]
            .as_u64()
            .unwrap();
        assert_eq!(
            REFINED_ROUTE.storage_estimate,
            3168 * (28_547_354 + 4 * mib) + 4096 * mib + predictions + 256 * mib
        );
        let bytes = serde_json::to_vec(&fields).unwrap();
        assert_eq!(
            Contract::declared_set(&bytes).unwrap(),
            HeldOutSet::RefinedDrawn
        );
        let contract = Contract::parse_candidate54(&bytes, &inputs).unwrap();
        assert_eq!(contract.uneven_route(), Some(&REFINED_ROUTE));
        assert!(contract.is_uneven() && !contract.is_outer_twelfths());
        let reject = |change: &dyn Fn(&mut Fields)| {
            let mut changed = fields.clone();
            change(&mut changed);
            assert!(
                Contract::parse_candidate54(&serde_json::to_vec(&changed).unwrap(), &inputs)
                    .is_err()
            );
        };
        reject(&|f| f.attempt_label = UNEVEN_CONSUMED_ATTEMPT.into());
        reject(&|f| f.attempt_label = UNEVEN_LOWER_CONSUMED_ATTEMPT.into());
        reject(&|f| f.attempt_label = super::super::recovery::OUTER_ATTEMPT.into());
        reject(&|f| f.candidate_sha256 = UNEVEN_LOWER_ROUTE.candidate.into());
        reject(&|f| f.calibration_summary_sha256 = UNEVEN_LOWER_ROUTE.assembly_summary.into());
        reject(&|f| {
            f.calibration_profile_sha256 = digest(UNEVEN_LOWER_ROUTE.calibration_policy)
                .as_str()
                .into();
        });
        reject(&|f| {
            f.reference_policy_sha256 = digest(UNEVEN_LOWER_ROUTE.policy()).as_str().into();
        });
        reject(&|f| f.resource_policy_sha256 = digest(UNEVEN_LOWER_RESOURCES).as_str().into());
        reject(&|f| {
            f.held_out_coordinates_sha256 = Some(UNEVEN_LOWER_ROUTE.coordinates_sha256.into())
        });
        reject(&|f| f.held_out_set = Some(UNEVEN_LOWER_ROUTE.set_name.into()));
        reject(&|f| f.required_free_bytes = REFINED_REQUIRED_FREE - 1);
        reject(&|f| f.prediction_index_sha256 = UNEVEN_LOWER_PREDICTION_INDEX.into());
        reject(&|f| f.deck_index_sha256 = UNEVEN_LOWER_DECK_INDEX.into());
        reject(&|f| f.format = UNEVEN_LOWER_FORMAT.into());
        // The fresh set's contract cannot run on these inputs, nor this one on its.
        let (lower_inputs, lower) = uneven_route_fixture(&UNEVEN_LOWER_ROUTE);
        assert!(
            Contract::parse_candidate54(&serde_json::to_vec(&lower).unwrap(), &inputs).is_err()
        );
        assert!(Contract::parse_candidate54(&bytes, &lower_inputs).is_err());
    }

    #[test]
    fn lower_cells_contract_binds_its_own_set_and_never_the_consumed_run() {
        let (inputs, fields) = uneven_route_fixture(&UNEVEN_LOWER_ROUTE);
        assert_ne!(UNEVEN_LOWER_ROUTE.prediction_index, "0".repeat(64));
        assert_ne!(UNEVEN_LOWER_ROUTE.deck_index, "0".repeat(64));
        assert_eq!(
            UNEVEN_LOWER_ROUTE.required_free,
            UNEVEN_LOWER_ROUTE.storage_estimate + 8 * 1024 * 1024 * 1024
        );
        let resources: serde_json::Value =
            serde_json::from_slice(UNEVEN_LOWER_ROUTE.resources).unwrap();
        assert_eq!(resources["held_out_set"], UNEVEN_LOWER_ROUTE.set_name);
        assert_eq!(
            resources["storage_estimate_bytes"],
            UNEVEN_LOWER_ROUTE.storage_estimate
        );
        assert_eq!(
            resources["required_free_bytes"],
            UNEVEN_LOWER_ROUTE.required_free
        );
        let bytes = serde_json::to_vec(&fields).unwrap();
        assert_eq!(
            Contract::declared_set(&bytes).unwrap(),
            HeldOutSet::UnevenLowerCellCentres
        );
        let contract = Contract::parse_candidate54(&bytes, &inputs).unwrap();
        assert_eq!(contract.uneven_route(), Some(&UNEVEN_LOWER_ROUTE));
        assert!(contract.is_uneven() && !contract.is_outer_twelfths());
        let reject = |change: &dyn Fn(&mut Fields)| {
            let mut changed = fields.clone();
            change(&mut changed);
            assert!(
                Contract::parse_candidate54(&serde_json::to_vec(&changed).unwrap(), &inputs)
                    .is_err()
            );
        };
        reject(&|f| f.attempt_label = UNEVEN_CONSUMED_ATTEMPT.into());
        reject(&|f| f.attempt_label = super::super::recovery::OUTER_ATTEMPT.into());
        reject(&|f| f.prediction_index_sha256 = UNEVEN_PREDICTION_INDEX.into());
        reject(&|f| f.deck_index_sha256 = UNEVEN_DECK_INDEX.into());
        reject(&|f| {
            f.reference_policy_sha256 = digest(UNEVEN_ROUTE.policy()).as_str().into();
        });
        reject(&|f| f.resource_policy_sha256 = digest(UNEVEN_RESOURCES).as_str().into());
        reject(&|f| f.held_out_coordinates_sha256 = Some(UNEVEN_ROUTE.coordinates_sha256.into()));
        reject(&|f| f.held_out_set = Some(UNEVEN_SET.into()));
        // The consumed set's contract cannot run on these inputs.
        let (_, earlier) = uneven_fixture();
        assert!(
            Contract::parse_candidate54(&serde_json::to_vec(&earlier).unwrap(), &inputs).is_err()
        );
    }

    #[test]
    fn uneven_contract_binds_its_inputs_set_resources_and_fresh_label() {
        let (inputs, fields) = uneven_fixture();
        let bytes = serde_json::to_vec(&fields).unwrap();
        assert_eq!(
            Contract::declared_set(&bytes).unwrap(),
            HeldOutSet::UnevenCellCentres
        );
        let contract = Contract::parse_candidate54(&bytes, &inputs).unwrap();
        assert!(contract.is_uneven() && !contract.is_outer_twelfths() && !contract.is_recovery());
        // Never as another kind, on other inputs or without its set.
        let (fresh_inputs, _) = outer_twelfths_fixture();
        let (quarter_inputs, _) = full54_fixture();
        for other in [&fresh_inputs, &quarter_inputs] {
            assert!(Contract::parse_candidate54(&bytes, other).is_err());
        }
        assert!(Contract::parse_outer_twelfths(&bytes, &inputs).is_err());
        assert!(Contract::parse_full54(&bytes, &inputs).is_err());
        let plain = crate::cell_current::parse_inputs(include_bytes!(
            "../../../fixtures/cell-current/input-manifest-r2-calibration-uneven-grid.json"
        ))
        .unwrap();
        assert!(Contract::parse_candidate54(&bytes, &plain).is_err());
        // The other contracts never parse on the uneven inputs.
        let (_, quarter) = full54_fixture();
        let (_, fresh) = outer_twelfths_fixture();
        for other in [quarter, fresh] {
            let other = serde_json::to_vec(&other).unwrap();
            assert!(Contract::parse_candidate54(&other, &inputs).is_err());
        }
        // Every binding is closed.
        let changes: Vec<Box<dyn Fn(&mut Fields)>> = vec![
            Box::new(|f| f.reference_policy_sha256 = "1".repeat(64)),
            Box::new(|f| f.calibration_profile_sha256 = "1".repeat(64)),
            Box::new(|f| f.candidate_sha256 = "1".repeat(64)),
            Box::new(|f| f.calibration_archive_seal_sha256 = "1".repeat(64)),
            Box::new(|f| f.calibration_summary_sha256 = "1".repeat(64)),
            Box::new(|f| f.prediction_index_sha256 = "1".repeat(64)),
            Box::new(|f| {
                f.resource_policy_sha256 = digest(OUTER_TWELFTHS_RESOURCES).as_str().into()
            }),
            Box::new(|f| f.deck_index_sha256 = "1".repeat(64)),
            Box::new(|f| f.retry_resume_and_aliases = "forbidden".into()),
            Box::new(|f| f.required_free_bytes = UNEVEN_REQUIRED_FREE - 1),
            Box::new(|f| f.storage_estimate_bytes += 1),
            Box::new(|f| f.expected_fresh_calls = 3168),
            Box::new(|f| f.governing_records_sha256 = None),
            Box::new(|f| f.held_out_set = Some(OUTER_TWELFTHS_SET.into())),
            Box::new(|f| f.held_out_coordinates_sha256 = None),
            Box::new(|f| f.infrastructure_recovery_sha256 = Some("1".repeat(64))),
            Box::new(|f| f.conditions.swap(0, 1)),
            Box::new(|f| f.attempt_label = super::super::recovery::OUTER_ATTEMPT.into()),
            Box::new(|f| f.attempt_label = CONSUMED_LABELS[0].into()),
        ];
        for (i, change) in changes.iter().enumerate() {
            let mut changed = fields.clone();
            change(&mut changed);
            let changed = serde_json::to_vec(&changed).unwrap();
            assert!(
                Contract::parse_candidate54(&changed, &inputs).is_err(),
                "change {i}"
            );
        }
        let mut more = fields.clone();
        more.required_free_bytes += 1;
        assert!(Contract::parse_candidate54(&serde_json::to_vec(&more).unwrap(), &inputs).is_ok());
    }

    #[test]
    fn outer_twelfths_contract_binds_its_set_and_cannot_pass_as_another_kind() {
        let (fresh_inputs, fields) = outer_twelfths_fixture();
        let (quarter_inputs, quarter) = full54_fixture();
        let bytes = serde_json::to_vec(&fields).unwrap();
        let contract = Contract::parse_outer_twelfths(&bytes, &fresh_inputs).unwrap();
        assert!(contract.is_outer_twelfths() && !contract.is_recovery());
        assert!(Contract::parse_candidate54(&bytes, &fresh_inputs)
            .unwrap()
            .is_outer_twelfths());
        // Wrong inputs, wrong kind, or the quarter contract on fresh inputs.
        assert!(Contract::parse_outer_twelfths(&bytes, &quarter_inputs).is_err());
        assert!(Contract::parse_full54(&bytes, &fresh_inputs).is_err());
        assert!(Contract::parse_full54(&bytes, &quarter_inputs).is_err());
        assert!(Contract::parse(&bytes, &fresh_inputs).is_err());
        let quarter_bytes = serde_json::to_vec(&quarter).unwrap();
        assert!(Contract::parse_full54(&quarter_bytes, &quarter_inputs).is_ok());
        assert!(Contract::parse_full54(&quarter_bytes, &fresh_inputs).is_err());
        assert!(Contract::parse_outer_twelfths(&quarter_bytes, &fresh_inputs).is_err());
        assert!(
            !Contract::parse_candidate54(&quarter_bytes, &quarter_inputs)
                .unwrap()
                .is_outer_twelfths()
        );
        // The conditions are the fresh set's, in order.
        assert_eq!(
            contract.fields().conditions,
            events::cases(&fresh_inputs, CaseKind::HeldOut)
                .unwrap()
                .iter()
                .map(Condition::from)
                .collect::<Vec<_>>()
        );
        for (name, value) in [
            ("held_out_set", serde_json::Value::Null),
            (
                "held_out_coordinates_sha256",
                serde_json::json!("a".repeat(64)),
            ),
            (
                "prediction_index_sha256",
                serde_json::json!(FULL54_PREDICTION_INDEX),
            ),
            ("deck_index_sha256", serde_json::json!(FULL54_DECK_INDEX)),
            (
                "reference_policy_sha256",
                serde_json::json!(digest(
                    crate::cell_current::acceptance_reference::FULL54_POLICY_BYTES
                )
                .as_str()),
            ),
            (
                "resource_policy_sha256",
                serde_json::json!(digest(FULL54_RESOURCES).as_str()),
            ),
            (
                "storage_estimate_bytes",
                serde_json::json!(FULL54_STORAGE_ESTIMATE),
            ),
            ("required_free_bytes", serde_json::json!(REQUIRED_FREE)),
            ("governing_records_sha256", serde_json::Value::Null),
            (
                "infrastructure_recovery_sha256",
                serde_json::json!("a".repeat(64)),
            ),
        ] {
            let mut v = serde_json::to_value(&fields).unwrap();
            if value.is_null() {
                v.as_object_mut().unwrap().remove(name);
            } else {
                v[name] = value;
            }
            assert!(
                Contract::parse_outer_twelfths(&serde_json::to_vec(&v).unwrap(), &fresh_inputs)
                    .is_err(),
                "{name}"
            );
        }
        for label in CONSUMED_LABELS {
            let mut v = serde_json::to_value(&fields).unwrap();
            v["attempt_label"] = (*label).into();
            assert!(
                Contract::parse_outer_twelfths(&serde_json::to_vec(&v).unwrap(), &fresh_inputs)
                    .is_err(),
                "{label}"
            );
        }
        // Legacy contracts cannot acquire the set fields.
        let mut v = serde_json::to_value(&quarter).unwrap();
        v["held_out_set"] = OUTER_TWELFTHS_SET.into();
        assert!(Contract::parse_full54(&serde_json::to_vec(&v).unwrap(), &quarter_inputs).is_err());
    }

    #[test]
    fn outer_twelfths_resources_change_only_the_prediction_bytes_and_floor() {
        let r: serde_json::Value = serde_json::from_slice(OUTER_TWELFTHS_RESOURCES).unwrap();
        let old: serde_json::Value = serde_json::from_slice(FULL54_RESOURCES).unwrap();
        let mib = 1024_u64 * 1024;
        let estimate = 3024 * (22_085_114 + 4 * mib) + 4 * 1024 * mib + 129_475_876 + 4 * 64 * mib;
        assert_eq!(estimate, OUTER_TWELFTHS_STORAGE_ESTIMATE);
        assert_eq!(
            (estimate * 3).div_ceil(2) + FIXED_RESERVE,
            OUTER_TWELFTHS_REQUIRED_FREE
        );
        assert!(OUTER_TWELFTHS_REQUIRED_FREE > REQUIRED_FREE);
        assert_eq!(r["storage_estimate_bytes"].as_u64(), Some(estimate));
        assert_eq!(
            r["required_free_bytes"].as_u64(),
            Some(OUTER_TWELFTHS_REQUIRED_FREE)
        );
        assert_eq!(r["held_out_set"], OUTER_TWELFTHS_SET);
        for (key, value) in old.as_object().unwrap() {
            if ![
                "format",
                "planning_saved_prediction_bytes",
                "storage_estimate_bytes",
                "required_free_bytes",
            ]
            .contains(&key.as_str())
            {
                assert_eq!(&r[key], value, "resource field {key}");
            }
        }
    }

    #[test]
    fn full54_cannot_cross_bind_the_previous_candidate_or_decks() {
        let (inputs, fields) = full54_fixture();
        let bytes = serde_json::to_vec(&fields).unwrap();
        assert!(Contract::parse_full54(&bytes, &inputs).is_ok());
        assert!(Contract::parse(&bytes, &inputs).is_err());
        for name in [
            "candidate_sha256",
            "calibration_archive_seal_sha256",
            "calibration_summary_sha256",
            "prediction_index_sha256",
            "deck_index_sha256",
            "resource_policy_sha256",
        ] {
            let mut v = serde_json::to_value(&fields).unwrap();
            v[name] = serde_json::json!("a".repeat(64));
            assert!(
                Contract::parse_full54(&serde_json::to_vec(&v).unwrap(), &inputs).is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn validates_complete_data_without_issuing_any_approval_capability() {
        let (inputs, fields) = fixture();
        let bytes = serde_json::to_vec(&fields).unwrap();
        let c = Contract::parse(&bytes, &inputs).unwrap();
        assert_eq!(c.bytes(), bytes);
        assert_eq!(c.sha256(), &digest(&bytes));
        assert_eq!(c.fields().conditions.len(), 336);
    }

    #[test]
    fn refuses_subsets_duplicates_reordering_reuse_and_lowered_floor() {
        let (inputs, fields) = fixture();
        for action in 0..8 {
            let mut f = fields.clone();
            match action {
                0 => {
                    f.conditions.pop();
                }
                1 => {
                    f.conditions[1] = f.conditions[0].clone();
                }
                2 => {
                    f.conditions.swap(0, 1);
                }
                3 => f.retry_resume_and_aliases = "allowed".into(),
                4 => f.required_free_bytes -= 1,
                5 => f.candidate_sha256 = "a".repeat(64),
                6 => f.expected_fresh_calls = 3023,
                _ => f.metrics_policy_sha256 = "a".repeat(64),
            }
            assert!(
                Contract::parse(&serde_json::to_vec(&f).unwrap(), &inputs).is_err(),
                "mutation {action}"
            );
        }
    }

    #[test]
    fn refuses_unknown_fields_unbounded_input_and_unsafe_labels() {
        let (inputs, fields) = fixture();
        let mut v = serde_json::to_value(&fields).unwrap();
        v["approve"] = true.into();
        assert!(Contract::parse(&serde_json::to_vec(&v).unwrap(), &inputs).is_err());
        assert!(Contract::parse(&vec![b' '; 128 * 1024 + 1], &inputs).is_err());
        for label in [
            "acceptance-",
            "acceptance-../escape",
            "calibration-software-only",
            "/tmp/acceptance-test",
        ] {
            let mut f = fields.clone();
            f.attempt_label = label.into();
            assert!(Contract::parse(&serde_json::to_vec(&f).unwrap(), &inputs).is_err());
        }
    }

    #[test]
    fn resource_definition_accounts_for_every_retained_component_and_margin() {
        let r: serde_json::Value = serde_json::from_slice(RESOURCES).unwrap();
        let n = 3024_u64;
        let mib = 1024_u64 * 1024;
        let gib = 1024 * mib;
        let estimate = n * (22_085_114 + 4 * mib) + 4 * gib + 129_366_135 + 4 * 64 * mib;
        assert_eq!(estimate, STORAGE_ESTIMATE);
        assert_eq!((estimate * 3).div_ceil(2) + FIXED_RESERVE, REQUIRED_FREE);
        let worst = n * 37 * mib + 713 * mib + 256 + 4 * 64 * mib;
        assert_eq!(r["maximum_reserved_components_bytes"].as_u64(), Some(worst));
        assert!(worst + FIXED_RESERVE < REQUIRED_FREE);
        assert!(worst < 128 * gib);
        assert_eq!(r["storage_estimate_bytes"].as_u64(), Some(estimate));
        assert_eq!(r["required_free_bytes"].as_u64(), Some(REQUIRED_FREE));
    }
}
