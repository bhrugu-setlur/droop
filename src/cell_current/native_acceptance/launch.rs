//! The native entry has one fixed catalogue and one fixed authority store.
//! Read-only plan verification shares all preparation checks but cannot mint
//! authorization, reserve an official prefix, or consume the catalogue.
use super::{
    authorization::Authorization,
    contract::{self, digest, Contract},
    coordinator::{self, Guard},
    governing,
    identity::MeasuredCode,
    preparation, NativeAcceptanceApproval,
};
use crate::cell_current::{
    acceptance_reference,
    evidence::{self, ReadAnchor},
    load_inputs, parse_profile,
    process::{AttemptBudget, NativeInterruptGuard},
    types::parse_native_attempt_issue_status,
    workflow::acceptance_driver::{AcceptanceDriver, CheckedAcceptanceDriver, RequestCheck},
    Error, HeldOutSet, InputManifest, InvocationKey, ReferenceProfile, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

/// Paths select retained data only. They cannot select authority, an executable,
/// a condition subset, numerical overrides, retry or resume behavior.
pub struct NativeAcceptancePaths<'a> {
    pub bundle: &'a Path,
    pub input_root: &'a Path,
    pub candidate: &'a Path,
    pub predictions: &'a Path,
    pub calibration_archive: &'a Path,
}

struct Loaded {
    bundle: ReadAnchor,
    bytes: BTreeMap<String, Vec<u8>>,
    contract: Contract,
    inputs: InputManifest,
    // Candidate54's calibration profile, or for the uneven grid that grid's
    // calibration profile derived from it.
    base: ReferenceProfile,
    profile: ReferenceProfile,
    publication: Vec<(String, Vec<u8>)>,
}

fn load(paths: &NativeAcceptancePaths<'_>) -> Result<Loaded> {
    let bundle = ReadAnchor::open(paths.bundle)?;
    let mut bytes = BTreeMap::new();
    for (name, cap) in [
        ("inputs.json", 1024 * 1024),
        ("profile.json", 4 * 1024 * 1024),
        ("contract.json", 128 * 1024),
        ("build-record.json", 128 * 1024),
        ("build-inputs.json", 1024 * 1024),
        ("compiler-version.txt", 1024 * 1024),
        ("cargo-version.txt", 1024 * 1024),
        ("build.log", 1024 * 1024),
        ("current-issue.json", 64 * 1024),
        ("calibration-verification.json", 1024 * 1024),
        ("operator-protocol.json", 64 * 1024),
        ("acceptance-supervisor.py", 64 * 1024),
    ] {
        bytes.insert(name.to_owned(), bundle.read(Path::new(name), cap)?);
    }
    // The contract's closed format selects the held-out set; the full parse
    // below then checks every binding for that kind.
    let set = Contract::declared_set(&bytes["contract.json"])?;
    let inputs = load_inputs(&bytes["inputs.json"], paths.input_root)?;
    let (inputs, base) = if set.is_uneven() || set.is_refined() {
        // Each uneven grid's calibration profile derives from candidate54 on
        // its own fine-grid inputs, which the bundle also retains.
        let base_bytes = bundle.read(Path::new("base-inputs.json"), 1024 * 1024)?;
        let base_inputs = load_inputs(&base_bytes, paths.input_root)?;
        let candidate54 = parse_profile(&bytes["profile.json"], &base_inputs)?;
        bytes.insert("base-inputs.json".to_owned(), base_bytes);
        let inputs = inputs.with_held_out_set(set)?;
        let route = super::contract::UnevenRoute::for_set(set)
            .ok_or_else(|| Error::approval("an uneven held-out set has no route"))?;
        let calibration = crate::cell_current::uneven_grid::parse(
            route.calibration_policy,
            &inputs,
            &base_inputs,
            &candidate54,
        )?;
        (inputs, calibration)
    } else {
        let base = parse_profile(&bytes["profile.json"], &inputs)?;
        let inputs = if set == HeldOutSet::OuterTwelfths {
            inputs.with_held_out_set(HeldOutSet::OuterTwelfths)?
        } else {
            inputs
        };
        (inputs, base)
    };
    let contract = Contract::parse_candidate54(&bytes["contract.json"], &inputs)?;
    if contract.is_recovery() {
        let record = bundle.read(Path::new("infrastructure-recovery.json"), 128 * 1024)?;
        super::recovery::verify(&inputs, &contract, &record)?;
        bytes.insert("infrastructure-recovery.json".into(), record);
    }
    let publication = governing::complete_plan(&bytes, contract.is_recovery())?;
    let index: Vec<Value> = bytes
        .iter()
        .filter(|(name, _)| name.as_str() != "contract.json")
        .map(|(name, bytes)| json!({"path":name,"byte_len":bytes.len(),"sha256":digest(bytes)}))
        .collect();
    if contract.fields().governing_records_sha256.as_deref()
        != Some(digest(&coordinator::encode(&index)?).as_str())
    {
        return Err(Error::approval(
            "actual governing records differ from the frozen contract",
        ));
    }
    if let Some(route) = contract.uneven_route() {
        // The model and its calibration sources are checked by preparation.
        let profile = acceptance_reference::parse_uneven(route.policy(), &inputs, &base)?;
        return Ok(Loaded {
            bundle,
            bytes,
            contract,
            inputs,
            base,
            profile,
            publication,
        });
    }
    let profile = if contract.is_outer_twelfths() {
        acceptance_reference::parse_outer_twelfths(
            acceptance_reference::OUTER_TWELFTHS_POLICY_BYTES,
            &inputs,
            &base,
        )?
    } else {
        acceptance_reference::parse_full54(
            acceptance_reference::FULL54_POLICY_BYTES,
            &inputs,
            &base,
        )?
    };
    if digest(&bytes["calibration-verification.json"]).as_str()
        != "6585cb5bc22f9d9cd686464de38018e5496fd762739a9488a06591b95a8d6b9f"
    {
        return Err(Error::approval(
            "candidate54 final calibration verification receipt changed",
        ));
    }
    let seal = ReadAnchor::open(paths.calibration_archive)?
        .read(Path::new("sha256.json"), 64 * 1024 * 1024)?;
    if digest(&seal).as_str() != contract::FULL54_CALIBRATION_SEAL {
        return Err(Error::approval(
            "candidate54 reviewed calibration archive seal changed",
        ));
    }
    Ok(Loaded {
        bundle,
        bytes,
        contract,
        inputs,
        base,
        profile,
        publication,
    })
}

