//! Measures the actual clean build and its retained files; requested hashes
//! never substitute for reading the executable, source inputs and tool.

use super::contract::{digest, Contract};
use crate::cell_current::{
    evidence::ReadAnchor,
    process::{self, AcceptanceCodeProbe},
    types::RunLimits,
    Error, Result,
};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildRecord {
    format: String,
    implementation_commit: String,
    build_inputs_sha256: String,
    executable_sha256: String,
    executable_byte_len: u64,
    git_executable_sha256: String,
    compiler_version_sha256: String,
    cargo_version_sha256: String,
    build_log_sha256: String,
    build_command: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildInputs {
    format: String,
    implementation_commit: String,
    files: Vec<InputFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputFile {
    path: String,
    sha256: String,
    byte_len: u64,
}

#[derive(Clone, PartialEq, Eq)]
struct Signature(Vec<u64>);

#[cfg(unix)]
fn signature(path: &Path) -> Result<Signature> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(path)
        .map_err(|_| Error::approval("measured acceptance build file disappeared"))?;
    if !m.is_file() || m.nlink() != 1 {
        return Err(Error::approval(
            "measured acceptance file is not a single-link regular file",
        ));
    }
    Ok(Signature(vec![
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime() as u64,
        m.mtime_nsec() as u64,
        m.ctime() as u64,
        m.ctime_nsec() as u64,
        u64::from(m.mode()),
    ]))
}

#[cfg(not(unix))]
fn signature(_: &Path) -> Result<Signature> {
    Err(Error::approval("native build measurement requires Unix"))
}

#[cfg(unix)]
fn git_signature() -> Result<Signature> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata("/usr/bin/git")
        .map_err(|_| Error::approval("fixed Git tool unavailable"))?;
    if !m.is_file() || m.nlink() == 0 || m.uid() != 0 || m.mode() & 0o022 != 0 {
        return Err(Error::approval(
            "fixed Git tool must be a root-owned, non-writable regular file",
        ));
    }
    Ok(Signature(vec![
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime() as u64,
        m.mtime_nsec() as u64,
        m.ctime() as u64,
        m.ctime_nsec() as u64,
        u64::from(m.mode()),
        m.nlink(),
        u64::from(m.uid()),
        u64::from(m.gid()),
    ]))
}

#[cfg(not(unix))]
fn git_signature() -> Result<Signature> {
    Err(Error::approval("native build measurement requires Unix"))
}

struct MeasuredFile {
    path: PathBuf,
    signature: Signature,
}

pub(super) struct MeasuredCode {
    repository: PathBuf,
    commit: String,
    retained: Vec<MeasuredFile>,
    git_signature: Option<Signature>,
    probe_root: PathBuf,
    probe_anchor: ReadAnchor,
    next_probe: u64,
    limits: RunLimits,
    interrupted: Arc<AtomicBool>,
}

