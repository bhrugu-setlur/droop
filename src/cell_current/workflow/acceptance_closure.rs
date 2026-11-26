//! Close the actual native tree after every worker has joined. Successful raw
//! and deck hashes must still equal the bytes parsed by the checked child.
use super::*;
use crate::cell_current::{evidence::ReadAnchor, native_acceptance::content_digest};
use serde_json::{json, Value};

pub(crate) struct NativeClosure {
    pub files: Vec<Value>,
    pub directories: Vec<String>,
}

#[cfg(unix)]
fn signature(path: &Path) -> Result<Vec<u64>> {
    use std::os::unix::fs::MetadataExt;
    let m = fs::symlink_metadata(path)
        .map_err(|_| Error::Evidence("native closure entry disappeared".into()))?;
    if !(m.is_dir() || (m.is_file() && m.nlink() == 1)) {
        return Err(Error::Evidence(
            "native closure contains a link or special file".into(),
        ));
    }
    Ok(vec![
        m.dev(),
        m.ino(),
        m.len(),
        u64::from(m.mode()),
        m.mtime() as u64,
        m.mtime_nsec() as u64,
        m.ctime() as u64,
        m.ctime_nsec() as u64,
    ])
}
#[cfg(not(unix))]
fn signature(_: &Path) -> Result<Vec<u64>> {
    Err(Error::Evidence("native closure requires Unix".into()))
}

pub(super) fn close(
    root: &Path,
    invoked: &BTreeSet<usize>,
    returned: &BTreeMap<usize, (Sha256, Sha256)>,
    failed: &BTreeMap<usize, super::FailedCall>,
    raw_byte_cap: usize,
) -> Result<NativeClosure> {
    let anchor = ReadAnchor::open(root)?;
    let mut result = NativeClosure {
        files: Vec::new(),
        directories: Vec::new(),
    };
    let mut retained = vec![(root.to_owned(), signature(root)?)];
    let mut seen = BTreeSet::new();
    for entry in
        fs::read_dir(root).map_err(|_| Error::Evidence("cannot enumerate native prefix".into()))?
    {
        let entry = entry.map_err(|_| Error::Evidence("cannot read native prefix entry".into()))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::Evidence("native prefix name is not UTF-8".into()))?;
        let ordinal = name
            .strip_prefix("call-")
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| name == format!("call-{n:04}") && invoked.contains(n))
            .ok_or_else(|| Error::Evidence("native prefix contains an unexpected call".into()))?;
        if !entry
            .file_type()
            .map_err(|_| Error::Evidence("cannot inspect native call".into()))?
            .is_dir()
            || !seen.insert(ordinal)
        {
            return Err(Error::Evidence(
                "native call is not a unique directory".into(),
            ));
        }
        let mut entries = 0;
        let mut call_bytes = 0_u64;
        walk(
            root,
            Path::new(&name),
            &anchor,
            &mut entries,
            &mut call_bytes,
            0,
            raw_byte_cap,
            &mut retained,
            &mut result,
        )?;
    }
    for (ordinal, (raw, deck)) in returned {
        if !seen.contains(ordinal) {
            return Err(Error::Evidence("returned native call disappeared".into()));
        }
        for (name, expected) in [("trace.raw", raw), ("deck.cir", deck)] {
            let path = format!("call-{ordinal:04}/{name}");
            if !result
                .files
                .iter()
                .any(|row| row["path"] == path && row["sha256"] == expected.as_str())
            {
                return Err(Error::Evidence(
                    "native raw or deck changed after its checked return".into(),
                ));
            }
        }
    }
    // A recorded failure keeps its deck and exactly its observed raw, or no raw.
    for (ordinal, call) in failed {
        let file = |name: &str| {
            let path = format!("call-{ordinal:04}/{name}");
            result
                .files
                .iter()
                .find(|row| row["path"] == path)
                .map(|row| row["sha256"].clone())
        };
        if returned.contains_key(ordinal)
            || !seen.contains(ordinal)
            || file("deck.cir") != Some(call.deck.as_str().into())
            || file("trace.raw") != call.raw.as_ref().map(|raw| raw.as_str().into())
        {
            return Err(Error::Evidence(
                "a recorded failed native call changed after its check".into(),
            ));
        }
    }
    for (path, before) in retained {
        if signature(&path)? != before {
            return Err(Error::Evidence("native tree changed during closure".into()));
        }
    }
    if ReadAnchor::open(root)?.directory_identity()? != anchor.directory_identity()? {
        return Err(Error::Evidence("native prefix anchor changed".into()));
    }
    result
        .files
        .sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    result.directories.sort();
    Ok(result)
}