/// The saved predictions and decks for the contract's held-out set.
fn prepare(
    loaded: &Loaded,
    paths: &NativeAcceptancePaths<'_>,
) -> Result<preparation::PreparedPredictions> {
    if loaded.contract.is_uneven() {
        return preparation::prepare_uneven(
            &loaded.inputs,
            &loaded.base,
            paths.candidate,
            paths.predictions,
            paths.calibration_archive,
        );
    }
    let prepare = if loaded.contract.is_outer_twelfths() {
        preparation::prepare_outer_twelfths
    } else {
        preparation::prepare_full54
    };
    prepare(
        &loaded.inputs,
        &loaded.base,
        paths.candidate,
        paths.predictions,
    )
}

struct LiveGuard<'a> {
    loaded: &'a Loaded,
    approval: &'a NativeAcceptanceApproval,
    code: Mutex<MeasuredCode>,
    predictions: ReadAnchor,
    expected: Vec<Vec<u8>>,
    index: Vec<u8>,
    storage: PathBuf,
    cancel: Arc<AtomicBool>,
}

impl LiveGuard<'_> {
    fn fixed(&self) -> Result<String> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(Error::Process("acceptance interrupted".into()));
        }
        self.approval
            .verify_inputs(&self.loaded.inputs, &self.loaded.profile)?;
        for (name, bytes) in &self.loaded.bytes {
            if self.loaded.bundle.read(Path::new(name), 4 * 1024 * 1024)? != *bytes {
                return Err(Error::approval("acceptance governing bytes changed"));
            }
        }
        let mut code = self
            .code
            .lock()
            .map_err(|_| Error::approval("acceptance source-identity lock poisoned"))?;
        code.verify()?;
        if available(&self.storage)? < contract::FIXED_RESERVE {
            return Err(Error::Process(
                "acceptance fixed free-space reserve reached".into(),
            ));
        }
        if self
            .predictions
            .read(Path::new("index.json"), 1024 * 1024)?
            != self.index
        {
            return Err(Error::Evidence("original prediction index changed".into()));
        }
        Ok(code.commit().to_owned())
    }
}
impl RequestCheck for LiveGuard<'_> {
    fn verify(&self, i: usize, _: &InvocationKey) -> Result<String> {
        let commit = self.fixed()?;
        if self
            .predictions
            .read(Path::new(&format!("case-{i:04}.json")), 1024 * 1024)?
            != self.expected[i]
        {
            return Err(Error::Evidence(
                "original prediction bytes changed during reference generation".into(),
            ));
        }
        Ok(commit)
    }
}
impl Guard for LiveGuard<'_> {
    fn boundary(&self) -> Result<()> {
        self.fixed()?;
        for (i, expected) in self.expected.iter().enumerate() {
            if self
                .predictions
                .read(Path::new(&format!("case-{i:04}.json")), 1024 * 1024)?
                != *expected
            {
                return Err(Error::Evidence("saved prediction inventory changed".into()));
            }
        }
        Ok(())
    }
    fn consume_catalogue(&self) -> Result<()> {
        self.approval.authorization.reserve_catalogue()
    }
}