impl MeasuredCode {
    pub(super) fn load(
        contract: &Contract,
        bundle: &ReadAnchor,
        repository: &Path,
        limits: &RunLimits,
        interrupted: Arc<AtomicBool>,
    ) -> Result<Self> {
        let inputs_bytes = bundle.read(Path::new("build-inputs.json"), 1024 * 1024)?;
        let build_bytes = bundle.read(Path::new("build-record.json"), 128 * 1024)?;
        if digest(&inputs_bytes).as_str() != contract.fields().build.build_inputs_sha256
            || digest(&build_bytes).as_str() != contract.fields().build.build_record_sha256
        {
            return Err(Error::approval(
                "native build record or complete build-input index changed",
            ));
        }
        let inputs: BuildInputs = serde_json::from_slice(&inputs_bytes)
            .map_err(|_| Error::approval("invalid native build-input index"))?;
        let build: BuildRecord = serde_json::from_slice(&build_bytes)
            .map_err(|_| Error::approval("invalid native build record"))?;
        let expected = &contract.fields().build;
        if inputs.format != "powerscope-acceptance-build-inputs-v1"
            || build.format != "powerscope-acceptance-build-v1"
            || inputs.implementation_commit != expected.implementation_commit
            || build.implementation_commit != expected.implementation_commit
            || build.build_inputs_sha256 != expected.build_inputs_sha256
            || build.executable_sha256 != expected.executable_sha256
            || build.executable_byte_len != expected.executable_byte_len
            || build.build_command
                != [
                    "cargo",
                    "build",
                    "--release",
                    "--locked",
                    "--offline",
                    "--bin",
                    "cell_current",
                ]
            || inputs.files.is_empty()
            || inputs.files.len() > 4096
        {
            return Err(Error::approval(
                "native build record changes the reviewed build",
            ));
        }
        for (file, wanted) in [
            ("compiler-version.txt", &build.compiler_version_sha256),
            ("cargo-version.txt", &build.cargo_version_sha256),
            ("build.log", &build.build_log_sha256),
        ] {
            if digest(&bundle.read(Path::new(file), 1024 * 1024)?).as_str() != wanted {
                return Err(Error::approval(
                    "native build tool or build log record changed",
                ));
            }
        }
        // The actual producer must run from its own compiled source location.
        let root = ReadAnchor::open(repository)?;
        if std::fs::canonicalize(repository).ok()
            != std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR"))).ok()
        {
            return Err(Error::approval(
                "native acceptance uses a different source tree than its build",
            ));
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| Error::approval("native identity probe clock is unavailable"))?
            .as_nanos();
        let probe_root = repository.join("target").join(format!(
            "acceptance-code-probes-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir(&probe_root)
            .map_err(|_| Error::approval("could not exclusively reserve identity-probe storage"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&probe_root, std::fs::Permissions::from_mode(0o700))
                .map_err(|_| Error::approval("could not restrict identity-probe storage"))?;
        }
        let probe_anchor = ReadAnchor::open(&probe_root)?;
        let mut result = Self {
            repository: repository.to_owned(),
            commit: expected.implementation_commit.clone(),
            retained: Vec::new(),
            git_signature: None,
            probe_root,
            probe_anchor,
            next_probe: 0,
            limits: limits.clone(),
            interrupted,
        };
        result.measure_clean()?;
        let actual_paths = result.probe(AcceptanceCodeProbe::BuildFiles)?;
        let mut actual_paths = actual_paths
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| {
                std::str::from_utf8(p)
                    .map(str::to_owned)
                    .map_err(|_| Error::approval("native build path is not UTF-8"))
            })
            .collect::<Result<Vec<_>>>()?;
        actual_paths.sort();
        if actual_paths
            != inputs
                .files
                .iter()
                .map(|f| f.path.clone())
                .collect::<Vec<_>>()
        {
            return Err(Error::approval(
                "native build-input inventory omits, adds or reorders tracked compile inputs",
            ));
        }
        let mut total = 0_u64;
        for input in &inputs.files {
            total = total
                .checked_add(input.byte_len)
                .ok_or_else(|| Error::approval("build-input size overflows"))?;
            if input.byte_len > 64 * 1024 * 1024 || total > 512 * 1024 * 1024 {
                return Err(Error::approval(
                    "native build inputs exceed their bounded closure",
                ));
            }
            let path = repository.join(&input.path);
            let before = signature(&path)?;
            let b = root.read(Path::new(&input.path), 64 * 1024 * 1024)?;
            if b.len() as u64 != input.byte_len
                || digest(&b).as_str() != input.sha256
                || signature(&path)? != before
            {
                return Err(Error::approval("actual native build input changed"));
            }
            result.retained.push(MeasuredFile {
                path,
                signature: before,
            });
        }
        let executable = std::env::current_exe()
            .map_err(|_| Error::approval("could not locate actual acceptance executable"))?;
        result.retain_exact(
            &executable,
            &expected.executable_sha256,
            expected.executable_byte_len,
            64 * 1024 * 1024,
        )?;
        let before = git_signature()?;
        let git_bytes = ReadAnchor::read_system_git(64 * 1024 * 1024)?;
        if digest(&git_bytes).as_str() != build.git_executable_sha256 || git_signature()? != before
        {
            return Err(Error::approval(
                "actual fixed Git tool differs from the reviewed build",
            ));
        }
        result.git_signature = Some(before);
        result.verify()?;
        Ok(result)
    }

    fn retain_exact(&mut self, path: &Path, hash: &str, len: u64, cap: usize) -> Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| Error::approval("measured file lacks a parent"))?;
        let name = path
            .file_name()
            .ok_or_else(|| Error::approval("measured file lacks a name"))?;
        let before = signature(path)?;
        let b = ReadAnchor::open(parent)?.read(Path::new(name), cap)?;
        if b.len() as u64 != len || digest(&b).as_str() != hash || signature(path)? != before {
            return Err(Error::approval(
                "actual native executable/tool does not match the reviewed build",
            ));
        }
        self.retained.push(MeasuredFile {
            path: path.to_owned(),
            signature: before,
        });
        Ok(())
    }

    fn probe(&mut self, which: AcceptanceCodeProbe) -> Result<Vec<u8>> {
        let directory = self
            .probe_root
            .join(format!("check-{:06}", self.next_probe));
        self.next_probe = self
            .next_probe
            .checked_add(1)
            .ok_or_else(|| Error::approval("identity probe counter overflows"))?;
        // The ancestor anchor must remain the same before creating each child.
        if ReadAnchor::open(&self.probe_root)?.directory_identity()?
            != self.probe_anchor.directory_identity()?
        {
            return Err(Error::approval("native identity-probe ancestor changed"));
        }
        std::fs::create_dir(&directory)
            .map_err(|_| Error::approval("could not reserve an exclusive code-identity probe"))?;
        process::acceptance_code_probe(
            &self.repository,
            &directory,
            which,
            &self.limits,
            &self.interrupted,
        )
    }

    fn measure_clean(&mut self) -> Result<()> {
        if self.probe(AcceptanceCodeProbe::Head)? != format!("{}\n", self.commit).as_bytes()
            || !self.probe(AcceptanceCodeProbe::Status)?.is_empty()
        {
            return Err(Error::approval(
                "native acceptance requires the exact clean reviewed source tree",
            ));
        }
        Ok(())
    }

    pub(super) fn verify(&mut self) -> Result<()> {
        self.measure_clean()?;
        for file in &self.retained {
            if signature(&file.path)? != file.signature {
                return Err(Error::approval(
                    "measured native source, executable or tool identity changed",
                ));
            }
        }
        if let Some(expected) = &self.git_signature {
            if &git_signature()? != expected {
                return Err(Error::approval(
                    "fixed Git tool identity or hard-link metadata changed",
                ));
            }
        }
        Ok(())
    }
    pub(super) fn commit(&self) -> &str {
        &self.commit
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::MetadataExt};

    #[test]
    fn fixed_system_git_has_bounded_anchored_bytes_and_frozen_link_metadata() {
        let before = git_signature().unwrap();
        let bytes = ReadAnchor::read_system_git(64 * 1024 * 1024).unwrap();
        assert_eq!(bytes, fs::read("/usr/bin/git").unwrap());
        assert!(git_signature().unwrap() == before);
        assert!(ReadAnchor::read_system_git(bytes.len() - 1).is_err());
        if fs::symlink_metadata("/usr/bin/git").unwrap().nlink() != 1 {
            assert!(signature(Path::new("/usr/bin/git")).is_err());
            assert!(ReadAnchor::open(Path::new("/usr/bin"))
                .unwrap()
                .read(Path::new("git"), 64 * 1024 * 1024)
                .is_err());
        }
    }

    #[test]
    fn project_file_hard_links_and_symlinks_still_refuse() {
        let path = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("droop-identity-links-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let source = path.join("source");
        fs::write(&source, b"software-only").unwrap();
        let anchor = ReadAnchor::open(&path).unwrap();
        assert_eq!(
            anchor.read(Path::new("source"), 64).unwrap(),
            b"software-only"
        );
        fs::hard_link(&source, path.join("alias")).unwrap();
        assert!(anchor.read(Path::new("source"), 64).is_err());
        assert!(signature(&source).is_err());
        std::os::unix::fs::symlink("source", path.join("link")).unwrap();
        assert!(anchor.read(Path::new("link"), 64).is_err());
        fs::remove_dir_all(path).unwrap();
    }
}
