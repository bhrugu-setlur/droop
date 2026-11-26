//! The trusted local operator deposits actual app-authenticated review/consent
//! exports only after the real decisions. The CLI cannot choose this store or
//! supply its expected record hashes. Ownership protects other-user writes;
//! this is not cryptographic protection against the account's trusted operator.

use super::contract::{digest, Contract};
use crate::cell_current::{evidence::ReadAnchor, types::Sha256, Error, Result};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

const CAP: usize = 128 * 1024;
pub(super) const APPROVAL_REQUEST_MARKER: &str = "Final held-out acceptance approval request";

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    record: Record,
    report: Record,
    app_export: Record,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    format: String,
    contract_sha256: String,
    code_review: Review,
    contract_review: Review,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval_request_export: Option<Record>,
    user_approval_export: Record,
    approval_context_export: Record,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restart_request_export: Option<Record>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeReview {
    format: String,
    verdict: String,
    implementation_commit: String,
    build_inputs_sha256: String,
    report_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractReview {
    format: String,
    verdict: String,
    contract_sha256: String,
    report_sha256: String,
}

/// No public constructor, deserializer, caller-provided trust path or boolean.
/// A complete verified grant is required before native attempt admission.
pub(super) struct Authorization {
    store: Store,
    contract: Sha256,
    pub code_review: Sha256,
    pub contract_review: Sha256,
    pub user_approval: Sha256,
    records: BTreeMap<String, Vec<u8>>,
    infrastructure_recovery: bool,
    outer_twelfths: bool,
    uneven: Option<&'static super::contract::UnevenRoute>,
}

struct Store {
    root: PathBuf,
    anchor: ReadAnchor,
    identity: (u64, u64),
    directory: std::fs::File,
}

impl Store {
    fn open(root: &Path) -> Result<Self> {
        let anchor = ReadAnchor::open(root)?;
        let identity = anchor.directory_identity()?;
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC);
        }
        let directory = options
            .open(root)
            .map_err(|_| Error::approval("could not retain the trusted authority directory"))?;
        let store = Self {
            root: root.to_owned(),
            anchor,
            identity,
            directory,
        };
        store.verify_root()?;
        Ok(store)
    }

    #[cfg(unix)]
    fn verify_root(&self) -> Result<()> {
        use std::os::unix::fs::MetadataExt;
        let st = std::fs::symlink_metadata(&self.root)
            .map_err(|_| Error::approval("trusted acceptance authority store is unavailable"))?;
        // SAFETY: getuid/geteuid have no pointer arguments or mutable buffers.
        let uid = unsafe { libc::getuid() };
        let held = self
            .directory
            .metadata()
            .map_err(|_| Error::approval("could not stat retained authority directory"))?;
        if unsafe { libc::geteuid() } != uid
            || !st.is_dir()
            || st.uid() != uid
            || st.mode() & 0o7777 != 0o700
            || (st.dev(), st.ino()) != self.identity
            || self.anchor.directory_identity()? != self.identity
            || (held.dev(), held.ino()) != self.identity
        {
            return Err(Error::approval(
                "trusted acceptance authority directory changed or is not private",
            ));
        }
        Ok(())
    }

    #[cfg(not(unix))]
    fn verify_root(&self) -> Result<()> {
        Err(Error::approval(
            "trusted acceptance authority is unsupported on this platform",
        ))
    }

    fn read(&self, name: &str) -> Result<Vec<u8>> {
        self.verify_root()?;
        if name.contains('/') || name.contains('\\') || name == "." || name == ".." {
            return Err(Error::approval("invalid trusted acceptance record name"));
        }
        #[cfg(unix)]
        let before = {
            use std::os::unix::fs::MetadataExt;
            let st = std::fs::symlink_metadata(self.root.join(name))
                .map_err(|_| Error::approval("trusted acceptance record is missing"))?;
            // SAFETY: getuid has no arguments.
            if !st.is_file()
                || st.nlink() != 1
                || st.uid() != unsafe { libc::getuid() }
                || st.mode() & 0o7777 != 0o600
            {
                return Err(Error::approval(
                    "trusted acceptance record is not a private owned regular file",
                ));
            }
            (
                st.dev(),
                st.ino(),
                st.len(),
                st.mtime(),
                st.mtime_nsec(),
                st.ctime(),
                st.ctime_nsec(),
            )
        };
        let bytes = self.anchor.read(Path::new(name), CAP)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let st = std::fs::symlink_metadata(self.root.join(name))
                .map_err(|_| Error::approval("trusted record changed during read"))?;
            if !st.is_file()
                || st.nlink() != 1
                || st.uid() != unsafe { libc::getuid() }
                || st.mode() & 0o7777 != 0o600
                || (
                    st.dev(),
                    st.ino(),
                    st.len(),
                    st.mtime(),
                    st.mtime_nsec(),
                    st.ctime(),
                    st.ctime_nsec(),
                ) != before
            {
                return Err(Error::approval(
                    "trusted record permissions/ownership changed during read",
                ));
            }
        }
        self.verify_root()?;
        Ok(bytes)
    }

    #[cfg(unix)]
    fn mark_once(&self, name: &str, bytes: &[u8]) -> Result<()> {
        use std::{
            ffi::CString,
            io::Write,
            os::fd::{AsRawFd, FromRawFd},
        };
        self.verify_root()?;
        if name.contains('/') || name.contains('\\') || bytes.len() > 4096 {
            return Err(Error::approval("invalid single-use acceptance marker"));
        }
        let name =
            CString::new(name).map_err(|_| Error::approval("invalid single-use marker name"))?;
        // SAFETY: the retained descriptor, terminated component and mode are valid.
        let fd = unsafe {
            libc::openat(
                self.directory.as_raw_fd(),
                name.as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd < 0 {
            return Err(Error::approval("acceptance contract or held-out catalogue is already consumed, or cannot be exclusively reserved"));
        }
        // SAFETY: fd is the newly owned descriptor returned above.
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .and_then(|_| self.directory.sync_all())
            .map_err(|_| {
                Error::approval(
                    "single-use acceptance marker publication is incomplete; never retry blindly",
                )
            })?;
        self.verify_root()
    }

    /// Markers can exceed the 128-byte component limit of ordinary record
    /// reads, so they are opened directly under the retained directory.
    #[cfg(unix)]
    fn read_marker(&self, name: &str) -> Result<Vec<u8>> {
        use std::{
            ffi::CString,
            io::Read,
            os::fd::{AsRawFd, FromRawFd},
            os::unix::fs::MetadataExt,
        };
        self.verify_root()?;
        if name.contains('/') || name.contains('\\') || name.len() > 255 {
            return Err(Error::approval("invalid single-use acceptance marker"));
        }
        let name =
            CString::new(name).map_err(|_| Error::approval("invalid single-use marker name"))?;
        // SAFETY: the retained descriptor and terminated component are valid.
        let fd = unsafe {
            libc::openat(
                self.directory.as_raw_fd(),
                name.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(Error::approval("single-use acceptance marker is missing"));
        }
        // SAFETY: fd is the newly owned descriptor returned above.
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        let st = file
            .metadata()
            .map_err(|_| Error::approval("could not stat single-use acceptance marker"))?;
        // SAFETY: getuid has no arguments.
        if !st.is_file()
            || st.nlink() != 1
            || st.uid() != unsafe { libc::getuid() }
            || st.mode() & 0o7777 != 0o600
            || st.len() > 4096
        {
            return Err(Error::approval(
                "single-use acceptance marker is not a private owned regular file",
            ));
        }
        let mut bytes = Vec::new();
        file.by_ref()
            .take(4097)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::approval("could not read single-use acceptance marker"))?;
        if bytes.len() as u64 != st.len() {
            return Err(Error::approval("single-use acceptance marker changed"));
        }
        self.verify_root()?;
        Ok(bytes)
    }

    #[cfg(not(unix))]
    fn read_marker(&self, _: &str) -> Result<Vec<u8>> {
        Err(Error::approval(
            "single-use acceptance reservation requires Unix",
        ))
    }

    #[cfg(not(unix))]
    fn mark_once(&self, _: &str, _: &[u8]) -> Result<()> {
        Err(Error::approval(
            "single-use acceptance reservation requires Unix",
        ))
    }
}

fn json<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes)
        .map_err(|_| Error::approval("invalid closed acceptance authority record"))
}