#[cfg(unix)]
fn available(path: &Path) -> Result<u64> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| Error::Process("invalid storage path".into()))?;
    let mut data = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the terminated path and writable statvfs buffer stay live.
    if unsafe { libc::statvfs(path.as_ptr(), data.as_mut_ptr()) } != 0 {
        return Err(Error::Process(
            "could not measure acceptance storage".into(),
        ));
    }
    let data = unsafe { data.assume_init() };
    (data.f_bavail as u64)
        .checked_mul(data.f_frsize as u64)
        .ok_or_else(|| Error::Process("storage count overflows".into()))
}
#[cfg(not(unix))]
fn available(_: &Path) -> Result<u64> {
    Err(Error::Process(
        "native acceptance storage requires Unix".into(),
    ))
}

/// The uneven grid's run keeps that calibration's per-call limits.
fn limits(loaded: &Loaded) -> crate::cell_current::types::RunLimits {
    let acceptance = loaded.inputs.phase_limits().acceptance();
    if loaded.contract.is_uneven() {
        acceptance.for_uneven_acceptance()
    } else {
        acceptance.for_proposed_acceptance()
    }
}

/// The uneven grid's retries and separately reported conditions.
fn uneven_plan(loaded: &Loaded) -> Result<Option<coordinator::UnevenPlan>> {
    if !loaded.contract.is_uneven() {
        return Ok(None);
    }
    Ok(Some(coordinator::UnevenPlan {
        retries: preparation::uneven_retry_profiles(&loaded.profile)?,
        fill_adjacent: preparation::uneven_fill_adjacent(
            &loaded.inputs,
            &crate::cell_current::events::cases(
                &loaded.inputs,
                crate::cell_current::CaseKind::HeldOut,
            )?,
        )?,
        maximum_retried_conditions:
            crate::cell_current::types::UNEVEN_ACCEPTANCE_MAX_RETRIED_CONDITIONS as usize,
    }))
}

/// Verify the exact clean native build and full protocol without any approval
/// capability or native launch. A PASS here means only the plan is consistent.
pub fn verify_native_full54_plan(paths: &NativeAcceptancePaths<'_>) -> Result<Vec<u8>> {
    let loaded = load(paths)?;
    let limits = limits(&loaded);
    let cancel = Arc::new(AtomicBool::new(false));
    let repository =
        std::env::current_dir().map_err(|_| Error::approval("cannot locate actual source tree"))?;
    let mut code = MeasuredCode::load(
        &loaded.contract,
        &loaded.bundle,
        &repository,
        &limits,
        cancel,
    )?;
    let prepared = prepare(&loaded, paths)?;
    if prepared.deck_index_sha256.as_str() != loaded.contract.fields().deck_index_sha256 {
        return Err(Error::approval("acceptance deck index changed"));
    }
    code.verify()?;
    let free = available(&repository)?;
    if free <= loaded.contract.fields().required_free_bytes {
        return Err(Error::Process(
            "acceptance requires more free storage".into(),
        ));
    }
    coordinator::encode(
        &json!({"format":"powerscope-native-full54-plan-check-v1","status":"preflight_only_not_approval",
        "contract_sha256":loaded.contract.sha256(),"available_bytes":free,"required_free_bytes":loaded.contract.fields().required_free_bytes,
        "native_references_generated":0,"prepared":prepared.report}),
    )
}