fn walk(
    root: &Path,
    relative: &Path,
    anchor: &ReadAnchor,
    count: &mut usize,
    call_bytes: &mut u64,
    depth: usize,
    raw_byte_cap: usize,
    retained: &mut Vec<(PathBuf, Vec<u64>)>,
    result: &mut NativeClosure,
) -> Result<()> {
    *count += 1;
    if *count > 128 || depth > 12 {
        return Err(Error::Evidence("native tree exceeds closure bounds".into()));
    }
    let path = root.join(relative);
    retained.push((path.clone(), signature(&path)?));
    let name = relative
        .to_str()
        .ok_or_else(|| Error::Evidence("native closure path is not UTF-8".into()))?;
    if fs::symlink_metadata(&path)
        .map_err(|_| Error::Evidence("native entry disappeared".into()))?
        .is_dir()
    {
        result.directories.push(name.to_owned());
        for entry in fs::read_dir(&path)
            .map_err(|_| Error::Evidence("cannot enumerate native directory".into()))?
        {
            let entry =
                entry.map_err(|_| Error::Evidence("cannot read native directory".into()))?;
            walk(
                root,
                &relative.join(entry.file_name()),
                anchor,
                count,
                call_bytes,
                depth + 1,
                raw_byte_cap,
                retained,
                result,
            )?;
        }
    } else {
        // Staging left by a failed child is retained under its original 64 MiB
        // cap; successful children have already removed only checked staging.
        let cap = if relative.file_name() == Some(std::ffi::OsStr::new("trace.raw")) {
            raw_byte_cap
        } else {
            64 * 1024 * 1024
        };
        let length = fs::symlink_metadata(&path)
            .map_err(|_| Error::Evidence("native closure entry disappeared".into()))?
            .len();
        *call_bytes = call_bytes
            .checked_add(length)
            .ok_or_else(|| Error::Evidence("native closure bytes overflow".into()))?;
        if *call_bytes > 100 * 1024 * 1024 {
            return Err(Error::Evidence(
                "native closure exceeds one call's raw, deck, temporary and staging reservations"
                    .into(),
            ));
        }
        let bytes = anchor.read(relative, cap)?;
        result
            .files
            .push(json!({"path":name,"byte_len":bytes.len(),"sha256":content_digest(&bytes)}));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        os::unix::fs::symlink,
        sync::atomic::{AtomicU64, Ordering},
    };
    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "droop-native-closure-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&p).unwrap();
            Self(fs::canonicalize(p).unwrap())
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    #[test]
    fn closes_actual_bytes_and_empty_directories_and_refuses_changed_raw_or_extra_calls() {
        let root = Root::new();
        let call = root.0.join("call-0000");
        fs::create_dir(&call).unwrap();
        fs::create_dir(call.join("empty")).unwrap();
        fs::write(call.join("trace.raw"), b"software raw").unwrap();
        fs::write(call.join("deck.cir"), b"software deck").unwrap();
        let invoked = BTreeSet::from([0]);
        let returned = BTreeMap::from([(
            0,
            (
                content_digest(b"software raw"),
                content_digest(b"software deck"),
            ),
        )]);
        let c = close(
            &root.0,
            &invoked,
            &returned,
            &BTreeMap::new(),
            32 * 1024 * 1024,
        )
        .unwrap();
        assert_eq!(c.files.len(), 2);
        assert_eq!(c.directories.len(), 2);
        fs::write(call.join("trace.raw"), b"changed raw").unwrap();
        assert!(close(
            &root.0,
            &invoked,
            &returned,
            &BTreeMap::new(),
            32 * 1024 * 1024
        )
        .is_err());
        fs::write(call.join("trace.raw"), b"software raw").unwrap();
        fs::create_dir(root.0.join("call-0001")).unwrap();
        assert!(close(
            &root.0,
            &invoked,
            &returned,
            &BTreeMap::new(),
            32 * 1024 * 1024
        )
        .is_err());
    }
    #[test]
    fn a_recorded_failed_call_must_keep_its_deck_and_observed_raw() {
        let failed_call = |raw: Option<&[u8]>| super::super::FailedCall {
            deck: content_digest(b"failed deck"),
            raw: raw.map(content_digest),
        };
        let none = BTreeMap::new();
        // With an observed raw.
        let root = Root::new();
        let call = root.0.join("call-0009");
        fs::create_dir(&call).unwrap();
        fs::write(call.join("trace.raw"), b"failed raw").unwrap();
        fs::write(call.join("deck.cir"), b"failed deck").unwrap();
        let invoked = BTreeSet::from([9]);
        let failed = BTreeMap::from([(9, failed_call(Some(b"failed raw")))]);
        let cap = 48 * 1024 * 1024;
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_ok());
        fs::write(call.join("trace.raw"), b"replaced raw").unwrap();
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_err());
        fs::write(call.join("trace.raw"), b"failed raw").unwrap();
        fs::write(call.join("deck.cir"), b"replaced deck").unwrap();
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_err());
        fs::write(call.join("deck.cir"), b"failed deck").unwrap();
        fs::remove_file(call.join("trace.raw")).unwrap();
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_err());
        fs::remove_dir_all(&call).unwrap();
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_err());
        // Without a raw: one must not appear.
        fs::create_dir(&call).unwrap();
        fs::write(call.join("deck.cir"), b"failed deck").unwrap();
        let failed = BTreeMap::from([(9, failed_call(None))]);
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_ok());
        fs::write(call.join("trace.raw"), b"late raw").unwrap();
        assert!(close(&root.0, &invoked, &none, &failed, cap).is_err());
    }
    #[test]
    fn rejects_file_links_and_directory_links_without_following() {
        let root = Root::new();
        let call = root.0.join("call-0000");
        fs::create_dir(&call).unwrap();
        fs::write(call.join("data"), b"software").unwrap();
        symlink("data", call.join("linked")).unwrap();
        assert!(close(
            &root.0,
            &BTreeSet::from([0]),
            &BTreeMap::new(),
            &BTreeMap::new(),
            32 * 1024 * 1024
        )
        .is_err());
        fs::remove_file(call.join("linked")).unwrap();
        fs::hard_link(call.join("data"), call.join("hard-linked")).unwrap();
        assert!(close(
            &root.0,
            &BTreeSet::from([0]),
            &BTreeMap::new(),
            &BTreeMap::new(),
            32 * 1024 * 1024
        )
        .is_err());
        fs::remove_file(call.join("hard-linked")).unwrap();
        symlink(".", call.join("loop")).unwrap();
        assert!(close(
            &root.0,
            &BTreeSet::from([0]),
            &BTreeMap::new(),
            &BTreeMap::new(),
            32 * 1024 * 1024
        )
        .is_err());
    }
}