fn retained(
    store: &Store,
    record: &Record,
    records: &mut BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>> {
    Sha256::try_new(record.sha256.clone(), "trusted record sha256")?;
    let name = format!("{}.json", record.sha256);
    let bytes = store.read(&name)?;
    if digest(&bytes).as_str() != record.sha256 {
        return Err(Error::approval("trusted acceptance record bytes changed"));
    }
    records.insert(name, bytes.clone());
    Ok(bytes)
}

fn app_export(bytes: &[u8], actor: &str) -> Result<Value> {
    let v: Value = json(bytes)?;
    let expected_type = if actor == "user" {
        "user_message"
    } else {
        "assistant_message"
    };
    let human_source = matches!(v["creationSource"].as_str(), Some("web" | "mobile"));
    if v["createdBy"] != actor
        || v["type"] != expected_type
        || v["visibility"] != "local"
        || (actor == "user" && !human_source)
        || (actor == "agent" && v["creationSource"] != "provider")
        || v["textTruncated"] != false
        || v["status"] != "completed"
        || v["text"].as_str().is_none_or(|s| s.is_empty())
        || v["itemId"].as_str().is_none_or(|s| s.is_empty())
        || v["sourceThreadId"].as_str().is_none_or(|s| s.is_empty())
        || v["position"].as_u64().is_none()
    {
        return Err(Error::approval(
            "acceptance decision lacks its actual local app-authenticated message export",
        ));
    }
    Ok(v)
}

impl Authorization {
    pub(super) fn load(contract: &Contract) -> Result<Self> {
        Self::load_store(contract, &registered_authority_root()?)
    }

    fn load_store(contract: &Contract, root: &Path) -> Result<Self> {
        let store = Store::open(root)?;
        let name = format!("{}.grant.json", contract.sha256().as_str());
        let grant_bytes = store.read(&name)?;
        let grant: Grant = json(&grant_bytes)?;
        if grant.format != "powerscope-operator-authenticated-acceptance-grant-v1"
            || grant.contract_sha256 != contract.sha256().as_str()
            || grant.code_review.record.sha256 != contract.fields().build.code_review_sha256
            || grant.restart_request_export.is_some() != contract.is_recovery()
        {
            return Err(Error::approval(
                "trusted acceptance grant does not bind the exact run",
            ));
        }
        let mut records = BTreeMap::from([(name, grant_bytes)]);
        let mut review_origins = Vec::new();
        for (review, code) in [(&grant.code_review, true), (&grant.contract_review, false)] {
            let record = retained(&store, &review.record, &mut records)?;
            let _report = retained(&store, &review.report, &mut records)?;
            let export = app_export(
                &retained(&store, &review.app_export, &mut records)?,
                "agent",
            )?;
            let text = export["text"].as_str().unwrap();
            if !text.contains(&review.record.sha256) || !text.contains(&review.report.sha256) {
                return Err(Error::approval(
                    "review export does not identify its actual retained review",
                ));
            }
            if code {
                let r: CodeReview = json(&record)?;
                if r.format != "powerscope-independent-acceptance-code-security-review-v1"
                    || r.verdict != "pass"
                    || r.implementation_commit != contract.fields().build.implementation_commit
                    || r.build_inputs_sha256 != contract.fields().build.build_inputs_sha256
                    || r.report_sha256 != review.report.sha256
                {
                    return Err(Error::approval(
                        "code/security review does not bind the checked build inputs",
                    ));
                }
            } else {
                let r: ContractReview = json(&record)?;
                if r.format != "powerscope-independent-acceptance-contract-review-v1"
                    || r.verdict != "pass"
                    || r.contract_sha256 != contract.sha256().as_str()
                    || r.report_sha256 != review.report.sha256
                    || !text.contains(contract.sha256().as_str())
                {
                    return Err(Error::approval(
                        "measurement checkpoint does not approve this exact contract",
                    ));
                }
            }
            review_origins.push(export["sourceThreadId"].clone());
        }
        let user = app_export(
            &retained(&store, &grant.user_approval_export, &mut records)?,
            "user",
        )?;
        let context: Value = json(&retained(
            &store,
            &grant.approval_context_export,
            &mut records,
        )?)?;
        let reply = user["text"].as_str().unwrap().trim().to_ascii_lowercase();
        // The outer-twelfths recovery binds the user's recovery decision in its
        // contract and still needs a fresh approval of the exact-run request.
        let outer_recovery = contract.is_recovery() && contract.is_outer_twelfths();
        let mut decision_position = None;
        if let Some(reference) = &grant.restart_request_export {
            let restart = app_export(&retained(&store, reference, &mut records)?, "user")?;
            let expected = if outer_recovery {
                super::recovery::OUTER_DECISION
            } else {
                "restart the test"
            };
            if restart["sourceThreadId"] != user["sourceThreadId"]
                || restart["position"].as_u64().unwrap() >= user["position"].as_u64().unwrap()
                || restart["text"]
                    .as_str()
                    .unwrap()
                    .trim()
                    .to_ascii_lowercase()
                    != expected
                || (outer_recovery
                    && contract
                        .fields()
                        .infrastructure_recovery_user_approval_sha256
                        .as_deref()
                        != Some(reference.sha256.as_str()))
            {
                return Err(Error::approval(
                    "infrastructure recovery requires the actual prior explicit restart request",
                ));
            }
            decision_position = restart["position"].as_u64();
        }
        if review_origins
            .iter()
            .any(|id| id == &user["sourceThreadId"])
            || context["tool"] != "t3_thread_read"
            || context["arguments"]["view"] != "messages"
            || context["arguments"]["threadId"] != user["sourceThreadId"]
        {
            return Err(Error::approval(
                "actual user approval lacks its independent review origins or original app query",
            ));
        }
        if contract.is_recovery() && !outer_recovery {
            // The user explicitly authorized this fixed recovery without another
            // prompt. Bind that actual directive in the reviewed new contract;
            // never rewrite it into an adjacent "yes" exchange.
            if grant.approval_request_export.is_some()
                || contract
                    .fields()
                    .infrastructure_recovery_user_approval_sha256
                    .as_deref()
                    != Some(grant.user_approval_export.sha256.as_str())
                || reply != super::recovery::FULL_APPROVAL
                || context["arguments"]["itemId"] != user["itemId"]
                || context["result"]["items"] != serde_json::json!([user])
            {
                return Err(Error::approval("recovery does not bind the actual explicit full approval and its one-message app export"));
            }
        } else {
            let reference = grant.approval_request_export.as_ref().ok_or_else(|| {
                Error::approval("original acceptance requires its exact approval request")
            })?;
            let request = app_export(&retained(&store, reference, &mut records)?, "agent")?;
            let request_text = request["text"].as_str().unwrap();
            let approving = matches!(
                reply.as_str(),
                "yes" | "approve" | "approved" | "i approve" | "yes, i approve"
            ) || reply == format!("approve {}", contract.sha256().as_str());
            if request["sourceThreadId"] != user["sourceThreadId"]
                || user["position"].as_u64().unwrap() <= request["position"].as_u64().unwrap()
                || context["arguments"]["limit"] != 2
                || context["arguments"]["afterPosition"].as_u64()
                    != request["position"].as_u64().and_then(|p| p.checked_sub(1))
                || context["result"]["items"] != serde_json::json!([request, user])
                || !request_text.contains(APPROVAL_REQUEST_MARKER)
                || !request_text.contains(contract.sha256().as_str())
                || !approving
                || (outer_recovery
                    && decision_position
                        .zip(request["position"].as_u64())
                        .is_none_or(|(decision, request)| decision >= request))
            {
                return Err(Error::approval("actual user decision does not approve the immediately preceding exact-run request"));
            }
        }
        let result = Self {
            store,
            contract: contract.sha256().clone(),
            code_review: digest(&records[&format!("{}.json", grant.code_review.record.sha256)]),
            contract_review: digest(
                &records[&format!("{}.json", grant.contract_review.record.sha256)],
            ),
            user_approval: digest(&records[&format!("{}.json", grant.user_approval_export.sha256)]),
            records,
            infrastructure_recovery: contract.is_recovery(),
            outer_twelfths: contract.is_outer_twelfths(),
            uneven: contract.uneven_route(),
        };
        result.verify()?;
        Ok(result)
    }

    pub(super) fn verify(&self) -> Result<()> {
        for (name, bytes) in &self.records {
            if self.store.read(name)? != *bytes {
                return Err(Error::approval("approved acceptance decision changed"));
            }
        }
        if self.infrastructure_recovery {
            // These are read and preserved, never removed or overwritten.
            let prior = if self.outer_twelfths {
                super::recovery::OUTER_PRIOR_CONTRACT
            } else {
                super::recovery::PRIOR_CONTRACT
            };
            for name in [
                format!("{prior}.started"),
                catalogue_marker(false, self.outer_twelfths),
            ] {
                if self.store.read_marker(&name)? != prior.as_bytes() {
                    return Err(Error::approval(
                        "original interrupted catalogue consumption changed or is missing",
                    ));
                }
            }
        }
        Ok(())
    }

    pub(super) fn contract_sha256(&self) -> &Sha256 {
        &self.contract
    }
    pub(super) fn record_bytes(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.records
    }

    pub(super) fn reserve_run(&self) -> Result<()> {
        self.verify()?;
        self.store.mark_once(
            &format!("{}.started", self.contract.as_str()),
            self.contract.as_str().as_bytes(),
        )
    }

    pub(super) fn reserve_catalogue(&self) -> Result<()> {
        self.verify()?;
        let marker = if let Some(route) = self.uneven {
            uneven_catalogue_marker(route)
        } else {
            catalogue_marker(self.infrastructure_recovery, self.outer_twelfths)
        };
        self.store
            .mark_once(&marker, self.contract.as_str().as_bytes())
    }
}

/// Each uneven grid has its own inputs; each set's marker also names the set
/// and coordinates, so a later set on the same inputs is distinct.
fn uneven_catalogue_marker(route: &super::contract::UnevenRoute) -> String {
    format!(
        "held-out-{}.{}-{}.consumed",
        route.inputs_sha256, route.catalogue_name, route.coordinates_sha256
    )
}

/// Every held-out set shares the input hash, so the fresh set's marker also
/// names its coordinates. Markers already written for the quarter-point set
/// are never read, removed or replaced by a fresh-set run.
fn catalogue_marker(infrastructure_recovery: bool, outer_twelfths: bool) -> String {
    let inputs = crate::cell_current::acceptance_reference::INPUTS_SHA256;
    if outer_twelfths {
        format!(
            "held-out-{inputs}.outer-twelfths-{}{}.consumed",
            crate::cell_current::acceptance_reference::OUTER_TWELFTHS_COORDINATES_SHA256,
            if infrastructure_recovery {
                ".infrastructure-recovery-1"
            } else {
                ""
            }
        )
    } else if infrastructure_recovery {
        format!("held-out-{inputs}.infrastructure-recovery-1.consumed")
    } else {
        format!("held-out-{inputs}.consumed")
    }
}

#[cfg(unix)]
fn registered_authority_root() -> Result<PathBuf> {
    use std::ffi::CStr;
    // Resolve the account's registered home, not caller-controlled HOME or CLI.
    let mut entry = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut result = std::ptr::null_mut();
    // SAFETY: both outputs and the scratch buffer remain live for getpwuid_r.
    let status = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            entry.as_mut_ptr(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut result,
        )
    };
    if status != 0 || result.is_null() {
        return Err(Error::approval(
            "could not resolve trusted operator account",
        ));
    }
    // SAFETY: the successful result points into entry/buffer, both still live.
    let home = unsafe { CStr::from_ptr((*result).pw_dir) }
        .to_str()
        .map_err(|_| Error::approval("trusted operator home is not UTF-8"))?;
    Ok(Path::new(home).join(".codex/droop-acceptance-authority"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
        sync::atomic::{AtomicU64, Ordering},
    };
    #[test]
    fn the_uneven_catalogue_marker_names_its_own_inputs_and_set() {
        use super::super::contract::{UNEVEN_LOWER_ROUTE, UNEVEN_ROUTE};
        let marker = uneven_catalogue_marker(&UNEVEN_ROUTE);
        // The consumed run's exact marker, as it was written October 28.
        assert_eq!(
            marker,
            format!(
                "held-out-{}.uneven-cell-centres-{}.consumed",
                crate::cell_current::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
                crate::cell_current::events::UNEVEN_CELL_CENTRES_COORDINATES_SHA256
            )
        );
        let lower = uneven_catalogue_marker(&UNEVEN_LOWER_ROUTE);
        assert_ne!(marker, lower);
        for (recovery, outer) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_ne!(marker, catalogue_marker(recovery, outer));
            assert_ne!(lower, catalogue_marker(recovery, outer));
        }
        assert!(
            lower.contains(crate::cell_current::process::CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256)
        );
        assert!(lower.contains(UNEVEN_LOWER_ROUTE.coordinates_sha256));
        assert!(marker.ends_with(".consumed") && !marker.contains('/'));
        assert!(lower.ends_with(".consumed") && !lower.contains('/'));
        // The refined drawn set's marker names the refined inputs and its set.
        let refined = uneven_catalogue_marker(&super::super::contract::REFINED_ROUTE);
        assert_eq!(
            refined,
            format!(
                "held-out-{}.refined-drawn-{}.consumed",
                crate::cell_current::process::CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256,
                crate::cell_current::events::REFINED_DRAWN_COORDINATES_SHA256
            )
        );
        assert!(refined != marker && refined != lower);
    }
    struct Fixture {
        root: PathBuf,
        contract: Contract,
        grant: Value,
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.root).unwrap();
        }
    }
    fn put(root: &Path, value: &Value) -> Value {
        let bytes = serde_json::to_vec(value).unwrap();
        let sha = digest(&bytes);
        let path = root.join(format!("{}.json", sha.as_str()));
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        json!({"sha256":sha})
    }
    fn message(actor: &str, thread: &str, pos: u64, text: String) -> Value {
        json!({"position":pos,"visibility":"local","sourceThreadId":thread,"itemId":format!("synthetic-{thread}-{pos}"),
            "createdBy":actor,"creationSource":if actor=="user"{"web"}else{"provider"},
            "type":if actor=="user"{"user_message"}else{"assistant_message"},"status":"completed","text":text,"textTruncated":false})
    }
    fn fixture() -> Fixture {
        fixture_for(false)
    }
    fn fixture_for(recovering: bool) -> Fixture {
        fixture_with(recovering, false)
    }
    fn fixture_with(recovering: bool, fresh: bool) -> Fixture {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "droop-authority-software-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let (inputs, mut fields) = if fresh {
            super::super::contract::tests::outer_twelfths_fixture()
        } else {
            super::super::contract::tests::full54_fixture()
        };
        let recovery_user = message(
            "user",
            "synthetic-parent",
            102,
            super::super::recovery::FULL_APPROVAL.into(),
        );
        let recovery_user_export = put(&root, &recovery_user);
        let (legacy, outer) = (recovering && !fresh, recovering && fresh);
        // The outer recovery's decision precedes its exact-run request.
        let decision = message("user", "synthetic-parent", 95, "ok proceed".into());
        let decision_export = put(&root, &decision);
        if outer {
            fields.format = super::super::recovery::OUTER_FORMAT.into();
            fields.attempt_label = super::super::recovery::OUTER_ATTEMPT.into();
            fields.infrastructure_recovery_sha256 =
                Some(digest(super::super::recovery::OUTER_RECORD).as_str().into());
            fields.infrastructure_recovery_user_approval_sha256 =
                Some(decision_export["sha256"].as_str().unwrap().into());
        }
        if legacy {
            fields.format = super::super::recovery::FORMAT.into();
            fields.attempt_label = super::super::recovery::ATTEMPT.into();
            fields.infrastructure_recovery_sha256 =
                Some(digest(super::super::recovery::RECORD).as_str().into());
            fields.infrastructure_recovery_user_approval_sha256 =
                Some(recovery_user_export["sha256"].as_str().unwrap().into());
        }
        let report = put(&root, &json!({"software_only":true,"verdict":"pass"}));
        let code = put(
            &root,
            &json!({"format":"powerscope-independent-acceptance-code-security-review-v1","verdict":"pass",
            "implementation_commit":fields.build.implementation_commit,"build_inputs_sha256":fields.build.build_inputs_sha256,"report_sha256":report["sha256"]}),
        );
        fields.build.code_review_sha256 = code["sha256"].as_str().unwrap().into();
        let contract =
            Contract::parse_candidate54(&serde_json::to_vec(&fields).unwrap(), &inputs).unwrap();
        let checkpoint = put(
            &root,
            &json!({"format":"powerscope-independent-acceptance-contract-review-v1","verdict":"pass","contract_sha256":contract.sha256(),"report_sha256":report["sha256"]}),
        );
        let code_export = put(
            &root,
            &message(
                "agent",
                "synthetic-code-child",
                10,
                format!(
                    "{} {}",
                    code["sha256"].as_str().unwrap(),
                    report["sha256"].as_str().unwrap()
                ),
            ),
        );
        let checkpoint_export = put(
            &root,
            &message(
                "agent",
                "synthetic-contract-child",
                20,
                format!(
                    "{} {} {}",
                    checkpoint["sha256"].as_str().unwrap(),
                    report["sha256"].as_str().unwrap(),
                    contract.sha256().as_str()
                ),
            ),
        );
        let request = message(
            "agent",
            "synthetic-parent",
            100,
            format!("{APPROVAL_REQUEST_MARKER} {}", contract.sha256().as_str()),
        );
        let user = message("user", "synthetic-parent", 102, "yes".into());
        let request_export = put(&root, &request);
        let user_export = put(&root, &user);
        let context = put(
            &root,
            &json!({"tool":"t3_thread_read","arguments":{"view":"messages","limit":2,"threadId":"synthetic-parent","afterPosition":99},"result":{"items":[request,user]}}),
        );
        let mut grant = json!({"format":"powerscope-operator-authenticated-acceptance-grant-v1","contract_sha256":contract.sha256(),
            "code_review":{"record":code,"report":report,"app_export":code_export},"contract_review":{"record":checkpoint,"report":report,"app_export":checkpoint_export},
            "approval_request_export":request_export,"user_approval_export":user_export,"approval_context_export":context});
        if outer {
            grant["restart_request_export"] = decision_export;
            let store = Store::open(&root).unwrap();
            let prior = super::super::recovery::OUTER_PRIOR_CONTRACT;
            for name in [format!("{prior}.started"), catalogue_marker(false, true)] {
                store.mark_once(&name, prior.as_bytes()).unwrap();
            }
        }
        if legacy {
            grant
                .as_object_mut()
                .unwrap()
                .remove("approval_request_export");
            grant["user_approval_export"] = recovery_user_export;
            grant["approval_context_export"] = put(
                &root,
                &json!({"tool":"t3_thread_read","arguments":{"view":"messages","threadId":"synthetic-parent","itemId":recovery_user["itemId"]},"result":{"items":[recovery_user]}}),
            );
            grant["restart_request_export"] = put(
                &root,
                &message("user", "synthetic-parent", 90, "restart the test".into()),
            );
            let store = Store::open(&root).unwrap();
            for name in [
                format!("{}.started", super::super::recovery::PRIOR_CONTRACT),
                format!(
                    "held-out-{}.consumed",
                    crate::cell_current::acceptance_reference::INPUTS_SHA256
                ),
            ] {
                store
                    .mark_once(&name, super::super::recovery::PRIOR_CONTRACT.as_bytes())
                    .unwrap();
            }
        }
        let fixture = Fixture {
            root,
            contract,
            grant,
        };
        fixture.save();
        fixture
    }
    impl Fixture {
        fn save(&self) {
            let path = self
                .root
                .join(format!("{}.grant.json", self.contract.sha256().as_str()));
            fs::write(&path, serde_json::to_vec(&self.grant).unwrap()).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        fn load(&self) -> Result<Authorization> {
            Authorization::load_store(&self.contract, &self.root)
        }
        fn alter(&mut self, field: &str, mut change: impl FnMut(&mut Value)) {
            let reference = self.grant[field].clone();
            let bytes = fs::read(
                self.root
                    .join(format!("{}.json", reference["sha256"].as_str().unwrap())),
            )
            .unwrap();
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            change(&mut value);
            self.grant[field] = put(&self.root, &value);
            self.save();
        }
    }
    #[test]
    fn authenticating_complete_software_fixture_does_not_reserve_any_native_work() {
        let f = fixture();
        let a = f.load().unwrap();
        a.verify().unwrap();
        assert!(!f
            .root
            .join(format!("{}.started", f.contract.sha256().as_str()))
            .exists());
        a.reserve_run().unwrap();
        assert!(a.reserve_run().is_err());
        a.reserve_catalogue().unwrap();
        assert!(a.reserve_catalogue().is_err());
        // A different contract cannot reuse the same held-out catalogue.
        let s = Store::open(&f.root).unwrap();
        assert!(s
            .mark_once(
                &format!(
                    "held-out-{}.consumed",
                    crate::cell_current::acceptance_reference::INPUTS_SHA256
                ),
                b"another contract"
            )
            .is_err());
    }

    #[test]
    fn fresh_set_has_its_own_single_use_catalogue_and_ignores_quarter_markers() {
        let f = fixture_with(false, true);
        let quarter = format!(
            "held-out-{}.consumed",
            crate::cell_current::acceptance_reference::INPUTS_SHA256
        );
        // The quarter-point set is already consumed; that must not block or
        // change the fresh set.
        Store::open(&f.root)
            .unwrap()
            .mark_once(&quarter, b"prior quarter contract")
            .unwrap();
        let a = f.load().unwrap();
        a.reserve_run().unwrap();
        a.reserve_catalogue().unwrap();
        assert!(a.reserve_catalogue().is_err());
        assert_eq!(
            fs::read(f.root.join(&quarter)).unwrap(),
            b"prior quarter contract"
        );
        assert_eq!(
            fs::read(f.root.join(catalogue_marker(false, true))).unwrap(),
            f.contract.sha256().as_str().as_bytes()
        );
        assert_ne!(catalogue_marker(false, true), quarter);
        assert_ne!(catalogue_marker(false, true), catalogue_marker(true, false));
    }

    #[test]
    fn outer_recovery_needs_its_decision_and_exact_request_and_keeps_prior_markers() {
        let f = fixture_with(true, true);
        let a = f.load().unwrap();
        // Grant, three records per review (one shared report), request,
        // approval, context and the recovery decision.
        assert_eq!(a.record_bytes().len(), 10);
        a.reserve_run().unwrap();
        a.reserve_catalogue().unwrap();
        assert!(a.reserve_catalogue().is_err());
        let prior = super::super::recovery::OUTER_PRIOR_CONTRACT;
        for name in [format!("{prior}.started"), catalogue_marker(false, true)] {
            assert_eq!(fs::read(f.root.join(name)).unwrap(), prior.as_bytes());
        }
        assert_eq!(
            fs::read(f.root.join(catalogue_marker(true, true))).unwrap(),
            f.contract.sha256().as_str().as_bytes()
        );
        let markers = [
            catalogue_marker(false, false),
            catalogue_marker(true, false),
            catalogue_marker(false, true),
            catalogue_marker(true, true),
        ];
        for (i, a) in markers.iter().enumerate() {
            assert!(markers[i + 1..].iter().all(|b| a != b));
        }
        // A missing, linked or public prior marker refuses.
        let f = fixture_with(true, true);
        fs::remove_file(f.root.join(format!("{prior}.started"))).unwrap();
        assert!(f.load().is_err());
        let f = fixture_with(true, true);
        let marker = f.root.join(catalogue_marker(false, true));
        let moved = f.root.join("moved-marker");
        fs::rename(&marker, &moved).unwrap();
        symlink(&moved, &marker).unwrap();
        assert!(f.load().is_err());
        let f = fixture_with(true, true);
        let marker = f.root.join(catalogue_marker(false, true));
        fs::set_permissions(&marker, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(f.load().is_err());
        // The decision must be the bound export, read "ok proceed" and come
        // before the request; the exact-run approval is still required.
        for change in [
            |v: &mut Value| v["text"] = "restart the test".into(),
            |v: &mut Value| v["position"] = 101.into(),
            |v: &mut Value| v["sourceThreadId"] = "another-thread".into(),
        ] {
            let mut f = fixture_with(true, true);
            f.alter("restart_request_export", change);
            assert!(f.load().is_err());
        }
        let mut f = fixture_with(true, true);
        f.grant
            .as_object_mut()
            .unwrap()
            .remove("restart_request_export");
        f.save();
        assert!(f.load().is_err());
        let mut f = fixture_with(true, true);
        f.alter("user_approval_export", |v| v["text"] = "ok proceed".into());
        assert!(f.load().is_err());
        let mut f = fixture_with(true, true);
        f.grant
            .as_object_mut()
            .unwrap()
            .remove("approval_request_export");
        f.save();
        assert!(f.load().is_err());
    }

    #[test]
    fn explicit_recovery_preserves_original_consumption_and_is_single_use() {
        let f = fixture_for(true);
        let a = f.load().unwrap();
        // Both synthetic reviews share one report; real distinct reports use 10.
        assert_eq!(a.record_bytes().len(), 9);
        a.reserve_run().unwrap();
        a.reserve_catalogue().unwrap();
        assert!(a.reserve_catalogue().is_err());
        for name in [
            format!("{}.started", super::super::recovery::PRIOR_CONTRACT),
            format!(
                "held-out-{}.consumed",
                crate::cell_current::acceptance_reference::INPUTS_SHA256
            ),
        ] {
            assert_eq!(
                fs::read(f.root.join(name)).unwrap(),
                super::super::recovery::PRIOR_CONTRACT.as_bytes()
            );
        }
        assert_eq!(
            fs::read(f.root.join(format!(
                "held-out-{}.infrastructure-recovery-1.consumed",
                crate::cell_current::acceptance_reference::INPUTS_SHA256
            )))
            .unwrap(),
            f.contract.sha256().as_str().as_bytes()
        );
    }

    #[test]
    fn recovery_requires_unchanged_original_markers_and_genuine_restart_shape() {
        for name in [
            format!("{}.started", super::super::recovery::PRIOR_CONTRACT),
            format!(
                "held-out-{}.consumed",
                crate::cell_current::acceptance_reference::INPUTS_SHA256
            ),
        ] {
            let f = fixture_for(true);
            fs::write(f.root.join(&name), b"different prior attempt").unwrap();
            assert!(f.load().is_err());
            fs::remove_file(f.root.join(name)).unwrap();
            assert!(f.load().is_err());
        }
        for (field, value) in [
            ("text", json!("please change the model")),
            ("sourceThreadId", json!("different-parent")),
            ("position", json!(103)),
            ("creationSource", json!("server")),
        ] {
            let mut f = fixture_for(true);
            f.alter("restart_request_export", |v| v[field] = value.clone());
            assert!(f.load().is_err());
        }
        let mut f = fixture_for(true);
        f.grant
            .as_object_mut()
            .unwrap()
            .remove("restart_request_export");
        f.save();
        assert!(f.load().is_err());
        let mut original = fixture();
        original.grant["restart_request_export"] = put(
            &original.root,
            &message("user", "synthetic-parent", 90, "restart the test".into()),
        );
        original.save();
        assert!(original.load().is_err());
    }

    #[test]
    fn full_recovery_approval_requires_the_exact_bound_export_and_single_item_query() {
        for text in ["yes", super::super::recovery::FULL_APPROVAL] {
            let mut f = fixture_for(true);
            // Keep a coherent app-shaped context, but change the actual export.
            // Even identical directive text cannot replace the hash-bound item.
            let changed = message("user", "synthetic-parent", 103, text.into());
            f.grant["user_approval_export"] = put(&f.root, &changed);
            f.grant["approval_context_export"] = put(
                &f.root,
                &json!({"tool":"t3_thread_read","arguments":{"view":"messages","threadId":"synthetic-parent","itemId":changed["itemId"]},"result":{"items":[changed]}}),
            );
            f.save();
            assert!(f.load().is_err());
        }
        let mut f = fixture_for(true);
        f.alter("approval_context_export", |v| {
            v["arguments"]["itemId"] = json!("another item")
        });
        assert!(f.load().is_err());
        let mut f = fixture_for(true);
        f.alter("approval_context_export", |v| {
            v["result"]["items"]
                .as_array_mut()
                .unwrap()
                .push(json!({"extra":true}))
        });
        assert!(f.load().is_err());
        let mut f = fixture_for(true);
        f.grant["approval_request_export"] = put(
            &f.root,
            &message(
                "agent",
                "synthetic-parent",
                100,
                "not a new approval request".into(),
            ),
        );
        f.save();
        assert!(f.load().is_err());
    }
    #[test]
    fn untrusted_or_ambiguous_user_messages_never_authorize() {
        for text in [
            "no",
            "ok proceed",
            "please prepare it",
            "yes but change the model",
            "",
        ] {
            let mut f = fixture();
            f.alter("user_approval_export", |v| v["text"] = json!(text));
            assert!(f.load().is_err(), "{text}");
        }
        for (field, value) in [
            ("creationSource", json!("server")),
            ("createdBy", json!("agent")),
            ("visibility", json!("inherited")),
            ("textTruncated", json!(true)),
            ("position", json!(99)),
            ("sourceThreadId", json!("another-thread")),
        ] {
            let mut f = fixture();
            f.alter("user_approval_export", |v| v[field] = value.clone());
            assert!(f.load().is_err(), "{field}");
        }
    }
    #[test]
    fn missing_context_changed_grant_and_replaced_store_are_refused() {
        let mut f = fixture();
        f.alter("approval_context_export", |v| {
            v["result"]["items"] = json!([])
        });
        assert!(f.load().is_err());
        let f = fixture();
        let a = f.load().unwrap();
        let path = f
            .root
            .join(format!("{}.grant.json", f.contract.sha256().as_str()));
        fs::write(&path, b"{}").unwrap();
        assert!(a.verify().is_err());
        let f = fixture();
        let a = f.load().unwrap();
        let renamed = f.root.with_extension("retained");
        fs::rename(&f.root, &renamed).unwrap();
        fs::create_dir(&f.root).unwrap();
        fs::set_permissions(&f.root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(a.verify().is_err());
        fs::remove_dir_all(renamed).unwrap();
    }
    #[test]
    fn public_permissions_links_missing_records_and_unknown_grant_fields_refuse() {
        let f = fixture();
        fs::set_permissions(&f.root, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(f.load().is_err());
        let f = fixture();
        let name = format!(
            "{}.json",
            f.grant["user_approval_export"]["sha256"].as_str().unwrap()
        );
        let path = f.root.join(name);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(f.load().is_err());
        let f = fixture();
        let path = f.root.join(format!(
            "{}.json",
            f.grant["user_approval_export"]["sha256"].as_str().unwrap()
        ));
        let target = f.root.join("linked");
        fs::rename(&path, &target).unwrap();
        symlink(&target, &path).unwrap();
        assert!(f.load().is_err());
        let f = fixture();
        let path = f.root.join(format!(
            "{}.json",
            f.grant["user_approval_export"]["sha256"].as_str().unwrap()
        ));
        fs::hard_link(&path, f.root.join("hard-linked")).unwrap();
        assert!(f.load().is_err());
        let mut f = fixture();
        f.grant["approve"] = json!(true);
        f.save();
        assert!(f.load().is_err());
        let f = fixture();
        fs::remove_file(f.root.join(
            format!("{}.json",f.grant["approval_request_export"]["sha256"].as_str().unwrap()),
        ))
        .unwrap();
        assert!(f.load().is_err());
    }
}

#[cfg(not(unix))]
fn registered_authority_root() -> Result<PathBuf> {
    Err(Error::approval(
        "trusted acceptance authority is unsupported on this platform",
    ))
}