/// Genuine native launch. Parsing contract data never grants this capability.
/// Missing authenticated decisions refuse before official prefixes or ledgers.
pub fn publish_native_full54_acceptance(paths: &NativeAcceptancePaths<'_>) -> Result<i32> {
    let loaded = load(paths)?;
    let authorization = Authorization::load(&loaded.contract)?;
    let approval = NativeAcceptanceApproval {
        contract: Contract::parse_candidate54(loaded.contract.bytes(), &loaded.inputs)?,
        authorization,
    };
    approval.verify_inputs(&loaded.inputs, &loaded.profile)?;
    let limits = limits(&loaded);
    let mut budget = AttemptBudget::try_new(&limits)?;
    budget.enable_proposed_acceptance_storage()?;
    let plan = uneven_plan(&loaded)?;
    let _signals = NativeInterruptGuard::register()?;
    let cancel = _signals.flag();
    let repository =
        std::env::current_dir().map_err(|_| Error::approval("cannot locate actual source tree"))?;
    let code = MeasuredCode::load(
        &loaded.contract,
        &loaded.bundle,
        &repository,
        &limits,
        Arc::clone(&cancel),
    )?;
    let prepared = prepare(&loaded, paths)?;
    if prepared.deck_index_sha256.as_str() != loaded.contract.fields().deck_index_sha256 {
        return Err(Error::approval("acceptance deck index changed"));
    }
    let guard = LiveGuard {
        loaded: &loaded,
        approval: &approval,
        code: Mutex::new(code),
        predictions: ReadAnchor::open(paths.predictions)?,
        expected: prepared.encoded.clone(),
        index: prepared.index.clone(),
        storage: repository.clone(),
        cancel: Arc::clone(&cancel),
    };
    let issue = parse_native_attempt_issue_status(&loaded.bytes["current-issue.json"])?;
    let mut driver =
        CheckedAcceptanceDriver::new(&loaded.inputs, &loaded.profile, issue, &approval, cancel)?;
    guard.boundary()?;
    budget.check_deadline()?;
    let free = available(&repository)?;
    if free <= loaded.contract.fields().required_free_bytes {
        return Err(Error::Process(
            "acceptance requires more free storage".into(),
        ));
    }
    let root = repository.join("scratch/cell-current");
    let label = &loaded.contract.fields().attempt_label;
    evidence::require_attempt_label_absent_creating_root(&root, label)?;
    if loaded.publication.len() + approval.authorization.record_bytes().len() + 2 > 32 {
        return Err(Error::Evidence(
            "governing records exceed the fixed publication count".into(),
        ));
    }
    approval.authorization.reserve_run()?;
    let attempt = evidence::new_attempt_creating_root(&root, label)?;
    driver.reserve(label)?;
    governing::write(&attempt, &mut budget, &loaded.publication)?;
    for (name, bytes) in approval.authorization.record_bytes() {
        coordinator::publish(
            &attempt,
            &mut budget,
            &format!("private-authority/{name}"),
            bytes,
        )?;
    }
    let governing = json!({"contract_sha256":loaded.contract.sha256(),"candidate_sha256":loaded.contract.fields().candidate_sha256,
        "code_review_sha256":approval.authorization.code_review,"contract_review_sha256":approval.authorization.contract_review,
        "user_approval_sha256":approval.authorization.user_approval,"initial_available_bytes":free});
    let (exit, _) = coordinator::run(
        &loaded.inputs,
        &loaded.profile,
        prepared,
        &attempt,
        budget,
        &mut driver,
        &guard,
        governing,
        plan.as_ref(),
    )?;
    Ok(exit)
}
