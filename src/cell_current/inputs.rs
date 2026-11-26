// Purpose: Validates fixed cell-current inputs and fail-closed R3 admission prerequisites.

use super::events;
use super::types::{
    dto, ApprovedAdapterSha256, CalibrationGrid, CellMetadata, CompatibilitySetting,
    ContradictoryUpstreamResponseAction, ControlNumericalBudgets, Error, Event, EventGrid, EventId,
    EventNumericalBudgets, GitBlobOidSha1, GitFileMode, IncludeKind, IncludeRecipeEntry,
    InputManifest, InputSnapshot, IntegrationMethod, LicenseAssumption, LicenseAssumptionBasis,
    LicenseAssumptionScope, LoadRange, MetadataCoordinates, NativeInputRecipe,
    NativeModelSelectionKind, Ngspice, PhaseLimits, PreparationPolicy, ProceduralReview,
    ProceduralReviewerRole, Process, R2NativeToolIdentity, R2ReadinessLimitsV1,
    R2RuntimeInputIdentity, R3ReadinessFailureCode, R3RequirementsApproval,
    R3SpecificationIdentity, ReferenceProfile, RefinementLevel, RelativePath, Result,
    SettlingLimits, Sha256, SignalFloors, SlewRange, SlewThresholds, SourceEntry,
    StaticControlRecipe, StaticControlState, TraceLimits, TrackedFileIdentity, Units,
    UpstreamIssueStatus, Window, MAX_CELLS, MAX_COMPATIBILITY_SETTINGS, MAX_CURVE_POINTS,
    MAX_EVENTS, MAX_INCLUDE_DEPENDENCIES, MAX_INCLUDE_RECIPE, MAX_INPUT_BYTES, MAX_SOURCES,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256 as DigestSha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::{
    ffi::{CString, OsString},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
        io::{AsRawFd, FromRawFd},
        process::{CommandExt, ExitStatusExt},
    },
    process::{Command, Stdio},
};

const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MAX_PROFILE_BYTES: usize = 4 * 1024 * 1024;
/// The only accepted unmatched-jump alignment rule: pair a jump found at one
/// level with the other level's largest same-direction sample interval within
/// the existing jump time limit. See docs/development/unmatched-jump-alignment.md.
/// The only accepted wide-feature rule: a fast change wider than the jump
/// support keeps every raw sample and earns one timing landmark, timed at the
/// single input corner inside it or at its own midpoint.
pub(crate) const WIDE_FEATURE_ALIGNMENT: &str = "corner_or_midpoint_timing_landmark";
pub(crate) const UNMATCHED_JUMP_ALIGNMENT: &str =
    "largest_same_direction_interval_within_jump_time_limit";
const MAX_R3_REQUIREMENTS_APPROVAL_BYTES: usize = 64 * 1024;
const MAX_R3_GOVERNING_DOCUMENT_BYTES: usize = 1024 * 1024;
const MAX_R2_NATIVE_RECIPE_APPROVAL_BYTES: usize = 128 * 1024;
const MAX_R2_RUNTIME_INPUT_BYTES: usize = 64 * 1024;
const MAX_R3_GIT_POINTER_BYTES: usize = 4 * 1024;
#[cfg(unix)]
const MAX_R3_GIT_PACKED_REFS_BYTES: usize = 1024 * 1024;
#[cfg(unix)]
const MAX_R3_GIT_HISTORY_METADATA_DETAIL_BYTES: usize = 512;
#[cfg(unix)]
const R3_GIT_DISPATCHER_PATH: &str = "/usr/bin/git";
#[cfg(unix)]
const R3_GIT_DISPATCHER_MODE: u32 = 33_261;
#[cfg(unix)]
const R3_GIT_DISPATCHER_BYTE_LEN: u64 = 118_928;
#[cfg(unix)]
const R3_GIT_DISPATCHER_SHA256: &str =
    "179301dcb41ea78accc3fa0048a7e6f6710d891945a751a34addd622020c1818";
#[cfg(unix)]
const R3_GIT_DIRECT_EXECUTOR_PATH: &str = "/Applications/Xcode.app/Contents/Developer/usr/bin/git";
#[cfg(unix)]
const R3_GIT_DIRECT_EXECUTOR_MODE: u32 = 33_261;
#[cfg(unix)]
const R3_GIT_DIRECT_EXECUTOR_BYTE_LEN: u64 = 3_704_880;
#[cfg(unix)]
const R3_GIT_DIRECT_EXECUTOR_SHA256: &str =
    "10f9c1df894525ae4c7454258febab6d3d25071062b42cb48dbb1842cdffd2a9";
#[cfg(unix)]
const R3_GIT_INVOCATION_COUNT: usize = 13;
#[cfg(unix)]
const R3_GIT_STDERR_CAP_BYTES: usize = 4 * 1024;
#[cfg(unix)]
const R3_GIT_TOOL_STREAM_BUFFER_BYTES: usize = 64 * 1024;
#[cfg(unix)]
const R3_GIT_PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(5);
#[cfg(unix)]
const R3_GIT_READER_GRACE: Duration = Duration::from_millis(250);
#[cfg(unix)]
const R3_GIT_TERM_GRACE: Duration = Duration::from_secs(2);
#[cfg(unix)]
const R3_GIT_POST_KILL_REAP: Duration = Duration::from_secs(10);
#[cfg(unix)]
const R3_GIT_SCRATCH_PARENT_RELATIVE_PATH: &str = "scratch/cell-current";
#[cfg(unix)]
const R3_GIT_HOOKS_ROOT_LEAF: &str = "readiness-2-git-hooks";
#[cfg(unix)]
const R3_GIT_ENVIRONMENT_ROOT_LEAF: &str = "readiness-2-git-environment";
#[cfg(unix)]
const R3_GIT_HOME_LEAF: &str = "home";
#[cfg(unix)]
const R3_GIT_XDG_CONFIG_HOME_LEAF: &str = "xdg-config-home";
#[cfg(unix)]
const R3_GIT_GLOBAL_CONFIG_LEAF: &str = "gitconfig";
#[cfg(unix)]
const MAX_R3_GIT_TEMPORARY_ROOT_DETAIL_BYTES: usize = 512;
#[cfg(unix)]
const MAX_R3_GIT_TEMPORARY_ROOT_SECONDARY_CLEANUP_FAILURES: usize = 4;
const SNAPSHOT_DIRECTORY: &str = ".powerscope-cell-current-inputs";
const R3_REQUIREMENTS_APPROVAL_PATH: &str =
    "fixtures/cell-current/native-readiness-r3-approval.json";
const R3_REQUIREMENTS_SPECIFICATION_PATH: &str =
    "docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md";
const R3_REQUIREMENTS_SPECIFICATION_SHA256: &str =
    "e65f7ceb3ec2a77d7dad610a961d129c393b97111411a296260768d714567691";
const R3_REQUIREMENTS_SPECIFICATION_BYTE_LEN: u64 = 299_143;
const R2_NATIVE_RECIPE_SPECIFICATION_PATH: &str =
    "docs/superpowers/specs/2026-08-29-cell-current-native-recipe.md";
const R2_NATIVE_RECIPE_SPECIFICATION_GIT_BLOB_OID_SHA1: &str =
    "b2a95ee0c9e0c9edc7d1f6eace3295d91cecc7ac";
const R2_NATIVE_RECIPE_SPECIFICATION_SHA256: &str =
    "78440f85e979c690bb2f35cd0782546f5a21e77ffd412e9f107fafcec5d5456a";
const R2_NATIVE_RECIPE_SPECIFICATION_BYTE_LEN: u64 = 24_427;
const R2_NATIVE_RECIPE_APPROVAL_PATH: &str =
    "docs/benchmarks/results/2026-08-29-cell-current-native-recipe-approval.md";
const R2_NATIVE_RECIPE_APPROVAL_GIT_BLOB_OID_SHA1: &str =
    "a0f661823dfe6cc2e7611dea75da59e9c04f4d05";
const R2_NATIVE_RECIPE_APPROVAL_SHA256: &str =
    "46775f67adde07e350887f7b11e9e042f323d8d5cb185cc8fe578b0ce5f87ebd";
const R2_NATIVE_RECIPE_APPROVAL_BYTE_LEN: u64 = 1_956;
const R2_INPUT_MANIFEST_PATH: &str = "fixtures/cell-current/input-manifest-r2.json";
const R2_INPUT_MANIFEST_GIT_BLOB_OID_SHA1: &str = "48980e190beb8c041b9d724f661c5f5f168e1a6b";
const R2_INPUT_MANIFEST_SHA256: &str =
    "7fe7d6a8f9a9e8bb0dc967eb758fb16f7114daf50695f1c7e78454fb64866a7f";
const R2_INPUT_MANIFEST_BYTE_LEN: u64 = 62_599;
const R2_REFERENCE_PROFILE_PATH: &str =
    "fixtures/cell-current/reference-profile-r2-provisional.json";
const R2_REFERENCE_PROFILE_GIT_BLOB_OID_SHA1: &str = "42ef0295f005e5b5e1a7f2ec70bc9c22dbf0c242";
const R2_REFERENCE_PROFILE_SHA256: &str =
    "78c0e039c779a84d83f6b451d674895260007896489d241d12aa2b0d488aee88";
const R2_REFERENCE_PROFILE_BYTE_LEN: u64 = 33_281;
const R3_REQUIREMENTS_RECORD_TYPE: &str = "powerscope.cell_current.r3.requirements_approval";
const R3_REQUIREMENTS_APPROVAL_KIND: &str = "procedural_requirements_review_v1";
const R3_REQUIREMENTS_SCOPE: &str = "readiness_2_only";
const R3_REQUIREMENTS_VERDICT: &str = "approve_r3_requirements";
const R3_NATIVE_TOOL_PATH: &str = "/opt/homebrew/bin/ngspice";
const R3_NATIVE_TOOL_ARGV: [&str; 6] = [
    "/opt/homebrew/bin/ngspice",
    "-n",
    "-D",
    "ngbehavior=hsa",
    "-b",
    "deck.cir",
];
const R3_NATIVE_TOOL_LAUNCHER_PAYLOAD: &[u8] = b"../Cellar/ngspice/47/bin/ngspice";
const R3_NATIVE_TOOL_TARGET_PATH: &str = "/opt/homebrew/Cellar/ngspice/47/bin/ngspice";
const R3_NATIVE_TOOL_TARGET_PERMISSION_BITS: u32 = 0o555;
const R3_NATIVE_TOOL_TARGET_BYTE_LEN: u64 = 5_045_168;
const R3_NATIVE_TOOL_STREAM_BUFFER_BYTES: usize = 64 * 1024;
const R3_RELEASE_EXECUTABLE_RELATIVE_PATH: &str = "target/release/cell_current";
const R3_RELEASE_EXECUTABLE_FILE_MODE: u32 = 33_261;
const R3_RELEASE_EXECUTABLE_MAX_BYTES: u64 = 64 * 1024 * 1024;
#[cfg(test)]
const R3_RELEASE_EXECUTABLE_STREAM_BUFFER_BYTES: usize = 64 * 1024;
const R3_AUDITED_SOURCE_ORIGIN_ROOT_RELATIVE_PATH_LITERAL: &str =
    ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate/";
const R3_AUDITED_SOURCE_ORIGIN_ROOT_RELATIVE_PATH: &str =
    ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate";
const R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH_LITERAL: &str =
    ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate-r3/";
const R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH: &str =
    ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate-r3";
const R3_PROVISIONED_SOURCE_ROOT_ENTRY_COUNT: usize = 12;
const R3_PROVISIONED_SOURCE_ROOT_TOTAL_BYTE_LEN: u64 = 15_390_653;
const R3_PROVISIONED_SOURCE_ROOT_CONTENT_SHA256: &str =
    "190754a95f54c3089de2e4ee48fff5d90f1c10f32498b2f7c5e20ac7892c9c6a";
const R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE: &str = "provisioned_complete";
// This preparation-only record is deliberately beside, never inside, the
// candidate tree whose contents it binds.  Later admission/journal work owns
// any public representation; this private file exists only for the reviewed
// one-time provision-and-reopen proof.
const R3_NATIVE_SOURCE_PROVISIONING_BINDING_RELATIVE_PATH: &str =
    ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-provisioning-binding-r3.json";
const R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES: usize = 2 * 1024;
const R3_NATIVE_SOURCE_SNAPSHOT_ROOT_RELATIVE_PATH_LITERAL: &str =
    "scratch/cell-current/readiness-2-source-snapshot/";
const R3_NATIVE_SOURCE_SNAPSHOT_ROOT_RELATIVE_PATH: &str =
    "scratch/cell-current/readiness-2-source-snapshot";
const R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE: &str = "complete";
const R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME: &str = "removed_and_rechecked_absent";
#[cfg(unix)]
const R3_NATIVE_SOURCE_PROVISIONING_G_INTEGRATION_REFUSAL: &str =
    "R3_NATIVE_SOURCE_PROVISIONING_G_INTEGRATION_UNAVAILABLE";
const R3_PROVISIONED_SOURCE_ROOT_DIGEST_DOMAIN: &[u8] =
    b"powerscope.cell_current.r3.native_source_candidate_root.v1\0";
const R3_PROVISIONED_SOURCE_STREAM_BUFFER_BYTES: usize = 64 * 1024;
/// `RelativePath` limits the complete portable source path to 240 bytes, so
/// a single source-tree component may never be longer than this fixed bound.
const R3_PROVISIONED_SOURCE_MAX_COMPONENT_BYTES: usize = 240;
const R3_PROVISIONED_SOURCE_ROWS: [(&str, u64, &str); R3_PROVISIONED_SOURCE_ROOT_ENTRY_COUNT] = [
    (
        "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
        813,
        "1099e3641c46d241852db47974540b3ad161e20e01b74f2fd5cc152627011909",
    ),
    (
        "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
        953,
        "1e2261e7a2f4e20b2ecbde8d1f16fe2071281487a83aa03846bb9f68b61ad30d",
    ),
    (
        "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
        1_719,
        "269a52c37a62358e0cb9f4bf38a8d93896621c70fbe2615b39ba05afdffb97ea",
    ),
    (
        "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
        3_504,
        "9b06a4257c1be90d1b1722511b7017bef75f6c70f35c876cf0857fb62968f9bb",
    ),
    (
        "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
        3_421,
        "e758b3843d313bd4e8c2584fe583f9fc679541d84f5b3e2110a377da1d384c5f",
    ),
    (
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice",
        962,
        "24a3b29d7d7f26f99098811c31eb5497950a3aed520ab83768a96f35467fe818",
    ),
    (
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice",
        66_384,
        "0c03b2e5727c414942f1d2b27e19a68724fb84be90b2c73b361ad41779311130",
    ),
    (
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice",
        1_109_307,
        "3d706d50cf2e57175aea78bcf27e4ee07d9f750b154a4b06e6090531364a831b",
    ),
    (
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice",
        1_039,
        "05e258ab6724c8276cc058f6dba732e8024c5f0bb79ff3131ca219143491d631",
    ),
    (
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice",
        88_134,
        "69401f9b657f9ebb20d201d39e3fbf36b68628307d6fa982168fa51db3e77b03",
    ),
    (
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice",
        1_314_282,
        "f575eef5caea7f9638fa7e1b0078aedcf6d8513f5499b5bb79399186557881f2",
    ),
    (
        "orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib",
        12_800_135,
        "ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9",
    ),
];
const R3_PROCEDURAL_REVIEWS: [(&str, u64, &str); 3] = [
    (
        "claude_opus",
        2_493,
        "0cac7e5c535a6b77479ebeeb92f881ba476fdac98174edd9ba6e3b26da1179e4",
    ),
    (
        "codex",
        731,
        "5ff9f590f17c296f82c3ebe5ebc995c7ca1b82d415b09fa072d635f3b46440ac",
    ),
    (
        "gpt_5_6_sol",
        1_022,
        "4ad5683a067bcbd0575d29ac2da42fc270e24d5a5ea94a426f6a7e9be7a55200",
    ),
];
const APPROVED_R2_DESIGN_SHA256: &str =
    "7a076f803336e6d83fc5b029a0f49badce047ba5c65aba5c5b27d2790703749a";
const R2_ORFS_LIBERTY_PATH: &str =
    "orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib";
const R2_ORFS_LIBERTY_SHA256: &str =
    "ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9";
const R2_ORFS_COMMIT: &str = "b5dceb3c08fd30c9a1c5c0587bc6a57e0392080a";
const R2_DISPLAY_LICENSE_ASSUMPTION: &str = "Apache-2.0 — user-assumed; upstream unconfirmed";
const R2_CURRENT_UPSTREAM_LIB_SHA256: &str =
    "8e78e14442062dba34d414fca6490b2f6b96038d4510d1438ca44fee31487135";
const R2_UPSTREAM_REDIRECT_COMMENT_URL: &str =
    "https://github.com/google/skywater-pdk/issues/449#issuecomment-5465685522";
const R2_UPSTREAM_ISSUE_URL: &str =
    "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5";
const R2_NGSPICE_EXECUTABLE_SHA256: &str =
    "5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511";
const R2_NGSPICE_VERSION: &str = "47";
const R2_NGSPICE_BUILD: &str = "KLU CIDER-1.b1 XSPICE";
const R2_SOURCE_IDENTITIES: [(&str, &str, &str); 12] = [
    (
        "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
        "1099e3641c46d241852db47974540b3ad161e20e01b74f2fd5cc152627011909",
        "cda3df2a40a56fbc51a320205445be338492363e",
    ),
    (
        "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
        "1e2261e7a2f4e20b2ecbde8d1f16fe2071281487a83aa03846bb9f68b61ad30d",
        "cda3df2a40a56fbc51a320205445be338492363e",
    ),
    (
        "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
        "269a52c37a62358e0cb9f4bf38a8d93896621c70fbe2615b39ba05afdffb97ea",
        "cda3df2a40a56fbc51a320205445be338492363e",
    ),
    (
        "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
        "9b06a4257c1be90d1b1722511b7017bef75f6c70f35c876cf0857fb62968f9bb",
        "cda3df2a40a56fbc51a320205445be338492363e",
    ),
    (
        "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
        "e758b3843d313bd4e8c2584fe583f9fc679541d84f5b3e2110a377da1d384c5f",
        "cda3df2a40a56fbc51a320205445be338492363e",
    ),
    (
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice",
        "24a3b29d7d7f26f99098811c31eb5497950a3aed520ab83768a96f35467fe818",
        "bb8c710ff202ac6324861b4c1c1e978bbca38d2d",
    ),
    (
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice",
        "0c03b2e5727c414942f1d2b27e19a68724fb84be90b2c73b361ad41779311130",
        "bb8c710ff202ac6324861b4c1c1e978bbca38d2d",
    ),
    (
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice",
        "3d706d50cf2e57175aea78bcf27e4ee07d9f750b154a4b06e6090531364a831b",
        "bb8c710ff202ac6324861b4c1c1e978bbca38d2d",
    ),
    (
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice",
        "05e258ab6724c8276cc058f6dba732e8024c5f0bb79ff3131ca219143491d631",
        "bb8c710ff202ac6324861b4c1c1e978bbca38d2d",
    ),
    (
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice",
        "69401f9b657f9ebb20d201d39e3fbf36b68628307d6fa982168fa51db3e77b03",
        "bb8c710ff202ac6324861b4c1c1e978bbca38d2d",
    ),
    (
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice",
        "f575eef5caea7f9638fa7e1b0078aedcf6d8513f5499b5bb79399186557881f2",
        "bb8c710ff202ac6324861b4c1c1e978bbca38d2d",
    ),
    (R2_ORFS_LIBERTY_PATH, R2_ORFS_LIBERTY_SHA256, R2_ORFS_COMMIT),
];
const R2_INCLUDE_ORDER: [&str; 9] = [
    "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice",
    "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice",
    "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice",
    "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice",
    "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
    "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
    "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
    "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
    "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
];
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn parse_inputs(bytes: &[u8]) -> Result<InputManifest> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Error::input("input manifest exceeds the byte bound"));
    }
    let original_bytes_sha256 = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "original manifest bytes sha256",
    )?;
    let text = std::str::from_utf8(bytes)
        .map_err(|error| Error::input(format!("input manifest is not UTF-8: {error}")))?;
    let dto: dto::InputManifestDto = serde_json::from_str(text)
        .map_err(|error| Error::input(format!("input manifest JSON is invalid: {error}")))?;
    validate_manifest(dto, original_bytes_sha256).map_err(as_input_error)
}

pub fn parse_profile(bytes: &[u8], inputs: &InputManifest) -> Result<ReferenceProfile> {
    // The approved intermediate proposal preserves its indented JSON bytes.
    // Allow only its exact length/hash above the ordinary bound, before decoding.
    let approved_large_length =
        bytes.len() == super::full51_precision::RELATIVE_THREE_QUARTER_PROFILE_BYTES;
    if bytes.len() > MAX_PROFILE_BYTES && !approved_large_length {
        return Err(Error::input(
            "reference profile exceeds the byte bound before decoding",
        ));
    }
    let profile_sha256 = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(bytes)),
        "reference profile bytes sha256",
    )
    .map_err(profile_validation_error)?;
    if bytes.len() > MAX_PROFILE_BYTES
        && profile_sha256.as_str() != super::full51_precision::RELATIVE_THREE_QUARTER_PROFILE_SHA256
    {
        return Err(Error::input(
            "oversized reference profile differs from the exact approved diagnostic",
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|error| Error::input(format!("reference profile is not UTF-8: {error}")))?;
    let dto: ReferenceProfileDto = serde_json::from_str(text)
        .map_err(|error| Error::input(format!("reference profile JSON is invalid: {error}")))?;
    validate_profile(dto, inputs, profile_sha256)
}

fn profile_validation_error(error: Error) -> Error {
    match error {
        Error::Input(message) => Error::input(format!("reference profile {message}")),
        other => Error::input(format!("reference profile validation failed: {other}")),
    }
}

fn validate_profile(
    dto: ReferenceProfileDto,
    inputs: &InputManifest,
    profile_sha256: Sha256,
) -> Result<ReferenceProfile> {
    let diagnostic =
        profile_sha256.as_str() == super::process::LONG_PREPARATION_DIAGNOSTIC_PROFILE_SHA256;
    let recovery = super::recovery::RecoveryArm::from_profile_sha256(profile_sha256.as_str());
    let source_point_calibration =
        super::recovery::RecoveryArm::from_calibration_profile_sha256(profile_sha256.as_str());
    let five_case_probe = profile_sha256.as_str() == super::recovery::FIVE_CASE_PROFILE_SHA256;
    let full51_candidate = super::full51_precision::Arm::from_profile(profile_sha256.as_str())
        .filter(|arm| arm.is_candidate());
    if dto.bounded_recovery_arm.as_deref()
        != recovery
            .filter(|arm| !arm.source_point())
            .map(|arm| arm.name())
        || dto.source_point_recovery_arm.as_deref()
            != recovery
                .filter(|arm| arm.source_point())
                .map(|arm| arm.name())
        || dto.source_point_calibration_arm.as_deref()
            != source_point_calibration.map(|arm| arm.name())
        || dto.source_point_five_case_probe_arm.as_deref()
            != five_case_probe.then_some("mux-charge-quarter-clock-125fs")
        || dto.full51_precision_diagnostic_arm.as_deref() != full51_candidate.map(|arm| arm.name())
        || dto.calibration_truncation_recipe.as_deref()
            != match profile_sha256.as_str() {
                super::process::CALIBRATION_CLOCK_TRUNCATION_PROFILE_SHA256 => {
                    Some("clock-three-quarter-edf-half")
                }
                super::process::CALIBRATION_CLOCK_BALANCE_PROFILE_SHA256 => {
                    Some("clock-five-eighth-edf-half")
                }
                super::process::CALIBRATION_CLOCK_SELECTIVE_MIDPOINT_PROFILE_SHA256 => {
                    Some("clock-selective-midpoint-edf-half")
                }
                super::process::CALIBRATION_NAND_BASELINE_PROFILE_SHA256 => {
                    Some("nand-baseline-clock-selective-midpoint-edf-half")
                }
                _ => None,
            }
    {
        return Err(Error::input(
            "bounded recovery requires its exact approved diagnostic profile",
        ));
    }
    let switching_precision = profile_sha256.as_str()
        == super::process::CALIBRATION_LONG_PREPARATION_EDF_PRECISION_PROFILE_SHA256
        || source_point_calibration.is_some()
        || five_case_probe
        || full51_candidate.is_some();
    let long_calibration = recovery.is_some()
        || switching_precision
        || profile_sha256.as_str() == super::process::CALIBRATION_LONG_PREPARATION_PROFILE_SHA256;
    if dto.edf_switching_charge_tolerance_c
        != (switching_precision || recovery.is_some()).then_some(1e-20)
    {
        return Err(Error::input(
            "EDF switching precision requires its exact reviewed profile",
        ));
    }
    if dto.calibration_preparation.as_deref()
        != long_calibration.then_some("fixed_19ns_origin_10ns_guard")
    {
        return Err(Error::input(
            "calibration preparation requires its exact reviewed profile",
        ));
    }
    let policy_sha256 = if diagnostic || long_calibration {
        super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
    } else {
        profile_sha256.as_str()
    };

    let expected_corner_retention = matches!(
        policy_sha256,
        super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
    )
    .then_some("single_corner_overlap_keep_raw");
    if dto.finite_corner_retention.as_deref() != expected_corner_retention {
        return Err(Error::input(
            "finite corner retention requires its exact reviewed profile",
        ));
    }
    let expected_order = match policy_sha256 {
        super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 => Some(1),
        super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 => Some(2),
        _ => None,
    };
    let expected_damping = matches!(
        policy_sha256,
        super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
    )
    .then_some(0.495);
    if dto.trapezoidal_damping != expected_damping {
        return Err(Error::input(
            "trapezoidal damping requires its exact reviewed profile",
        ));
    }
    let expected_child_timeout = matches!(
        policy_sha256,
        super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
    )
    .then_some(120);
    let expected_alignment = matches!(
        policy_sha256,
        super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
    )
    .then(|| UNMATCHED_JUMP_ALIGNMENT.to_owned());
    let expected_wide = matches!(
        policy_sha256,
        super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
    )
    .then(|| WIDE_FEATURE_ALIGNMENT.to_owned());
    let expected_crossing = matches!(
        policy_sha256,
        super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
    )
    .then(|| "unique_half_amplitude_crossing".to_owned());
    let expected_subfeature = matches!(
        policy_sha256,
        super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
    )
    .then(|| {
        if matches!(
            policy_sha256,
            super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        ) {
            "isolated_crossing_then_mutual_nearest_turning_points"
        } else {
            "mutual_nearest_turning_points"
        }
        .to_owned()
    });
    if dto.raw_subfeature_timing != expected_subfeature {
        return Err(Error::input(
            "raw subfeature timing requires its exact reviewed profile",
        ));
    }
    if dto.raw_feature_timing != expected_crossing {
        return Err(Error::input(
            "raw feature timing requires its exact reviewed profile",
        ));
    }
    if dto.wide_feature_alignment != expected_wide {
        return Err(Error::input(
            "wide feature alignment requires its exact reviewed profile",
        ));
    }
    if dto.unmatched_jump_alignment != expected_alignment {
        return Err(Error::input(
            "unmatched jump alignment requires its exact reviewed profile",
        ));
    }
    if dto.calibration_child_timeout_s != expected_child_timeout {
        return Err(Error::input(
            "calibration child timeout requires its exact reviewed profile",
        ));
    }
    let expected_execution = matches!(
        policy_sha256,
        super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
    )
    .then_some(CalibrationExecutionDto {
        workers: 2,
        numerical_failures: "collect_all_conditions".into(),
        identical_deck_reuse: None,
    })
    .or_else(|| {
        matches!(
            policy_sha256,
            super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        )
        .then_some(CalibrationExecutionDto {
            workers: 4,
            numerical_failures: "collect_all_conditions".into(),
            identical_deck_reuse: Some("within_attempt".into()),
        })
    });
    if dto.calibration_execution != expected_execution {
        return Err(Error::input(
            "calibration execution requires its exact reviewed profile",
        ));
    }
    if dto.maximum_integration_order != expected_order {
        return Err(Error::input(
            "maximum integration order requires its exact reviewed profile",
        ));
    }
    let expected_encoding = matches!(
        policy_sha256,
        super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
    )
    .then_some("ngspice-real-f64-le");
    if dto.native_raw_encoding.as_deref() != expected_encoding {
        return Err(Error::input(
            "native raw encoding requires its exact reviewed profile",
        ));
    }
    let expected_representation = match policy_sha256 {
        super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
        | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256 => {
            Some("discontinuous-v10")
        }
        super::process::CALIBRATION_DISCONTINUOUS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_NEWTON_R2_PROFILE_SHA256 => {
            Some("discontinuous-v1")
        }
        super::process::CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256 => {
            Some("discontinuous-v2")
        }
        super::process::CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256 => {
            Some("discontinuous-v3")
        }
        super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256 => {
            Some("discontinuous-v4")
        }
        super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256 => {
            Some("discontinuous-v5")
        }
        super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256 => {
            Some("discontinuous-v6")
        }
        super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256 => {
            Some("discontinuous-v7")
        }
        super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256 => {
            Some("discontinuous-v8")
        }
        super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256 => {
            Some("discontinuous-v9")
        }
        _ => None,
    };
    if dto.current_representation.as_deref() != expected_representation {
        return Err(Error::input(
            "current representation requires its exact reviewed profile",
        ));
    }
    let expected_guard = matches!(
        policy_sha256,
        super::process::CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
            | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
            | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
    )
    .then_some(if diagnostic || long_calibration {
        1e-8
    } else {
        1e-9
    });
    if dto.preparation_guard_s != expected_guard {
        return Err(Error::input(
            "preparation guard requires its exact reviewed profile",
        ));
    }
    let expected_cell_policy = match policy_sha256 {
        super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256 => {
            Some("nand_klu_edf_charge2_v1")
        }
        super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e18_edf_charge2_v2")
        }
        super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_edf_charge2_v3")
        }
        super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_mux_charge8_edf_charge2_v4")
        }
        super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256 => {
            Some("nand_clkbuf_klu_charge4e20_mux_charge8_edf_charge2_v5")
        }
        super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge2_v6")
        }
        super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4_v7")
        }
        super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_eventcharge2_controlcharge4_v8")
        }
        super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard40fs_v9")
        }
        super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard62p5fs_v10")
        }
        super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge4e20_guard31p25fs_v11")
        }
        super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => {
            Some("nand_klu_charge4e20_clkbuf_sparse_charge4e20_voltagequarter_mux_charge8_edf_charge2e20_guard31p25fs_v12")
        }
        _ => None,
    };
    if dto.cell_numerical_policy.as_deref() != expected_cell_policy {
        return Err(Error::input(
            "cell numerical policy requires its exact reviewed profile",
        ));
    }
    let expected_charge = match policy_sha256 {
        super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 => Some([2.5e-22; 3]),
        super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => {
            Some([4e-22; 3])
        }
        super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256 => {
            Some([5e-22, 5e-22, 1.25e-22])
        }
        super::process::CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256 => {
            Some([1e-22, 5e-23, 2.5e-23])
        }
        super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
        | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
        | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
        | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 => Some([5e-22, 5e-22, 2.5e-22]),
        super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256 => {
            Some([6.25e-23; 3])
        }
        super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 => Some([5e-22; 3]),
        super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256 => {
            Some([1e-21, 5e-22, 2.5e-22])
        }
        _ => None,
    };
    if dto.charge_tolerances_c != expected_charge {
        return Err(Error::input(
            "charge tolerances require their exact reviewed profile",
        ));
    }
    let expected_breakpoint_guard = match policy_sha256 {
        super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 => Some(4e-14),
        super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
        | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => {
            Some(8e-14)
        }
        super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 => Some(1e-14),
        super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 => Some(2e-14),
        _ => None,
    };
    if dto.breakpoint_guard_s != expected_breakpoint_guard {
        return Err(Error::input(
            "breakpoint guard requires its exact reviewed profile",
        ));
    }
    let expected_iterations = if matches!(
        policy_sha256,
        super::process::CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
    ) {
        Some(1_000_000)
    } else if policy_sha256
        == super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
    {
        Some(200)
    } else if matches!(
        policy_sha256,
        super::process::CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
            | super::process::CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
    ) {
        Some(1000)
    } else {
        matches!(
            policy_sha256,
            super::process::CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                | super::process::CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | super::process::CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | super::process::CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | super::process::CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | super::process::CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | super::process::CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
        )
        .then_some(100)
    };
    if dto.transient_iteration_limit != expected_iterations {
        return Err(Error::input(
            "transient iteration limit requires its exact reviewed profile",
        ));
    }
    if dto.format_version != 1 {
        return Err(Error::input(format!(
            "reference profile format_version {} is unsupported",
            dto.format_version
        )));
    }
    let input_manifest_sha256 = Sha256::try_new(dto.input_manifest_sha256, "input_manifest_sha256")
        .map_err(profile_validation_error)?;
    if input_manifest_sha256 != *inputs.original_bytes_sha256() {
        return Err(Error::input(
            "reference profile input_manifest_sha256 does not match the original input manifest bytes",
        ));
    }
    if !dto.provisional {
        return Err(Error::input(
            "reference profile provisional must be true; it cannot self-authorize final testing",
        ));
    }
    if dto.event_grids.len() > MAX_EVENTS {
        return Err(Error::input(
            "reference profile event_grids exceed the event bound",
        ));
    }
    if dto.event_grids.len() != inputs.events().len() {
        return Err(Error::input(
            "reference profile event_grids must contain exactly the ordered input events",
        ));
    }
    let mut event_grids = Vec::with_capacity(dto.event_grids.len());
    for (index, grid) in dto.event_grids.into_iter().enumerate() {
        let event_id = EventId::try_new(grid.event_id).map_err(profile_validation_error)?;
        let expected_event_id = inputs.events()[index].id();
        if event_id != expected_event_id {
            return Err(Error::input(format!(
                "reference profile event_grids are not in canonical order at index {index}"
            )));
        }
        if grid.time_grid_s.len() < 2 || grid.time_grid_s.len() > MAX_CURVE_POINTS {
            return Err(Error::input(format!(
                "reference profile event {index} time_grid_s has an invalid bounded length"
            )));
        }
        let analysis_window =
            Window::try_new(grid.analysis_window.start_s, grid.analysis_window.end_s)
                .map_err(profile_validation_error)?;
        let preparation_settling_window = Window::try_new(
            grid.preparation_settling_window.start_s,
            grid.preparation_settling_window.end_s,
        )
        .map_err(profile_validation_error)?;
        event_grids.push(
            EventGrid::try_new(
                event_id,
                grid.nominal_event_origin_s,
                analysis_window,
                grid.preparation_settle_s,
                preparation_settling_window,
                grid.time_grid_s,
            )
            .map_err(profile_validation_error)?,
        );
    }

    if dto.levels.len() > 3 {
        return Err(Error::input(
            "reference profile levels exceed the three-level bound",
        ));
    }
    if dto.levels.len() != 3 {
        return Err(Error::input(
            "reference profile levels must contain exactly ordered levels 0, 1, and 2",
        ));
    }
    let mut levels = Vec::with_capacity(dto.levels.len());
    for (index, level) in dto.levels.into_iter().enumerate() {
        if level.level != index as u8 {
            return Err(Error::input(
                "reference profile levels must contain exactly ordered levels 0, 1, and 2",
            ));
        }
        levels.push(
            RefinementLevel::try_new(
                level.level,
                level.maximum_timestep_s,
                match level.integration_method {
                    ProfileIntegrationMethodDto::Trapezoidal => IntegrationMethod::Trapezoidal,
                    ProfileIntegrationMethodDto::Gear => IntegrationMethod::Gear,
                },
                level.relative_tolerance,
                level.absolute_tolerance_a,
                level.control_agreement_current_a,
                level.control_agreement_voltage_v,
            )
            .map_err(profile_validation_error)?,
        );
    }

    let initial_control_recipe = validate_control_recipe(
        dto.initial_control_recipe,
        StaticControlState::Initial,
        "initial_control_recipe",
    )?;
    let final_control_recipe = validate_control_recipe(
        dto.final_control_recipe,
        StaticControlState::Final,
        "final_control_recipe",
    )?;

    let settling_limits = SettlingLimits::try_new(
        dto.settling_limits.maximum_current_drift_a,
        dto.settling_limits.maximum_current_spread_a,
        dto.settling_limits.maximum_voltage_drift_v,
        dto.settling_limits.maximum_voltage_spread_v,
        dto.settling_limits.maximum_low_output_v,
        dto.settling_limits.minimum_high_output_v,
    )
    .map_err(profile_validation_error)?;
    let raw_byte_cap = usize::try_from(dto.trace_limits.raw_byte_cap).map_err(|_| {
        Error::input("reference profile trace_limits.raw_byte_cap does not fit usize")
    })?;
    let maximum_samples = usize::try_from(dto.trace_limits.maximum_samples).map_err(|_| {
        Error::input("reference profile trace_limits.maximum_samples does not fit usize")
    })?;
    let trace_limits =
        TraceLimits::try_new(raw_byte_cap, maximum_samples).map_err(profile_validation_error)?;
    let signal_floors = SignalFloors::try_new(
        dto.signal_floors.noise_voltage_v,
        dto.signal_floors.current_floor_a,
        dto.signal_floors.charge_floor_c,
    )
    .map_err(profile_validation_error)?;
    let event_numerical_budgets = EventNumericalBudgets::try_new(
        dto.event_numerical_budgets.maximum_current_difference_a,
        dto.event_numerical_budgets.integrated_current_difference_c,
        dto.event_numerical_budgets.total_energy_difference_j,
        dto.event_numerical_budgets.resampling_current_difference_a,
    )
    .map_err(profile_validation_error)?;
    let control_numerical_budgets = ControlNumericalBudgets::try_new(
        dto.control_numerical_budgets.max_current_difference_a,
        dto.control_numerical_budgets
            .integrated_current_difference_c,
        dto.control_numerical_budgets.total_energy_difference_j,
        dto.control_numerical_budgets.initial_endpoint_difference_a,
        dto.control_numerical_budgets.final_endpoint_difference_a,
    )
    .map_err(profile_validation_error)?;

    ReferenceProfile::try_new(
        inputs,
        profile_sha256,
        event_grids,
        levels,
        initial_control_recipe,
        final_control_recipe,
        settling_limits,
        trace_limits,
        signal_floors,
        event_numerical_budgets,
        control_numerical_budgets,
    )
    .map_err(profile_validation_error)
}

fn validate_control_recipe(
    dto: ProfileControlRecipeDto,
    expected_state: StaticControlState,
    field: &str,
) -> Result<StaticControlRecipe> {
    let state_matches = matches!(
        (expected_state, dto.state),
        (
            StaticControlState::Initial,
            ProfileStaticControlStateDto::Initial
        ) | (
            StaticControlState::Final,
            ProfileStaticControlStateDto::Final
        )
    );
    if !state_matches {
        return Err(Error::input(format!(
            "reference profile {field} has the wrong endpoint state"
        )));
    }
    let settling_window = Window::try_new(dto.settling_window.start_s, dto.settling_window.end_s)
        .map_err(profile_validation_error)?;
    StaticControlRecipe::try_new(expected_state, settling_window, dto.require_fixed_inputs)
        .map_err(profile_validation_error)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReferenceProfileDto {
    #[serde(default)]
    cell_numerical_policy: Option<String>,
    #[serde(default)]
    finite_corner_retention: Option<String>,
    #[serde(default)]
    trapezoidal_damping: Option<f64>,
    #[serde(default)]
    calibration_child_timeout_s: Option<u64>,
    #[serde(default)]
    unmatched_jump_alignment: Option<String>,
    #[serde(default)]
    wide_feature_alignment: Option<String>,
    #[serde(default)]
    raw_feature_timing: Option<String>,
    #[serde(default)]
    raw_subfeature_timing: Option<String>,
    #[serde(default)]
    maximum_integration_order: Option<i64>,
    #[serde(default)]
    calibration_execution: Option<CalibrationExecutionDto>,
    #[serde(default)]
    native_raw_encoding: Option<String>,
    format_version: u32,
    #[serde(default)]
    current_representation: Option<String>,
    #[serde(default)]
    preparation_guard_s: Option<f64>,
    #[serde(default)]
    calibration_preparation: Option<String>,
    #[serde(default)]
    edf_switching_charge_tolerance_c: Option<f64>,
    #[serde(default)]
    bounded_recovery_arm: Option<String>,
    #[serde(default)]
    source_point_recovery_arm: Option<String>,
    #[serde(default)]
    source_point_calibration_arm: Option<String>,
    #[serde(default)]
    source_point_five_case_probe_arm: Option<String>,
    #[serde(default)]
    full51_precision_diagnostic_arm: Option<String>,
    #[serde(default)]
    calibration_truncation_recipe: Option<String>,
    #[serde(default)]
    charge_tolerances_c: Option<[f64; 3]>,
    #[serde(default)]
    transient_iteration_limit: Option<i64>,
    #[serde(default)]
    breakpoint_guard_s: Option<f64>,
    input_manifest_sha256: String,
    event_grids: Vec<ProfileEventGridDto>,
    levels: Vec<ProfileRefinementLevelDto>,
    initial_control_recipe: ProfileControlRecipeDto,
    final_control_recipe: ProfileControlRecipeDto,
    settling_limits: ProfileSettlingLimitsDto,
    trace_limits: ProfileTraceLimitsDto,
    signal_floors: ProfileSignalFloorsDto,
    event_numerical_budgets: ProfileEventNumericalBudgetsDto,
    control_numerical_budgets: ProfileControlNumericalBudgetsDto,
    provisional: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileEventGridDto {
    event_id: u16,
    nominal_event_origin_s: f64,
    analysis_window: ProfileWindowDto,
    preparation_settle_s: f64,
    preparation_settling_window: ProfileWindowDto,
    time_grid_s: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileWindowDto {
    start_s: f64,
    end_s: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileRefinementLevelDto {
    level: u8,
    maximum_timestep_s: f64,
    integration_method: ProfileIntegrationMethodDto,
    relative_tolerance: f64,
    absolute_tolerance_a: f64,
    control_agreement_current_a: f64,
    control_agreement_voltage_v: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ProfileIntegrationMethodDto {
    Trapezoidal,
    Gear,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileControlRecipeDto {
    state: ProfileStaticControlStateDto,
    settling_window: ProfileWindowDto,
    require_fixed_inputs: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ProfileStaticControlStateDto {
    Initial,
    Final,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileSettlingLimitsDto {
    maximum_current_drift_a: f64,
    maximum_current_spread_a: f64,
    maximum_voltage_drift_v: f64,
    maximum_voltage_spread_v: f64,
    maximum_low_output_v: f64,
    minimum_high_output_v: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileTraceLimitsDto {
    raw_byte_cap: u64,
    maximum_samples: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileSignalFloorsDto {
    noise_voltage_v: f64,
    current_floor_a: f64,
    charge_floor_c: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileEventNumericalBudgetsDto {
    maximum_current_difference_a: f64,
    integrated_current_difference_c: f64,
    total_energy_difference_j: f64,
    resampling_current_difference_a: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileControlNumericalBudgetsDto {
    max_current_difference_a: f64,
    integrated_current_difference_c: f64,
    total_energy_difference_j: f64,
    initial_endpoint_difference_a: f64,
    final_endpoint_difference_a: f64,
}

/// The only externally stored approval object accepted by the R3 admission
/// path.  Field declaration order is the CanonicalJsonV1 order and is checked
/// against a byte-for-byte reserialization before any identity is trusted.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct R3RequirementsApprovalDto {
    format_version: u32,
    record_type: String,
    approval_kind: String,
    scope: String,
    r3_specification: R3FileIdentityDto,
    r2_native_recipe_specification: R3TrackedFileIdentityDto,
    r2_native_recipe_approval: R3TrackedFileIdentityDto,
    r2_input_manifest: R3RuntimeInputIdentityDto,
    r2_reference_profile: R3RuntimeInputIdentityDto,
    r2_native_tool: R3NativeToolIdentityDto,
    procedural_reviews: Vec<R3ProceduralReviewDto>,
    verdict: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct R3FileIdentityDto {
    relative_path: String,
    byte_len: u64,
    sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct R3TrackedFileIdentityDto {
    relative_path: String,
    git_blob_oid_sha1: String,
    file_mode: u32,
    byte_len: u64,
    sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct R3RuntimeInputIdentityDto {
    relative_path: String,
    git_blob_oid_sha1: String,
    file_mode: u32,
    byte_len: u64,
    sha256: String,
    format_version: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct R3NativeToolIdentityDto {
    absolute_path: String,
    executable_sha256: String,
    version: String,
    build: String,
    argv: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct R3ProceduralReviewDto {
    reviewer_role: String,
    artifact_byte_len: u64,
    artifact_sha256: String,
    verdict: String,
}

#[derive(Debug, Deserialize)]
struct R2RuntimeInputFormatVersionDto {
    format_version: u32,
}

/// A sealed, zero-sized capability for the fixed R3 filesystem loader.  Its
/// private field prevents sibling crate modules from assembling R3 approval
/// identities without first passing the canonical parser and descriptor checks
/// in this module.
pub(crate) struct R3ApprovalLoaderWitness {
    _private: (),
}

/// The fixed R3 native-tool binding.  The public approval record identifies
/// the launcher, its argv, and the resolved executable digest; this private
/// input-layer record adds the reviewed Homebrew launcher layout without
/// exposing either private path as a readiness interface.  The record's
/// version and build strings remain identity fields only: this descriptor-only
/// check neither executes ngspice nor proves later effective-runtime
/// diagnostics.
#[derive(Debug, Clone)]
struct R3NativeToolExpectation {
    launcher_absolute_path: PathBuf,
    launcher_payload: Vec<u8>,
    target_absolute_path: PathBuf,
    target_permission_bits: u32,
    target_byte_len: u64,
    target_sha256: Sha256,
}

impl R3NativeToolExpectation {
    fn from_approval(approval: &R3RequirementsApproval) -> Result<Self> {
        let native_tool = approval.r2_native_tool();
        if native_tool.absolute_path() != R3_NATIVE_TOOL_PATH
            || native_tool.executable_sha256().as_str() != R2_NGSPICE_EXECUTABLE_SHA256
            || native_tool.version() != R2_NGSPICE_VERSION
            || native_tool.build() != R2_NGSPICE_BUILD
            || native_tool.argv() != R3_NATIVE_TOOL_ARGV
        {
            return Err(Error::approval(
                "R3 fixed native-tool binding does not match the approved R2 identity and exact argv",
            ));
        }
        Ok(Self {
            launcher_absolute_path: PathBuf::from(R3_NATIVE_TOOL_PATH),
            launcher_payload: R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.to_vec(),
            target_absolute_path: PathBuf::from(R3_NATIVE_TOOL_TARGET_PATH),
            target_permission_bits: R3_NATIVE_TOOL_TARGET_PERMISSION_BITS,
            target_byte_len: R3_NATIVE_TOOL_TARGET_BYTE_LEN,
            target_sha256: native_tool.executable_sha256().clone(),
        })
    }

    #[cfg(all(test, unix))]
    fn for_test(
        launcher_absolute_path: PathBuf,
        target_absolute_path: PathBuf,
        target_byte_len: u64,
        target_sha256: Sha256,
    ) -> Result<Self> {
        if !r3_is_clean_absolute_path(&launcher_absolute_path)
            || !r3_is_clean_absolute_path(&target_absolute_path)
        {
            return Err(Error::approval(
                "test-only R3 native-tool paths must be clean absolute descriptor-walked paths",
            ));
        }
        Ok(Self {
            launcher_absolute_path,
            launcher_payload: R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.to_vec(),
            target_absolute_path,
            target_permission_bits: R3_NATIVE_TOOL_TARGET_PERMISSION_BITS,
            target_byte_len,
            target_sha256,
        })
    }
}

/// A private retained binding for the launcher symlink and the resolved target
/// regular file.  It cannot launch or serialize either object; later workflow
/// slices must still map a mismatch to the R2 failure code and perform the
/// repeated pre-child checks.
struct R3NativeToolLauncherTarget {
    expectation: R3NativeToolExpectation,
    #[cfg(unix)]
    launcher_parent: FixedRepositoryDescriptor,
    #[cfg(unix)]
    launcher_parent_identity: R3DirectoryIdentity,
    #[cfg(unix)]
    launcher_identity: R3NativeLauncherIdentity,
    #[cfg(unix)]
    target_parent: FixedRepositoryDescriptor,
    #[cfg(unix)]
    target_parent_identity: R3DirectoryIdentity,
    #[cfg(unix)]
    target_file: File,
    #[cfg(unix)]
    target_identity: R3NativeTargetIdentity,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3DirectoryIdentity {
    device: u64,
    inode: u64,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3NativeLauncherMetadata {
    device: u64,
    inode: u64,
    file_type: u32,
    permission_bits: u32,
    byte_len: u64,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3NativeLauncherIdentity {
    metadata: R3NativeLauncherMetadata,
    payload: Vec<u8>,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3NativeTargetIdentity {
    descriptor: FixedDescriptorIdentity,
    file_type: u32,
    permission_bits: u32,
    absolute_path: PathBuf,
    sha256: Sha256,
}

/// The reviewed release-executable digest and length come from R3's later
/// clean-build receipt.  This deliberately test-only expectation exercises
/// the descriptor boundary without creating a production caller-supplied
/// identity path before that receipt exists.
#[cfg(all(test, unix))]
#[derive(Debug, Clone)]
struct R3ReleaseExecutableExpectation {
    absolute_path: PathBuf,
    byte_len: u64,
    sha256: Sha256,
}

#[cfg(all(test, unix))]
impl R3ReleaseExecutableExpectation {
    fn for_test(absolute_path: PathBuf, byte_len: u64, sha256: Sha256) -> Result<Self> {
        let repository = r3_repository_root_from_current_exe(&absolute_path)?;
        if byte_len == 0 || byte_len > R3_RELEASE_EXECUTABLE_MAX_BYTES {
            return Err(Error::approval(
                "test-only R3 release executable length is outside the fixed nonzero 64 MiB cap",
            ));
        }
        if r3_release_executable_absolute_path(&repository)? != absolute_path {
            return Err(Error::approval(
                "test-only R3 release executable does not use the fixed target/release/cell_current path",
            ));
        }
        Ok(Self {
            absolute_path,
            byte_len,
            sha256,
        })
    }
}

#[cfg(all(test, unix))]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3ReleaseExecutableIdentity {
    descriptor: FixedDescriptorIdentity,
    file_type: u32,
    file_mode: u32,
    absolute_path: PathBuf,
    sha256: Sha256,
}

/// A private, test-only descriptor binding for the release executable.  It is
/// intentionally unable to authorize admission, label reservation, a child,
/// or a recovery operation.  The production receipt comparison is deferred to
/// the later clean-build slice.
#[cfg(all(test, unix))]
struct R3ReleaseExecutableBinding {
    expectation: R3ReleaseExecutableExpectation,
    repository: FixedRepositoryDescriptor,
    repository_identity: R3DirectoryIdentity,
    target: FixedRepositoryDescriptor,
    target_identity: R3DirectoryIdentity,
    release: FixedRepositoryDescriptor,
    release_identity: R3DirectoryIdentity,
    file: File,
    identity: R3ReleaseExecutableIdentity,
}

/// One exact file in the closed, provisioned native-source candidate tree.
/// This is deliberately private: the later snapshot/receipt slice owns any
/// durable record or public representation of this identity.
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3ProvisionedSourceEntry {
    relative_path: RelativePath,
    byte_len: u64,
    sha256: Sha256,
}

/// The immutable shape and content commitment for R3's provisioned source
/// candidate root.  Production creates this only from the reviewed constants;
/// the small `for_test` constructor exists solely to exercise the descriptor
/// boundary without materializing the 15 MiB candidate corpus.
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3ProvisionedSourcePolicy {
    provisioned_root_literal: String,
    provisioned_root_relative_path: RelativePath,
    entries: Vec<R3ProvisionedSourceEntry>,
    directories: Vec<RelativePath>,
    total_byte_len: u64,
    root_content_sha256: Sha256,
}

impl R3ProvisionedSourcePolicy {
    fn from_rows(
        provisioned_root_literal: &str,
        rows: impl IntoIterator<Item = (String, u64, String)>,
        expected_entry_count: usize,
        expected_total_byte_len: u64,
        expected_root_content_sha256: Option<&str>,
        label: &str,
    ) -> Result<Self> {
        let root_relative_path = provisioned_root_literal.strip_suffix('/').ok_or_else(|| {
            Error::approval(format!(
                "{label} provisioned root literal must end with exactly one slash"
            ))
        })?;
        if root_relative_path.is_empty() || root_relative_path.ends_with('/') {
            return Err(Error::approval(format!(
                "{label} provisioned root literal must contain one canonical nonempty relative path"
            )));
        }
        let provisioned_root_relative_path = RelativePath::try_new(
            root_relative_path.to_owned(),
            &format!("{label} provisioned root relative path"),
        )
        .map_err(|error| {
            Error::approval(format!("{label} provisioned root is invalid: {error}"))
        })?;

        let mut entries = Vec::new();
        let mut entry_paths = BTreeSet::new();
        let mut total_byte_len = 0_u64;
        for (relative_path, byte_len, sha256) in rows {
            let relative_path =
                RelativePath::try_new(relative_path, &format!("{label} source relative path"))
                    .map_err(|error| {
                        Error::approval(format!("{label} source path is invalid: {error}"))
                    })?;
            if !entry_paths.insert(relative_path.as_str().to_owned()) {
                return Err(Error::approval(format!(
                    "{label} source table contains a duplicate relative path"
                )));
            }
            let sha256 = approval_sha256(sha256, &format!("{label} source SHA-256"))?;
            total_byte_len = total_byte_len.checked_add(byte_len).ok_or_else(|| {
                Error::approval(format!("{label} source table byte length overflows"))
            })?;
            entries.push(R3ProvisionedSourceEntry {
                relative_path,
                byte_len,
                sha256,
            });
        }
        if entries.len() != expected_entry_count {
            return Err(Error::approval(format!(
                "{label} source table entry count differs from its fixed value"
            )));
        }
        if total_byte_len != expected_total_byte_len {
            return Err(Error::approval(format!(
                "{label} source table byte total differs from its fixed value"
            )));
        }

        let mut directories = BTreeSet::new();
        for entry in &entries {
            let components = entry.relative_path.as_str().split('/').collect::<Vec<_>>();
            for end in 1..components.len() {
                let directory = components[..end].join("/");
                if entry_paths.contains(&directory) {
                    return Err(Error::approval(format!(
                        "{label} source table uses one path as both a file and a directory"
                    )));
                }
                directories.insert(directory);
            }
        }
        let directories = directories
            .into_iter()
            .map(|directory| {
                RelativePath::try_new(directory, &format!("{label} required directory")).map_err(
                    |error| {
                        Error::approval(format!("{label} required directory is invalid: {error}"))
                    },
                )
            })
            .collect::<Result<Vec<_>>>()?;

        let computed_root_content_sha256 = r3_provisioned_source_root_content_sha256(&entries)?;
        let root_content_sha256 = match expected_root_content_sha256 {
            Some(expected_root_content_sha256) => {
                let expected = approval_sha256(
                    expected_root_content_sha256.to_owned(),
                    &format!("{label} root-content SHA-256"),
                )?;
                if computed_root_content_sha256 != expected {
                    return Err(Error::approval(format!(
                        "{label} source table does not match its fixed root-content SHA-256"
                    )));
                }
                expected
            }
            None => computed_root_content_sha256,
        };
        Ok(Self {
            provisioned_root_literal: provisioned_root_literal.to_owned(),
            provisioned_root_relative_path,
            entries,
            directories,
            total_byte_len,
            root_content_sha256,
        })
    }

    #[cfg(test)]
    fn for_test(provisioned_root_literal: &str, entries: &[(String, Vec<u8>)]) -> Result<Self> {
        let rows = entries
            .iter()
            .map(|(relative_path, bytes)| {
                (
                    relative_path.clone(),
                    bytes.len() as u64,
                    format!("{:x}", DigestSha256::digest(bytes)),
                )
            })
            .collect::<Vec<_>>();
        let row_count = rows.len();
        Self::from_rows(
            provisioned_root_literal,
            rows,
            row_count,
            entries.iter().map(|(_, bytes)| bytes.len() as u64).sum(),
            None,
            "test-only R3 provisioned source",
        )
    }
}

/// The static R3 policy for the later descriptor-held source snapshot.  R3
/// §2.6 prose calls this a six-field record, but the approved ordered list
/// contains the seven fields below; retain that exact list without changing
/// the approved document.  This private value has no wire form in this slice.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct NativeSourceSnapshotPolicyV1 {
    provisioned_source_root_relative_path: String,
    source_root_content_sha256: Sha256,
    source_snapshot_root_relative_path: String,
    source_entry_count: usize,
    snapshot_total_byte_len: u64,
    required_state_at_admission: String,
    required_cleanup_outcome: String,
}

#[cfg(unix)]
impl NativeSourceSnapshotPolicyV1 {
    fn fixed() -> Result<Self> {
        let source_policy = r3_provisioned_source_policy()?;
        let policy = Self::from_source_policy(
            &source_policy,
            R3_NATIVE_SOURCE_SNAPSHOT_ROOT_RELATIVE_PATH_LITERAL,
            R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE,
            R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME,
            "fixed R3 native-source snapshot",
        )?;
        if policy.provisioned_source_root_relative_path
            != R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH_LITERAL
            || policy.source_root_content_sha256.as_str()
                != R3_PROVISIONED_SOURCE_ROOT_CONTENT_SHA256
            || policy.source_snapshot_root_relative_path
                != R3_NATIVE_SOURCE_SNAPSHOT_ROOT_RELATIVE_PATH_LITERAL
            || policy.source_entry_count != R3_PROVISIONED_SOURCE_ROOT_ENTRY_COUNT
            || policy.snapshot_total_byte_len != R3_PROVISIONED_SOURCE_ROOT_TOTAL_BYTE_LEN
            || policy.required_state_at_admission != R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE
            || policy.required_cleanup_outcome != R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME
        {
            return Err(Error::approval(
                "fixed R3 native-source snapshot policy differs from its approved values"
                    .to_owned(),
            ));
        }
        if policy.snapshot_relative_path()?.as_str() != R3_NATIVE_SOURCE_SNAPSHOT_ROOT_RELATIVE_PATH
        {
            return Err(Error::approval(
                "fixed R3 native-source snapshot literal does not match its canonical path"
                    .to_owned(),
            ));
        }
        Ok(policy)
    }

    #[cfg(test)]
    fn for_test(
        source_policy: &R3ProvisionedSourcePolicy,
        snapshot_root_literal: &str,
    ) -> Result<Self> {
        Self::from_source_policy(
            source_policy,
            snapshot_root_literal,
            R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE,
            R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME,
            "test-only R3 native-source snapshot",
        )
    }

    fn from_source_policy(
        source_policy: &R3ProvisionedSourcePolicy,
        snapshot_root_literal: &str,
        required_state_at_admission: &str,
        required_cleanup_outcome: &str,
        label: &str,
    ) -> Result<Self> {
        let provisioned_source_root_relative_path =
            r3_parse_provisioned_root_literal(&source_policy.provisioned_root_literal, label)?;
        if provisioned_source_root_relative_path != source_policy.provisioned_root_relative_path {
            return Err(Error::approval(format!(
                "{label} provisioned-source root literal does not match its canonical path"
            )));
        }
        let snapshot_relative_path = r3_parse_provisioned_root_literal(
            snapshot_root_literal,
            &format!("{label} snapshot root"),
        )?;
        if snapshot_relative_path == provisioned_source_root_relative_path {
            return Err(Error::approval(format!(
                "{label} snapshot root must differ from the provisioned-source root"
            )));
        }
        if required_state_at_admission != R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE
            || required_cleanup_outcome != R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME
        {
            return Err(Error::approval(format!(
                "{label} does not use the fixed snapshot lifecycle states"
            )));
        }
        Ok(Self {
            provisioned_source_root_relative_path: source_policy.provisioned_root_literal.clone(),
            source_root_content_sha256: source_policy.root_content_sha256.clone(),
            source_snapshot_root_relative_path: snapshot_root_literal.to_owned(),
            source_entry_count: source_policy.entries.len(),
            snapshot_total_byte_len: source_policy.total_byte_len,
            required_state_at_admission: required_state_at_admission.to_owned(),
            required_cleanup_outcome: required_cleanup_outcome.to_owned(),
        })
    }

    fn provisioned_relative_path(&self) -> Result<RelativePath> {
        r3_parse_provisioned_root_literal(
            &self.provisioned_source_root_relative_path,
            "R3 source-snapshot provisioned root",
        )
    }

    fn snapshot_relative_path(&self) -> Result<RelativePath> {
        r3_parse_provisioned_root_literal(
            &self.source_snapshot_root_relative_path,
            "R3 source snapshot root",
        )
    }

    fn require_matches_source_policy(
        &self,
        source_policy: &R3ProvisionedSourcePolicy,
    ) -> Result<()> {
        if self.provisioned_relative_path()? != source_policy.provisioned_root_relative_path
            || self.provisioned_source_root_relative_path != source_policy.provisioned_root_literal
            || self.source_root_content_sha256 != source_policy.root_content_sha256
            || self.source_entry_count != source_policy.entries.len()
            || self.snapshot_total_byte_len != source_policy.total_byte_len
            || self.required_state_at_admission != R3_NATIVE_SOURCE_SNAPSHOT_COMPLETE_STATE
            || self.required_cleanup_outcome != R3_NATIVE_SOURCE_SNAPSHOT_CLEANUP_OUTCOME
        {
            return Err(Error::approval(
                "R3 native-source snapshot policy does not match the retained provisioned source policy"
                    .to_owned(),
            ));
        }
        let _ = self.snapshot_relative_path()?;
        Ok(())
    }

    fn snapshot_tree_policy(
        &self,
        source_policy: &R3ProvisionedSourcePolicy,
    ) -> Result<R3ProvisionedSourcePolicy> {
        self.require_matches_source_policy(source_policy)?;
        let mut snapshot_policy = source_policy.clone();
        snapshot_policy.provisioned_root_literal = self.source_snapshot_root_relative_path.clone();
        snapshot_policy.provisioned_root_relative_path = self.snapshot_relative_path()?;
        Ok(snapshot_policy)
    }
}

/// The exact nine-field private snapshot binding required by R3 §2.6.  It is
/// intentionally nonserialized here; later admission and journal slices own
/// every durable or public representation.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct NativeSourceSnapshotBindingV1 {
    provisioned_source_root_relative_path: String,
    post_provision_root_directory_identity: R3DirectoryIdentity,
    source_root_content_sha256: Sha256,
    source_snapshot_root_relative_path: String,
    snapshot_directory_identity: R3DirectoryIdentity,
    source_entry_count: usize,
    snapshot_total_byte_len: u64,
    snapshot_content_sha256: Sha256,
    state: String,
}

fn r3_provisioned_source_policy() -> Result<R3ProvisionedSourcePolicy> {
    let policy = R3ProvisionedSourcePolicy::from_rows(
        R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH_LITERAL,
        R3_PROVISIONED_SOURCE_ROWS
            .iter()
            .map(|(path, byte_len, sha256)| ((*path).to_owned(), *byte_len, (*sha256).to_owned())),
        R3_PROVISIONED_SOURCE_ROOT_ENTRY_COUNT,
        R3_PROVISIONED_SOURCE_ROOT_TOTAL_BYTE_LEN,
        Some(R3_PROVISIONED_SOURCE_ROOT_CONTENT_SHA256),
        "fixed R3 provisioned source",
    )?;
    if policy.provisioned_root_relative_path.as_str() != R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH {
        return Err(Error::approval(
            "fixed R3 provisioned-source root literal does not match its canonical path".to_owned(),
        ));
    }
    Ok(policy)
}

fn r3_provisioned_source_root_content_sha256(
    entries: &[R3ProvisionedSourceEntry],
) -> Result<Sha256> {
    let mut digest = DigestSha256::new();
    digest.update(R3_PROVISIONED_SOURCE_ROOT_DIGEST_DOMAIN);
    for (ordinal, entry) in entries.iter().enumerate() {
        let ordinal = u32::try_from(ordinal).map_err(|_| {
            Error::approval("R3 provisioned-source table ordinal does not fit u32".to_owned())
        })?;
        let path = entry.relative_path.as_str().as_bytes();
        let path_len = u32::try_from(path.len()).map_err(|_| {
            Error::approval("R3 provisioned-source path length does not fit u32".to_owned())
        })?;
        digest.update(ordinal.to_be_bytes());
        digest.update(path_len.to_be_bytes());
        digest.update(path);
        digest.update(entry.byte_len.to_be_bytes());
        digest.update(r3_sha256_raw_bytes(
            &entry.sha256,
            "R3 provisioned-source entry SHA-256",
        )?);
    }
    approval_sha256(
        format!("{:x}", digest.finalize()),
        "R3 provisioned-source root-content SHA-256",
    )
}

fn r3_sha256_raw_bytes(value: &Sha256, label: &str) -> Result<[u8; 32]> {
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }

    let mut bytes = [0_u8; 32];
    let hex = value.as_str().as_bytes();
    if hex.len() != 64 {
        return Err(Error::approval(format!(
            "{label} does not contain exactly 32 SHA-256 bytes"
        )));
    }
    for (index, output) in bytes.iter_mut().enumerate() {
        let high = nibble(hex[index * 2])
            .ok_or_else(|| Error::approval(format!("{label} contains non-lowercase-hex data")))?;
        let low = nibble(hex[index * 2 + 1])
            .ok_or_else(|| Error::approval(format!("{label} contains non-lowercase-hex data")))?;
        *output = high << 4 | low;
    }
    Ok(bytes)
}

/// The seven-field post-provision binding required before a later admission
/// slice may consider the clean source root.  It has a private canonical JSON
/// persistence form, but remains neither a public report nor a runtime input.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct NativeSourceProvisioningBindingV1 {
    audited_source_origin_root_relative_path: String,
    provisioned_source_root_relative_path: String,
    source_entry_count: usize,
    source_total_byte_len: u64,
    post_provision_content_sha256: Sha256,
    post_provision_root_directory_identity: R3DirectoryIdentity,
    state: String,
}

/// The only wire form of the private seven-field binding.  Rust declaration
/// order is the required canonical JSON order; `deny_unknown_fields` prevents
/// a self-hash or any eighth field from being accepted as a binding.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeSourceProvisioningBindingDto {
    audited_source_origin_root_relative_path: String,
    provisioned_source_root_relative_path: String,
    source_entry_count: u64,
    source_total_byte_len: u64,
    post_provision_content_sha256: String,
    post_provision_root_directory_identity: NativeSourceProvisioningDirectoryIdentityDto,
    state: String,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeSourceProvisioningDirectoryIdentityDto {
    st_dev: u64,
    st_ino: u64,
}

#[cfg(unix)]
fn render_r3_native_source_provisioning_binding_bytes(
    binding: &NativeSourceProvisioningBindingV1,
) -> Result<Vec<u8>> {
    r3_validate_native_source_provisioning_binding_shape(binding)?;
    let source_entry_count = u64::try_from(binding.source_entry_count).map_err(|_| {
        Error::approval(
            "R3 native-source provisioning binding source-entry count does not fit u64".to_owned(),
        )
    })?;
    serde_json::to_vec(&NativeSourceProvisioningBindingDto {
        audited_source_origin_root_relative_path: binding
            .audited_source_origin_root_relative_path
            .clone(),
        provisioned_source_root_relative_path: binding
            .provisioned_source_root_relative_path
            .clone(),
        source_entry_count,
        source_total_byte_len: binding.source_total_byte_len,
        post_provision_content_sha256: binding.post_provision_content_sha256.as_str().to_owned(),
        post_provision_root_directory_identity: NativeSourceProvisioningDirectoryIdentityDto {
            st_dev: binding.post_provision_root_directory_identity.device,
            st_ino: binding.post_provision_root_directory_identity.inode,
        },
        state: binding.state.clone(),
    })
    .map_err(|error| {
        Error::approval(format!(
            "could not render the private R3 native-source provisioning binding: {error}"
        ))
    })
}

#[cfg(unix)]
fn parse_r3_native_source_provisioning_binding_bytes(
    bytes: &[u8],
) -> Result<NativeSourceProvisioningBindingV1> {
    if bytes.is_empty() || bytes.len() > R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES {
        return Err(Error::approval(format!(
            "private R3 native-source provisioning binding must contain 1 through {R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES} bytes"
        )));
    }
    let dto: NativeSourceProvisioningBindingDto =
        serde_json::from_slice(bytes).map_err(|error| {
            Error::approval(format!(
                "private R3 native-source provisioning binding is not strict JSON: {error}"
            ))
        })?;
    let canonical = serde_json::to_vec(&dto).map_err(|error| {
        Error::approval(format!(
            "could not re-render the private R3 native-source provisioning binding: {error}"
        ))
    })?;
    if canonical != bytes {
        return Err(Error::approval(
            "private R3 native-source provisioning binding is not minified canonical JSON"
                .to_owned(),
        ));
    }
    let source_entry_count = usize::try_from(dto.source_entry_count).map_err(|_| {
        Error::approval(
            "private R3 native-source provisioning binding source-entry count does not fit usize"
                .to_owned(),
        )
    })?;
    let binding = NativeSourceProvisioningBindingV1 {
        audited_source_origin_root_relative_path: dto.audited_source_origin_root_relative_path,
        provisioned_source_root_relative_path: dto.provisioned_source_root_relative_path,
        source_entry_count,
        source_total_byte_len: dto.source_total_byte_len,
        post_provision_content_sha256: approval_sha256(
            dto.post_provision_content_sha256,
            "private R3 native-source provisioning binding post-provision content SHA-256",
        )?,
        post_provision_root_directory_identity: R3DirectoryIdentity {
            device: dto.post_provision_root_directory_identity.st_dev,
            inode: dto.post_provision_root_directory_identity.st_ino,
        },
        state: dto.state,
    };
    r3_validate_native_source_provisioning_binding_shape(&binding)?;
    Ok(binding)
}

#[cfg(unix)]
fn r3_validate_native_source_provisioning_binding_shape(
    binding: &NativeSourceProvisioningBindingV1,
) -> Result<()> {
    r3_parse_provisioned_root_literal(
        &binding.audited_source_origin_root_relative_path,
        "private R3 native-source provisioning binding audited-origin",
    )?;
    r3_parse_provisioned_root_literal(
        &binding.provisioned_source_root_relative_path,
        "private R3 native-source provisioning binding provisioned-root",
    )?;
    if binding.source_entry_count == 0 {
        return Err(Error::approval(
            "private R3 native-source provisioning binding source-entry count must be nonzero"
                .to_owned(),
        ));
    }
    if binding.state != R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE {
        return Err(Error::approval(format!(
            "private R3 native-source provisioning binding state must be {R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE:?}"
        )));
    }
    Ok(())
}

/// The descriptor-held local portion of R3's future pre-marker admission
/// inputs.  It joins the six fixed repository files to the private
/// release-derived repository and Git-layout anchor, plus the private native
/// launcher/target filesystem identity.  H-tree tracking, effective-runtime
/// diagnostics, source provisioning/snapshot, and the four direct-ref
/// artifacts are still separate gates.  This type cannot
/// reserve a label, spawn a Git process, or launch a child.
///
/// Its repository anchor has no production path-based constructor.
/// `CARGO_MANIFEST_DIR` and caller-selected paths cannot route a readiness
/// attempt through this type.
struct R3FixedAdmissionInputs {
    anchor: R3RepositoryAnchor,
    approval: R3RequirementsApproval,
    r2_readiness_limits: R2ReadinessLimitsV1,
    native_tool: R3NativeToolLauncherTarget,
    r3_specification: FixedDescriptorFile,
    r3_approval: FixedDescriptorFile,
    r2_native_recipe_specification: FixedDescriptorFile,
    r2_native_recipe_approval: FixedDescriptorFile,
    r2_input_manifest: FixedDescriptorFile,
    r2_reference_profile: FixedDescriptorFile,
}

impl R3FixedAdmissionInputs {
    fn r2_readiness_limits(&self) -> &R2ReadinessLimitsV1 {
        &self.r2_readiness_limits
    }

    /// Re-read both each retained file descriptor and its fixed path beneath
    /// the retained repository descriptor.  This catches same-inode mutation
    /// and equal-byte path replacement before any future label operation.
    fn recheck(&mut self) -> Result<()> {
        self.r3_specification.recheck(self.anchor.repository())?;
        self.r3_approval.recheck(self.anchor.repository())?;
        self.r2_native_recipe_specification
            .recheck(self.anchor.repository())?;
        self.r2_native_recipe_approval
            .recheck(self.anchor.repository())?;
        self.r2_input_manifest.recheck(self.anchor.repository())?;
        self.r2_reference_profile
            .recheck(self.anchor.repository())?;

        let approval = parse_r3_requirements_approval(&self.r3_approval.bytes)?;
        if approval != self.approval {
            return Err(Error::approval(
                "retained R3 approval bytes no longer decode to the admitted fixed approval identity",
            ));
        }
        let limits = verify_r3_fixed_admission_file_identities(
            &self.r3_specification,
            &self.r2_native_recipe_specification,
            &self.r2_native_recipe_approval,
            &self.r2_input_manifest,
            &self.r2_reference_profile,
            &self.approval,
        )?;
        if limits != self.r2_readiness_limits {
            return Err(Error::approval(
                "retained R2 manifest readiness limits changed after fixed admission input retention",
            ));
        }
        self.native_tool.recheck()?;
        Ok(())
    }

    #[cfg(test)]
    fn retained_relative_paths_for_test(&self) -> [&str; 6] {
        [
            self.r3_specification.relative_path.as_str(),
            self.r3_approval.relative_path.as_str(),
            self.r2_native_recipe_specification.relative_path.as_str(),
            self.r2_native_recipe_approval.relative_path.as_str(),
            self.r2_input_manifest.relative_path.as_str(),
            self.r2_reference_profile.relative_path.as_str(),
        ]
    }
}

/// Retain the six repository-backed fixed inputs from an established
/// release-derived repository anchor.  This is not a complete R3 admission
/// operation and cannot authorize a marker or child.
fn retain_r3_fixed_admission_inputs(anchor: R3RepositoryAnchor) -> Result<R3FixedAdmissionInputs> {
    retain_r3_fixed_admission_inputs_with_native_expectation(anchor, None)
}

/// The optional expectation is test-only plumbing within this module.  Normal
/// callers pass `None`, which derives the one permitted binding solely from
/// the parsed R3 approval and fixed private constants.
fn retain_r3_fixed_admission_inputs_with_native_expectation(
    anchor: R3RepositoryAnchor,
    native_expectation_for_test: Option<R3NativeToolExpectation>,
) -> Result<R3FixedAdmissionInputs> {
    let r3_specification = read_fixed_descriptor_file(
        anchor.repository(),
        R3_REQUIREMENTS_SPECIFICATION_PATH,
        MAX_R3_GOVERNING_DOCUMENT_BYTES,
        "R3 requirements specification",
    )?;
    let r3_approval = read_fixed_descriptor_file(
        anchor.repository(),
        R3_REQUIREMENTS_APPROVAL_PATH,
        MAX_R3_REQUIREMENTS_APPROVAL_BYTES,
        "R3 requirements approval record",
    )?;
    let approval = parse_r3_requirements_approval(&r3_approval.bytes)?;
    let r2_native_recipe_specification = read_fixed_descriptor_file(
        anchor.repository(),
        R2_NATIVE_RECIPE_SPECIFICATION_PATH,
        MAX_R3_GOVERNING_DOCUMENT_BYTES,
        "R2 native-recipe specification",
    )?;
    let r2_native_recipe_approval = read_fixed_descriptor_file(
        anchor.repository(),
        R2_NATIVE_RECIPE_APPROVAL_PATH,
        MAX_R2_NATIVE_RECIPE_APPROVAL_BYTES,
        "R2 native-recipe approval",
    )?;
    let r2_input_manifest = read_fixed_descriptor_file(
        anchor.repository(),
        R2_INPUT_MANIFEST_PATH,
        MAX_R2_RUNTIME_INPUT_BYTES,
        "R2 input manifest",
    )?;
    let r2_reference_profile = read_fixed_descriptor_file(
        anchor.repository(),
        R2_REFERENCE_PROFILE_PATH,
        MAX_R2_RUNTIME_INPUT_BYTES,
        "R2 reference profile",
    )?;
    let r2_readiness_limits = verify_r3_fixed_admission_file_identities(
        &r3_specification,
        &r2_native_recipe_specification,
        &r2_native_recipe_approval,
        &r2_input_manifest,
        &r2_reference_profile,
        &approval,
    )?;
    let native_tool = R3NativeToolLauncherTarget::retain(
        native_expectation_for_test.unwrap_or(R3NativeToolExpectation::from_approval(&approval)?),
    )?;
    let mut retained = R3FixedAdmissionInputs {
        anchor,
        approval,
        r2_readiness_limits,
        native_tool,
        r3_specification,
        r3_approval,
        r2_native_recipe_specification,
        r2_native_recipe_approval,
        r2_input_manifest,
        r2_reference_profile,
    };
    retained.recheck()?;
    Ok(retained)
}

#[cfg(test)]
fn retain_r3_fixed_admission_inputs_for_test(
    repository_root: &Path,
) -> Result<R3FixedAdmissionInputs> {
    let target = repository_root.join("homebrew/Cellar/ngspice/47/bin/ngspice");
    let bytes = fs::read(&target).map_err(|error| {
        Error::approval(format!(
            "could not read the test-only R3 native-tool target fixture: {error}"
        ))
    })?;
    let native_expectation = R3NativeToolExpectation::for_test(
        repository_root.join("homebrew/bin/ngspice"),
        target,
        bytes.len() as u64,
        descriptor_sha256(&bytes, "test-only R3 native-tool target")?,
    )?;
    retain_r3_fixed_admission_inputs_with_native_expectation(
        resolve_r3_repository_anchor_for_test(
            &repository_root.join("target/release/cell_current"),
        )?,
        Some(native_expectation),
    )
}

/// This is a partial fixed-filesystem identity loader, not complete readiness
/// admission.  It has no caller-selected approval path, ref, flag, manifest,
/// profile, or input root, but later slices still must prove the H tree and
/// native facts before readiness can be authorized.  The test-only helper
/// below uses the same fixed descendants beneath a temporary repository fixture.
pub(crate) fn load_r3_requirements_approval() -> Result<R3RequirementsApproval> {
    load_r3_requirements_approval_from_repository_root(Path::new(env!("CARGO_MANIFEST_DIR")))
}

#[cfg(test)]
fn load_r3_requirements_approval_for_test(
    repository_root: &Path,
) -> Result<R3RequirementsApproval> {
    load_r3_requirements_approval_from_repository_root(repository_root)
}

fn load_r3_requirements_approval_from_repository_root(
    repository_root: &Path,
) -> Result<R3RequirementsApproval> {
    let repository =
        FixedRepositoryDescriptor::open(repository_root, "R3 requirements approval repository")?;
    let approval_file = read_fixed_descriptor_file(
        &repository,
        R3_REQUIREMENTS_APPROVAL_PATH,
        MAX_R3_REQUIREMENTS_APPROVAL_BYTES,
        "R3 requirements approval record",
    )?;
    let approval = parse_r3_requirements_approval(&approval_file.bytes)?;
    verify_r3_requirements_approval_files(&repository, &approval)?;
    Ok(approval)
}

fn parse_r3_requirements_approval(bytes: &[u8]) -> Result<R3RequirementsApproval> {
    if bytes.len() > MAX_R3_REQUIREMENTS_APPROVAL_BYTES {
        return Err(Error::approval(
            "R3 requirements approval record exceeds the 64 KiB byte cap before JSON parsing",
        ));
    }
    let dto: R3RequirementsApprovalDto = serde_json::from_slice(bytes).map_err(|error| {
        Error::approval(format!(
            "R3 requirements approval record is not a closed JSON object: {error}"
        ))
    })?;
    let canonical = serde_json::to_vec(&dto).map_err(|error| {
        Error::approval(format!(
            "R3 requirements approval record cannot be canonically reserialized: {error}"
        ))
    })?;
    if bytes != canonical {
        return Err(Error::approval(
            "R3 requirements approval record is not minified CanonicalJsonV1 bytes",
        ));
    }
    validate_r3_requirements_approval(dto)
}

fn validate_r3_requirements_approval(
    dto: R3RequirementsApprovalDto,
) -> Result<R3RequirementsApproval> {
    if dto.format_version != 1
        || dto.record_type != R3_REQUIREMENTS_RECORD_TYPE
        || dto.approval_kind != R3_REQUIREMENTS_APPROVAL_KIND
        || dto.scope != R3_REQUIREMENTS_SCOPE
        || dto.verdict != R3_REQUIREMENTS_VERDICT
    {
        return Err(Error::approval(
            "R3 requirements approval record does not carry the fixed format, type, scope, and procedural verdict",
        ));
    }
    let loader_witness = R3ApprovalLoaderWitness { _private: () };

    let r3_specification = R3SpecificationIdentity::try_new(
        &loader_witness,
        dto.r3_specification.relative_path,
        dto.r3_specification.byte_len,
        approval_sha256(dto.r3_specification.sha256, "R3 specification sha256")?,
    )?;
    if r3_specification.relative_path().as_str() != R3_REQUIREMENTS_SPECIFICATION_PATH
        || r3_specification.byte_len() != R3_REQUIREMENTS_SPECIFICATION_BYTE_LEN
        || r3_specification.sha256().as_str() != R3_REQUIREMENTS_SPECIFICATION_SHA256
    {
        return Err(Error::approval(
            "R3 requirements approval record does not bind the exact R3 specification identity",
        ));
    }

    let r2_native_recipe_specification = tracked_identity_from_dto(
        &loader_witness,
        dto.r2_native_recipe_specification,
        MAX_R3_GOVERNING_DOCUMENT_BYTES as u64,
        "R2 native-recipe specification identity",
    )?;
    require_exact_tracked_identity(
        &r2_native_recipe_specification,
        R2_NATIVE_RECIPE_SPECIFICATION_PATH,
        R2_NATIVE_RECIPE_SPECIFICATION_GIT_BLOB_OID_SHA1,
        R2_NATIVE_RECIPE_SPECIFICATION_BYTE_LEN,
        R2_NATIVE_RECIPE_SPECIFICATION_SHA256,
        "R2 native-recipe specification",
    )?;

    let r2_native_recipe_approval = tracked_identity_from_dto(
        &loader_witness,
        dto.r2_native_recipe_approval,
        MAX_R2_NATIVE_RECIPE_APPROVAL_BYTES as u64,
        "R2 native-recipe approval identity",
    )?;
    require_exact_tracked_identity(
        &r2_native_recipe_approval,
        R2_NATIVE_RECIPE_APPROVAL_PATH,
        R2_NATIVE_RECIPE_APPROVAL_GIT_BLOB_OID_SHA1,
        R2_NATIVE_RECIPE_APPROVAL_BYTE_LEN,
        R2_NATIVE_RECIPE_APPROVAL_SHA256,
        "R2 native-recipe approval",
    )?;

    let r2_input_manifest = runtime_input_identity_from_dto(
        &loader_witness,
        dto.r2_input_manifest,
        "R2 input manifest identity",
    )?;
    require_exact_runtime_input_identity(
        &r2_input_manifest,
        R2_INPUT_MANIFEST_PATH,
        R2_INPUT_MANIFEST_GIT_BLOB_OID_SHA1,
        R2_INPUT_MANIFEST_BYTE_LEN,
        R2_INPUT_MANIFEST_SHA256,
        2,
        "R2 input manifest",
    )?;

    let r2_reference_profile = runtime_input_identity_from_dto(
        &loader_witness,
        dto.r2_reference_profile,
        "R2 reference profile identity",
    )?;
    require_exact_runtime_input_identity(
        &r2_reference_profile,
        R2_REFERENCE_PROFILE_PATH,
        R2_REFERENCE_PROFILE_GIT_BLOB_OID_SHA1,
        R2_REFERENCE_PROFILE_BYTE_LEN,
        R2_REFERENCE_PROFILE_SHA256,
        1,
        "R2 reference profile",
    )?;

    let argv = <[String; 6]>::try_from(dto.r2_native_tool.argv).map_err(|_| {
        Error::approval("R3 native-tool argv must contain exactly its fixed six strings")
    })?;
    let r2_native_tool = R2NativeToolIdentity::try_new(
        &loader_witness,
        dto.r2_native_tool.absolute_path,
        approval_sha256(
            dto.r2_native_tool.executable_sha256,
            "R3 native-tool executable_sha256",
        )?,
        dto.r2_native_tool.version,
        dto.r2_native_tool.build,
        argv,
    )?;
    if r2_native_tool.absolute_path() != R3_NATIVE_TOOL_PATH
        || r2_native_tool.executable_sha256().as_str() != R2_NGSPICE_EXECUTABLE_SHA256
        || r2_native_tool.version() != R2_NGSPICE_VERSION
        || r2_native_tool.build() != R2_NGSPICE_BUILD
        || r2_native_tool.argv() != R3_NATIVE_TOOL_ARGV
    {
        return Err(Error::approval(
            "R3 requirements approval record does not bind the fixed native-tool identity and argv",
        ));
    }

    if dto.procedural_reviews.len() != R3_PROCEDURAL_REVIEWS.len() {
        return Err(Error::approval(
            "R3 requirements approval record must contain exactly three ordered procedural reviews",
        ));
    }
    let mut procedural_reviews = Vec::with_capacity(R3_PROCEDURAL_REVIEWS.len());
    for (index, review_dto) in dto.procedural_reviews.into_iter().enumerate() {
        let review = ProceduralReview::try_new(
            &loader_witness,
            ProceduralReviewerRole::try_new(&review_dto.reviewer_role)?,
            review_dto.artifact_byte_len,
            approval_sha256(
                review_dto.artifact_sha256,
                "R3 procedural review artifact_sha256",
            )?,
            &review_dto.verdict,
        )?;
        let (expected_role, expected_len, expected_sha256) = R3_PROCEDURAL_REVIEWS[index];
        if review.reviewer_role().as_str() != expected_role
            || review.artifact_byte_len() != expected_len
            || review.artifact_sha256().as_str() != expected_sha256
        {
            return Err(Error::approval(
                "R3 requirements approval record does not bind the fixed ordered procedural reviews",
            ));
        }
        procedural_reviews.push(review);
    }
    let procedural_reviews =
        <[ProceduralReview; 3]>::try_from(procedural_reviews).map_err(|_| {
            Error::approval(
                "R3 requirements approval record lost its fixed procedural-review count",
            )
        })?;

    Ok(R3RequirementsApproval::new(
        &loader_witness,
        r3_specification,
        r2_native_recipe_specification,
        r2_native_recipe_approval,
        r2_input_manifest,
        r2_reference_profile,
        r2_native_tool,
        procedural_reviews,
    ))
}

fn approval_sha256(value: String, field: &str) -> Result<Sha256> {
    Sha256::try_new(value, field).map_err(|error| Error::approval(error.to_string()))
}

fn tracked_identity_from_dto(
    loader_witness: &R3ApprovalLoaderWitness,
    dto: R3TrackedFileIdentityDto,
    maximum_byte_len: u64,
    field: &str,
) -> Result<TrackedFileIdentity> {
    TrackedFileIdentity::try_new(
        loader_witness,
        dto.relative_path,
        GitBlobOidSha1::try_new(dto.git_blob_oid_sha1, &format!("{field} Git blob SHA-1"))?,
        GitFileMode::try_new(dto.file_mode, &format!("{field} file_mode"))?,
        dto.byte_len,
        approval_sha256(dto.sha256, &format!("{field} sha256"))?,
        maximum_byte_len,
        field,
    )
}

fn runtime_input_identity_from_dto(
    loader_witness: &R3ApprovalLoaderWitness,
    dto: R3RuntimeInputIdentityDto,
    field: &str,
) -> Result<R2RuntimeInputIdentity> {
    let tracked = TrackedFileIdentity::try_new(
        loader_witness,
        dto.relative_path,
        GitBlobOidSha1::try_new(dto.git_blob_oid_sha1, &format!("{field} Git blob SHA-1"))?,
        GitFileMode::try_new(dto.file_mode, &format!("{field} file_mode"))?,
        dto.byte_len,
        approval_sha256(dto.sha256, &format!("{field} sha256"))?,
        MAX_R2_RUNTIME_INPUT_BYTES as u64,
        field,
    )?;
    R2RuntimeInputIdentity::try_new(loader_witness, tracked, dto.format_version)
}

fn require_exact_tracked_identity(
    identity: &TrackedFileIdentity,
    expected_path: &str,
    expected_git_blob_oid_sha1: &str,
    expected_byte_len: u64,
    expected_sha256: &str,
    label: &str,
) -> Result<()> {
    if identity.relative_path().as_str() != expected_path
        || identity.git_blob_oid_sha1().as_str() != expected_git_blob_oid_sha1
        || identity.file_mode().as_u32() != 33_188
        || identity.byte_len() != expected_byte_len
        || identity.sha256().as_str() != expected_sha256
    {
        return Err(Error::approval(format!(
            "R3 requirements approval record does not bind the exact {label} identity"
        )));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn require_exact_runtime_input_identity(
    identity: &R2RuntimeInputIdentity,
    expected_path: &str,
    expected_git_blob_oid_sha1: &str,
    expected_byte_len: u64,
    expected_sha256: &str,
    expected_format_version: u32,
    label: &str,
) -> Result<()> {
    require_exact_tracked_identity(
        identity.tracked_file(),
        expected_path,
        expected_git_blob_oid_sha1,
        expected_byte_len,
        expected_sha256,
        label,
    )?;
    if identity.format_version() != expected_format_version {
        return Err(Error::approval(format!(
            "R3 requirements approval record does not bind the exact {label} format version"
        )));
    }
    Ok(())
}

fn verify_r3_requirements_approval_files(
    repository: &FixedRepositoryDescriptor,
    approval: &R3RequirementsApproval,
) -> Result<()> {
    let r3_specification = read_fixed_descriptor_file(
        repository,
        R3_REQUIREMENTS_SPECIFICATION_PATH,
        MAX_R3_GOVERNING_DOCUMENT_BYTES,
        "R3 requirements specification",
    )?;
    let r2_native_recipe_specification = read_fixed_descriptor_file(
        repository,
        R2_NATIVE_RECIPE_SPECIFICATION_PATH,
        MAX_R3_GOVERNING_DOCUMENT_BYTES,
        "R2 native-recipe specification",
    )?;
    let r2_native_recipe_approval = read_fixed_descriptor_file(
        repository,
        R2_NATIVE_RECIPE_APPROVAL_PATH,
        MAX_R2_NATIVE_RECIPE_APPROVAL_BYTES,
        "R2 native-recipe approval",
    )?;
    let r2_input_manifest = read_fixed_descriptor_file(
        repository,
        R2_INPUT_MANIFEST_PATH,
        MAX_R2_RUNTIME_INPUT_BYTES,
        "R2 input manifest",
    )?;
    let r2_reference_profile = read_fixed_descriptor_file(
        repository,
        R2_REFERENCE_PROFILE_PATH,
        MAX_R2_RUNTIME_INPUT_BYTES,
        "R2 reference profile",
    )?;
    let _ = verify_r3_fixed_admission_file_identities(
        &r3_specification,
        &r2_native_recipe_specification,
        &r2_native_recipe_approval,
        &r2_input_manifest,
        &r2_reference_profile,
        approval,
    )?;
    Ok(())
}

fn verify_r3_fixed_admission_file_identities(
    r3_specification: &FixedDescriptorFile,
    r2_native_recipe_specification: &FixedDescriptorFile,
    r2_native_recipe_approval: &FixedDescriptorFile,
    r2_input_manifest: &FixedDescriptorFile,
    r2_reference_profile: &FixedDescriptorFile,
    approval: &R3RequirementsApproval,
) -> Result<R2ReadinessLimitsV1> {
    verify_r3_specification_identity(r3_specification, approval.r3_specification())?;
    verify_tracked_descriptor_identity(
        r2_native_recipe_specification,
        approval.r2_native_recipe_specification(),
        "R2 native-recipe specification",
    )?;
    verify_tracked_descriptor_identity(
        r2_native_recipe_approval,
        approval.r2_native_recipe_approval(),
        "R2 native-recipe approval",
    )?;
    verify_runtime_input_descriptor_identity(
        r2_input_manifest,
        approval.r2_input_manifest(),
        "R2 input manifest",
    )?;
    verify_runtime_input_descriptor_identity(
        r2_reference_profile,
        approval.r2_reference_profile(),
        "R2 reference profile",
    )?;

    let manifest = parse_inputs(&r2_input_manifest.bytes).map_err(|error| {
        Error::approval(format!(
            "descriptor-opened R2 input manifest does not pass its fixed R3 admission parser: {error}"
        ))
    })?;
    parse_profile(&r2_reference_profile.bytes, &manifest).map_err(|error| {
        Error::approval(format!(
            "descriptor-opened R2 reference profile does not pass its fixed R3 admission parser: {error}"
        ))
    })?;
    R2ReadinessLimitsV1::try_from_run_limits(manifest.phase_limits().readiness())
}

/// A retained directory descriptor for the small, fixed portion of R3's
/// admission inputs.  It is deliberately private: production admission must
/// later derive its anchor from the released `current_exe`, including the
/// linked-worktree case, rather than accepting a path from a caller.
struct FixedRepositoryDescriptor {
    path: PathBuf,
    #[cfg(unix)]
    directory: File,
}

impl FixedRepositoryDescriptor {
    fn open(repository_root: &Path, label: &str) -> Result<Self> {
        #[cfg(unix)]
        {
            let directory = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC)
                .open(repository_root)
                .map_err(|error| {
                    Error::approval(format!(
                        "could not descriptor-open repository root for {label}: {error}"
                    ))
                })?;
            let metadata = directory.metadata().map_err(|error| {
                Error::approval(format!(
                    "could not inspect descriptor-opened repository root for {label}: {error}"
                ))
            })?;
            if !metadata.is_dir() {
                return Err(Error::approval(format!(
                    "repository root for {label} is not a directory"
                )));
            }
            Ok(Self {
                path: repository_root.to_path_buf(),
                directory,
            })
        }
        #[cfg(not(unix))]
        {
            let metadata = fs::symlink_metadata(repository_root).map_err(|error| {
                Error::approval(format!(
                    "could not inspect repository root for {label}: {error}"
                ))
            })?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(Error::approval(format!(
                    "repository root for {label} is not a non-symlink directory"
                )));
            }
            Ok(Self {
                path: repository_root.to_path_buf(),
            })
        }
    }

    /// Walk an absolute path from the filesystem root with `O_NOFOLLOW` on
    /// every component.  This intentionally does not canonicalize or consult
    /// the current working directory.
    fn open_absolute_no_follow(path: &Path, label: &str) -> Result<Self> {
        if !path.is_absolute() {
            return Err(Error::approval(format!(
                "{label} must be an absolute descriptor-walked directory path"
            )));
        }
        #[cfg(unix)]
        {
            let mut current = Self::open(Path::new("/"), label)?;
            for component in path.components() {
                match component {
                    Component::RootDir => {}
                    Component::Normal(name) => {
                        let next_path = current.path.join(name);
                        current = current.open_directory_component(name, next_path, label)?;
                    }
                    Component::Prefix(_) | Component::CurDir | Component::ParentDir => {
                        return Err(Error::approval(format!(
                            "{label} must use a canonical absolute path without dot or parent components"
                        )));
                    }
                }
            }
            Ok(current)
        }
        #[cfg(not(unix))]
        {
            Self::open(path, label)
        }
    }

    #[cfg(unix)]
    fn from_directory_file(directory: File, path: PathBuf, label: &str) -> Result<Self> {
        let metadata = directory.metadata().map_err(|error| {
            Error::approval(format!(
                "could not inspect descriptor-opened {label}: {error}"
            ))
        })?;
        if !metadata.is_dir() {
            return Err(Error::approval(format!(
                "descriptor-opened {label} is not a directory"
            )));
        }
        Ok(Self { path, directory })
    }

    #[cfg(unix)]
    fn duplicate(&self, label: &str) -> Result<Self> {
        let directory = self.directory.try_clone().map_err(|error| {
            Error::approval(format!(
                "could not retain descriptor-opened {label} directory: {error}"
            ))
        })?;
        Self::from_directory_file(directory, self.path.clone(), label)
    }

    #[cfg(unix)]
    fn open_child_no_follow(
        &self,
        name: &std::ffi::OsStr,
        label: &str,
        optional: bool,
    ) -> Result<Option<File>> {
        let name = CString::new(name.as_bytes()).map_err(|_| {
            Error::approval(format!(
                "descriptor-opened {label} name contains an interior NUL"
            ))
        })?;
        let descriptor = unsafe {
            libc::openat(
                self.directory.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
            )
        };
        if descriptor < 0 {
            let error = std::io::Error::last_os_error();
            if optional && error.raw_os_error() == Some(libc::ENOENT) {
                return Ok(None);
            }
            return Err(Error::approval(format!(
                "could not descriptor-open {label} without following symlinks: {error}"
            )));
        }
        Ok(Some(unsafe { File::from_raw_fd(descriptor) }))
    }

    #[cfg(unix)]
    fn open_directory_component(
        &self,
        name: &std::ffi::OsStr,
        path: PathBuf,
        label: &str,
    ) -> Result<Self> {
        let directory = self
            .open_child_no_follow(name, label, false)?
            .expect("a required descriptor-opened directory is present");
        Self::from_directory_file(directory, path, label)
    }

    fn open_directory_child(&self, name: &str, label: &str) -> Result<Self> {
        #[cfg(unix)]
        {
            self.open_directory_component(std::ffi::OsStr::new(name), self.path.join(name), label)
        }
        #[cfg(not(unix))]
        {
            Self::open(&self.path.join(name), label)
        }
    }

    fn open_regular_child(&self, name: &str, label: &str) -> Result<File> {
        #[cfg(unix)]
        {
            let file = self
                .open_child_no_follow(std::ffi::OsStr::new(name), label, false)?
                .expect("a required descriptor-opened regular file is present");
            let metadata = file.metadata().map_err(|error| {
                Error::approval(format!(
                    "could not inspect descriptor-opened {label}: {error}"
                ))
            })?;
            if !metadata.is_file() {
                return Err(Error::approval(format!(
                    "descriptor-opened {label} is not a regular file"
                )));
            }
            Ok(file)
        }
        #[cfg(not(unix))]
        {
            let path = self.path.join(name);
            let metadata = fs::symlink_metadata(&path)
                .map_err(|error| Error::approval(format!("could not inspect {label}: {error}")))?;
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(Error::approval(format!(
                    "descriptor-opened {label} is not a regular non-symlink file"
                )));
            }
            File::open(&path)
                .map_err(|error| Error::approval(format!("could not open {label}: {error}")))
        }
    }

    fn open_optional_regular_child(&self, name: &str, label: &str) -> Result<Option<File>> {
        #[cfg(unix)]
        {
            let Some(file) = self.open_child_no_follow(std::ffi::OsStr::new(name), label, true)?
            else {
                return Ok(None);
            };
            let metadata = file.metadata().map_err(|error| {
                Error::approval(format!(
                    "could not inspect descriptor-opened {label}: {error}"
                ))
            })?;
            if !metadata.is_file() {
                return Err(Error::approval(format!(
                    "descriptor-opened {label} is not a regular file"
                )));
            }
            Ok(Some(file))
        }
        #[cfg(not(unix))]
        {
            let path = self.path.join(name);
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => {
                    return Err(Error::approval(format!(
                        "could not inspect {label}: {error}"
                    )));
                }
            };
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err(Error::approval(format!(
                    "descriptor-opened {label} is not a regular non-symlink file"
                )));
            }
            File::open(&path)
                .map(Some)
                .map_err(|error| Error::approval(format!("could not open {label}: {error}")))
        }
    }

    /// Resolve a gitdir or commondir pointer from this descriptor.  Parent
    /// components are permitted only while the descriptor can remain at or
    /// below the filesystem root; every hop is reopened with `O_NOFOLLOW`.
    fn open_relative_directory_pointer(&self, pointer: &Path, label: &str) -> Result<Self> {
        if pointer.is_absolute() || pointer.as_os_str().is_empty() {
            return Err(Error::approval(format!(
                "{label} must be a nonempty relative Git directory pointer"
            )));
        }
        #[cfg(unix)]
        {
            let mut current = self.duplicate(label)?;
            let mut saw_component = false;
            for component in pointer.components() {
                match component {
                    Component::Normal(name) => {
                        let next_path = current.path.join(name);
                        current = current.open_directory_component(name, next_path, label)?;
                        saw_component = true;
                    }
                    Component::ParentDir => {
                        if current.path == Path::new("/") {
                            return Err(Error::approval(format!(
                                "{label} traverses above the filesystem root"
                            )));
                        }
                        let parent_path = current.path.parent().ok_or_else(|| {
                            Error::approval(format!(
                                "{label} has no descriptor-resolvable parent directory"
                            ))
                        })?;
                        current = current.open_directory_component(
                            std::ffi::OsStr::new(".."),
                            parent_path.to_path_buf(),
                            label,
                        )?;
                        saw_component = true;
                    }
                    Component::RootDir | Component::Prefix(_) | Component::CurDir => {
                        return Err(Error::approval(format!(
                            "{label} has an unsupported Git pointer component"
                        )));
                    }
                }
            }
            if !saw_component {
                return Err(Error::approval(format!(
                    "{label} has no descriptor-resolvable component"
                )));
            }
            Ok(current)
        }
        #[cfg(not(unix))]
        {
            Self::open(&self.path.join(pointer), label)
        }
    }

    fn open_fixed_regular_file(&self, relative_path: &RelativePath, label: &str) -> Result<File> {
        #[cfg(unix)]
        {
            let mut current = self.directory.try_clone().map_err(|error| {
                Error::approval(format!(
                    "could not retain repository descriptor for {label}: {error}"
                ))
            })?;
            let root_metadata = current.metadata().map_err(|error| {
                Error::approval(format!(
                    "could not inspect retained repository descriptor for {label}: {error}"
                ))
            })?;
            if !root_metadata.is_dir() {
                return Err(Error::approval(format!(
                    "retained repository descriptor for {label} is not a directory"
                )));
            }
            let components = relative_path.as_path().components().collect::<Vec<_>>();
            if components.is_empty() {
                return Err(Error::approval(format!(
                    "fixed {label} path has no file component"
                )));
            }
            for (index, component) in components.iter().enumerate() {
                let Component::Normal(component) = component else {
                    return Err(Error::approval(format!(
                        "fixed {label} path has an unsupported component"
                    )));
                };
                let component = CString::new(component.as_bytes()).map_err(|_| {
                    Error::approval(format!("fixed {label} path contains an interior NUL"))
                })?;
                let final_component = index + 1 == components.len();
                let flags = libc::O_RDONLY
                    | libc::O_NOFOLLOW
                    | libc::O_CLOEXEC
                    | if final_component {
                        // A hostile replacement could be a FIFO.  Open it
                        // nonblocking so validation rejects it rather than
                        // hanging before the no-label refusal is written.
                        libc::O_NONBLOCK
                    } else {
                        libc::O_DIRECTORY
                    };
                let descriptor =
                    unsafe { libc::openat(current.as_raw_fd(), component.as_ptr(), flags) };
                if descriptor < 0 {
                    return Err(Error::approval(format!(
                        "could not descriptor-open fixed {label} path without following symlinks: {}",
                        std::io::Error::last_os_error()
                    )));
                }
                let next = unsafe { File::from_raw_fd(descriptor) };
                let metadata = next.metadata().map_err(|error| {
                    Error::approval(format!(
                        "could not inspect descriptor-opened fixed {label} path: {error}"
                    ))
                })?;
                if final_component {
                    if !metadata.is_file() {
                        return Err(Error::approval(format!(
                            "fixed {label} path is not a regular file"
                        )));
                    }
                } else if !metadata.is_dir() {
                    return Err(Error::approval(format!(
                        "fixed {label} path has a non-directory ancestor"
                    )));
                }
                current = next;
            }
            Ok(current)
        }
        #[cfg(not(unix))]
        {
            let path = checked_source_path(&self.path, relative_path)
                .map_err(|error| Error::approval(error.to_string()))?;
            open_regular_file(&path, relative_path)
                .map_err(|error| Error::approval(error.to_string()))
        }
    }
}

impl R3NativeToolLauncherTarget {
    fn retain(expectation: R3NativeToolExpectation) -> Result<Self> {
        #[cfg(unix)]
        {
            let (launcher_parent, launcher_name) = open_r3_native_launcher_parent(&expectation)?;
            let launcher_parent_identity =
                r3_directory_identity(&launcher_parent, "R3 native launcher parent")?;
            let launcher_identity = read_r3_native_launcher_identity(
                &launcher_parent,
                &launcher_name,
                &expectation.launcher_payload,
                "R3 native launcher",
            )?;
            let (target_parent, mut target_file, target_absolute_path) =
                open_r3_native_target_from_launcher(
                    &launcher_parent,
                    &launcher_identity,
                    &expectation,
                )?;
            let target_parent_identity =
                r3_directory_identity(&target_parent, "R3 native target parent")?;
            let target_identity = read_r3_native_target_identity(
                &mut target_file,
                &target_absolute_path,
                &expectation,
                "R3 native target",
            )?;
            let retained = Self {
                expectation,
                launcher_parent,
                launcher_parent_identity,
                launcher_identity,
                target_parent,
                target_parent_identity,
                target_file,
                target_identity,
            };
            retained.require_descriptors_cloexec()?;
            Ok(retained)
        }
        #[cfg(not(unix))]
        {
            let _ = expectation;
            Err(Error::approval(
                "R3 native-tool retention requires Unix no-follow descriptors",
            ))
        }
    }

    /// This is a descriptor-only identity recheck.  It neither reserves a
    /// label nor starts a process; future workflow code owns those steps and
    /// must map a mismatch to the approved R2 failure code.
    fn recheck(&mut self) -> Result<()> {
        #[cfg(unix)]
        {
            self.require_descriptors_cloexec()?;
            require_r3_directory_identity(
                &self.launcher_parent,
                &self.launcher_parent_identity,
                "retained R3 native launcher parent",
            )?;
            let launcher_name = r3_native_leaf_name(
                &self.expectation.launcher_absolute_path,
                "R3 native launcher",
            )?;
            let held_launcher = read_r3_native_launcher_identity(
                &self.launcher_parent,
                &launcher_name,
                &self.expectation.launcher_payload,
                "retained R3 native launcher",
            )?;
            if held_launcher != self.launcher_identity {
                return Err(Error::approval(
                    "retained R3 native launcher lstat/readlink identity changed after retention",
                ));
            }
            require_r3_directory_identity(
                &self.target_parent,
                &self.target_parent_identity,
                "retained R3 native target parent",
            )?;
            let held_target = read_r3_native_target_identity(
                &mut self.target_file,
                &self.target_identity.absolute_path,
                &self.expectation,
                "retained R3 native target",
            )?;
            if held_target != self.target_identity {
                return Err(Error::approval(
                    "retained R3 native target descriptor identity changed after retention",
                ));
            }

            let (fresh_launcher_parent, fresh_launcher_name) =
                open_r3_native_launcher_parent(&self.expectation)?;
            require_r3_directory_identity(
                &fresh_launcher_parent,
                &self.launcher_parent_identity,
                "fresh R3 native launcher parent",
            )?;
            let fresh_launcher = read_r3_native_launcher_identity(
                &fresh_launcher_parent,
                &fresh_launcher_name,
                &self.expectation.launcher_payload,
                "fresh R3 native launcher",
            )?;
            if fresh_launcher != self.launcher_identity {
                return Err(Error::approval(
                    "fresh R3 native launcher lstat/readlink identity changed after retention",
                ));
            }
            let (fresh_target_parent, mut fresh_target_file, fresh_target_absolute_path) =
                open_r3_native_target_from_launcher(
                    &fresh_launcher_parent,
                    &fresh_launcher,
                    &self.expectation,
                )?;
            require_r3_directory_identity(
                &fresh_target_parent,
                &self.target_parent_identity,
                "fresh R3 native target parent",
            )?;
            require_r3_file_cloexec(&fresh_target_file, "fresh R3 native target")?;
            let fresh_target = read_r3_native_target_identity(
                &mut fresh_target_file,
                &fresh_target_absolute_path,
                &self.expectation,
                "fresh R3 native target",
            )?;
            if fresh_target != self.target_identity {
                return Err(Error::approval(
                    "fresh R3 native target descriptor identity changed after retention",
                ));
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = self;
            Err(Error::approval(
                "R3 native-tool rechecks require Unix no-follow descriptors",
            ))
        }
    }

    #[cfg(unix)]
    fn require_descriptors_cloexec(&self) -> Result<()> {
        require_r3_file_cloexec(
            &self.launcher_parent.directory,
            "retained R3 native launcher parent",
        )?;
        require_r3_file_cloexec(
            &self.target_parent.directory,
            "retained R3 native target parent",
        )?;
        require_r3_file_cloexec(&self.target_file, "retained R3 native target")
    }
}

#[cfg(unix)]
fn open_r3_native_launcher_parent(
    expectation: &R3NativeToolExpectation,
) -> Result<(FixedRepositoryDescriptor, std::ffi::OsString)> {
    if !r3_is_clean_absolute_path(&expectation.launcher_absolute_path) {
        return Err(Error::approval(
            "R3 native launcher must be a clean absolute descriptor-walked path",
        ));
    }
    let parent = expectation.launcher_absolute_path.parent().ok_or_else(|| {
        Error::approval("R3 native launcher has no descriptor-resolvable parent directory")
    })?;
    let name = r3_native_leaf_name(&expectation.launcher_absolute_path, "R3 native launcher")?;
    Ok((
        FixedRepositoryDescriptor::open_absolute_no_follow(parent, "R3 native launcher parent")?,
        name,
    ))
}

#[cfg(unix)]
fn r3_native_leaf_name(path: &Path, label: &str) -> Result<std::ffi::OsString> {
    path.file_name()
        .map(std::ffi::OsStr::to_os_string)
        .ok_or_else(|| {
            Error::approval(format!(
                "{label} has no descriptor-resolvable final path component"
            ))
        })
}

#[cfg(unix)]
fn open_r3_native_target_from_launcher(
    launcher_parent: &FixedRepositoryDescriptor,
    launcher_identity: &R3NativeLauncherIdentity,
    expectation: &R3NativeToolExpectation,
) -> Result<(FixedRepositoryDescriptor, File, PathBuf)> {
    let (target_parent_pointer, target_name) =
        parse_r3_native_launcher_payload(&launcher_identity.payload, "R3 native launcher payload")?;
    let target_parent = launcher_parent.open_relative_directory_pointer(
        &target_parent_pointer,
        "R3 native launcher target parent",
    )?;
    let target_path = target_parent.path.join(&target_name);
    if target_path != expectation.target_absolute_path {
        return Err(Error::approval(
            "R3 native launcher payload does not descriptor-resolve to its fixed target path",
        ));
    }
    let target_file = target_parent.open_regular_child(&target_name, "R3 native target")?;
    Ok((target_parent, target_file, target_path))
}

#[cfg(unix)]
fn parse_r3_native_launcher_payload(payload: &[u8], label: &str) -> Result<(PathBuf, String)> {
    if payload.len() != R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len() {
        return Err(Error::approval(format!(
            "{label} does not have the fixed 32-byte raw launcher payload length"
        )));
    }
    if payload.is_empty() || payload.iter().any(|byte| byte.is_ascii_control()) {
        return Err(Error::approval(format!(
            "{label} has an empty or control-byte raw launcher payload"
        )));
    }
    let payload = std::str::from_utf8(payload).map_err(|_| {
        Error::approval(format!(
            "{label} is not valid UTF-8 for descriptor-relative path parsing"
        ))
    })?;
    if payload.starts_with('/') {
        return Err(Error::approval(format!(
            "{label} must be a relative launcher target path"
        )));
    }
    let segments = payload.split('/').collect::<Vec<_>>();
    if segments.len() < 2
        || segments
            .iter()
            .any(|segment| segment.is_empty() || *segment == ".")
    {
        return Err(Error::approval(format!(
            "{label} has an empty, dot, or missing-parent launcher target component"
        )));
    }
    let target_name = segments
        .last()
        .expect("the nonempty segment list has a leaf");
    if *target_name == ".." {
        return Err(Error::approval(format!(
            "{label} does not name a regular target leaf"
        )));
    }
    let mut target_parent = PathBuf::new();
    for segment in &segments[..segments.len() - 1] {
        target_parent.push(segment);
    }
    Ok((target_parent, (*target_name).to_owned()))
}

#[cfg(unix)]
fn r3_directory_identity(
    directory: &FixedRepositoryDescriptor,
    label: &str,
) -> Result<R3DirectoryIdentity> {
    let metadata = directory.directory.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    if !metadata.is_dir() {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a directory"
        )));
    }
    Ok(R3DirectoryIdentity {
        device: metadata.dev(),
        inode: metadata.ino(),
    })
}

#[cfg(unix)]
fn require_r3_directory_identity(
    directory: &FixedRepositoryDescriptor,
    expected: &R3DirectoryIdentity,
    label: &str,
) -> Result<()> {
    if &r3_directory_identity(directory, label)? != expected {
        return Err(Error::approval(format!(
            "descriptor-opened {label} identity changed after native-tool retention"
        )));
    }
    Ok(())
}

#[cfg(unix)]
fn read_r3_native_launcher_identity(
    parent: &FixedRepositoryDescriptor,
    name: &std::ffi::OsStr,
    expected_payload: &[u8],
    label: &str,
) -> Result<R3NativeLauncherIdentity> {
    if expected_payload.len() != R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len() {
        return Err(Error::approval(format!(
            "descriptor-walked {label} expected launcher payload does not have the fixed 32-byte length"
        )));
    }
    let before = r3_native_launcher_lstat_metadata(parent, name, label)?;
    if before.file_type != libc::S_IFLNK as u32 {
        return Err(Error::approval(format!(
            "descriptor-walked {label} is not the required launcher symlink"
        )));
    }
    if before.byte_len != R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len() as u64 {
        return Err(Error::approval(format!(
            "descriptor-walked {label} symlink byte length differs from its fixed raw payload"
        )));
    }
    let payload = r3_native_readlinkat(parent, name, label)?;
    let after = r3_native_launcher_lstat_metadata(parent, name, label)?;
    if after != before {
        return Err(Error::approval(format!(
            "descriptor-walked {label} changed while its raw symlink payload was read"
        )));
    }
    if payload != expected_payload {
        return Err(Error::approval(format!(
            "descriptor-walked {label} raw symlink payload differs from the fixed launcher layout"
        )));
    }
    Ok(R3NativeLauncherIdentity {
        metadata: before,
        payload,
    })
}

#[cfg(unix)]
fn r3_native_launcher_lstat_metadata(
    parent: &FixedRepositoryDescriptor,
    name: &std::ffi::OsStr,
    label: &str,
) -> Result<R3NativeLauncherMetadata> {
    let name = CString::new(name.as_bytes()).map_err(|_| {
        Error::approval(format!(
            "descriptor-walked {label} final path component contains an interior NUL"
        ))
    })?;
    let mut stat: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe {
        libc::fstatat(
            parent.directory.as_raw_fd(),
            name.as_ptr(),
            &mut stat,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "could not lstat descriptor-walked {label} without following symlinks: {}",
            std::io::Error::last_os_error()
        )));
    }
    let mode = stat.st_mode as u32;
    if stat.st_size < 0 {
        return Err(Error::approval(format!(
            "descriptor-walked {label} has a negative lstat byte length"
        )));
    }
    Ok(R3NativeLauncherMetadata {
        device: stat.st_dev as u64,
        inode: stat.st_ino as u64,
        file_type: mode & libc::S_IFMT as u32,
        permission_bits: mode & 0o7777,
        byte_len: stat.st_size as u64,
    })
}

#[cfg(unix)]
fn r3_native_readlinkat(
    parent: &FixedRepositoryDescriptor,
    name: &std::ffi::OsStr,
    label: &str,
) -> Result<Vec<u8>> {
    let name = CString::new(name.as_bytes()).map_err(|_| {
        Error::approval(format!(
            "descriptor-walked {label} final path component contains an interior NUL"
        ))
    })?;
    if R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len() != 32 {
        return Err(Error::approval(
            "R3 fixed launcher payload length no longer matches the reviewed 32-byte readlink buffer",
        ));
    }
    let mut bytes = [0_u8; 33];
    let count = unsafe {
        libc::readlinkat(
            parent.directory.as_raw_fd(),
            name.as_ptr(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if count < 0 {
        return Err(Error::approval(format!(
            "could not read raw descriptor-walked {label} symlink payload: {}",
            std::io::Error::last_os_error()
        )));
    }
    let count = usize::try_from(count).map_err(|_| {
        Error::approval(format!(
            "descriptor-walked {label} raw symlink payload length cannot fit in memory"
        ))
    })?;
    if count != R3_NATIVE_TOOL_LAUNCHER_PAYLOAD.len() {
        return Err(Error::approval(format!(
            "descriptor-walked {label} raw symlink payload length differs from its fixed length"
        )));
    }
    Ok(bytes[..count].to_vec())
}

#[cfg(unix)]
fn read_r3_native_target_identity(
    file: &mut File,
    absolute_path: &Path,
    expectation: &R3NativeToolExpectation,
    label: &str,
) -> Result<R3NativeTargetIdentity> {
    if !r3_is_clean_absolute_path(absolute_path) {
        return Err(Error::approval(format!(
            "descriptor-opened {label} does not retain a clean absolute target path"
        )));
    }
    let before = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let before_identity = fixed_descriptor_identity(&before);
    let (file_type, permission_bits) = r3_native_target_type_and_permission_bits(&before, label)?;
    if before_identity.byte_len != expectation.target_byte_len {
        return Err(Error::approval(format!(
            "descriptor-opened {label} byte length differs from the fixed target length"
        )));
    }
    if permission_bits != expectation.target_permission_bits {
        return Err(Error::approval(format!(
            "descriptor-opened {label} permission bits differ from fixed 0555"
        )));
    }

    file.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label}: {error}"
        ))
    })?;
    let mut digest = DigestSha256::new();
    let mut buffer = [0_u8; R3_NATIVE_TOOL_STREAM_BUFFER_BYTES];
    let mut byte_count = 0_u64;
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            Error::approval(format!(
                "could not stream descriptor-opened {label}: {error}"
            ))
        })?;
        if read == 0 {
            break;
        }
        byte_count = byte_count.checked_add(read as u64).ok_or_else(|| {
            Error::approval(format!(
                "descriptor-opened {label} byte count overflowed while streaming"
            ))
        })?;
        if byte_count > expectation.target_byte_len {
            return Err(Error::approval(format!(
                "descriptor-opened {label} exceeds its exact fixed byte length while streaming"
            )));
        }
        digest.update(&buffer[..read]);
    }
    let after = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not re-inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let after_identity = fixed_descriptor_identity(&after);
    let (after_file_type, after_permission_bits) =
        r3_native_target_type_and_permission_bits(&after, label)?;
    if byte_count != expectation.target_byte_len
        || after_identity != before_identity
        || after_file_type != file_type
        || after_permission_bits != permission_bits
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} changed or stopped matching its fixed regular-file identity while streamed"
        )));
    }
    let sha256 = approval_sha256(
        format!("{:x}", digest.finalize()),
        &format!("descriptor-opened {label} SHA-256"),
    )?;
    if sha256 != expectation.target_sha256 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} SHA-256 differs from the fixed resolved target digest"
        )));
    }
    Ok(R3NativeTargetIdentity {
        descriptor: before_identity,
        file_type,
        permission_bits,
        absolute_path: absolute_path.to_path_buf(),
        sha256,
    })
}

#[cfg(unix)]
fn r3_native_target_type_and_permission_bits(
    metadata: &fs::Metadata,
    label: &str,
) -> Result<(u32, u32)> {
    let file_type = metadata.mode() & libc::S_IFMT as u32;
    if file_type != libc::S_IFREG as u32 || !metadata.is_file() {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a regular executable target file"
        )));
    }
    Ok((file_type, metadata.mode() & 0o7777))
}

#[cfg(unix)]
fn require_r3_file_cloexec(file: &File, label: &str) -> Result<()> {
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFD) };
    if flags < 0 {
        return Err(Error::approval(format!(
            "could not inspect descriptor-opened {label} close-on-exec flags: {}",
            std::io::Error::last_os_error()
        )));
    }
    if flags & libc::FD_CLOEXEC == 0 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} does not have FD_CLOEXEC set"
        )));
    }
    Ok(())
}

/// A retained required directory below the provisioned source root.  The
/// path is private and descriptor-relative; it cannot be reused as a general
/// source-selection handle.
#[cfg(unix)]
struct R3ProvisionedSourceDirectory {
    relative_path: RelativePath,
    directory: FixedRepositoryDescriptor,
    identity: R3DirectoryIdentity,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3ProvisionedSourceFileIdentity {
    descriptor: FixedDescriptorIdentity,
    file_type: u32,
    link_count: u64,
    sha256: Sha256,
}

#[cfg(unix)]
struct R3ProvisionedSourceFile {
    entry: R3ProvisionedSourceEntry,
    file: File,
    identity: R3ProvisionedSourceFileIdentity,
}

/// Private retained state for the exact provisioned native-source candidate
/// tree.  It validates files through descriptor-relative no-follow opens and
/// exposes no source recipe, snapshot, child, label, receipt, or report API.
#[cfg(unix)]
struct R3ProvisionedSourceRoot {
    policy: R3ProvisionedSourcePolicy,
    repository: FixedRepositoryDescriptor,
    repository_identity: R3DirectoryIdentity,
    root: FixedRepositoryDescriptor,
    root_identity: R3DirectoryIdentity,
    directories: Vec<R3ProvisionedSourceDirectory>,
    files: Vec<R3ProvisionedSourceFile>,
}

#[cfg(unix)]
impl R3ProvisionedSourceRoot {
    fn retain(
        repository: &FixedRepositoryDescriptor,
        policy: R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        let repository = repository.duplicate("retained R3 provisioned-source repository")?;
        require_r3_file_cloexec(
            &repository.directory,
            "retained R3 provisioned-source repository",
        )?;
        let repository_identity =
            r3_directory_identity(&repository, "retained R3 provisioned-source repository")?;
        let root = r3_open_relative_directory(
            &repository,
            &policy.provisioned_root_relative_path,
            "retained R3 provisioned-source root",
        )?;
        require_r3_file_cloexec(&root.directory, "retained R3 provisioned-source root")?;
        let root_identity = r3_directory_identity(&root, "retained R3 provisioned-source root")?;

        let directories = r3_retain_provisioned_source_directories(&root, &policy)?;
        r3_validate_provisioned_source_tree_shape(&root, &policy, &directories)?;

        let mut files = Vec::with_capacity(policy.entries.len());
        let mut observed_total_byte_len = 0_u64;
        for entry in &policy.entries {
            let mut file = root.open_fixed_regular_file(
                &entry.relative_path,
                &format!(
                    "retained R3 provisioned source {}",
                    entry.relative_path.as_str()
                ),
            )?;
            require_r3_file_cloexec(
                &file,
                &format!(
                    "retained R3 provisioned source {}",
                    entry.relative_path.as_str()
                ),
            )?;
            let identity = read_r3_provisioned_source_file_identity(
                &mut file,
                entry,
                &format!(
                    "retained R3 provisioned source {}",
                    entry.relative_path.as_str()
                ),
            )?;
            observed_total_byte_len = observed_total_byte_len
                .checked_add(identity.descriptor.byte_len)
                .ok_or_else(|| {
                    Error::approval(
                        "retained R3 provisioned-source byte total overflows".to_owned(),
                    )
                })?;
            files.push(R3ProvisionedSourceFile {
                entry: entry.clone(),
                file,
                identity,
            });
        }
        if observed_total_byte_len != policy.total_byte_len
            || r3_provisioned_source_root_content_sha256(
                &files
                    .iter()
                    .map(|file| R3ProvisionedSourceEntry {
                        relative_path: file.entry.relative_path.clone(),
                        byte_len: file.identity.descriptor.byte_len,
                        sha256: file.identity.sha256.clone(),
                    })
                    .collect::<Vec<_>>(),
            )? != policy.root_content_sha256
        {
            return Err(Error::approval(
                "descriptor-opened R3 provisioned source tree differs from its fixed content commitment"
                    .to_owned(),
            ));
        }

        let retained = Self {
            policy,
            repository,
            repository_identity,
            root,
            root_identity,
            directories,
            files,
        };
        retained.require_descriptors_cloexec()?;
        Ok(retained)
    }

    #[cfg(test)]
    fn retain_for_test(
        repository: &FixedRepositoryDescriptor,
        policy: R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        Self::retain(repository, policy)
    }

    /// Check the held descriptors first, then rebuild the same private tree
    /// through a fresh no-follow absolute repository walk.  This catches both
    /// in-place mutation and equal-byte replacement without authorizing any
    /// workflow action.
    fn recheck(&mut self) -> Result<()> {
        self.require_descriptors_cloexec()?;
        require_r3_directory_identity(
            &self.repository,
            &self.repository_identity,
            "retained R3 provisioned-source repository",
        )?;
        require_r3_directory_identity(
            &self.root,
            &self.root_identity,
            "retained R3 provisioned-source root",
        )?;
        for directory in &self.directories {
            require_r3_directory_identity(
                &directory.directory,
                &directory.identity,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
        }
        for file in &mut self.files {
            let held = read_r3_provisioned_source_file_identity(
                &mut file.file,
                &file.entry,
                &format!(
                    "retained R3 provisioned source {}",
                    file.entry.relative_path.as_str()
                ),
            )?;
            if held != file.identity {
                return Err(Error::approval(format!(
                    "retained R3 provisioned source {} identity changed after retention",
                    file.entry.relative_path.as_str()
                )));
            }
        }

        let fresh_repository = FixedRepositoryDescriptor::open_absolute_no_follow(
            &self.repository.path,
            "fresh R3 provisioned-source repository",
        )?;
        require_r3_file_cloexec(
            &fresh_repository.directory,
            "fresh R3 provisioned-source repository",
        )?;
        require_r3_directory_identity(
            &fresh_repository,
            &self.repository_identity,
            "fresh R3 provisioned-source repository",
        )?;
        let fresh = Self::retain(&fresh_repository, self.policy.clone())?;
        if !self.has_same_identity_as(&fresh) {
            return Err(Error::approval(
                "fresh R3 provisioned-source path identity changed after retention".to_owned(),
            ));
        }
        Ok(())
    }

    fn require_descriptors_cloexec(&self) -> Result<()> {
        require_r3_file_cloexec(
            &self.repository.directory,
            "retained R3 provisioned-source repository",
        )?;
        require_r3_file_cloexec(&self.root.directory, "retained R3 provisioned-source root")?;
        for directory in &self.directories {
            require_r3_file_cloexec(
                &directory.directory.directory,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
        }
        for file in &self.files {
            require_r3_file_cloexec(
                &file.file,
                &format!(
                    "retained R3 provisioned source {}",
                    file.entry.relative_path.as_str()
                ),
            )?;
        }
        Ok(())
    }

    fn has_same_identity_as(&self, other: &Self) -> bool {
        self.policy == other.policy
            && self.repository_identity == other.repository_identity
            && self.root_identity == other.root_identity
            && self.directories.len() == other.directories.len()
            && self.files.len() == other.files.len()
            && self
                .directories
                .iter()
                .zip(&other.directories)
                .all(|(left, right)| {
                    left.relative_path == right.relative_path && left.identity == right.identity
                })
            && self
                .files
                .iter()
                .zip(&other.files)
                .all(|(left, right)| left.entry == right.entry && left.identity == right.identity)
    }
}

/// Production has no caller-selected source root.  Later admission slices may
/// compose this private binding with the other reviewed R3 gates, but this
/// helper itself cannot reserve a label or launch a process.
#[cfg(unix)]
fn retain_r3_provisioned_source_root(
    repository: &FixedRepositoryDescriptor,
) -> Result<R3ProvisionedSourceRoot> {
    R3ProvisionedSourceRoot::retain(repository, r3_provisioned_source_policy()?)
}

/// Private, Unix-only result of the one reviewed preparation step.  It owns
/// the descriptor-held clean source tree and its fixed seven-field binding,
/// but has no label, child, snapshot, receipt, or serialization operation.
#[cfg(unix)]
struct NativeSourceProvisioningV1 {
    // This is the fixed literal selected during provisioning, retained apart
    // from the future binding so a binding mutation cannot silently change
    // the one reviewed audited-origin identity.
    expected_audited_source_origin_root_relative_path: String,
    binding: NativeSourceProvisioningBindingV1,
    provisioned_root: R3ProvisionedSourceRoot,
}

/// Section 6 step 3 must prove the committed `G` relation before this
/// one-time preparation can write anything.  Do not replace this with a raw
/// `git` or `Command` call: the future bounded Git runner must establish the
/// direct HEAD commit, clean index, groups-1–4-only tracked delta, and exact
/// six-file G-tree relation with its approved executable, environment, argv,
/// timeout, and output bounds.
#[cfg(unix)]
fn r3_require_native_source_provisioning_g_integration() -> Result<()> {
    Err(Error::approval(
        R3_NATIVE_SOURCE_PROVISIONING_G_INTEGRATION_REFUSAL,
    ))
}

#[cfg(test)]
enum R3ProvisioningTestFault {
    FailAfterCopiedEntry(usize),
    ReplaceRootAfterCopiedEntry(usize),
}

#[cfg(unix)]
impl NativeSourceProvisioningV1 {
    /// Production selects only the fixed audited origin and exact twelve-row
    /// source policy.  A later reviewed admission slice supplies the private
    /// release-derived repository descriptor; no caller supplies a source path
    /// or file list.
    fn provision(repository: &FixedRepositoryDescriptor) -> Result<Self> {
        let audited_origin = r3_fixed_audited_source_origin_relative_path()?;
        let policy = r3_provisioned_source_policy()?;
        #[cfg(test)]
        {
            Self::provision_with_policy(
                repository,
                R3_AUDITED_SOURCE_ORIGIN_ROOT_RELATIVE_PATH_LITERAL,
                audited_origin,
                policy,
                None,
            )
        }
        #[cfg(not(test))]
        {
            Self::provision_with_policy(
                repository,
                R3_AUDITED_SOURCE_ORIGIN_ROOT_RELATIVE_PATH_LITERAL,
                audited_origin,
                policy,
            )
        }
    }

    #[cfg(test)]
    fn provision_for_test(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        policy: R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        Self::provision_with_policy(
            repository,
            audited_origin_literal,
            r3_parse_provisioned_root_literal(
                audited_origin_literal,
                "test-only R3 audited-source origin",
            )?,
            policy,
            None,
        )
    }

    #[cfg(test)]
    fn provision_for_test_with_fault(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        policy: R3ProvisionedSourcePolicy,
        mut fault: R3ProvisioningTestFault,
    ) -> Result<Self> {
        Self::provision_with_policy(
            repository,
            audited_origin_literal,
            r3_parse_provisioned_root_literal(
                audited_origin_literal,
                "test-only R3 audited-source origin",
            )?,
            policy,
            Some(&mut fault),
        )
    }

    #[cfg(test)]
    fn provision_with_policy(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        audited_origin_relative_path: RelativePath,
        policy: R3ProvisionedSourcePolicy,
        mut test_fault: Option<&mut R3ProvisioningTestFault>,
    ) -> Result<Self> {
        Self::provision_with_policy_inner(
            repository,
            audited_origin_literal,
            audited_origin_relative_path,
            policy,
            &mut test_fault,
        )
    }

    #[cfg(not(test))]
    fn provision_with_policy(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        audited_origin_relative_path: RelativePath,
        policy: R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        Self::provision_with_policy_inner(
            repository,
            audited_origin_literal,
            audited_origin_relative_path,
            policy,
        )
    }

    #[cfg(test)]
    fn provision_with_policy_inner(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        audited_origin_relative_path: RelativePath,
        policy: R3ProvisionedSourcePolicy,
        test_fault: &mut Option<&mut R3ProvisioningTestFault>,
    ) -> Result<Self> {
        Self::provision_with_policy_body(
            repository,
            audited_origin_literal,
            audited_origin_relative_path,
            policy,
            test_fault,
        )
    }

    #[cfg(not(test))]
    fn provision_with_policy_inner(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        audited_origin_relative_path: RelativePath,
        policy: R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        Self::provision_with_policy_body(
            repository,
            audited_origin_literal,
            audited_origin_relative_path,
            policy,
        )
    }

    #[cfg(test)]
    fn provision_with_policy_body(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        audited_origin_relative_path: RelativePath,
        policy: R3ProvisionedSourcePolicy,
        test_fault: &mut Option<&mut R3ProvisioningTestFault>,
    ) -> Result<Self> {
        r3_provision_native_source_with_policy(
            repository,
            audited_origin_literal,
            audited_origin_relative_path,
            policy,
            test_fault,
        )
    }

    #[cfg(not(test))]
    fn provision_with_policy_body(
        repository: &FixedRepositoryDescriptor,
        audited_origin_literal: &str,
        audited_origin_relative_path: RelativePath,
        policy: R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        r3_provision_native_source_with_policy(
            repository,
            audited_origin_literal,
            audited_origin_relative_path,
            policy,
        )
    }

    /// Recheck only the completed clean-root binding.  The audited origin is
    /// deliberately not a runtime input and is never revisited after this
    /// one-time preparation capability has been produced.
    fn recheck(&mut self) -> Result<()> {
        self.provisioned_root.recheck()?;
        if self.binding.audited_source_origin_root_relative_path
            != self.expected_audited_source_origin_root_relative_path
            || self.binding.provisioned_source_root_relative_path
                != self.provisioned_root.policy.provisioned_root_literal
            || self.binding.source_entry_count != self.provisioned_root.policy.entries.len()
            || self.binding.source_total_byte_len != self.provisioned_root.policy.total_byte_len
            || self.binding.post_provision_content_sha256
                != self.provisioned_root.policy.root_content_sha256
            || self.binding.post_provision_root_directory_identity
                != self.provisioned_root.root_identity
            || self.binding.state != R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE
        {
            return Err(Error::approval(
                "R3 native-source provisioning binding no longer matches its retained clean root"
                    .to_owned(),
            ));
        }
        Ok(())
    }

    /// Persist the exact private binding at the one fixed repository path.
    /// This method has no caller-selected path and no admission side effect.
    fn persist_binding(&mut self) -> Result<NativeSourceProvisioningBindingV1> {
        let record_relative_path = r3_fixed_native_source_provisioning_binding_relative_path()?;
        #[cfg(test)]
        {
            self.persist_binding_at(&record_relative_path, None)
        }
        #[cfg(not(test))]
        {
            self.persist_binding_at(&record_relative_path)
        }
    }

    #[cfg(test)]
    fn persist_binding_for_test(
        &mut self,
        record_relative_path: &RelativePath,
    ) -> Result<NativeSourceProvisioningBindingV1> {
        self.persist_binding_at(record_relative_path, None)
    }

    #[cfg(test)]
    fn persist_binding_for_test_with_fault(
        &mut self,
        record_relative_path: &RelativePath,
        mut fault: R3ProvisioningBindingPersistenceTestFault,
    ) -> Result<NativeSourceProvisioningBindingV1> {
        self.persist_binding_at(record_relative_path, Some(&mut fault))
    }

    #[cfg(test)]
    fn persist_binding_at(
        &mut self,
        record_relative_path: &RelativePath,
        test_fault: Option<&mut R3ProvisioningBindingPersistenceTestFault>,
    ) -> Result<NativeSourceProvisioningBindingV1> {
        self.recheck()?;
        r3_persist_native_source_provisioning_binding(
            &self.provisioned_root.repository,
            record_relative_path,
            &self.binding,
            test_fault,
        )
    }

    #[cfg(not(test))]
    fn persist_binding_at(
        &mut self,
        record_relative_path: &RelativePath,
    ) -> Result<NativeSourceProvisioningBindingV1> {
        self.recheck()?;
        r3_persist_native_source_provisioning_binding(
            &self.provisioned_root.repository,
            record_relative_path,
            &self.binding,
        )
    }

    /// The later real preparation entrypoint is intentionally argument-free.
    /// Until the bounded G-proof runner exists, its first operation is the
    /// no-write refusal above; it must not open a repository, origin, or
    /// destination first.
    fn provision_persist_and_post_prove_from_manifest_dir() -> Result<()> {
        r3_require_native_source_provisioning_g_integration()?;
        let mut provisioning = {
            let repository = FixedRepositoryDescriptor::open_absolute_no_follow(
                Path::new(env!("CARGO_MANIFEST_DIR")),
                "fixed R3 native-source provisioning repository",
            )?;
            Self::provision(&repository)?
        };
        let frozen_binding = provisioning.persist_binding()?;
        provisioning.post_provision_proof(frozen_binding)
    }

    fn post_provision_proof(self, frozen_binding: NativeSourceProvisioningBindingV1) -> Result<()> {
        self.post_provision_proof_after_reopen(
            frozen_binding,
            Path::new(env!("CARGO_MANIFEST_DIR")),
        )
    }

    #[cfg(test)]
    fn post_provision_proof_for_test(
        self,
        frozen_binding: NativeSourceProvisioningBindingV1,
        repository_root: &Path,
    ) -> Result<()> {
        self.post_provision_proof_after_reopen(frozen_binding, repository_root)
    }

    /// Recheck the known-dirty origin while the preparation descriptors are
    /// still held, then deliberately drop all of them and prove the clean tree
    /// again through a fresh no-follow repository-root walk.  The new root is
    /// compared with the bytes that were reopened from the just-persisted
    /// canonical binding rather than with a caller object.
    fn post_provision_proof_after_reopen(
        mut self,
        frozen_binding: NativeSourceProvisioningBindingV1,
        repository_root: &Path,
    ) -> Result<()> {
        r3_validate_native_source_provisioning_binding_shape(&frozen_binding)?;
        self.recheck()?;

        let audited_origin_literal = self
            .expected_audited_source_origin_root_relative_path
            .clone();
        let audited_origin_relative_path = r3_parse_provisioned_root_literal(
            &audited_origin_literal,
            "post-provision R3 audited-source origin",
        )?;
        let policy = self.provisioned_root.policy.clone();
        {
            let mut origin = R3AuditedSourceOrigin::retain(
                &self.provisioned_root.repository,
                &audited_origin_relative_path,
                &policy,
            )?;
            origin.recheck(
                &self.provisioned_root.repository,
                &audited_origin_relative_path,
            )?;
        }

        // No descriptor held by the provisioning procedure, including its
        // retained repository root, survives the independent reopen below.
        drop(self);
        let reopened_repository = FixedRepositoryDescriptor::open_absolute_no_follow(
            repository_root,
            "post-provision fresh R3 repository",
        )?;
        let mut reopened_root = R3ProvisionedSourceRoot::retain(&reopened_repository, policy)?;
        reopened_root.recheck()?;
        r3_require_frozen_native_source_provisioning_binding(
            &frozen_binding,
            &audited_origin_literal,
            &reopened_root,
        )
    }
}

/// A private descriptor-owned working copy of the fixed provisioned source
/// tree.  It has no admission, workflow, child, journal, or public-report
/// operation.  A later slice alone may attach it to the R3 lifecycle.
#[cfg(unix)]
struct NativeSourceSnapshotV1 {
    policy: NativeSourceSnapshotPolicyV1,
    provisioned_root: R3ProvisionedSourceRoot,
    snapshot_parent: FixedRepositoryDescriptor,
    snapshot_parent_identity: R3DirectoryIdentity,
    snapshot_root: R3ProvisionedSourceRoot,
    owned_snapshot: R3OwnedProvisionedSourceRoot,
    binding: NativeSourceSnapshotBindingV1,
}

#[cfg(unix)]
impl NativeSourceSnapshotV1 {
    /// Production policy selection is fixed.  This private constructor is not
    /// wired to admission or an entrypoint, so it cannot create a real snapshot
    /// unless a later reviewed capability already retained the exact source root.
    fn create(provisioned_root: R3ProvisionedSourceRoot) -> Result<Self> {
        r3_create_native_source_snapshot_with_policy_common(
            provisioned_root,
            NativeSourceSnapshotPolicyV1::fixed()?,
            |_copied_entries, _owned| Ok(()),
        )
    }

    #[cfg(test)]
    fn create_for_test(
        provisioned_root: R3ProvisionedSourceRoot,
        policy: NativeSourceSnapshotPolicyV1,
    ) -> Result<Self> {
        r3_create_native_source_snapshot_with_policy_common(
            provisioned_root,
            policy,
            |_copied_entries, _owned| Ok(()),
        )
    }

    #[cfg(test)]
    fn create_for_test_with_fault(
        provisioned_root: R3ProvisionedSourceRoot,
        policy: NativeSourceSnapshotPolicyV1,
        fault: R3NativeSourceSnapshotTestFault,
    ) -> Result<Self> {
        r3_create_native_source_snapshot_with_policy_common(
            provisioned_root,
            policy,
            |copied_entries, owned| {
                r3_apply_native_source_snapshot_test_fault(&fault, copied_entries, owned)
            },
        )
    }

    /// Recheck only the retained fixed source tree and the private working
    /// copy.  This does not reserve a label, run a child, or publish a result.
    fn recheck(&mut self) -> Result<()> {
        self.policy
            .require_matches_source_policy(&self.provisioned_root.policy)?;
        let snapshot_relative_path = self.policy.snapshot_relative_path()?;
        let (snapshot_parent_relative_path, snapshot_leaf) =
            r3_relative_parent_and_leaf(&snapshot_relative_path, "R3 source snapshot root")?;
        let snapshot_parent_relative_path = snapshot_parent_relative_path.ok_or_else(|| {
            Error::approval(
                "R3 source snapshot root must have the fixed scratch/cell-current parent"
                    .to_owned(),
            )
        })?;
        require_r3_file_cloexec(
            &self.snapshot_parent.directory,
            "retained R3 source snapshot scratch/cell-current parent",
        )?;
        require_r3_directory_identity(
            &self.snapshot_parent,
            &self.snapshot_parent_identity,
            "retained R3 source snapshot scratch/cell-current parent",
        )?;
        let fresh_parent = r3_open_relative_directory(
            &self.snapshot_root.repository,
            &snapshot_parent_relative_path,
            "fresh R3 source snapshot scratch/cell-current parent",
        )?;
        require_r3_file_cloexec(
            &fresh_parent.directory,
            "fresh R3 source snapshot scratch/cell-current parent",
        )?;
        require_r3_directory_identity(
            &fresh_parent,
            &self.snapshot_parent_identity,
            "fresh R3 source snapshot scratch/cell-current parent",
        )?;
        let fresh_snapshot =
            fresh_parent.open_directory_child(&snapshot_leaf, "fresh R3 source snapshot root")?;
        require_r3_directory_identity(
            &fresh_snapshot,
            &self.snapshot_root.root_identity,
            "fresh R3 source snapshot root",
        )?;

        self.provisioned_root.recheck()?;
        self.snapshot_root.recheck()?;
        self.owned_snapshot.verify_owned_identity()?;
        self.require_binding_complete()
    }

    fn require_binding_complete(&self) -> Result<()> {
        r3_require_native_source_snapshot_binding_complete(
            &self.policy,
            &self.provisioned_root,
            &self.snapshot_parent_identity,
            &self.snapshot_root,
            &self.binding,
        )
    }

    /// Remove only a descriptor-proved snapshot that this capability created.
    /// The returned private binding records the terminal cleanup outcome only
    /// after the parent has been synced and freshly reopened as absent.
    fn cleanup(mut self) -> Result<NativeSourceSnapshotBindingV1> {
        self.recheck()?;
        let mut cleanup_binding = self.binding.clone();
        let expected_cleanup_outcome = self.policy.required_cleanup_outcome.clone();
        let parent_path = self.owned_snapshot.parent.path.clone();
        let parent_identity = self.owned_snapshot.parent_identity.clone();
        let root_leaf = self.owned_snapshot.root_leaf.clone();
        let NativeSourceSnapshotV1 {
            provisioned_root,
            snapshot_parent,
            snapshot_root,
            owned_snapshot,
            ..
        } = self;
        // Close the extra retained snapshot descriptors before the owned
        // cleanup walks the exact files and directories it created.
        drop(provisioned_root);
        drop(snapshot_parent);
        drop(snapshot_root);
        owned_snapshot.cleanup()?;

        let reopened_parent = FixedRepositoryDescriptor::open_absolute_no_follow(
            &parent_path,
            "reopened R3 source snapshot scratch/cell-current parent after cleanup",
        )?;
        require_r3_file_cloexec(
            &reopened_parent.directory,
            "reopened R3 source snapshot scratch/cell-current parent after cleanup",
        )?;
        require_r3_directory_identity(
            &reopened_parent,
            &parent_identity,
            "reopened R3 source snapshot scratch/cell-current parent after cleanup",
        )?;
        r3_require_absent_child(
            &reopened_parent,
            &root_leaf,
            "R3 source snapshot root after cleanup",
        )?;
        cleanup_binding.state = expected_cleanup_outcome;
        Ok(cleanup_binding)
    }
}

#[cfg(unix)]
fn r3_require_native_source_snapshot_binding_complete(
    policy: &NativeSourceSnapshotPolicyV1,
    provisioned_root: &R3ProvisionedSourceRoot,
    snapshot_parent_identity: &R3DirectoryIdentity,
    snapshot_root: &R3ProvisionedSourceRoot,
    binding: &NativeSourceSnapshotBindingV1,
) -> Result<()> {
    policy.require_matches_source_policy(&provisioned_root.policy)?;
    let expected_snapshot_tree_policy = policy.snapshot_tree_policy(&provisioned_root.policy)?;
    if snapshot_root.policy != expected_snapshot_tree_policy
        || provisioned_root.root_identity != binding.post_provision_root_directory_identity
        || snapshot_root.root_identity != binding.snapshot_directory_identity
        || provisioned_root.root_identity.device != snapshot_parent_identity.device
        || snapshot_root.root_identity.device != snapshot_parent_identity.device
        || binding.provisioned_source_root_relative_path
            != policy.provisioned_source_root_relative_path
        || binding.source_root_content_sha256 != policy.source_root_content_sha256
        || binding.source_snapshot_root_relative_path != policy.source_snapshot_root_relative_path
        || binding.source_entry_count != policy.source_entry_count
        || binding.snapshot_total_byte_len != policy.snapshot_total_byte_len
        || binding.snapshot_content_sha256 != policy.source_root_content_sha256
        || binding.state != policy.required_state_at_admission
    {
        return Err(Error::approval(
            "retained R3 native-source snapshot differs from its fixed private binding".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
enum R3NativeSourceSnapshotTestFault {
    FailAfterCopiedEntry(usize),
    ReplaceSnapshotAfterCopiedEntry(usize),
}

#[cfg(unix)]
fn r3_create_native_source_snapshot_with_policy_common(
    mut provisioned_root: R3ProvisionedSourceRoot,
    policy: NativeSourceSnapshotPolicyV1,
    mut after_copied_entry: impl FnMut(usize, &R3OwnedProvisionedSourceRoot) -> Result<()>,
) -> Result<NativeSourceSnapshotV1> {
    policy.require_matches_source_policy(&provisioned_root.policy)?;
    let snapshot_tree_policy = policy.snapshot_tree_policy(&provisioned_root.policy)?;
    let snapshot_relative_path = policy.snapshot_relative_path()?;
    let (snapshot_parent_relative_path, snapshot_leaf) =
        r3_relative_parent_and_leaf(&snapshot_relative_path, "R3 source snapshot root")?;
    let snapshot_parent_relative_path = snapshot_parent_relative_path.ok_or_else(|| {
        Error::approval(
            "R3 source snapshot root must have the fixed scratch/cell-current parent".to_owned(),
        )
    })?;
    let snapshot_parent = r3_open_relative_directory(
        &provisioned_root.repository,
        &snapshot_parent_relative_path,
        "R3 source snapshot scratch/cell-current parent",
    )?;
    require_r3_file_cloexec(
        &snapshot_parent.directory,
        "R3 source snapshot scratch/cell-current parent",
    )?;
    let snapshot_parent_identity = r3_directory_identity(
        &snapshot_parent,
        "R3 source snapshot scratch/cell-current parent",
    )?;
    // This is deliberately before the first source recheck and any output
    // creation.  A preexisting directory, file, symlink, dangling symlink, or
    // FIFO is refused and left entirely untouched.
    r3_require_absent_child(&snapshot_parent, &snapshot_leaf, "R3 source snapshot root")?;

    provisioned_root.recheck()?;
    if provisioned_root.root_identity.device != snapshot_parent_identity.device {
        return Err(Error::approval(
            "R3 provisioned source root and scratch/cell-current snapshot parent are on different devices"
                .to_owned(),
        ));
    }
    let mut owned_snapshot = Some(R3OwnedProvisionedSourceRoot::create(
        &snapshot_parent,
        snapshot_leaf.clone(),
    )?);
    let result = (|| -> Result<NativeSourceSnapshotV1> {
        {
            let owned_snapshot = owned_snapshot
                .as_mut()
                .expect("the just-created R3 source snapshot remains available for cleanup");
            r3_sync_directory(
                &owned_snapshot.parent,
                "R3 source snapshot scratch/cell-current parent after exclusive creation",
            )?;
            owned_snapshot.create_required_directories(&provisioned_root.policy)?;
            for (ordinal, source) in provisioned_root.files.iter_mut().enumerate() {
                owned_snapshot.copy_exact_source(source)?;
                after_copied_entry(ordinal + 1, owned_snapshot)?;
            }
            provisioned_root.recheck()?;
            owned_snapshot.require_completed_output_identities()?;
            owned_snapshot.sync_complete_tree()?;
            owned_snapshot.verify_owned_identity()?;
        }

        let mut snapshot_root =
            R3ProvisionedSourceRoot::retain(&provisioned_root.repository, snapshot_tree_policy)?;
        snapshot_root.recheck()?;
        let owned_snapshot_identity = owned_snapshot
            .as_ref()
            .expect("the completed R3 source snapshot remains available for identity comparison")
            .root_identity
            .clone();
        if snapshot_root.root_identity != owned_snapshot_identity {
            return Err(Error::approval(
                "final R3 source snapshot identity differs from the owned creation descriptor"
                    .to_owned(),
            ));
        }
        let binding = NativeSourceSnapshotBindingV1 {
            provisioned_source_root_relative_path: policy
                .provisioned_source_root_relative_path
                .clone(),
            post_provision_root_directory_identity: provisioned_root.root_identity.clone(),
            source_root_content_sha256: policy.source_root_content_sha256.clone(),
            source_snapshot_root_relative_path: policy.source_snapshot_root_relative_path.clone(),
            snapshot_directory_identity: snapshot_root.root_identity.clone(),
            source_entry_count: policy.source_entry_count,
            snapshot_total_byte_len: policy.snapshot_total_byte_len,
            snapshot_content_sha256: snapshot_root.policy.root_content_sha256.clone(),
            state: policy.required_state_at_admission.clone(),
        };
        r3_require_native_source_snapshot_binding_complete(
            &policy,
            &provisioned_root,
            &snapshot_parent_identity,
            &snapshot_root,
            &binding,
        )?;
        // Every fallible validation happens before this transfer.  If it fails,
        // the `Some` branch below still owns the exact partial tree and removes
        // only its descriptor-proved entries.
        let owned_snapshot = owned_snapshot
            .take()
            .expect("the completed R3 source snapshot transfers exactly once");
        Ok(NativeSourceSnapshotV1 {
            policy,
            provisioned_root,
            snapshot_parent,
            snapshot_parent_identity,
            snapshot_root,
            owned_snapshot,
            binding,
        })
    })();
    match result {
        Ok(snapshot) => Ok(snapshot),
        Err(snapshot_error) => match owned_snapshot
            .take()
            .expect("a failed R3 source snapshot creation still owns its partial tree")
            .cleanup()
        {
            Ok(()) => Err(snapshot_error),
            Err(cleanup_error) => Err(Error::approval(format!(
                "R3 native-source snapshot creation failed: {snapshot_error}; owned partial snapshot cleanup did not establish absence: {cleanup_error}"
            ))),
        },
    }
}

#[cfg(test)]
fn r3_apply_native_source_snapshot_test_fault(
    fault: &R3NativeSourceSnapshotTestFault,
    copied_entries: usize,
    owned: &R3OwnedProvisionedSourceRoot,
) -> Result<()> {
    match *fault {
        R3NativeSourceSnapshotTestFault::FailAfterCopiedEntry(expected)
            if copied_entries == expected =>
        {
            Err(Error::approval(
                "injected R3 native-source snapshot failure after a copied entry".to_owned(),
            ))
        }
        R3NativeSourceSnapshotTestFault::ReplaceSnapshotAfterCopiedEntry(expected)
            if copied_entries == expected =>
        {
            let moved = owned
                .parent
                .path
                .join(format!(".{}-moved-for-test", owned.root_leaf));
            fs::rename(&owned.root.path, &moved).map_err(|error| {
                Error::approval(format!(
                    "could not inject a replacement for the owned R3 source snapshot: {error}"
                ))
            })?;
            fs::create_dir(&owned.root.path).map_err(|error| {
                Error::approval(format!(
                    "could not create an injected replacement R3 source snapshot: {error}"
                ))
            })?;
            fs::write(
                owned.root.path.join("foreign-replacement"),
                b"foreign replacement\n",
            )
            .map_err(|error| {
                Error::approval(format!(
                    "could not populate the injected replacement R3 source snapshot: {error}"
                ))
            })?;
            Err(Error::approval(
                "injected R3 native-source snapshot replacement".to_owned(),
            ))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
enum R3ProvisioningBindingPersistenceTestFault {
    FailAfterRecordAndParentSync,
}

#[cfg(unix)]
fn r3_parse_provisioned_root_literal(literal: &str, label: &str) -> Result<RelativePath> {
    let path = literal.strip_suffix('/').ok_or_else(|| {
        Error::approval(format!(
            "{label} root literal must end with exactly one slash"
        ))
    })?;
    if path.is_empty() || path.ends_with('/') {
        return Err(Error::approval(format!(
            "{label} root literal must contain one canonical nonempty relative path"
        )));
    }
    RelativePath::try_new(path.to_owned(), &format!("{label} root relative path"))
        .map_err(|error| Error::approval(format!("{label} root is invalid: {error}")))
}

#[cfg(unix)]
fn r3_fixed_audited_source_origin_relative_path() -> Result<RelativePath> {
    let path = r3_parse_provisioned_root_literal(
        R3_AUDITED_SOURCE_ORIGIN_ROOT_RELATIVE_PATH_LITERAL,
        "fixed R3 audited-source origin",
    )?;
    if path.as_str() != R3_AUDITED_SOURCE_ORIGIN_ROOT_RELATIVE_PATH {
        return Err(Error::approval(
            "fixed R3 audited-source origin literal does not match its canonical path".to_owned(),
        ));
    }
    Ok(path)
}

#[cfg(unix)]
fn r3_fixed_native_source_provisioning_binding_relative_path() -> Result<RelativePath> {
    let path = RelativePath::try_new(
        R3_NATIVE_SOURCE_PROVISIONING_BINDING_RELATIVE_PATH.to_owned(),
        "fixed R3 native-source provisioning binding record",
    )
    .map_err(|error| {
        Error::approval(format!(
            "fixed R3 native-source provisioning binding record is invalid: {error}"
        ))
    })?;
    let provisioned_root_prefix = format!("{R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH}/");
    if path.as_str() == R3_PROVISIONED_SOURCE_ROOT_RELATIVE_PATH
        || path.as_str().starts_with(&provisioned_root_prefix)
    {
        return Err(Error::approval(
            "fixed R3 native-source provisioning binding record must remain outside the clean candidate root"
                .to_owned(),
        ));
    }
    Ok(path)
}

/// Exact descriptor-held files from the known-dirty audit store.  The origin
/// is read only through the twelve fixed paths and never enumerated, cleaned,
/// or made available as a child input.
#[cfg(unix)]
struct R3AuditedSourceOrigin {
    root: FixedRepositoryDescriptor,
    root_identity: R3DirectoryIdentity,
    files: Vec<R3ProvisionedSourceFile>,
}

#[cfg(unix)]
impl R3AuditedSourceOrigin {
    fn retain(
        repository: &FixedRepositoryDescriptor,
        relative_path: &RelativePath,
        policy: &R3ProvisionedSourcePolicy,
    ) -> Result<Self> {
        let root =
            r3_open_relative_directory(repository, relative_path, "R3 audited-source origin")?;
        require_r3_file_cloexec(&root.directory, "R3 audited-source origin")?;
        let root_identity = r3_directory_identity(&root, "R3 audited-source origin")?;
        let mut files = Vec::with_capacity(policy.entries.len());
        for entry in &policy.entries {
            let mut file = root.open_fixed_regular_file(
                &entry.relative_path,
                &format!("R3 audited-source origin {}", entry.relative_path.as_str()),
            )?;
            require_r3_file_cloexec(
                &file,
                &format!("R3 audited-source origin {}", entry.relative_path.as_str()),
            )?;
            let identity = read_r3_provisioned_source_file_identity(
                &mut file,
                entry,
                &format!("R3 audited-source origin {}", entry.relative_path.as_str()),
            )?;
            files.push(R3ProvisionedSourceFile {
                entry: entry.clone(),
                file,
                identity,
            });
        }
        let mut retained = Self {
            root,
            root_identity,
            files,
        };
        retained.recheck(repository, relative_path)?;
        Ok(retained)
    }

    fn recheck(
        &mut self,
        repository: &FixedRepositoryDescriptor,
        relative_path: &RelativePath,
    ) -> Result<()> {
        require_r3_file_cloexec(&self.root.directory, "retained R3 audited-source origin")?;
        require_r3_directory_identity(
            &self.root,
            &self.root_identity,
            "retained R3 audited-source origin",
        )?;
        for source in &mut self.files {
            require_r3_file_cloexec(
                &source.file,
                &format!(
                    "retained R3 audited-source origin {}",
                    source.entry.relative_path.as_str()
                ),
            )?;
            let held = read_r3_provisioned_source_file_identity(
                &mut source.file,
                &source.entry,
                &format!(
                    "retained R3 audited-source origin {}",
                    source.entry.relative_path.as_str()
                ),
            )?;
            if held != source.identity {
                return Err(Error::approval(format!(
                    "retained R3 audited-source origin {} changed after verification",
                    source.entry.relative_path.as_str()
                )));
            }
        }

        let fresh_root = r3_open_relative_directory(
            repository,
            relative_path,
            "fresh R3 audited-source origin",
        )?;
        require_r3_file_cloexec(&fresh_root.directory, "fresh R3 audited-source origin")?;
        require_r3_directory_identity(
            &fresh_root,
            &self.root_identity,
            "fresh R3 audited-source origin",
        )?;
        for source in &self.files {
            let mut fresh_file = fresh_root.open_fixed_regular_file(
                &source.entry.relative_path,
                &format!(
                    "fresh R3 audited-source origin {}",
                    source.entry.relative_path.as_str()
                ),
            )?;
            require_r3_file_cloexec(
                &fresh_file,
                &format!(
                    "fresh R3 audited-source origin {}",
                    source.entry.relative_path.as_str()
                ),
            )?;
            let fresh = read_r3_provisioned_source_file_identity(
                &mut fresh_file,
                &source.entry,
                &format!(
                    "fresh R3 audited-source origin {}",
                    source.entry.relative_path.as_str()
                ),
            )?;
            if fresh != source.identity {
                return Err(Error::approval(format!(
                    "fresh R3 audited-source origin {} identity differs from its retained descriptor",
                    source.entry.relative_path.as_str()
                )));
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
struct R3OwnedProvisionedSourceFile {
    entry: R3ProvisionedSourceEntry,
    file: File,
    device: u64,
    inode: u64,
    file_type: u32,
    link_count: u64,
    completed_identity: Option<R3ProvisionedSourceFileIdentity>,
}

/// A root created by this provisioning call, with descriptors and identities
/// retained solely so a partial failure can remove it only after proving that
/// its path still names the same owned object.  It never scans or recursively
/// deletes unknown entries.
#[cfg(unix)]
struct R3OwnedProvisionedSourceRoot {
    parent: FixedRepositoryDescriptor,
    parent_identity: R3DirectoryIdentity,
    root_leaf: String,
    root: FixedRepositoryDescriptor,
    root_identity: R3DirectoryIdentity,
    directories: Vec<R3ProvisionedSourceDirectory>,
    files: Vec<R3OwnedProvisionedSourceFile>,
}

#[cfg(unix)]
impl R3OwnedProvisionedSourceRoot {
    fn create(parent: &FixedRepositoryDescriptor, root_leaf: String) -> Result<Self> {
        let parent = parent.duplicate("R3 provisioned-source root parent")?;
        require_r3_file_cloexec(&parent.directory, "R3 provisioned-source root parent")?;
        let parent_identity = r3_directory_identity(&parent, "R3 provisioned-source root parent")?;
        let root = r3_mkdirat_exclusive(&parent, &root_leaf, "R3 provisioned-source root")?;
        require_r3_file_cloexec(&root.directory, "R3 provisioned-source root")?;
        let root_identity = r3_directory_identity(&root, "R3 provisioned-source root")?;
        Ok(Self {
            parent,
            parent_identity,
            root_leaf,
            root,
            root_identity,
            directories: Vec::new(),
            files: Vec::new(),
        })
    }

    fn create_required_directories(&mut self, policy: &R3ProvisionedSourcePolicy) -> Result<()> {
        for relative_path in &policy.directories {
            let (parent_path, leaf) = r3_relative_parent_and_leaf(
                relative_path,
                "R3 provisioned-source required directory",
            )?;
            let directory = {
                let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
                r3_mkdirat_exclusive(
                    parent,
                    &leaf,
                    &format!("R3 provisioned-source directory {}", relative_path.as_str()),
                )?
            };
            require_r3_file_cloexec(
                &directory.directory,
                &format!("R3 provisioned-source directory {}", relative_path.as_str()),
            )?;
            let identity = r3_directory_identity(
                &directory,
                &format!("R3 provisioned-source directory {}", relative_path.as_str()),
            )?;
            self.directories.push(R3ProvisionedSourceDirectory {
                relative_path: relative_path.clone(),
                directory,
                identity,
            });
            let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
            r3_sync_directory(
                parent,
                &format!(
                    "R3 provisioned-source parent for directory {}",
                    relative_path.as_str()
                ),
            )?;
        }
        Ok(())
    }

    fn copy_exact_source(&mut self, source: &mut R3ProvisionedSourceFile) -> Result<()> {
        let expected_source = read_r3_provisioned_source_file_identity(
            &mut source.file,
            &source.entry,
            &format!(
                "retained R3 audited-source origin {} before copy",
                source.entry.relative_path.as_str()
            ),
        )?;
        if expected_source != source.identity {
            return Err(Error::approval(format!(
                "retained R3 audited-source origin {} changed before copy",
                source.entry.relative_path.as_str()
            )));
        }

        let (parent_path, leaf) = r3_relative_parent_and_leaf(
            &source.entry.relative_path,
            "R3 provisioned-source output file",
        )?;
        let output_writer = {
            let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
            r3_openat_exclusive_regular_for_write(
                parent,
                &leaf,
                &format!(
                    "R3 provisioned-source output {}",
                    source.entry.relative_path.as_str()
                ),
            )?
        };
        let output_identity = r3_owned_output_file_identity(
            &output_writer,
            &format!(
                "R3 provisioned-source output {}",
                source.entry.relative_path.as_str()
            ),
        )?;
        self.files.push(R3OwnedProvisionedSourceFile {
            entry: source.entry.clone(),
            file: output_writer,
            device: output_identity.0,
            inode: output_identity.1,
            file_type: output_identity.2,
            link_count: output_identity.3,
            completed_identity: None,
        });

        {
            let output = self
                .files
                .last_mut()
                .expect("the just-created R3 provisioned output is retained for cleanup");
            r3_copy_exact_provisioned_source_bytes(
                &mut source.file,
                &mut output.file,
                &source.entry,
                &format!(
                    "R3 audited-source origin {}",
                    source.entry.relative_path.as_str()
                ),
            )?;
        }
        let source_after_copy = read_r3_provisioned_source_file_identity(
            &mut source.file,
            &source.entry,
            &format!(
                "retained R3 audited-source origin {} after copy",
                source.entry.relative_path.as_str()
            ),
        )?;
        if source_after_copy != source.identity {
            return Err(Error::approval(format!(
                "retained R3 audited-source origin {} changed while copied",
                source.entry.relative_path.as_str()
            )));
        }

        let (output_entry, held_output) = {
            let output = self
                .files
                .last()
                .expect("the just-created R3 provisioned output is retained for cleanup");
            (
                output.entry.clone(),
                (
                    output.device,
                    output.inode,
                    output.file_type,
                    output.link_count,
                ),
            )
        };
        let mut output_reader = {
            let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
            let reader = parent.open_regular_child(
                &leaf,
                &format!(
                    "R3 provisioned-source output {}",
                    output_entry.relative_path.as_str()
                ),
            )?;
            require_r3_file_cloexec(
                &reader,
                &format!(
                    "R3 provisioned-source output {}",
                    output_entry.relative_path.as_str()
                ),
            )?;
            let fresh_output = r3_owned_output_file_identity(
                &reader,
                &format!(
                    "R3 provisioned-source output {}",
                    output_entry.relative_path.as_str()
                ),
            )?;
            if fresh_output != held_output {
                return Err(Error::approval(format!(
                    "fresh R3 provisioned-source output {} identity differs from its retained descriptor",
                    output_entry.relative_path.as_str()
                )));
            }
            reader
        };
        let completed_identity = read_r3_provisioned_source_file_identity(
            &mut output_reader,
            &output_entry,
            &format!(
                "R3 provisioned-source output {} after copy",
                output_entry.relative_path.as_str()
            ),
        )?;
        let output = self
            .files
            .last_mut()
            .expect("the just-created R3 provisioned output is retained for cleanup");
        let held_output = r3_owned_output_file_identity(
            &output.file,
            &format!(
                "retained R3 provisioned-source output {}",
                output.entry.relative_path.as_str()
            ),
        )?;
        if held_output
            != (
                output.device,
                output.inode,
                output.file_type,
                output.link_count,
            )
        {
            return Err(Error::approval(format!(
                "retained R3 provisioned-source output {} changed while copied",
                output.entry.relative_path.as_str()
            )));
        }
        output.completed_identity = Some(completed_identity);
        let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
        r3_sync_directory(parent, "R3 provisioned-source output parent")?;
        Ok(())
    }

    fn sync_complete_tree(&self) -> Result<()> {
        for directory in self.directories.iter().rev() {
            r3_sync_directory(
                &directory.directory,
                &format!(
                    "R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
        }
        r3_sync_directory(&self.root, "R3 provisioned-source root")?;
        r3_sync_directory(&self.parent, "R3 provisioned-source root parent")?;
        Ok(())
    }

    fn require_completed_output_identities(&self) -> Result<()> {
        if self
            .files
            .iter()
            .any(|file| file.completed_identity.is_none())
        {
            return Err(Error::approval(
                "R3 provisioned-source copy did not complete every retained output identity"
                    .to_owned(),
            ));
        }
        Ok(())
    }

    fn verify_owned_identity(&mut self) -> Result<()> {
        require_r3_file_cloexec(&self.parent.directory, "R3 provisioned-source root parent")?;
        require_r3_file_cloexec(&self.root.directory, "R3 provisioned-source root")?;
        require_r3_directory_identity(
            &self.parent,
            &self.parent_identity,
            "R3 provisioned-source root parent",
        )?;
        require_r3_directory_identity(
            &self.root,
            &self.root_identity,
            "R3 provisioned-source root",
        )?;
        let fresh_parent = FixedRepositoryDescriptor::open_absolute_no_follow(
            &self.parent.path,
            "fresh R3 provisioned-source root parent",
        )?;
        require_r3_file_cloexec(
            &fresh_parent.directory,
            "fresh R3 provisioned-source root parent",
        )?;
        require_r3_directory_identity(
            &fresh_parent,
            &self.parent_identity,
            "fresh R3 provisioned-source root parent",
        )?;
        let fresh_root = fresh_parent
            .open_directory_child(&self.root_leaf, "fresh R3 provisioned-source root")?;
        require_r3_file_cloexec(&fresh_root.directory, "fresh R3 provisioned-source root")?;
        require_r3_directory_identity(
            &fresh_root,
            &self.root_identity,
            "fresh R3 provisioned-source root",
        )?;

        for directory in &self.directories {
            require_r3_file_cloexec(
                &directory.directory.directory,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
            require_r3_directory_identity(
                &directory.directory,
                &directory.identity,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
            let fresh = r3_open_relative_directory(
                &self.root,
                &directory.relative_path,
                &format!(
                    "fresh R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
            require_r3_directory_identity(
                &fresh,
                &directory.identity,
                &format!(
                    "fresh R3 provisioned-source directory {}",
                    directory.relative_path.as_str()
                ),
            )?;
        }
        for file in &mut self.files {
            require_r3_file_cloexec(
                &file.file,
                &format!(
                    "retained R3 provisioned-source output {}",
                    file.entry.relative_path.as_str()
                ),
            )?;
            let held = r3_owned_output_file_identity(
                &file.file,
                &format!(
                    "retained R3 provisioned-source output {}",
                    file.entry.relative_path.as_str()
                ),
            )?;
            if held != (file.device, file.inode, file.file_type, file.link_count) {
                return Err(Error::approval(format!(
                    "retained R3 provisioned-source output {} changed after creation",
                    file.entry.relative_path.as_str()
                )));
            }
            let fresh = self.root.open_fixed_regular_file(
                &file.entry.relative_path,
                &format!(
                    "fresh R3 provisioned-source output {}",
                    file.entry.relative_path.as_str()
                ),
            )?;
            let fresh_identity = r3_owned_output_file_identity(
                &fresh,
                &format!(
                    "fresh R3 provisioned-source output {}",
                    file.entry.relative_path.as_str()
                ),
            )?;
            if fresh_identity != held {
                return Err(Error::approval(format!(
                    "fresh R3 provisioned-source output {} identity differs from its retained descriptor",
                    file.entry.relative_path.as_str()
                )));
            }
        }
        Ok(())
    }

    fn cleanup(mut self) -> Result<()> {
        self.verify_owned_identity()?;
        for index in (0..self.files.len()).rev() {
            let entry = &self.files[index].entry;
            let (parent_path, leaf) =
                r3_relative_parent_and_leaf(&entry.relative_path, "R3 provisioned-source output")?;
            let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
            r3_unlinkat_regular(parent, &leaf, "R3 owned provisioned-source output")?;
        }
        for index in (0..self.directories.len()).rev() {
            let directory = &self.directories[index];
            let (parent_path, leaf) = r3_relative_parent_and_leaf(
                &directory.relative_path,
                "R3 provisioned-source directory",
            )?;
            let parent = self.directory_for_relative_parent(parent_path.as_ref())?;
            r3_unlinkat_directory(parent, &leaf, "R3 owned provisioned-source directory")?;
        }
        r3_unlinkat_directory(
            &self.parent,
            &self.root_leaf,
            "R3 owned provisioned-source root",
        )?;
        r3_require_absent_child(
            &self.parent,
            &self.root_leaf,
            "R3 owned provisioned-source root after cleanup",
        )
    }

    fn directory_for_relative_parent(
        &self,
        parent_path: Option<&RelativePath>,
    ) -> Result<&FixedRepositoryDescriptor> {
        match parent_path {
            None => Ok(&self.root),
            Some(parent_path) => self
                .directories
                .iter()
                .find(|directory| directory.relative_path == *parent_path)
                .map(|directory| &directory.directory)
                .ok_or_else(|| {
                    Error::approval(format!(
                        "R3 provisioned-source policy requires missing parent directory {}",
                        parent_path.as_str()
                    ))
                }),
        }
    }
}

/// The only new file the preparation step may create outside its clean
/// candidate tree.  It retains the descriptor identity needed to remove an
/// incomplete record, but never owns or removes the completed candidate root.
#[cfg(unix)]
struct R3OwnedNativeSourceProvisioningBindingRecord {
    parent: FixedRepositoryDescriptor,
    parent_identity: R3DirectoryIdentity,
    leaf: String,
    file: File,
    device: u64,
    inode: u64,
    file_type: u32,
    link_count: u64,
    completed_byte_len: Option<u64>,
}

#[cfg(unix)]
impl R3OwnedNativeSourceProvisioningBindingRecord {
    fn create(
        repository: &FixedRepositoryDescriptor,
        record_relative_path: &RelativePath,
    ) -> Result<Self> {
        let (parent_path, leaf) = r3_relative_parent_and_leaf(
            record_relative_path,
            "R3 native-source provisioning binding record",
        )?;
        let parent = match parent_path.as_ref() {
            Some(parent_path) => r3_open_relative_directory(
                repository,
                parent_path,
                "R3 native-source provisioning binding record parent",
            )?,
            None => repository.duplicate("R3 native-source provisioning binding record parent")?,
        };
        require_r3_file_cloexec(
            &parent.directory,
            "R3 native-source provisioning binding record parent",
        )?;
        let parent_identity = r3_directory_identity(
            &parent,
            "R3 native-source provisioning binding record parent",
        )?;
        r3_require_absent_child(
            &parent,
            &leaf,
            "R3 native-source provisioning binding record",
        )?;
        let file = r3_openat_exclusive_regular_for_write(
            &parent,
            &leaf,
            "R3 native-source provisioning binding record",
        )?;
        let (device, inode, file_type, link_count) =
            r3_owned_output_file_identity(&file, "R3 native-source provisioning binding record")?;
        Ok(Self {
            parent,
            parent_identity,
            leaf,
            file,
            device,
            inode,
            file_type,
            link_count,
            completed_byte_len: None,
        })
    }

    fn write_sync_and_reopen(
        &mut self,
        expected_bytes: &[u8],
        #[cfg(test)] test_fault: Option<&mut R3ProvisioningBindingPersistenceTestFault>,
    ) -> Result<Vec<u8>> {
        if expected_bytes.is_empty()
            || expected_bytes.len() > R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES
        {
            return Err(Error::approval(format!(
                "private R3 native-source provisioning binding must contain 1 through {R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES} bytes before persistence"
            )));
        }
        self.file.write_all(expected_bytes).map_err(|error| {
            Error::approval(format!(
                "could not write private R3 native-source provisioning binding: {error}"
            ))
        })?;
        self.file.sync_all().map_err(|error| {
            Error::approval(format!(
                "could not sync private R3 native-source provisioning binding: {error}"
            ))
        })?;
        let completed_byte_len = u64::try_from(expected_bytes.len()).map_err(|_| {
            Error::approval(
                "private R3 native-source provisioning binding byte length does not fit u64"
                    .to_owned(),
            )
        })?;
        let metadata = self.file.metadata().map_err(|error| {
            Error::approval(format!(
                "could not inspect synced private R3 native-source provisioning binding: {error}"
            ))
        })?;
        if metadata.len() != completed_byte_len {
            return Err(Error::approval(
                "synced private R3 native-source provisioning binding length changed before reopen"
                    .to_owned(),
            ));
        }
        self.completed_byte_len = Some(completed_byte_len);
        r3_sync_directory(
            &self.parent,
            "R3 native-source provisioning binding record parent",
        )?;

        #[cfg(test)]
        if test_fault.as_deref().is_some_and(|fault| {
            matches!(
                fault,
                R3ProvisioningBindingPersistenceTestFault::FailAfterRecordAndParentSync
            )
        }) {
            return Err(Error::approval(
                "injected R3 native-source provisioning binding persistence failure after sync"
                    .to_owned(),
            ));
        }

        self.verify_owned_identity()?;
        let mut reopened = self.parent.open_regular_child(
            &self.leaf,
            "reopened R3 native-source provisioning binding record",
        )?;
        require_r3_file_cloexec(
            &reopened,
            "reopened R3 native-source provisioning binding record",
        )?;
        let reopened_identity = r3_owned_output_file_identity(
            &reopened,
            "reopened R3 native-source provisioning binding record",
        )?;
        if reopened_identity != (self.device, self.inode, self.file_type, self.link_count) {
            return Err(Error::approval(
                "reopened private R3 native-source provisioning binding record identity differs from the retained record"
                    .to_owned(),
            ));
        }
        let observed = r3_read_native_source_provisioning_binding_record(
            &mut reopened,
            completed_byte_len,
            "reopened R3 native-source provisioning binding record",
        )?;
        if observed != expected_bytes {
            return Err(Error::approval(
                "reopened private R3 native-source provisioning binding bytes differ from the canonical record"
                    .to_owned(),
            ));
        }
        self.verify_owned_identity()?;
        Ok(observed)
    }

    fn verify_owned_identity(&self) -> Result<()> {
        require_r3_file_cloexec(
            &self.parent.directory,
            "R3 native-source provisioning binding record parent",
        )?;
        require_r3_file_cloexec(&self.file, "R3 native-source provisioning binding record")?;
        require_r3_directory_identity(
            &self.parent,
            &self.parent_identity,
            "R3 native-source provisioning binding record parent",
        )?;
        let held = r3_owned_output_file_identity(
            &self.file,
            "R3 native-source provisioning binding record",
        )?;
        if held != (self.device, self.inode, self.file_type, self.link_count) {
            return Err(Error::approval(
                "retained private R3 native-source provisioning binding record identity changed"
                    .to_owned(),
            ));
        }
        if let Some(expected_byte_len) = self.completed_byte_len {
            let byte_len = self.file.metadata().map_err(|error| {
                Error::approval(format!(
                    "could not inspect retained private R3 native-source provisioning binding record: {error}"
                ))
            })?.len();
            if byte_len != expected_byte_len {
                return Err(Error::approval(
                    "retained private R3 native-source provisioning binding record length changed"
                        .to_owned(),
                ));
            }
        }
        let fresh_parent = FixedRepositoryDescriptor::open_absolute_no_follow(
            &self.parent.path,
            "fresh R3 native-source provisioning binding record parent",
        )?;
        require_r3_file_cloexec(
            &fresh_parent.directory,
            "fresh R3 native-source provisioning binding record parent",
        )?;
        require_r3_directory_identity(
            &fresh_parent,
            &self.parent_identity,
            "fresh R3 native-source provisioning binding record parent",
        )?;
        let fresh_record = fresh_parent.open_regular_child(
            &self.leaf,
            "fresh R3 native-source provisioning binding record",
        )?;
        require_r3_file_cloexec(
            &fresh_record,
            "fresh R3 native-source provisioning binding record",
        )?;
        let fresh = r3_owned_output_file_identity(
            &fresh_record,
            "fresh R3 native-source provisioning binding record",
        )?;
        if fresh != held {
            return Err(Error::approval(
                "fresh private R3 native-source provisioning binding record identity differs from the retained record"
                    .to_owned(),
            ));
        }
        if let Some(expected_byte_len) = self.completed_byte_len {
            let byte_len = fresh_record.metadata().map_err(|error| {
                Error::approval(format!(
                    "could not inspect fresh private R3 native-source provisioning binding record: {error}"
                ))
            })?.len();
            if byte_len != expected_byte_len {
                return Err(Error::approval(
                    "fresh private R3 native-source provisioning binding record length changed"
                        .to_owned(),
                ));
            }
        }
        Ok(())
    }

    fn cleanup(self) -> Result<()> {
        self.verify_owned_identity()?;
        r3_unlinkat_regular(
            &self.parent,
            &self.leaf,
            "owned incomplete R3 native-source provisioning binding record",
        )?;
        r3_require_absent_child(
            &self.parent,
            &self.leaf,
            "owned incomplete R3 native-source provisioning binding record after cleanup",
        )
    }
}

#[cfg(unix)]
fn r3_read_native_source_provisioning_binding_record(
    file: &mut File,
    expected_byte_len: u64,
    label: &str,
) -> Result<Vec<u8>> {
    if expected_byte_len == 0
        || expected_byte_len
            > u64::try_from(R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES)
                .expect("the fixed R3 native-source provisioning binding byte cap fits u64")
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} has an invalid bounded byte length"
        )));
    }
    require_r3_file_cloexec(file, label)?;
    let before = r3_owned_output_file_identity(file, label)?;
    let before_metadata = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    if before_metadata.len() != expected_byte_len {
        return Err(Error::approval(format!(
            "descriptor-opened {label} length differs from its canonical record"
        )));
    }
    let expected_byte_len = usize::try_from(expected_byte_len).map_err(|_| {
        Error::approval(format!(
            "descriptor-opened {label} byte length does not fit usize"
        ))
    })?;
    file.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label}: {error}"
        ))
    })?;
    let mut buffer = [0_u8; R3_NATIVE_SOURCE_PROVISIONING_BINDING_MAX_BYTES];
    let mut observed = 0_usize;
    while observed < expected_byte_len {
        let read = file
            .read(&mut buffer[observed..expected_byte_len])
            .map_err(|error| {
                Error::approval(format!("could read descriptor-opened {label}: {error}"))
            })?;
        if read == 0 {
            return Err(Error::approval(format!(
                "descriptor-opened {label} ended before its canonical byte length"
            )));
        }
        observed = observed.checked_add(read).ok_or_else(|| {
            Error::approval(format!("descriptor-opened {label} byte count overflowed"))
        })?;
    }
    let after = r3_owned_output_file_identity(file, label)?;
    let after_metadata = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could re-inspect descriptor-opened {label}: {error}"
        ))
    })?;
    if after != before || after_metadata.len() != expected_byte_len as u64 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} changed while its canonical record was read"
        )));
    }
    Ok(buffer[..expected_byte_len].to_vec())
}

#[cfg(test)]
fn r3_persist_native_source_provisioning_binding(
    repository: &FixedRepositoryDescriptor,
    record_relative_path: &RelativePath,
    binding: &NativeSourceProvisioningBindingV1,
    test_fault: Option<&mut R3ProvisioningBindingPersistenceTestFault>,
) -> Result<NativeSourceProvisioningBindingV1> {
    r3_persist_native_source_provisioning_binding_common(
        repository,
        record_relative_path,
        binding,
        test_fault,
    )
}

#[cfg(not(test))]
fn r3_persist_native_source_provisioning_binding(
    repository: &FixedRepositoryDescriptor,
    record_relative_path: &RelativePath,
    binding: &NativeSourceProvisioningBindingV1,
) -> Result<NativeSourceProvisioningBindingV1> {
    r3_persist_native_source_provisioning_binding_common(repository, record_relative_path, binding)
}

#[cfg(test)]
fn r3_persist_native_source_provisioning_binding_common(
    repository: &FixedRepositoryDescriptor,
    record_relative_path: &RelativePath,
    binding: &NativeSourceProvisioningBindingV1,
    test_fault: Option<&mut R3ProvisioningBindingPersistenceTestFault>,
) -> Result<NativeSourceProvisioningBindingV1> {
    let expected_bytes = render_r3_native_source_provisioning_binding_bytes(binding)?;
    let mut record =
        R3OwnedNativeSourceProvisioningBindingRecord::create(repository, record_relative_path)?;
    let result = (|| {
        let observed = record.write_sync_and_reopen(&expected_bytes, test_fault)?;
        let parsed = parse_r3_native_source_provisioning_binding_bytes(&observed)?;
        if parsed != *binding {
            return Err(Error::approval(
                "reopened private R3 native-source provisioning binding differs from its retained binding"
                    .to_owned(),
            ));
        }
        Ok(parsed)
    })();
    match result {
        Ok(binding) => Ok(binding),
        Err(error) => match record.cleanup() {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(Error::approval(format!(
                "private R3 native-source provisioning binding persistence failed: {error}; owned incomplete record cleanup also failed: {cleanup_error}"
            ))),
        },
    }
}

#[cfg(not(test))]
fn r3_persist_native_source_provisioning_binding_common(
    repository: &FixedRepositoryDescriptor,
    record_relative_path: &RelativePath,
    binding: &NativeSourceProvisioningBindingV1,
) -> Result<NativeSourceProvisioningBindingV1> {
    let expected_bytes = render_r3_native_source_provisioning_binding_bytes(binding)?;
    let mut record =
        R3OwnedNativeSourceProvisioningBindingRecord::create(repository, record_relative_path)?;
    let result = (|| {
        let observed = record.write_sync_and_reopen(&expected_bytes)?;
        let parsed = parse_r3_native_source_provisioning_binding_bytes(&observed)?;
        if parsed != *binding {
            return Err(Error::approval(
                "reopened private R3 native-source provisioning binding differs from its retained binding"
                    .to_owned(),
            ));
        }
        Ok(parsed)
    })();
    match result {
        Ok(binding) => Ok(binding),
        Err(error) => match record.cleanup() {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(Error::approval(format!(
                "private R3 native-source provisioning binding persistence failed: {error}; owned incomplete record cleanup also failed: {cleanup_error}"
            ))),
        },
    }
}

#[cfg(unix)]
fn r3_require_frozen_native_source_provisioning_binding(
    binding: &NativeSourceProvisioningBindingV1,
    expected_audited_origin_literal: &str,
    reopened_root: &R3ProvisionedSourceRoot,
) -> Result<()> {
    r3_validate_native_source_provisioning_binding_shape(binding)?;
    if binding.audited_source_origin_root_relative_path != expected_audited_origin_literal
        || binding.provisioned_source_root_relative_path
            != reopened_root.policy.provisioned_root_literal
        || binding.source_entry_count != reopened_root.policy.entries.len()
        || binding.source_total_byte_len != reopened_root.policy.total_byte_len
        || binding.post_provision_content_sha256 != reopened_root.policy.root_content_sha256
        || binding.post_provision_root_directory_identity != reopened_root.root_identity
        || binding.state != R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE
    {
        return Err(Error::approval(
            "fresh R3 provisioned source root does not match the frozen private provisioning binding"
                .to_owned(),
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn r3_relative_parent_and_leaf(
    relative_path: &RelativePath,
    label: &str,
) -> Result<(Option<RelativePath>, String)> {
    let (parent, leaf) = match relative_path.as_str().rsplit_once('/') {
        Some((parent, leaf)) => (
            Some(
                RelativePath::try_new(parent.to_owned(), &format!("{label} parent path")).map_err(
                    |error| Error::approval(format!("{label} parent is invalid: {error}")),
                )?,
            ),
            leaf,
        ),
        None => (None, relative_path.as_str()),
    };
    if !r3_is_safe_provisioned_source_component_bytes(leaf.as_bytes()) {
        return Err(Error::approval(format!(
            "{label} leaf is not a bounded portable source-tree component"
        )));
    }
    Ok((parent, leaf.to_owned()))
}

#[cfg(unix)]
fn r3_cstring_provisioned_source_component(name: &str, label: &str) -> Result<CString> {
    if !r3_is_safe_provisioned_source_component_bytes(name.as_bytes()) {
        return Err(Error::approval(format!(
            "{label} is not a bounded portable source-tree component"
        )));
    }
    CString::new(name).map_err(|_| Error::approval(format!("{label} contains an interior NUL")))
}

#[cfg(unix)]
fn r3_require_absent_child(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<()> {
    let name = r3_cstring_provisioned_source_component(name, label)?;
    let mut status = std::mem::MaybeUninit::<libc::stat>::uninit();
    let result = unsafe {
        libc::fstatat(
            parent.directory.as_raw_fd(),
            name.as_ptr(),
            status.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if result == 0 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} must be absent before R3 source provisioning"
        )));
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ENOENT) {
        return Ok(());
    }
    Err(Error::approval(format!(
        "could not no-follow precheck descriptor-opened {label} absence: {error}"
    )))
}

#[cfg(unix)]
fn r3_mkdirat_exclusive(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<FixedRepositoryDescriptor> {
    let name_cstring = r3_cstring_provisioned_source_component(name, label)?;
    let result =
        unsafe { libc::mkdirat(parent.directory.as_raw_fd(), name_cstring.as_ptr(), 0o700) };
    if result != 0 {
        return Err(Error::approval(format!(
            "could not exclusively create descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    parent.open_directory_child(name, label)
}

#[cfg(unix)]
fn r3_openat_exclusive_regular_for_write(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<File> {
    let name = r3_cstring_provisioned_source_component(name, label)?;
    let descriptor = unsafe {
        libc::openat(
            parent.directory.as_raw_fd(),
            name.as_ptr(),
            libc::O_WRONLY
                | libc::O_CREAT
                | libc::O_EXCL
                | libc::O_NOFOLLOW
                | libc::O_CLOEXEC
                | libc::O_NONBLOCK,
            0o600,
        )
    };
    if descriptor < 0 {
        return Err(Error::approval(format!(
            "could not exclusively create descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    let file = unsafe { File::from_raw_fd(descriptor) };
    require_r3_file_cloexec(&file, label)?;
    let _ = r3_owned_output_file_identity(&file, label)?;
    Ok(file)
}

#[cfg(unix)]
fn r3_owned_output_file_identity(file: &File, label: &str) -> Result<(u64, u64, u32, u64)> {
    let metadata = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let file_type = metadata.mode() & libc::S_IFMT as u32;
    let link_count = metadata.nlink();
    if file_type != libc::S_IFREG as u32 || !metadata.is_file() || link_count != 1 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a single-link regular file"
        )));
    }
    Ok((metadata.dev(), metadata.ino(), file_type, link_count))
}

#[cfg(unix)]
fn r3_copy_exact_provisioned_source_bytes(
    source: &mut File,
    destination: &mut File,
    entry: &R3ProvisionedSourceEntry,
    label: &str,
) -> Result<()> {
    source.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label} before exact copy: {error}"
        ))
    })?;
    let mut buffer = [0_u8; R3_PROVISIONED_SOURCE_STREAM_BUFFER_BYTES];
    let mut copied = 0_u64;
    loop {
        let read = source.read(&mut buffer).map_err(|error| {
            Error::approval(format!(
                "could not stream descriptor-opened {label} while copying: {error}"
            ))
        })?;
        if read == 0 {
            break;
        }
        copied = copied.checked_add(read as u64).ok_or_else(|| {
            Error::approval(format!(
                "descriptor-opened {label} copy byte count overflowed"
            ))
        })?;
        if copied > entry.byte_len {
            return Err(Error::approval(format!(
                "descriptor-opened {label} exceeded its fixed byte length while copied"
            )));
        }
        destination.write_all(&buffer[..read]).map_err(|error| {
            Error::approval(format!(
                "could not write R3 provisioned source {}: {error}",
                entry.relative_path.as_str()
            ))
        })?;
    }
    if copied != entry.byte_len {
        return Err(Error::approval(format!(
            "descriptor-opened {label} copy byte length differs from the fixed source table"
        )));
    }
    destination.sync_all().map_err(|error| {
        Error::approval(format!(
            "could not sync R3 provisioned source {}: {error}",
            entry.relative_path.as_str()
        ))
    })
}

#[cfg(unix)]
fn r3_sync_directory(directory: &FixedRepositoryDescriptor, label: &str) -> Result<()> {
    let result = unsafe { libc::fsync(directory.directory.as_raw_fd()) };
    if result != 0 {
        return Err(Error::approval(format!(
            "could not sync descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

#[cfg(unix)]
fn r3_unlinkat_regular(parent: &FixedRepositoryDescriptor, name: &str, label: &str) -> Result<()> {
    r3_require_child_file_type(parent, name, libc::S_IFREG as u32, label)?;
    let name = r3_cstring_provisioned_source_component(name, label)?;
    if unsafe { libc::unlinkat(parent.directory.as_raw_fd(), name.as_ptr(), 0) } != 0 {
        return Err(Error::approval(format!(
            "could not remove descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    r3_sync_directory(parent, label)
}

#[cfg(unix)]
fn r3_unlinkat_directory(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<()> {
    r3_require_child_file_type(parent, name, libc::S_IFDIR as u32, label)?;
    let name = r3_cstring_provisioned_source_component(name, label)?;
    if unsafe {
        libc::unlinkat(
            parent.directory.as_raw_fd(),
            name.as_ptr(),
            libc::AT_REMOVEDIR,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "could not remove descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    r3_sync_directory(parent, label)
}

#[cfg(unix)]
fn r3_require_child_file_type(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    expected_type: u32,
    label: &str,
) -> Result<()> {
    let name = r3_cstring_provisioned_source_component(name, label)?;
    let mut status = std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe {
        libc::fstatat(
            parent.directory.as_raw_fd(),
            name.as_ptr(),
            status.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "could not lstat descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    let status = unsafe { status.assume_init() };
    if status.st_mode as u32 & libc::S_IFMT as u32 != expected_type {
        return Err(Error::approval(format!(
            "descriptor-opened {label} changed to the wrong file type before removal"
        )));
    }
    Ok(())
}

#[cfg(test)]
fn r3_provision_native_source_with_policy(
    repository: &FixedRepositoryDescriptor,
    audited_origin_literal: &str,
    audited_origin_relative_path: RelativePath,
    policy: R3ProvisionedSourcePolicy,
    test_fault: &mut Option<&mut R3ProvisioningTestFault>,
) -> Result<NativeSourceProvisioningV1> {
    r3_provision_native_source_with_policy_common(
        repository,
        audited_origin_literal,
        audited_origin_relative_path,
        policy,
        |copied_entries, owned| {
            let Some(fault) = test_fault.as_deref_mut() else {
                return Ok(());
            };
            r3_apply_provisioning_test_fault(fault, copied_entries, owned)
        },
    )
}

#[cfg(not(test))]
fn r3_provision_native_source_with_policy(
    repository: &FixedRepositoryDescriptor,
    audited_origin_literal: &str,
    audited_origin_relative_path: RelativePath,
    policy: R3ProvisionedSourcePolicy,
) -> Result<NativeSourceProvisioningV1> {
    r3_provision_native_source_with_policy_common(
        repository,
        audited_origin_literal,
        audited_origin_relative_path,
        policy,
        |_copied_entries, _owned| Ok(()),
    )
}

#[cfg(unix)]
fn r3_provision_native_source_with_policy_common(
    repository: &FixedRepositoryDescriptor,
    audited_origin_literal: &str,
    audited_origin_relative_path: RelativePath,
    policy: R3ProvisionedSourcePolicy,
    mut after_copied_entry: impl FnMut(usize, &R3OwnedProvisionedSourceRoot) -> Result<()>,
) -> Result<NativeSourceProvisioningV1> {
    let parsed_origin_literal =
        r3_parse_provisioned_root_literal(audited_origin_literal, "R3 audited-source origin")?;
    if parsed_origin_literal != audited_origin_relative_path {
        return Err(Error::approval(
            "R3 audited-source origin literal differs from its descriptor-relative path".to_owned(),
        ));
    }
    let (destination_parent_relative_path, destination_leaf) = r3_relative_parent_and_leaf(
        &policy.provisioned_root_relative_path,
        "R3 provisioned-source root",
    )?;
    let destination_parent = match destination_parent_relative_path.as_ref() {
        Some(relative_path) => r3_open_relative_directory(
            repository,
            relative_path,
            "R3 provisioned-source root parent",
        )?,
        None => repository.duplicate("R3 provisioned-source root parent")?,
    };
    require_r3_file_cloexec(
        &destination_parent.directory,
        "R3 provisioned-source root parent",
    )?;
    // This is deliberately before the first audited-origin descriptor open.
    // A present destination is never merged, readied, cleaned, or modified.
    r3_require_absent_child(
        &destination_parent,
        &destination_leaf,
        "R3 provisioned-source root",
    )?;

    let mut origin =
        R3AuditedSourceOrigin::retain(repository, &audited_origin_relative_path, &policy)?;
    let mut owned = R3OwnedProvisionedSourceRoot::create(&destination_parent, destination_leaf)?;
    let result = (|| -> Result<NativeSourceProvisioningV1> {
        r3_sync_directory(
            &owned.parent,
            "R3 provisioned-source root parent after exclusive creation",
        )?;
        owned.create_required_directories(&policy)?;
        for (ordinal, source) in origin.files.iter_mut().enumerate() {
            owned.copy_exact_source(source)?;
            after_copied_entry(ordinal + 1, &owned)?;
        }
        origin.recheck(repository, &audited_origin_relative_path)?;
        owned.require_completed_output_identities()?;
        owned.sync_complete_tree()?;
        owned.verify_owned_identity()?;

        let mut provisioned_root = R3ProvisionedSourceRoot::retain(repository, policy.clone())?;
        provisioned_root.recheck()?;
        if provisioned_root.root_identity != owned.root_identity {
            return Err(Error::approval(
                "final R3 provisioned-source root identity differs from the owned creation descriptor"
                    .to_owned(),
            ));
        }
        Ok(NativeSourceProvisioningV1 {
            expected_audited_source_origin_root_relative_path: audited_origin_literal.to_owned(),
            binding: NativeSourceProvisioningBindingV1 {
                audited_source_origin_root_relative_path: audited_origin_literal.to_owned(),
                provisioned_source_root_relative_path: policy.provisioned_root_literal.clone(),
                source_entry_count: policy.entries.len(),
                source_total_byte_len: policy.total_byte_len,
                post_provision_content_sha256: policy.root_content_sha256.clone(),
                post_provision_root_directory_identity: provisioned_root.root_identity.clone(),
                state: R3_NATIVE_SOURCE_PROVISIONING_COMPLETE_STATE.to_owned(),
            },
            provisioned_root,
        })
    })();
    match result {
        Ok(provisioning) => Ok(provisioning),
        Err(provisioning_error) => match owned.cleanup() {
            Ok(()) => Err(provisioning_error),
            Err(cleanup_error) => Err(Error::approval(format!(
                "R3 native-source provisioning failed: {provisioning_error}; owned partial-root cleanup did not establish absence: {cleanup_error}"
            ))),
        },
    }
}

#[cfg(test)]
fn r3_apply_provisioning_test_fault(
    fault: &mut R3ProvisioningTestFault,
    copied_entries: usize,
    owned: &R3OwnedProvisionedSourceRoot,
) -> Result<()> {
    match *fault {
        R3ProvisioningTestFault::FailAfterCopiedEntry(expected) if copied_entries == expected => {
            Err(Error::approval(
                "injected R3 native-source provisioning failure after a copied entry".to_owned(),
            ))
        }
        R3ProvisioningTestFault::ReplaceRootAfterCopiedEntry(expected)
            if copied_entries == expected =>
        {
            let moved = owned
                .parent
                .path
                .join(format!(".{}-moved-for-test", owned.root_leaf));
            fs::rename(&owned.root.path, &moved).map_err(|error| {
                Error::approval(format!(
                    "could not inject a replacement for the owned R3 provisioned root: {error}"
                ))
            })?;
            fs::create_dir(&owned.root.path).map_err(|error| {
                Error::approval(format!(
                    "could not create an injected replacement R3 provisioned root: {error}"
                ))
            })?;
            fs::write(
                owned.root.path.join("foreign-replacement"),
                b"foreign replacement\n",
            )
            .map_err(|error| {
                Error::approval(format!(
                    "could not populate the injected replacement R3 provisioned root: {error}"
                ))
            })?;
            Err(Error::approval(
                "injected R3 native-source provisioning root replacement".to_owned(),
            ))
        }
        _ => Ok(()),
    }
}

#[cfg(unix)]
fn r3_retain_provisioned_source_directories(
    root: &FixedRepositoryDescriptor,
    policy: &R3ProvisionedSourcePolicy,
) -> Result<Vec<R3ProvisionedSourceDirectory>> {
    policy
        .directories
        .iter()
        .map(|relative_path| {
            let directory = r3_open_relative_directory(
                root,
                relative_path,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    relative_path.as_str()
                ),
            )?;
            require_r3_file_cloexec(
                &directory.directory,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    relative_path.as_str()
                ),
            )?;
            let identity = r3_directory_identity(
                &directory,
                &format!(
                    "retained R3 provisioned-source directory {}",
                    relative_path.as_str()
                ),
            )?;
            Ok(R3ProvisionedSourceDirectory {
                relative_path: relative_path.clone(),
                directory,
                identity,
            })
        })
        .collect()
}

#[cfg(unix)]
fn r3_open_relative_directory(
    parent: &FixedRepositoryDescriptor,
    relative_path: &RelativePath,
    label: &str,
) -> Result<FixedRepositoryDescriptor> {
    let mut current = parent.duplicate(label)?;
    for component in relative_path.as_path().components() {
        let Component::Normal(name) = component else {
            return Err(Error::approval(format!(
                "{label} is not a canonical relative directory path"
            )));
        };
        let next_path = current.path.join(name);
        current = current.open_directory_component(name, next_path, label)?;
    }
    Ok(current)
}

#[cfg(unix)]
fn r3_validate_provisioned_source_tree_shape(
    root: &FixedRepositoryDescriptor,
    policy: &R3ProvisionedSourcePolicy,
    directories: &[R3ProvisionedSourceDirectory],
) -> Result<()> {
    r3_validate_provisioned_source_directory_shape(root, None, policy)?;
    for directory in directories {
        r3_validate_provisioned_source_directory_shape(
            &directory.directory,
            Some(directory.relative_path.as_str()),
            policy,
        )?;
    }
    Ok(())
}

#[cfg(unix)]
fn r3_validate_provisioned_source_directory_shape(
    directory: &FixedRepositoryDescriptor,
    relative_directory: Option<&str>,
    policy: &R3ProvisionedSourcePolicy,
) -> Result<()> {
    let expected_directories = policy
        .directories
        .iter()
        .filter_map(|candidate| {
            (r3_provisioned_source_parent(candidate.as_str()) == relative_directory)
                .then(|| r3_provisioned_source_leaf(candidate.as_str()).to_owned())
        })
        .collect::<BTreeSet<_>>();
    let expected_files = policy
        .entries
        .iter()
        .filter_map(|candidate| {
            (r3_provisioned_source_parent(candidate.relative_path.as_str()) == relative_directory)
                .then(|| r3_provisioned_source_leaf(candidate.relative_path.as_str()).to_owned())
        })
        .collect::<BTreeSet<_>>();
    if !expected_directories.is_disjoint(&expected_files) {
        return Err(Error::approval(
            "R3 provisioned-source policy uses one direct child as both file and directory"
                .to_owned(),
        ));
    }

    let mut actual = BTreeSet::new();
    r3_visit_descriptor_directory_entries(directory, "R3 provisioned-source tree", |name_bytes| {
        if name_bytes == b"." || name_bytes == b".." {
            return Ok(());
        }
        if !r3_is_safe_provisioned_source_component_bytes(&name_bytes) {
            return Err(Error::approval(format!(
                "descriptor-opened R3 provisioned-source tree contains a non-UTF-8 or unsafe entry name {name_bytes:?}"
            )));
        }
        let name = std::str::from_utf8(&name_bytes).map_err(|_| {
            Error::approval(
                "descriptor-opened R3 provisioned-source tree contains a non-UTF-8 entry name"
                    .to_owned(),
            )
        })?;
        let expected_directory = expected_directories.contains(name);
        let expected_file = expected_files.contains(name);
        if !expected_directory && !expected_file {
            return Err(Error::approval(format!(
                "descriptor-opened R3 provisioned-source tree contains unexpected entry {name:?}"
            )));
        }
        if !actual.insert(name.to_owned()) {
            return Err(Error::approval(
                "descriptor-opened R3 provisioned-source tree repeats a directory entry".to_owned(),
            ));
        }
        let file_type =
            r3_descriptor_child_file_type(directory, name, "R3 provisioned-source tree")?;
        if expected_directory {
            if file_type != libc::S_IFDIR as u32 {
                return Err(Error::approval(format!(
                    "descriptor-opened R3 provisioned-source directory entry {name:?} is not a directory"
                )));
            }
        } else if expected_file {
            if file_type != libc::S_IFREG as u32 {
                return Err(Error::approval(format!(
                    "descriptor-opened R3 provisioned-source file entry {name:?} is not a regular file"
                )));
            }
        }
        Ok(())
    })?;
    let mut expected = expected_directories;
    expected.extend(expected_files);
    if actual != expected {
        return Err(Error::approval(
            "descriptor-opened R3 provisioned-source tree does not have the fixed exact directory shape"
                .to_owned(),
        ));
    }
    Ok(())
}

fn r3_provisioned_source_parent(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

fn r3_provisioned_source_leaf(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, leaf)| leaf)
}

fn r3_is_safe_provisioned_source_component_bytes(component: &[u8]) -> bool {
    !component.is_empty()
        && component.len() <= R3_PROVISIONED_SOURCE_MAX_COMPONENT_BYTES
        && component != b"."
        && component != b".."
        && component
            .iter()
            .copied()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

#[cfg(unix)]
fn r3_descriptor_child_file_type(
    directory: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<u32> {
    let name = CString::new(name).map_err(|_| {
        Error::approval(format!(
            "descriptor-opened {label} entry name contains an interior NUL"
        ))
    })?;
    let mut status = std::mem::MaybeUninit::<libc::stat>::uninit();
    let result = unsafe {
        libc::fstatat(
            directory.directory.as_raw_fd(),
            name.as_ptr(),
            status.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if result != 0 {
        return Err(Error::approval(format!(
            "could not lstat descriptor-opened {label} entry: {}",
            std::io::Error::last_os_error()
        )));
    }
    let status = unsafe { status.assume_init() };
    Ok(status.st_mode as u32 & libc::S_IFMT as u32)
}

#[cfg(unix)]
fn r3_visit_descriptor_directory_entries(
    directory: &FixedRepositoryDescriptor,
    label: &str,
    mut visitor: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    // `F_DUPFD_CLOEXEC` shares the directory stream's open-file description
    // and therefore its cursor.  An enumeration must not advance a retained
    // descriptor such that a later recheck sees EOF, so reopen `.` through the
    // descriptor instead.  This remains descriptor-relative and no-follow but
    // gets an independent directory cursor for this bounded visit.
    let dot = CString::new(".").expect("the fixed current-directory component has no NUL");
    let reopened = unsafe {
        libc::openat(
            directory.directory.as_raw_fd(),
            dot.as_ptr(),
            libc::O_RDONLY
                | libc::O_DIRECTORY
                | libc::O_NOFOLLOW
                | libc::O_CLOEXEC
                | libc::O_NONBLOCK,
        )
    };
    if reopened < 0 {
        return Err(Error::approval(format!(
            "could not independently reopen descriptor-opened {label} for exact tree enumeration: {}",
            std::io::Error::last_os_error()
        )));
    }
    let stream = unsafe { libc::fdopendir(reopened) };
    if stream.is_null() {
        let error = std::io::Error::last_os_error();
        unsafe {
            libc::close(reopened);
        }
        return Err(Error::approval(format!(
            "could not enumerate descriptor-opened {label}: {error}"
        )));
    }

    let visit_result = (|| -> Result<()> {
        let max_component_bytes_with_nul = R3_PROVISIONED_SOURCE_MAX_COMPONENT_BYTES
            .checked_add(1)
            .expect("the fixed R3 source component bound has room for a NUL terminator");
        loop {
            r3_clear_directory_errno();
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                let error = r3_directory_errno();
                if error != 0 {
                    return Err(Error::approval(format!(
                        "could not enumerate descriptor-opened {label}: {}",
                        std::io::Error::from_raw_os_error(error)
                    )));
                }
                break;
            }
            // `readdir` owns this storage and may reuse it on the next call.  Keep
            // the bounded byte slice within this iteration, so an unexpected name
            // is rejected before it can be copied or accumulated.
            let name_pointer = unsafe { (*entry).d_name.as_ptr() };
            let name_length = unsafe { libc::strnlen(name_pointer, max_component_bytes_with_nul) };
            if name_length == max_component_bytes_with_nul {
                return Err(Error::approval(format!(
                    "descriptor-opened {label} entry name exceeds the fixed R3 source component bound"
                )));
            }
            let name =
                unsafe { std::slice::from_raw_parts(name_pointer.cast::<u8>(), name_length) };
            visitor(name)?;
        }
        Ok(())
    })();
    let close_result = unsafe { libc::closedir(stream) };
    if close_result != 0 {
        return Err(Error::approval(format!(
            "could not close descriptor-opened {label} enumeration: {}",
            std::io::Error::last_os_error()
        )));
    }
    visit_result
}

#[cfg(all(unix, target_os = "macos"))]
fn r3_clear_directory_errno() {
    unsafe {
        *libc::__error() = 0;
    }
}

#[cfg(all(unix, target_os = "linux"))]
fn r3_clear_directory_errno() {
    unsafe {
        *libc::__errno_location() = 0;
    }
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn r3_clear_directory_errno() {}

#[cfg(all(unix, target_os = "macos"))]
fn r3_directory_errno() -> i32 {
    unsafe { *libc::__error() }
}

#[cfg(all(unix, target_os = "linux"))]
fn r3_directory_errno() -> i32 {
    unsafe { *libc::__errno_location() }
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn r3_directory_errno() -> i32 {
    0
}

#[cfg(unix)]
fn read_r3_provisioned_source_file_identity(
    file: &mut File,
    entry: &R3ProvisionedSourceEntry,
    label: &str,
) -> Result<R3ProvisionedSourceFileIdentity> {
    let before = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let descriptor = fixed_descriptor_identity(&before);
    let file_type = before.mode() & libc::S_IFMT as u32;
    let link_count = before.nlink();
    if file_type != libc::S_IFREG as u32 || !before.is_file() {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a regular file"
        )));
    }
    if link_count != 1 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} has a hard-link count other than one"
        )));
    }
    if descriptor.byte_len != entry.byte_len {
        return Err(Error::approval(format!(
            "descriptor-opened {label} length differs from the fixed source table"
        )));
    }

    file.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label}: {error}"
        ))
    })?;
    let mut digest = DigestSha256::new();
    let mut buffer = [0_u8; R3_PROVISIONED_SOURCE_STREAM_BUFFER_BYTES];
    let mut byte_count = 0_u64;
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            Error::approval(format!(
                "could not stream descriptor-opened {label}: {error}"
            ))
        })?;
        if read == 0 {
            break;
        }
        byte_count = byte_count.checked_add(read as u64).ok_or_else(|| {
            Error::approval(format!(
                "descriptor-opened {label} byte count overflowed while streaming"
            ))
        })?;
        if byte_count > entry.byte_len {
            return Err(Error::approval(format!(
                "descriptor-opened {label} exceeded its fixed byte length while streaming"
            )));
        }
        digest.update(&buffer[..read]);
    }
    if byte_count != entry.byte_len {
        return Err(Error::approval(format!(
            "descriptor-opened {label} streamed byte length differs from the fixed source table"
        )));
    }
    let sha256 = approval_sha256(
        format!("{:x}", digest.finalize()),
        &format!("descriptor-opened {label} SHA-256"),
    )?;
    if sha256 != entry.sha256 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} SHA-256 differs from the fixed source table"
        )));
    }
    let after = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could re-inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let after_descriptor = fixed_descriptor_identity(&after);
    let after_file_type = after.mode() & libc::S_IFMT as u32;
    let after_link_count = after.nlink();
    if after_descriptor != descriptor
        || after_file_type != file_type
        || after_link_count != link_count
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} changed while its fixed source bytes were streamed"
        )));
    }
    Ok(R3ProvisionedSourceFileIdentity {
        descriptor,
        file_type,
        link_count,
        sha256,
    })
}

/// The opaque descriptor-held R3 repository anchor.  Its retained descriptors
/// prove only the admission-time release path and Git-layout boundary; later
/// slices still own H-tree inspection and native effective-runtime diagnostics.
struct R3RepositoryAnchor {
    repository: FixedRepositoryDescriptor,
    // These are retained deliberately.  The six-source bundle only needs the
    // root today, but a later pre-label check must keep the exact release
    // boundary alive rather than rediscovering it through a path.
    _target: FixedRepositoryDescriptor,
    _release: FixedRepositoryDescriptor,
    _release_executable: File,
    _worktree_git: FixedRepositoryDescriptor,
    _common_git: FixedRepositoryDescriptor,
}

impl R3RepositoryAnchor {
    fn repository(&self) -> &FixedRepositoryDescriptor {
        &self.repository
    }

    #[cfg(unix)]
    fn require_release_descriptors_cloexec(&self) -> Result<()> {
        require_r3_file_cloexec(&self.repository.directory, "R3 canonical repository root")?;
        require_r3_file_cloexec(&self._target.directory, "R3 target directory")?;
        require_r3_file_cloexec(&self._release.directory, "R3 release directory")?;
        require_r3_file_cloexec(
            &self._release_executable,
            "R3 release cell_current executable",
        )?;
        require_r3_file_cloexec(&self._worktree_git.directory, "R3 worktree Git directory")?;
        require_r3_file_cloexec(&self._common_git.directory, "R3 common Git directory")
    }
}

/// A private, bounded refusal for the descriptor-only Git history-metadata
/// gate.  This slice deliberately does not publish or serialize it: later
/// admission code owns the durable failure record.
#[cfg(unix)]
#[derive(Debug)]
struct R3GitHistoryMetadataRefusal {
    code: R3ReadinessFailureCode,
    detail: String,
}

#[cfg(unix)]
type R3GitHistoryMetadataResult<T> = std::result::Result<T, R3GitHistoryMetadataRefusal>;

#[cfg(unix)]
impl R3GitHistoryMetadataRefusal {
    fn from_error(error: Error) -> Self {
        let detail = error.to_string();
        let detail = if detail.len() <= MAX_R3_GIT_HISTORY_METADATA_DETAIL_BYTES {
            detail
        } else {
            "descriptor-only R3 Git history-metadata validation detail exceeded its private byte cap"
                .to_owned()
        };
        Self {
            code: R3ReadinessFailureCode::GitHistoryRewriteMetadata,
            detail,
        }
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitHistoryMetadataAnchorIdentity {
    worktree_git: R3DirectoryIdentity,
    common_git: R3DirectoryIdentity,
}

/// Each optional path is sampled twice through descriptor-relative, no-follow
/// opens.  `Absent` is therefore a value that must remain absent, rather than
/// an early return that could miss a later creation.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum R3OptionalGitHistoryDirectoryState {
    Absent,
    Present(R3DirectoryIdentity),
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitHistoryPackedRefsIdentity {
    bytes: Vec<u8>,
    git_file_mode: GitFileMode,
    git_blob_oid_sha1: GitBlobOidSha1,
    identity: FixedDescriptorIdentity,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum R3OptionalGitHistoryPackedRefsState {
    Absent,
    Present(R3GitHistoryPackedRefsIdentity),
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitReplaceMetadataState {
    refs: R3OptionalGitHistoryDirectoryState,
    // `None` means `refs` itself is absent.  If `refs` is present, retain the
    // explicit presence state of its `replace` child too.
    replace: Option<R3OptionalGitHistoryDirectoryState>,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitHistoryBoundaryState {
    info: R3OptionalGitHistoryDirectoryState,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitHistoryMetadataState {
    anchors: R3GitHistoryMetadataAnchorIdentity,
    replace: R3GitReplaceMetadataState,
    packed_refs: R3OptionalGitHistoryPackedRefsState,
    common_boundary: R3GitHistoryBoundaryState,
    // Normal repositories use the common directory for both roles and check
    // it exactly once.  Linked worktrees carry the second required state.
    worktree_boundary: Option<R3GitHistoryBoundaryState>,
}

/// Validate only the pre-existing Git metadata that could rewrite history.
/// It is deliberately process-free and private: it neither establishes the
/// later `G` proof nor authorizes a label, child, or admission transition.
#[cfg(unix)]
fn validate_r3_git_history_metadata(anchor: &R3RepositoryAnchor) -> R3GitHistoryMetadataResult<()> {
    r3_validate_git_history_metadata_inner(anchor).map_err(R3GitHistoryMetadataRefusal::from_error)
}

#[cfg(unix)]
fn r3_validate_git_history_metadata_inner(anchor: &R3RepositoryAnchor) -> Result<()> {
    let observed = r3_capture_git_history_metadata_state(anchor)?;
    r3_recheck_git_history_metadata_state(anchor, &observed)
}

/// Capture every history-rewrite input once.  The caller must re-run this
/// exact capture and compare it before relying on the metadata state.
#[cfg(unix)]
fn r3_capture_git_history_metadata_state(
    anchor: &R3RepositoryAnchor,
) -> Result<R3GitHistoryMetadataState> {
    let anchors = r3_git_history_metadata_anchor_identity(anchor)?;
    let state = R3GitHistoryMetadataState {
        anchors: anchors.clone(),
        replace: r3_capture_git_replace_metadata_state(&anchor._common_git)?,
        packed_refs: r3_capture_git_packed_refs_state(&anchor._common_git)?,
        common_boundary: r3_capture_git_history_boundary_state(
            &anchor._common_git,
            "R3 common Git directory",
        )?,
        worktree_boundary: (anchors.worktree_git != anchors.common_git)
            .then(|| {
                r3_capture_git_history_boundary_state(
                    &anchor._worktree_git,
                    "R3 worktree Git directory",
                )
            })
            .transpose()?,
    };
    if r3_git_history_metadata_anchor_identity(anchor)? != anchors {
        return Err(Error::approval(
            "retained R3 worktree/common Git directory identity changed during history-metadata validation",
        ));
    }
    Ok(state)
}

/// Reopen all optional paths from the retained Git descriptors.  This has no
/// mutation seam: it is the same production descriptor scan used for the
/// initial capture and lets tests make a filesystem change deterministically.
#[cfg(unix)]
fn r3_recheck_git_history_metadata_state(
    anchor: &R3RepositoryAnchor,
    expected: &R3GitHistoryMetadataState,
) -> Result<()> {
    let fresh = r3_capture_git_history_metadata_state(anchor)?;
    if &fresh != expected {
        return Err(Error::approval(
            "fresh descriptor-opened R3 Git history metadata differs from its retained presence and identity state",
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn r3_git_history_metadata_anchor_identity(
    anchor: &R3RepositoryAnchor,
) -> Result<R3GitHistoryMetadataAnchorIdentity> {
    Ok(R3GitHistoryMetadataAnchorIdentity {
        worktree_git: r3_recheck_git_history_directory(
            &anchor._worktree_git,
            "R3 worktree Git directory",
        )?,
        common_git: r3_recheck_git_history_directory(
            &anchor._common_git,
            "R3 common Git directory",
        )?,
    })
}

#[cfg(unix)]
fn r3_recheck_git_history_directory(
    directory: &FixedRepositoryDescriptor,
    label: &str,
) -> Result<R3DirectoryIdentity> {
    require_r3_file_cloexec(&directory.directory, label)?;
    let held = r3_directory_identity(directory, label)?;
    let fresh = FixedRepositoryDescriptor::open_absolute_no_follow(
        &directory.path,
        &format!("fresh {label}"),
    )?;
    require_r3_file_cloexec(&fresh.directory, &format!("fresh {label}"))?;
    let fresh_identity = r3_directory_identity(&fresh, &format!("fresh {label}"))?;
    if fresh_identity != held {
        return Err(Error::approval(format!(
            "fresh descriptor-walked {label} identity differs from its retained descriptor"
        )));
    }
    Ok(held)
}

#[cfg(unix)]
fn r3_open_optional_git_history_directory(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<Option<FixedRepositoryDescriptor>> {
    let Some(file) = parent.open_child_no_follow(std::ffi::OsStr::new(name), label, true)? else {
        return Ok(None);
    };
    let directory =
        FixedRepositoryDescriptor::from_directory_file(file, parent.path.join(name), label)?;
    require_r3_file_cloexec(&directory.directory, label)?;
    Ok(Some(directory))
}

#[cfg(unix)]
fn r3_capture_git_replace_metadata_state(
    common_git: &FixedRepositoryDescriptor,
) -> Result<R3GitReplaceMetadataState> {
    let Some(refs) =
        r3_open_optional_git_history_directory(common_git, "refs", "R3 common Git refs directory")?
    else {
        return Ok(R3GitReplaceMetadataState {
            refs: R3OptionalGitHistoryDirectoryState::Absent,
            replace: None,
        });
    };
    let refs_identity = r3_directory_identity(&refs, "R3 common Git refs directory")?;
    let replace = match r3_open_optional_git_history_directory(
        &refs,
        "replace",
        "R3 common Git refs/replace directory",
    )? {
        None => R3OptionalGitHistoryDirectoryState::Absent,
        Some(replace) => {
            let replace_identity =
                r3_directory_identity(&replace, "R3 common Git refs/replace directory")?;
            r3_visit_descriptor_directory_entries(
                &replace,
                "R3 common Git refs/replace directory",
                r3_require_git_replace_entry_absent,
            )?;
            require_r3_directory_identity(
                &replace,
                &replace_identity,
                "R3 common Git refs/replace directory",
            )?;
            R3OptionalGitHistoryDirectoryState::Present(replace_identity)
        }
    };
    require_r3_directory_identity(&refs, &refs_identity, "R3 common Git refs directory")?;
    Ok(R3GitReplaceMetadataState {
        refs: R3OptionalGitHistoryDirectoryState::Present(refs_identity),
        replace: Some(replace),
    })
}

#[cfg(unix)]
fn r3_require_git_replace_entry_absent(name: &[u8]) -> Result<()> {
    if name == b"." || name == b".." {
        return Ok(());
    }
    Err(Error::approval(
        "descriptor-opened R3 common Git refs/replace directory contains a replacement entry",
    ))
}

#[cfg(unix)]
fn r3_capture_git_packed_refs_state(
    common_git: &FixedRepositoryDescriptor,
) -> Result<R3OptionalGitHistoryPackedRefsState> {
    let Some(mut packed_refs) =
        common_git.open_optional_regular_child("packed-refs", "R3 common Git packed-refs")?
    else {
        return Ok(R3OptionalGitHistoryPackedRefsState::Absent);
    };
    require_r3_file_cloexec(&packed_refs, "R3 common Git packed-refs")?;
    let observed = read_fixed_descriptor_bytes(
        &mut packed_refs,
        MAX_R3_GIT_PACKED_REFS_BYTES,
        "R3 common Git packed-refs",
    )?;
    r3_parse_git_packed_refs(&observed.bytes)?;
    require_r3_file_cloexec(&packed_refs, "R3 common Git packed-refs")?;
    Ok(R3OptionalGitHistoryPackedRefsState::Present(
        R3GitHistoryPackedRefsIdentity {
            bytes: observed.bytes,
            git_file_mode: observed.git_file_mode,
            git_blob_oid_sha1: observed.git_blob_oid_sha1,
            identity: observed.identity,
        },
    ))
}

#[cfg(unix)]
fn r3_parse_git_packed_refs(bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_R3_GIT_PACKED_REFS_BYTES {
        return Err(Error::approval(
            "R3 common Git packed-refs exceeds its fixed 1 MiB parser bound",
        ));
    }
    if bytes.is_empty() {
        return Ok(());
    }
    let Some(lines) = bytes.strip_suffix(b"\n") else {
        return Err(Error::approval(
            "R3 common Git packed-refs must end with exactly newline-terminated records",
        ));
    };
    let mut saw_header = false;
    let mut saw_reference = false;
    // Strict accepted grammar: a peeled `^<sha1>` record is optional only
    // after one reference and only when the one leading header declares
    // `peeled`.  `fully-peeled` is a stronger form of that declaration and
    // must be paired with `peeled`; the header is a capability declaration,
    // so neither declaration requires every reference to carry a peeled line.
    let mut peeled_records_permitted = false;
    let mut may_have_peeled_oid = false;
    for line in lines.split(|byte| *byte == b'\n') {
        if line.is_empty() {
            return Err(Error::approval(
                "R3 common Git packed-refs contains a blank record",
            ));
        }
        if line.starts_with(b"#") {
            if saw_header || saw_reference {
                return Err(Error::approval(
                    "R3 common Git packed-refs has a header outside its one leading record",
                ));
            }
            peeled_records_permitted = r3_validate_git_packed_refs_header(line)?;
            saw_header = true;
            may_have_peeled_oid = false;
            continue;
        }
        if line.starts_with(b"^") {
            if !peeled_records_permitted
                || !may_have_peeled_oid
                || !r3_is_lowercase_sha1_oid(&line[1..])
            {
                return Err(Error::approval(
                    "R3 common Git packed-refs has an undeclared, malformed, orphan, or repeated peeled object record",
                ));
            }
            may_have_peeled_oid = false;
            continue;
        }
        let reference = r3_parse_git_packed_ref_record(line)?;
        if reference.starts_with(b"refs/replace/") {
            return Err(Error::approval(
                "R3 common Git packed-refs contains a refs/replace history-rewrite reference",
            ));
        }
        saw_reference = true;
        may_have_peeled_oid = peeled_records_permitted;
    }
    Ok(())
}

#[cfg(unix)]
fn r3_validate_git_packed_refs_header(line: &[u8]) -> Result<bool> {
    const PREFIX: &[u8] = b"# pack-refs with: ";
    let Some(flags) = line.strip_prefix(PREFIX) else {
        return Err(Error::approval(
            "R3 common Git packed-refs has an unsupported header record",
        ));
    };
    if flags.is_empty() {
        return Err(Error::approval(
            "R3 common Git packed-refs header has no declared capabilities",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut peeled = false;
    let mut fully_peeled = false;
    for flag in flags.split(|byte| *byte == b' ') {
        if flag.is_empty()
            || !matches!(flag, b"peeled" | b"fully-peeled" | b"sorted")
            || !seen.insert(flag)
        {
            return Err(Error::approval(
                "R3 common Git packed-refs header has malformed, unknown, or repeated capabilities",
            ));
        }
        peeled |= flag == b"peeled";
        fully_peeled |= flag == b"fully-peeled";
    }
    if fully_peeled && !peeled {
        return Err(Error::approval(
            "R3 common Git packed-refs fully-peeled capability requires the peeled capability",
        ));
    }
    Ok(peeled)
}

#[cfg(unix)]
fn r3_parse_git_packed_ref_record(line: &[u8]) -> Result<&[u8]> {
    let Some(separator) = line.iter().position(|byte| *byte == b' ') else {
        return Err(Error::approval(
            "R3 common Git packed-refs reference record lacks its required object/ref separator",
        ));
    };
    if separator != 40
        || separator + 1 >= line.len()
        || line[separator + 1..].iter().any(|byte| *byte == b' ')
        || !r3_is_lowercase_sha1_oid(&line[..separator])
        || !r3_is_strict_packed_ref_name(&line[separator + 1..])
    {
        return Err(Error::approval(
            "R3 common Git packed-refs has a malformed object/ref record",
        ));
    }
    Ok(&line[separator + 1..])
}

#[cfg(unix)]
fn r3_is_lowercase_sha1_oid(value: &[u8]) -> bool {
    value.len() == 40
        && value
            .iter()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

#[cfg(unix)]
fn r3_is_strict_packed_ref_name(value: &[u8]) -> bool {
    value.starts_with(b"refs/")
        && value.len() > b"refs/".len()
        && !value.ends_with(b"/")
        && !value
            .windows(2)
            .any(|window| window == b".." || window == b"@{")
        && value.iter().copied().all(|byte| {
            !byte.is_ascii_control()
                && !matches!(byte, b' ' | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\')
        })
        && value.split(|byte| *byte == b'/').all(|component| {
            !component.is_empty()
                && component != b"."
                && component != b".."
                && !component.starts_with(b".")
                && !component.ends_with(b".")
                && !component.ends_with(b".lock")
        })
}

#[cfg(unix)]
fn r3_capture_git_history_boundary_state(
    git_directory: &FixedRepositoryDescriptor,
    label: &str,
) -> Result<R3GitHistoryBoundaryState> {
    let Some(info) = r3_open_optional_git_history_directory(
        git_directory,
        "info",
        &format!("{label} info directory"),
    )?
    else {
        r3_require_optional_git_history_path_absent(git_directory, "shallow", label)?;
        return Ok(R3GitHistoryBoundaryState {
            info: R3OptionalGitHistoryDirectoryState::Absent,
        });
    };
    let info_identity = r3_directory_identity(&info, &format!("{label} info directory"))?;
    r3_require_optional_git_history_path_absent(&info, "grafts", &format!("{label} info"))?;
    require_r3_directory_identity(&info, &info_identity, &format!("{label} info directory"))?;
    r3_require_optional_git_history_path_absent(git_directory, "shallow", label)?;
    Ok(R3GitHistoryBoundaryState {
        info: R3OptionalGitHistoryDirectoryState::Present(info_identity),
    })
}

#[cfg(unix)]
fn r3_require_optional_git_history_path_absent(
    parent: &FixedRepositoryDescriptor,
    name: &str,
    label: &str,
) -> Result<()> {
    let Some(present) = parent.open_child_no_follow(
        std::ffi::OsStr::new(name),
        &format!("{label} {name}"),
        true,
    )?
    else {
        return Ok(());
    };
    // Even though any presence is a refusal, verify the just-opened
    // descriptor cannot leak across a later exec before returning it.
    require_r3_file_cloexec(&present, &format!("{label} {name}"))?;
    Err(Error::approval(format!(
        "descriptor-opened {label} {name} history-rewrite metadata must be absent"
    )))
}

/// The two reviewed Apple Git identities, including exact regular-file mode
/// and byte length. Construction alone neither opens nor executes host Git.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitToolExpectation {
    dispatcher_path: PathBuf,
    dispatcher_mode: u32,
    dispatcher_byte_len: u64,
    dispatcher_sha256: Sha256,
    executor_path: PathBuf,
    executor_mode: u32,
    executor_byte_len: u64,
    executor_sha256: Sha256,
}

#[cfg(unix)]
impl R3GitToolExpectation {
    /// Builds the fixed reviewed host expectation without touching either path.
    fn fixed() -> Result<Self> {
        let dispatcher_path = PathBuf::from(R3_GIT_DISPATCHER_PATH);
        let executor_path = PathBuf::from(R3_GIT_DIRECT_EXECUTOR_PATH);
        if !r3_is_clean_absolute_path(&dispatcher_path)
            || !r3_is_clean_absolute_path(&executor_path)
        {
            return Err(Error::approval(
                "R3 fixed Git dispatcher/executor paths must be clean absolute paths",
            ));
        }
        Ok(Self {
            dispatcher_path,
            dispatcher_mode: R3_GIT_DISPATCHER_MODE,
            dispatcher_byte_len: R3_GIT_DISPATCHER_BYTE_LEN,
            dispatcher_sha256: approval_sha256(
                R3_GIT_DISPATCHER_SHA256.to_owned(),
                "R3 fixed Git dispatcher SHA-256",
            )?,
            executor_path,
            executor_mode: R3_GIT_DIRECT_EXECUTOR_MODE,
            executor_byte_len: R3_GIT_DIRECT_EXECUTOR_BYTE_LEN,
            executor_sha256: approval_sha256(
                R3_GIT_DIRECT_EXECUTOR_SHA256.to_owned(),
                "R3 fixed direct Git executor SHA-256",
            )?,
        })
    }
}

/// A closed Git-tool identity refusal exposes only the reviewed durable code.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct R3GitToolIdentityRefusal {
    code: R3ReadinessFailureCode,
}

#[cfg(unix)]
type R3GitToolIdentityResult<T> = std::result::Result<T, R3GitToolIdentityRefusal>;

/// One retained no-follow Git executable and its complete observed identity.
#[cfg(unix)]
#[derive(Debug)]
struct R3GitRetainedToolFile {
    path: PathBuf,
    file: File,
    identity: R3GitToolFileIdentity,
}

/// The path and filesystem facts that must remain unchanged across all calls.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitToolFileIdentity {
    path: PathBuf,
    descriptor: FixedDescriptorIdentity,
    mode: u32,
    sha256: Sha256,
}

/// Retains both reviewed Git files while keeping the dispatcher unlaunchable.
#[cfg(unix)]
#[derive(Debug)]
struct R3GitToolBinding {
    expectation: R3GitToolExpectation,
    dispatcher: R3GitRetainedToolFile,
    executor: R3GitRetainedToolFile,
}

#[cfg(unix)]
impl R3GitToolBinding {
    /// Opens, hashes, and retains both exact files through no-follow walks.
    fn retain(expectation: &R3GitToolExpectation) -> R3GitToolIdentityResult<Self> {
        let dispatcher = r3_git_retain_tool_file(
            &expectation.dispatcher_path,
            expectation.dispatcher_mode,
            expectation.dispatcher_byte_len,
            &expectation.dispatcher_sha256,
            "R3 Git dispatcher",
        )?;
        let executor = r3_git_retain_tool_file(
            &expectation.executor_path,
            expectation.executor_mode,
            expectation.executor_byte_len,
            &expectation.executor_sha256,
            "R3 Git direct executor",
        )?;
        Ok(Self {
            expectation: expectation.clone(),
            dispatcher,
            executor,
        })
    }

    /// Revalidates each held descriptor and a fresh no-follow path reopening.
    fn recheck(&mut self) -> R3GitToolIdentityResult<()> {
        r3_git_recheck_tool_file(
            &mut self.dispatcher,
            self.expectation.dispatcher_mode,
            self.expectation.dispatcher_byte_len,
            &self.expectation.dispatcher_sha256,
            "R3 Git dispatcher",
        )?;
        r3_git_recheck_tool_file(
            &mut self.executor,
            self.expectation.executor_mode,
            self.expectation.executor_byte_len,
            &self.expectation.executor_sha256,
            "R3 Git direct executor",
        )
    }

    /// Confirms identity retention itself launches no process.
    #[cfg(test)]
    fn process_launch_count(&self) -> u8 {
        0
    }
}

/// Opens a clean absolute leaf without following any ancestor or leaf symlink.
#[cfg(unix)]
fn r3_git_retain_tool_file(
    path: &Path,
    expected_mode: u32,
    expected_byte_len: u64,
    expected_sha256: &Sha256,
    label: &str,
) -> R3GitToolIdentityResult<R3GitRetainedToolFile> {
    if !r3_is_clean_absolute_path(path) {
        return r3_git_tool_identity_failure();
    }
    let parent_path = path.parent().ok_or_else(r3_git_tool_identity_refusal)?;
    let leaf = path.file_name().ok_or_else(r3_git_tool_identity_refusal)?;
    let parent = FixedRepositoryDescriptor::open_absolute_no_follow(parent_path, label)
        .map_err(|_| r3_git_tool_identity_refusal())?;
    require_r3_file_cloexec(&parent.directory, label)
        .map_err(|_| r3_git_tool_identity_refusal())?;
    let mut file = parent
        .open_child_no_follow(leaf, label, false)
        .map_err(|_| r3_git_tool_identity_refusal())?
        .ok_or_else(r3_git_tool_identity_refusal)?;
    let identity = r3_git_read_tool_file_identity(
        &mut file,
        path,
        expected_mode,
        expected_byte_len,
        expected_sha256,
        label,
    )?;
    Ok(R3GitRetainedToolFile {
        path: path.to_path_buf(),
        file,
        identity,
    })
}

/// Rechecks the retained descriptor and the current absolute path identity.
#[cfg(unix)]
fn r3_git_recheck_tool_file(
    retained: &mut R3GitRetainedToolFile,
    expected_mode: u32,
    expected_byte_len: u64,
    expected_sha256: &Sha256,
    label: &str,
) -> R3GitToolIdentityResult<()> {
    let held = r3_git_read_tool_file_identity(
        &mut retained.file,
        &retained.path,
        expected_mode,
        expected_byte_len,
        expected_sha256,
        label,
    )?;
    if held != retained.identity {
        return r3_git_tool_identity_failure();
    }
    let mut fresh = r3_git_retain_tool_file(
        &retained.path,
        expected_mode,
        expected_byte_len,
        expected_sha256,
        label,
    )?;
    let fresh_identity = r3_git_read_tool_file_identity(
        &mut fresh.file,
        &fresh.path,
        expected_mode,
        expected_byte_len,
        expected_sha256,
        label,
    )?;
    if fresh_identity != retained.identity {
        return r3_git_tool_identity_failure();
    }
    Ok(())
}

/// Streams exactly the expected length and binds metadata before and after hashing.
#[cfg(unix)]
fn r3_git_read_tool_file_identity(
    file: &mut File,
    path: &Path,
    expected_mode: u32,
    expected_byte_len: u64,
    expected_sha256: &Sha256,
    label: &str,
) -> R3GitToolIdentityResult<R3GitToolFileIdentity> {
    require_r3_file_cloexec(file, label).map_err(|_| r3_git_tool_identity_refusal())?;
    let before = file
        .metadata()
        .map_err(|_| r3_git_tool_identity_refusal())?;
    if !before.is_file() || before.mode() != expected_mode || before.len() != expected_byte_len {
        return r3_git_tool_identity_failure();
    }
    let descriptor = fixed_descriptor_identity(&before);
    file.seek(SeekFrom::Start(0))
        .map_err(|_| r3_git_tool_identity_refusal())?;
    let mut digest = DigestSha256::new();
    let mut buffer = [0_u8; R3_GIT_TOOL_STREAM_BUFFER_BYTES];
    let mut byte_count = 0_u64;
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| r3_git_tool_identity_refusal())?;
        if count == 0 {
            break;
        }
        byte_count = byte_count
            .checked_add(count as u64)
            .ok_or_else(r3_git_tool_identity_refusal)?;
        if byte_count > expected_byte_len {
            return r3_git_tool_identity_failure();
        }
        digest.update(&buffer[..count]);
    }
    let after = file
        .metadata()
        .map_err(|_| r3_git_tool_identity_refusal())?;
    let sha256 = approval_sha256(
        format!("{:x}", digest.finalize()),
        "R3 Git executable SHA-256",
    )
    .map_err(|_| r3_git_tool_identity_refusal())?;
    if byte_count != expected_byte_len
        || !after.is_file()
        || after.mode() != expected_mode
        || fixed_descriptor_identity(&after) != descriptor
        || &sha256 != expected_sha256
    {
        return r3_git_tool_identity_failure();
    }
    Ok(R3GitToolFileIdentity {
        path: path.to_path_buf(),
        descriptor,
        mode: expected_mode,
        sha256,
    })
}

/// Produces the sole durable refusal for every Git filesystem identity mismatch.
#[cfg(unix)]
fn r3_git_tool_identity_refusal() -> R3GitToolIdentityRefusal {
    R3GitToolIdentityRefusal {
        code: R3ReadinessFailureCode::GitExecutableIdentityMismatch,
    }
}

/// Returns a typed identity failure without exposing path-specific free text.
#[cfg(unix)]
fn r3_git_tool_identity_failure<T>() -> R3GitToolIdentityResult<T> {
    Err(r3_git_tool_identity_refusal())
}

/// A semantic Git commit object ID. It intentionally remains distinct from a
/// Git blob OID and from the SHA-256 executable-input scope digest.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitCommitOid(String);

#[cfg(unix)]
impl R3GitCommitOid {
    fn try_new(value: String, field: &str) -> Result<Self> {
        if !r3_is_lowercase_sha1_oid(value.as_bytes()) {
            return Err(Error::approval(format!(
                "{field} must be exactly 40 lower-case hexadecimal Git commit bytes"
            )));
        }
        Ok(Self(value))
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

/// `S`, the separately validated SHA-256 executable-input scope. A caller
/// cannot supply it as a ref suffix or arbitrary command argument.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitScopeSha256(Sha256);

#[cfg(unix)]
impl R3GitScopeSha256 {
    fn from_validated(value: Sha256) -> Self {
        Self(value)
    }

    fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitDerivedRef(String);

#[cfg(unix)]
impl R3GitDerivedRef {
    fn as_str(&self) -> &str {
        &self.0
    }
}

/// The four only external refs. Their suffixes can be derived only from the
/// typed scope digest or measured `H` commit object in this private contract.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitDerivedRefs {
    review_material: R3GitDerivedRef,
    precommit_review: R3GitDerivedRef,
    clean_confirmation: R3GitDerivedRef,
    issue_observation: R3GitDerivedRef,
}

#[cfg(unix)]
impl R3GitDerivedRefs {
    fn from_scope_and_head(scope: &R3GitScopeSha256, h: &R3GitCommitOid) -> Self {
        Self {
            review_material: R3GitDerivedRef(format!(
                "refs/powerscope/cell-current/r3/review-material/{}",
                scope.as_str()
            )),
            precommit_review: R3GitDerivedRef(format!(
                "refs/powerscope/cell-current/r3/precommit-review/{}",
                scope.as_str()
            )),
            clean_confirmation: R3GitDerivedRef(format!(
                "refs/powerscope/cell-current/r3/clean-confirmation/{}",
                h.as_str()
            )),
            issue_observation: R3GitDerivedRef(format!(
                "refs/powerscope/cell-current/r3/issue-observation/{}",
                h.as_str()
            )),
        }
    }
}

/// This wrapper marks an object ID as coming from the later validated direct
/// `R` result. No string-to-batch-input conversion exists in this contract.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitVerifiedDirectBlobOid(GitBlobOidSha1);

#[cfg(unix)]
impl R3GitVerifiedDirectBlobOid {
    fn from_validated_direct_ref(value: GitBlobOidSha1) -> Self {
        Self(value)
    }

    fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// Each field names the derived ref whose direct blob check created the typed
/// OID. This prevents positional strings from reaching either batch plan.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitValidatedDirectBlobOids {
    review_material: R3GitVerifiedDirectBlobOid,
    precommit_review: R3GitVerifiedDirectBlobOid,
    clean_confirmation: R3GitVerifiedDirectBlobOid,
    issue_observation: R3GitVerifiedDirectBlobOid,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitAdmissionDerivedValues {
    h: R3GitCommitOid,
    g: R3GitCommitOid,
    refs: R3GitDerivedRefs,
    direct_blobs: R3GitValidatedDirectBlobOids,
}

#[cfg(unix)]
impl R3GitAdmissionDerivedValues {
    fn new(
        scope: R3GitScopeSha256,
        h: R3GitCommitOid,
        g: R3GitCommitOid,
        direct_blobs: R3GitValidatedDirectBlobOids,
    ) -> Self {
        let refs = R3GitDerivedRefs::from_scope_and_head(&scope, &h);
        Self {
            h,
            g,
            refs,
            direct_blobs,
        }
    }
}

/// A retained descriptor plus the only absolute path derived from it. The
/// construction is disconnected from runtime lifecycle ownership: it cannot
/// create hooks/environment roots, reserve a label, or run Git.
#[cfg(unix)]
struct R3GitRetainedDirectory {
    descriptor: FixedRepositoryDescriptor,
    identity: R3DirectoryIdentity,
}

#[cfg(unix)]
impl R3GitRetainedDirectory {
    fn retain(directory: &FixedRepositoryDescriptor, label: &str) -> Result<Self> {
        let descriptor = directory.duplicate(label)?;
        if !r3_is_clean_absolute_path(&descriptor.path) {
            return Err(Error::approval(format!(
                "descriptor-derived {label} path is not a clean absolute path"
            )));
        }
        require_r3_file_cloexec(&descriptor.directory, label)?;
        let identity = r3_directory_identity(&descriptor, label)?;
        Ok(Self {
            descriptor,
            identity,
        })
    }

    fn path(&self) -> &Path {
        &self.descriptor.path
    }

    fn require_held_identity(&self, label: &str) -> Result<()> {
        require_r3_file_cloexec(&self.descriptor.directory, label)?;
        require_r3_directory_identity(&self.descriptor, &self.identity, label)
    }
}

#[cfg(unix)]
struct R3GitRetainedRegularFile {
    path: PathBuf,
    file: File,
    identity: FixedDescriptorIdentity,
}

#[cfg(unix)]
impl R3GitRetainedRegularFile {
    fn retain_child(parent: &FixedRepositoryDescriptor, name: &str, label: &str) -> Result<Self> {
        let file = parent.open_regular_child(name, label)?;
        require_r3_file_cloexec(&file, label)?;
        let metadata = file.metadata().map_err(|error| {
            Error::approval(format!(
                "could not inspect descriptor-opened {label}: {error}"
            ))
        })?;
        if !metadata.is_file() {
            return Err(Error::approval(format!(
                "descriptor-opened {label} is not a regular file"
            )));
        }
        let path = parent.path.join(name);
        if !r3_is_clean_absolute_path(&path) {
            return Err(Error::approval(format!(
                "descriptor-derived {label} path is not a clean absolute path"
            )));
        }
        Ok(Self {
            path,
            file,
            identity: fixed_descriptor_identity(&metadata),
        })
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn require_held_identity(&self, label: &str) -> Result<()> {
        require_r3_file_cloexec(&self.file, label)?;
        let metadata = self.file.metadata().map_err(|error| {
            Error::approval(format!(
                "could not inspect retained descriptor-opened {label}: {error}"
            ))
        })?;
        if !metadata.is_file() {
            return Err(Error::approval(format!(
                "retained descriptor-opened {label} is not a regular file"
            )));
        }
        if fixed_descriptor_identity(&metadata) != self.identity {
            return Err(Error::approval(format!(
                "retained descriptor-opened {label} identity changed"
            )));
        }
        Ok(())
    }
}

/// A private typed refusal for the descriptor-owned temporary Git roots.  The
/// later admission workflow owns durable/public failure records, so this slice
/// keeps the code and its bounded detail entirely inside the input boundary.
#[cfg(unix)]
#[derive(Debug)]
struct R3GitTemporaryRootsRefusal {
    code: R3ReadinessFailureCode,
    detail: String,
    // When setup fails after a root becomes cleanup-owned, the first cleanup
    // failure is authoritative while this retained private detail explains the
    // earlier setup failure that caused cleanup to begin.
    prior_setup_failure: Option<R3GitTemporaryRootsPriorSetupFailure>,
    // The owned cleanup graph is fixed: hooks plus environment config, HOME,
    // XDG_CONFIG_HOME, and environment root. Therefore one primary failure can
    // carry at most four later failures, each with separately bounded detail.
    secondary_cleanup_failures: Vec<R3GitTemporaryRootsSecondaryFailure>,
}

#[cfg(unix)]
#[derive(Debug)]
struct R3GitTemporaryRootsPriorSetupFailure {
    code: R3ReadinessFailureCode,
    detail: String,
}

#[cfg(unix)]
#[derive(Debug)]
struct R3GitTemporaryRootsSecondaryFailure {
    code: R3ReadinessFailureCode,
    detail: String,
}

#[cfg(unix)]
type R3GitTemporaryRootsResult<T> = std::result::Result<T, R3GitTemporaryRootsRefusal>;

#[cfg(unix)]
impl R3GitTemporaryRootsRefusal {
    fn from_error(code: R3ReadinessFailureCode, error: Error) -> Self {
        let detail = error.to_string();
        let detail = if detail.len() <= MAX_R3_GIT_TEMPORARY_ROOT_DETAIL_BYTES {
            detail
        } else {
            "descriptor-owned R3 Git temporary-root detail exceeded its private byte cap".to_owned()
        };
        Self {
            code,
            detail,
            prior_setup_failure: None,
            secondary_cleanup_failures: Vec::with_capacity(
                MAX_R3_GIT_TEMPORARY_ROOT_SECONDARY_CLEANUP_FAILURES,
            ),
        }
    }

    fn cleanup_precedes_setup(mut cleanup: Self, setup: Self) -> Self {
        debug_assert!(
            cleanup.prior_setup_failure.is_none(),
            "a newly observed cleanup failure has no earlier setup detail"
        );
        cleanup.prior_setup_failure = Some(setup.prior_setup_failure.unwrap_or(
            R3GitTemporaryRootsPriorSetupFailure {
                code: setup.code,
                detail: setup.detail,
            },
        ));
        cleanup
    }

    fn append_cleanup_failure(&mut self, secondary: Self) {
        let appended_count = 1usize
            .checked_add(secondary.secondary_cleanup_failures.len())
            .expect("the fixed R3 Git cleanup failure count fits usize");
        debug_assert!(
            self.secondary_cleanup_failures.len() + appended_count
                <= MAX_R3_GIT_TEMPORARY_ROOT_SECONDARY_CLEANUP_FAILURES,
            "the fixed R3 Git cleanup topology has at most four secondary failures"
        );
        self.secondary_cleanup_failures
            .push(R3GitTemporaryRootsSecondaryFailure {
                code: secondary.code,
                detail: secondary.detail,
            });
        self.secondary_cleanup_failures
            .extend(secondary.secondary_cleanup_failures);
    }
}

#[cfg(unix)]
fn r3_git_record_cleanup_result(
    primary: &mut Option<R3GitTemporaryRootsRefusal>,
    result: R3GitTemporaryRootsResult<()>,
) {
    if let Err(refusal) = result {
        match primary {
            Some(primary) => primary.append_cleanup_failure(refusal),
            None => *primary = Some(refusal),
        }
    }
}

#[cfg(unix)]
fn r3_git_join_cleanup_results(
    first: R3GitTemporaryRootsResult<()>,
    second: R3GitTemporaryRootsResult<()>,
) -> R3GitTemporaryRootsResult<()> {
    match (first, second) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(primary), Ok(())) | (Ok(()), Err(primary)) => Err(primary),
        (Err(mut primary), Err(secondary)) => {
            primary.append_cleanup_failure(secondary);
            Err(primary)
        }
    }
}

/// Preserve the earliest cleanup failure as the private top-level result. If
/// setup already encountered a cleanup failure, later independent cleanup is
/// secondary rather than replacing that first cleanup result.
#[cfg(unix)]
fn r3_git_finish_setup_with_cleanup(
    setup: R3GitTemporaryRootsRefusal,
    cleanup: R3GitTemporaryRootsResult<()>,
) -> R3GitTemporaryRootsRefusal {
    match cleanup {
        Ok(()) => setup,
        Err(cleanup) if setup.prior_setup_failure.is_some() => {
            let mut first_cleanup = setup;
            first_cleanup.append_cleanup_failure(cleanup);
            first_cleanup
        }
        Err(cleanup) => R3GitTemporaryRootsRefusal::cleanup_precedes_setup(cleanup, setup),
    }
}

#[cfg(unix)]
#[derive(Debug)]
enum R3GitOwnedRemovalFailure {
    Identity(Error),
    Cleanup(Error),
}

#[cfg(unix)]
type R3GitOwnedRemovalResult<T> = std::result::Result<T, R3GitOwnedRemovalFailure>;

#[cfg(unix)]
impl R3GitOwnedRemovalFailure {
    fn into_refusal(
        self,
        identity_code: R3ReadinessFailureCode,
        cleanup_code: R3ReadinessFailureCode,
    ) -> R3GitTemporaryRootsRefusal {
        match self {
            Self::Identity(error) => R3GitTemporaryRootsRefusal::from_error(identity_code, error),
            Self::Cleanup(error) => R3GitTemporaryRootsRefusal::from_error(cleanup_code, error),
        }
    }
}

#[cfg(unix)]
fn r3_git_identity_result<T>(result: Result<T>) -> R3GitOwnedRemovalResult<T> {
    result.map_err(R3GitOwnedRemovalFailure::Identity)
}

#[cfg(unix)]
fn r3_open_git_temporary_roots_parent(
    repository: &FixedRepositoryDescriptor,
) -> Result<FixedRepositoryDescriptor> {
    let relative_path = RelativePath::try_new(
        R3_GIT_SCRATCH_PARENT_RELATIVE_PATH.to_owned(),
        "R3 Git temporary-root scratch parent",
    )?;
    r3_open_relative_directory(
        repository,
        &relative_path,
        "R3 Git temporary-root scratch/cell-current parent",
    )
}

#[cfg(unix)]
fn r3_git_require_empty_directory(
    directory: &FixedRepositoryDescriptor,
    label: &str,
) -> Result<()> {
    r3_visit_descriptor_directory_entries(directory, label, |name| {
        if name == b"." || name == b".." {
            return Ok(());
        }
        Err(Error::approval(format!(
            "descriptor-opened {label} must be empty but contains an entry"
        )))
    })
}

#[cfg(unix)]
fn r3_git_reopen_retained_directory(
    retained: &R3GitRetainedDirectory,
    label: &str,
) -> Result<FixedRepositoryDescriptor> {
    retained.require_held_identity(label)?;
    let fresh = FixedRepositoryDescriptor::open_absolute_no_follow(
        retained.path(),
        &format!("fresh {label}"),
    )?;
    require_r3_file_cloexec(&fresh.directory, &format!("fresh {label}"))?;
    if r3_directory_identity(&fresh, &format!("fresh {label}"))? != retained.identity {
        return Err(Error::approval(format!(
            "fresh descriptor-walked {label} identity differs from its retained descriptor"
        )));
    }
    Ok(fresh)
}

#[cfg(unix)]
fn r3_git_reopen_owned_directory(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    owned: &R3GitRetainedDirectory,
    label: &str,
) -> Result<FixedRepositoryDescriptor> {
    parent.require_held_identity(&format!("{label} parent"))?;
    owned.require_held_identity(label)?;
    if owned.identity.device != parent.identity.device {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not on its retained parent device"
        )));
    }
    let fresh_parent = r3_git_reopen_retained_directory(parent, &format!("{label} parent"))?;
    let fresh = fresh_parent.open_directory_child(leaf, &format!("fresh {label}"))?;
    require_r3_file_cloexec(&fresh.directory, &format!("fresh {label}"))?;
    let fresh_identity = r3_directory_identity(&fresh, &format!("fresh {label}"))?;
    if fresh_identity != owned.identity || fresh_identity.device != parent.identity.device {
        return Err(Error::approval(format!(
            "fresh descriptor-opened {label} identity or device differs from its retained root"
        )));
    }
    Ok(fresh)
}

#[cfg(unix)]
fn r3_git_require_zero_byte_regular_file(
    file: &R3GitRetainedRegularFile,
    label: &str,
) -> Result<()> {
    file.require_held_identity(label)?;
    let metadata = file.file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect retained descriptor-opened {label}: {error}"
        ))
    })?;
    if !metadata.is_file() || metadata.len() != 0 || metadata.nlink() != 1 {
        return Err(Error::approval(format!(
            "retained descriptor-opened {label} is not the exclusive zero-byte regular file"
        )));
    }
    Ok(())
}

#[cfg(unix)]
fn r3_git_reopen_owned_zero_byte_regular_file(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    owned: &R3GitRetainedRegularFile,
    label: &str,
) -> Result<File> {
    parent.require_held_identity(&format!("{label} parent"))?;
    if owned.identity.device != parent.identity.device {
        return Err(Error::approval(format!(
            "retained descriptor-opened {label} is not on its retained parent device"
        )));
    }
    r3_git_require_zero_byte_regular_file(owned, label)?;
    let fresh_parent = r3_git_reopen_retained_directory(parent, &format!("{label} parent"))?;
    let fresh = fresh_parent.open_regular_child(leaf, &format!("fresh {label}"))?;
    require_r3_file_cloexec(&fresh, &format!("fresh {label}"))?;
    let metadata = fresh.metadata().map_err(|error| {
        Error::approval(format!(
            "could inspect fresh descriptor-opened {label}: {error}"
        ))
    })?;
    if !metadata.is_file()
        || metadata.len() != 0
        || metadata.nlink() != 1
        || fixed_descriptor_identity(&metadata) != owned.identity
        || fixed_descriptor_identity(&metadata).device != parent.identity.device
    {
        return Err(Error::approval(format!(
            "fresh descriptor-opened {label} differs from its retained exclusive zero-byte file or parent device"
        )));
    }
    Ok(fresh)
}

#[cfg(unix)]
fn r3_git_require_environment_root_shape(
    root: &FixedRepositoryDescriptor,
    label: &str,
) -> Result<()> {
    let mut saw_home = false;
    let mut saw_xdg_config_home = false;
    let mut saw_gitconfig = false;
    r3_visit_descriptor_directory_entries(root, label, |name| {
        if name == b"." || name == b".." {
            return Ok(());
        }
        match name {
            b"home" if !saw_home => saw_home = true,
            b"xdg-config-home" if !saw_xdg_config_home => saw_xdg_config_home = true,
            b"gitconfig" if !saw_gitconfig => saw_gitconfig = true,
            _ => {
                return Err(Error::approval(format!(
                    "descriptor-opened {label} contains an unexpected or repeated direct child"
                )));
            }
        }
        Ok(())
    })?;
    if !saw_home || !saw_xdg_config_home || !saw_gitconfig {
        return Err(Error::approval(format!(
            "descriptor-opened {label} does not have the exact HOME, XDG_CONFIG_HOME, and gitconfig children"
        )));
    }
    if r3_descriptor_child_file_type(root, R3_GIT_HOME_LEAF, label)? != libc::S_IFDIR as u32
        || r3_descriptor_child_file_type(root, R3_GIT_XDG_CONFIG_HOME_LEAF, label)?
            != libc::S_IFDIR as u32
        || r3_descriptor_child_file_type(root, R3_GIT_GLOBAL_CONFIG_LEAF, label)?
            != libc::S_IFREG as u32
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} has a Git-environment child with the wrong type"
        )));
    }
    Ok(())
}

#[cfg(unix)]
struct R3GitOwnedChildLstat {
    identity: FixedDescriptorIdentity,
    file_type: u32,
    link_count: u64,
}

#[cfg(unix)]
fn r3_git_lstat_owned_child(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
) -> Result<R3GitOwnedChildLstat> {
    parent.require_held_identity(&format!("{label} parent"))?;
    let leaf = r3_cstring_provisioned_source_component(leaf, label)?;
    let mut status = std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe {
        libc::fstatat(
            parent.descriptor.directory.as_raw_fd(),
            leaf.as_ptr(),
            status.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "could not lstat descriptor-opened {label} at the owned-cleanup mutation boundary: {}",
            std::io::Error::last_os_error()
        )));
    }
    let status = unsafe { status.assume_init() };
    let byte_len = u64::try_from(status.st_size).map_err(|_| {
        Error::approval(format!(
            "descriptor-opened {label} has a negative byte length at the owned-cleanup mutation boundary"
        ))
    })?;
    Ok(R3GitOwnedChildLstat {
        identity: FixedDescriptorIdentity {
            byte_len,
            device: status.st_dev as u64,
            inode: status.st_ino as u64,
        },
        file_type: status.st_mode as u32 & libc::S_IFMT as u32,
        link_count: status.st_nlink as u64,
    })
}

/// Remove a directory created by the private creation guard before it could
/// retain its own descriptor. The guard carries the no-follow `lstat` identity
/// captured immediately after `mkdirat`, so a later replacement is refused
/// rather than deleted. As with every `lstat`/`unlinkat` pair, this records no
/// impossible zero-instruction atomicity guarantee.
#[cfg(unix)]
fn r3_git_unlinkat_created_directory_by_identity(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    expected: &R3DirectoryIdentity,
    label: &str,
) -> R3GitOwnedRemovalResult<()> {
    r3_git_identity_result(parent.require_held_identity(&format!("{label} parent")))?;
    let observed = r3_git_identity_result(r3_git_lstat_owned_child(parent, leaf, label))?;
    if observed.file_type != libc::S_IFDIR as u32
        || observed.identity.device != parent.identity.device
        || observed.identity.device != expected.device
        || observed.identity.inode != expected.inode
    {
        return Err(R3GitOwnedRemovalFailure::Identity(Error::approval(format!(
            "descriptor-opened {label} no longer has the exact creation-guard directory identity at the cleanup mutation boundary"
        ))));
    }
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Identity)?;
    if unsafe {
        libc::unlinkat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            libc::AT_REMOVEDIR,
        )
    } != 0
    {
        return Err(R3GitOwnedRemovalFailure::Cleanup(Error::approval(format!(
            "could not remove descriptor-opened newly created {label}: {}",
            std::io::Error::last_os_error()
        ))));
    }
    r3_sync_directory(&parent.descriptor, label).map_err(R3GitOwnedRemovalFailure::Cleanup)?;
    r3_require_absent_child(&parent.descriptor, leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Cleanup)
}

/// An owned cleanup guard exists from the first successfully captured
/// descriptor-relative identity after `mkdirat` until the new directory is
/// retained. If that identity capture itself fails, no exact expected identity
/// exists and the code deliberately refuses without deleting by name.
#[cfg(unix)]
struct R3GitOwnedDirectoryCreationGuard<'a> {
    parent: &'a R3GitRetainedDirectory,
    leaf: &'a str,
    label: &'a str,
    identity: R3DirectoryIdentity,
    armed: bool,
}

#[cfg(unix)]
impl<'a> R3GitOwnedDirectoryCreationGuard<'a> {
    fn after_mkdir(
        parent: &'a R3GitRetainedDirectory,
        leaf: &'a str,
        label: &'a str,
    ) -> Result<Self> {
        let observed = r3_git_lstat_owned_child(parent, leaf, label)?;
        if observed.file_type != libc::S_IFDIR as u32
            || observed.identity.device != parent.identity.device
        {
            return Err(Error::approval(format!(
                "descriptor-opened newly created {label} is not a directory on its retained parent device"
            )));
        }
        Ok(Self {
            parent,
            leaf,
            label,
            identity: R3DirectoryIdentity {
                device: observed.identity.device,
                inode: observed.identity.inode,
            },
            armed: true,
        })
    }

    fn retain_inner(&self) -> Result<R3GitRetainedDirectory> {
        r3_git_maybe_inject_directory_creation_failure_after_mkdir(
            self.parent,
            self.leaf,
            self.label,
        )?;
        let directory = self
            .parent
            .descriptor
            .open_directory_child(self.leaf, self.label)?;
        let retained = R3GitRetainedDirectory::retain(&directory, self.label)?;
        if retained.identity != self.identity
            || retained.identity.device != self.parent.identity.device
        {
            return Err(Error::approval(format!(
                "descriptor-opened newly created {} changed before it could be retained",
                self.label
            )));
        }
        Ok(retained)
    }

    fn retain(mut self) -> R3GitOwnedDirectoryCreationResult<R3GitRetainedDirectory> {
        let setup = self.retain_inner();
        match setup {
            Ok(retained) => {
                self.armed = false;
                Ok(retained)
            }
            Err(setup) => match self.cleanup() {
                Ok(()) => Err(R3GitOwnedDirectoryCreationFailure::Setup(setup)),
                Err(cleanup) => {
                    Err(R3GitOwnedDirectoryCreationFailure::SetupAndCleanup { setup, cleanup })
                }
            },
        }
    }

    fn retain_or_defer(mut self) -> R3GitOwnedDirectoryRetentionOutcome {
        match self.retain_inner() {
            Ok(retained) => {
                self.armed = false;
                R3GitOwnedDirectoryRetentionOutcome::Retained(retained)
            }
            Err(setup) => R3GitOwnedDirectoryRetentionOutcome::Deferred {
                setup,
                rollback: self.into_deferred_rollback(),
            },
        }
    }

    fn into_deferred_rollback(mut self) -> R3GitDeferredDirectoryRollback {
        debug_assert!(
            self.armed,
            "only an armed R3 Git directory creation guard can transfer rollback ownership"
        );
        self.armed = false;
        R3GitDeferredDirectoryRollback {
            leaf: self.leaf.to_owned(),
            label: self.label.to_owned(),
            identity: self.identity,
        }
    }

    fn cleanup(&mut self) -> R3GitOwnedRemovalResult<()> {
        #[cfg(test)]
        r3_git_test_record_environment_side_creation_guard_cleanup(self.leaf);
        if !self.armed {
            return Ok(());
        }
        let cleanup = r3_git_unlinkat_created_directory_by_identity(
            self.parent,
            self.leaf,
            &self.identity,
            self.label,
        );
        if cleanup.is_ok() {
            self.armed = false;
        }
        cleanup
    }
}

/// An environment-side creation guard transfers this descriptor-relative
/// rollback capability to the composite rather than deleting it immediately.
/// The composite first cleans its already-owned hooks root, then consumes this
/// capability once with the retained parent descriptor.
#[cfg(unix)]
struct R3GitDeferredDirectoryRollback {
    leaf: String,
    label: String,
    identity: R3DirectoryIdentity,
}

#[cfg(unix)]
impl R3GitDeferredDirectoryRollback {
    fn cleanup(self, parent: &R3GitRetainedDirectory) -> R3GitOwnedRemovalResult<()> {
        r3_git_unlinkat_created_directory_by_identity(
            parent,
            &self.leaf,
            &self.identity,
            &self.label,
        )
    }
}

#[cfg(unix)]
enum R3GitOwnedDirectoryRetentionOutcome {
    Retained(R3GitRetainedDirectory),
    Deferred {
        setup: Error,
        rollback: R3GitDeferredDirectoryRollback,
    },
}

#[cfg(unix)]
#[derive(Debug)]
enum R3GitOwnedDirectoryCreationFailure {
    Setup(Error),
    SetupAndCleanup {
        setup: Error,
        cleanup: R3GitOwnedRemovalFailure,
    },
}

#[cfg(unix)]
type R3GitOwnedDirectoryCreationResult<T> =
    std::result::Result<T, R3GitOwnedDirectoryCreationFailure>;

#[cfg(unix)]
impl R3GitOwnedDirectoryCreationFailure {
    fn into_refusal(
        self,
        identity_code: R3ReadinessFailureCode,
        cleanup_code: R3ReadinessFailureCode,
    ) -> R3GitTemporaryRootsRefusal {
        match self {
            Self::Setup(setup) => R3GitTemporaryRootsRefusal::from_error(identity_code, setup),
            Self::SetupAndCleanup { setup, cleanup } => {
                R3GitTemporaryRootsRefusal::cleanup_precedes_setup(
                    cleanup.into_refusal(identity_code, cleanup_code),
                    R3GitTemporaryRootsRefusal::from_error(identity_code, setup),
                )
            }
        }
    }
}

/// Exclusively create and retain one private Git lifecycle directory. From the
/// captured post-`mkdirat` identity onward, every fallible open or retention
/// step owns a guard that either proves absence or preserves a replacement.
#[cfg(unix)]
fn r3_git_create_retained_owned_directory(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
    pre_creation_failure_code: R3ReadinessFailureCode,
    identity_code: R3ReadinessFailureCode,
    cleanup_code: R3ReadinessFailureCode,
) -> R3GitTemporaryRootsResult<R3GitRetainedDirectory> {
    parent
        .require_held_identity(&format!("{label} parent"))
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    if unsafe {
        libc::mkdirat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            0o700,
        )
    } != 0
    {
        return Err(R3GitTemporaryRootsRefusal::from_error(
            pre_creation_failure_code,
            Error::approval(format!(
                "could not exclusively create descriptor-opened {label}: {}",
                std::io::Error::last_os_error()
            )),
        ));
    }
    let guard = R3GitOwnedDirectoryCreationGuard::after_mkdir(parent, leaf, label)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    guard
        .retain()
        .map_err(|failure| failure.into_refusal(identity_code, cleanup_code))
}

/// Create one private directory and either retain it or transfer its exact
/// creation guard to the environment composite. This leaves hooks-root's own
/// creation path on the immediate, standalone guard above.
#[cfg(unix)]
fn r3_git_create_retained_owned_directory_or_defer_rollback(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
    pre_creation_failure_code: R3ReadinessFailureCode,
    identity_code: R3ReadinessFailureCode,
) -> R3GitTemporaryRootsResult<R3GitOwnedDirectoryRetentionOutcome> {
    parent
        .require_held_identity(&format!("{label} parent"))
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    if unsafe {
        libc::mkdirat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            0o700,
        )
    } != 0
    {
        return Err(R3GitTemporaryRootsRefusal::from_error(
            pre_creation_failure_code,
            Error::approval(format!(
                "could not exclusively create descriptor-opened {label}: {}",
                std::io::Error::last_os_error()
            )),
        ));
    }
    let guard = R3GitOwnedDirectoryCreationGuard::after_mkdir(parent, leaf, label)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    Ok(guard.retain_or_defer())
}

/// Verify the descriptor that was returned by exclusive `openat` without
/// relying on a name lookup. The creation guard uses this before unlinking its
/// own exact file name; after unlink, the same held descriptor remains valid
/// but necessarily no longer has a link count of one.
#[cfg(unix)]
fn r3_git_require_created_zero_byte_regular_file(
    file: &File,
    expected: &FixedDescriptorIdentity,
    parent: &R3GitRetainedDirectory,
    label: &str,
    require_single_link: bool,
) -> Result<()> {
    parent.require_held_identity(&format!("{label} parent"))?;
    require_r3_file_cloexec(file, label)?;
    let metadata = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened newly created {label}: {error}"
        ))
    })?;
    if !metadata.is_file()
        || metadata.len() != 0
        || fixed_descriptor_identity(&metadata) != *expected
        || expected.device != parent.identity.device
        || (require_single_link && metadata.nlink() != 1)
    {
        return Err(Error::approval(format!(
            "descriptor-opened newly created {label} no longer has the retained exclusive zero-byte regular-file identity"
        )));
    }
    Ok(())
}

/// Remove the regular file created by the private creation guard before it
/// could be retained. The file identity comes from the exclusive `openat`
/// descriptor, so a later name replacement is refused rather than deleted.
/// The `lstat`/`unlinkat` boundary is not claimed to be atomic.
#[cfg(unix)]
fn r3_git_unlinkat_created_regular_file_by_identity(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    expected: &FixedDescriptorIdentity,
    file: &File,
    label: &str,
) -> R3GitOwnedRemovalResult<()> {
    r3_git_identity_result(r3_git_require_created_zero_byte_regular_file(
        file, expected, parent, label, true,
    ))?;
    let observed = r3_git_identity_result(r3_git_lstat_owned_child(parent, leaf, label))?;
    if observed.file_type != libc::S_IFREG as u32
        || observed.identity != *expected
        || observed.identity.device != parent.identity.device
        || observed.link_count != 1
    {
        return Err(R3GitOwnedRemovalFailure::Identity(Error::approval(format!(
            "descriptor-opened newly created {label} no longer has the exact creation-guard regular-file identity at the cleanup mutation boundary"
        ))));
    }
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Identity)?;
    if unsafe {
        libc::unlinkat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            0,
        )
    } != 0
    {
        return Err(R3GitOwnedRemovalFailure::Cleanup(Error::approval(format!(
            "could not remove descriptor-opened newly created {label}: {}",
            std::io::Error::last_os_error()
        ))));
    }
    r3_sync_directory(&parent.descriptor, label).map_err(R3GitOwnedRemovalFailure::Cleanup)?;
    r3_git_identity_result(r3_git_require_created_zero_byte_regular_file(
        file, expected, parent, label, false,
    ))?;
    r3_require_absent_child(&parent.descriptor, leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Cleanup)
}

/// An owned cleanup guard exists from the first successfully captured identity
/// on the exclusive `openat` descriptor until a fresh descriptor-walk retains
/// the exact gitconfig file. If `fstat` itself fails, no safe expected identity
/// exists and the code refuses without deleting by name.
#[cfg(unix)]
struct R3GitOwnedRegularFileCreationGuard<'a> {
    parent: &'a R3GitRetainedDirectory,
    leaf: &'a str,
    label: &'a str,
    file: File,
    identity: FixedDescriptorIdentity,
    armed: bool,
}

#[cfg(unix)]
impl<'a> R3GitOwnedRegularFileCreationGuard<'a> {
    fn after_open(
        parent: &'a R3GitRetainedDirectory,
        leaf: &'a str,
        label: &'a str,
        file: File,
    ) -> Result<Self> {
        let metadata = file.metadata().map_err(|error| {
            Error::approval(format!(
                "could not inspect exclusive descriptor-opened newly created {label}: {error}"
            ))
        })?;
        Ok(Self {
            parent,
            leaf,
            label,
            identity: fixed_descriptor_identity(&metadata),
            file,
            armed: true,
        })
    }

    fn retain_inner(&self) -> Result<R3GitRetainedRegularFile> {
        r3_git_maybe_inject_regular_file_creation_failure_after_open(
            self.parent,
            self.leaf,
            self.label,
        )?;
        r3_git_require_created_zero_byte_regular_file(
            &self.file,
            &self.identity,
            self.parent,
            self.label,
            true,
        )?;
        self.file.sync_all().map_err(|error| {
            Error::approval(format!(
                "could sync descriptor-owned newly created {}: {error}",
                self.label
            ))
        })?;
        r3_git_require_created_zero_byte_regular_file(
            &self.file,
            &self.identity,
            self.parent,
            self.label,
            true,
        )?;
        let retained =
            R3GitRetainedRegularFile::retain_child(&self.parent.descriptor, self.leaf, self.label)?;
        r3_git_require_zero_byte_regular_file(&retained, self.label)?;
        if retained.identity != self.identity
            || retained.identity.device != self.parent.identity.device
        {
            return Err(Error::approval(format!(
                "fresh descriptor-opened newly created {} changed before it could be retained",
                self.label
            )));
        }
        Ok(retained)
    }

    fn retain(mut self) -> R3GitOwnedRegularFileCreationResult<R3GitRetainedRegularFile> {
        let setup = self.retain_inner();
        match setup {
            Ok(retained) => {
                self.armed = false;
                Ok(retained)
            }
            Err(setup) => match self.cleanup() {
                Ok(()) => Err(R3GitOwnedRegularFileCreationFailure::Setup(setup)),
                Err(cleanup) => {
                    Err(R3GitOwnedRegularFileCreationFailure::SetupAndCleanup { setup, cleanup })
                }
            },
        }
    }

    fn retain_or_defer(mut self) -> R3GitOwnedRegularFileRetentionOutcome {
        match self.retain_inner() {
            Ok(retained) => {
                self.armed = false;
                R3GitOwnedRegularFileRetentionOutcome::Retained(retained)
            }
            Err(setup) => R3GitOwnedRegularFileRetentionOutcome::Deferred {
                setup,
                rollback: self.into_deferred_rollback(),
            },
        }
    }

    fn into_deferred_rollback(mut self) -> R3GitDeferredRegularFileRollback {
        debug_assert!(
            self.armed,
            "only an armed R3 Git regular-file creation guard can transfer rollback ownership"
        );
        self.armed = false;
        R3GitDeferredRegularFileRollback {
            leaf: self.leaf.to_owned(),
            label: self.label.to_owned(),
            file: self.file,
            identity: self.identity,
        }
    }

    fn cleanup(&mut self) -> R3GitOwnedRemovalResult<()> {
        #[cfg(test)]
        r3_git_test_record_environment_side_creation_guard_cleanup(self.leaf);
        if !self.armed {
            return Ok(());
        }
        let cleanup = r3_git_unlinkat_created_regular_file_by_identity(
            self.parent,
            self.leaf,
            &self.identity,
            &self.file,
            self.label,
        );
        if cleanup.is_ok() {
            self.armed = false;
        }
        cleanup
    }
}

/// The gitconfig guard keeps its original exclusive descriptor until the
/// environment composite consumes this exact rollback after hooks cleanup.
#[cfg(unix)]
struct R3GitDeferredRegularFileRollback {
    leaf: String,
    label: String,
    file: File,
    identity: FixedDescriptorIdentity,
}

#[cfg(unix)]
impl R3GitDeferredRegularFileRollback {
    fn cleanup(self, parent: &R3GitRetainedDirectory) -> R3GitOwnedRemovalResult<()> {
        r3_git_unlinkat_created_regular_file_by_identity(
            parent,
            &self.leaf,
            &self.identity,
            &self.file,
            &self.label,
        )
    }
}

#[cfg(unix)]
enum R3GitOwnedRegularFileRetentionOutcome {
    Retained(R3GitRetainedRegularFile),
    Deferred {
        setup: Error,
        rollback: R3GitDeferredRegularFileRollback,
    },
}

#[cfg(unix)]
#[derive(Debug)]
enum R3GitOwnedRegularFileCreationFailure {
    Setup(Error),
    SetupAndCleanup {
        setup: Error,
        cleanup: R3GitOwnedRemovalFailure,
    },
}

#[cfg(unix)]
type R3GitOwnedRegularFileCreationResult<T> =
    std::result::Result<T, R3GitOwnedRegularFileCreationFailure>;

#[cfg(unix)]
impl R3GitOwnedRegularFileCreationFailure {
    fn into_refusal(
        self,
        identity_code: R3ReadinessFailureCode,
        cleanup_code: R3ReadinessFailureCode,
    ) -> R3GitTemporaryRootsRefusal {
        match self {
            Self::Setup(setup) => R3GitTemporaryRootsRefusal::from_error(identity_code, setup),
            Self::SetupAndCleanup { setup, cleanup } => {
                R3GitTemporaryRootsRefusal::cleanup_precedes_setup(
                    cleanup.into_refusal(identity_code, cleanup_code),
                    R3GitTemporaryRootsRefusal::from_error(identity_code, setup),
                )
            }
        }
    }
}

/// Exclusively create and retain the one zero-byte gitconfig file under the
/// already-owned private Git-environment root. The generic output-file helper
/// is deliberately not used here because its caller cannot recover a newly
/// created file before ownership is retained.
#[cfg(unix)]
fn r3_git_create_retained_owned_zero_byte_regular_file(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
    identity_code: R3ReadinessFailureCode,
    cleanup_code: R3ReadinessFailureCode,
) -> R3GitTemporaryRootsResult<R3GitRetainedRegularFile> {
    parent
        .require_held_identity(&format!("{label} parent"))
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    let descriptor = unsafe {
        libc::openat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            libc::O_WRONLY
                | libc::O_CREAT
                | libc::O_EXCL
                | libc::O_NOFOLLOW
                | libc::O_CLOEXEC
                | libc::O_NONBLOCK,
            0o600,
        )
    };
    if descriptor < 0 {
        return Err(R3GitTemporaryRootsRefusal::from_error(
            identity_code,
            Error::approval(format!(
                "could not exclusively create descriptor-opened {label}: {}",
                std::io::Error::last_os_error()
            )),
        ));
    }
    let file = unsafe { File::from_raw_fd(descriptor) };
    let guard = R3GitOwnedRegularFileCreationGuard::after_open(parent, leaf, label, file)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    guard
        .retain()
        .map_err(|failure| failure.into_refusal(identity_code, cleanup_code))
}

/// Create the fixed Git-environment file and either retain it or transfer its
/// exact exclusive-open rollback to the environment composite.
#[cfg(unix)]
fn r3_git_create_retained_owned_zero_byte_regular_file_or_defer_rollback(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
    identity_code: R3ReadinessFailureCode,
) -> R3GitTemporaryRootsResult<R3GitOwnedRegularFileRetentionOutcome> {
    parent
        .require_held_identity(&format!("{label} parent"))
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    let descriptor = unsafe {
        libc::openat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            libc::O_WRONLY
                | libc::O_CREAT
                | libc::O_EXCL
                | libc::O_NOFOLLOW
                | libc::O_CLOEXEC
                | libc::O_NONBLOCK,
            0o600,
        )
    };
    if descriptor < 0 {
        return Err(R3GitTemporaryRootsRefusal::from_error(
            identity_code,
            Error::approval(format!(
                "could not exclusively create descriptor-opened {label}: {}",
                std::io::Error::last_os_error()
            )),
        ));
    }
    let file = unsafe { File::from_raw_fd(descriptor) };
    let guard = R3GitOwnedRegularFileCreationGuard::after_open(parent, leaf, label, file)
        .map_err(|error| R3GitTemporaryRootsRefusal::from_error(identity_code, error))?;
    Ok(guard.retain_or_defer())
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum R3GitDirectoryCreationTestFailureMode {
    FailAfterMkdir,
    ReplaceCreatedThenFailAfterMkdir,
    ReplaceHooksThenFailAfterMkdir,
    ReplaceHooksAndCreatedThenFailAfterMkdir,
}

#[cfg(test)]
#[derive(Clone, Copy)]
struct R3GitDirectoryCreationTestInjection {
    leaf: &'static str,
    mode: R3GitDirectoryCreationTestFailureMode,
}

#[cfg(test)]
std::thread_local! {
    static R3_GIT_DIRECTORY_CREATION_TEST_INJECTION: std::cell::Cell<Option<R3GitDirectoryCreationTestInjection>> = std::cell::Cell::new(None);
}

#[cfg(test)]
struct R3GitDirectoryCreationTestInjectionGuard {
    previous: Option<R3GitDirectoryCreationTestInjection>,
}

#[cfg(test)]
impl Drop for R3GitDirectoryCreationTestInjectionGuard {
    fn drop(&mut self) {
        R3_GIT_DIRECTORY_CREATION_TEST_INJECTION.with(|injection| {
            injection.set(self.previous);
        });
    }
}

#[cfg(test)]
fn r3_git_test_inject_directory_creation_failure_after_mkdir(
    leaf: &'static str,
    mode: R3GitDirectoryCreationTestFailureMode,
) -> R3GitDirectoryCreationTestInjectionGuard {
    let previous = R3_GIT_DIRECTORY_CREATION_TEST_INJECTION.with(|injection| {
        let previous = injection.replace(Some(R3GitDirectoryCreationTestInjection { leaf, mode }));
        assert!(
            previous.is_none(),
            "one thread-local R3 Git directory-creation failure injection may be active"
        );
        previous
    });
    R3GitDirectoryCreationTestInjectionGuard { previous }
}

#[cfg(test)]
fn r3_git_test_replace_created_directory(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
) -> Result<()> {
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)?;
    if unsafe {
        libc::unlinkat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            libc::AT_REMOVEDIR,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "test-only injected replacement could not remove newly created {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    if unsafe {
        libc::mkdirat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            0o700,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "test-only injected replacement could not create foreign {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    Ok(())
}

#[cfg(test)]
fn r3_git_maybe_inject_directory_creation_failure_after_mkdir(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
) -> Result<()> {
    let mode = R3_GIT_DIRECTORY_CREATION_TEST_INJECTION.with(|injection| match injection.get() {
        Some(active) if active.leaf == leaf => {
            injection.set(None);
            Some(active.mode)
        }
        _ => None,
    });
    let Some(mode) = mode else {
        return Ok(());
    };
    match mode {
        R3GitDirectoryCreationTestFailureMode::FailAfterMkdir => {}
        R3GitDirectoryCreationTestFailureMode::ReplaceCreatedThenFailAfterMkdir => {
            r3_git_test_replace_created_directory(parent, leaf, label)?;
        }
        R3GitDirectoryCreationTestFailureMode::ReplaceHooksThenFailAfterMkdir => {
            r3_git_test_replace_created_directory(
                parent,
                R3_GIT_HOOKS_ROOT_LEAF,
                "R3 Git hooks root",
            )?;
        }
        R3GitDirectoryCreationTestFailureMode::ReplaceHooksAndCreatedThenFailAfterMkdir => {
            r3_git_test_replace_created_directory(parent, leaf, label)?;
            r3_git_test_replace_created_directory(
                parent,
                R3_GIT_HOOKS_ROOT_LEAF,
                "R3 Git hooks root",
            )?;
        }
    }
    Err(Error::approval(format!(
        "test-only injected post-mkdir setup failure for {label}"
    )))
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum R3GitRegularFileCreationTestFailureMode {
    FailAfterOpen,
    ReplaceCreatedThenFailAfterOpen,
}

#[cfg(test)]
#[derive(Clone, Copy)]
struct R3GitRegularFileCreationTestInjection {
    leaf: &'static str,
    mode: R3GitRegularFileCreationTestFailureMode,
}

#[cfg(test)]
std::thread_local! {
    static R3_GIT_REGULAR_FILE_CREATION_TEST_INJECTION: std::cell::Cell<Option<R3GitRegularFileCreationTestInjection>> = std::cell::Cell::new(None);
}

#[cfg(test)]
struct R3GitRegularFileCreationTestInjectionGuard {
    previous: Option<R3GitRegularFileCreationTestInjection>,
}

#[cfg(test)]
impl Drop for R3GitRegularFileCreationTestInjectionGuard {
    fn drop(&mut self) {
        R3_GIT_REGULAR_FILE_CREATION_TEST_INJECTION.with(|injection| {
            injection.set(self.previous);
        });
    }
}

#[cfg(test)]
fn r3_git_test_inject_regular_file_creation_failure_after_open(
    leaf: &'static str,
    mode: R3GitRegularFileCreationTestFailureMode,
) -> R3GitRegularFileCreationTestInjectionGuard {
    let previous = R3_GIT_REGULAR_FILE_CREATION_TEST_INJECTION.with(|injection| {
        let previous =
            injection.replace(Some(R3GitRegularFileCreationTestInjection { leaf, mode }));
        assert!(
            previous.is_none(),
            "one thread-local R3 Git regular-file-creation failure injection may be active"
        );
        previous
    });
    R3GitRegularFileCreationTestInjectionGuard { previous }
}

#[cfg(test)]
fn r3_git_test_replace_created_regular_file(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
) -> Result<()> {
    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)?;
    if unsafe {
        libc::unlinkat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            0,
        )
    } != 0
    {
        return Err(Error::approval(format!(
            "test-only injected replacement could not remove newly created {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    let descriptor = unsafe {
        libc::openat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            libc::O_WRONLY
                | libc::O_CREAT
                | libc::O_EXCL
                | libc::O_NOFOLLOW
                | libc::O_CLOEXEC
                | libc::O_NONBLOCK,
            0o600,
        )
    };
    if descriptor < 0 {
        return Err(Error::approval(format!(
            "test-only injected replacement could not create foreign {label}: {}",
            std::io::Error::last_os_error()
        )));
    }
    drop(unsafe { File::from_raw_fd(descriptor) });
    Ok(())
}

#[cfg(test)]
fn r3_git_maybe_inject_regular_file_creation_failure_after_open(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    label: &str,
) -> Result<()> {
    let mode =
        R3_GIT_REGULAR_FILE_CREATION_TEST_INJECTION.with(|injection| match injection.get() {
            Some(active) if active.leaf == leaf => {
                injection.set(None);
                Some(active.mode)
            }
            _ => None,
        });
    let Some(mode) = mode else {
        return Ok(());
    };
    if mode == R3GitRegularFileCreationTestFailureMode::ReplaceCreatedThenFailAfterOpen {
        r3_git_test_replace_created_regular_file(parent, leaf, label)?;
    }
    Err(Error::approval(format!(
        "test-only injected post-open setup failure for {label}"
    )))
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum R3GitTemporaryRootsCleanupStep {
    Hooks,
    Environment,
}

#[cfg(test)]
std::thread_local! {
    static R3_GIT_TEMPORARY_ROOTS_CLEANUP_TEST_ORDER: std::cell::RefCell<Option<Vec<R3GitTemporaryRootsCleanupStep>>> = std::cell::RefCell::new(None);
}

#[cfg(test)]
struct R3GitTemporaryRootsCleanupOrderCapture {
    previous: Option<Vec<R3GitTemporaryRootsCleanupStep>>,
}

#[cfg(test)]
impl Drop for R3GitTemporaryRootsCleanupOrderCapture {
    fn drop(&mut self) {
        R3_GIT_TEMPORARY_ROOTS_CLEANUP_TEST_ORDER.with(|order| {
            *order.borrow_mut() = self.previous.take();
        });
    }
}

#[cfg(test)]
impl R3GitTemporaryRootsCleanupOrderCapture {
    fn steps(&self) -> Vec<R3GitTemporaryRootsCleanupStep> {
        R3_GIT_TEMPORARY_ROOTS_CLEANUP_TEST_ORDER.with(|order| {
            order
                .borrow()
                .as_ref()
                .expect("the R3 Git temporary-roots cleanup-order capture remains active")
                .clone()
        })
    }
}

#[cfg(test)]
fn r3_git_test_capture_temporary_roots_cleanup_order() -> R3GitTemporaryRootsCleanupOrderCapture {
    let previous = R3_GIT_TEMPORARY_ROOTS_CLEANUP_TEST_ORDER.with(|order| {
        let previous = order.borrow_mut().replace(Vec::new());
        assert!(
            previous.is_none(),
            "one thread-local R3 Git temporary-roots cleanup-order capture may be active"
        );
        previous
    });
    R3GitTemporaryRootsCleanupOrderCapture { previous }
}

#[cfg(test)]
fn r3_git_test_record_temporary_roots_cleanup_step(step: R3GitTemporaryRootsCleanupStep) {
    R3_GIT_TEMPORARY_ROOTS_CLEANUP_TEST_ORDER.with(|order| {
        if let Some(steps) = order.borrow_mut().as_mut() {
            steps.push(step);
        }
    });
}

#[cfg(test)]
fn r3_git_test_record_environment_side_creation_guard_cleanup(leaf: &str) {
    if leaf == R3_GIT_ENVIRONMENT_ROOT_LEAF
        || leaf == R3_GIT_HOME_LEAF
        || leaf == R3_GIT_XDG_CONFIG_HOME_LEAF
        || leaf == R3_GIT_GLOBAL_CONFIG_LEAF
    {
        r3_git_test_record_temporary_roots_cleanup_step(
            R3GitTemporaryRootsCleanupStep::Environment,
        );
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum R3GitEnvironmentSetupTestFailureMode {
    FailAfterChildrenRetained,
    ReplaceHooksAndGitconfigThenFailAfterChildrenRetained,
}

#[cfg(test)]
std::thread_local! {
    static R3_GIT_ENVIRONMENT_SETUP_TEST_FAILURE: std::cell::Cell<Option<R3GitEnvironmentSetupTestFailureMode>> = std::cell::Cell::new(None);
}

#[cfg(test)]
struct R3GitEnvironmentSetupTestFailureGuard {
    previous: Option<R3GitEnvironmentSetupTestFailureMode>,
}

#[cfg(test)]
impl Drop for R3GitEnvironmentSetupTestFailureGuard {
    fn drop(&mut self) {
        R3_GIT_ENVIRONMENT_SETUP_TEST_FAILURE.with(|failure| {
            failure.set(self.previous);
        });
    }
}

#[cfg(test)]
fn r3_git_test_inject_environment_setup_failure_after_children(
    mode: R3GitEnvironmentSetupTestFailureMode,
) -> R3GitEnvironmentSetupTestFailureGuard {
    let previous = R3_GIT_ENVIRONMENT_SETUP_TEST_FAILURE.with(|failure| {
        let previous = failure.replace(Some(mode));
        assert!(
            previous.is_none(),
            "one thread-local R3 Git environment-setup failure injection may be active"
        );
        previous
    });
    R3GitEnvironmentSetupTestFailureGuard { previous }
}

#[cfg(test)]
fn r3_git_maybe_inject_environment_setup_failure_after_children(
    owned: &R3GitEnvironmentRootParts,
) -> Result<()> {
    let mode = R3_GIT_ENVIRONMENT_SETUP_TEST_FAILURE.with(|failure| {
        let mode = failure.get();
        failure.set(None);
        mode
    });
    let Some(mode) = mode else {
        return Ok(());
    };
    if mode
        == R3GitEnvironmentSetupTestFailureMode::
            ReplaceHooksAndGitconfigThenFailAfterChildrenRetained
    {
        r3_git_test_replace_created_directory(
            &owned.parent,
            R3_GIT_HOOKS_ROOT_LEAF,
            "R3 Git hooks root",
        )?;
        r3_git_test_replace_created_regular_file(
            &owned.root,
            R3_GIT_GLOBAL_CONFIG_LEAF,
            "R3 Git global configuration file",
        )?;
    }
    Err(Error::approval(
        "test-only injected post-retention environment setup failure".to_owned(),
    ))
}

#[cfg(not(test))]
fn r3_git_maybe_inject_directory_creation_failure_after_mkdir(
    _parent: &R3GitRetainedDirectory,
    _leaf: &str,
    _label: &str,
) -> Result<()> {
    Ok(())
}

#[cfg(not(test))]
fn r3_git_maybe_inject_regular_file_creation_failure_after_open(
    _parent: &R3GitRetainedDirectory,
    _leaf: &str,
    _label: &str,
) -> Result<()> {
    Ok(())
}

/// Check the exact retained directory identity immediately before `unlinkat`.
/// This closes the old type-only seam, although `fstatat` and `unlinkat` remain
/// separate kernel operations and therefore are not claimed to be atomic.
#[cfg(unix)]
fn r3_git_unlinkat_owned_directory(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    owned: &R3GitRetainedDirectory,
    label: &str,
) -> R3GitOwnedRemovalResult<()> {
    r3_git_identity_result(parent.require_held_identity(&format!("{label} parent")))?;
    r3_git_identity_result(owned.require_held_identity(label))?;
    r3_git_identity_result(r3_git_require_empty_directory(&owned.descriptor, label))?;
    let observed = r3_git_identity_result(r3_git_lstat_owned_child(parent, leaf, label))?;
    if observed.file_type != libc::S_IFDIR as u32
        || observed.identity.device != parent.identity.device
        || observed.identity.device != owned.identity.device
        || observed.identity.inode != owned.identity.inode
    {
        return Err(R3GitOwnedRemovalFailure::Identity(Error::approval(format!(
            "descriptor-opened {label} no longer has the retained directory identity at the owned-cleanup mutation boundary"
        ))));
    }

    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Identity)?;
    if unsafe {
        libc::unlinkat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            libc::AT_REMOVEDIR,
        )
    } != 0
    {
        return Err(R3GitOwnedRemovalFailure::Cleanup(Error::approval(format!(
            "could not remove descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        ))));
    }
    r3_sync_directory(&parent.descriptor, label).map_err(R3GitOwnedRemovalFailure::Cleanup)?;
    // The exact name identity above, this held-descriptor identity, and the
    // final absence check together prove which owned object was removed without
    // claiming a zero-instruction race guarantee.
    r3_git_identity_result(owned.require_held_identity(label))?;
    r3_require_absent_child(&parent.descriptor, leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Cleanup)
}

/// Check the exact retained regular-file identity immediately before
/// `unlinkat`; see the directory helper for the non-atomic boundary note.
#[cfg(unix)]
fn r3_git_unlinkat_owned_regular_file(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    owned: &R3GitRetainedRegularFile,
    label: &str,
) -> R3GitOwnedRemovalResult<()> {
    r3_git_identity_result(parent.require_held_identity(&format!("{label} parent")))?;
    if owned.identity.device != parent.identity.device {
        return Err(R3GitOwnedRemovalFailure::Identity(Error::approval(
            format!("retained descriptor-opened {label} is not on its retained parent device"),
        )));
    }
    r3_git_identity_result(r3_git_require_zero_byte_regular_file(owned, label))?;
    let observed = r3_git_identity_result(r3_git_lstat_owned_child(parent, leaf, label))?;
    if observed.file_type != libc::S_IFREG as u32
        || observed.identity != owned.identity
        || observed.identity.device != parent.identity.device
        || observed.link_count != 1
    {
        return Err(R3GitOwnedRemovalFailure::Identity(Error::approval(format!(
            "descriptor-opened {label} no longer has the retained exclusive regular-file identity at the owned-cleanup mutation boundary"
        ))));
    }

    let leaf_cstring = r3_cstring_provisioned_source_component(leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Identity)?;
    if unsafe {
        libc::unlinkat(
            parent.descriptor.directory.as_raw_fd(),
            leaf_cstring.as_ptr(),
            0,
        )
    } != 0
    {
        return Err(R3GitOwnedRemovalFailure::Cleanup(Error::approval(format!(
            "could not remove descriptor-opened {label}: {}",
            std::io::Error::last_os_error()
        ))));
    }
    r3_sync_directory(&parent.descriptor, label).map_err(R3GitOwnedRemovalFailure::Cleanup)?;
    r3_git_identity_result(owned.require_held_identity(label))?;
    r3_require_absent_child(&parent.descriptor, leaf, label)
        .map_err(R3GitOwnedRemovalFailure::Cleanup)
}

#[cfg(unix)]
fn r3_git_remove_owned_empty_directory(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    owned: &R3GitRetainedDirectory,
    label: &str,
) -> R3GitOwnedRemovalResult<()> {
    let fresh = r3_git_identity_result(r3_git_reopen_owned_directory(parent, leaf, owned, label))?;
    r3_git_identity_result(r3_git_require_empty_directory(&owned.descriptor, label))?;
    r3_git_identity_result(r3_git_require_empty_directory(
        &fresh,
        &format!("fresh {label}"),
    ))?;
    r3_git_unlinkat_owned_directory(parent, leaf, owned, label)
}

#[cfg(unix)]
fn r3_git_remove_owned_zero_byte_regular_file(
    parent: &R3GitRetainedDirectory,
    leaf: &str,
    owned: &R3GitRetainedRegularFile,
    label: &str,
) -> R3GitOwnedRemovalResult<()> {
    let _fresh = r3_git_identity_result(r3_git_reopen_owned_zero_byte_regular_file(
        parent, leaf, owned, label,
    ))?;
    r3_git_unlinkat_owned_regular_file(parent, leaf, owned, label)
}

/// One private, descriptor-owned hooks-root lifecycle. It has no process or
/// label capability; the composite owner below is the only caller.
#[cfg(unix)]
struct R3GitHooksRootV1 {
    parent: R3GitRetainedDirectory,
    root: R3GitRetainedDirectory,
    removed: bool,
}

#[cfg(unix)]
impl R3GitHooksRootV1 {
    fn create_after_absence_precheck(
        parent: &R3GitRetainedDirectory,
    ) -> R3GitTemporaryRootsResult<Self> {
        let parent =
            R3GitRetainedDirectory::retain(&parent.descriptor, "R3 Git hooks-root scratch parent")
                .map_err(|error| {
                    R3GitTemporaryRootsRefusal::from_error(
                        R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
                        error,
                    )
                })?;
        let root = r3_git_create_retained_owned_directory(
            &parent,
            R3_GIT_HOOKS_ROOT_LEAF,
            "R3 Git hooks root",
            R3ReadinessFailureCode::StaleAttemptRootPrecondition,
            R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
            R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
        )?;
        let mut owned = Self {
            parent,
            root,
            removed: false,
        };
        let creation = r3_sync_directory(
            &owned.parent.descriptor,
            "R3 Git hooks-root scratch parent after exclusive creation",
        )
        .and_then(|()| owned.recheck_inner());
        if let Err(error) = creation {
            let setup = R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
                error,
            );
            return Err(r3_git_finish_setup_with_cleanup(setup, owned.cleanup()));
        }
        Ok(owned)
    }

    fn recheck_inner(&self) -> Result<()> {
        if self.removed {
            return Err(Error::approval(
                "descriptor-owned R3 Git hooks root was already removed".to_owned(),
            ));
        }
        let fresh = r3_git_reopen_owned_directory(
            &self.parent,
            R3_GIT_HOOKS_ROOT_LEAF,
            &self.root,
            "R3 Git hooks root",
        )?;
        r3_git_require_empty_directory(&self.root.descriptor, "R3 Git hooks root")?;
        r3_git_require_empty_directory(&fresh, "fresh R3 Git hooks root")
    }

    fn recheck(&self) -> R3GitTemporaryRootsResult<()> {
        self.recheck_inner().map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
                error,
            )
        })
    }

    fn cleanup(&mut self) -> R3GitTemporaryRootsResult<()> {
        #[cfg(test)]
        r3_git_test_record_temporary_roots_cleanup_step(R3GitTemporaryRootsCleanupStep::Hooks);
        if self.removed {
            return Err(R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
                Error::approval("descriptor-owned R3 Git hooks root was already removed"),
            ));
        }
        r3_git_remove_owned_empty_directory(
            &self.parent,
            R3_GIT_HOOKS_ROOT_LEAF,
            &self.root,
            "R3 Git hooks root",
        )
        .map_err(|failure| {
            failure.into_refusal(
                R3ReadinessFailureCode::GitHooksRootIdentityMismatch,
                R3ReadinessFailureCode::GitHooksRootCleanupMismatch,
            )
        })?;
        self.removed = true;
        Ok(())
    }
}

#[cfg(unix)]
struct R3GitEnvironmentRootParts {
    parent: R3GitRetainedDirectory,
    root: R3GitRetainedDirectory,
    home: Option<R3GitRetainedDirectory>,
    xdg_config_home: Option<R3GitRetainedDirectory>,
    git_config_global: Option<R3GitRetainedRegularFile>,
}

/// A failed child creation still owns its exact guard. It must be consumed at
/// its fixed cleanup slot after hooks cleanup, never immediately inside the
/// child guard.
#[cfg(unix)]
enum R3GitEnvironmentDeferredRollback {
    Home(R3GitDeferredDirectoryRollback),
    XdgConfigHome(R3GitDeferredDirectoryRollback),
    Gitconfig(R3GitDeferredRegularFileRollback),
}

#[cfg(unix)]
struct R3GitEnvironmentPartsCreationFailure {
    setup: R3GitTemporaryRootsRefusal,
    owned: R3GitEnvironmentRootParts,
    deferred: Option<R3GitEnvironmentDeferredRollback>,
}

/// A private environment-create refusal either occurred before a partial
/// environment owner existed or carries that owner back to the composite. The
/// composite is the only caller and must clean the already-owned hooks root
/// before this partial environment, matching the fixed pre-marker order.
#[cfg(unix)]
#[must_use = "a partial Git-environment owner must be returned to the composite for ordered cleanup"]
enum R3GitEnvironmentRootCreationFailure {
    BeforePartial(R3GitTemporaryRootsRefusal),
    RootGuard {
        setup: R3GitTemporaryRootsRefusal,
        parent: R3GitRetainedDirectory,
        rollback: R3GitDeferredDirectoryRollback,
    },
    Partial {
        setup: R3GitTemporaryRootsRefusal,
        owned: R3GitEnvironmentRootParts,
        deferred: Option<R3GitEnvironmentDeferredRollback>,
    },
}

#[cfg(unix)]
type R3GitEnvironmentRootCreationResult<T> =
    std::result::Result<T, R3GitEnvironmentRootCreationFailure>;

#[cfg(unix)]
impl R3GitEnvironmentRootCreationFailure {
    fn cleanup_after_hooks(self, hooks_root: &mut R3GitHooksRootV1) -> R3GitTemporaryRootsRefusal {
        // The order is intentionally visible here: after a partial
        // environment owner exists, hooks cleanup always starts before any
        // environment-root partial cleanup.
        let hooks_cleanup = hooks_root.cleanup();
        match self {
            Self::BeforePartial(setup) => r3_git_finish_setup_with_cleanup(setup, hooks_cleanup),
            Self::RootGuard {
                setup,
                parent,
                rollback,
            } => {
                let after_hooks = r3_git_finish_setup_with_cleanup(setup, hooks_cleanup);
                #[cfg(test)]
                r3_git_test_record_temporary_roots_cleanup_step(
                    R3GitTemporaryRootsCleanupStep::Environment,
                );
                let environment_cleanup = rollback.cleanup(&parent).map_err(|failure| {
                    failure.into_refusal(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                    )
                });
                r3_git_finish_setup_with_cleanup(after_hooks, environment_cleanup)
            }
            Self::Partial {
                setup,
                mut owned,
                deferred,
            } => {
                let after_hooks = r3_git_finish_setup_with_cleanup(setup, hooks_cleanup);
                r3_git_finish_setup_with_cleanup(
                    after_hooks,
                    owned.cleanup_partial_with_deferred(deferred),
                )
            }
        }
    }
}

#[cfg(unix)]
impl R3GitEnvironmentRootParts {
    fn create_after_root(
        parent: R3GitRetainedDirectory,
        root: R3GitRetainedDirectory,
    ) -> std::result::Result<Self, R3GitEnvironmentPartsCreationFailure> {
        let mut owned = Self {
            parent,
            root,
            home: None,
            xdg_config_home: None,
            git_config_global: None,
        };
        if let Err(error) = r3_sync_directory(
            &owned.parent.descriptor,
            "R3 Git environment-root scratch parent after exclusive creation",
        ) {
            return Err(R3GitEnvironmentPartsCreationFailure {
                setup: R3GitTemporaryRootsRefusal::from_error(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    error,
                ),
                owned,
                deferred: None,
            });
        }

        let home = match r3_git_create_retained_owned_directory_or_defer_rollback(
            &owned.root,
            R3_GIT_HOME_LEAF,
            "R3 Git HOME root",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ) {
            Ok(R3GitOwnedDirectoryRetentionOutcome::Retained(home)) => home,
            Ok(R3GitOwnedDirectoryRetentionOutcome::Deferred { setup, rollback }) => {
                return Err(R3GitEnvironmentPartsCreationFailure {
                    setup: R3GitTemporaryRootsRefusal::from_error(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        setup,
                    ),
                    owned,
                    deferred: Some(R3GitEnvironmentDeferredRollback::Home(rollback)),
                });
            }
            Err(setup) => {
                return Err(R3GitEnvironmentPartsCreationFailure {
                    setup,
                    owned,
                    deferred: None,
                });
            }
        };
        owned.home = Some(home);

        let xdg_config_home = match r3_git_create_retained_owned_directory_or_defer_rollback(
            &owned.root,
            R3_GIT_XDG_CONFIG_HOME_LEAF,
            "R3 Git XDG configuration root",
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        ) {
            Ok(R3GitOwnedDirectoryRetentionOutcome::Retained(xdg_config_home)) => xdg_config_home,
            Ok(R3GitOwnedDirectoryRetentionOutcome::Deferred { setup, rollback }) => {
                return Err(R3GitEnvironmentPartsCreationFailure {
                    setup: R3GitTemporaryRootsRefusal::from_error(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        setup,
                    ),
                    owned,
                    deferred: Some(R3GitEnvironmentDeferredRollback::XdgConfigHome(rollback)),
                });
            }
            Err(setup) => {
                return Err(R3GitEnvironmentPartsCreationFailure {
                    setup,
                    owned,
                    deferred: None,
                });
            }
        };
        owned.xdg_config_home = Some(xdg_config_home);

        let git_config_global =
            match r3_git_create_retained_owned_zero_byte_regular_file_or_defer_rollback(
                &owned.root,
                R3_GIT_GLOBAL_CONFIG_LEAF,
                "R3 Git global configuration file",
                R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
            ) {
                Ok(R3GitOwnedRegularFileRetentionOutcome::Retained(git_config_global)) => {
                    git_config_global
                }
                Ok(R3GitOwnedRegularFileRetentionOutcome::Deferred { setup, rollback }) => {
                    return Err(R3GitEnvironmentPartsCreationFailure {
                        setup: R3GitTemporaryRootsRefusal::from_error(
                            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                            setup,
                        ),
                        owned,
                        deferred: Some(R3GitEnvironmentDeferredRollback::Gitconfig(rollback)),
                    });
                }
                Err(setup) => {
                    return Err(R3GitEnvironmentPartsCreationFailure {
                        setup,
                        owned,
                        deferred: None,
                    });
                }
            };
        owned.git_config_global = Some(git_config_global);

        if let Err(error) = r3_sync_directory(
            &owned.root.descriptor,
            "R3 Git environment root after child creation",
        ) {
            return Err(R3GitEnvironmentPartsCreationFailure {
                setup: R3GitTemporaryRootsRefusal::from_error(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    error,
                ),
                owned,
                deferred: None,
            });
        }
        if let Err(error) = owned.recheck_complete() {
            return Err(R3GitEnvironmentPartsCreationFailure {
                setup: R3GitTemporaryRootsRefusal::from_error(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    error,
                ),
                owned,
                deferred: None,
            });
        }
        #[cfg(test)]
        if let Err(error) = r3_git_maybe_inject_environment_setup_failure_after_children(&owned) {
            return Err(R3GitEnvironmentPartsCreationFailure {
                setup: R3GitTemporaryRootsRefusal::from_error(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    error,
                ),
                owned,
                deferred: None,
            });
        }
        Ok(owned)
    }

    fn recheck_complete(&self) -> Result<()> {
        r3_git_recheck_environment_root(
            &self.parent,
            &self.root,
            self.home.as_ref().ok_or_else(|| {
                Error::approval("R3 Git environment root is missing HOME ownership".to_owned())
            })?,
            self.xdg_config_home.as_ref().ok_or_else(|| {
                Error::approval(
                    "R3 Git environment root is missing XDG_CONFIG_HOME ownership".to_owned(),
                )
            })?,
            self.git_config_global.as_ref().ok_or_else(|| {
                Error::approval("R3 Git environment root is missing gitconfig ownership".to_owned())
            })?,
        )
    }

    fn cleanup_partial_with_deferred(
        &mut self,
        mut deferred: Option<R3GitEnvironmentDeferredRollback>,
    ) -> R3GitTemporaryRootsResult<()> {
        #[cfg(test)]
        r3_git_test_record_temporary_roots_cleanup_step(
            R3GitTemporaryRootsCleanupStep::Environment,
        );
        r3_git_reopen_owned_directory(
            &self.parent,
            R3_GIT_ENVIRONMENT_ROOT_LEAF,
            &self.root,
            "R3 Git environment root",
        )
        .map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                error,
            )
        })?;
        let mut primary = None;
        if matches!(
            deferred,
            Some(R3GitEnvironmentDeferredRollback::Gitconfig(_))
        ) {
            let Some(R3GitEnvironmentDeferredRollback::Gitconfig(rollback)) = deferred.take()
            else {
                unreachable!("the checked deferred Gitconfig rollback remains present")
            };
            r3_git_record_cleanup_result(
                &mut primary,
                rollback.cleanup(&self.root).map_err(|failure| {
                    failure.into_refusal(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                    )
                }),
            );
        }
        if let Some(config) = self.git_config_global.as_ref() {
            let removal = r3_git_remove_owned_zero_byte_regular_file(
                &self.root,
                R3_GIT_GLOBAL_CONFIG_LEAF,
                config,
                "R3 Git global configuration file",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            });
            if removal.is_ok() {
                self.git_config_global = None;
            };
            r3_git_record_cleanup_result(&mut primary, removal);
        }
        if matches!(deferred, Some(R3GitEnvironmentDeferredRollback::Home(_))) {
            let Some(R3GitEnvironmentDeferredRollback::Home(rollback)) = deferred.take() else {
                unreachable!("the checked deferred HOME rollback remains present")
            };
            r3_git_record_cleanup_result(
                &mut primary,
                rollback.cleanup(&self.root).map_err(|failure| {
                    failure.into_refusal(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                    )
                }),
            );
        }
        if let Some(home) = self.home.as_ref() {
            let removal = r3_git_remove_owned_empty_directory(
                &self.root,
                R3_GIT_HOME_LEAF,
                home,
                "R3 Git HOME root",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            });
            if removal.is_ok() {
                self.home = None;
            };
            r3_git_record_cleanup_result(&mut primary, removal);
        }
        if matches!(
            deferred,
            Some(R3GitEnvironmentDeferredRollback::XdgConfigHome(_))
        ) {
            let Some(R3GitEnvironmentDeferredRollback::XdgConfigHome(rollback)) = deferred.take()
            else {
                unreachable!("the checked deferred XDG_CONFIG_HOME rollback remains present")
            };
            r3_git_record_cleanup_result(
                &mut primary,
                rollback.cleanup(&self.root).map_err(|failure| {
                    failure.into_refusal(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                    )
                }),
            );
        }
        if let Some(xdg_config_home) = self.xdg_config_home.as_ref() {
            let removal = r3_git_remove_owned_empty_directory(
                &self.root,
                R3_GIT_XDG_CONFIG_HOME_LEAF,
                xdg_config_home,
                "R3 Git XDG configuration root",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            });
            if removal.is_ok() {
                self.xdg_config_home = None;
            };
            r3_git_record_cleanup_result(&mut primary, removal);
        }
        debug_assert!(
            deferred.is_none(),
            "the fixed deferred Git-environment rollback variants all have one cleanup slot"
        );
        r3_git_record_cleanup_result(
            &mut primary,
            r3_git_remove_owned_empty_directory(
                &self.parent,
                R3_GIT_ENVIRONMENT_ROOT_LEAF,
                &self.root,
                "R3 Git environment root",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            }),
        );
        primary.map_or(Ok(()), Err)
    }

    fn into_complete(self) -> R3GitEnvironmentRootV1 {
        R3GitEnvironmentRootV1 {
            parent: self.parent,
            root: self.root,
            home: self
                .home
                .expect("a completed R3 Git environment root retained HOME"),
            xdg_config_home: self
                .xdg_config_home
                .expect("a completed R3 Git environment root retained XDG_CONFIG_HOME"),
            git_config_global: self
                .git_config_global
                .expect("a completed R3 Git environment root retained gitconfig"),
            removed: false,
        }
    }
}

/// One private, descriptor-owned Git-environment lifecycle. Its child paths
/// cannot be selected by a caller and are only passed into the private Git
/// invocation contract after the full checked shape is retained.
#[cfg(unix)]
struct R3GitEnvironmentRootV1 {
    parent: R3GitRetainedDirectory,
    root: R3GitRetainedDirectory,
    home: R3GitRetainedDirectory,
    xdg_config_home: R3GitRetainedDirectory,
    git_config_global: R3GitRetainedRegularFile,
    removed: bool,
}

#[cfg(unix)]
impl R3GitEnvironmentRootV1 {
    fn create_after_absence_precheck(
        parent: &R3GitRetainedDirectory,
    ) -> R3GitEnvironmentRootCreationResult<Self> {
        let parent = R3GitRetainedDirectory::retain(
            &parent.descriptor,
            "R3 Git environment-root scratch parent",
        )
        .map_err(|error| {
            R3GitEnvironmentRootCreationFailure::BeforePartial(
                R3GitTemporaryRootsRefusal::from_error(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    error,
                ),
            )
        })?;
        let root = match r3_git_create_retained_owned_directory_or_defer_rollback(
            &parent,
            R3_GIT_ENVIRONMENT_ROOT_LEAF,
            "R3 Git environment root",
            R3ReadinessFailureCode::StaleAttemptRootPrecondition,
            R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
        )
        .map_err(R3GitEnvironmentRootCreationFailure::BeforePartial)?
        {
            R3GitOwnedDirectoryRetentionOutcome::Retained(root) => root,
            R3GitOwnedDirectoryRetentionOutcome::Deferred { setup, rollback } => {
                return Err(R3GitEnvironmentRootCreationFailure::RootGuard {
                    setup: R3GitTemporaryRootsRefusal::from_error(
                        R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                        setup,
                    ),
                    parent,
                    rollback,
                });
            }
        };
        match R3GitEnvironmentRootParts::create_after_root(parent, root) {
            Ok(owned) => Ok(owned.into_complete()),
            Err(R3GitEnvironmentPartsCreationFailure {
                setup,
                owned,
                deferred,
            }) => Err(R3GitEnvironmentRootCreationFailure::Partial {
                setup,
                owned,
                deferred,
            }),
        }
    }

    fn recheck_inner(&self) -> Result<()> {
        if self.removed {
            return Err(Error::approval(
                "descriptor-owned R3 Git environment root was already removed".to_owned(),
            ));
        }
        r3_git_recheck_environment_root(
            &self.parent,
            &self.root,
            &self.home,
            &self.xdg_config_home,
            &self.git_config_global,
        )
    }

    fn recheck(&self) -> R3GitTemporaryRootsResult<()> {
        self.recheck_inner().map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                error,
            )
        })
    }

    fn cleanup(&mut self) -> R3GitTemporaryRootsResult<()> {
        #[cfg(test)]
        r3_git_test_record_temporary_roots_cleanup_step(
            R3GitTemporaryRootsCleanupStep::Environment,
        );
        if self.removed {
            return Err(R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                Error::approval("descriptor-owned R3 Git environment root was already removed"),
            ));
        }
        // A changed environment root itself makes every child name unsafe. If
        // it remains owned, individual child failures do not prevent later
        // independent owned cleanup attempts.
        r3_git_reopen_owned_directory(
            &self.parent,
            R3_GIT_ENVIRONMENT_ROOT_LEAF,
            &self.root,
            "R3 Git environment root",
        )
        .map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                error,
            )
        })?;
        let mut primary = None;
        r3_git_record_cleanup_result(
            &mut primary,
            r3_git_remove_owned_zero_byte_regular_file(
                &self.root,
                R3_GIT_GLOBAL_CONFIG_LEAF,
                &self.git_config_global,
                "R3 Git global configuration file",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            }),
        );
        r3_git_record_cleanup_result(
            &mut primary,
            r3_git_remove_owned_empty_directory(
                &self.root,
                R3_GIT_HOME_LEAF,
                &self.home,
                "R3 Git HOME root",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            }),
        );
        r3_git_record_cleanup_result(
            &mut primary,
            r3_git_remove_owned_empty_directory(
                &self.root,
                R3_GIT_XDG_CONFIG_HOME_LEAF,
                &self.xdg_config_home,
                "R3 Git XDG configuration root",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            }),
        );
        r3_git_record_cleanup_result(
            &mut primary,
            r3_git_remove_owned_empty_directory(
                &self.parent,
                R3_GIT_ENVIRONMENT_ROOT_LEAF,
                &self.root,
                "R3 Git environment root",
            )
            .map_err(|failure| {
                failure.into_refusal(
                    R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                    R3ReadinessFailureCode::GitEnvironmentRootCleanupMismatch,
                )
            }),
        );
        match primary {
            Some(primary) => Err(primary),
            None => {
                self.removed = true;
                Ok(())
            }
        }
    }
}

#[cfg(unix)]
fn r3_git_recheck_environment_root(
    parent: &R3GitRetainedDirectory,
    root: &R3GitRetainedDirectory,
    home: &R3GitRetainedDirectory,
    xdg_config_home: &R3GitRetainedDirectory,
    git_config_global: &R3GitRetainedRegularFile,
) -> Result<()> {
    let fresh_root = r3_git_reopen_owned_directory(
        parent,
        R3_GIT_ENVIRONMENT_ROOT_LEAF,
        root,
        "R3 Git environment root",
    )?;
    r3_git_require_environment_root_shape(&root.descriptor, "R3 Git environment root")?;
    r3_git_require_environment_root_shape(&fresh_root, "fresh R3 Git environment root")?;

    let fresh_home =
        r3_git_reopen_owned_directory(root, R3_GIT_HOME_LEAF, home, "R3 Git HOME root")?;
    r3_git_require_empty_directory(&home.descriptor, "R3 Git HOME root")?;
    r3_git_require_empty_directory(&fresh_home, "fresh R3 Git HOME root")?;

    let fresh_xdg_config_home = r3_git_reopen_owned_directory(
        root,
        R3_GIT_XDG_CONFIG_HOME_LEAF,
        xdg_config_home,
        "R3 Git XDG configuration root",
    )?;
    r3_git_require_empty_directory(&xdg_config_home.descriptor, "R3 Git XDG configuration root")?;
    r3_git_require_empty_directory(
        &fresh_xdg_config_home,
        "fresh R3 Git XDG configuration root",
    )?;

    let _fresh_gitconfig = r3_git_reopen_owned_zero_byte_regular_file(
        root,
        R3_GIT_GLOBAL_CONFIG_LEAF,
        git_config_global,
        "R3 Git global configuration file",
    )?;
    Ok(())
}

/// Private, disconnected ownership for the exact hooks and Git-environment
/// lifecycles. It cannot run Git, create an attempt, reserve a label, or expose
/// paths outside the already-private invocation contract.
#[cfg(unix)]
struct R3GitTemporaryRootsV1 {
    hooks_root: R3GitHooksRootV1,
    environment_root: R3GitEnvironmentRootV1,
}

#[cfg(unix)]
impl R3GitTemporaryRootsV1 {
    fn create(repository: &FixedRepositoryDescriptor) -> R3GitTemporaryRootsResult<Self> {
        let scratch_parent = r3_open_git_temporary_roots_parent(repository).map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::StaleAttemptRootPrecondition,
                error,
            )
        })?;
        let scratch_parent = R3GitRetainedDirectory::retain(
            &scratch_parent,
            "R3 Git temporary-root scratch/cell-current parent",
        )
        .map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::StaleAttemptRootPrecondition,
                error,
            )
        })?;
        // Both roots are proven absent before either is created. A stale object
        // here is the pre-marker stale-attempt condition, not post-ownership
        // identity loss.
        r3_require_absent_child(
            &scratch_parent.descriptor,
            R3_GIT_HOOKS_ROOT_LEAF,
            "R3 Git hooks root",
        )
        .map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::StaleAttemptRootPrecondition,
                error,
            )
        })?;
        r3_require_absent_child(
            &scratch_parent.descriptor,
            R3_GIT_ENVIRONMENT_ROOT_LEAF,
            "R3 Git environment root",
        )
        .map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::StaleAttemptRootPrecondition,
                error,
            )
        })?;

        let mut hooks_root = R3GitHooksRootV1::create_after_absence_precheck(&scratch_parent)?;
        let environment_root =
            match R3GitEnvironmentRootV1::create_after_absence_precheck(&scratch_parent) {
                Ok(environment_root) => environment_root,
                Err(failure) => return Err(failure.cleanup_after_hooks(&mut hooks_root)),
            };
        Ok(Self {
            hooks_root,
            environment_root,
        })
    }

    fn recheck(&self) -> R3GitTemporaryRootsResult<()> {
        self.hooks_root.recheck()?;
        self.environment_root.recheck()
    }

    fn retain_invocation_path_bindings(
        &self,
        anchor: &R3RepositoryAnchor,
    ) -> R3GitTemporaryRootsResult<R3GitInvocationPathBindings> {
        self.recheck()?;
        R3GitInvocationPathBindings::retain(
            anchor,
            &self.hooks_root.root.descriptor,
            &self.environment_root.home.descriptor,
            &self.environment_root.xdg_config_home.descriptor,
            &self.environment_root.root.descriptor,
        )
        .map_err(|error| {
            R3GitTemporaryRootsRefusal::from_error(
                R3ReadinessFailureCode::GitEnvironmentRootIdentityMismatch,
                error,
            )
        })
    }

    fn cleanup(&mut self) -> R3GitTemporaryRootsResult<()> {
        let hooks = self.hooks_root.cleanup();
        let environment = self.environment_root.cleanup();
        r3_git_join_cleanup_results(hooks, environment)
    }
}

/// All environment paths are retained descriptors. The future hooks and
/// environment-root lifecycle constructs its temporary inputs before passing
/// them here; this slice only makes their exact values a closed plan.
#[cfg(unix)]
struct R3GitInvocationPathBindings {
    repository: R3GitRetainedDirectory,
    worktree_git: R3GitRetainedDirectory,
    common_git: R3GitRetainedDirectory,
    index: R3GitRetainedRegularFile,
    hooks_root: R3GitRetainedDirectory,
    home: R3GitRetainedDirectory,
    xdg_config_home: R3GitRetainedDirectory,
    git_environment_root: R3GitRetainedDirectory,
    git_config_global: R3GitRetainedRegularFile,
}

#[cfg(unix)]
impl R3GitInvocationPathBindings {
    fn retain(
        anchor: &R3RepositoryAnchor,
        hooks_root: &FixedRepositoryDescriptor,
        home: &FixedRepositoryDescriptor,
        xdg_config_home: &FixedRepositoryDescriptor,
        git_environment_root: &FixedRepositoryDescriptor,
    ) -> Result<Self> {
        let retained_git_environment_root =
            R3GitRetainedDirectory::retain(git_environment_root, "R3 Git environment root")?;
        let git_config_global = R3GitRetainedRegularFile::retain_child(
            &retained_git_environment_root.descriptor,
            "gitconfig",
            "R3 Git global configuration file",
        )?;
        let bindings = Self {
            repository: R3GitRetainedDirectory::retain(
                &anchor.repository,
                "R3 Git repository work-tree root",
            )?,
            worktree_git: R3GitRetainedDirectory::retain(
                &anchor._worktree_git,
                "R3 Git worktree Git directory",
            )?,
            common_git: R3GitRetainedDirectory::retain(
                &anchor._common_git,
                "R3 Git common Git directory",
            )?,
            index: R3GitRetainedRegularFile::retain_child(
                &anchor._worktree_git,
                "index",
                "R3 Git worktree index",
            )?,
            hooks_root: R3GitRetainedDirectory::retain(hooks_root, "R3 Git hooks root")?,
            home: R3GitRetainedDirectory::retain(home, "R3 Git HOME root")?,
            xdg_config_home: R3GitRetainedDirectory::retain(
                xdg_config_home,
                "R3 Git XDG configuration root",
            )?,
            git_environment_root: retained_git_environment_root,
            git_config_global,
        };
        bindings.require_environment_bindings_held()?;
        Ok(bindings)
    }

    fn require_environment_bindings_held(&self) -> Result<()> {
        self.git_environment_root
            .require_held_identity("R3 Git environment root")?;
        self.home.require_held_identity("R3 Git HOME root")?;
        self.xdg_config_home
            .require_held_identity("R3 Git XDG configuration root")?;
        self.git_config_global
            .require_held_identity("R3 Git global configuration file")
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitEnvironmentEntry {
    key: &'static str,
    value: OsString,
}

/// A fixed `env_clear()` value set. It has no input map and therefore cannot
/// retain PATH, SSH, credential, configuration, or other ambient variables.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitInvocationEnvironment {
    clear_inherited_environment: bool,
    entries: [R3GitEnvironmentEntry; 13],
}

#[cfg(unix)]
impl R3GitInvocationEnvironment {
    fn from_bindings(bindings: &R3GitInvocationPathBindings) -> Self {
        Self {
            clear_inherited_environment: true,
            entries: [
                R3GitEnvironmentEntry {
                    key: "GIT_CONFIG_GLOBAL",
                    value: bindings.git_config_global.path().as_os_str().to_os_string(),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_CONFIG_NOSYSTEM",
                    value: OsString::from("1"),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_DIR",
                    value: bindings.worktree_git.path().as_os_str().to_os_string(),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_INDEX_FILE",
                    value: bindings.index.path().as_os_str().to_os_string(),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_NO_REPLACE_OBJECTS",
                    value: OsString::from("1"),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_OPTIONAL_LOCKS",
                    value: OsString::from("0"),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_PAGER",
                    value: OsString::from("cat"),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_TERMINAL_PROMPT",
                    value: OsString::from("0"),
                },
                R3GitEnvironmentEntry {
                    key: "GIT_WORK_TREE",
                    value: bindings.repository.path().as_os_str().to_os_string(),
                },
                R3GitEnvironmentEntry {
                    key: "HOME",
                    value: bindings.home.path().as_os_str().to_os_string(),
                },
                R3GitEnvironmentEntry {
                    key: "LANG",
                    value: OsString::from("C"),
                },
                R3GitEnvironmentEntry {
                    key: "LC_ALL",
                    value: OsString::from("C"),
                },
                R3GitEnvironmentEntry {
                    key: "XDG_CONFIG_HOME",
                    value: bindings.xdg_config_home.path().as_os_str().to_os_string(),
                },
            ],
        }
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitInvocationCaps {
    wall_seconds: u64,
    stdout_bytes: usize,
    stdout_body_bytes: usize,
    stdout_syntax_bytes: usize,
    stderr_bytes: usize,
    framing_bytes: usize,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum R3GitBatchInput {
    None,
    Precommit(R3GitVerifiedDirectBlobOid),
    // R3 fixes B2's exact object order as issue observation, clean
    // confirmation, then review material.
    IssueConfirmationReviewMaterial {
        issue_observation: R3GitVerifiedDirectBlobOid,
        clean_confirmation: R3GitVerifiedDirectBlobOid,
        review_material: R3GitVerifiedDirectBlobOid,
    },
}

#[cfg(unix)]
impl R3GitBatchInput {
    fn ordered_oids(&self) -> Vec<&str> {
        match self {
            Self::None => Vec::new(),
            Self::Precommit(oid) => vec![oid.as_str()],
            Self::IssueConfirmationReviewMaterial {
                issue_observation,
                clean_confirmation,
                review_material,
            } => vec![
                issue_observation.as_str(),
                clean_confirmation.as_str(),
                review_material.as_str(),
            ],
        }
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum R3GitInvocationKind {
    Version,
    ObjectFormat,
    Head,
    Parent,
    HTree,
    DirectRef(R3GitDerivedRef),
    PrecommitBlob,
    ExternalBlobs,
    GTree,
    Diff,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitInvocationPlan {
    ordinal: u8,
    kind: R3GitInvocationKind,
    argv: Vec<OsString>,
    caps: R3GitInvocationCaps,
    batch_input: R3GitBatchInput,
}

#[cfg(unix)]
impl R3GitInvocationPlan {
    fn table_id(&self) -> &'static str {
        match self.kind {
            R3GitInvocationKind::Version => "V",
            R3GitInvocationKind::ObjectFormat => "F",
            R3GitInvocationKind::Head => "H",
            R3GitInvocationKind::Parent => "P",
            R3GitInvocationKind::HTree => "TH",
            R3GitInvocationKind::DirectRef(_) => "R",
            R3GitInvocationKind::PrecommitBlob => "B1",
            R3GitInvocationKind::ExternalBlobs => "B2",
            R3GitInvocationKind::GTree => "TG",
            R3GitInvocationKind::Diff => "D",
        }
    }

    fn derived_ref(&self) -> Option<&R3GitDerivedRef> {
        match &self.kind {
            R3GitInvocationKind::DirectRef(value) => Some(value),
            _ => None,
        }
    }

    fn batch_input(&self) -> Option<&R3GitBatchInput> {
        (!matches!(self.batch_input, R3GitBatchInput::None)).then_some(&self.batch_input)
    }
}

/// The intentionally disconnected, private admission process table. It owns
/// only descriptors and immutable synthetic plans. It cannot execute Git,
/// establish `G`, reserve a label, or enter a workflow path.
#[cfg(unix)]
struct R3GitAdmissionInvocationContract {
    tool: R3GitToolExpectation,
    bindings: R3GitInvocationPathBindings,
    environment: R3GitInvocationEnvironment,
    values: R3GitAdmissionDerivedValues,
    invocations: [R3GitInvocationPlan; R3_GIT_INVOCATION_COUNT],
}

#[cfg(unix)]
impl R3GitAdmissionInvocationContract {
    fn from_validated(
        bindings: R3GitInvocationPathBindings,
        values: R3GitAdmissionDerivedValues,
    ) -> Result<Self> {
        let tool = R3GitToolExpectation::fixed()?;
        let environment = R3GitInvocationEnvironment::from_bindings(&bindings);
        let prefix = r3_git_immutable_argv_prefix(bindings.hooks_root.path())?;
        let retained_values = values.clone();
        let plan = |ordinal, kind, suffix: Vec<OsString>, caps, batch_input: R3GitBatchInput| {
            let mut argv = prefix.clone();
            argv.extend(suffix);
            R3GitInvocationPlan {
                ordinal,
                kind,
                argv,
                caps,
                batch_input,
            }
        };
        let one_second_128 = R3GitInvocationCaps {
            wall_seconds: 1,
            stdout_bytes: 128,
            stdout_body_bytes: 128,
            stdout_syntax_bytes: 0,
            stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
            framing_bytes: 0,
        };
        let one_second_512 = R3GitInvocationCaps {
            wall_seconds: 1,
            stdout_bytes: 512,
            stdout_body_bytes: 512,
            stdout_syntax_bytes: 0,
            stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
            framing_bytes: 0,
        };
        let two_second_tree = R3GitInvocationCaps {
            wall_seconds: 2,
            stdout_bytes: 1024 * 1024,
            stdout_body_bytes: 1024 * 1024,
            stdout_syntax_bytes: 0,
            stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
            framing_bytes: 0,
        };
        let invocations = [
            plan(
                1,
                R3GitInvocationKind::Version,
                r3_git_static_argv(&["--version"]),
                one_second_128.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                2,
                R3GitInvocationKind::ObjectFormat,
                r3_git_static_argv(&["rev-parse", "--show-object-format"]),
                one_second_128.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                3,
                R3GitInvocationKind::Head,
                r3_git_static_argv(&["rev-parse", "--verify", "--end-of-options", "HEAD^{commit}"]),
                one_second_128.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                4,
                R3GitInvocationKind::Parent,
                r3_git_argv_with_value(
                    &["rev-list", "--parents", "-n", "1", "--end-of-options"],
                    values.h.as_str(),
                ),
                R3GitInvocationCaps {
                    wall_seconds: 1,
                    stdout_bytes: 256,
                    stdout_body_bytes: 256,
                    stdout_syntax_bytes: 0,
                    stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
                    framing_bytes: 0,
                },
                R3GitBatchInput::None,
            ),
            plan(
                5,
                R3GitInvocationKind::HTree,
                r3_git_argv_with_value_and_end(
                    &["ls-tree", "-r", "-z", "--full-tree"],
                    values.h.as_str(),
                ),
                two_second_tree.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                6,
                R3GitInvocationKind::DirectRef(values.refs.review_material.clone()),
                r3_git_direct_ref_argv(&values.refs.review_material),
                one_second_512.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                7,
                R3GitInvocationKind::DirectRef(values.refs.precommit_review.clone()),
                r3_git_direct_ref_argv(&values.refs.precommit_review),
                one_second_512.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                8,
                R3GitInvocationKind::DirectRef(values.refs.clean_confirmation.clone()),
                r3_git_direct_ref_argv(&values.refs.clean_confirmation),
                one_second_512.clone(),
                R3GitBatchInput::None,
            ),
            plan(
                9,
                R3GitInvocationKind::DirectRef(values.refs.issue_observation.clone()),
                r3_git_direct_ref_argv(&values.refs.issue_observation),
                one_second_512,
                R3GitBatchInput::None,
            ),
            plan(
                10,
                R3GitInvocationKind::PrecommitBlob,
                r3_git_static_argv(&["cat-file", "--batch"]),
                R3GitInvocationCaps {
                    wall_seconds: 1,
                    stdout_bytes: 1024 * 1024 + 4 * 1024,
                    stdout_body_bytes: 1024 * 1024,
                    stdout_syntax_bytes: 4 * 1024,
                    stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
                    framing_bytes: 0,
                },
                R3GitBatchInput::Precommit(values.direct_blobs.precommit_review.clone()),
            ),
            plan(
                11,
                R3GitInvocationKind::ExternalBlobs,
                r3_git_static_argv(&["cat-file", "--batch"]),
                R3GitInvocationCaps {
                    wall_seconds: 2,
                    stdout_bytes: 1_245_184 + 16_384,
                    stdout_body_bytes: 1_245_184,
                    stdout_syntax_bytes: 16_384,
                    stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
                    framing_bytes: 0,
                },
                R3GitBatchInput::IssueConfirmationReviewMaterial {
                    issue_observation: values.direct_blobs.issue_observation.clone(),
                    clean_confirmation: values.direct_blobs.clean_confirmation.clone(),
                    review_material: values.direct_blobs.review_material.clone(),
                },
            ),
            plan(
                12,
                R3GitInvocationKind::GTree,
                r3_git_argv_with_value_and_end(
                    &["ls-tree", "-r", "-z", "--full-tree"],
                    values.g.as_str(),
                ),
                two_second_tree,
                R3GitBatchInput::None,
            ),
            plan(
                13,
                R3GitInvocationKind::Diff,
                r3_git_argv_with_value_and_end(
                    &["diff", "--quiet", "--no-ext-diff", "--no-textconv"],
                    values.h.as_str(),
                ),
                R3GitInvocationCaps {
                    wall_seconds: 2,
                    stdout_bytes: 4 * 1024,
                    stdout_body_bytes: 4 * 1024,
                    stdout_syntax_bytes: 0,
                    stderr_bytes: R3_GIT_STDERR_CAP_BYTES,
                    framing_bytes: 0,
                },
                R3GitBatchInput::None,
            ),
        ];
        r3_require_canonical_git_invocation_table(&invocations)?;
        Ok(Self {
            tool,
            bindings,
            environment,
            values: retained_values,
            invocations,
        })
    }
}

#[cfg(unix)]
fn r3_git_immutable_argv_prefix(hooks_root: &Path) -> Result<Vec<OsString>> {
    if !r3_is_clean_absolute_path(hooks_root) {
        return Err(Error::approval(
            "R3 Git hooks root must be a clean descriptor-derived absolute path",
        ));
    }
    let mut hooks_setting = OsString::from("core.hooksPath=");
    hooks_setting.push(hooks_root.as_os_str());
    Ok(vec![
        OsString::from("--no-pager"),
        OsString::from("--no-replace-objects"),
        OsString::from("-c"),
        hooks_setting,
        OsString::from("-c"),
        OsString::from("core.fsmonitor=false"),
    ])
}

#[cfg(unix)]
fn r3_git_static_argv(values: &[&str]) -> Vec<OsString> {
    values.iter().map(|value| OsString::from(*value)).collect()
}

#[cfg(unix)]
fn r3_git_argv_with_value(prefix: &[&str], value: &str) -> Vec<OsString> {
    let mut argv = r3_git_static_argv(prefix);
    argv.push(OsString::from(value));
    argv
}

#[cfg(unix)]
fn r3_git_argv_with_value_and_end(prefix: &[&str], value: &str) -> Vec<OsString> {
    let mut argv = r3_git_argv_with_value(prefix, value);
    argv.push(OsString::from("--"));
    argv
}

#[cfg(unix)]
fn r3_git_direct_ref_argv(reference: &R3GitDerivedRef) -> Vec<OsString> {
    r3_git_argv_with_value(
        &[
            "for-each-ref",
            "--count=2",
            "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(symref)%00",
        ],
        reference.as_str(),
    )
}

#[cfg(unix)]
fn r3_require_canonical_git_invocation_table(
    invocations: &[R3GitInvocationPlan; R3_GIT_INVOCATION_COUNT],
) -> Result<()> {
    const EXPECTED_TABLE_IDS: [&str; R3_GIT_INVOCATION_COUNT] = [
        "V", "F", "H", "P", "TH", "R", "R", "R", "R", "B1", "B2", "TG", "D",
    ];
    for (index, (invocation, table_id)) in invocations.iter().zip(EXPECTED_TABLE_IDS).enumerate() {
        let expected_ordinal = u8::try_from(index + 1).expect("the fixed R3 Git ordinal fits u8");
        if invocation.ordinal != expected_ordinal || invocation.table_id() != table_id {
            return Err(Error::approval(
                "R3 Git invocation contract has a noncanonical ordinal or table-ID sequence",
            ));
        }
    }
    Ok(())
}

/// The process state retained by the producer-independent Git output parser.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum R3GitProcessState {
    Exited(i32),
    Signaled(i32),
    TimedOut,
    Missing,
    Unexpected,
}

/// Captured bytes and process state for one fixed Git invocation.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitCapturedResult {
    process_state: R3GitProcessState,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    framing: Vec<u8>,
}

/// Identifies which fixed commit produced a parsed tree inventory.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum R3GitTreeRole {
    H,
    G,
}

/// Holds a structurally valid object type until semantic checks finish.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum R3GitTreeObjectType {
    Blob,
    Tree,
    Commit,
}

/// Holds one structurally valid record before its pair is accepted.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitTreeCandidate {
    path: RelativePath,
    mode: u32,
    object_type: R3GitTreeObjectType,
    object: GitBlobOidSha1,
}

/// Restricts accepted inventory modes to the two reviewed regular-file modes.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum R3GitTreeFileMode {
    RegularNonExecutable,
    RegularExecutable,
}

#[cfg(unix)]
impl R3GitTreeFileMode {
    /// Returns Git's decimal mode value for the accepted regular-file mode.
    fn as_u32(self) -> u32 {
        match self {
            Self::RegularNonExecutable => 33_188,
            Self::RegularExecutable => 33_261,
        }
    }
}

/// Retains one accepted canonical path, regular mode, and blob identity.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitTreeEntry {
    path: RelativePath,
    mode: R3GitTreeFileMode,
    object: GitBlobOidSha1,
}

/// Identifies the evidence role bound to one accepted batch object.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum R3GitBatchObjectRole {
    PrecommitReview,
    IssueObservation,
    CleanConfirmation,
    ReviewMaterial,
}

/// Retains one exact role, direct object identity, and uninterpreted blob body.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitBatchObject {
    role: R3GitBatchObjectRole,
    object: R3GitVerifiedDirectBlobOid,
    body: Vec<u8>,
}

/// Typed values returned only after an exact R3 Git output grammar match.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum R3GitParsedOutput {
    Version,
    ObjectFormat,
    Head(R3GitCommitOid),
    Parent {
        head: R3GitCommitOid,
        parent: R3GitCommitOid,
    },
    DirectRef {
        reference: R3GitDerivedRef,
        object: R3GitVerifiedDirectBlobOid,
    },
    Tree {
        role: R3GitTreeRole,
        entries: Vec<R3GitTreeEntry>,
    },
    Batch {
        objects: Vec<R3GitBatchObject>,
    },
    DiffClean,
}

/// Retains every role-tagged result from one complete ordered admission measurement.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitAdmissionProof {
    head: R3GitCommitOid,
    parent: R3GitCommitOid,
    refs: R3GitDerivedRefs,
    direct_blobs: R3GitValidatedDirectBlobOids,
    h_tree: Vec<R3GitTreeEntry>,
    precommit_review: R3GitBatchObject,
    external_objects: Vec<R3GitBatchObject>,
    g_tree: Vec<R3GitTreeEntry>,
}

/// A closed parser refusal carries only the approved durable failure code.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct R3GitOutputRefusal {
    code: R3ReadinessFailureCode,
}

#[cfg(unix)]
type R3GitOutputResult<T> = std::result::Result<T, R3GitOutputRefusal>;

/// Classifies the process envelope first, then parses the exact invocation bytes.
#[cfg(unix)]
fn parse_r3_git_exact_output(
    invocation: &R3GitInvocationPlan,
    result: &R3GitCapturedResult,
    expected_head: Option<&R3GitCommitOid>,
) -> R3GitOutputResult<R3GitParsedOutput> {
    let status = match result.process_state {
        R3GitProcessState::Exited(status) => status,
        R3GitProcessState::Signaled(_)
        | R3GitProcessState::TimedOut
        | R3GitProcessState::Missing
        | R3GitProcessState::Unexpected => return r3_git_process_failure(),
    };
    if result.stdout.len() > invocation.caps.stdout_bytes
        || result.stderr.len() > invocation.caps.stderr_bytes
        || result.framing.len() > invocation.caps.framing_bytes
        || !result.stderr.is_empty()
        || !result.framing.is_empty()
    {
        return r3_git_process_failure();
    }
    if matches!(invocation.kind, R3GitInvocationKind::Diff) && status == 1 {
        return if result.stdout.is_empty() {
            r3_git_output_failure(R3ReadinessFailureCode::CleanTreeIdentityMismatch)
        } else {
            r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch)
        };
    }
    if status != 0 {
        return r3_git_process_failure();
    }

    let parsed = match &invocation.kind {
        R3GitInvocationKind::Version
            if result.stdout == b"git version 2.50.1 (Apple Git-155)\n" =>
        {
            R3GitParsedOutput::Version
        }
        R3GitInvocationKind::ObjectFormat if result.stdout == b"sha1\n" => {
            R3GitParsedOutput::ObjectFormat
        }
        R3GitInvocationKind::Head => R3GitParsedOutput::Head(r3_git_parse_commit_record(
            &result.stdout,
            "R3 Git H output",
        )?),
        R3GitInvocationKind::Parent => r3_git_parse_parent_record(&result.stdout, expected_head)?,
        R3GitInvocationKind::HTree => {
            r3_git_parse_tree_inventory(&result.stdout, R3GitTreeRole::H)?
        }
        R3GitInvocationKind::DirectRef(reference) => {
            r3_git_parse_direct_ref_record(&result.stdout, reference)?
        }
        R3GitInvocationKind::PrecommitBlob | R3GitInvocationKind::ExternalBlobs => {
            r3_git_parse_batch_objects(&result.stdout, &invocation.batch_input, &invocation.caps)?
        }
        R3GitInvocationKind::GTree => {
            r3_git_parse_tree_inventory(&result.stdout, R3GitTreeRole::G)?
        }
        R3GitInvocationKind::Diff if result.stdout.is_empty() => R3GitParsedOutput::DiffClean,
        _ => {
            return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
        }
    };
    Ok(parsed)
}

/// Executes and parses the exact thirteen-call contract into one typed proof.
#[cfg(unix)]
fn r3_git_execute_admission_contract_with<F>(
    contract: &R3GitAdmissionInvocationContract,
    mut execute: F,
) -> R3GitOutputResult<R3GitAdmissionProof>
where
    F: FnMut(&R3GitInvocationPlan) -> R3GitOutputResult<R3GitCapturedResult>,
{
    let mut parsed_outputs = Vec::with_capacity(R3_GIT_INVOCATION_COUNT);
    let mut parsed_head = None;
    let mut direct_object_names = BTreeSet::new();
    for invocation in &contract.invocations {
        let captured = execute(invocation)?;
        let parsed = parse_r3_git_exact_output(invocation, &captured, parsed_head.as_ref())?;
        if let R3GitParsedOutput::Head(head) = &parsed {
            parsed_head = Some(head.clone());
        }
        if let R3GitParsedOutput::DirectRef { object, .. } = &parsed {
            if !direct_object_names.insert(object.as_str().to_owned()) {
                return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
            }
        }
        parsed_outputs.push(parsed);
    }
    r3_git_assemble_admission_proof(contract, parsed_outputs)
}

/// Checks every ordinal's typed role and assembles the complete admission proof.
#[cfg(unix)]
fn r3_git_assemble_admission_proof(
    contract: &R3GitAdmissionInvocationContract,
    outputs: Vec<R3GitParsedOutput>,
) -> R3GitOutputResult<R3GitAdmissionProof> {
    let mut outputs = outputs.into_iter();
    if outputs.next() != Some(R3GitParsedOutput::Version)
        || outputs.next() != Some(R3GitParsedOutput::ObjectFormat)
    {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let head = match outputs.next() {
        Some(R3GitParsedOutput::Head(head)) if head == contract.values.h => head,
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    let parent = match outputs.next() {
        Some(R3GitParsedOutput::Parent {
            head: parent_head,
            parent,
        }) if parent_head == head && parent == contract.values.g => parent,
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    let h_tree = match outputs.next() {
        Some(R3GitParsedOutput::Tree {
            role: R3GitTreeRole::H,
            entries,
        }) => entries,
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    let direct = [
        (
            &contract.values.refs.review_material,
            &contract.values.direct_blobs.review_material,
        ),
        (
            &contract.values.refs.precommit_review,
            &contract.values.direct_blobs.precommit_review,
        ),
        (
            &contract.values.refs.clean_confirmation,
            &contract.values.direct_blobs.clean_confirmation,
        ),
        (
            &contract.values.refs.issue_observation,
            &contract.values.direct_blobs.issue_observation,
        ),
    ];
    for (expected_ref, expected_object) in direct {
        match outputs.next() {
            Some(R3GitParsedOutput::DirectRef { reference, object })
                if &reference == expected_ref && &object == expected_object => {}
            _ => {
                return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
            }
        }
    }
    let precommit_review = match outputs.next() {
        Some(R3GitParsedOutput::Batch { mut objects }) if objects.len() == 1 => objects.remove(0),
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    let external_objects = match outputs.next() {
        Some(R3GitParsedOutput::Batch { objects }) if objects.len() == 3 => objects,
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    let g_tree = match outputs.next() {
        Some(R3GitParsedOutput::Tree {
            role: R3GitTreeRole::G,
            entries,
        }) => entries,
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    if outputs.next() != Some(R3GitParsedOutput::DiffClean) || outputs.next().is_some() {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    Ok(R3GitAdmissionProof {
        head,
        parent,
        refs: contract.values.refs.clone(),
        direct_blobs: contract.values.direct_blobs.clone(),
        h_tree,
        precommit_review,
        external_objects,
        g_tree,
    })
}

/// Parses one 40-byte lower-case commit OID followed by exactly one LF.
#[cfg(unix)]
fn r3_git_parse_commit_record(bytes: &[u8], field: &str) -> R3GitOutputResult<R3GitCommitOid> {
    if bytes.len() != 41 || bytes[40] != b'\n' || !r3_is_lowercase_sha1_oid(&bytes[..40]) {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let value = std::str::from_utf8(&bytes[..40])
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    R3GitCommitOid::try_new(value.to_owned(), field)
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))
}

/// Parses the exact one-parent P record and binds its first OID to parsed H.
#[cfg(unix)]
fn r3_git_parse_parent_record(
    bytes: &[u8],
    expected_head: Option<&R3GitCommitOid>,
) -> R3GitOutputResult<R3GitParsedOutput> {
    if bytes.len() != 82 || bytes[40] != b' ' || bytes[81] != b'\n' {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let head = r3_git_parse_oid_bytes(&bytes[..40], "R3 Git P head")?;
    let parent = r3_git_parse_oid_bytes(&bytes[41..81], "R3 Git P parent")?;
    if expected_head.is_none_or(|expected| expected != &head) || head == parent {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    Ok(R3GitParsedOutput::Parent { head, parent })
}

/// Parses one exact non-peeling direct-ref record with an empty symref field.
#[cfg(unix)]
fn r3_git_parse_direct_ref_record(
    bytes: &[u8],
    expected_ref: &R3GitDerivedRef,
) -> R3GitOutputResult<R3GitParsedOutput> {
    let mut fields = bytes.split(|byte| *byte == 0);
    let reference = fields.next();
    let object_type = fields.next();
    let object_name = fields.next();
    let symref = fields.next();
    let terminator = fields.next();
    if reference != Some(expected_ref.as_str().as_bytes())
        || object_type != Some(b"blob".as_slice())
        || symref != Some(b"".as_slice())
        || terminator != Some(b"\n".as_slice())
        || fields.next().is_some()
    {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let object_name = object_name
        .and_then(|value| std::str::from_utf8(value).ok())
        .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    let object = GitBlobOidSha1::try_new(object_name.to_owned(), "R3 Git R objectname")
        .map(R3GitVerifiedDirectBlobOid::from_validated_direct_ref)
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    Ok(R3GitParsedOutput::DirectRef {
        reference: expected_ref.clone(),
        object,
    })
}

/// Parses the whole cat-file stream against the fixed role, OID, and byte budgets.
#[cfg(unix)]
fn r3_git_parse_batch_objects(
    bytes: &[u8],
    batch: &R3GitBatchInput,
    caps: &R3GitInvocationCaps,
) -> R3GitOutputResult<R3GitParsedOutput> {
    let expectations = r3_git_batch_expectations(batch)?;
    let mut offset = 0_usize;
    let mut body_bytes = 0_usize;
    let mut syntax_bytes = 0_usize;
    let mut objects = Vec::with_capacity(expectations.len());

    for (role, expected_object, role_body_cap) in expectations {
        let remaining = bytes
            .get(offset..)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        let header_without_lf_len = remaining
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        let header_len = header_without_lf_len
            .checked_add(1)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        syntax_bytes = syntax_bytes
            .checked_add(header_len)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        if syntax_bytes > caps.stdout_syntax_bytes {
            return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
        }
        let body_len = r3_git_parse_batch_header(
            &remaining[..header_without_lf_len],
            expected_object,
            role_body_cap,
        )?;
        let body_start = offset
            .checked_add(header_len)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        let body_end = body_start
            .checked_add(body_len)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        let separator = bytes.get(body_end).copied();
        if separator != Some(b'\n') {
            return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
        }
        body_bytes = body_bytes
            .checked_add(body_len)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        syntax_bytes = syntax_bytes
            .checked_add(1)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
        if body_bytes > caps.stdout_body_bytes || syntax_bytes > caps.stdout_syntax_bytes {
            return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
        }
        let body = bytes
            .get(body_start..body_end)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?
            .to_vec();
        objects.push(R3GitBatchObject {
            role,
            object: expected_object.clone(),
            body,
        });
        offset = body_end
            .checked_add(1)
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    }
    if offset != bytes.len() {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    Ok(R3GitParsedOutput::Batch { objects })
}

/// Returns the exact role order, object identities, and per-role body limits.
#[cfg(unix)]
fn r3_git_batch_expectations(
    batch: &R3GitBatchInput,
) -> R3GitOutputResult<Vec<(R3GitBatchObjectRole, &R3GitVerifiedDirectBlobOid, usize)>> {
    match batch {
        R3GitBatchInput::Precommit(object) => Ok(vec![(
            R3GitBatchObjectRole::PrecommitReview,
            object,
            1024 * 1024,
        )]),
        R3GitBatchInput::IssueConfirmationReviewMaterial {
            issue_observation,
            clean_confirmation,
            review_material,
        } => Ok(vec![
            (
                R3GitBatchObjectRole::IssueObservation,
                issue_observation,
                65_536,
            ),
            (
                R3GitBatchObjectRole::CleanConfirmation,
                clean_confirmation,
                131_072,
            ),
            (
                R3GitBatchObjectRole::ReviewMaterial,
                review_material,
                1024 * 1024,
            ),
        ]),
        R3GitBatchInput::None => {
            r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch)
        }
    }
}

/// Parses one canonical batch header without allocating from its declared length.
#[cfg(unix)]
fn r3_git_parse_batch_header(
    header: &[u8],
    expected_object: &R3GitVerifiedDirectBlobOid,
    role_body_cap: usize,
) -> R3GitOutputResult<usize> {
    let mut fields = header.split(|byte| *byte == b' ');
    let object = fields.next();
    let object_type = fields.next();
    let length = fields.next();
    if object != Some(expected_object.as_str().as_bytes())
        || object_type != Some(b"blob".as_slice())
        || fields.next().is_some()
    {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let length = length
        .filter(|token| {
            token
                .first()
                .is_some_and(|byte| matches!(byte, b'1'..=b'9'))
                && token[1..].iter().all(u8::is_ascii_digit)
        })
        .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    let mut body_len = 0_usize;
    for digit in length {
        body_len = body_len
            .checked_mul(10)
            .and_then(|value| value.checked_add(usize::from(*digit - b'0')))
            .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    }
    if body_len == 0 || body_len > role_body_cap {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    Ok(body_len)
}

/// Parses the complete NUL-framed tree structurally before checking entry semantics.
#[cfg(unix)]
fn r3_git_parse_tree_inventory(
    bytes: &[u8],
    role: R3GitTreeRole,
) -> R3GitOutputResult<R3GitParsedOutput> {
    if bytes.is_empty() || !bytes.ends_with(&[0]) {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }

    let mut candidates = Vec::new();
    for record in bytes[..bytes.len() - 1].split(|byte| *byte == 0) {
        if record.is_empty() || candidates.len() == 256 {
            return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
        }
        let candidate = r3_git_parse_tree_record(record)?;
        if candidates
            .last()
            .is_some_and(|previous: &R3GitTreeCandidate| {
                previous.path.as_str().as_bytes() >= candidate.path.as_str().as_bytes()
            })
        {
            return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
        }
        candidates.push(candidate);
    }
    if candidates.is_empty() {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }

    let mut entries = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let mode = match (candidate.mode, candidate.object_type) {
            (33_188, R3GitTreeObjectType::Blob) => R3GitTreeFileMode::RegularNonExecutable,
            (33_261, R3GitTreeObjectType::Blob) => R3GitTreeFileMode::RegularExecutable,
            _ => return r3_git_unsupported_tree_entry(role),
        };
        entries.push(R3GitTreeEntry {
            path: candidate.path,
            mode,
            object: candidate.object,
        });
    }
    Ok(R3GitParsedOutput::Tree { role, entries })
}

/// Parses one exact ls-tree record without deciding whether its pair is supported.
#[cfg(unix)]
fn r3_git_parse_tree_record(record: &[u8]) -> R3GitOutputResult<R3GitTreeCandidate> {
    let mut tab_positions = record
        .iter()
        .enumerate()
        .filter_map(|(index, byte)| (*byte == b'\t').then_some(index));
    let tab = tab_positions
        .next()
        .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    if tab_positions.next().is_some() {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }

    let mut fields = record[..tab].split(|byte| *byte == b' ');
    let mode = fields.next();
    let object_type = fields.next();
    let object = fields.next();
    if fields.next().is_some() {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let mode = mode
        .filter(|value| value.len() == 6 && value.iter().all(|byte| matches!(byte, b'0'..=b'7')));
    let object_type = match object_type {
        Some(b"blob") => Some(R3GitTreeObjectType::Blob),
        Some(b"tree") => Some(R3GitTreeObjectType::Tree),
        Some(b"commit") => Some(R3GitTreeObjectType::Commit),
        _ => None,
    };
    let (mode, object_type, object) = match (mode, object_type, object) {
        (Some(mode), Some(object_type), Some(object)) => (mode, object_type, object),
        _ => return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch),
    };
    let mode = std::str::from_utf8(mode)
        .ok()
        .and_then(|value| u32::from_str_radix(value, 8).ok())
        .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    let object = std::str::from_utf8(object)
        .ok()
        .and_then(|value| GitBlobOidSha1::try_new(value.to_owned(), "R3 Git tree object").ok())
        .ok_or_else(|| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    let path = r3_git_parse_tree_path(&record[tab + 1..])?;
    Ok(R3GitTreeCandidate {
        path,
        mode,
        object_type,
        object,
    })
}

/// Converts one exact ASCII-safe tree path into the shared canonical path type.
#[cfg(unix)]
fn r3_git_parse_tree_path(bytes: &[u8]) -> R3GitOutputResult<RelativePath> {
    let value = std::str::from_utf8(bytes)
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    RelativePath::try_new(value.to_owned(), "R3 Git tree path")
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))
}

/// Returns the role-specific closed refusal for a valid but unsupported tree entry.
#[cfg(unix)]
fn r3_git_unsupported_tree_entry<T>(role: R3GitTreeRole) -> R3GitOutputResult<T> {
    let code = match role {
        R3GitTreeRole::H => R3ReadinessFailureCode::UnsupportedHTreeEntryMode,
        R3GitTreeRole::G => R3ReadinessFailureCode::UnsupportedGTreeEntryMode,
    };
    r3_git_output_failure(code)
}

/// Converts a raw 40-byte lower-case commit token into its semantic wrapper.
#[cfg(unix)]
fn r3_git_parse_oid_bytes(bytes: &[u8], field: &str) -> R3GitOutputResult<R3GitCommitOid> {
    if !r3_is_lowercase_sha1_oid(bytes) {
        return r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionOutputMismatch);
    }
    let value = std::str::from_utf8(bytes)
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))?;
    R3GitCommitOid::try_new(value.to_owned(), field)
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionOutputMismatch))
}

/// Returns the fixed process-envelope refusal without exposing free-form detail.
#[cfg(unix)]
fn r3_git_process_failure<T>() -> R3GitOutputResult<T> {
    r3_git_output_failure(R3ReadinessFailureCode::GitAdmissionProcessFailure)
}

/// Returns one caller-selected member of the closed output-parser refusal set.
#[cfg(unix)]
fn r3_git_output_failure<T>(code: R3ReadinessFailureCode) -> R3GitOutputResult<T> {
    Err(r3_git_refusal(code))
}

/// Builds the private refusal value used by parser helpers and tests.
#[cfg(unix)]
fn r3_git_refusal(code: R3ReadinessFailureCode) -> R3GitOutputRefusal {
    R3GitOutputRefusal { code }
}

/// A bounded reader keeps one child stream below its invocation-specific cap.
#[cfg(unix)]
struct R3GitProcessReader {
    stop: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    handle: thread::JoinHandle<R3GitProcessReaderCompletion>,
}

/// The reader reports whether it observed EOF before its bounded stop request.
#[cfg(unix)]
struct R3GitProcessReaderCompletion {
    bytes: Vec<u8>,
    reached_eof: bool,
}

/// The disconnected direct-executor adapter uses the fixed absolute path and
/// bounded pipes; on macOS this eligible `Command` launch uses `posix_spawn`.
#[cfg(unix)]
struct R3GitBoundedProcessAdapter {
    binding: R3GitToolBinding,
    process_launch_count: u8,
}

#[cfg(unix)]
impl R3GitBoundedProcessAdapter {
    /// Creates an adapter around already retained tool identities.
    fn new(binding: R3GitToolBinding) -> Self {
        Self {
            binding,
            process_launch_count: 0,
        }
    }

    /// Runs one canonical plan with exact environment, time, and stream bounds.
    fn run(
        &mut self,
        contract: &R3GitAdmissionInvocationContract,
        invocation: &R3GitInvocationPlan,
    ) -> R3GitOutputResult<R3GitCapturedResult> {
        if contract.tool != self.binding.expectation
            || !contract
                .invocations
                .iter()
                .any(|candidate| candidate == invocation)
            || self.process_launch_count as usize >= R3_GIT_INVOCATION_COUNT
        {
            return r3_git_process_failure();
        }
        self.binding
            .recheck()
            .map_err(|refusal| r3_git_refusal(refusal.code))?;

        let mut command = Command::new(&self.binding.executor.path);
        if contract.environment.clear_inherited_environment {
            command.env_clear();
        }
        for entry in &contract.environment.entries {
            command.env(entry.key, &entry.value);
        }
        command
            .args(&invocation.argv)
            .current_dir(contract.bindings.repository.path())
            .stdin(if invocation.batch_input().is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let mut child = command
            .spawn()
            .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure))?;
        self.process_launch_count += 1;

        let stdout = match child.stdout.take() {
            Some(stdout) => stdout,
            None => {
                let _ = r3_git_terminate_group_and_reap(&mut child);
                return r3_git_process_failure();
            }
        };
        let stderr = match child.stderr.take() {
            Some(stderr) => stderr,
            None => {
                let _ = r3_git_terminate_group_and_reap(&mut child);
                return r3_git_process_failure();
            }
        };
        let stdout_reader = match r3_git_spawn_process_reader(stdout, invocation.caps.stdout_bytes)
        {
            Ok(reader) => reader,
            Err(refusal) => {
                let _ = r3_git_terminate_group_and_reap(&mut child);
                return Err(refusal);
            }
        };
        let stderr_reader = match r3_git_spawn_process_reader(stderr, invocation.caps.stderr_bytes)
        {
            Ok(reader) => reader,
            Err(refusal) => {
                stdout_reader.stop.store(true, Ordering::Release);
                let _ = r3_git_terminate_group_and_reap(&mut child);
                let _ = r3_git_finish_process_reader(stdout_reader);
                return Err(refusal);
            }
        };

        if let Some(batch) = invocation.batch_input() {
            let input = r3_git_batch_input_bytes(batch);
            let write_result = child
                .stdin
                .take()
                .ok_or(())
                .and_then(|mut stdin| stdin.write_all(&input).map_err(|_| ()));
            if write_result.is_err() {
                stdout_reader.stop.store(true, Ordering::Release);
                stderr_reader.stop.store(true, Ordering::Release);
                let terminated = r3_git_terminate_group_and_reap(&mut child);
                let _ = r3_git_finish_process_reader(stdout_reader);
                let _ = r3_git_finish_process_reader(stderr_reader);
                self.binding
                    .recheck()
                    .map_err(|refusal| r3_git_refusal(refusal.code))?;
                terminated?;
                return r3_git_process_failure();
            }
        }

        let deadline = Instant::now() + Duration::from_secs(invocation.caps.wall_seconds);
        let mut timed_out = false;
        let mut stream_failed = false;
        let mut termination_failed = false;
        let status = loop {
            if stdout_reader.failed.load(Ordering::Acquire)
                || stderr_reader.failed.load(Ordering::Acquire)
            {
                stream_failed = true;
                stdout_reader.stop.store(true, Ordering::Release);
                stderr_reader.stop.store(true, Ordering::Release);
                termination_failed = r3_git_terminate_group_and_reap(&mut child).is_err();
                break None;
            }
            if Instant::now() >= deadline {
                timed_out = true;
                stdout_reader.stop.store(true, Ordering::Release);
                stderr_reader.stop.store(true, Ordering::Release);
                termination_failed = r3_git_terminate_group_and_reap(&mut child).is_err();
                break None;
            }
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => thread::sleep(R3_GIT_PROCESS_POLL_INTERVAL),
                Err(_) => {
                    stream_failed = true;
                    stdout_reader.stop.store(true, Ordering::Release);
                    stderr_reader.stop.store(true, Ordering::Release);
                    termination_failed = r3_git_terminate_group_and_reap(&mut child).is_err();
                    break None;
                }
            }
        };

        let stdout = r3_git_finish_process_reader(stdout_reader);
        let stderr = r3_git_finish_process_reader(stderr_reader);
        self.binding
            .recheck()
            .map_err(|refusal| r3_git_refusal(refusal.code))?;
        let (stdout, stderr) = match (stdout, stderr) {
            (Ok(stdout), Ok(stderr)) if !stream_failed && !termination_failed => (stdout, stderr),
            (Err(_), Err(_) | Ok(_)) | (Ok(_), Err(_)) if timed_out && !termination_failed => {
                (Vec::new(), Vec::new())
            }
            _ => return r3_git_process_failure(),
        };
        let process_state = if timed_out {
            R3GitProcessState::TimedOut
        } else if let Some(status) = status {
            match (status.code(), status.signal()) {
                (Some(code), _) => R3GitProcessState::Exited(code),
                (None, Some(signal)) => R3GitProcessState::Signaled(signal),
                _ => R3GitProcessState::Unexpected,
            }
        } else {
            R3GitProcessState::Missing
        };
        Ok(R3GitCapturedResult {
            process_state,
            stdout,
            stderr,
            framing: Vec::new(),
        })
    }

    /// Reports successful child creation count for bounded fake-only tests.
    fn process_launch_count(&self) -> u8 {
        self.process_launch_count
    }
}

/// Encodes the fixed batch OID order with one LF after every object name.
#[cfg(unix)]
fn r3_git_batch_input_bytes(batch: &R3GitBatchInput) -> Vec<u8> {
    let mut bytes = Vec::new();
    for oid in batch.ordered_oids() {
        bytes.extend_from_slice(oid.as_bytes());
        bytes.push(b'\n');
    }
    bytes
}

/// Starts a nonblocking reader that retains to its cap and discards overflow.
#[cfg(unix)]
fn r3_git_spawn_process_reader<R>(
    mut reader: R,
    cap: usize,
) -> R3GitOutputResult<R3GitProcessReader>
where
    R: Read + AsRawFd + Send + 'static,
{
    let descriptor = reader.as_raw_fd();
    let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(descriptor, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
    {
        return r3_git_process_failure();
    }
    let stop = Arc::new(AtomicBool::new(false));
    let reader_stop = Arc::clone(&stop);
    let failed = Arc::new(AtomicBool::new(false));
    let reader_failed = Arc::clone(&failed);
    let handle = thread::Builder::new()
        .name("powerscope-r3-git-reader".to_owned())
        .spawn(move || {
            let mut bytes = Vec::new();
            let mut buffer = [0_u8; 8192];
            loop {
                if reader_stop.load(Ordering::Acquire) {
                    return R3GitProcessReaderCompletion {
                        bytes,
                        reached_eof: false,
                    };
                }
                match reader.read(&mut buffer) {
                    Ok(0) => {
                        return R3GitProcessReaderCompletion {
                            bytes,
                            reached_eof: true,
                        };
                    }
                    Ok(count) => {
                        let retained = cap.saturating_sub(bytes.len()).min(count);
                        if retained > 0 {
                            bytes.extend_from_slice(&buffer[..retained]);
                        }
                        if retained != count {
                            reader_failed.store(true, Ordering::Release);
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(R3_GIT_PROCESS_POLL_INTERVAL);
                    }
                    Err(_) => {
                        reader_failed.store(true, Ordering::Release);
                        return R3GitProcessReaderCompletion {
                            bytes,
                            reached_eof: false,
                        };
                    }
                }
            }
        })
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure))?;
    Ok(R3GitProcessReader {
        stop,
        failed,
        handle,
    })
}

/// Joins one reader within a fixed grace and requires a real pipe EOF.
#[cfg(unix)]
fn r3_git_finish_process_reader(reader: R3GitProcessReader) -> R3GitOutputResult<Vec<u8>> {
    let deadline = Instant::now() + R3_GIT_READER_GRACE;
    while !reader.handle.is_finished() && Instant::now() < deadline {
        thread::sleep(R3_GIT_PROCESS_POLL_INTERVAL);
    }
    if !reader.handle.is_finished() {
        reader.stop.store(true, Ordering::Release);
    }
    let completion = reader
        .handle
        .join()
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure))?;
    if !completion.reached_eof || reader.failed.load(Ordering::Acquire) {
        return r3_git_process_failure();
    }
    Ok(completion.bytes)
}

/// Applies the fixed TERM/KILL schedule and proves leader reap plus group absence.
#[cfg(unix)]
fn r3_git_terminate_group_and_reap(child: &mut std::process::Child) -> R3GitOutputResult<()> {
    let process_group = i32::try_from(child.id())
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure))?;
    r3_git_signal_process_group(process_group, libc::SIGTERM)?;

    let term_deadline = Instant::now() + R3_GIT_TERM_GRACE;
    let mut leader_reaped = false;
    loop {
        leader_reaped = r3_git_observe_leader_reaped(child, leader_reaped)?;
        let group_absent = r3_git_process_group_absent(process_group)?;
        if leader_reaped && group_absent {
            return Ok(());
        }
        if Instant::now() >= term_deadline {
            if !group_absent {
                r3_git_signal_process_group(process_group, libc::SIGKILL)?;
            }
            break;
        }
        thread::sleep(R3_GIT_PROCESS_POLL_INTERVAL);
    }

    let reap_deadline = Instant::now() + R3_GIT_POST_KILL_REAP;
    loop {
        leader_reaped = r3_git_observe_leader_reaped(child, leader_reaped)?;
        if leader_reaped && r3_git_process_group_absent(process_group)? {
            return Ok(());
        }
        if Instant::now() >= reap_deadline {
            return r3_git_process_failure();
        }
        thread::sleep(R3_GIT_PROCESS_POLL_INTERVAL);
    }
}

/// Sends one signal only to the owned process group and accepts prior absence.
#[cfg(unix)]
fn r3_git_signal_process_group(process_group: i32, signal: i32) -> R3GitOutputResult<()> {
    if unsafe { libc::kill(-process_group, signal) } == 0
        || std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    {
        Ok(())
    } else {
        r3_git_process_failure()
    }
}

/// Treats only an ESRCH group-existence probe as proof of whole-group absence.
#[cfg(unix)]
fn r3_git_process_group_absent(process_group: i32) -> R3GitOutputResult<bool> {
    if unsafe { libc::kill(-process_group, 0) } == 0 {
        return Ok(false);
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Ok(true),
        _ => r3_git_process_failure(),
    }
}

/// Reaps the leader once and reports whether its exit has been collected.
#[cfg(unix)]
fn r3_git_observe_leader_reaped(
    child: &mut std::process::Child,
    already_reaped: bool,
) -> R3GitOutputResult<bool> {
    if already_reaped {
        return Ok(true);
    }
    child
        .try_wait()
        .map(|status| status.is_some())
        .map_err(|_| r3_git_refusal(R3ReadinessFailureCode::GitAdmissionProcessFailure))
}

/// A fake-only recorder for this disconnected contract. It has no OS process
/// handle and its launch count is structurally zero; the later bounded runner
/// must replace it rather than accepting an arbitrary command adapter.
#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
struct R3GitSyntheticResult {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    framing: Vec<u8>,
}

#[cfg(unix)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum R3GitSyntheticOutcome {
    Success(R3GitSyntheticResult),
    ExitedNonzero(i32),
    Signaled(i32),
    TimedOut,
    Malformed,
}

#[cfg(unix)]
struct R3GitFakeExecutor {
    canonical: Vec<R3GitInvocationPlan>,
    recorded: Vec<R3GitInvocationPlan>,
    state: R3GitFakeExecutorState,
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum R3GitFakeExecutorState {
    Accepting,
    Poisoned,
}

#[cfg(unix)]
impl R3GitFakeExecutor {
    fn new(contract: &R3GitAdmissionInvocationContract) -> Self {
        Self {
            canonical: contract.invocations.to_vec(),
            recorded: Vec::new(),
            state: R3GitFakeExecutorState::Accepting,
        }
    }

    fn run(
        &mut self,
        invocation: &R3GitInvocationPlan,
        outcome: R3GitSyntheticOutcome,
    ) -> Result<R3GitSyntheticResult> {
        if self.state == R3GitFakeExecutorState::Poisoned {
            return Err(Error::approval(
                "fake-only R3 Git contract is terminal after an earlier refused invocation",
            ));
        }
        let Some(expected) = self.canonical.get(self.recorded.len()) else {
            return self
                .poison("fake-only R3 Git contract refuses a fourteenth admission invocation");
        };
        if invocation != expected {
            return self.poison(
                "fake-only R3 Git contract refuses a reordered, duplicated, missing, or altered invocation",
            );
        }
        let result = match outcome {
            R3GitSyntheticOutcome::Success(result) => result,
            R3GitSyntheticOutcome::ExitedNonzero(status) => {
                return self.poison(format!(
                    "fake-only R3 Git contract refuses nonzero status {status}"
                ));
            }
            R3GitSyntheticOutcome::Signaled(signal) => {
                return self.poison(format!("fake-only R3 Git contract refuses signal {signal}"));
            }
            R3GitSyntheticOutcome::TimedOut => {
                return self.poison("fake-only R3 Git contract refuses a timed-out invocation");
            }
            R3GitSyntheticOutcome::Malformed => {
                return self.poison(
                    "fake-only R3 Git contract refuses a malformed synthetic invocation result",
                );
            }
        };
        if result.stdout.len() > invocation.caps.stdout_bytes
            || result.stderr.len() > invocation.caps.stderr_bytes
            || result.framing.len() > invocation.caps.framing_bytes
        {
            return self.poison(
                "fake-only R3 Git contract refuses a synthetic result exceeding its fixed stream or framing cap",
            );
        }
        self.recorded.push(invocation.clone());
        Ok(result)
    }

    fn finish(&mut self) -> Result<()> {
        if self.state == R3GitFakeExecutorState::Poisoned {
            return Err(Error::approval(
                "fake-only R3 Git contract is terminal after an earlier refused invocation",
            ));
        }
        if self.recorded.len() != R3_GIT_INVOCATION_COUNT {
            return self.poison(
                "fake-only R3 Git contract refuses an admission sequence with missing invocations",
            );
        }
        Ok(())
    }

    fn poison<T>(&mut self, detail: impl Into<String>) -> Result<T> {
        self.state = R3GitFakeExecutorState::Poisoned;
        Err(Error::approval(detail.into()))
    }

    fn process_launch_count(&self) -> u8 {
        0
    }
}

/// Production R3 fixed-input retention begins from the running release
/// executable.  It remains private and partial: retaining these files neither
/// reserves a label nor authorizes a Git or child process.
#[allow(dead_code)]
fn retain_r3_fixed_admission_inputs_from_current_exe() -> Result<R3FixedAdmissionInputs> {
    retain_r3_fixed_admission_inputs(resolve_r3_repository_anchor()?)
}

/// Read `current_exe` exactly once and derive the only permitted R3 repository
/// root from its fixed release path.
fn resolve_r3_repository_anchor() -> Result<R3RepositoryAnchor> {
    let current_exe = std::env::current_exe().map_err(|error| {
        Error::approval(format!(
            "could not read current_exe for the fixed R3 release anchor: {error}"
        ))
    })?;
    resolve_r3_repository_anchor_from_current_exe(&current_exe)
}

#[cfg(test)]
fn resolve_r3_repository_anchor_for_test(current_exe: &Path) -> Result<R3RepositoryAnchor> {
    resolve_r3_repository_anchor_from_current_exe(current_exe)
}

fn resolve_r3_repository_anchor_from_current_exe(current_exe: &Path) -> Result<R3RepositoryAnchor> {
    #[cfg(unix)]
    {
        resolve_r3_repository_anchor_unix(current_exe)
    }
    #[cfg(not(unix))]
    {
        let _ = current_exe;
        Err(Error::approval(
            "R3 release-derived repository anchoring requires Unix no-follow descriptors",
        ))
    }
}

#[cfg(unix)]
fn resolve_r3_repository_anchor_unix(current_exe: &Path) -> Result<R3RepositoryAnchor> {
    let repository_path = r3_repository_root_from_current_exe(current_exe)?;
    let repository = FixedRepositoryDescriptor::open_absolute_no_follow(
        &repository_path,
        "R3 canonical repository root",
    )?;
    let target = repository.open_directory_child("target", "R3 target directory")?;
    let release = target.open_directory_child("release", "R3 release directory")?;
    let release_executable =
        release.open_regular_child("cell_current", "R3 release cell_current executable")?;
    let executable_metadata = release_executable.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened R3 release cell_current executable: {error}"
        ))
    })?;
    validate_r3_release_executable_metadata(
        &executable_metadata,
        "R3 release cell_current executable",
    )?;
    let (worktree_git, common_git) = resolve_r3_git_layout(&repository)?;
    let anchor = R3RepositoryAnchor {
        repository,
        _target: target,
        _release: release,
        _release_executable: release_executable,
        _worktree_git: worktree_git,
        _common_git: common_git,
    };
    anchor.require_release_descriptors_cloexec()?;
    Ok(anchor)
}

#[cfg(unix)]
fn r3_repository_root_from_current_exe(current_exe: &Path) -> Result<PathBuf> {
    if !r3_is_clean_absolute_path(current_exe) {
        return Err(Error::approval(
            "R3 current_exe must be a clean absolute path without dot, parent, empty, or control components",
        ));
    }
    let release = current_exe.parent().ok_or_else(|| {
        Error::approval("R3 current_exe has no descriptor-resolvable release parent")
    })?;
    let target = release.parent().ok_or_else(|| {
        Error::approval("R3 current_exe has no descriptor-resolvable target parent")
    })?;
    let repository = target.parent().ok_or_else(|| {
        Error::approval("R3 current_exe has no descriptor-resolvable repository parent")
    })?;
    if current_exe != repository.join(R3_RELEASE_EXECUTABLE_RELATIVE_PATH)
        || release.file_name() != Some(std::ffi::OsStr::new("release"))
        || target.file_name() != Some(std::ffi::OsStr::new("target"))
        || !repository.is_absolute()
    {
        return Err(Error::approval(
            "R3 current_exe is not exactly <repository>/target/release/cell_current",
        ));
    }
    Ok(repository.to_path_buf())
}

#[cfg(unix)]
fn r3_is_clean_absolute_path(path: &Path) -> bool {
    let bytes = path.as_os_str().as_bytes();
    if !bytes.starts_with(b"/") || bytes.len() == 1 {
        return false;
    }
    bytes[1..].split(|byte| *byte == b'/').all(|component| {
        !component.is_empty()
            && component != b"."
            && component != b".."
            && !component.iter().any(|byte| byte.is_ascii_control())
    })
}

#[cfg(all(test, unix))]
fn r3_release_executable_absolute_path(repository: &Path) -> Result<PathBuf> {
    if !r3_is_clean_absolute_path(repository) {
        return Err(Error::approval(
            "R3 release executable repository root must be a clean absolute descriptor-walked path",
        ));
    }
    let executable = repository.join(R3_RELEASE_EXECUTABLE_RELATIVE_PATH);
    if !r3_is_clean_absolute_path(&executable)
        || r3_repository_root_from_current_exe(&executable)? != repository
    {
        return Err(Error::approval(
            "R3 release executable path is not exactly <repository>/target/release/cell_current",
        ));
    }
    Ok(executable)
}

#[cfg(unix)]
fn validate_r3_release_executable_metadata(
    metadata: &fs::Metadata,
    label: &str,
) -> Result<(FixedDescriptorIdentity, u32, u32)> {
    let descriptor = fixed_descriptor_identity(metadata);
    let file_type = metadata.mode() & libc::S_IFMT as u32;
    let file_mode = metadata.mode() & 0o177777;
    if file_type != libc::S_IFREG as u32 || !metadata.is_file() {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a regular release executable file"
        )));
    }
    if file_mode != R3_RELEASE_EXECUTABLE_FILE_MODE {
        return Err(Error::approval(format!(
            "descriptor-opened {label} mode is not the fixed regular 0755 mode"
        )));
    }
    if descriptor.byte_len == 0 || descriptor.byte_len > R3_RELEASE_EXECUTABLE_MAX_BYTES {
        return Err(Error::approval(format!(
            "descriptor-opened {label} length is outside the fixed nonzero 64 MiB cap"
        )));
    }
    Ok((descriptor, file_type, file_mode))
}

#[cfg(all(test, unix))]
impl R3ReleaseExecutableBinding {
    /// This is available only to fake-only tests.  Production code will later
    /// construct the same private expectation from the reviewed clean-build
    /// receipt, not from a caller path or value.
    fn retain_for_test(
        anchor: &R3RepositoryAnchor,
        expectation: R3ReleaseExecutableExpectation,
    ) -> Result<Self> {
        let expected_repository = r3_repository_root_from_current_exe(&expectation.absolute_path)?;
        if expected_repository != anchor.repository.path {
            return Err(Error::approval(
                "test-only R3 release executable expectation does not bind the retained repository anchor",
            ));
        }
        let expected_path = r3_release_executable_absolute_path(&anchor.repository.path)?;
        if expectation.absolute_path != expected_path
            || anchor._target.path != anchor.repository.path.join("target")
            || anchor._release.path != anchor._target.path.join("release")
        {
            return Err(Error::approval(
                "test-only R3 release executable retention does not use the fixed target/release/cell_current boundary",
            ));
        }

        let repository = anchor
            .repository
            .duplicate("retained R3 release-executable repository")?;
        let repository_identity =
            r3_directory_identity(&repository, "retained R3 release-executable repository")?;
        let target = anchor
            ._target
            .duplicate("retained R3 release-executable target directory")?;
        let target_identity =
            r3_directory_identity(&target, "retained R3 release-executable target directory")?;
        let release = anchor
            ._release
            .duplicate("retained R3 release-executable release directory")?;
        let release_identity =
            r3_directory_identity(&release, "retained R3 release-executable release directory")?;
        let mut file = anchor._release_executable.try_clone().map_err(|error| {
            Error::approval(format!(
                "could not retain descriptor-opened R3 release executable: {error}"
            ))
        })?;
        let identity = read_r3_release_executable_identity(
            &mut file,
            &expected_path,
            &expectation,
            "retained R3 release executable",
        )?;
        let retained = Self {
            expectation,
            repository,
            repository_identity,
            target,
            target_identity,
            release,
            release_identity,
            file,
            identity,
        };
        retained.require_descriptors_cloexec()?;
        Ok(retained)
    }

    /// Recheck the held descriptor hierarchy and a fresh no-follow walk.  It
    /// remains test-only and cannot create a label, child, or recovery state.
    fn recheck(&mut self) -> Result<()> {
        self.require_descriptors_cloexec()?;
        require_r3_directory_identity(
            &self.repository,
            &self.repository_identity,
            "retained R3 release-executable repository",
        )?;
        require_r3_directory_identity(
            &self.target,
            &self.target_identity,
            "retained R3 release-executable target directory",
        )?;
        require_r3_directory_identity(
            &self.release,
            &self.release_identity,
            "retained R3 release-executable release directory",
        )?;
        let held = read_r3_release_executable_identity(
            &mut self.file,
            &self.identity.absolute_path,
            &self.expectation,
            "retained R3 release executable",
        )?;
        if held != self.identity {
            return Err(Error::approval(
                "retained R3 release executable descriptor identity changed after retention",
            ));
        }

        let fresh_repository = FixedRepositoryDescriptor::open_absolute_no_follow(
            &self.repository.path,
            "fresh R3 release-executable repository",
        )?;
        require_r3_file_cloexec(
            &fresh_repository.directory,
            "fresh R3 release-executable repository",
        )?;
        require_r3_directory_identity(
            &fresh_repository,
            &self.repository_identity,
            "fresh R3 release-executable repository",
        )?;
        let fresh_target = fresh_repository
            .open_directory_child("target", "fresh R3 release-executable target directory")?;
        require_r3_file_cloexec(
            &fresh_target.directory,
            "fresh R3 release-executable target directory",
        )?;
        require_r3_directory_identity(
            &fresh_target,
            &self.target_identity,
            "fresh R3 release-executable target directory",
        )?;
        let fresh_release = fresh_target
            .open_directory_child("release", "fresh R3 release-executable release directory")?;
        require_r3_file_cloexec(
            &fresh_release.directory,
            "fresh R3 release-executable release directory",
        )?;
        require_r3_directory_identity(
            &fresh_release,
            &self.release_identity,
            "fresh R3 release-executable release directory",
        )?;
        let fresh_path = r3_release_executable_absolute_path(&fresh_repository.path)?;
        if fresh_path != self.expectation.absolute_path {
            return Err(Error::approval(
                "fresh R3 release-executable path differs from its retained fixed path",
            ));
        }
        let mut fresh_file =
            fresh_release.open_regular_child("cell_current", "fresh R3 release executable")?;
        require_r3_file_cloexec(&fresh_file, "fresh R3 release executable")?;
        let fresh = read_r3_release_executable_identity(
            &mut fresh_file,
            &fresh_path,
            &self.expectation,
            "fresh R3 release executable",
        )?;
        if fresh != self.identity {
            return Err(Error::approval(
                "fresh R3 release executable path identity changed after retention",
            ));
        }
        Ok(())
    }

    fn require_descriptors_cloexec(&self) -> Result<()> {
        require_r3_file_cloexec(
            &self.repository.directory,
            "retained R3 release-executable repository",
        )?;
        require_r3_file_cloexec(
            &self.target.directory,
            "retained R3 release-executable target directory",
        )?;
        require_r3_file_cloexec(
            &self.release.directory,
            "retained R3 release-executable release directory",
        )?;
        require_r3_file_cloexec(&self.file, "retained R3 release executable")
    }
}

#[cfg(all(test, unix))]
fn read_r3_release_executable_identity(
    file: &mut File,
    absolute_path: &Path,
    expectation: &R3ReleaseExecutableExpectation,
    label: &str,
) -> Result<R3ReleaseExecutableIdentity> {
    let repository = r3_repository_root_from_current_exe(absolute_path)?;
    if r3_release_executable_absolute_path(&repository)? != absolute_path
        || absolute_path != expectation.absolute_path
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} does not retain the fixed target/release/cell_current path"
        )));
    }
    let before = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let (before_descriptor, file_type, file_mode) =
        validate_r3_release_executable_metadata(&before, label)?;
    if before_descriptor.byte_len != expectation.byte_len {
        return Err(Error::approval(format!(
            "descriptor-opened {label} length differs from its reviewed test-only release identity"
        )));
    }

    file.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label}: {error}"
        ))
    })?;
    let mut digest = DigestSha256::new();
    let mut buffer = [0_u8; R3_RELEASE_EXECUTABLE_STREAM_BUFFER_BYTES];
    let mut byte_count = 0_u64;
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            Error::approval(format!(
                "could not stream descriptor-opened {label}: {error}"
            ))
        })?;
        if read == 0 {
            break;
        }
        byte_count = byte_count.checked_add(read as u64).ok_or_else(|| {
            Error::approval(format!(
                "descriptor-opened {label} byte count overflowed while streaming"
            ))
        })?;
        if byte_count > R3_RELEASE_EXECUTABLE_MAX_BYTES || byte_count > expectation.byte_len {
            return Err(Error::approval(format!(
                "descriptor-opened {label} exceeded its fixed release-executable byte bound while streaming"
            )));
        }
        digest.update(&buffer[..read]);
    }
    let after = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not re-inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let (after_descriptor, after_file_type, after_file_mode) =
        validate_r3_release_executable_metadata(&after, label)?;
    if byte_count != expectation.byte_len
        || after_descriptor != before_descriptor
        || after_file_type != file_type
        || after_file_mode != file_mode
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} changed or stopped matching its fixed regular-file identity while streamed"
        )));
    }
    let sha256 = approval_sha256(
        format!("{:x}", digest.finalize()),
        &format!("descriptor-opened {label} SHA-256"),
    )?;
    if sha256 != expectation.sha256 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} SHA-256 differs from its reviewed test-only release identity"
        )));
    }
    Ok(R3ReleaseExecutableIdentity {
        descriptor: before_descriptor,
        file_type,
        file_mode,
        absolute_path: absolute_path.to_path_buf(),
        sha256,
    })
}

#[cfg(unix)]
fn resolve_r3_git_layout(
    repository: &FixedRepositoryDescriptor,
) -> Result<(FixedRepositoryDescriptor, FixedRepositoryDescriptor)> {
    let mut git_entry = repository
        .open_child_no_follow(
            std::ffi::OsStr::new(".git"),
            "R3 repository .git entry",
            false,
        )?
        .expect("a required descriptor-opened .git entry is present");
    let metadata = git_entry.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened R3 repository .git entry: {error}"
        ))
    })?;
    if metadata.is_dir() {
        let worktree_git = FixedRepositoryDescriptor::from_directory_file(
            git_entry,
            repository.path.join(".git"),
            "R3 normal-checkout .git directory",
        )?;
        let common_git = resolve_r3_common_git_directory(&worktree_git)?;
        return Ok((worktree_git, common_git));
    }
    if !metadata.is_file() {
        return Err(Error::approval(
            "R3 repository .git entry is neither a directory nor a regular pointer file",
        ));
    }

    let gitdir = read_r3_git_pointer_file(
        &mut git_entry,
        Some("gitdir: "),
        "R3 linked-worktree .git pointer",
    )?;
    let worktree_git =
        resolve_r3_git_directory_pointer(repository, &gitdir, "R3 linked-worktree gitdir target")?;
    let common_git = resolve_r3_common_git_directory(&worktree_git)?;
    Ok((worktree_git, common_git))
}

#[cfg(unix)]
fn resolve_r3_common_git_directory(
    worktree_git: &FixedRepositoryDescriptor,
) -> Result<FixedRepositoryDescriptor> {
    let Some(mut commondir_file) =
        worktree_git.open_optional_regular_child("commondir", "R3 linked-worktree commondir")?
    else {
        return worktree_git.duplicate("R3 linked-worktree common Git directory");
    };
    let commondir = read_r3_git_pointer_file(
        &mut commondir_file,
        None,
        "R3 linked-worktree commondir pointer",
    )?;
    resolve_r3_git_directory_pointer(
        worktree_git,
        &commondir,
        "R3 linked-worktree common Git directory",
    )
}

#[cfg(unix)]
fn resolve_r3_git_directory_pointer(
    base: &FixedRepositoryDescriptor,
    pointer: &Path,
    label: &str,
) -> Result<FixedRepositoryDescriptor> {
    if pointer.is_absolute() {
        FixedRepositoryDescriptor::open_absolute_no_follow(pointer, label)
    } else {
        base.open_relative_directory_pointer(pointer, label)
    }
}

#[cfg(unix)]
fn read_r3_git_pointer_file(
    file: &mut File,
    required_prefix: Option<&str>,
    label: &str,
) -> Result<PathBuf> {
    let before = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    if !before.is_file() || before.len() > MAX_R3_GIT_POINTER_BYTES as u64 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a regular file within the 4 KiB pointer bound"
        )));
    }
    let before_identity = fixed_descriptor_identity(&before);
    file.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label}: {error}"
        ))
    })?;
    let mut bytes = Vec::with_capacity(before.len() as usize);
    Read::by_ref(file)
        .take(MAX_R3_GIT_POINTER_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::approval(format!("could not read {label}: {error}")))?;
    let after = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not re-inspect descriptor-opened {label}: {error}"
        ))
    })?;
    if !after.is_file()
        || bytes.len() > MAX_R3_GIT_POINTER_BYTES
        || bytes.len() as u64 != before.len()
        || fixed_descriptor_identity(&after) != before_identity
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} changed or stopped being a bounded regular pointer file while it was read"
        )));
    }
    parse_r3_git_pointer_line(&bytes, required_prefix, label)
}

#[cfg(unix)]
fn parse_r3_git_pointer_line(
    bytes: &[u8],
    required_prefix: Option<&str>,
    label: &str,
) -> Result<PathBuf> {
    let line = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    if line.is_empty() || line.contains(&b'\n') {
        return Err(Error::approval(format!(
            "{label} must contain exactly one nonempty line"
        )));
    }
    let line = std::str::from_utf8(line)
        .map_err(|error| Error::approval(format!("{label} is not valid UTF-8: {error}")))?;
    if line.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(Error::approval(format!(
            "{label} contains a control or NUL byte"
        )));
    }
    let pointer = match required_prefix {
        Some(prefix) => line.strip_prefix(prefix).ok_or_else(|| {
            Error::approval(format!(
                "{label} must begin with the exact `{prefix}` prefix"
            ))
        })?,
        None => line,
    };
    if pointer.is_empty() {
        return Err(Error::approval(format!(
            "{label} has an empty Git directory pointer"
        )));
    }
    Ok(PathBuf::from(pointer))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FixedDescriptorIdentity {
    byte_len: u64,
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
}

fn fixed_descriptor_identity(metadata: &fs::Metadata) -> FixedDescriptorIdentity {
    FixedDescriptorIdentity {
        byte_len: metadata.len(),
        #[cfg(unix)]
        device: metadata.dev(),
        #[cfg(unix)]
        inode: metadata.ino(),
    }
}

struct FixedDescriptorRead {
    bytes: Vec<u8>,
    git_file_mode: GitFileMode,
    git_blob_oid_sha1: GitBlobOidSha1,
    identity: FixedDescriptorIdentity,
}

/// A fixed file with both its descriptor and its observed identity retained.
/// Rechecking compares the original descriptor and a fresh descriptor opened
/// through the retained repository anchor, so an equal-byte replacement is
/// still rejected.
struct FixedDescriptorFile {
    relative_path: RelativePath,
    byte_cap: usize,
    label: String,
    file: File,
    bytes: Vec<u8>,
    git_file_mode: GitFileMode,
    git_blob_oid_sha1: GitBlobOidSha1,
    identity: FixedDescriptorIdentity,
}

impl FixedDescriptorFile {
    fn recheck(&mut self, repository: &FixedRepositoryDescriptor) -> Result<()> {
        let held = read_fixed_descriptor_bytes(&mut self.file, self.byte_cap, &self.label)?;
        self.require_same_read(&held, "retained descriptor")?;

        let mut reopened = repository.open_fixed_regular_file(&self.relative_path, &self.label)?;
        let reopened = read_fixed_descriptor_bytes(&mut reopened, self.byte_cap, &self.label)?;
        self.require_same_read(
            &reopened,
            "fixed path beneath retained repository descriptor",
        )
    }

    fn require_same_read(&self, observed: &FixedDescriptorRead, location: &str) -> Result<()> {
        if observed.bytes != self.bytes
            || observed.git_file_mode != self.git_file_mode
            || observed.git_blob_oid_sha1 != self.git_blob_oid_sha1
            || observed.identity != self.identity
        {
            return Err(Error::approval(format!(
                "{location} for {} changed after fixed admission input retention",
                self.label
            )));
        }
        Ok(())
    }
}

fn read_fixed_descriptor_file(
    repository: &FixedRepositoryDescriptor,
    relative_path: &str,
    byte_cap: usize,
    label: &str,
) -> Result<FixedDescriptorFile> {
    let relative_path = RelativePath::try_new(relative_path.to_owned(), label)
        .map_err(|error| Error::approval(error.to_string()))?;
    let mut file = repository.open_fixed_regular_file(&relative_path, label)?;
    let read = read_fixed_descriptor_bytes(&mut file, byte_cap, label)?;
    Ok(FixedDescriptorFile {
        relative_path,
        byte_cap,
        label: label.to_owned(),
        file,
        bytes: read.bytes,
        git_file_mode: read.git_file_mode,
        git_blob_oid_sha1: read.git_blob_oid_sha1,
        identity: read.identity,
    })
}

fn read_fixed_descriptor_bytes(
    file: &mut File,
    byte_cap: usize,
    label: &str,
) -> Result<FixedDescriptorRead> {
    let before = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not inspect descriptor-opened {label}: {error}"
        ))
    })?;
    if !before.is_file() {
        return Err(Error::approval(format!(
            "descriptor-opened {label} is not a regular file"
        )));
    }
    let before_identity = fixed_descriptor_identity(&before);
    let git_file_mode = descriptor_git_file_mode(&before, label)?;
    if before_identity.byte_len > byte_cap as u64 {
        return Err(Error::approval(format!(
            "{label} exceeds its fixed byte cap before parsing"
        )));
    }
    file.seek(SeekFrom::Start(0)).map_err(|error| {
        Error::approval(format!(
            "could not rewind descriptor-opened {label}: {error}"
        ))
    })?;
    let mut bytes = Vec::with_capacity(before_identity.byte_len as usize);
    Read::by_ref(file)
        .take(byte_cap as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::approval(format!("could not read {label}: {error}")))?;
    let after = file.metadata().map_err(|error| {
        Error::approval(format!(
            "could not re-inspect descriptor-opened {label}: {error}"
        ))
    })?;
    let after_identity = fixed_descriptor_identity(&after);
    if !after.is_file()
        || bytes.len() > byte_cap
        || bytes.len() as u64 != before_identity.byte_len
        || after_identity != before_identity
        || descriptor_git_file_mode(&after, label)? != git_file_mode
    {
        return Err(Error::approval(format!(
            "{label} changed or stopped being a regular non-executable file while its descriptor was read"
        )));
    }
    Ok(FixedDescriptorRead {
        git_file_mode,
        git_blob_oid_sha1: GitBlobOidSha1::from_blob_bytes(&bytes),
        identity: before_identity,
        bytes,
    })
}

fn verify_r3_specification_identity(
    file: &FixedDescriptorFile,
    identity: &R3SpecificationIdentity,
) -> Result<()> {
    if file.bytes.len() as u64 != identity.byte_len()
        || descriptor_sha256(&file.bytes, "R3 requirements specification")? != *identity.sha256()
    {
        return Err(Error::approval(
            "descriptor-opened R3 requirements specification does not match its fixed raw-byte identity",
        ));
    }
    Ok(())
}

fn verify_tracked_descriptor_identity(
    file: &FixedDescriptorFile,
    identity: &TrackedFileIdentity,
    label: &str,
) -> Result<()> {
    if file.git_file_mode != identity.file_mode()
        || file.git_blob_oid_sha1 != *identity.git_blob_oid_sha1()
        || file.bytes.len() as u64 != identity.byte_len()
        || descriptor_sha256(&file.bytes, label)? != *identity.sha256()
    {
        return Err(Error::approval(format!(
            "descriptor-opened {label} does not match its fixed Git mode/blob, raw length, and SHA-256 identity"
        )));
    }
    Ok(())
}

fn verify_runtime_input_descriptor_identity(
    file: &FixedDescriptorFile,
    identity: &R2RuntimeInputIdentity,
    label: &str,
) -> Result<()> {
    verify_tracked_descriptor_identity(file, identity.tracked_file(), label)?;
    let runtime_format: R2RuntimeInputFormatVersionDto = serde_json::from_slice(&file.bytes)
        .map_err(|error| {
            Error::approval(format!("{label} JSON format cannot be decoded: {error}"))
        })?;
    if runtime_format.format_version != identity.format_version() {
        return Err(Error::approval(format!(
            "descriptor-opened {label} format_version does not match its fixed identity"
        )));
    }
    Ok(())
}

fn descriptor_sha256(bytes: &[u8], label: &str) -> Result<Sha256> {
    approval_sha256(
        format!("{:x}", DigestSha256::digest(bytes)),
        &format!("descriptor-opened {label} SHA-256"),
    )
}

fn descriptor_git_file_mode(metadata: &fs::Metadata, label: &str) -> Result<GitFileMode> {
    #[cfg(unix)]
    if metadata.mode() & 0o111 != 0 {
        return Err(Error::approval(format!(
            "descriptor-opened {label} has executable permission bits and cannot have fixed Git mode 33188"
        )));
    }
    Ok(GitFileMode::RegularNonExecutable)
}

pub fn load_inputs(bytes: &[u8], root: &Path) -> Result<InputManifest> {
    let manifest = parse_inputs(bytes)?;
    verify_inputs(&manifest, root)?;
    let snapshot = create_snapshot(&manifest, root)?;
    if let Err(error) = verify_inputs(&manifest, snapshot.root()) {
        remove_private_snapshot(snapshot.root());
        return Err(error);
    }
    Ok(manifest.with_snapshot(snapshot))
}

pub fn verify_inputs(manifest: &InputManifest, root: &Path) -> Result<()> {
    let mut verifier = FilesystemInputVerifier;
    verify_inputs_with_verifier(manifest, root, &mut verifier)
}

pub fn verify_snapshot_inputs(manifest: &InputManifest) -> Result<()> {
    let root = manifest
        .snapshot_root()
        .ok_or_else(|| Error::input("input manifest has no verified source snapshot"))?;
    verify_inputs(manifest, root)
}

trait InputFileVerifier {
    fn read_regular_file(&mut self, root: &Path, relative_path: &RelativePath) -> Result<Vec<u8>>;
}

struct FilesystemInputVerifier;

impl InputFileVerifier for FilesystemInputVerifier {
    fn read_regular_file(&mut self, root: &Path, relative_path: &RelativePath) -> Result<Vec<u8>> {
        let path = checked_source_path(root, relative_path)?;
        let mut file = open_regular_file(&path, relative_path)?;
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take((MAX_SOURCE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|error| {
                Error::input(format!(
                    "could not read source {}: {error}",
                    relative_path.as_str()
                ))
            })?;
        if bytes.len() > MAX_SOURCE_BYTES {
            return Err(Error::input(format!(
                "source {} exceeds the byte bound",
                relative_path.as_str()
            )));
        }
        Ok(bytes)
    }
}

#[cfg(test)]
fn load_inputs_with_verifier<V: InputFileVerifier + ?Sized>(
    bytes: &[u8],
    root: &Path,
    verifier: &mut V,
) -> Result<InputManifest> {
    let manifest = parse_inputs(bytes)?;
    verify_inputs_with_verifier(&manifest, root, verifier)?;
    Ok(manifest)
}

fn verify_inputs_with_verifier<V: InputFileVerifier + ?Sized>(
    manifest: &InputManifest,
    root: &Path,
    verifier: &mut V,
) -> Result<()> {
    let mut source_bytes = BTreeMap::new();
    for source in manifest.sources() {
        let bytes = verifier.read_regular_file(root, source.relative_path())?;
        verify_source_hash(source, &bytes)?;
        source_bytes.insert(source.relative_path().as_str().to_owned(), bytes);
    }
    verify_declared_include_graph(manifest)?;
    verify_include_recipe_sources(manifest, &source_bytes)?;
    verify_source_includes(manifest, &source_bytes)?;
    verify_metadata_coordinates(manifest, &source_bytes)?;
    verify_declared_subcircuits(manifest, &source_bytes)
}

fn as_input_error(error: Error) -> Error {
    match error {
        Error::Input(_) => error,
        other => Error::input(other.to_string()),
    }
}

fn verify_source_hash(source: &SourceEntry, bytes: &[u8]) -> Result<()> {
    let actual = format!("{:x}", DigestSha256::digest(bytes));
    if actual == source.sha256().as_str() {
        Ok(())
    } else {
        Err(Error::input(format!(
            "source {} sha256 does not match the pinned bytes",
            source.relative_path().as_str()
        )))
    }
}

/// R2's composite maximum-step proof depends on the reviewed source closure
/// having no transmission-line device, because that device class may adjust
/// ngspice's transient step handling.  Re-read the verified snapshot rather
/// than trusting an audit note or a path supplied by a caller.
pub(crate) fn verify_r2_direct_device_closure(manifest: &InputManifest) -> Result<()> {
    if manifest.format_version() != 2 || manifest.native_input_recipe().is_none() {
        return Err(Error::input(
            "R2 device-closure verification requires the reviewed native input recipe",
        ));
    }
    verify_snapshot_inputs(manifest)?;
    let root = manifest
        .snapshot_root()
        .ok_or_else(|| Error::input("R2 device-closure verification requires a source snapshot"))?;
    let by_path = manifest
        .sources()
        .iter()
        .map(|source| (source.relative_path().as_str(), source))
        .collect::<BTreeMap<_, _>>();
    let mut pending = manifest
        .include_recipe()
        .iter()
        .map(|entry| entry.relative_path().as_str().to_owned())
        .collect::<Vec<_>>();
    let mut selected = BTreeSet::new();
    let mut verifier = FilesystemInputVerifier;

    while let Some(path) = pending.pop() {
        if !selected.insert(path.clone()) {
            continue;
        }
        let source = by_path.get(path.as_str()).ok_or_else(|| {
            Error::input("R2 include recipe references a source outside its verified snapshot")
        })?;
        let bytes = verifier.read_regular_file(root, source.relative_path())?;
        verify_source_hash(source, &bytes)?;
        verify_spice_source_has_no_transmission_line_device(
            source.relative_path().as_str(),
            &bytes,
        )?;
        pending.extend(
            source
                .include_dependencies()
                .iter()
                .map(|dependency| dependency.as_str().to_owned()),
        );
    }
    Ok(())
}

/// A supported transmission-line element begins with `T` (case insensitive),
/// followed by its element name and four terminals.  Directives, comments,
/// and continuation lines have separate leading syntax and cannot be used to
/// hide this device class in the checked source closure.
fn verify_spice_source_has_no_transmission_line_device(
    source_path: &str,
    bytes: &[u8],
) -> Result<()> {
    let text = std::str::from_utf8(bytes).map_err(|_| {
        Error::input(format!(
            "source {source_path} is not UTF-8 while checking the R2 device closure"
        ))
    })?;
    for line in text.lines() {
        let line = line.trim_start();
        if line.is_empty() || matches!(line.as_bytes().first(), Some(b'*' | b'.' | b'+')) {
            continue;
        }
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if fields.len() >= 5
            && fields[0]
                .as_bytes()
                .first()
                .is_some_and(|byte| byte.eq_ignore_ascii_case(&b't'))
        {
            return Err(Error::input(format!(
                "source {source_path} contains a transmission-line device, which R2 does not permit"
            )));
        }
    }
    Ok(())
}

fn checked_source_path(root: &Path, relative_path: &RelativePath) -> Result<PathBuf> {
    ensure_input_root(root)?;
    let components = relative_path.as_path().components().collect::<Vec<_>>();
    let mut current = root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(component) = component else {
            return Err(Error::input("source path has an unsupported component"));
        };
        current.push(component);
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            Error::input(format!(
                "source {} cannot be inspected: {error}",
                relative_path.as_str()
            ))
        })?;
        if metadata.file_type().is_symlink() {
            return Err(Error::input(format!(
                "source {} contains a symlink",
                relative_path.as_str()
            )));
        }
        let final_component = index + 1 == components.len();
        if final_component && !metadata.file_type().is_file() {
            return Err(Error::input(format!(
                "source {} is not a regular file",
                relative_path.as_str()
            )));
        }
        if !final_component && !metadata.file_type().is_dir() {
            return Err(Error::input(format!(
                "source {} has a non-directory ancestor",
                relative_path.as_str()
            )));
        }
    }
    Ok(current)
}

fn ensure_input_root(root: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(root)
        .map_err(|error| Error::input(format!("input root cannot be inspected: {error}")))?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
        return Err(Error::input("input root must be a non-symlink directory"));
    }
    Ok(())
}

fn open_regular_file(path: &Path, relative_path: &RelativePath) -> Result<File> {
    #[cfg(unix)]
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|error| {
            Error::input(format!(
                "source {} cannot be opened without following symlinks: {error}",
                relative_path.as_str()
            ))
        })?;
    #[cfg(not(unix))]
    let file = OpenOptions::new().read(true).open(path).map_err(|error| {
        Error::input(format!(
            "source {} cannot be opened: {error}",
            relative_path.as_str()
        ))
    })?;
    let metadata = file.metadata().map_err(|error| {
        Error::input(format!(
            "source {} metadata cannot be read: {error}",
            relative_path.as_str()
        ))
    })?;
    if !metadata.is_file() {
        return Err(Error::input(format!(
            "source {} is not a regular file",
            relative_path.as_str()
        )));
    }
    Ok(file)
}

fn verify_declared_include_graph(manifest: &InputManifest) -> Result<()> {
    let entries = manifest
        .sources()
        .iter()
        .map(|source| (source.relative_path().as_str(), source))
        .collect::<BTreeMap<_, _>>();
    let mut visited = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    for path in entries.keys().copied() {
        visit_include_graph(path, &entries, &mut visited, &mut visiting)?;
    }
    Ok(())
}

fn visit_include_graph<'a>(
    path: &'a str,
    entries: &BTreeMap<&'a str, &'a SourceEntry>,
    visited: &mut BTreeSet<&'a str>,
    visiting: &mut BTreeSet<&'a str>,
) -> Result<()> {
    if visited.contains(path) {
        return Ok(());
    }
    if !visiting.insert(path) {
        return Err(Error::input(format!(
            "declared include graph has a cycle at {path}"
        )));
    }
    let source = entries
        .get(path)
        .expect("manifest source paths were validated before include traversal");
    for dependency in source.include_dependencies() {
        visit_include_graph(dependency.as_str(), entries, visited, visiting)?;
    }
    visiting.remove(path);
    visited.insert(path);
    Ok(())
}

fn verify_source_includes(
    manifest: &InputManifest,
    source_bytes: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let declared = manifest
        .sources()
        .iter()
        .map(|source| source.relative_path().as_str())
        .collect::<BTreeSet<_>>();
    for source in manifest.sources() {
        let bytes = source_bytes
            .get(source.relative_path().as_str())
            .expect("verified source bytes retain every manifest source");
        let observed = inspect_include_references(
            source.relative_path(),
            bytes,
            &declared,
            manifest.tt_section(),
        )?;
        let expected = source
            .include_dependencies()
            .iter()
            .map(|dependency| dependency.as_str().to_owned())
            .collect::<BTreeSet<_>>();
        if observed != expected {
            return Err(Error::input(format!(
                "source {} include closure differs from its reviewed declaration",
                source.relative_path().as_str()
            )));
        }
    }
    Ok(())
}

fn verify_include_recipe_sources(
    manifest: &InputManifest,
    source_bytes: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    for entry in manifest.include_recipe() {
        if !source_bytes.contains_key(entry.relative_path().as_str()) {
            return Err(Error::input(
                "include_recipe source is absent from the verified snapshot",
            ));
        }
    }
    Ok(())
}

fn inspect_include_references(
    source_relative: &RelativePath,
    bytes: &[u8],
    declared: &BTreeSet<&str>,
    tt_section: &str,
) -> Result<BTreeSet<String>> {
    let text = source_text(source_relative, bytes)?;
    let mut includes = BTreeSet::new();
    for (line_number, line) in logical_lines(source_relative, text)? {
        let tokens = spice_tokens(source_relative, line_number, &line)?;
        let Some(directive) = tokens.first() else {
            continue;
        };
        if directive.eq_ignore_ascii_case(".control") || directive.eq_ignore_ascii_case(".endc") {
            return Err(Error::input(format!(
                "source {} contains an executable control block at line {line_number}",
                source_relative.as_str()
            )));
        }
        let raw_target = if directive.eq_ignore_ascii_case(".include") {
            if tokens.len() != 2 {
                return Err(Error::input(format!(
                    "source {} has unsupported .include syntax at line {line_number}",
                    source_relative.as_str()
                )));
            }
            Some(tokens[1].as_str())
        } else if directive.eq_ignore_ascii_case(".lib") {
            if tokens.len() == 2 && tokens[1] == tt_section {
                None
            } else if tokens.len() == 3 && tokens[2] == tt_section {
                Some(tokens[1].as_str())
            } else {
                return Err(Error::input(format!(
                    "source {} has unsupported .lib syntax at line {line_number}",
                    source_relative.as_str()
                )));
            }
        } else if directive.eq_ignore_ascii_case(".inc")
            || directive.eq_ignore_ascii_case(".incpslt")
        {
            return Err(Error::input(format!(
                "source {} has unsupported include alias {} at line {line_number}",
                source_relative.as_str(),
                directive
            )));
        } else {
            None
        };
        let Some(raw_target) = raw_target else {
            continue;
        };
        let target = resolve_raw_include(source_relative, raw_target)?;
        if !declared.contains(target.as_str()) {
            return Err(Error::input(format!(
                "source {} includes undeclared target {} at line {line_number}",
                source_relative.as_str(),
                target.as_str()
            )));
        }
        includes.insert(target.as_str().to_owned());
    }
    Ok(includes)
}

fn source_text<'a>(source_relative: &RelativePath, bytes: &'a [u8]) -> Result<&'a str> {
    std::str::from_utf8(bytes).map_err(|error| {
        Error::input(format!(
            "source {} is not UTF-8 text: {error}",
            source_relative.as_str()
        ))
    })
}

fn logical_lines(source_relative: &RelativePath, text: &str) -> Result<Vec<(usize, String)>> {
    let mut lines = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (index, raw_line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim_end_matches('\r');
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix('+') {
            let Some((_, logical)) = current.as_mut() else {
                return Err(Error::input(format!(
                    "source {} has a continuation without a prior line at {line_number}",
                    source_relative.as_str()
                )));
            };
            logical.push(' ');
            logical.push_str(rest.trim());
            continue;
        }
        if let Some(previous) = current.take() {
            lines.push(previous);
        }
        current = Some((line_number, line.to_owned()));
    }
    if let Some(previous) = current {
        lines.push(previous);
    }
    Ok(lines)
}

fn spice_tokens(
    source_relative: &RelativePath,
    line_number: usize,
    line: &str,
) -> Result<Vec<String>> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('*') || trimmed.starts_with(';') {
        return Ok(Vec::new());
    }
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    for character in trimmed.chars() {
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            } else {
                token.push(character);
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            ';' => break,
            character if character.is_whitespace() => {
                if !token.is_empty() {
                    tokens.push(std::mem::take(&mut token));
                }
            }
            _ => token.push(character),
        }
    }
    if quote.is_some() {
        return Err(Error::input(format!(
            "source {} has an unterminated quoted token at line {line_number}",
            source_relative.as_str()
        )));
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    Ok(tokens)
}

fn resolve_raw_include(source_relative: &RelativePath, raw_target: &str) -> Result<RelativePath> {
    if raw_target.is_empty() || raw_target.bytes().any(|byte| byte.is_ascii_control()) {
        return Err(Error::input(
            "source include target is empty or has control bytes",
        ));
    }
    let target = Path::new(raw_target);
    if target.is_absolute() {
        return Err(Error::input("source include target must be relative"));
    }
    let mut normalized = source_relative
        .as_path()
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .filter_map(|component| match component {
            Component::Normal(segment) => Some(segment.to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>();
    for component in target.components() {
        match component {
            Component::Normal(segment) => normalized.push(segment.to_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                if normalized.pop().is_none() {
                    return Err(Error::input(
                        "source include target escapes the input snapshot root",
                    ));
                }
            }
            Component::Prefix(_) | Component::RootDir => {
                return Err(Error::input("source include target must be relative"));
            }
        }
    }
    let value = normalized
        .iter()
        .map(|segment| segment.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    RelativePath::try_new(value, "resolved source include target")
}

fn verify_metadata_coordinates(
    manifest: &InputManifest,
    source_bytes: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    for cell in manifest.cells() {
        for coordinate in cell.metadata_coordinates().sources() {
            let bytes = source_bytes
                .get(coordinate.relative_path().as_str())
                .expect("parse validation proves metadata coordinate sources are declared");
            verify_coordinate_bounds(
                coordinate.relative_path(),
                coordinate.line(),
                coordinate.column(),
                bytes,
            )?;
        }
    }
    Ok(())
}

fn verify_coordinate_bounds(
    source_relative: &RelativePath,
    line: u32,
    column: u32,
    bytes: &[u8],
) -> Result<()> {
    let text = source_text(source_relative, bytes)?;
    let source_line = text.lines().nth((line - 1) as usize).ok_or_else(|| {
        Error::input(format!(
            "metadata coordinate {}:{} is beyond source {}",
            line,
            column,
            source_relative.as_str()
        ))
    })?;
    if source_line.is_empty() || column as usize > source_line.chars().count() {
        return Err(Error::input(format!(
            "metadata coordinate {}:{} is beyond source {}",
            line,
            column,
            source_relative.as_str()
        )));
    }
    Ok(())
}

fn verify_declared_subcircuits(
    manifest: &InputManifest,
    source_bytes: &BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    let mut headers_by_source = BTreeMap::<String, BTreeMap<String, Vec<String>>>::new();
    for cell in manifest.cells() {
        let source = cell
            .metadata_coordinates()
            .subcircuit()
            .relative_path()
            .as_str();
        if !headers_by_source.contains_key(source) {
            let bytes = source_bytes
                .get(source)
                .expect("parse validation proves subcircuit coordinates are declared");
            headers_by_source.insert(source.to_owned(), parse_subcircuit_headers(source, bytes)?);
        }
        let headers = headers_by_source
            .get(source)
            .expect("header parse result was inserted for its source");
        let ports = headers.get(cell.subcircuit()).ok_or_else(|| {
            Error::input(format!(
                "source {} has no declared subcircuit {}",
                source,
                cell.subcircuit()
            ))
        })?;
        if ports.as_slice() != cell.port_order() {
            return Err(Error::input(format!(
                "source {} subcircuit {} ports do not match the pinned manifest order",
                source,
                cell.subcircuit()
            )));
        }
    }
    Ok(())
}

fn parse_subcircuit_headers(
    source_name: &str,
    bytes: &[u8],
) -> Result<BTreeMap<String, Vec<String>>> {
    let source_relative = RelativePath::try_new(source_name.to_owned(), "subcircuit source")?;
    let text = source_text(&source_relative, bytes)?;
    let mut headers = BTreeMap::new();
    for (line_number, line) in logical_lines(&source_relative, text)? {
        let tokens = spice_tokens(&source_relative, line_number, &line)?;
        if !tokens
            .first()
            .is_some_and(|directive| directive.eq_ignore_ascii_case(".subckt"))
        {
            continue;
        }
        if tokens.len() < 3 {
            return Err(Error::input(format!(
                "source {source_name} has malformed .subckt syntax at line {line_number}"
            )));
        }
        let name = tokens[1].clone();
        let ports = tokens[2..]
            .iter()
            .take_while(|token| {
                !token.eq_ignore_ascii_case("params:")
                    && !token.to_ascii_lowercase().starts_with("params:")
                    && !token.contains('=')
            })
            .cloned()
            .collect::<Vec<_>>();
        if ports.is_empty() || headers.insert(name.clone(), ports).is_some() {
            return Err(Error::input(format!(
                "source {source_name} has duplicate or malformed .subckt {name}"
            )));
        }
    }
    Ok(headers)
}

fn create_snapshot(manifest: &InputManifest, root: &Path) -> Result<InputSnapshot> {
    ensure_input_root(root)?;
    if manifest.sources().iter().any(|source| {
        source
            .relative_path()
            .as_path()
            .components()
            .next()
            .is_some_and(|component| component.as_os_str() == SNAPSHOT_DIRECTORY)
    }) {
        return Err(Error::input(
            "source manifest may not use the private snapshot directory name",
        ));
    }
    let snapshot_root = create_private_snapshot_root(root)?;
    let result = (|| {
        let mut verifier = FilesystemInputVerifier;
        for source in manifest.sources() {
            let bytes = verifier.read_regular_file(root, source.relative_path())?;
            verify_source_hash(source, &bytes)?;
            copy_snapshot_file(&snapshot_root, source.relative_path(), &bytes)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        remove_private_snapshot(&snapshot_root);
        return Err(error);
    }
    Ok(InputSnapshot::created(snapshot_root))
}

fn create_private_snapshot_root(root: &Path) -> Result<PathBuf> {
    let parent = root.join(SNAPSHOT_DIRECTORY);
    match fs::symlink_metadata(&parent) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
                return Err(Error::input(
                    "private input snapshot parent is not a non-symlink directory",
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&parent).map_err(|error| {
                Error::input(format!("cannot create private snapshot parent: {error}"))
            })?;
        }
        Err(error) => {
            return Err(Error::input(format!(
                "cannot inspect private snapshot parent: {error}"
            )));
        }
    }
    set_private_directory_permissions(&parent)?;
    for _ in 0..64 {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            "snapshot-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => {
                set_private_directory_permissions(&candidate)?;
                return Ok(candidate);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(Error::input(format!(
                    "cannot create private input snapshot: {error}"
                )));
            }
        }
    }
    Err(Error::input(
        "could not allocate a unique private input snapshot directory",
    ))
}

fn copy_snapshot_file(
    snapshot_root: &Path,
    relative_path: &RelativePath,
    bytes: &[u8],
) -> Result<()> {
    let destination = snapshot_root.join(relative_path.as_path());
    let parent = destination
        .parent()
        .expect("a validated relative source path has a snapshot parent");
    fs::create_dir_all(parent).map_err(|error| {
        Error::input(format!(
            "cannot create private source parent for {}: {error}",
            relative_path.as_str()
        ))
    })?;
    set_private_directory_permissions(parent)?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&destination)
        .map_err(|error| {
            Error::input(format!(
                "cannot create private source copy for {}: {error}",
                relative_path.as_str()
            ))
        })?;
    file.write_all(bytes).map_err(|error| {
        Error::input(format!(
            "cannot write private source copy for {}: {error}",
            relative_path.as_str()
        ))
    })?;
    file.sync_all().map_err(|error| {
        Error::input(format!(
            "cannot sync private source copy for {}: {error}",
            relative_path.as_str()
        ))
    })?;
    #[cfg(unix)]
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o600)).map_err(|error| {
        Error::input(format!(
            "cannot protect private source copy for {}: {error}",
            relative_path.as_str()
        ))
    })?;
    Ok(())
}

fn set_private_directory_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|error| {
        Error::input(format!(
            "cannot protect private input snapshot directory: {error}"
        ))
    })?;
    Ok(())
}

fn remove_private_snapshot(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn validate_manifest(
    dto: dto::InputManifestDto,
    original_bytes_sha256: Sha256,
) -> Result<InputManifest> {
    if !matches!(dto.format_version, 1 | 2) {
        return Err(Error::input(format!(
            "unsupported input manifest format_version {}",
            dto.format_version
        )));
    }
    let format_version = dto.format_version;
    let design_sha256 = Sha256::try_new(dto.design_sha256, "design_sha256")?;
    if design_sha256.as_str() != APPROVED_R2_DESIGN_SHA256 {
        return Err(Error::input(
            "design_sha256 does not match the approved R2 design",
        ));
    }
    let sources = validate_sources(dto.sources, format_version)?;
    let source_paths = sources
        .iter()
        .map(|source| source.relative_path().as_str())
        .collect::<BTreeSet<_>>();
    let tt_section = validate_tt_section(dto.tt_section)?;
    let include_recipe = validate_include_recipe(dto.include_recipe, &source_paths, &tt_section)?;
    let cells = validate_cells(dto.cells, &source_paths)?;
    let ngspice = validate_ngspice(dto.ngspice)?;
    let native_input_recipe =
        validate_native_input_recipe(dto.native_input_recipe, format_version)?;
    let adapter_required = dto.adapter_required;
    let approved_adapter_sha256 =
        validate_approved_adapter(adapter_required, dto.approved_adapter_sha256)?;
    let calibration_grid = validate_calibration_grid(dto.calibration_grid, &original_bytes_sha256)?;
    let phase_limits = PhaseLimits::new(dto.phase_limits, calibration_grid)?;
    let events = validate_events(dto.events)?;
    let preparation_policy = PreparationPolicy::new(dto.preparation_policy)?;

    if format_version == 2 {
        validate_r2_native_recipe(
            &sources,
            &include_recipe,
            &tt_section,
            &ngspice,
            adapter_required,
            native_input_recipe
                .as_ref()
                .expect("R2 recipe was required above"),
        )?;
    }

    Ok(InputManifest::new(
        format_version,
        original_bytes_sha256,
        design_sha256,
        sources,
        include_recipe,
        tt_section,
        native_input_recipe,
        cells,
        ngspice,
        adapter_required,
        approved_adapter_sha256,
        phase_limits,
        events,
        preparation_policy,
    )
    .with_calibration_grid(calibration_grid))
}

/// Each finer calibration grid belongs only to its exact manifest bytes; every
/// other manifest, including the attempt-37 manifest, keeps the 3 x 3 grid.
fn validate_calibration_grid(
    value: Option<String>,
    original_bytes_sha256: &Sha256,
) -> Result<CalibrationGrid> {
    let sha256 = original_bytes_sha256.as_str();
    let fine_manifest = sha256 == super::process::CALIBRATION_FINE_GRID_R2_INPUT_SHA256;
    let uneven_manifest = sha256 == super::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256;
    let refined_manifest = sha256 == super::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256;
    match (
        value.as_deref(),
        fine_manifest,
        uneven_manifest,
        refined_manifest,
    ) {
        (None, false, false, false) => Ok(CalibrationGrid::Legacy3x3),
        (Some(FINE_CALIBRATION_GRID), true, false, false) => Ok(CalibrationGrid::UniformSixths7x7),
        (Some(UNEVEN_CALIBRATION_GRID), false, true, false) => Ok(CalibrationGrid::UnevenFactorTwo),
        (Some(REFINED_CALIBRATION_GRID), false, false, true) => Ok(CalibrationGrid::UnevenRefined),
        _ => Err(Error::input(
            "calibration_grid requires its exact reviewed input manifest",
        )),
    }
}

const FINE_CALIBRATION_GRID: &str = "uniform_sixths_7x7";
const UNEVEN_CALIBRATION_GRID: &str = "uneven_factor_two_v1";
const REFINED_CALIBRATION_GRID: &str = "uneven_refined_v1";

fn validate_approved_adapter(
    adapter_required: bool,
    value: dto::AdapterSha256Dto,
) -> Result<ApprovedAdapterSha256> {
    match (adapter_required, value.availability, value.sha256) {
        (false, dto::AdapterSha256Availability::Unavailable, None) => {
            Ok(ApprovedAdapterSha256::Unavailable)
        }
        (true, dto::AdapterSha256Availability::Available, Some(sha256)) => Ok(
            ApprovedAdapterSha256::Available(Sha256::try_new(sha256, "approved_adapter_sha256")?),
        ),
        (false, dto::AdapterSha256Availability::Unavailable, Some(_)) => Err(Error::input(
            "adapter_required=false requires approved_adapter_sha256 to omit sha256",
        )),
        (false, dto::AdapterSha256Availability::Available, _) => Err(Error::input(
            "adapter_required=false requires approved_adapter_sha256 to be unavailable",
        )),
        (true, dto::AdapterSha256Availability::Available, None) => Err(Error::input(
            "adapter_required=true requires an available approved_adapter_sha256 sha256",
        )),
        (true, dto::AdapterSha256Availability::Unavailable, _) => Err(Error::input(
            "adapter_required=true requires an available approved_adapter_sha256",
        )),
    }
}

fn validate_sources(
    entries: Vec<dto::SourceEntryDto>,
    format_version: u32,
) -> Result<Vec<SourceEntry>> {
    if entries.is_empty() || entries.len() > MAX_SOURCES {
        return Err(Error::input("sources are empty or exceed the input bound"));
    }
    let mut paths = BTreeSet::new();
    let mut parsed = Vec::with_capacity(entries.len());
    let mut assumption_count = 0_usize;
    for entry in entries {
        let dto::SourceEntryDto {
            relative_path,
            sha256,
            upstream_url,
            upstream_commit,
            license,
            license_assumption,
            include_dependencies,
        } = entry;
        let relative_path = RelativePath::try_new(relative_path, "source relative_path")?;
        if !paths.insert(relative_path.as_str().to_owned()) {
            return Err(Error::input("sources repeat a relative_path"));
        }
        if include_dependencies.len() > MAX_INCLUDE_DEPENDENCIES {
            return Err(Error::input(
                "source include_dependencies exceed the input bound",
            ));
        }
        let mut dependencies = Vec::with_capacity(include_dependencies.len());
        let mut seen_dependencies = BTreeSet::new();
        for dependency in include_dependencies {
            let dependency = RelativePath::try_new(dependency, "source include_dependencies")?;
            if !seen_dependencies.insert(dependency.as_str().to_owned()) {
                return Err(Error::input("source include_dependencies repeat a path"));
            }
            dependencies.push(dependency);
        }
        let sha256 = Sha256::try_new(sha256, "source sha256")?;
        let license_assumption = license_assumption
            .map(|assumption| {
                assumption_count = assumption_count.checked_add(1).ok_or_else(|| {
                    Error::input("license_assumption count overflows the input bound")
                })?;
                LicenseAssumption::new(
                    assumption.spdx_assumed,
                    assumption.basis,
                    assumption.display,
                    assumption.authorized_on,
                    assumption.scope,
                    assumption.upstream_redirect_comment_url,
                    assumption.upstream_issue_url,
                    assumption.upstream_issue_status_at_review,
                    Sha256::try_new(
                        assumption.current_upstream_lib_sha256,
                        "license_assumption.current_upstream_lib_sha256",
                    )?,
                    assumption.exact_blob_matches_current_upstream,
                    assumption.contradictory_upstream_response_action,
                )
            })
            .transpose()?;
        parsed.push(SourceEntry::new(
            relative_path,
            sha256,
            upstream_url,
            upstream_commit,
            license,
            license_assumption,
            dependencies,
        )?);
    }
    match format_version {
        1 if assumption_count == 0 => {}
        1 => {
            return Err(Error::input(
                "historical input manifest R1 must not contain a license_assumption",
            ));
        }
        2 if assumption_count == 1 => {}
        2 => {
            return Err(Error::input(
                "input manifest R2 requires exactly one license_assumption",
            ));
        }
        _ => unreachable!("format_version was checked before source validation"),
    }
    let available = parsed
        .iter()
        .map(|source| source.relative_path().as_str())
        .collect::<BTreeSet<_>>();
    for source in &parsed {
        for dependency in source.include_dependencies() {
            if !available.contains(dependency.as_str()) {
                return Err(Error::input(format!(
                    "source {} declares missing include {}",
                    source.relative_path().as_str(),
                    dependency.as_str()
                )));
            }
        }
    }
    Ok(parsed)
}

fn validate_native_input_recipe(
    recipe: Option<dto::NativeInputRecipeDto>,
    format_version: u32,
) -> Result<Option<NativeInputRecipe>> {
    match (format_version, recipe) {
        (1, None) => Ok(None),
        (1, Some(_)) => Err(Error::input(
            "historical input manifest R1 must not contain a native_input_recipe",
        )),
        (2, Some(recipe)) => Ok(Some(NativeInputRecipe::new(
            RelativePath::try_new(
                recipe.staged_source_root,
                "native_input_recipe.staged_source_root",
            )?,
            recipe.scale_option,
            recipe.compatibility.command_line_key,
            recipe.compatibility.command_line_value,
            recipe.model_selection.kind,
            recipe.model_selection.process,
            recipe.model_selection.id,
            recipe.liberty_corner,
            recipe.adapter_required,
        )?)),
        (2, None) => Err(Error::input(
            "input manifest R2 requires a native_input_recipe",
        )),
        _ => unreachable!("format_version was checked before recipe validation"),
    }
}

fn validate_r2_native_recipe(
    sources: &[SourceEntry],
    include_recipe: &[IncludeRecipeEntry],
    tt_section: &str,
    ngspice: &Ngspice,
    adapter_required: bool,
    recipe: &NativeInputRecipe,
) -> Result<()> {
    if sources.len() != R2_SOURCE_IDENTITIES.len() {
        return Err(Error::input(
            "input manifest R2 must contain the exact twelve reviewed sources",
        ));
    }
    for (source, (path, sha256, commit)) in sources.iter().zip(R2_SOURCE_IDENTITIES) {
        if source.relative_path().as_str() != path
            || source.sha256().as_str() != sha256
            || source.upstream_commit() != commit
        {
            return Err(Error::input(
                "input manifest R2 source path, hash, commit, or order differs from the reviewed snapshot",
            ));
        }
    }

    let liberty = sources
        .iter()
        .find(|source| source.relative_path().as_str() == R2_ORFS_LIBERTY_PATH)
        .expect("the exact R2 source list includes the ORFS Liberty source");
    if liberty.license() != "unresolved" {
        return Err(Error::input(
            "input manifest R2 Liberty source must retain license=unresolved beside its assumption",
        ));
    }
    let assumption = liberty.license_assumption().ok_or_else(|| {
        Error::input("input manifest R2 Liberty source is missing its license_assumption")
    })?;
    if assumption.spdx_assumed() != "Apache-2.0"
        || assumption.basis()
            != LicenseAssumptionBasis::UserAssumedWithUpstreamGeneralStatementExactBlobUnconfirmed
        || assumption.display() != R2_DISPLAY_LICENSE_ASSUMPTION
        || assumption.authorized_on() != "2026-08-29"
        || assumption.scope() != LicenseAssumptionScope::FiveCellCurrentValidationOnly
        || assumption.upstream_redirect_comment_url() != R2_UPSTREAM_REDIRECT_COMMENT_URL
        || assumption.upstream_issue_url() != R2_UPSTREAM_ISSUE_URL
        || assumption.upstream_issue_status_at_review() != UpstreamIssueStatus::OpenNoReply
        || assumption.current_upstream_lib_sha256().as_str() != R2_CURRENT_UPSTREAM_LIB_SHA256
        || assumption.exact_blob_matches_current_upstream()
        || assumption.contradictory_upstream_response_action()
            != ContradictoryUpstreamResponseAction::BlockFutureNativeWork
    {
        return Err(Error::input(
            "input manifest R2 license_assumption differs from the exact approved user disposition",
        ));
    }
    if sources
        .iter()
        .filter(|source| source.license_assumption().is_some())
        .count()
        != 1
    {
        return Err(Error::input(
            "input manifest R2 license_assumption must be attached only to the pinned ORFS Liberty source",
        ));
    }

    if include_recipe.len() != R2_INCLUDE_ORDER.len() {
        return Err(Error::input(
            "input manifest R2 must contain the exact nine-entry include recipe",
        ));
    }
    for (entry, path) in include_recipe.iter().zip(R2_INCLUDE_ORDER) {
        if entry.relative_path().as_str() != path
            || entry.directive() != IncludeKind::Include
            || entry.section().is_some()
        {
            return Err(Error::input(
                "input manifest R2 include recipe differs from the reviewed direct TT order",
            ));
        }
    }
    if tt_section != "tt_025C_1v80"
        || recipe.staged_source_root().as_str() != "sources"
        || recipe.scale_option() != "scale=1.0u"
        || recipe.compatibility_command_line_key() != "ngbehavior"
        || recipe.compatibility_command_line_value() != "hsa"
        || recipe.model_selection_kind() != NativeModelSelectionKind::DirectTtCornerSources
        || recipe.model_selection_process() != Process::Typical
        || recipe.model_selection_id() != "direct_tt_nfet_01v8_pfet_01v8_hvt"
        || recipe.liberty_corner() != "tt_025C_1v80"
        || recipe.adapter_required()
        || adapter_required
    {
        return Err(Error::input(
            "input manifest R2 native_input_recipe differs from the exact approved direct recipe",
        ));
    }
    if ngspice.compatibility_settings().len() != 1
        || ngspice.compatibility_settings()[0].key() != "ngbehavior"
        || ngspice.compatibility_settings()[0].value() != "hsa"
    {
        return Err(Error::input(
            "input manifest R2 must bind the single ngbehavior=hsa compatibility setting",
        ));
    }
    if ngspice.executable_sha256().as_str() != R2_NGSPICE_EXECUTABLE_SHA256
        || ngspice.version() != R2_NGSPICE_VERSION
        || ngspice.build() != R2_NGSPICE_BUILD
    {
        return Err(Error::input(
            "input manifest R2 ngspice executable SHA-256, version, or build differs from the reviewed identity",
        ));
    }
    Ok(())
}

fn validate_tt_section(value: String) -> Result<String> {
    let mut bytes = value.bytes();
    if value.len() > 80
        || !matches!(bytes.next(), Some(byte) if byte.is_ascii_alphabetic())
        || !bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(Error::input(
            "tt_section must begin with an ASCII letter and use only portable ASCII letters, digits, underscores, or hyphens",
        ));
    }
    Ok(value)
}

fn validate_include_recipe(
    entries: Vec<dto::IncludeRecipeDto>,
    source_paths: &BTreeSet<&str>,
    tt_section: &str,
) -> Result<Vec<IncludeRecipeEntry>> {
    if entries.is_empty() || entries.len() > MAX_INCLUDE_RECIPE {
        return Err(Error::input(
            "include_recipe is empty or exceeds the input bound",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut recipe = Vec::with_capacity(entries.len());
    for entry in entries {
        let relative_path =
            RelativePath::try_new(entry.relative_path, "include_recipe relative_path")?;
        if !source_paths.contains(relative_path.as_str()) {
            return Err(Error::input(
                "include_recipe references an undeclared source",
            ));
        }
        if !seen.insert(relative_path.as_str().to_owned()) {
            return Err(Error::input("include_recipe repeats a source"));
        }
        recipe.push(IncludeRecipeEntry::new(
            relative_path,
            entry.directive,
            entry.section,
            tt_section,
        )?);
    }
    Ok(recipe)
}

fn validate_cells(
    entries: Vec<dto::CellMetadataDto>,
    source_paths: &BTreeSet<&str>,
) -> Result<Vec<CellMetadata>> {
    if entries.len() != MAX_CELLS {
        return Err(Error::input(
            "cells must list exactly the five declared cell variants",
        ));
    }
    let mut seen = BTreeSet::new();
    let mut cells = Vec::with_capacity(entries.len());
    for entry in entries {
        if !seen.insert(entry.cell) {
            return Err(Error::input("cells repeat a cell variant"));
        }
        let metadata_coordinates = MetadataCoordinates::new(entry.metadata_coordinates)?;
        if metadata_coordinates
            .sources()
            .into_iter()
            .any(|coordinate| !source_paths.contains(coordinate.relative_path().as_str()))
        {
            return Err(Error::input(
                "cell metadata coordinates reference an undeclared source",
            ));
        }
        cells.push(CellMetadata::new(
            entry.cell,
            entry.subcircuit,
            entry.port_order,
            entry.function,
            metadata_coordinates,
            entry.supply_v,
            entry.temperature_c,
            entry.process,
            Units::new(entry.units)?,
            SlewThresholds::new(entry.rise_slew_thresholds, "rise_slew_thresholds")?,
            SlewThresholds::new(entry.fall_slew_thresholds, "fall_slew_thresholds")?,
            SlewRange::new(entry.legal_slew)?,
            LoadRange::new(entry.legal_load)?,
        )?);
    }
    let expected = super::types::Cell::ALL.into_iter().collect::<BTreeSet<_>>();
    if seen != expected {
        return Err(Error::input("cells do not have exact five-cell membership"));
    }
    Ok(cells)
}

fn validate_ngspice(dto: dto::NgspiceDto) -> Result<Ngspice> {
    if dto.compatibility_settings.len() > MAX_COMPATIBILITY_SETTINGS {
        return Err(Error::input(
            "ngspice compatibility_settings exceed the input bound",
        ));
    }
    let settings = dto
        .compatibility_settings
        .into_iter()
        .map(|setting| CompatibilitySetting::new(setting.key, setting.value))
        .collect::<Result<Vec<_>>>()?;
    Ngspice::new(
        Sha256::try_new(dto.executable_sha256, "ngspice executable_sha256")?,
        dto.version,
        dto.build,
        settings,
    )
}

fn validate_events(entries: Vec<dto::EventDto>) -> Result<Vec<Event>> {
    if entries.len() != MAX_EVENTS {
        return Err(Error::input("events must list exactly 84 records"));
    }
    let mut seen = BTreeSet::new();
    let mut events = Vec::with_capacity(entries.len());
    for entry in entries {
        let id = EventId::try_new(entry.id)?;
        if !seen.insert(id) {
            return Err(Error::input("events repeat an id"));
        }
        let before = entry
            .before
            .into_iter()
            .map(|state| (state.pin, state.bit))
            .collect();
        events.push(Event::new(
            id,
            entry.cell,
            entry.changed,
            entry.edge,
            before,
            entry.q_before,
        )?);
    }
    if seen.len() != MAX_EVENTS {
        return Err(Error::input("events do not cover every event id"));
    }
    let canonical = events::catalogue();
    if events != canonical {
        let mismatch = events
            .iter()
            .zip(canonical.iter())
            .position(|(actual, expected)| actual != expected)
            .unwrap_or(events.len());
        return Err(Error::input(format!(
            "events do not match the canonical catalogue at index {mismatch}"
        )));
    }
    Ok(events)
}

#[cfg(test)]
pub(crate) fn test_manifest_for_events() -> InputManifest {
    parse_inputs(&tests::valid_manifest_bytes_for_test())
        .expect("canonical synthetic manifest must parse")
}

/// Synthetic-only axes used by the Task 7 affine interpolation table.  The
/// manifest otherwise remains the canonical 84-event test manifest, so the
/// model boundary still has to validate its complete inventory.
#[cfg(test)]
pub(crate) fn test_manifest_for_model_axes() -> InputManifest {
    test_manifest_for_model_axis_range(1.0, 3.0)
}

/// Synthetic manifest with one shared slew and load range for every cell.
#[cfg(test)]
pub(crate) fn test_manifest_for_model_axis_range(minimum: f64, maximum: f64) -> InputManifest {
    let mut value: serde_json::Value =
        serde_json::from_slice(&tests::valid_manifest_bytes_for_test())
            .expect("canonical synthetic manifest is JSON");
    for cell in value["cells"]
        .as_array_mut()
        .expect("canonical synthetic manifest has cells")
    {
        cell["legal_slew"]["minimum_s"] = serde_json::json!(minimum);
        cell["legal_slew"]["maximum_s"] = serde_json::json!(maximum);
        cell["legal_load"]["minimum_f"] = serde_json::json!(minimum);
        cell["legal_load"]["maximum_f"] = serde_json::json!(maximum);
    }
    parse_inputs(&serde_json::to_vec(&value).expect("modified synthetic manifest serializes"))
        .expect("synthetic interpolation-axis manifest must parse")
}

#[cfg(test)]
#[path = "inputs_tests.rs"]
mod tests;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct CalibrationExecutionDto {
    workers: u8,
    numerical_failures: String,
    #[serde(default)]
    identical_deck_reuse: Option<String>,
}
