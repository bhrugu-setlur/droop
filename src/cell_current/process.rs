use super::inputs::{verify_r2_direct_device_closure, verify_snapshot_inputs};
use super::types::{
    CalibrationGrid, InputManifest, NativeAttemptIssueStatus, ReferenceProfile, RelativePath,
    RunLimits, Sha256, SourceEntry, StagedNativeSourceIndex, UpstreamIssueStatus,
};
use super::{Error, Result};
use sha2::{Digest, Sha256 as DigestSha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(unix)]
use std::{
    os::unix::{fs::OpenOptionsExt, io::AsRawFd, process::CommandExt},
    process::Command,
    sync::atomic::AtomicBool as StdAtomicBool,
    thread::JoinHandle,
};

const PROCESS_POLL_INTERVAL: Duration = Duration::from_millis(5);
const RAW_FILE_NAME: &str = "trace.raw";
const DECK_FILE_NAME: &str = "deck.cir";
const MAX_NATIVE_DECK_BYTES: usize = 1024 * 1024;
const PRIVATE_HOME_NAME: &str = ".powerscope-cell-home";
const PRIVATE_TMP_NAME: &str = ".powerscope-cell-tmp";
const MAX_STAGED_NATIVE_SOURCE_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_STAGED_NATIVE_SOURCE_TREE_BYTES: u64 = 64 * 1024 * 1024;

/// A native resource clock must count host sleep. Rust's `Instant` does not
/// promise that, and Darwin's implementation stops during system suspension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct NativeWallInstant(Duration);

impl NativeWallInstant {
    fn now() -> Result<Self> {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            #[cfg(target_os = "macos")]
            let clock = libc::CLOCK_MONOTONIC_RAW;
            #[cfg(target_os = "linux")]
            let clock = libc::CLOCK_BOOTTIME;
            let mut value = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            // SAFETY: value is a writable timespec; these nonsettable clocks
            // include suspension on their respective operating systems.
            if unsafe { libc::clock_gettime(clock, &mut value) } != 0 {
                return Err(process_error(format!(
                    "could not read native wall clock: {}",
                    io::Error::last_os_error()
                )));
            }
            let seconds = u64::try_from(value.tv_sec)
                .map_err(|_| process_error("native wall clock returned negative seconds"))?;
            let nanoseconds = u32::try_from(value.tv_nsec)
                .ok()
                .filter(|value| *value < 1_000_000_000)
                .ok_or_else(|| process_error("native wall clock returned invalid nanoseconds"))?;
            Ok(Self(Duration::new(seconds, nanoseconds)))
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            // Synthetic orchestration remains portable. The actual native
            // process boundary below refuses platforms without this clock.
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(Self)
                .map_err(|_| process_error("native wall clock precedes its epoch"))
        }
    }

    fn checked_add(self, duration: Duration) -> Option<Self> {
        self.0.checked_add(duration).map(Self)
    }

    fn checked_duration_since(self, earlier: Self) -> Option<Duration> {
        self.0.checked_sub(earlier.0)
    }

    fn elapsed_at(self, now: Self) -> Result<Duration> {
        now.checked_duration_since(self)
            .ok_or_else(|| process_error("native wall clock moved backwards"))
    }

    fn observe_elapsed(self, previous: &mut Self, now: Self) -> Result<Duration> {
        if now < *previous {
            return Err(process_error("native wall clock moved backwards"));
        }
        let elapsed = self.elapsed_at(now)?;
        *previous = now;
        Ok(elapsed)
    }
}

/// Keep cancellation callbacks alive until the owned child and terminal
/// publication have finished. Callbacks only set an atomic; containment remains
/// in the normal bounded process loop.
pub(crate) struct NativeInterruptGuard {
    interrupted: Arc<AtomicBool>,
    registrations: Vec<signal_hook::SigId>,
}

impl NativeInterruptGuard {
    pub(crate) fn register() -> Result<Self> {
        let mut guard = Self {
            interrupted: Arc::new(AtomicBool::new(false)),
            registrations: Vec::new(),
        };
        for signal in [
            signal_hook::consts::SIGINT,
            signal_hook::consts::SIGTERM,
            signal_hook::consts::SIGHUP,
        ] {
            let registration = signal_hook::flag::register(signal, Arc::clone(&guard.interrupted))
                .map_err(|_| process_error("could not register native readiness cancellation"))?;
            guard.registrations.push(registration);
        }
        Ok(guard)
    }

    pub(crate) fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.interrupted)
    }
}

impl Drop for NativeInterruptGuard {
    fn drop(&mut self) {
        for registration in self.registrations.drain(..) {
            signal_hook::low_level::unregister(registration);
        }
    }
}
const REVIEWED_R2_INPUT_MANIFEST_SHA256: &str =
    "7fe7d6a8f9a9e8bb0dc967eb758fb16f7114daf50695f1c7e78454fb64866a7f";
const REVIEWED_R2_PROFILE_SHA256: &str =
    "78c0e039c779a84d83f6b451d674895260007896489d241d12aa2b0d488aee88";
pub(crate) const AMENDED_R2_INPUT_MANIFEST_SHA256: &str =
    "3305537660fca7c84cbfbb3ad9e040891ebc27393614b5139f3e8f5b8d3579e4";
pub(crate) const AMENDED_R2_PROFILE_SHA256: &str =
    "a17b332cf764b6509a078864217671d1d3c55c15b5fcf4842fe52f6198c445da";
pub(crate) const SETTLING_R2_PROFILE_SHA256: &str =
    "2e06f8f415cc1fa9b9452ff4fe1450ce1892c8491c46e91bdd4cf7f241e292c8";
pub(crate) const CALIBRATION_R2_INPUT_SHA256: &str =
    "079305df3531e00ff2daae499ad42e24826a5f117af325f5e591624b997a25a3";
/// Calibration manifest with the uniform-sixths 7 x 7 grid and its scaled
/// call, wall-time and storage ceilings; sources, cells and events are unchanged.
pub(crate) const CALIBRATION_FINE_GRID_R2_INPUT_SHA256: &str =
    "f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd";
/// `input-manifest-r2-calibration-uneven-grid.json`: the fine-grid manifest
/// with the uneven grid and provisional calibration limits (the run plan sets
/// the final ones).
pub(crate) const CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256: &str =
    "4ab6dd85372e8321859511cda222461752743c54135714c696693f01b6635de8";
/// `input-manifest-r2-calibration-uneven-refined.json`: the uneven-grid
/// manifest with the refined grid and its request limit, nothing else.
pub(crate) const CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256: &str =
    "8182cf6035436b57b32c8e47e3f64987047f605e268d12089dbd112c828ccb74";

/// An exact calibration manifest. Each profile embeds one of these hashes, so
/// a profile hash below selects its manifest and grid as well. Only the
/// uneven-grid profile embeds the uneven manifest; it selects recipes through
/// its candidate54 base identity.
pub(crate) fn calibration_r2_input_hash(sha256: &str) -> bool {
    sha256 == CALIBRATION_R2_INPUT_SHA256
        || sha256 == CALIBRATION_FINE_GRID_R2_INPUT_SHA256
        || sha256 == CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256
        || sha256 == CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256
}
pub(crate) const CALIBRATION_R2_PROFILE_SHA256: &str =
    "06b13e193081e57fd501461e46c8b334e49263c1f22770c04a822948cba991cd";

pub(crate) const CALIBRATION_GRID_R2_PROFILE_SHA256: &str =
    "3e8e433ea0c42f1d473d0a374a7f506ec54a0c78cab57f7f1878947085edfb97";

pub(crate) const CALIBRATION_BREAKPOINT_R2_PROFILE_SHA256: &str =
    "f629ce6b10047890137a81b59cb12010b5e5e333859ad6b76e41b653303c26a3";

pub(crate) const CALIBRATION_PRECISION_R2_PROFILE_SHA256: &str =
    "6bd1ca9e0ab85d38ce768854e2926fd5b1410ee7c11e2e12cdc6fac7ddabd3e9";

pub(crate) const CALIBRATION_CHARGE_R2_PROFILE_SHA256: &str =
    "e764c2d3388b1b18aeeba87e079a504c4759e283fcff1f29ce52c66c8ff88b03";

pub(crate) const CALIBRATION_DISCONTINUOUS_R2_PROFILE_SHA256: &str =
    "fea7d239d7b6f74a647d716311cca7194dcdab490a7e6b30b6be803cc301f677";

pub(crate) const CALIBRATION_DISCONTINUOUS_NEWTON_R2_PROFILE_SHA256: &str =
    "ddf3c44fe0ff22c07bac892ceb89fd6c5038873de352c7ee1e53c2e568bb0d72";

pub(crate) const CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256: &str =
    "141c134c337acc9bf4d84cb3ca3f4525edd270bbda39597f8d0cf68556c261f7";

pub(crate) const CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256: &str =
    "14909a6b48ee79b5bd816d93d351d9c374f80457f7617390437214e16279b711";

pub(crate) const CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256: &str =
    "26e3234c82f39634f9476ef19aed19c2c41274e916792c45b00f9a81834f333a";

pub(crate) const CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256: &str =
    "c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff";

pub(crate) const CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256: &str =
    "53fc943aeb22f9ea58834677ecbc23a1c89276a0ed0145877f03d4c47d226962";

pub(crate) const CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256: &str =
    "f7fa111fb0e2a5c5d0cc953574c1ce06ee3e3c0c338cea4cd5376c84fb66bef3";

pub(crate) const CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256: &str =
    "4be593f462b212f37b246471398f87cc130972d5c6c46cb4040e1e0fe8b91bf4";

pub(crate) const CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256: &str =
    "9b29f1b8a6b92ddd9975434369d15b4dd0dce9fe9f234e7b1bcb59aa732cb0ff";

pub(crate) const CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256: &str =
    "2b6d50d1d0511764f0f333c4a9b83339b04535d4c33b8e6b1c2ae33a7e592c80";

pub(crate) const CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256: &str =
    "0248aead6e10243fa352edd6c627d55adb4a892e6ce42c1374c94967650955d2";

pub(crate) const CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256: &str =
    "469246cc6c27c9f0fd7e889d95b57aae90b1490f7ad9dfd6d90c888123d74083";

pub(crate) const CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256: &str =
    "70b624bf189b2eba8ac2d2feaddaa579363c07cd7d2ae69523d29c0832c7650c";

pub(crate) const CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256: &str =
    "8729784c121f5a7ae8c5a506167cbadc9a26ca1fe6e6cac35a8e511a3a1d439c";

pub(crate) const CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256: &str =
    "c358e4ed7cc306ca6f94d1dff5617c07a025e5b95fc4a1bbc71f87e0fe50afdd";

pub(crate) const CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256: &str =
    "df0cde7e1f28dc14f465507581a0acb32288279df4c2f8371661bdc5d1347ebb";

pub(crate) const CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256: &str =
    "5212ab4387e328a36cc34bac172b65b5e9e8d10d2563c8ffe5db0b0fdeb0109b";

pub(crate) const CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256: &str =
    "52461f46ed9b3d63422d7bab74ea7849218b9b0dec47a205bafea03f5e55e79e";

pub(crate) const CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256: &str =
    "1d3c4a6b37931ac16ba7f3702793fb4c6610494fa6864a468b0c0dc65baa0895";
/// Uniform timestep refinement; representation and all numerical budgets are unchanged.
pub(crate) const CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256: &str =
    "307e0510f636b33eb2255e0eb6aae142712c95a962a35832f66d4d6d0b1120cb";
/// Exact first-order native experiment; older profiles keep their integration policy.
pub(crate) const CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256: &str =
    "82a18c19f4f6f75acd14b58520f2f04c4a4cb4376f5ce8be28e73d213d73933d";

pub(crate) const CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256: &str =
    "39646389aa5e1f7b9bcad6f5d3a71494dd02646146e913f6fee7bff1fa0724dc";

/// Exact second-order trapezoidal calibration experiment.
pub(crate) const CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256: &str =
    "6f9df27fa524737022114d4cf0f007ef7c2bd2a006c3f9258b94c5c5a6666d89";

/// Uniform damping experiment; the weight is bound to observed native options.
pub(crate) const CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256: &str =
    "821cd5bcee9b47d39fef5d4676bbac08ffdbebce108d3611e2818410f951a4de";

/// Attempt 28's Gear-2 numerical settings with two-worker failure collection and
/// a 120-second calibration child limit. No damping or maximum-order option.
pub(crate) const CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256: &str =
    "3247a2b96f706812b7c4f9b7ed5b7527ca888266fcd4f7ef316874ac1c77448e";

/// The parallel Gear-2 profile plus unmatched-jump timing alignment. Rendered
/// decks, limits and every other comparison rule are those of the Gear-2 profile.
pub(crate) const CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256: &str =
    "91e1934d6cd2bb7faadc3d37b1adb568a6bc98b62bdca3f616d307d57f92ad42";

/// The unmatched-alignment profile plus timing landmarks for fast changes wider
/// than the jump support. Decks, limits and every other rule are unchanged.
pub(crate) const CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256: &str =
    "34203ef00e88c8d4ea9848e86ede04a187f58622a20577894895271f3f8fed5c";

/// Independent half-amplitude timestamps for paired raw features; all simulator
/// settings and numerical budgets are inherited from the wide-feature profile.
pub(crate) const CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256: &str =
    "c9f0d2c88965dce0677b415677494c1dcce507ac021eddf7cba9a91ecbfd35e5";
/// Uniform charge floor verified by the two-condition refinement diagnostic.
pub(crate) const CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256: &str =
    "95f407c1c35372003166634cf5aa6bdd284d6bad27621f94805253ae2246d2f4";
/// Equal 5e-22 C charge tolerance at all three levels (attempt 32's schedule with the
/// finest level raised from 2.5e-22); predicted 756/756 by the saved-trace prescreen.
pub(crate) const CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256: &str =
    "bf58a418e406354edee1ca189162d59d109c83b180a211f741c507ac1fcfc151";
/// The 5e-22 profile bound to the fine-grid manifest. Its only byte change is
/// that binding; every simulator setting and numerical limit is inherited.
pub(crate) const CALIBRATION_FINE_GRID_R2_PROFILE_SHA256: &str =
    "9c029cf799ce753926bc3103c93decf19264163a607203e021fdf9b86d987c58";
/// Fine-grid iteration allowance after attempt 38's input-corner nonconvergence.
/// Charge tolerances, comparison rules and native resource caps stay unchanged.
pub(crate) const CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256: &str =
    "4cec578e790115fb1f4114b1a8843dd5ecf431285769927d5f79d210597e1f51";
/// Uniform 10 fs source-corner spacing, verified by the complete-condition pilot.
pub(crate) const CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256: &str =
    "511209026affbaab8f1aac43f1ad92790ab958d92122a46a1c3dd8b351c8fcc9";

/// Uniform 20 fs source-corner spacing, verified by the 48-condition screen.
pub(crate) const CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256: &str =
    "c880dfea57d11dc56636e187ca13cdf0de56db0313b5a3b2f9a7471e43109237";

/// Recovery settings after calibration-only diagnosis; earlier profiles stay fixed.
pub(crate) const CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256: &str =
    "6a6f10a9c3b5630a3b1bb401ca009894bc3d30978cd91cc68ba7de47b9e7a7b8";

/// Successor charge setting after additional input-corner regression diagnoses.
pub(crate) const CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256: &str =
    "f66ffb6d3a154a6ca490f5904e451a27516f606ddfbdd3b38ef5829126cad3ca";

/// Fixed cell-based solver/precision policy; prior profiles stay byte-identical.
pub(crate) const CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256: &str =
    "335f1a3a7c2d022df61d3122b34031f63103abb00ed7582c21f647c445339982";

/// Calibration-only NAND charge floor; other cells retain the prior policy.
pub(crate) const CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256: &str =
    "91c2266102b1068b836c69e113b0f248bb6eaf4a2bc19f6169b1ccd46b6ebb22";
pub(crate) const CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256: &str =
    "27ae17e0b13f13044de0e88b2a864912cb1baab534ff3ff42fd63ee48c2da06a";
/// Run-44 numerics with four workers and in-attempt reuse of byte-identical decks.
pub(crate) const CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256: &str =
    "ab9b99c12c18190ff4fa40ebcf2cf731bd2a6fa83103c0640fbd73a42342f12a";
/// Calibration-only multiplexer charge tolerance; comparison rules are unchanged.
pub(crate) const CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256: &str =
    "7dd4f144af628b32bdedb7acf58da5462409b8da4e3773bc8af95216bcd44b0b";

/// Exact profile selecting isolated-crossing timing and the mux charge setting.
pub(crate) const CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256: &str =
    "ac65277c420207e6bf7f10c1eee9113c453acf77d0b021402a6ecba1d9b02026";
/// Mux-timing numerics with the pooled execution and in-attempt deck reuse.
pub(crate) const CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256: &str =
    "f97bccf7108ba84ff51f2b117d130be02ddd2646f5fddbbcd91df404b783ecc4";
/// Mux-timing-fast numerics plus the KLU solver for the clock buffer.
pub(crate) const CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256: &str =
    "b15d9cd55dc3d2fa151ddb2ee99b5f3c330d0cafc8f8e22b552f117639a52a9b";
/// Fixed clock-buffer charge floor with tighter voltage convergence.
pub(crate) const CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256: &str =
    "c6e8fb4f5071a177a83344c6b04ca4b19a2ebffe3639cea50c299232a1a9ee5a";
/// Clock-buffer recovery numerics with a fixed 4e-22 C flip-flop charge floor.
pub(crate) const CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256: &str =
    "9a2324232959101d1a8b58410ff54ad89a7eac74fedcdcd054af01043d383b07";
pub(crate) const CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256: &str =
    "172988506466f8bb58043ae08c35096bdd37113b2e688193638d3ea908e1c9b2";

/// Fixed EDF charge floor and source-knot spacing; comparison limits are unchanged.
pub(crate) const CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256: &str =
    "c7236df2bc20fcc470b6cbe57a176178f3be4339857a1bc48b0fc589cccf6926";

/// Fixed EDF charge floor with source spacing aligned to the finest maximum step.
pub(crate) const CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256: &str =
    "b9d133b2bc84e27f68a26e38f586135fba2f796d6f9e22b663b71e693356524b";

/// Fixed EDF charge floor with source spacing equal to half the finest maximum step.
pub(crate) const CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256: &str =
    "8ae904f47b46ab245d6b475ae9ef90f80b260ffcf677e2e7e7244d3719076e82";

/// Tighter fixed EDF charge floor at the retained half-step source spacing.
pub(crate) const CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256: &str =
    "22a7b9678085084a0bbbc58277deaba0e32a2f73a47cac2e1310650cb145cb21";

/// Fixed 24-case settling diagnostic; full calibration admission is forbidden.
pub(crate) const LONG_PREPARATION_DIAGNOSTIC_PROFILE_SHA256: &str =
    "d23de4f0f7e7c232682b66148dd07fb37d351e64e474efebb56818bbf7e256eb";

/// Separate full-grid candidate; the diagnostic profile remains inadmissible.
pub(crate) const CALIBRATION_LONG_PREPARATION_PROFILE_SHA256: &str =
    "e075447374ab8d80910662e44aa2bd291b74f00ad98ee408506ec09e43fd2211";

/// Approved exact candidate: tighter EDF switching charge floor, unchanged controls.
pub(crate) const CALIBRATION_LONG_PREPARATION_EDF_PRECISION_PROFILE_SHA256: &str =
    "6707dedbaf8b55040e3c7f6faa6db69358f0b651c17d83c6cb657c7f79a86ff3";

/// Exact promotion of the passing half-charge/62.5 fs arm; gates stay unchanged.
pub(crate) const CALIBRATION_SOURCE_POINT_PROFILE_SHA256: &str =
    "9d7a3625d155309b08d8a3df77637a53c41bdb6677e047bb46604c9388e26507";

/// Namespace-only promotion of the passing five-case quarter-charge/125 fs setting.
pub(crate) const CALIBRATION_SOURCE_POINT_QUARTER_PROFILE_SHA256: &str =
    "2e10a1cc78a4275e989b43731126056309300610e4cfd6340c2d2b41d97c3637";

/// Promotion of the complete five-pass cell-scoped TRTOL recipe.
pub(crate) const CALIBRATION_CELL_TRUNCATION_PROFILE_SHA256: &str =
    "b2e00bc908409c83a607acc8e9d4d239f742ff7647e5543f246bce72b80abbd3";

/// Separate promotion of the six-pass clock-three-quarter/EDF-half recipe.
pub(crate) const CALIBRATION_CLOCK_TRUNCATION_PROFILE_SHA256: &str =
    "b6225d8598cb51b41c821797b2b4452b69f313ea1682ea4364e294056abe4644";

/// Exact promotion of the independently reviewed seven-pass clock recipe.
pub(crate) const CALIBRATION_CLOCK_BALANCE_PROFILE_SHA256: &str =
    "26d18345f798a96e631e52f4815dd201f134aa1a68c8eb841fbcff988134d5f5";

/// Exact production promotion of the sealed 101-condition midpoint recipe.
pub(crate) const CALIBRATION_CLOCK_SELECTIVE_MIDPOINT_PROFILE_SHA256: &str =
    "bf74f2deab9b9c5c2d45414b6df26ff1043c56bf1eac53f30f570892d39c01e7";
pub(crate) const CALIBRATION_NAND_BASELINE_PROFILE_SHA256: &str =
    "e85edc86033eb71bc98be114052e83d6a482bd56f584488c3cf37d4633023d1e";

/// Select only exact-profile spacing; preserve every older profile's waveform.
pub(crate) fn calibration_breakpoint_guard_s(profile: &ReferenceProfile) -> f64 {
    match profile.policy_sha256() {
        CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 => 2e-14,
        CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256 => 4e-14,
        CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => 8e-14,
        CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256 => 1e-14,
        _ => 5e-15,
    }
}

/// Cell-specific knots are selected from validated invocation context. The
/// points stay on the original source segments; transition times do not move.
pub(crate) fn calibration_breakpoint_guard_for_invocation(
    profile: &ReferenceProfile,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<f64> {
    let kind = recipe_kind(kind);
    if calibration_context_policy(profile) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
    }
    if cell == Some(super::Cell::Clkbuf16) {
        match profile.source_point_settings() {
            Some(super::recovery::RecoveryArm::MuxChargeHalfClock62p5fs) => return Ok(6.25e-14),
            Some(super::recovery::RecoveryArm::MuxChargeQuarterClock125fs) => return Ok(1.25e-13),
            _ => {}
        }
    }
    if cell == Some(super::Cell::Edfxtp1) {
        match profile.policy_sha256() {
            CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256 => Ok(4e-14),
            CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256 => Ok(6.25e-14),
            CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => Ok(3.125e-14),
            _ => Ok(calibration_breakpoint_guard_s(profile)),
        }
    } else {
        Ok(calibration_breakpoint_guard_s(profile))
    }
}

/// More Newton iterations at fixed charge tolerance; native wall/output caps stay fixed.
pub(crate) const CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256: &str =
    "850388e70f4358749bfdeacaae24aa751c5e3639765f92febeb79ea4212bc04a";
/// ITL4=1000 at the same charge tolerance; the level-0 screen needed at least 600
/// for events 10 and 18 (slew 2, load 0). Native wall/output caps stay fixed.
pub(crate) const CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256: &str =
    "ed5cfdedaa8de9a6919bf36a8851a8000f8cbf93376fa9612a13c69a30ac9e26";
pub(crate) const CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256: &str =
    "ef39acd198312c8154a50440ece8fe8e098580866b0c980cb3c251b2cd4c4abc";

/// Diagnosis only: attempt 31's damped trapezoidal profile plus both alignment
/// rules, used offline to confirm revision 12 still rejects that attempt's
/// ringing. It is never run natively.
pub(crate) const CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256: &str =
    "8fd901d1f5310d51d3e53d278c05e3eab7e9ff74ce7fd1fa0dd52fc6d48d36fe";

pub(crate) fn calibration_trapezoidal_damping(profile: &ReferenceProfile) -> Option<f64> {
    (calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
        ))
    .then_some(0.495)
}

/// Exact-profile calibration child wall limit in seconds. The manifest's
/// calibration total attempt limit and the readiness/acceptance limits are unchanged.
pub(crate) fn calibration_child_timeout_s(profile: &ReferenceProfile) -> Option<u64> {
    (calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
        ))
    .then_some(120)
}

pub(crate) fn parallel_calibration(profile: &ReferenceProfile) -> bool {
    calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
        )
}

/// Pooled execution: a shared queue of native children, conditions evaluated
/// in windows, and in-attempt reuse of byte-identical decks. Every other
/// parallel profile keeps the reviewed two-call pair protocol.
pub(crate) fn pooled_calibration(profile: &ReferenceProfile) -> bool {
    calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        )
}

/// Concurrent native children for a pooled profile.
pub(crate) const POOLED_CALIBRATION_WORKERS: usize = 4;
/// Conditions held in memory and dispatched together by a pooled profile.
pub(crate) const POOLED_CALIBRATION_WINDOW_CONDITIONS: usize = 8;

/// Bind the native maximum order only for the exact integration experiments.
/// Older profile and approval semantics are unchanged.
pub(crate) fn calibration_maximum_integration_order(profile: &ReferenceProfile) -> Option<i64> {
    #[cfg(test)]
    if let Some(order) = replay_integration_override::get() {
        return Some(order);
    }
    if !calibration_r2_input_hash(profile.input_manifest_sha256().as_str()) {
        return None;
    }
    match profile.policy_sha256() {
        CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
        | CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256 => Some(1),
        CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
        | CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
        | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256 => Some(2),
        _ => None,
    }
}

/// Preserve legacy order rules; the new fixed arm constrains only clock calls.
pub(crate) fn calibration_order_for_invocation(
    profile: &ReferenceProfile,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<Option<i64>> {
    let kind = recipe_kind(kind);
    if profile.clock_selective_midpoint_calibration()
        || matches!(
            profile.full51_precision_arm(),
            Some(
                super::full51_precision::Arm::ClockHalfNoBypassGrid
                    | super::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveFineGrid
                    | super::full51_precision::Arm::ClockSelectiveMidpointGrid
            )
        )
    {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        return Ok(None);
    }
    if matches!(
        profile.full51_precision_arm(),
        Some(
            super::full51_precision::Arm::ClockFirstOrderGrid
                | super::full51_precision::Arm::ClockEulerGrid
        )
    ) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        return Ok((cell == Some(super::Cell::Clkbuf16)).then_some(1));
    }
    if matches!(
        profile.full51_precision_arm(),
        Some(
            super::full51_precision::Arm::ClockSwitchingTrapezoidalGrid
                | super::full51_precision::Arm::ClockMiddleTrapezoidalGrid
        )
    ) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        return Ok((cell == Some(super::Cell::Clkbuf16)
            && kind == Some(super::CaseKind::Calibration))
        .then_some(2));
    }
    Ok(calibration_maximum_integration_order(profile))
}

/// Fixed clock integration arms require canonical calibration context at every
/// settings boundary. Legacy profiles keep their declared level method.
pub(crate) fn calibration_method_for_invocation(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<super::IntegrationMethod> {
    let kind = recipe_kind(kind);
    let declared = profile.level(level)?.integration_method();
    if profile.clock_selective_midpoint_calibration()
        || matches!(
            profile.full51_precision_arm(),
            Some(
                super::full51_precision::Arm::ClockHalfNoBypassGrid
                    | super::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveFineGrid
                    | super::full51_precision::Arm::ClockSelectiveMidpointGrid
            )
        )
    {
        calibration_precision_for_invocation(profile, level, cell, kind)?;
        return Ok(declared);
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::ClockEulerGrid) {
        calibration_precision_for_invocation(profile, level, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) {
            return Ok(super::IntegrationMethod::Trapezoidal);
        }
    }
    if matches!(
        profile.full51_precision_arm(),
        Some(
            super::full51_precision::Arm::ClockSwitchingTrapezoidalGrid
                | super::full51_precision::Arm::ClockMiddleTrapezoidalGrid
        )
    ) {
        calibration_precision_for_invocation(profile, level, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16)
            && kind == Some(super::CaseKind::Calibration)
            && (profile.full51_precision_arm()
                != Some(super::full51_precision::Arm::ClockMiddleTrapezoidalGrid)
                || level == 1)
        {
            return Ok(super::IntegrationMethod::Trapezoidal);
        }
    }
    Ok(declared)
}

/// The separate NAND recovery profile restores the earlier full51 solver
/// tolerance for every NAND role and level. Scientific pass budgets stay fixed.
pub(crate) fn calibration_relative_tolerance_for_invocation(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<f64> {
    let kind = recipe_kind(kind);
    let declared = profile.level(level)?.relative_tolerance();
    if profile.nand_baseline_calibration() {
        calibration_precision_for_invocation(profile, level, cell, kind)?;
        if cell == Some(super::Cell::Nand2_1) {
            return Ok(1e-6);
        }
    }
    Ok(declared)
}

pub(crate) fn calibration_transient_iteration_limit(profile: &ReferenceProfile) -> Option<i64> {
    #[cfg(test)]
    if replay_iteration_override::get().is_some() {
        return replay_iteration_override::get();
    }
    if profile.finite_corner_retention() {
        return Some(1_000_000);
    }
    if calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && profile.policy_sha256() == CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
    {
        return Some(200);
    }
    if calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
        )
    {
        return Some(1000);
    }
    (calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
        ))
    .then_some(100)
}

/// Select the frozen frontend command with canonical case and level context.
/// The sole finest-call exception reproduces a retained passing deck exactly;
/// `None` requires both its command and echo to be absent, not a backend claim.
pub(crate) fn calibration_device_bypass_for_case(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
    case: Option<&super::CaseId>,
) -> Result<Option<bool>> {
    if let Some(pilot) = case.filter(|case| case.kind().is_pilot() && !profile.interior_probe()) {
        calibration_precision_for_case(profile, level, cell, kind, Some(pilot))?;
        // Same as a calibration case of this role away from event 34's
        // retained coordinate, which no pilot event uses.
        let kind = recipe_kind(kind);
        if profile.clock_selective_midpoint_calibration()
            || matches!(
                profile.full51_precision_arm(),
                Some(
                    super::full51_precision::Arm::ClockSelectiveFineGrid
                        | super::full51_precision::Arm::ClockSelectiveMidpointGrid
                )
            )
        {
            return Ok((cell == Some(super::Cell::Clkbuf16)
                && kind == Some(super::CaseKind::Calibration))
            .then_some(false));
        }
        return calibration_device_bypass_for_invocation(profile, cell, kind);
    }
    if profile.uneven_calibration() {
        calibration_precision_for_case(profile, level, cell, kind, case)?;
        // The cell's default switching recipe, as for held-out references:
        // the 7 x 7 grid's retained-deck exception names another point here.
        return Ok((cell == Some(super::Cell::Clkbuf16)
            && recipe_kind(kind) == Some(super::CaseKind::Calibration))
        .then_some(false));
    }
    if profile.proposed_acceptance_reference() {
        calibration_precision_for_case(profile, level, cell, kind, case)?;
        let role = acceptance_recipe_role(cell, kind)?;
        // Inherit the cell's default switching recipe. Calibration's retained
        // coordinate exception has no meaning on the distinct held-out grid.
        return Ok(
            (cell == Some(super::Cell::Clkbuf16) && role == super::CaseKind::Calibration)
                .then_some(false),
        );
    }
    if !profile.clock_selective_midpoint_calibration()
        && !matches!(
            profile.full51_precision_arm(),
            Some(
                super::full51_precision::Arm::ClockSelectiveFineGrid
                    | super::full51_precision::Arm::ClockSelectiveMidpointGrid
            )
        )
    {
        return calibration_device_bypass_for_invocation(profile, cell, kind);
    }
    calibration_precision_for_case(profile, level, cell, kind, case)?;
    let case =
        case.ok_or_else(|| Error::case("selective bypass requires canonical case coordinates"))?;
    let retained_finest =
        case.event().get() == 34 && case.slew_index() == 3 && case.load_index() == 3 && level == 2;
    Ok((cell == Some(super::Cell::Clkbuf16)
        && kind == Some(super::CaseKind::Calibration)
        && !retained_finest)
        .then_some(false))
}

/// The fixed no-bypass arm changes only clock switching calls. Missing context
/// must not silently select the unchanged static-control recipe.
pub(crate) fn calibration_device_bypass_for_invocation(
    profile: &ReferenceProfile,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<Option<bool>> {
    let kind = recipe_kind(kind);
    if profile.clock_selective_midpoint_calibration()
        || matches!(
            profile.full51_precision_arm(),
            Some(
                super::full51_precision::Arm::ClockSelectiveFineGrid
                    | super::full51_precision::Arm::ClockSelectiveMidpointGrid
            )
        )
    {
        return Err(Error::case(
            "selective bypass requires canonical case and level context",
        ));
    }
    if matches!(
        profile.full51_precision_arm(),
        Some(
            super::full51_precision::Arm::ClockNoBypassGrid
                | super::full51_precision::Arm::ClockBypassIterationGrid
                | super::full51_precision::Arm::ClockBypass200kGrid
                | super::full51_precision::Arm::ClockBypass500kGrid
                | super::full51_precision::Arm::ClockBypass750kGrid
                | super::full51_precision::Arm::ClockLevelIterationGrid
                | super::full51_precision::Arm::ClockLevel200kGrid
                | super::full51_precision::Arm::ClockSwitchingTrapezoidalGrid
                | super::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                | super::full51_precision::Arm::ClockSplitNoBypassGrid
                | super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                | super::full51_precision::Arm::ClockSelectiveFineGrid
                | super::full51_precision::Arm::ClockSelectiveMidpointGrid
                | super::full51_precision::Arm::ClockHalfNoBypassGrid
                | super::full51_precision::Arm::ClockMiddleTrapezoidalGrid
        )
    ) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        return Ok((cell == Some(super::Cell::Clkbuf16)
            && kind == Some(super::CaseKind::Calibration))
        .then_some(false));
    }
    Ok(None)
}

/// Both deck rendering and observed-option validation use the same cell- and level-bound cap.
pub(crate) fn calibration_iteration_limit_for_invocation(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<Option<i64>> {
    let kind = recipe_kind(kind);
    // Keep the level in the same canonical context used to render and verify the deck.
    if profile.clock_selective_midpoint_calibration()
        || matches!(
            profile.full51_precision_arm(),
            Some(
                super::full51_precision::Arm::ClockSwitchingTrapezoidalGrid
                    | super::full51_precision::Arm::ClockThreeEighthNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveFineGrid
                    | super::full51_precision::Arm::ClockSelectiveMidpointGrid
                    | super::full51_precision::Arm::ClockHalfNoBypassGrid
                    | super::full51_precision::Arm::ClockMiddleTrapezoidalGrid
            )
        )
    {
        profile.level(level)?;
        calibration_precision_for_invocation(profile, level, cell, kind)?;
        return Ok(Some(1_000_000));
    }
    if matches!(
        profile.full51_precision_arm(),
        Some(
            super::full51_precision::Arm::ClockLevelIterationGrid
                | super::full51_precision::Arm::ClockLevel200kGrid
        )
    ) {
        profile.level(level)?;
        calibration_precision_for_invocation(profile, level, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) && kind == Some(super::CaseKind::Calibration) {
            let middle = if profile.full51_precision_arm()
                == Some(super::full51_precision::Arm::ClockLevel200kGrid)
            {
                200_000
            } else {
                100_000
            };
            return Ok(Some([1_000_000, middle, 1_000_000][level]));
        }
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::ClockBypass750kGrid) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) && kind == Some(super::CaseKind::Calibration) {
            return Ok(Some(750_000));
        }
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::ClockBypass500kGrid) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) && kind == Some(super::CaseKind::Calibration) {
            return Ok(Some(500_000));
        }
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::ClockBypass200kGrid) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) && kind == Some(super::CaseKind::Calibration) {
            return Ok(Some(200_000));
        }
    }
    if profile.full51_precision_arm()
        == Some(super::full51_precision::Arm::ClockBypassIterationGrid)
    {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) && kind == Some(super::CaseKind::Calibration) {
            return Ok(Some(100_000));
        }
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::ClockIterationGrid) {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        if cell == Some(super::Cell::Clkbuf16) {
            return Ok(Some(100_000));
        }
    }
    if profile.recovery_arm().is_some() {
        calibration_precision_for_invocation(profile, 0, cell, kind)?;
        if profile.recovery_arm()
            == Some(super::recovery::RecoveryArm::VoltageHalfClockIterations1000)
            && cell == Some(super::Cell::Clkbuf16)
        {
            return Ok(Some(1000));
        }
    }
    Ok(calibration_transient_iteration_limit(profile))
}

/// Exact-profile execution settings, also checked against retained `option` output.
/// The tuple is charge tolerance (C), voltage tolerance (V), and charge TRTOL.
pub(crate) fn calibration_precision_tolerances(
    profile: &ReferenceProfile,
    level: usize,
) -> Option<(f64, f64, f64)> {
    if !calibration_r2_input_hash(profile.input_manifest_sha256().as_str()) {
        return None;
    }
    let levels = match profile.policy_sha256() {
        CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256 => [
            (2.5e-22, 1e-6, 1.0),
            (2.5e-22, 5e-7, 1.0),
            (2.5e-22, 2.5e-7, 1.0),
        ],
        CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => {
            [(4e-22, 1e-6, 1.0), (4e-22, 5e-7, 1.0), (4e-22, 2.5e-7, 1.0)]
        }
        CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
        | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
        | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256 => [
            (6.25e-23, 1e-6, 1.0),
            (6.25e-23, 5e-7, 1.0),
            (6.25e-23, 2.5e-7, 1.0),
        ],
        // Equal charge tolerance at every level; timestep and voltage levels unchanged.
        CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
        | CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256 => {
            [(5e-22, 1e-6, 1.0), (5e-22, 5e-7, 1.0), (5e-22, 2.5e-7, 1.0)]
        }
        // Request one additional factor-of-two charge refinement at the finest
        // level; both coarser calculations and every comparison limit stay fixed.
        CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256 => [
            (5e-22, 1e-6, 1.0),
            (5e-22, 5e-7, 1.0),
            (1.25e-22, 2.5e-7, 1.0),
        ],
        // Tighten only the coarse charge allowance; retain both finer calculations.
        CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
        | CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
        | CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
        | CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
        | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
        | CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
        | CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
        | CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
        | CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
        | CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256 => [
            (5e-22, 1e-6, 1.0),
            (5e-22, 5e-7, 1.0),
            (2.5e-22, 2.5e-7, 1.0),
        ],
        // Use the full 1 uA * 1 fs dimensional charge allowance, halved per level.
        CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256 => [
            (1e-21, 1e-6, 1.0),
            (5e-22, 5e-7, 1.0),
            (2.5e-22, 2.5e-7, 1.0),
        ],
        // Resolve charge at the fixed 1 fs classification scale instead of the
        // 1 ps maximum timestep: 1 uA * 1 fs / 10, halved at each level.
        CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256 => [
            (1e-22, 1e-6, 1.0),
            (5e-23, 5e-7, 1.0),
            (2.5e-23, 2.5e-7, 1.0),
        ],
        CALIBRATION_PRECISION_R2_PROFILE_SHA256 => [
            (1e-22, 1e-9, 1.0),
            (5e-23, 5e-10, 1.0),
            (2.5e-23, 2.5e-10, 1.0),
        ],
        // Absolute charge allowance = fixed 1 uA reference budget * tmax / 10.
        // This tightens the default charge floor without the preceding run's
        // overly aggressive Newton/charge tolerances at ideal ramp corners.
        CALIBRATION_CHARGE_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_NEWTON_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
        | CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256 => [
            (1e-19, 1e-6, 1.0),
            (5e-20, 5e-7, 1.0),
            (2.5e-20, 2.5e-7, 1.0),
        ],
        _ => return None,
    };
    #[cfg(test)]
    if let Some(charge) = replay_charge_override::get() {
        return levels
            .get(level)
            .map(|&(_, voltage, truncation)| (charge, voltage, truncation));
    }
    levels.get(level).copied()
}

/// Per-cell precision is selected before a simulation, never from its outcome.
pub(crate) fn calibration_precision_for_cell(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
) -> Option<(f64, f64, f64)> {
    // The newer cell policies require a canonical calibration invocation.
    if calibration_context_policy(profile) {
        return None;
    }
    calibration_precision_with_role(profile, level, cell, None)
}

pub(crate) fn calibration_role_policy(profile: &ReferenceProfile) -> bool {
    profile.policy_sha256() == CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
}

fn calibration_context_policy(profile: &ReferenceProfile) -> bool {
    matches!(
        profile.policy_sha256(),
        CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
    )
}

/// The new exact profile requires the canonical invocation's cell and recipe
/// role. Missing or held-out roles cannot silently select switching settings.
pub(crate) fn calibration_precision_for_invocation(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<Option<(f64, f64, f64)>> {
    let kind = recipe_kind(kind);
    if profile.proposed_acceptance_reference() {
        profile.level(level)?;
        let role = acceptance_recipe_role(cell, kind)?;
        return Ok(calibration_precision_with_role(
            profile,
            level,
            cell,
            Some(role),
        ));
    }
    if calibration_context_policy(profile)
        && (cell.is_none()
            || !matches!(
                kind,
                Some(
                    super::CaseKind::Calibration
                        | super::CaseKind::CalibrationInitialControl
                        | super::CaseKind::CalibrationFinalControl
                )
            ))
    {
        return Err(Error::case(
            "cell numerical policy requires a calibration invocation's cell and role",
        ));
    }
    Ok(calibration_precision_with_role(profile, level, cell, kind))
}

/// Resolve a frozen coordinate policy before rendering or accepting runtime options.
/// The split diagnostic preserves the half-truncation controls and selects the
/// fixed switching recipes at declared coordinates and levels, never from a result.
pub(crate) fn calibration_precision_for_case(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
    case: Option<&super::CaseId>,
) -> Result<Option<(f64, f64, f64)>> {
    // A pilot design's profile renders only its own pilot-kind conditions.
    if profile.pilot_reference() && !case.is_some_and(|case| case.kind().is_pilot()) {
        return Err(Error::case(
            "a pilot profile renders only its design's pilot-kind conditions",
        ));
    }
    if let Some(pilot) = case.filter(|case| case.kind().is_pilot() && !profile.interior_probe()) {
        // Pilot cases take their role's calibration recipe. Coordinate
        // overrides name calibration indices of event 34, never a pilot event.
        let expected_cell = super::events::catalogue()
            .into_iter()
            .find(|event| event.id() == pilot.event())
            .map(|event| event.cell());
        let coordinate = (pilot.event().get(), pilot.slew_index(), pilot.load_index());
        if !profile.pilot_reference()
            || kind != Some(pilot.kind())
            || !profile.pilot_coordinates().contains(&coordinate)
            || pilot.event().get() == 34
            || cell.is_none()
            || cell != expected_cell
        {
            return Err(Error::case(
                "pilot recipe requires the pilot profile, a pilot event and its role and cell",
            ));
        }
        return calibration_precision_for_invocation(profile, level, cell, kind);
    }
    if profile.uneven_calibration() {
        let case =
            case.ok_or_else(|| Error::case("uneven-grid recipe requires canonical coordinates"))?;
        let expected = super::events::catalogue()
            .into_iter()
            .find(|event| event.id() == case.event())
            .ok_or_else(|| Error::case("uneven-grid recipe event is outside the catalogue"))?;
        // The interior probe's pilot kinds take their role's recipe here.
        if kind != Some(case.kind())
            || cell != Some(expected.cell())
            || case.kind().is_pilot() != profile.interior_probe()
            || !matches!(
                recipe_kind(Some(case.kind())),
                Some(
                    super::CaseKind::Calibration
                        | super::CaseKind::CalibrationInitialControl
                        | super::CaseKind::CalibrationFinalControl
                )
            )
        {
            return Err(Error::case(
                "uneven-grid recipe requires a calibration case, its role and cell",
            ));
        }
        // The 7 x 7 grid's coordinate overrides name other points on this
        // grid, so each role keeps its default recipe; failed points are
        // recorded and rerun separately.
        let settings = calibration_precision_for_invocation(profile, level, cell, kind)?;
        let Some(rerun) = profile.uneven_rerun() else {
            return Ok(settings);
        };
        // A rerun rung renders only its listed conditions and changes only
        // their switching calls; static controls keep the calibration recipe.
        if !rerun.lists(case) {
            return Err(Error::case(
                "the failed-point rerun renders only its listed conditions",
            ));
        }
        let mut settings = settings
            .ok_or_else(|| Error::case("the failed-point rerun requires a precision recipe"))?;
        if case.kind() == super::CaseKind::Calibration {
            settings.1 *= rerun.rung.voltage_scale;
            settings.2 *= rerun.rung.truncation_scale;
        }
        return Ok(Some(settings));
    }
    let mut settings = calibration_precision_for_invocation(profile, level, cell, kind)?;
    if profile.proposed_acceptance_reference() {
        let case =
            case.ok_or_else(|| Error::case("acceptance recipe requires canonical coordinates"))?;
        let expected = super::events::catalogue()
            .into_iter()
            .find(|event| event.id() == case.event())
            .ok_or_else(|| Error::case("acceptance recipe event is outside the catalogue"))?;
        if kind != Some(case.kind()) || cell != Some(expected.cell()) {
            return Err(Error::case(
                "acceptance recipe case, role and cell do not match",
            ));
        }
        // This independently identified recipe has no calibration-coordinate
        // overrides. Held-out indices must never select old grid exceptions.
        // A held-out retry scales only the event call's tolerances, as the
        // failed-point rerun does for calibration switching calls.
        if let Some(rung) = profile.acceptance_retry() {
            if case.kind() == super::CaseKind::HeldOut {
                let settings = settings
                    .as_mut()
                    .ok_or_else(|| Error::case("a held-out retry requires a precision recipe"))?;
                settings.1 *= rung.voltage_scale;
                settings.2 *= rung.truncation_scale;
            }
        }
        return Ok(settings);
    }
    let arm = profile.full51_precision_arm();
    let production = profile.clock_selective_midpoint_calibration();
    if production
        || matches!(
            arm,
            Some(
                super::full51_precision::Arm::ClockSplitNoBypassGrid
                    | super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                    | super::full51_precision::Arm::ClockSelectiveFineGrid
                    | super::full51_precision::Arm::ClockSelectiveMidpointGrid
            )
        )
    {
        profile.level(level)?;
        let case =
            case.ok_or_else(|| Error::case("split precision requires canonical case coordinates"))?;
        if kind != Some(case.kind())
            || (!production
                && !arm.unwrap().coordinates().contains(&(
                    case.event().get(),
                    case.slew_index(),
                    case.load_index(),
                )))
            || !matches!(
                case.kind(),
                super::CaseKind::Calibration
                    | super::CaseKind::CalibrationInitialControl
                    | super::CaseKind::CalibrationFinalControl
            )
        {
            return Err(Error::case(
                "split precision requires the fixed calibration case and role",
            ));
        }
        profile.event_grid(case.event())?;
        let expected_cell = super::events::catalogue()
            .into_iter()
            .find(|event| event.id() == case.event())
            .ok_or_else(|| Error::case("split precision event is outside the canonical catalogue"))?
            .cell();
        if cell != Some(expected_cell) {
            return Err(Error::case(
                "split precision cell does not match the canonical event",
            ));
        }
        let prior_override = case.slew_index() == 2 && case.load_index() == 6;
        let coarse_override = (production
            || matches!(
                arm,
                Some(
                    super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                        | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                        | super::full51_precision::Arm::ClockSelectiveFineGrid
                        | super::full51_precision::Arm::ClockSelectiveMidpointGrid
                )
            ))
            && case.slew_index() == 3
            && case.load_index() == 1
            && level == 0;
        let finest_override = (production
            || matches!(
                arm,
                Some(
                    super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                        | super::full51_precision::Arm::ClockSelectiveFineGrid
                        | super::full51_precision::Arm::ClockSelectiveMidpointGrid
                )
            ))
            && case.slew_index() == 3
            && case.load_index() == 3
            && level == 2;
        let midpoint_override = (production
            || arm == Some(super::full51_precision::Arm::ClockSelectiveMidpointGrid))
            && case.slew_index() == 5
            && case.load_index() == 1
            && level == 1;
        if case.event().get() == 34
            && case.kind() == super::CaseKind::Calibration
            && (prior_override || coarse_override || finest_override || midpoint_override)
        {
            settings
                .as_mut()
                .ok_or_else(|| Error::case("split precision policy is absent"))?
                .2 = if (production
                || matches!(
                    arm,
                    Some(
                        super::full51_precision::Arm::ClockSelectiveFineGrid
                            | super::full51_precision::Arm::ClockSelectiveMidpointGrid
                    )
                ))
                && finest_override
            {
                0.625
            } else {
                0.375
            };
        }
    }
    Ok(settings)
}

/// The matrix solver (true: KLU) for one canonical invocation. Only a rerun
/// rung that switches the solver changes the cell's fixed choice, and only
/// for switching calls of its listed conditions.
pub(crate) fn calibration_klu_for_case(
    profile: &ReferenceProfile,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
    case: Option<&super::CaseId>,
) -> Result<bool> {
    let fixed = profile.klu_cell(cell);
    if let Some(rung) = profile.acceptance_retry() {
        calibration_precision_for_case(profile, 0, cell, kind, case)?;
        return Ok(
            if rung.switch_matrix_solver && kind == Some(super::CaseKind::HeldOut) {
                !fixed
            } else {
                fixed
            },
        );
    }
    let Some(rerun) = profile.uneven_rerun() else {
        return Ok(fixed);
    };
    // Checks the rerun context exactly as rendering does.
    calibration_precision_for_case(profile, 0, cell, kind, case)?;
    Ok(
        if rerun.rung.switch_matrix_solver && kind == Some(super::CaseKind::Calibration) {
            !fixed
        } else {
            fixed
        },
    )
}

/// Pilot runs use the calibration recipe of the same role.
fn recipe_kind(kind: Option<super::CaseKind>) -> Option<super::CaseKind> {
    kind.map(|kind| match kind {
        super::CaseKind::Pilot => super::CaseKind::Calibration,
        super::CaseKind::PilotInitialControl => super::CaseKind::CalibrationInitialControl,
        super::CaseKind::PilotFinalControl => super::CaseKind::CalibrationFinalControl,
        other => other,
    })
}

fn acceptance_recipe_role(
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Result<super::CaseKind> {
    if cell.is_none() {
        return Err(Error::case("acceptance recipe requires a canonical cell"));
    }
    match kind {
        Some(super::CaseKind::HeldOut) => Ok(super::CaseKind::Calibration),
        Some(super::CaseKind::HeldOutInitialControl) => {
            Ok(super::CaseKind::CalibrationInitialControl)
        }
        Some(super::CaseKind::HeldOutFinalControl) => Ok(super::CaseKind::CalibrationFinalControl),
        _ => Err(Error::case(
            "acceptance reference profile requires a held-out role",
        )),
    }
}

fn calibration_precision_with_role(
    profile: &ReferenceProfile,
    level: usize,
    cell: Option<super::Cell>,
    kind: Option<super::CaseKind>,
) -> Option<(f64, f64, f64)> {
    let mut settings = calibration_precision_tolerances(profile, level)?;
    if profile.cell_numerical_policy() && cell == Some(super::Cell::Edfxtp1) {
        settings.0 = if profile.policy_sha256()
            == CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
        {
            2e-20
        } else if matches!(
            profile.policy_sha256(),
            CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
        ) {
            4e-20
        } else if profile.policy_sha256()
            == CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            || (calibration_role_policy(profile)
                && matches!(
                    kind,
                    Some(
                        super::CaseKind::CalibrationInitialControl
                            | super::CaseKind::CalibrationFinalControl
                    )
                ))
        {
            4e-22
        } else {
            2e-22
        };
    }
    // CKTterr multiplies the charge floor by RELTOL. Keep this fixed by cell
    // and exact profile so corner steps avoid roundoff without changing gates.
    if cell == Some(super::Cell::Nand2_1) {
        match profile.policy_sha256() {
            CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256 => settings.0 = 4e-18,
            CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256 => settings.0 = 4e-20,
            _ => {}
        }
    }
    if matches!(
        profile.policy_sha256(),
        CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
    ) && cell == Some(super::Cell::Mux2_2)
    {
        settings.0 = 8e-22;
    }
    if matches!(
        profile.policy_sha256(),
        CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
            | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
    ) && cell == Some(super::Cell::Clkbuf16)
    {
        // The charge floor avoids roundoff-driven tiny steps; tighter voltage
        // convergence resolves the remaining adjacent-level curve differences.
        settings.0 = 4e-20;
        settings.1 *= 0.25;
    }
    if (profile.edf_switching_precision() || profile.recovery_arm().is_some())
        && cell == Some(super::Cell::Edfxtp1)
        && kind == Some(super::CaseKind::Calibration)
    {
        settings.0 = 1e-20;
    }
    if matches!(
        profile.recovery_arm(),
        Some(
            super::recovery::RecoveryArm::VoltageHalf
                | super::recovery::RecoveryArm::VoltageHalfClockIterations1000
        )
    ) && matches!(cell, Some(super::Cell::Mux2_2 | super::Cell::Clkbuf16))
    {
        settings.1 *= 0.5;
    }
    if let Some(arm) = profile.source_point_settings() {
        if cell == Some(super::Cell::Mux2_2) {
            settings.0 = match arm {
                super::recovery::RecoveryArm::MuxChargeHalfClock62p5fs => 4e-22,
                super::recovery::RecoveryArm::MuxChargeQuarterClock125fs => 2e-22,
                _ => unreachable!(),
            };
        } else if cell == Some(super::Cell::Clkbuf16) {
            settings.1 *= 0.5;
        }
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::VoltageHalf) {
        settings.1 *= 0.5;
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::TruncationHalf) {
        settings.2 = 0.5;
    }
    if profile.full51_precision_arm()
        == Some(super::full51_precision::Arm::ClockTruncationThreeQuarter)
        || profile.clock_truncation_calibration()
    {
        settings.2 = match cell {
            Some(super::Cell::Clkbuf16) => 0.75,
            Some(super::Cell::Edfxtp1) => 0.5,
            _ => 1.0,
        };
    }
    if profile.full51_precision_arm()
        == Some(super::full51_precision::Arm::ClockTruncationFiveEighth)
        || profile.clock_balance_calibration()
    {
        settings.2 = match cell {
            Some(super::Cell::Clkbuf16) => 0.625,
            Some(super::Cell::Edfxtp1) => 0.5,
            _ => 1.0,
        };
    }
    if profile
        .full51_precision_arm()
        .is_some_and(super::full51_precision::Arm::is_clock_grid)
    {
        settings.2 = match cell {
            Some(super::Cell::Clkbuf16) => 0.25,
            Some(super::Cell::Edfxtp1) => 0.5,
            _ => 1.0,
        };
    }
    if matches!(
        profile.full51_precision_arm(),
        Some(
            super::full51_precision::Arm::ClockHalfNoBypassGrid
                | super::full51_precision::Arm::ClockSplitNoBypassGrid
                | super::full51_precision::Arm::ClockSplitCoarseNoBypassGrid
                | super::full51_precision::Arm::ClockSelectiveNoBypassGrid
                | super::full51_precision::Arm::ClockSelectiveFineGrid
                | super::full51_precision::Arm::ClockSelectiveMidpointGrid
        )
    ) && cell == Some(super::Cell::Clkbuf16)
    {
        settings.2 = 0.5;
    }
    if profile.full51_precision_arm()
        == Some(super::full51_precision::Arm::ClockThreeEighthNoBypassGrid)
        && cell == Some(super::Cell::Clkbuf16)
    {
        settings.2 = 0.375;
    }
    if profile.clock_selective_midpoint_calibration() {
        settings.2 = match cell {
            Some(super::Cell::Clkbuf16 | super::Cell::Edfxtp1) => 0.5,
            _ => 1.0,
        };
    }
    if profile.full51_precision_arm() == Some(super::full51_precision::Arm::ClockChargeGrid)
        && cell == Some(super::Cell::Clkbuf16)
    {
        // Test a larger roundoff floor at fixed physical inputs and accuracy gates.
        settings.0 = 8e-20;
    }
    // Tighten only the two cells still failing the completed comparison. The
    // already passing MUX keeps its recipe, avoiding the global arm's prep failure.
    if (profile.full51_precision_arm() == Some(super::full51_precision::Arm::CellTruncationHalf)
        || profile.cell_truncation_calibration())
        && matches!(cell, Some(super::Cell::Clkbuf16 | super::Cell::Edfxtp1))
    {
        settings.2 = 0.5;
    }
    // This scoped diagnostic is absent from release builds. It changes only
    // EDF switching recipes; static controls retain their profile-bound floor.
    #[cfg(test)]
    if calibration_role_policy(profile)
        && cell == Some(super::Cell::Edfxtp1)
        && kind == Some(super::CaseKind::Calibration)
    {
        if let Some(charge) = replay_edf_switching_charge_override::get() {
            settings.0 = charge;
        }
    }
    // Explicit diagnostic settings must supersede fixed cell policies. This
    // branch is absent from production builds and never changes admission.
    #[cfg(test)]
    if let Some(charge) = replay_charge_override::get() {
        settings.0 = charge;
    }
    #[cfg(test)]
    if let Some(scale) = replay_voltage_override::get() {
        settings.1 *= scale;
    }
    Some(settings)
}

/// Scoped test-only switching charge probe; release profiles are unchanged.
#[cfg(test)]
pub(crate) mod replay_edf_switching_charge_override {
    use std::cell::Cell;
    thread_local! { static CHARGE: Cell<Option<f64>> = const { Cell::new(None) }; }
    pub(crate) struct Reset(Option<f64>);
    impl Drop for Reset {
        fn drop(&mut self) {
            CHARGE.with(|value| value.set(self.0));
        }
    }
    pub(crate) fn enable(charge: f64) -> Reset {
        assert!(charge.is_finite() && charge > 0.0 && charge < 1e-20);
        Reset(CHARGE.with(|value| value.replace(Some(charge))))
    }
    pub(crate) fn get() -> Option<f64> {
        CHARGE.with(Cell::get)
    }
}

/// Diagnostic-only voltage refinement; never changes a production profile.
#[cfg(test)]
pub(crate) mod replay_voltage_override {
    use std::cell::Cell;
    thread_local! { static SCALE: Cell<Option<f64>> = const { Cell::new(None) }; }
    pub(crate) struct Reset(Option<f64>);
    impl Drop for Reset {
        fn drop(&mut self) {
            SCALE.with(|value| value.set(self.0));
        }
    }
    pub(crate) fn enable(scale: f64) -> Reset {
        assert!(matches!(scale, 0.5 | 0.25));
        Reset(SCALE.with(|value| value.replace(Some(scale))))
    }
    pub(crate) fn get() -> Option<f64> {
        SCALE.with(Cell::get)
    }
}

/// Test-only integration diagnostics, isolated per thread and restored on drop.
#[cfg(test)]
pub(crate) mod replay_integration_override {
    use std::cell::Cell;
    thread_local! { static ORDER: Cell<Option<i64>> = const { Cell::new(None) }; }
    pub(crate) struct Reset(Option<i64>);
    impl Drop for Reset {
        fn drop(&mut self) {
            ORDER.with(|value| value.set(self.0));
        }
    }
    pub(crate) fn enable(order: i64) -> Reset {
        assert!(matches!(order, 1 | 2));
        Reset(ORDER.with(|value| value.replace(Some(order))))
    }
    pub(crate) fn get() -> Option<i64> {
        ORDER.with(Cell::get)
    }
}

/// Bounded test-only iteration diagnostics; production policy remains hash-bound.
#[cfg(test)]
pub(crate) mod replay_iteration_override {
    use std::cell::Cell;
    thread_local! { static LIMIT: Cell<Option<i64>> = const { Cell::new(None) }; }
    pub(crate) struct Reset(Option<i64>);
    impl Drop for Reset {
        fn drop(&mut self) {
            LIMIT.with(|value| value.set(self.0));
        }
    }
    pub(crate) fn enable() -> Reset {
        enable_limit(100_000)
    }
    pub(crate) fn enable_limit(limit: i64) -> Reset {
        assert!(matches!(limit, 100_000 | 200_000 | 1_000_000));
        Reset(LIMIT.with(|value| value.replace(Some(limit))))
    }
    pub(crate) fn get() -> Option<i64> {
        LIMIT.with(Cell::get)
    }
}

#[cfg(test)]
pub(crate) mod replay_relative_override {
    use std::cell::Cell;
    thread_local! {
        static ENABLED: Cell<bool> = const { Cell::new(false) };
    }
    pub(crate) struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            ENABLED.with(|flag| flag.set(self.0));
        }
    }
    pub(crate) fn enable() -> Reset {
        Reset(ENABLED.with(|flag| flag.replace(true)))
    }
    pub(crate) fn get() -> Option<f64> {
        ENABLED.with(Cell::get).then_some(1e-6)
    }
}

#[cfg(test)]
pub(crate) mod replay_charge_override {
    use std::cell::Cell;

    thread_local! {
        static CHARGE_C: Cell<Option<f64>> = const { Cell::new(None) };
    }

    pub(crate) fn enable(charge_c: f64) {
        CHARGE_C.with(|c| c.set(Some(charge_c)));
    }

    pub(crate) fn get() -> Option<f64> {
        CHARGE_C.with(Cell::get)
    }
}

pub(crate) fn breakpoint_r2_profile(profile: &ReferenceProfile) -> bool {
    calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_BREAKPOINT_R2_PROFILE_SHA256
                | CALIBRATION_PRECISION_R2_PROFILE_SHA256
                | CALIBRATION_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_NEWTON_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
        )
}

pub(crate) fn calibration_r2_inputs(inputs: &InputManifest) -> bool {
    calibration_r2_input_hash(inputs.original_bytes_sha256().as_str())
}

pub(crate) fn calibration_r2_profile(profile: &ReferenceProfile) -> bool {
    !profile.proposed_acceptance_reference()
        && calibration_r2_input_hash(profile.input_manifest_sha256().as_str())
        && matches!(
            profile.policy_sha256(),
            CALIBRATION_R2_PROFILE_SHA256
                | CALIBRATION_GRID_R2_PROFILE_SHA256
                | CALIBRATION_BREAKPOINT_R2_PROFILE_SHA256
                | CALIBRATION_PRECISION_R2_PROFILE_SHA256
                | CALIBRATION_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_NEWTON_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SLOPES_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SETTLING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_RAW_FIRST_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_PREPARED_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_GUARD_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_FINE_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CHARGE_SCALE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_COARSE_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CORNERS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_EXCURSIONS_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_MIXED_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_AGGREGATE_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_EXCURSION_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_CLUSTER_ESTIMATION_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_BINARY_STEP_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_SUPPLEMENTAL_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_REFINED_STEP_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_BACKWARD_EULER_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_DAMPED_TRAPEZOIDAL_R2_PROFILE_SHA256
                | CALIBRATION_DAMPED_WIDE_FEATURE_DIAGNOSTIC_R2_PROFILE_SHA256
                | CALIBRATION_PARALLEL_GEAR_TIMEOUT_R2_PROFILE_SHA256
                | CALIBRATION_UNMATCHED_ALIGNMENT_R2_PROFILE_SHA256
                | CALIBRATION_WIDE_FEATURE_R2_PROFILE_SHA256
                | CALIBRATION_FEATURE_CROSSING_R2_PROFILE_SHA256
                | CALIBRATION_SUBFEATURE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_5E22_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD10FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_GUARD20FS_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_RECOVERY_CHARGE4_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CELL_POLICY_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E18_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_NAND_CHARGE4E20_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_CHARGE8_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_MUX_TIMING_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_KLU_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_CLKBUF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE4_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_ROLE_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_PRECISION_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_HALF_STEP_FAST_R2_PROFILE_SHA256
                | CALIBRATION_FINE_GRID_EDF_CHARGE2E20_FAST_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_R2_PROFILE_SHA256
                | CALIBRATION_UNIFORM_CHARGE_ITERATIONS_1000_R2_PROFILE_SHA256
                | CALIBRATION_DISCONTINUOUS_FINEST_CHARGE_R2_PROFILE_SHA256
        )
}

pub(crate) fn corrected_r2_inputs(inputs: &InputManifest) -> bool {
    amended_r2_inputs(inputs) || calibration_r2_inputs(inputs)
}

pub(crate) fn corrected_r2_profile(profile: &ReferenceProfile) -> bool {
    amended_r2_profile(profile)
        || calibration_r2_profile(profile)
        || profile.proposed_acceptance_reference()
}

// Both approved amended profiles keep the same sources, tool and limits.
// Only the latter's preparation-settling observation window differs.
pub(crate) fn amended_r2_profile(profile: &ReferenceProfile) -> bool {
    profile.input_manifest_sha256().as_str() == AMENDED_R2_INPUT_MANIFEST_SHA256
        && matches!(
            profile.policy_sha256(),
            AMENDED_R2_PROFILE_SHA256 | SETTLING_R2_PROFILE_SHA256
        )
}

const LEGACY_R2_EXECUTABLE_PATH: &str = "/opt/homebrew/bin/ngspice";
const AMENDED_R2_EXECUTABLE_PATH: &str = "/opt/homebrew/Cellar/ngspice/47/bin/ngspice";
// Temporary files are retained and charged per call; only staged sources may be reclaimed.
const MAX_PRIVATE_TEMP_BYTES: u64 = 1024 * 1024;
/// An uneven-grid run's final removal list: at most 34,254 entries of about
/// 290 bytes in October's full calibration (9.9 MB), and at most 61,362 in the
/// refined grid's new-node run (about 18 MB); the evidence writer refuses more.
const RAW_REMOVAL_MANIFEST_CREDIT: u64 = 32 * 1024 * 1024;

pub(crate) fn amended_r2_inputs(inputs: &InputManifest) -> bool {
    inputs.original_bytes_sha256().as_str() == AMENDED_R2_INPUT_MANIFEST_SHA256
}

pub(crate) fn r2_executable_path(inputs: &InputManifest) -> &'static str {
    if corrected_r2_inputs(inputs) {
        AMENDED_R2_EXECUTABLE_PATH
    } else {
        LEGACY_R2_EXECUTABLE_PATH
    }
}

pub(crate) fn verify_r2_review_inputs(
    inputs: &InputManifest,
    profile: &ReferenceProfile,
    review: &super::review::NativeRecipeImplementationReview,
) -> Result<()> {
    if corrected_r2_inputs(inputs) && !corrected_r2_profile(profile) {
        return Err(process_error(
            "amended R2 readiness requires the exact reviewed profile bytes",
        ));
    }
    if let Some(identity) = review.run_identity() {
        identity.verify_inputs(inputs, profile)?;
    } else if corrected_r2_inputs(inputs) {
        return Err(process_error(
            "amended R2 readiness inputs require a version-2 review identity",
        ));
    }
    Ok(())
}

const REVIEWED_R2_EXECUTABLE_SHA256: &str =
    "5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511";
const REVIEWED_R2_NGSPICE_VERSION: &str = "47";
const REVIEWED_R2_NGSPICE_BUILD: &str = "KLU CIDER-1.b1 XSPICE";
const R2_REQUIRED_ATTEMPT_ISSUE_COMMENT_IDENTITIES: [&str; 2] = [
    "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465847439",
    "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465895330",
];

#[derive(Debug, Clone)]
pub(crate) struct ProcessResult {
    exit_status: Option<ExitStatus>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    elapsed: Duration,
    raw_sha256: Option<Sha256>,
    timed_out: bool,
    interrupted: bool,
    required_sigkill: bool,
    stream_cleanup_error: Option<String>,
}

impl ProcessResult {
    #[cfg(test)]
    pub(crate) fn synthetic_completion(
        exit_status: Option<ExitStatus>,
        timed_out: bool,
        interrupted: bool,
        required_sigkill: bool,
        stream_cleanup_error: Option<&str>,
    ) -> Self {
        Self {
            exit_status,
            stdout: b"synthetic stdout\n".to_vec(),
            stderr: b"synthetic stderr\n".to_vec(),
            elapsed: Duration::from_millis(123),
            raw_sha256: None,
            timed_out,
            interrupted,
            required_sigkill,
            stream_cleanup_error: stream_cleanup_error.map(str::to_owned),
        }
    }

    fn unstarted() -> Self {
        Self {
            exit_status: None,
            stdout: Vec::new(),
            stderr: Vec::new(),
            elapsed: Duration::ZERO,
            raw_sha256: None,
            timed_out: false,
            interrupted: true,
            required_sigkill: false,
            stream_cleanup_error: None,
        }
    }

    pub(crate) fn exit_status(&self) -> Option<&ExitStatus> {
        self.exit_status.as_ref()
    }

    pub(crate) fn stdout(&self) -> &[u8] {
        &self.stdout
    }

    pub(crate) fn stderr(&self) -> &[u8] {
        &self.stderr
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.elapsed
    }

    pub(crate) fn raw_sha256(&self) -> Option<&Sha256> {
        self.raw_sha256.as_ref()
    }

    pub(crate) fn timed_out(&self) -> bool {
        self.timed_out
    }

    pub(crate) fn interrupted(&self) -> bool {
        self.interrupted
    }

    pub(crate) fn required_sigkill(&self) -> bool {
        self.required_sigkill
    }

    /// Only the wall timeout ended this child, and process-group cleanup
    /// (SIGTERM, then SIGKILL if needed) was verified complete.
    pub(crate) fn is_contained_timeout(&self) -> bool {
        self.timed_out && !self.interrupted && self.stream_cleanup_error.is_none()
    }

    /// ngspice exited by itself with an error code, and its whole stderr is
    /// the batch transcript of a transient "Timestep too small" abort: that
    /// line once, then the abort line once, plus blank lines and the fixed
    /// batch-mode trailer. Any other line, such as a file, resource or setup
    /// error, keeps the failure fatal. No timeout, signal, interruption,
    /// forced kill or stream fault may be involved.
    pub(crate) fn is_solver_convergence_abort(&self) -> bool {
        const TIMESTEP: &str = "doAnalyses: TRAN:  Timestep too small; time = ";
        const ABORTED: &str = "run simulation(s) aborted";
        const TRAILER: [&str; 3] = [
            "Error: incomplete or empty netlist",
            "       or no \".plot\", \".print\", or \".fourier\" lines in batch mode;",
            "no simulations run!",
        ];
        let Ok(text) = std::str::from_utf8(&self.stderr) else {
            return false;
        };
        let (mut timestep, mut aborted) = (Vec::new(), Vec::new());
        let only_known_lines = text.lines().enumerate().all(|(index, line)| {
            if line.starts_with(TIMESTEP) && line.contains(", timestep = ") {
                timestep.push(index);
            } else if line == ABORTED {
                aborted.push(index);
            } else if !line.is_empty() && !TRAILER.contains(&line) {
                return false;
            }
            true
        });
        self.exit_status
            .is_some_and(|status| !status.success() && status.code().is_some())
            && !self.timed_out
            && !self.interrupted
            && !self.required_sigkill
            && self.stream_cleanup_error.is_none()
            && only_known_lines
            && timestep.len() == 1
            && aborted.len() == 1
            && timestep[0] < aborted[0]
    }

    #[cfg(test)]
    pub(crate) fn with_stderr(mut self, stderr: &[u8]) -> Self {
        self.stderr = stderr.to_vec();
        self
    }

    pub(crate) fn stream_cleanup_error(&self) -> Option<&str> {
        self.stream_cleanup_error.as_deref()
    }
}

/// Inputs whose mutable on-disk identities have been tied to one native call.
///
/// This is deliberately crate-private and has no settings parser: Task 5 must
/// still establish the native diagnostic mechanism before a workflow can use a
/// successful process result as reference evidence.
#[derive(Debug)]
pub(crate) struct CheckedRunInputs<'a> {
    inputs: &'a InputManifest,
    executable: PathBuf,
    run_dir: PathBuf,
    deck_sha256: Sha256,
}

/// A non-forgeable-in-practice admission record for the narrow R2 native
/// recipe.  The caller must create it from a separately saved read-only issue
/// snapshot before a new attempt label is reserved.  It never performs a
/// network request; it only checks the supplied immutable record against the
/// frozen user assumption.
#[derive(Debug, Clone)]
pub(crate) struct NativeAttemptAdmission {
    input_manifest_sha256: Sha256,
    profile_sha256: Sha256,
    issue_status: NativeAttemptIssueStatus,
    full51_precision: bool,
    // Set only by try_new_pilot: a contained child timeout is recorded as a
    // failed request and the attempt continues without retrying that deck.
    pilot: bool,
    // Set only by try_new_uneven_calibration: failures are recorded as for the
    // pilot, and validated conditions retire their switching raws.
    uneven_calibration: bool,
    // Set only by try_new_uneven_acceptance: failures are recorded as for the
    // pilot; every raw is retained.
    uneven_acceptance: bool,
}

impl NativeAttemptAdmission {
    /// Held-out authority is separate from the calibration/readiness guards.
    pub(crate) fn try_new_acceptance(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        approval: &super::native_acceptance::NativeAcceptanceApproval,
    ) -> Result<Self> {
        approval.verify_inputs(inputs, profile)?;
        Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            super::acceptance_reference::INPUTS_SHA256,
            super::native_acceptance::is_contract_policy(profile.profile_sha256()),
        )
    }

    /// The uneven grid's held-out run, under its own native approval. Only
    /// the exact uneven held-out policy on the uneven-grid inputs and
    /// cell-centre set is admitted, with the pilot's failure recording.
    pub(crate) fn try_new_uneven_acceptance(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        approval: &super::native_acceptance::NativeAcceptanceApproval,
    ) -> Result<Self> {
        approval.verify_inputs(inputs, profile)?;
        if !Self::uneven_acceptance_identity(inputs, profile) {
            return Err(process_error(
                "the uneven held-out run requires its exact policy, inputs and set",
            ));
        }
        let mut admission = Self::checked_pair(
            inputs,
            profile,
            issue_status,
            Self::uneven_acceptance_inputs(inputs).0,
            true,
        )?;
        admission.uneven_acceptance = true;
        Ok(admission)
    }

    /// The exact uneven held-out policy (or one of its retries) on the
    /// uneven-grid inputs with the cell-centre set selected.
    pub(crate) fn uneven_acceptance_identity(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
    ) -> bool {
        let Some(policy) = super::acceptance_reference::uneven_policy_bytes(inputs.held_out_set())
        else {
            return false;
        };
        let identity = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(policy));
        let (manifest, grid) = Self::uneven_acceptance_inputs(inputs);
        profile.uneven_acceptance()
            && profile.proposed_acceptance_reference()
            && !profile.uneven_calibration()
            && profile.uneven_rerun().is_none()
            && !profile.pilot_reference()
            && profile.profile_sha256().as_str() == identity
            && inputs.original_bytes_sha256().as_str() == manifest
            && inputs.calibration_grid() == grid
    }

    /// The inputs an uneven-grid held-out set belongs to: the refined grid's
    /// for its drawn set, the factor-2 grid's for the others.
    fn uneven_acceptance_inputs(inputs: &InputManifest) -> (&'static str, CalibrationGrid) {
        if inputs.held_out_set().is_refined() {
            (
                CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256,
                CalibrationGrid::UnevenRefined,
            )
        } else {
            (
                CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
                CalibrationGrid::UnevenFactorTwo,
            )
        }
    }

    pub(crate) fn try_new(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
    ) -> Result<Self> {
        Self::try_new_pair(inputs, profile, issue_status, false)
    }

    pub(crate) fn try_new_reviewed(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
    ) -> Result<Self> {
        verify_r2_review_inputs(inputs, profile, review)?;
        Self::try_new_pair(inputs, profile, issue_status, amended_r2_inputs(inputs))
    }

    pub(crate) fn try_new_calibration(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if profile.long_preparation_diagnostic()
            || profile.recovery_arm().is_some()
            || profile.five_case_probe()
            || profile
                .full51_precision_arm()
                .is_some_and(|arm| arm.is_candidate())
        {
            return Err(process_error(
                "settling diagnostic profile cannot admit full calibration",
            ));
        }
        if !calibration_r2_inputs(inputs) || !calibration_r2_profile(profile) {
            return Err(process_error(
                "calibration requires its exact approved input/profile pair",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        // The admitted profile embeds exactly one calibration manifest hash.
        Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )
    }

    /// The separate diagnostic preserves all review/readiness/issue checks and
    /// admits only its exact profile. Its caller supplies the fixed 216-call budget.
    pub(crate) fn try_new_preparation_diagnostic(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if !profile.long_preparation_diagnostic() || !calibration_r2_inputs(inputs) {
            return Err(process_error(
                "settling diagnostic requires its exact input/profile pair",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )
    }

    /// The fixed qualification uses the full candidate's exact reviewed identity.
    pub(crate) fn try_new_preparation_qualification(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if !profile.long_preparation_calibration() || profile.source_point_calibration() {
            return Err(process_error(
                "preparation qualification requires its exact full candidate",
            ));
        }
        Self::try_new_calibration(inputs, profile, issue_status, review, readiness)
    }

    pub(crate) fn try_new_source_point_qualification(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if !profile.source_point_calibration() {
            return Err(process_error(
                "source-point qualification requires its exact candidate",
            ));
        }
        Self::try_new_calibration(inputs, profile, issue_status, review, readiness)
    }

    pub(crate) fn try_new_preparation_precision_probe(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if !profile.edf_switching_precision() || profile.source_point_calibration() {
            return Err(process_error(
                "precision probe requires its exact reviewed candidate",
            ));
        }
        Self::try_new_calibration(inputs, profile, issue_status, review, readiness)
    }

    pub(crate) fn try_new_bounded_recovery(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if profile.recovery_arm().is_none() || !calibration_r2_inputs(inputs) {
            return Err(process_error(
                "bounded recovery requires its exact diagnostic input/profile pair",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )
    }

    pub(crate) fn try_new_five_case_probe(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        if !profile.five_case_probe() || !calibration_r2_inputs(inputs) {
            return Err(process_error(
                "five-case probe requires its exact input/profile pair",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )
    }

    /// Calibration-only design pilot. Only the derived pilot profile on the
    /// exact candidate54 inputs is admitted; its review binds that profile.
    pub(crate) fn try_new_pilot(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        let identity = format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(super::pilot::POLICY_BYTES)
        );
        if !profile.pilot_reference()
            || profile.profile_sha256().as_str() != identity
            || profile.pilot_base_profile_sha256().map(Sha256::as_str)
                != Some(CALIBRATION_NAND_BASELINE_PROFILE_SHA256)
            || inputs.original_bytes_sha256().as_str() != super::acceptance_reference::INPUTS_SHA256
        {
            return Err(process_error(
                "the pilot requires its exact derived profile and inputs",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        let mut admission = Self::checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )?;
        admission.pilot = true;
        Ok(admission)
    }

    /// The settling probe: like the pilot, but only for the probe's own
    /// derived profile. It records contained failures the same way.
    pub(crate) fn try_new_settling_probe(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        let identity = format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(super::pilot::PROBE_POLICY_BYTES)
        );
        if !profile.pilot_reference()
            || profile.profile_sha256().as_str() != identity
            || profile.pilot_base_profile_sha256().map(Sha256::as_str)
                != Some(CALIBRATION_NAND_BASELINE_PROFILE_SHA256)
            || inputs.original_bytes_sha256().as_str() != super::acceptance_reference::INPUTS_SHA256
        {
            return Err(process_error(
                "the settling probe requires its exact derived profile and inputs",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        let mut admission = Self::checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )?;
        admission.pilot = true;
        Ok(admission)
    }

    pub(crate) fn try_new_full51_precision(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        super::full51_precision::verify_decks(inputs, profile)?;
        verify_r2_review_inputs(inputs, profile, review)?;
        let mut admission = Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            profile.input_manifest_sha256().as_str(),
            true,
        )?;
        admission.full51_precision = true;
        Ok(admission)
    }

    pub(crate) fn is_full51_precision(&self) -> bool {
        self.full51_precision
    }

    pub(crate) fn is_pilot(&self) -> bool {
        self.pilot
    }

    /// The uneven-grid full calibration (plan step 4). It inherits candidate54's
    /// recipes, so only its exact derived profile, inputs and review admit it.
    pub(crate) fn try_new_uneven_calibration(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        let identity = format!(
            "{:x}",
            <sha2::Sha256 as sha2::Digest>::digest(super::uneven_grid::POLICY_BYTES)
        );
        if !profile.uneven_calibration()
            || profile.uneven_rerun().is_some()
            || profile.pilot_reference()
            || profile.proposed_acceptance_reference()
            || profile.profile_sha256().as_str() != identity
            || profile
                .calibration_base_profile_sha256()
                .map(Sha256::as_str)
                != Some(CALIBRATION_NAND_BASELINE_PROFILE_SHA256)
            || inputs.original_bytes_sha256().as_str() != CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256
            || inputs.calibration_grid() != CalibrationGrid::UnevenFactorTwo
        {
            return Err(process_error(
                "the uneven-grid calibration requires its exact derived profile and inputs",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        let mut admission = Self::checked_pair(
            inputs,
            profile,
            issue_status,
            CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
            true,
        )?;
        admission.uneven_calibration = true;
        Ok(admission)
    }

    /// One rung of the failed-point rerun (`uneven_rerun` module): the exact
    /// rerun policy's profile on the uneven-grid inputs, or the refined
    /// grid's new-node policy on the refined-grid inputs, under the uneven
    /// calibration's failure recording and raw retirement.
    pub(crate) fn try_new_uneven_rerun(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        review: &super::review::NativeRecipeImplementationReview,
        _readiness: &super::calibration::CalibrationReadiness,
    ) -> Result<Self> {
        let refined = super::uneven_rerun::refined_policy_identities()
            .iter()
            .any(|identity| profile.profile_sha256().as_str() == identity);
        let (manifest, grid) = if refined {
            (
                CALIBRATION_UNEVEN_REFINED_R2_INPUT_SHA256,
                CalibrationGrid::UnevenRefined,
            )
        } else {
            (
                CALIBRATION_UNEVEN_GRID_R2_INPUT_SHA256,
                CalibrationGrid::UnevenFactorTwo,
            )
        };
        if !profile.uneven_calibration()
            || profile.uneven_rerun().is_none()
            || profile.pilot_reference()
            || profile.proposed_acceptance_reference()
            || !super::uneven_rerun::policy_identities()
                .iter()
                .any(|identity| profile.profile_sha256().as_str() == identity)
            || profile
                .calibration_base_profile_sha256()
                .map(Sha256::as_str)
                != Some(CALIBRATION_NAND_BASELINE_PROFILE_SHA256)
            || inputs.original_bytes_sha256().as_str() != manifest
            || inputs.calibration_grid() != grid
        {
            return Err(process_error(
                "the failed-point rerun requires its exact rerun profile and inputs",
            ));
        }
        verify_r2_review_inputs(inputs, profile, review)?;
        let mut admission = Self::checked_pair(inputs, profile, issue_status, manifest, true)?;
        admission.uneven_calibration = true;
        Ok(admission)
    }

    pub(crate) fn is_uneven_calibration(&self) -> bool {
        self.uneven_calibration
    }

    /// Record a contained timeout, the exact solver-abort transcript or a
    /// numerical failure and continue, never relaunching that deck.
    pub(crate) fn records_failures(&self) -> bool {
        self.pilot || self.uneven_calibration || self.uneven_acceptance
    }

    pub(crate) fn is_uneven_acceptance(&self) -> bool {
        self.uneven_acceptance
    }

    fn try_new_pair(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        amended: bool,
    ) -> Result<Self> {
        if inputs.format_version() != 2 || inputs.native_input_recipe().is_none() {
            return Err(process_error(
                "native attempt admission requires the reviewed R2 native recipe",
            ));
        }
        let manifest_hash = if amended {
            AMENDED_R2_INPUT_MANIFEST_SHA256
        } else {
            REVIEWED_R2_INPUT_MANIFEST_SHA256
        };
        let profile_matches = if amended {
            amended_r2_profile(profile)
        } else {
            profile.profile_sha256().as_str() == REVIEWED_R2_PROFILE_SHA256
        };
        Self::try_new_checked_pair(
            inputs,
            profile,
            issue_status,
            manifest_hash,
            profile_matches,
        )
    }

    fn try_new_checked_pair(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        manifest_hash: &str,
        profile_matches: bool,
    ) -> Result<Self> {
        // A pilot profile shares its base's recipe identity; only the pilot
        // route may admit it, so no other route can run its longer window.
        if profile.pilot_reference() {
            return Err(process_error(
                "a pilot profile is admitted only by the pilot route",
            ));
        }
        // Likewise the uneven-grid calibration: it inherits candidate54's
        // recipe identity but needs its own run protocol (plan step 4).
        if profile.uneven_calibration()
            || matches!(
                inputs.calibration_grid(),
                CalibrationGrid::UnevenFactorTwo | CalibrationGrid::UnevenRefined
            )
        {
            return Err(process_error(
                "the uneven-grid calibration is admitted only by its own route",
            ));
        }
        Self::checked_pair(
            inputs,
            profile,
            issue_status,
            manifest_hash,
            profile_matches,
        )
    }

    fn checked_pair(
        inputs: &InputManifest,
        profile: &ReferenceProfile,
        issue_status: NativeAttemptIssueStatus,
        manifest_hash: &str,
        profile_matches: bool,
    ) -> Result<Self> {
        if inputs.original_bytes_sha256().as_str() != manifest_hash {
            return Err(process_error(
                "native attempt admission requires the exact reviewed R2 manifest bytes",
            ));
        }
        if !profile_matches {
            return Err(process_error(
                "native attempt admission requires the exact reviewed R2 profile bytes",
            ));
        }
        if inputs.ngspice().executable_sha256().as_str() != REVIEWED_R2_EXECUTABLE_SHA256
            || inputs.ngspice().version() != REVIEWED_R2_NGSPICE_VERSION
            || inputs.ngspice().build() != REVIEWED_R2_NGSPICE_BUILD
        {
            return Err(process_error(
                "native attempt admission requires the exact reviewed R2 ngspice identity",
            ));
        }
        profile.verify_inputs(inputs).map_err(|error| {
            process_error(format!(
                "native attempt admission profile/manifest binding is not current: {error}"
            ))
        })?;
        verify_snapshot_inputs(inputs).map_err(|error| {
            process_error(format!(
                "native attempt admission source snapshot is not current: {error}"
            ))
        })?;
        let assumption = inputs.license_assumption().ok_or_else(|| {
            process_error("native attempt admission requires the R2 user license assumption")
        })?;
        issue_status
            .validate_for_assumption(assumption)
            .map_err(|error| {
                process_error(format!(
                "native attempt admission issue snapshot is not bound to the assumption: {error}"
            ))
            })?;
        if !issue_status.permits_native_attempt() {
            return Err(process_error(
                "a contradicted upstream issue status blocks future native work",
            ));
        }
        verify_current_r2_attempt_issue_snapshot(&issue_status)?;
        Ok(Self {
            input_manifest_sha256: inputs.original_bytes_sha256().clone(),
            profile_sha256: profile.profile_sha256().clone(),
            issue_status,
            full51_precision: false,
            pilot: false,
            uneven_calibration: false,
            uneven_acceptance: false,
        })
    }

    fn verify_for_inputs(&self, inputs: &InputManifest, profile: &ReferenceProfile) -> Result<()> {
        if inputs.original_bytes_sha256() != &self.input_manifest_sha256 {
            return Err(process_error(
                "native attempt admission does not match this input manifest identity",
            ));
        }
        if profile.profile_sha256() != &self.profile_sha256 {
            return Err(process_error(
                "native attempt admission does not match this reference profile identity",
            ));
        }
        profile.verify_inputs(inputs).map_err(|error| {
            process_error(format!(
                "native attempt admission profile/manifest binding changed before launch: {error}"
            ))
        })?;
        if !self.issue_status.permits_native_attempt() {
            return Err(process_error(
                "a contradicted upstream issue status blocks future native work",
            ));
        }
        verify_current_r2_attempt_issue_snapshot(&self.issue_status)?;
        Ok(())
    }

    pub(crate) fn issue_status(&self) -> &NativeAttemptIssueStatus {
        &self.issue_status
    }

    pub(crate) fn profile_sha256(&self) -> &Sha256 {
        &self.profile_sha256
    }
}

/// The frozen R2 manifest retains its review-time `open_no_reply` snapshot.
/// A later launch must carry the two subsequent maintainer replies as a
/// separately named, non-contradictory operator observation; it must not
/// rewrite the historical license basis or claim the exact blob is proved.
fn verify_current_r2_attempt_issue_snapshot(issue_status: &NativeAttemptIssueStatus) -> Result<()> {
    if issue_status.status() != UpstreamIssueStatus::RepliedNonContradictory
        || !issue_status
            .comment_identities()
            .iter()
            .map(String::as_str)
            .eq(R2_REQUIRED_ATTEMPT_ISSUE_COMMENT_IDENTITIES.into_iter())
    {
        return Err(process_error(
            "R2 native launch requires the current non-contradictory FOSSi reply snapshot with both recorded comment identities",
        ));
    }
    if issue_status.judgment_basis().trim().is_empty() {
        return Err(process_error(
            "R2 native launch requires a nonempty operator judgment basis for the reply snapshot",
        ));
    }
    Ok(())
}

impl<'a> CheckedRunInputs<'a> {
    pub(crate) fn try_new(
        inputs: &'a InputManifest,
        executable: &Path,
        run_dir: &Path,
        deck_sha256: Sha256,
    ) -> Result<Self> {
        if !executable.is_absolute() {
            return Err(process_error(
                "native executable must be an absolute pinned path",
            ));
        }
        if inputs.native_input_recipe().is_some()
            && executable != Path::new(r2_executable_path(inputs))
        {
            return Err(process_error(format!(
                "R2 native recipe requires the pinned executable {}",
                r2_executable_path(inputs)
            )));
        }
        let checked = Self {
            inputs,
            executable: executable.to_path_buf(),
            run_dir: run_dir.to_path_buf(),
            deck_sha256,
        };
        checked.verify_identities()?;
        Ok(checked)
    }

    fn verify_identities(&self) -> Result<()> {
        verify_snapshot_inputs(self.inputs).map_err(|error| {
            process_error(format!(
                "verified input snapshot identity changed or is unsafe: {error}"
            ))
        })?;
        if corrected_r2_inputs(self.inputs) {
            verify_executable_ancestors(&self.executable)?;
        }
        verify_regular_file_identity(
            &self.executable,
            self.inputs.ngspice().executable_sha256(),
            "native executable",
        )?;
        verify_regular_run_directory(&self.run_dir)?;
        if self.inputs.native_input_recipe().is_some() {
            verify_staged_native_sources(self.inputs, &self.run_dir)?;
        }
        verify_regular_private_file_identity(
            &self.run_dir.join(DECK_FILE_NAME),
            &self.deck_sha256,
            "deck.cir",
        )
    }

    fn require_run_directory(&self, run_dir: &Path) -> Result<()> {
        if run_dir != self.run_dir {
            return Err(process_error(
                "native call run directory does not match its checked deck path",
            ));
        }
        Ok(())
    }

    fn executable(&self) -> &Path {
        &self.executable
    }
}

fn verify_executable_ancestors(executable: &Path) -> Result<()> {
    let parent = executable
        .parent()
        .ok_or_else(|| process_error("native executable has no parent"))?;
    let mut current = PathBuf::new();
    for component in parent.components() {
        match component {
            std::path::Component::RootDir | std::path::Component::Normal(_) => {
                current.push(component)
            }
            _ => {
                return Err(process_error(
                    "native executable has an unsafe ancestor component",
                ))
            }
        }
        let metadata = fs::symlink_metadata(&current)
            .map_err(|e| process_error(format!("native executable ancestor: {e}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(process_error(
                "native executable ancestor is a symlink or non-directory",
            ));
        }
    }
    Ok(())
}

/// One monotonic, fail-closed budget for a reference attempt.
///
/// Task 5 owns orchestration and must reserve every immutable artifact before
/// it writes or publishes it.  The process boundary owns launch admission so a
/// later workflow cannot accidentally bypass the call and deadline limits.
#[derive(Debug)]
pub(crate) struct AttemptBudget {
    limits: RunLimits,
    started: NativeWallInstant,
    last_observed: NativeWallInstant,
    deadline: NativeWallInstant,
    launches: u64,
    spawned_children: u64,
    reserved_artifact_bytes: u64,
    readiness_storage: Option<ReadinessStorage>,
    calibration_publication_credit: Option<u64>,
    acceptance_storage: bool,
    poisoned: bool,
    parallel_calls: u64,
    // Reused calls retain artifacts but cannot consume a native launch slot.
    parallel_native_calls: u64,
    maximum_parallel_calls: u64,
    call_credit: Option<u64>,
    reuse_call: bool,
    // Uneven-grid calibration only: each deleted switching raw returns its
    // retained raw reservation, so the cap bounds what remains on disk.
    raw_deletion: bool,
    deleted_raws: u64,
    // Prepaid when raw deletion is enabled, so the final removal list can be
    // published even after a hard stop.
    removal_manifest_credit: Option<u64>,
}

#[derive(Debug)]
struct ReadinessStorage {
    staging_reserved: bool,
    artifact_credit: u64,
    streams_retained: bool,
    summary_credit: u64,
}

impl AttemptBudget {
    pub(crate) fn try_new(limits: &RunLimits) -> Result<Self> {
        Self::try_new_at(limits, NativeWallInstant::now()?)
    }

    fn try_new_at(limits: &RunLimits, started: NativeWallInstant) -> Result<Self> {
        let deadline = started
            .checked_add(limits.total_attempt_wall_timeout())
            .ok_or_else(|| {
                process_error("total native attempt deadline overflows monotonic time")
            })?;
        Ok(Self {
            limits: limits.clone(),
            started,
            last_observed: started,
            deadline,
            launches: 0,
            spawned_children: 0,
            reserved_artifact_bytes: 0,
            readiness_storage: None,
            calibration_publication_credit: None,
            acceptance_storage: false,
            poisoned: false,
            parallel_calls: 0,
            parallel_native_calls: 0,
            maximum_parallel_calls: 2,
            call_credit: None,
            reuse_call: false,
            raw_deletion: false,
            deleted_raws: 0,
            removal_manifest_credit: None,
        })
    }

    #[cfg(test)]
    fn try_new_at_for_test(limits: &RunLimits, started: NativeWallInstant) -> Result<Self> {
        Self::try_new_at(limits, started)
    }

    /// Reserve terminal evidence before consuming a label. Invocation reservations
    /// cover worst-case retained outputs; only proven source cleanup releases bytes.
    pub(crate) fn enable_readiness_storage(&mut self) -> Result<()> {
        if self.readiness_storage.is_some()
            || self.launches != 0
            || self.reserved_artifact_bytes != 0
        {
            return Err(self.poison(process_error(
                "readiness storage must be initialized exactly once before dispatch",
            )));
        }
        let summary_credit = super::evidence::MAX_SUMMARY_BYTES as u64;
        self.reserve_bytes(summary_credit + 256)?; // bounded owned-attempt marker
        self.readiness_storage = Some(ReadinessStorage {
            staging_reserved: false,
            artifact_credit: 0,
            streams_retained: false,
            summary_credit,
        });
        Ok(())
    }

    /// Prepay the grid's summary bound, one bounded case report per condition
    /// and the grid's model ceiling.
    pub(crate) fn enable_calibration_storage(&mut self, grid: CalibrationGrid) -> Result<()> {
        self.enable_readiness_storage()?;
        let summary = super::evidence::calibration_summary_byte_cap(grid) as u64;
        let extra_summary = summary - super::evidence::MAX_SUMMARY_BYTES as u64;
        self.reserve_bytes(extra_summary)?;
        if let Some(storage) = &mut self.readiness_storage {
            storage.summary_credit = summary;
        }
        let case_reports = grid.calibration_conditions() as u64;
        let credit = (case_reports * 1024 * 1024)
            .checked_add(super::model::model_byte_cap(grid) as u64)
            .ok_or_else(|| process_error("calibration publication credit overflows"))?;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    /// Prepay 336 cases, 336 predictions plus their index, 32 governing records
    /// and the ordinary terminal summary before an acceptance prefix exists.
    /// Native children use the existing per-call raw/stream/deck/temp/staging
    /// reservations; no storage is released without the existing cleanup proof.
    pub(crate) fn enable_proposed_acceptance_storage(&mut self) -> Result<()> {
        // The 7 x 7 held-out runs, or the uneven grid's with that
        // calibration's per-call limits and room for its retries.
        let (calls, raw, child, attempt) = if self.limits.maximum_child_invocations() == 3024 {
            (3024, 32 * 1024 * 1024, 120, 128 * 1024 * 1024 * 1024)
        } else {
            (
                super::types::UNEVEN_ACCEPTANCE_MAX_CHILD_INVOCATIONS,
                super::types::UNEVEN_ACCEPTANCE_RAW_BYTE_CAP,
                super::types::UNEVEN_ACCEPTANCE_CHILD_TIMEOUT_S,
                super::types::UNEVEN_ACCEPTANCE_ATTEMPT_BYTE_CAP,
            )
        };
        if self.limits.maximum_child_invocations() != calls
            || self.limits.raw_byte_cap() != raw
            || self.limits.per_stream_byte_cap() != 1024 * 1024
            || self.limits.artifact_byte_cap() != 1024 * 1024
            || self.limits.maximum_samples() != 1_000_000
            || self.limits.attempt_byte_cap() != attempt
            || self.limits.per_child_wall_timeout() != Duration::from_secs(child)
            || self.limits.total_attempt_wall_timeout() != Duration::from_secs(90720)
        {
            return Err(self.poison(process_error(
                "acceptance storage requires its exact proposed resource policy",
            )));
        }
        self.enable_readiness_storage()?;
        let credit = (336 + 337 + 32) * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        self.acceptance_storage = true;
        self.maximum_parallel_calls = 4;
        Ok(())
    }

    /// Use only prepaid publication capacity, including after a failed child.
    /// This does not reopen launch admission or permit a worker to publish.
    pub(crate) fn reserve_proposed_acceptance_artifact(&mut self, bytes: u64) -> Result<()> {
        if !self.acceptance_storage
            || self.call_credit.is_some()
            || self.parallel_calls != 0
            || bytes == 0
            || bytes > self.limits.artifact_byte_cap()
            || bytes > self.calibration_publication_credit.unwrap_or(0)
        {
            return Err(self.poison(process_error(
                "acceptance artifact lacks unused parent publication credit",
            )));
        }
        *self.calibration_publication_credit.as_mut().unwrap() -= bytes;
        Ok(())
    }

    pub(crate) fn enable_preparation_diagnostic_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 24 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_preparation_qualification_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 686 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_source_point_qualification_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 690 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_preparation_precision_probe_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_bounded_recovery_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 4 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_five_case_probe_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 5 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_clock_truncation_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 6 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_clock_balance_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 7 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    /// One mebibyte of publication credit per pilot condition.
    pub(crate) fn enable_pilot_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 145 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_settling_probe_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 72 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn enable_clock_quarter_grid_storage(&mut self) -> Result<()> {
        self.enable_readiness_storage()?;
        let credit = 101 * 1024 * 1024;
        self.reserve_bytes(credit)?;
        self.calibration_publication_credit = Some(credit);
        Ok(())
    }

    pub(crate) fn reserve_readiness_invocation(&mut self) -> Result<()> {
        let Some(storage) = &self.readiness_storage else {
            return Ok(());
        };
        if self.poisoned || storage.staging_reserved {
            return Err(self.poison(process_error(
                "readiness storage cannot reserve before proven cleanup",
            )));
        }
        let bytes = self.readiness_call_bytes()?;
        self.reserve_bytes(bytes)?;
        let storage = self.readiness_storage.as_mut().unwrap();
        storage.staging_reserved = true;
        storage.artifact_credit = self.limits.artifact_byte_cap();
        storage.streams_retained = false;
        Ok(())
    }

    fn readiness_call_bytes(&self) -> Result<u64> {
        self.limits
            .raw_byte_cap()
            .checked_add(
                self.limits
                    .per_stream_byte_cap()
                    .checked_mul(2)
                    .ok_or_else(|| process_error("readiness storage byte overflow"))?,
            )
            .and_then(|n| n.checked_add(MAX_NATIVE_DECK_BYTES as u64))
            .and_then(|n| n.checked_add(MAX_PRIVATE_TEMP_BYTES))
            .and_then(|n| n.checked_add(self.limits.artifact_byte_cap()))
            .and_then(|n| n.checked_add(MAX_STAGED_NATIVE_SOURCE_TREE_BYTES))
            .ok_or_else(|| process_error("readiness storage byte overflow"))
    }

    /// Prepay each concurrent call against the single attempt before either child
    /// starts. A worker gets one call, the same absolute deadline and no publication
    /// credit of its own. Unused bytes return only after its bounded result joins.
    pub(crate) fn fork_calibration_call(&mut self) -> Result<Self> {
        if self.poisoned
            || self.call_credit.is_some()
            || self.calibration_publication_credit.is_none()
            || self.parallel_calls >= self.maximum_parallel_calls
            || self.launches + self.parallel_native_calls >= self.limits.maximum_child_invocations()
        {
            return Err(self.poison(process_error(
                "parallel calibration call cannot be reserved",
            )));
        }
        let credit = self.readiness_call_bytes()?;
        self.reserve_bytes(credit)?;
        self.parallel_calls += 1;
        self.parallel_native_calls += 1;
        let mut worker = Self::try_new(&self.limits)?;
        self.inherit_worker_clock(&mut worker)?;
        worker.call_credit = Some(credit);
        worker.acceptance_storage = self.acceptance_storage;
        worker.calibration_publication_credit = Some(0);
        worker.readiness_storage = Some(ReadinessStorage {
            staging_reserved: false,
            artifact_credit: 0,
            streams_retained: false,
            summary_credit: 0,
        });
        worker.reserve_readiness_invocation()?;
        Ok(worker)
    }

    /// A pooled profile prepays every call of one dispatch window before any
    /// child starts. Only the exact pooled coordinator raises the pair bound.
    pub(crate) fn enable_pooled_calibration_window(&mut self, calls: u64) -> Result<()> {
        if self.poisoned
            || self.acceptance_storage
            || self.calibration_publication_credit.is_none()
            || self.launches != 0
            || self.parallel_calls != 0
            || calls < 2
        {
            return Err(self.poison(process_error(
                "pooled calibration window must be set once before dispatch",
            )));
        }
        self.maximum_parallel_calls = calls;
        Ok(())
    }

    /// Reserve a call answered from an earlier native child with the same deck.
    /// It launches nothing and stages nothing, so it prepays only its two
    /// retained diagnostic-stream copies and one invocation artifact.
    pub(crate) fn fork_calibration_reuse(&mut self) -> Result<Self> {
        if self.poisoned
            || self.acceptance_storage
            || self.call_credit.is_some()
            || self.calibration_publication_credit.is_none()
            || self.parallel_calls >= self.maximum_parallel_calls
        {
            return Err(self.poison(process_error("reused calibration call cannot be reserved")));
        }
        let credit = self
            .limits
            .per_stream_byte_cap()
            .checked_mul(2)
            .and_then(|n| n.checked_add(self.limits.artifact_byte_cap()))
            .ok_or_else(|| process_error("reused call storage byte overflow"))?;
        self.reserve_bytes(credit)?;
        self.parallel_calls += 1;
        let mut worker = Self::try_new(&self.limits)?;
        self.inherit_worker_clock(&mut worker)?;
        worker.call_credit = Some(credit);
        worker.calibration_publication_credit = Some(0);
        worker.reuse_call = true;
        worker.reserve_bytes(credit)?;
        worker.readiness_storage = Some(ReadinessStorage {
            staging_reserved: true,
            artifact_credit: self.limits.artifact_byte_cap(),
            streams_retained: false,
            summary_credit: 0,
        });
        Ok(worker)
    }

    fn inherit_worker_clock(&mut self, worker: &mut Self) -> Result<()> {
        self.check_deadline_at(worker.last_observed)?;
        worker.started = self.started;
        worker.last_observed = self.last_observed;
        worker.deadline = self.deadline;
        Ok(())
    }

    pub(crate) fn join_calibration_call(&mut self, worker: Self) -> Result<()> {
        let credit = worker
            .call_credit
            .ok_or_else(|| process_error("worker lacks call credit"))?;
        if self.parallel_calls == 0
            || self.parallel_native_calls > self.parallel_calls
            || (!worker.reuse_call && self.parallel_native_calls == 0)
            || (worker.reuse_call && self.parallel_native_calls == self.parallel_calls)
            || worker.started != self.started
            || worker.acceptance_storage != self.acceptance_storage
            || worker.deadline != self.deadline
            || worker.launches > u64::from(!worker.reuse_call)
            || worker.spawned_children > worker.launches
            || worker.reserved_artifact_bytes > credit
        {
            return Err(self.poison(process_error(
                "parallel calibration accounting is inconsistent",
            )));
        }
        self.parallel_calls -= 1;
        self.parallel_native_calls -= u64::from(!worker.reuse_call);
        self.reserved_artifact_bytes -= credit - worker.reserved_artifact_bytes;
        self.launches += worker.launches;
        self.spawned_children += worker.spawned_children;
        self.last_observed = self.last_observed.max(worker.last_observed);
        self.poisoned |= worker.poisoned;
        Ok(())
    }

    /// Call only after cleanup_staged_native_sources succeeds. Failures retain
    /// the full staging reservation, even if cleanup removed some files.
    pub(crate) fn release_readiness_staging_after_cleanup(&mut self) -> Result<()> {
        let Some(storage) = &mut self.readiness_storage else {
            return Ok(());
        };
        if !storage.staging_reserved || self.poisoned || self.reuse_call {
            return Err(self.poison(process_error(
                "readiness staging has no releasable reservation",
            )));
        }
        storage.staging_reserved = false;
        self.reserved_artifact_bytes -= MAX_STAGED_NATIVE_SOURCE_TREE_BYTES;
        Ok(())
    }

    pub(crate) fn admit_launch(&mut self) -> Result<RunLimits> {
        if self.poisoned {
            return Err(process_error(
                "native attempt is poisoned and cannot admit another child",
            ));
        }
        if self.reuse_call {
            return Err(self.poison(process_error(
                "a reused calibration call cannot launch a native child",
            )));
        }
        if self.launches
            >= self
                .call_credit
                .map_or(self.limits.maximum_child_invocations(), |_| 1)
            || self.parallel_calls != 0
        {
            return Err(self.poison(process_error(
                "native attempt reached its maximum child invocation count",
            )));
        }
        let now = NativeWallInstant::now().map_err(|error| self.poison(error))?;
        self.observe_clock(now)?;
        let remaining = self
            .deadline
            .checked_duration_since(now)
            .filter(|duration| !duration.is_zero())
            .ok_or_else(|| {
                self.poisoned = true;
                process_error("native attempt total wall deadline expired before child launch")
            })?;
        let child_limits = self
            .limits
            .capped_per_child_wall_timeout(remaining)
            .map_err(|error| {
                self.poisoned = true;
                process_error(format!(
                    "could not cap native child deadline to remaining attempt time: {error}"
                ))
            })?;
        self.launches = self.launches.checked_add(1).ok_or_else(|| {
            self.poisoned = true;
            process_error("native child invocation counter overflowed")
        })?;
        Ok(if self.readiness_storage.is_some() {
            child_limits.with_private_temporary_byte_cap(MAX_PRIVATE_TEMP_BYTES)
        } else {
            child_limits
        })
    }

    /// A completed final call still has to satisfy the total attempt deadline;
    /// there may be no subsequent launch at which to detect its expiry.
    pub(crate) fn check_deadline(&mut self) -> Result<()> {
        let now = NativeWallInstant::now().map_err(|error| self.poison(error))?;
        self.check_deadline_at(now)
    }

    fn check_deadline_at(&mut self, now: NativeWallInstant) -> Result<()> {
        self.observe_clock(now)?;
        if now >= self.deadline {
            return Err(self.poison(process_error("native attempt total wall deadline expired")));
        }
        Ok(())
    }

    fn observe_clock(&mut self, now: NativeWallInstant) -> Result<()> {
        self.started
            .observe_elapsed(&mut self.last_observed, now)
            .map(|_| ())
            .map_err(|error| self.poison(error))
    }

    #[cfg(test)]
    pub(crate) fn expire_for_test(&mut self) {
        self.deadline = NativeWallInstant::now().expect("test native wall clock is available");
    }

    /// Captured streams may be retained even after cancellation poisons launches.
    /// Amended readiness already reserved both full stream caps before the call;
    /// the legacy route charges the actual bounded bytes before writing them.
    pub(crate) fn reserve_native_diagnostic_streams(
        &mut self,
        stdout: u64,
        stderr: u64,
    ) -> Result<()> {
        if stdout > self.limits.per_stream_byte_cap() || stderr > self.limits.per_stream_byte_cap()
        {
            return Err(self.poison(process_error(
                "native diagnostic stream exceeds its configured byte cap",
            )));
        }
        if let Some(storage) = &mut self.readiness_storage {
            if !storage.staging_reserved || storage.streams_retained {
                return Err(self.poison(process_error(
                    "native diagnostic streams lack an unused call reservation",
                )));
            }
            storage.streams_retained = true;
            return Ok(());
        }
        let bytes = stdout.checked_add(stderr).ok_or_else(|| {
            self.poison(process_error(
                "native diagnostic stream byte counter overflowed",
            ))
        })?;
        self.reserve_bytes(bytes)
    }

    /// Consume only the failed call's unused prepaid artifact credit. This
    /// terminal record remains retainable after cancellation poisons launches;
    /// it cannot acquire new storage or reopen generic artifact reservation.
    pub(crate) fn reserve_native_process_failure(&mut self, bytes: u64) -> Result<()> {
        let available = self.readiness_storage.as_ref().is_some_and(|storage| {
            storage.staging_reserved
                && storage.streams_retained
                && bytes > 0
                && bytes <= 8192
                && bytes <= self.limits.artifact_byte_cap()
                && bytes <= storage.artifact_credit
        });
        if !available {
            return Err(self.poison(process_error(
                "native process failure lacks bounded unused prepaid artifact credit",
            )));
        }
        self.readiness_storage.as_mut().unwrap().artifact_credit = 0;
        Ok(())
    }

    pub(crate) fn reserve_artifact(&mut self, bytes: u64) -> Result<()> {
        if self.poisoned {
            return Err(process_error(
                "native attempt is poisoned and cannot reserve another artifact",
            ));
        }
        if bytes > self.limits.artifact_byte_cap() {
            return Err(self.poison(process_error(
                "native artifact exceeds its configured per-artifact byte cap",
            )));
        }
        if let Some(storage) = &mut self.readiness_storage {
            if bytes > storage.artifact_credit || !storage.staging_reserved {
                return Err(
                    self.poison(process_error("readiness artifact has no reserved storage"))
                );
            }
            storage.artifact_credit = 0;
            return Ok(());
        }
        self.reserve_bytes(bytes)
    }

    /// Reserve a prepared portable summary.  Its own checked evidence cap is
    /// enforced by `PreparedSummary`; this method only joins it to the attempt
    /// aggregate so the one-case backstop does not make canonical reports
    /// impossible to publish.
    pub(crate) fn reserve_summary(&mut self, bytes: u64) -> Result<()> {
        if self.poisoned {
            return Err(process_error(
                "native attempt is poisoned and cannot reserve another artifact",
            ));
        }
        self.reserve_terminal_summary(bytes)
    }

    /// Charge the complete terminal calibration package, including its owned
    /// marker, before writing report artifacts. A failed request may have poisoned
    /// launches; retaining its bounded diagnostics does not reopen admission.
    pub(crate) fn reserve_calibration_publication(
        &mut self,
        prepared: &super::calibration::PreparedCalibration,
    ) -> Result<()> {
        let mut bytes = prepared.summary().len() as u64 + 256;
        for artifact in prepared.artifacts().values() {
            let length = artifact.len() as u64;
            if length > self.limits.artifact_byte_cap() {
                return Err(self.poison(process_error(
                    "calibration artifact exceeds its configured per-artifact byte cap",
                )));
            }
            bytes = bytes.checked_add(length).ok_or_else(|| {
                self.poison(process_error(
                    "calibration publication byte counter overflowed",
                ))
            })?;
        }
        if let Some(credit) = self.calibration_publication_credit {
            let artifacts = bytes - prepared.summary().len() as u64 - 256;
            if artifacts > credit {
                return Err(self.poison(process_error(
                    "calibration publication exceeds prepaid storage",
                )));
            }
            self.reserve_terminal_summary(prepared.summary().len() as u64)?;
            self.calibration_publication_credit = Some(0);
            Ok(())
        } else {
            self.reserve_bytes(bytes)
        }
    }

    /// Use only prepaid diagnostic report storage, including after a fatal child.
    pub(crate) fn reserve_preparation_diagnostic_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            24,
            self.limits.artifact_byte_cap() as usize,
        )
    }

    pub(crate) fn reserve_preparation_qualification_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            686,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_source_point_qualification_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            690,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_preparation_precision_probe_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            1,
            self.limits.artifact_byte_cap() as usize,
        )
    }

    pub(crate) fn reserve_bounded_recovery_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            4,
            self.limits.artifact_byte_cap() as usize,
        )
    }

    pub(crate) fn reserve_five_case_probe_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            5,
            self.limits.artifact_byte_cap() as usize,
        )
    }

    pub(crate) fn reserve_full51_precision_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            5,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_clock_truncation_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            6,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_clock_balance_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            7,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_pilot_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            145,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_settling_probe_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            72,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    pub(crate) fn reserve_clock_quarter_grid_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
    ) -> Result<()> {
        self.reserve_preparation_publication(
            reports,
            terminal,
            101,
            super::evidence::MAX_SUMMARY_BYTES,
        )
    }

    fn reserve_preparation_publication(
        &mut self,
        reports: &[Vec<u8>],
        terminal: &[u8],
        count: usize,
        terminal_cap: usize,
    ) -> Result<()> {
        if reports.len() != count || terminal.len() > terminal_cap {
            return Err(self.poison(process_error("invalid diagnostic publication bounds")));
        }
        let mut total = 0_u64;
        for report in reports {
            if report.len() as u64 > self.limits.artifact_byte_cap() {
                return Err(self.poison(process_error("diagnostic case report exceeds cap")));
            }
            total = total
                .checked_add(report.len() as u64)
                .ok_or_else(|| process_error("diagnostic publication size overflow"))?;
        }
        if !self
            .calibration_publication_credit
            .is_some_and(|credit| total <= credit && credit > 0)
        {
            return Err(self.poison(process_error(
                "diagnostic publication exceeds prepaid storage",
            )));
        }
        self.reserve_terminal_summary(terminal.len() as u64)?;
        self.calibration_publication_credit = Some(0);
        Ok(())
    }

    /// A terminal R2 attempt may still write its one final bounded summary
    /// after the first failure has poisoned child admission.  This does not
    /// reopen artifacts or launches; it only accounts for the immutable
    /// failure record that explains why the attempt stopped.
    pub(crate) fn reserve_terminal_summary(&mut self, bytes: u64) -> Result<()> {
        if let Some(storage) = &mut self.readiness_storage {
            if bytes > storage.summary_credit {
                return Err(self.poison(process_error(
                    "readiness summary exceeds its reserved storage",
                )));
            }
            storage.summary_credit = 0;
            return Ok(());
        }
        self.reserve_bytes(bytes)
    }

    fn reserve_bytes(&mut self, bytes: u64) -> Result<()> {
        let total = self
            .reserved_artifact_bytes
            .checked_add(bytes)
            .ok_or_else(|| {
                self.poisoned = true;
                process_error("native attempt artifact byte counter overflowed")
            })?;
        if total > self.call_credit.unwrap_or(self.limits.attempt_byte_cap()) {
            return Err(self.poison(process_error(
                "native attempt artifacts exceed their aggregate byte cap",
            )));
        }
        self.reserved_artifact_bytes = total;
        Ok(())
    }

    fn poison(&mut self, error: Error) -> Error {
        self.poisoned = true;
        error
    }

    fn poison_after_incomplete_child(&mut self) {
        self.poisoned = true;
    }

    pub(crate) fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    pub(crate) fn launch_count(&self) -> u64 {
        self.launches
    }

    pub(crate) fn spawned_child_count(&self) -> u64 {
        self.spawned_children
    }

    // Admission consumes a reservation even when cancellation or spawn fails.
    // Only the successful OS-spawn boundary may count an actual child.
    pub(crate) fn record_child_spawn(&mut self) {
        debug_assert!(self.spawned_children < self.launches);
        self.spawned_children += 1;
    }

    /// The R2 readiness transaction stops at its first failure even when the
    /// failure occurred before a child could be admitted.  Marking the shared
    /// budget terminal makes a later accidental retry fail closed as well.
    pub(crate) fn poison_after_terminal_failure(&mut self) {
        self.poisoned = true;
    }

    pub(crate) fn reserved_artifact_bytes(&self) -> u64 {
        self.reserved_artifact_bytes
    }

    pub(crate) fn raw_byte_cap(&self) -> u64 {
        self.limits.raw_byte_cap()
    }

    pub(crate) fn artifact_byte_cap(&self) -> u64 {
        self.limits.artifact_byte_cap()
    }

    pub(crate) fn is_reuse_call(&self) -> bool {
        self.reuse_call
    }

    /// Uneven-grid calibration only, once, before dispatch.
    pub(crate) fn enable_raw_deletion(&mut self) -> Result<()> {
        if self.poisoned
            || self.raw_deletion
            || self.launches != 0
            || self.call_credit.is_some()
            || self.calibration_publication_credit.is_none()
        {
            return Err(self.poison(process_error(
                "raw deletion must be enabled once on a calibration budget before dispatch",
            )));
        }
        self.reserve_bytes(RAW_REMOVAL_MANIFEST_CREDIT)?;
        self.raw_deletion = true;
        self.removal_manifest_credit = Some(RAW_REMOVAL_MANIFEST_CREDIT);
        Ok(())
    }

    /// Use the prepaid removal-list credit once, also after a hard stop.
    pub(crate) fn claim_removal_manifest_credit(&mut self, bytes: u64) -> Result<()> {
        match self.removal_manifest_credit {
            Some(credit) if self.raw_deletion && bytes <= credit => {
                self.removal_manifest_credit = None;
                Ok(())
            }
            _ => Err(self.poison(process_error(
                "the raw-removal manifest exceeds its prepaid credit",
            ))),
        }
    }

    /// A validated condition's compact row or one raw-removal record, written
    /// between dispatch windows.
    pub(crate) fn reserve_retirement_artifact(&mut self, bytes: u64) -> Result<()> {
        if self.poisoned
            || !self.raw_deletion
            || self.parallel_calls != 0
            || self.call_credit.is_some()
            || bytes > self.limits.artifact_byte_cap()
        {
            return Err(self.poison(process_error(
                "retirement artifact has no reservation between dispatch windows",
            )));
        }
        self.reserve_bytes(bytes)
    }

    /// Return one deleted raw's reservation. Every native child retained at
    /// most `raw_byte_cap` raw bytes in its call reservation.
    pub(crate) fn release_deleted_raw(&mut self) -> Result<()> {
        let raw = self.limits.raw_byte_cap();
        if self.poisoned
            || !self.raw_deletion
            || self.parallel_calls != 0
            || self.call_credit.is_some()
            || self.deleted_raws >= self.spawned_children
            || self.reserved_artifact_bytes < raw
        {
            return Err(self.poison(process_error("a deleted raw has no retained reservation")));
        }
        self.reserved_artifact_bytes -= raw;
        self.deleted_raws += 1;
        Ok(())
    }

    pub(crate) fn deleted_raw_count(&self) -> u64 {
        self.deleted_raws
    }
}

pub(crate) fn run_checked_native(
    checked: &CheckedRunInputs<'_>,
    profile: &ReferenceProfile,
    run_dir: &Path,
    budget: &mut AttemptBudget,
    interrupted: &AtomicBool,
    admission: Option<&NativeAttemptAdmission>,
) -> Result<ProcessResult> {
    if corrected_r2_inputs(checked.inputs)
        && !budget
            .readiness_storage
            .as_ref()
            .is_some_and(|storage| storage.staging_reserved)
    {
        return Err(budget.poison(process_error(
            "amended R2 native call lacks its storage reservation",
        )));
    }
    if calibration_r2_inputs(checked.inputs) && budget.calibration_publication_credit.is_none() {
        return Err(budget.poison(process_error(
            "calibration requires prepaid calibration evidence storage",
        )));
    }
    if checked.inputs.native_input_recipe().is_some() {
        admission
            .ok_or_else(|| {
                process_error(
                    "R2 native launch requires a saved attempt-time issue-status admission",
                )
            })?
            .verify_for_inputs(checked.inputs, profile)?;
    } else if admission.is_some() {
        return Err(process_error(
            "historical non-R2 native launch must not receive an R2 attempt admission",
        ));
    }
    let record_contained_timeout = admission.is_some_and(NativeAttemptAdmission::records_failures);
    run_checked_recording(
        checked,
        run_dir,
        budget,
        record_contained_timeout,
        |child_limits, on_spawn| {
            run_native(
                checked.executable(),
                run_dir,
                child_limits,
                interrupted,
                on_spawn,
            )
        },
    )
}

#[cfg(test)]
fn run_checked<F>(
    checked: &CheckedRunInputs<'_>,
    run_dir: &Path,
    budget: &mut AttemptBudget,
    launch: F,
) -> Result<ProcessResult>
where
    F: FnOnce(&RunLimits, &mut dyn FnMut()) -> Result<ProcessResult>,
{
    run_checked_recording(checked, run_dir, budget, false, launch)
}

/// `record_contained_timeout` is true only for an admission that records
/// failures (the pilot, the settling probe, the uneven calibration). A child that
/// only exceeded its wall timeout, and whose whole process group was verified
/// gone, then leaves the attempt usable; the caller records the failed request.
fn run_checked_recording<F>(
    checked: &CheckedRunInputs<'_>,
    run_dir: &Path,
    budget: &mut AttemptBudget,
    record_contained_timeout: bool,
    launch: F,
) -> Result<ProcessResult>
where
    F: FnOnce(&RunLimits, &mut dyn FnMut()) -> Result<ProcessResult>,
{
    if let Err(error) = checked.require_run_directory(run_dir) {
        return Err(budget.poison(error));
    }
    if let Err(error) = checked.verify_identities() {
        return Err(budget.poison(error));
    }
    let child_limits = budget.admit_launch()?;
    let mut spawned = false;
    let child = launch(&child_limits, &mut || spawned = true);
    if spawned {
        budget.record_child_spawn();
    }
    let post_launch_identity = checked.verify_identities();
    match (child, post_launch_identity) {
        (Ok(result), Ok(())) => {
            if !(record_contained_timeout && result.is_contained_timeout())
                && (result.timed_out()
                    || result.interrupted()
                    || result.required_sigkill()
                    || result.stream_cleanup_error().is_some())
            {
                budget.poison_after_incomplete_child();
            }
            Ok(result)
        }
        (Ok(_), Err(identity_error)) => Err(budget.poison(identity_error)),
        (Err(child_error), Ok(())) => Err(budget.poison(child_error)),
        (Err(child_error), Err(identity_error)) => Err(budget.poison(process_error(format!(
            "native child failed: {child_error}; post-launch identity check also failed: {identity_error}"
        )))),
    }
}

#[cfg(test)]
fn run_checked_bounded_for_test(
    checked: &CheckedRunInputs<'_>,
    run_dir: &Path,
    budget: &mut AttemptBudget,
    arguments: &[OsString],
    interrupted: &AtomicBool,
) -> Result<ProcessResult> {
    run_checked(checked, run_dir, budget, |child_limits, on_spawn| {
        run_bounded_observing_spawn(
            checked.executable(),
            arguments,
            run_dir,
            child_limits,
            interrupted,
            on_spawn,
        )
    })
}

fn run_native(
    executable: &Path,
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
    on_spawn: &mut dyn FnMut(),
) -> Result<ProcessResult> {
    let arguments = native_arguments();
    run_bounded_observing_spawn(
        executable,
        &arguments,
        run_dir,
        limits,
        interrupted,
        on_spawn,
    )
}

fn native_arguments() -> [OsString; 5] {
    [
        OsString::from("-n"),
        OsString::from("-D"),
        OsString::from("ngbehavior=hsa"),
        OsString::from("-b"),
        OsString::from("deck.cir"),
    ]
}

/// Copy exactly the checked source closure reachable from the R2 deck into the
/// private per-call tree.  The Liberty blob remains part of the input snapshot
/// and provenance record, but no deck directive reaches it, so it must not be
/// made available to ngspice.
///
/// Callers must stage before rendering an R2 deck.  A subsequent
/// [`CheckedRunInputs`] check rehashes the tree immediately before and after a
/// child call, so a staged tree cannot silently drift into a different model
/// experiment.
pub(crate) fn stage_native_sources(
    inputs: &InputManifest,
    run_dir: &Path,
) -> Result<StagedNativeSourceIndex> {
    let recipe = inputs.native_input_recipe().ok_or_else(|| {
        process_error("native source staging requires a reviewed R2 native input recipe")
    })?;
    verify_snapshot_inputs(inputs).map_err(|error| {
        process_error(format!(
            "verified input snapshot identity changed before native staging: {error}"
        ))
    })?;
    verify_r2_direct_device_closure(inputs).map_err(|error| {
        process_error(format!(
            "R2 checked source closure is not compatible with the maximum-step proof: {error}"
        ))
    })?;
    verify_regular_run_directory(run_dir)?;

    let staged_root = run_dir.join(recipe.staged_source_root().as_path());
    create_private_staged_root(&staged_root)?;

    let result = (|| {
        let snapshot_root = inputs.snapshot_root().ok_or_else(|| {
            process_error("native source staging requires a verified source snapshot")
        })?;
        let sources = deck_reachable_sources(inputs)?;
        let mut staged_bytes = 0_u64;
        for source in sources {
            let bytes = read_checked_staging_source(snapshot_root, source)?;
            staged_bytes = staged_bytes
                .checked_add(u64::try_from(bytes.len()).map_err(|_| {
                    process_error("staged native source length does not fit the byte budget")
                })?)
                .ok_or_else(|| process_error("staged native source byte counter overflowed"))?;
            if staged_bytes > MAX_STAGED_NATIVE_SOURCE_TREE_BYTES {
                return Err(process_error(
                    "staged native source closure exceeds its configured byte cap",
                ));
            }
            write_staged_source(&staged_root, source.relative_path(), &bytes)?;
        }

        verify_staged_native_sources(inputs, run_dir)?;
        verify_snapshot_inputs(inputs).map_err(|error| {
            process_error(format!(
                "verified input snapshot identity changed during native staging: {error}"
            ))
        })?;
        StagedNativeSourceIndex::from_r2_manifest(inputs).map_err(|error| {
            process_error(format!(
                "could not derive the checked R2 staged source index: {error}"
            ))
        })
    })();

    if result.is_err() {
        // Do not attempt recursive cleanup here.  The tree is intentionally
        // left for the owning attempt directory cleanup rather than risking a
        // destructive traversal after an unexpected filesystem change.
    }
    result
}

/// Recheck the exact staged R2 source closure without trusting its original
/// copy operation.  This rejects extra files as well as changed, missing, or
/// symlinked expected files.
pub(crate) fn verify_staged_native_sources(
    inputs: &InputManifest,
    run_dir: &Path,
) -> Result<StagedNativeSourceIndex> {
    let recipe = inputs.native_input_recipe().ok_or_else(|| {
        process_error("staged-source verification requires a reviewed R2 native input recipe")
    })?;
    verify_regular_run_directory(run_dir)?;
    let staged_root = run_dir.join(recipe.staged_source_root().as_path());
    verify_private_staged_root(&staged_root)?;

    let sources = deck_reachable_sources(inputs)?;
    let expected = sources
        .iter()
        .map(|source| source.relative_path().as_str().to_owned())
        .collect::<BTreeSet<_>>();
    let actual = collect_staged_source_paths(&staged_root)?;
    if actual != expected {
        return Err(process_error(
            "staged native source tree is not the exact deck-reachable closure",
        ));
    }

    let mut staged_bytes = 0_u64;
    for source in sources {
        let bytes = read_checked_staging_source(&staged_root, source)?;
        staged_bytes = staged_bytes
            .checked_add(u64::try_from(bytes.len()).map_err(|_| {
                process_error("staged native source length does not fit the byte budget")
            })?)
            .ok_or_else(|| process_error("staged native source byte counter overflowed"))?;
        if staged_bytes > MAX_STAGED_NATIVE_SOURCE_TREE_BYTES {
            return Err(process_error(
                "staged native source closure exceeds its configured byte cap",
            ));
        }
    }
    StagedNativeSourceIndex::from_r2_manifest(inputs).map_err(|error| {
        process_error(format!(
            "could not derive the checked R2 staged source index: {error}"
        ))
    })
}

/// Remove one already-verified R2 staging tree after its per-call evidence has
/// been reserved.  The caller owns the ordering: this helper deliberately
/// refuses to clean an unverified, changed, extra, or symlinked tree so a
/// failed cleanup poisons the native attempt instead of broadening deletion.
pub(crate) fn cleanup_staged_native_sources(
    inputs: &InputManifest,
    run_dir: &Path,
    expected_index: &StagedNativeSourceIndex,
) -> Result<()> {
    let actual = verify_staged_native_sources(inputs, run_dir)?;
    if &actual != expected_index {
        return Err(process_error(
            "staged native source index changed before owned cleanup",
        ));
    }
    let recipe = inputs.native_input_recipe().ok_or_else(|| {
        process_error("staged-source cleanup requires a reviewed R2 native input recipe")
    })?;
    let staged_root = run_dir.join(recipe.staged_source_root().as_path());
    remove_private_staged_tree(&staged_root)
}

/// Exclusively create the one canonical deck in an owned R2 run directory.
/// The renderer provides the expected hash; this boundary refuses an existing
/// deck and rehashes the exact bytes after a durable private write.
pub(crate) fn write_checked_native_deck(
    run_dir: &Path,
    bytes: &[u8],
    expected_sha256: &Sha256,
) -> Result<()> {
    if bytes.len() > MAX_NATIVE_DECK_BYTES {
        return Err(process_error(
            "canonical native deck exceeds its bounded byte cap",
        ));
    }
    verify_regular_run_directory(run_dir)?;
    let deck = run_dir.join(DECK_FILE_NAME);
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
    let mut file = options
        .open(&deck)
        .map_err(|error| process_error(format!("could not create canonical deck.cir: {error}")))?;
    file.write_all(bytes)
        .map_err(|error| process_error(format!("could not write canonical deck.cir: {error}")))?;
    file.sync_all()
        .map_err(|error| process_error(format!("could not sync canonical deck.cir: {error}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&deck, fs::Permissions::from_mode(0o600)).map_err(|error| {
            process_error(format!("could not restrict canonical deck.cir: {error}"))
        })?;
    }
    verify_regular_private_file_identity(&deck, expected_sha256, "deck.cir")
}

fn remove_private_staged_tree(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        process_error(format!(
            "could not inspect staged native cleanup root: {error}"
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(process_error(
            "staged native cleanup root is not an owned regular non-symlink directory",
        ));
    }
    let entries = fs::read_dir(path).map_err(|error| {
        process_error(format!(
            "could not read staged native cleanup root: {error}"
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            process_error(format!(
                "could not enumerate staged native cleanup entry: {error}"
            ))
        })?;
        let child = entry.path();
        let metadata = fs::symlink_metadata(&child).map_err(|error| {
            process_error(format!(
                "could not inspect staged native cleanup entry: {error}"
            ))
        })?;
        if metadata.file_type().is_symlink() {
            return Err(process_error(
                "staged native cleanup rejects a symlinked entry",
            ));
        }
        if metadata.is_dir() {
            remove_private_staged_tree(&child)?;
        } else if metadata.is_file() {
            fs::remove_file(&child).map_err(|error| {
                process_error(format!(
                    "could not delete staged native source file: {error}"
                ))
            })?;
        } else {
            return Err(process_error(
                "staged native cleanup found a non-regular entry",
            ));
        }
    }
    fs::remove_dir(path).map_err(|error| {
        process_error(format!("could not remove staged native directory: {error}"))
    })
}

fn deck_reachable_sources<'a>(inputs: &'a InputManifest) -> Result<Vec<&'a SourceEntry>> {
    let by_path = inputs
        .sources()
        .iter()
        .map(|source| (source.relative_path().as_str(), source))
        .collect::<BTreeMap<_, _>>();
    let mut pending = inputs
        .include_recipe()
        .iter()
        .map(|entry| entry.relative_path().as_str().to_owned())
        .collect::<Vec<_>>();
    let mut selected = BTreeSet::new();

    while let Some(path) = pending.pop() {
        if !selected.insert(path.clone()) {
            continue;
        }
        let source = by_path.get(path.as_str()).ok_or_else(|| {
            process_error("native include recipe references a source outside the checked snapshot")
        })?;
        pending.extend(
            source
                .include_dependencies()
                .iter()
                .map(|dependency| dependency.as_str().to_owned()),
        );
    }

    let sources = inputs
        .sources()
        .iter()
        .filter(|source| selected.contains(source.relative_path().as_str()))
        .collect::<Vec<_>>();
    if sources.len() != selected.len() {
        return Err(process_error(
            "native source closure could not be resolved from the checked snapshot",
        ));
    }
    Ok(sources)
}

fn create_private_staged_root(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(_) => {
            return Err(process_error(
                "private native source staging directory already exists",
            ))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(process_error(format!(
                "could not inspect private native source staging directory: {error}"
            )))
        }
    }
    fs::create_dir(path).map_err(|error| {
        process_error(format!(
            "could not create private native source staging directory: {error}"
        ))
    })?;
    set_private_staged_directory_permissions(path)
}

fn verify_private_staged_root(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        process_error(format!(
            "could not inspect private native source staging directory: {error}"
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(process_error(
            "private native source staging directory is not a regular non-symlink directory",
        ));
    }
    Ok(())
}

fn set_private_staged_directory_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|error| {
            process_error(format!(
                "could not restrict private native source staging directory: {error}"
            ))
        })?;
    }
    Ok(())
}

fn write_staged_source(
    staged_root: &Path,
    relative_path: &RelativePath,
    bytes: &[u8],
) -> Result<()> {
    let parent = staged_parent_directory(staged_root, relative_path)?;
    let destination = parent.join(
        relative_path
            .as_path()
            .file_name()
            .expect("validated relative source path has a file name"),
    );
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
    let mut file = options.open(&destination).map_err(|error| {
        process_error(format!(
            "could not create staged native source {}: {error}",
            relative_path.as_str()
        ))
    })?;
    file.write_all(bytes).map_err(|error| {
        process_error(format!(
            "could not write staged native source {}: {error}",
            relative_path.as_str()
        ))
    })?;
    file.sync_all().map_err(|error| {
        process_error(format!(
            "could not sync staged native source {}: {error}",
            relative_path.as_str()
        ))
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&destination, fs::Permissions::from_mode(0o600)).map_err(|error| {
            process_error(format!(
                "could not restrict staged native source {}: {error}",
                relative_path.as_str()
            ))
        })?;
    }
    Ok(())
}

fn staged_parent_directory(staged_root: &Path, relative_path: &RelativePath) -> Result<PathBuf> {
    let mut directory = staged_root.to_path_buf();
    let components = relative_path
        .as_path()
        .parent()
        .expect("validated relative source path has a parent")
        .components();
    for component in components {
        directory.push(component.as_os_str());
        match fs::symlink_metadata(&directory) {
            Ok(metadata) if !metadata.file_type().is_symlink() && metadata.is_dir() => {}
            Ok(_) => {
                return Err(process_error(format!(
                    "staged native source parent for {} is not a regular non-symlink directory",
                    relative_path.as_str()
                )))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&directory).map_err(|error| {
                    process_error(format!(
                        "could not create staged native source parent for {}: {error}",
                        relative_path.as_str()
                    ))
                })?;
                set_private_staged_directory_permissions(&directory)?;
            }
            Err(error) => {
                return Err(process_error(format!(
                    "could not inspect staged native source parent for {}: {error}",
                    relative_path.as_str()
                )))
            }
        }
    }
    Ok(directory)
}

fn read_checked_staging_source(root: &Path, source: &SourceEntry) -> Result<Vec<u8>> {
    let path = checked_staged_source_path(root, source.relative_path())?;
    let bytes = read_regular_file_with_cap(
        &path,
        &format!("staged native source {}", source.relative_path().as_str()),
        MAX_STAGED_NATIVE_SOURCE_FILE_BYTES,
    )?;
    let actual = format!("{:x}", DigestSha256::digest(&bytes));
    if actual != source.sha256().as_str() {
        return Err(process_error(format!(
            "staged native source {} sha256 does not match its checked identity",
            source.relative_path().as_str()
        )));
    }
    Ok(bytes)
}

fn checked_staged_source_path(root: &Path, relative_path: &RelativePath) -> Result<PathBuf> {
    verify_private_staged_root(root)?;
    let mut current = root.to_path_buf();
    let components = relative_path.as_path().components().collect::<Vec<_>>();
    for (index, component) in components.iter().enumerate() {
        current.push(component.as_os_str());
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            process_error(format!(
                "could not inspect staged native source {}: {error}",
                relative_path.as_str()
            ))
        })?;
        if metadata.file_type().is_symlink() {
            return Err(process_error(format!(
                "staged native source {} contains a symlink",
                relative_path.as_str()
            )));
        }
        if index + 1 == components.len() {
            if !metadata.is_file() {
                return Err(process_error(format!(
                    "staged native source {} is not a regular file",
                    relative_path.as_str()
                )));
            }
        } else if !metadata.is_dir() {
            return Err(process_error(format!(
                "staged native source {} has a non-directory ancestor",
                relative_path.as_str()
            )));
        }
    }
    Ok(current)
}

fn read_regular_file_with_cap(path: &Path, label: &str, cap: u64) -> Result<Vec<u8>> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| process_error(format!("could not inspect {label}: {error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > cap {
        return Err(process_error(format!(
            "{label} is not a bounded regular non-symlink file"
        )));
    }
    #[cfg(unix)]
    if {
        use std::os::unix::fs::MetadataExt;
        metadata.nlink() != 1
    } {
        return Err(process_error(format!(
            "{label} is not a private single-link staged file"
        )));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let file = options
        .open(path)
        .map_err(|error| process_error(format!("could not open {label} safely: {error}")))?;
    let opened = file
        .metadata()
        .map_err(|error| process_error(format!("could not inspect opened {label}: {error}")))?;
    if !opened.is_file() || opened.len() > cap {
        return Err(process_error(format!(
            "{label} changed to an unsafe type or size while it was checked"
        )));
    }
    #[cfg(unix)]
    if {
        use std::os::unix::fs::MetadataExt;
        opened.nlink() != 1
    } {
        return Err(process_error(format!(
            "{label} changed to a non-private hard-linked file while it was checked"
        )));
    }
    let mut bytes = Vec::new();
    file.take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| process_error(format!("could not read {label}: {error}")))?;
    if bytes.len() > usize::try_from(cap).unwrap_or(usize::MAX) {
        return Err(process_error(format!(
            "{label} exceeds its configured byte cap"
        )));
    }
    Ok(bytes)
}

fn collect_staged_source_paths(staged_root: &Path) -> Result<BTreeSet<String>> {
    let mut paths = BTreeSet::new();
    collect_staged_source_paths_at(staged_root, Path::new(""), &mut paths)?;
    Ok(paths)
}

fn collect_staged_source_paths_at(
    staged_root: &Path,
    relative: &Path,
    paths: &mut BTreeSet<String>,
) -> Result<()> {
    let directory = staged_root.join(relative);
    let metadata = fs::symlink_metadata(&directory).map_err(|error| {
        process_error(format!(
            "could not inspect staged native source directory {}: {error}",
            directory.display()
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(process_error(
            "staged native source tree contains an unsafe directory",
        ));
    }
    for entry in fs::read_dir(&directory).map_err(|error| {
        process_error(format!(
            "could not enumerate staged native source directory {}: {error}",
            directory.display()
        ))
    })? {
        let entry = entry.map_err(|error| {
            process_error(format!(
                "could not read staged native source directory entry: {error}"
            ))
        })?;
        let child_relative = relative.join(entry.file_name());
        let child = staged_root.join(&child_relative);
        let metadata = fs::symlink_metadata(&child).map_err(|error| {
            process_error(format!(
                "could not inspect staged native source {}: {error}",
                child.display()
            ))
        })?;
        if metadata.file_type().is_symlink() {
            return Err(process_error(
                "staged native source tree contains a symlink",
            ));
        }
        if metadata.is_dir() {
            collect_staged_source_paths_at(staged_root, &child_relative, paths)?;
        } else if metadata.is_file() {
            let path = child_relative.to_str().ok_or_else(|| {
                process_error("staged native source tree contains a non-UTF-8 path")
            })?;
            paths.insert(path.to_owned());
        } else {
            return Err(process_error(
                "staged native source tree contains a non-regular file",
            ));
        }
    }
    Ok(())
}

fn process_error(message: impl Into<String>) -> Error {
    Error::Process(message.into())
}

#[derive(Clone, Copy)]
pub(crate) enum AcceptanceCodeProbe {
    Head,
    Status,
    BuildFiles,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcessOutput {
    NativeTrace,
    RepositoryProbe,
}

/// Fixed read-only Git operations. Reuse process-group containment, bounded
/// streams, private HOME/TMP and the sleep-inclusive clock; no shell or caller
/// command is accepted. Each call owns its exclusively created probe directory.
pub(crate) fn acceptance_code_probe(
    repository: &Path,
    directory: &Path,
    probe: AcceptanceCodeProbe,
    limits: &RunLimits,
    interrupted: &AtomicBool,
) -> Result<Vec<u8>> {
    let mut arguments: Vec<OsString> = [
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.untrackedCache=false",
        "-c",
        "core.hooksPath=/dev/null",
        "-C",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    arguments.push(repository.as_os_str().to_owned());
    let selected: &[&str] = match probe {
        AcceptanceCodeProbe::Head => &["rev-parse", "--verify", "HEAD"],
        AcceptanceCodeProbe::Status => &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
        AcceptanceCodeProbe::BuildFiles => &[
            "ls-files",
            "-z",
            "--",
            "Cargo.toml",
            "Cargo.lock",
            "build.rs",
            "rust-toolchain",
            "rust-toolchain.toml",
            ".cargo",
            "src",
            "fixtures",
            "tests",
        ],
    };
    arguments.extend(selected.iter().map(|s| OsString::from(*s)));
    let result = run_bounded_observing_spawn_output(
        Path::new("/usr/bin/git"),
        &arguments,
        directory,
        &limits.for_acceptance_code_probe(),
        interrupted,
        &mut || {},
        ProcessOutput::RepositoryProbe,
    )?;
    if let Some(reason) = probe_failure_reason(&result) {
        let name = match probe {
            AcceptanceCodeProbe::Head => "head",
            AcceptanceCodeProbe::Status => "status",
            AcceptanceCodeProbe::BuildFiles => "files",
        };
        return Err(Error::approval(format!(
            "bounded acceptance repository identity probe failed: {name} {reason} after {} ms",
            result.elapsed().as_millis()
        )));
    }
    Ok(result.stdout().to_vec())
}

/// Names why a repository probe failed, so a stopped run records the cause.
/// The stderr excerpt is escaped and bounded; any stderr still fails.
fn probe_failure_reason(result: &ProcessResult) -> Option<String> {
    if result.timed_out() {
        Some("timed out".into())
    } else if result.interrupted() {
        Some("was interrupted".into())
    } else if result.required_sigkill() {
        Some("required SIGKILL".into())
    } else if let Some(error) = result.stream_cleanup_error() {
        Some(format!("stream cleanup failed ({error})"))
    } else if !result.exit_status().is_some_and(|status| status.success()) {
        Some(format!("exited with {:?}", result.exit_status()))
    } else if !result.stderr().is_empty() {
        let excerpt = &result.stderr()[..result.stderr().len().min(200)];
        Some(format!(
            "wrote {} stderr bytes: {}",
            result.stderr().len(),
            excerpt.escape_ascii()
        ))
    } else {
        None
    }
}

#[cfg(test)]
fn run_bounded(
    command: &Path,
    arguments: &[OsString],
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
) -> Result<ProcessResult> {
    run_bounded_observing_spawn(command, arguments, run_dir, limits, interrupted, &mut || {})
}

fn run_bounded_observing_spawn(
    command: &Path,
    arguments: &[OsString],
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
    on_spawn: &mut dyn FnMut(),
) -> Result<ProcessResult> {
    run_bounded_observing_spawn_output(
        command,
        arguments,
        run_dir,
        limits,
        interrupted,
        on_spawn,
        ProcessOutput::NativeTrace,
    )
}

fn run_bounded_observing_spawn_output(
    command: &Path,
    arguments: &[OsString],
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
    on_spawn: &mut dyn FnMut(),
    output: ProcessOutput,
) -> Result<ProcessResult> {
    if interrupted.load(Ordering::SeqCst) {
        return Ok(ProcessResult::unstarted());
    }
    prepare_run_directory(run_dir)?;
    private_outputs_within_cap(run_dir, limits)?;
    #[cfg(unix)]
    {
        return run_bounded_unix(
            command,
            arguments,
            run_dir,
            limits,
            interrupted,
            true,
            on_spawn,
            output,
        );
    }
    #[cfg(not(unix))]
    {
        let _ = (command, arguments, limits, output);
        Err(process_error(
            "the checked cell-current native runner is unsupported on this platform",
        ))
    }
}

#[cfg(test)]
fn run_bounded_without_env_clear_for_test(
    command: &Path,
    arguments: &[OsString],
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
) -> Result<ProcessResult> {
    if interrupted.load(Ordering::SeqCst) {
        return Ok(ProcessResult::unstarted());
    }
    prepare_run_directory(run_dir)?;
    #[cfg(unix)]
    {
        return run_bounded_unix(
            command,
            arguments,
            run_dir,
            limits,
            interrupted,
            false,
            &mut || {},
            ProcessOutput::NativeTrace,
        );
    }
    #[cfg(not(unix))]
    {
        let _ = (command, arguments, limits);
        Err(process_error(
            "the checked cell-current native runner is unsupported on this platform",
        ))
    }
}

fn prepare_run_directory(run_dir: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(run_dir).map_err(|error| {
        process_error(format!("could not inspect native run directory: {error}"))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(process_error(
            "native run directory is not a regular non-symlink directory",
        ));
    }
    for name in [PRIVATE_HOME_NAME, PRIVATE_TMP_NAME] {
        let directory = run_dir.join(name);
        match fs::symlink_metadata(&directory) {
            Ok(_) => {
                return Err(process_error(format!(
                    "private native child directory already exists: {name}"
                )))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&directory).map_err(|error| {
                    process_error(format!(
                        "could not create private native child directory: {error}"
                    ))
                })?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).map_err(
                        |error| {
                            process_error(format!(
                                "could not restrict private native child directory: {error}"
                            ))
                        },
                    )?;
                }
            }
            Err(error) => {
                return Err(process_error(format!(
                    "could not inspect private native child directory: {error}"
                )))
            }
        }
    }
    let raw = run_dir.join(RAW_FILE_NAME);
    match fs::symlink_metadata(&raw) {
        Ok(_) => Err(process_error(
            "native run directory already contains trace.raw before launch",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(process_error(format!(
            "could not inspect trace.raw before launch: {error}"
        ))),
    }
}

// The amended route permits only the canonical run files and one bounded
// private HOME/TMP tree. This read-only monitor never removes unknown output.
// Like the raw-file cap, it stops the child on observed overflow; it is not a
// filesystem quota and a child can overshoot between polling observations.
fn private_outputs_within_cap(run_dir: &Path, limits: &RunLimits) -> Result<()> {
    let Some(cap) = limits.private_temporary_byte_cap() else {
        return Ok(());
    };
    for entry in fs::read_dir(run_dir)
        .map_err(|e| process_error(format!("private output directory: {e}")))?
    {
        let entry = entry.map_err(|e| process_error(format!("private output entry: {e}")))?;
        if ![
            DECK_FILE_NAME,
            RAW_FILE_NAME,
            "sources",
            PRIVATE_HOME_NAME,
            PRIVATE_TMP_NAME,
        ]
        .iter()
        .any(|name| entry.file_name() == *name)
        {
            return Err(process_error(
                "unexpected native output outside the reserved private trees",
            ));
        }
    }
    let mut bytes = 0_u64;
    let mut entries = 0_u64;
    for name in [PRIVATE_HOME_NAME, PRIVATE_TMP_NAME] {
        count_private_output(&run_dir.join(name), 0, &mut bytes, &mut entries, cap)?;
    }
    Ok(())
}

fn count_private_output(
    path: &Path,
    depth: usize,
    bytes: &mut u64,
    entries: &mut u64,
    cap: u64,
) -> Result<()> {
    *entries += 1;
    if depth > 16 || *entries > 1024 {
        return Err(process_error(
            "private temporary output exceeds its entry or depth cap",
        ));
    }
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        // A child can remove its temporary entry after directory enumeration.
        // Keep the observation charged to the entry/depth caps, and never
        // excuse a missing private root or any other metadata error.
        Err(error) if depth > 0 && error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(process_error(format!(
                "private temporary output metadata: {error}"
            )))
        }
    };
    if metadata.file_type().is_symlink() {
        return Err(process_error("private temporary output contains a symlink"));
    }
    if metadata.is_dir() {
        let directory = match fs::read_dir(path) {
            Ok(directory) => directory,
            // The same disappearance can occur between metadata and read_dir.
            Err(error) if depth > 0 && error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                return Err(process_error(format!(
                    "private temporary output directory: {error}"
                )))
            }
        };
        for entry in directory {
            count_private_output(
                &entry
                    .map_err(|e| process_error(format!("private temporary output entry: {e}")))?
                    .path(),
                depth + 1,
                bytes,
                entries,
                cap,
            )?;
        }
    } else if metadata.is_file() {
        count_private_regular_output(&metadata, bytes, cap)?;
    } else {
        return Err(process_error(
            "private temporary output contains a special file",
        ));
    }
    Ok(())
}

// The caller already classified this no-follow metadata as a regular file.
fn count_private_regular_output(metadata: &fs::Metadata, bytes: &mut u64, cap: u64) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let links = metadata.nlink();
        if links > 1 {
            return Err(process_error(format!(
                "private temporary output contains a hard link (link count {links})"
            )));
        }
        // Unlink can race with the metadata lookup and leave zero links.
        // It has no other directory entry, but still charge its observed size.
    }
    *bytes = bytes
        .checked_add(metadata.len())
        .ok_or_else(|| process_error("private temporary output byte overflow"))?;
    if *bytes > cap {
        return Err(process_error(
            "private temporary output exceeds its configured byte cap",
        ));
    }
    Ok(())
}

fn raw_file_within_cap(run_dir: &Path, cap: u64) -> Result<()> {
    let raw = run_dir.join(RAW_FILE_NAME);
    let metadata = match fs::symlink_metadata(&raw) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(process_error(format!(
                "could not inspect trace.raw while native child runs: {error}"
            )))
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(process_error("trace.raw is not a regular non-symlink file"));
    }
    if metadata.len() > cap {
        return Err(process_error("trace.raw exceeds its configured byte cap"));
    }
    Ok(())
}

fn hash_raw_file(run_dir: &Path, cap: u64) -> Result<Sha256> {
    let raw = run_dir.join(RAW_FILE_NAME);
    let metadata = fs::symlink_metadata(&raw).map_err(|error| {
        process_error(format!("native child did not produce trace.raw: {error}"))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(process_error("trace.raw is not a regular non-symlink file"));
    }
    if metadata.len() > cap {
        return Err(process_error("trace.raw exceeds its configured byte cap"));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut file = options
        .open(&raw)
        .map_err(|error| process_error(format!("could not open trace.raw safely: {error}")))?;
    let opened = file
        .metadata()
        .map_err(|error| process_error(format!("could not inspect opened trace.raw: {error}")))?;
    if !opened.is_file() || opened.len() > cap {
        return Err(process_error("trace.raw changed to an unsafe size or type"));
    }
    let mut digest = DigestSha256::new();
    let mut total = 0_u64;
    let mut buffer = [0_u8; 8192];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| process_error(format!("could not read trace.raw: {error}")))?;
        if count == 0 {
            break;
        }
        let count = u64::try_from(count)
            .map_err(|_| process_error("trace.raw read count does not fit u64"))?;
        total = total
            .checked_add(count)
            .ok_or_else(|| process_error("trace.raw size counter overflowed"))?;
        if total > cap {
            return Err(process_error("trace.raw exceeds its configured byte cap"));
        }
        digest.update(&buffer[..usize::try_from(count).expect("read count began as usize")]);
    }
    Sha256::try_new(format!("{:x}", digest.finalize()), "trace.raw sha256")
        .map_err(|error| process_error(format!("could not validate trace.raw hash: {error}")))
}

/// Read the raw file only after the bounded child runner has already hashed
/// it, and reject any replacement or mutation between that post-child check
/// and strict ASCII parsing.  The workflow therefore cannot attach an old
/// checked hash to later raw bytes.
pub(crate) fn read_checked_native_raw(
    run_dir: &Path,
    process: &ProcessResult,
    raw_byte_cap: u64,
) -> Result<Vec<u8>> {
    if let Some(error) = process.stream_cleanup_error() {
        return Err(process_error(error));
    }
    let expected = process.raw_sha256().ok_or_else(|| {
        process_error("checked native process did not retain a trace.raw identity")
    })?;
    read_verified_native_raw(run_dir, expected, raw_byte_cap)
}

/// Re-read an earlier checked child's retained trace.raw under the same
/// no-symlink, size-cap and exact-hash rules used when that child completed.
pub(crate) fn read_verified_native_raw(
    run_dir: &Path,
    expected: &Sha256,
    raw_byte_cap: u64,
) -> Result<Vec<u8>> {
    verify_regular_run_directory(run_dir)?;
    let raw = run_dir.join(RAW_FILE_NAME);
    let bytes = read_regular_file_with_cap(&raw, "checked trace.raw", raw_byte_cap)?;
    let actual = Sha256::try_new(
        format!("{:x}", DigestSha256::digest(&bytes)),
        "checked trace.raw sha256",
    )
    .map_err(|error| {
        process_error(format!(
            "could not validate checked trace.raw hash: {error}"
        ))
    })?;
    if &actual != expected {
        return Err(process_error(
            "trace.raw changed after the checked native child completed",
        ));
    }
    Ok(bytes)
}

fn verify_regular_run_directory(run_dir: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(run_dir).map_err(|error| {
        process_error(format!(
            "could not inspect checked native run directory: {error}"
        ))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(process_error(
            "checked native run directory is not a regular non-symlink directory",
        ));
    }
    Ok(())
}

pub(crate) fn verify_regular_file_identity(
    path: &Path,
    expected: &Sha256,
    label: &str,
) -> Result<()> {
    let actual = hash_regular_file(path, label)?;
    if &actual == expected {
        Ok(())
    } else {
        Err(process_error(format!(
            "{label} sha256 does not match its checked identity"
        )))
    }
}

fn verify_regular_private_file_identity(path: &Path, expected: &Sha256, label: &str) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| process_error(format!("could not inspect {label}: {error}")))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.nlink() != 1 {
            return Err(process_error(format!(
                "{label} is not a private regular non-symlink single-link file"
            )));
        }
    }
    verify_regular_file_identity(path, expected, label)
}

fn hash_regular_file(path: &Path, label: &str) -> Result<Sha256> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| process_error(format!("could not inspect {label}: {error}")))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(process_error(format!(
            "{label} is not a regular non-symlink file"
        )));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut file = options
        .open(path)
        .map_err(|error| process_error(format!("could not open {label} safely: {error}")))?;
    let opened = file
        .metadata()
        .map_err(|error| process_error(format!("could not inspect opened {label}: {error}")))?;
    if !opened.is_file() {
        return Err(process_error(format!(
            "{label} changed to a non-regular file while it was checked"
        )));
    }
    let mut digest = DigestSha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| process_error(format!("could not read {label}: {error}")))?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Sha256::try_new(
        format!("{:x}", digest.finalize()),
        &format!("{label} sha256"),
    )
    .map_err(|error| process_error(format!("could not validate {label} hash: {error}")))
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessGroupIdentity {
    leader_pid: i32,
    pgid: i32,
}

#[cfg(unix)]
impl ProcessGroupIdentity {
    fn new(leader_pid: i32) -> Self {
        Self {
            leader_pid,
            pgid: leader_pid,
        }
    }
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProcessGroupMemberState {
    Live,
    Zombie,
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessGroupMember {
    state: ProcessGroupMemberState,
}

#[cfg(unix)]
impl ProcessGroupMember {
    fn is_live(self) -> bool {
        self.state == ProcessGroupMemberState::Live
    }
}

/// Private operating-system seam for cleanup tests. The generic containment
/// flow below is ported from the reviewed `src/week_one_gate.rs` implementation
/// at source baseline `dfb9c9784bdcc897d35486a2f4857371e2f67657`; it retains
/// the leader until every group signal and membership check is complete.
#[cfg(unix)]
trait ProcessGroupControl {
    fn signal_group(&mut self, identity: ProcessGroupIdentity, signal: i32) -> io::Result<()>;
    fn group_members(&mut self, identity: ProcessGroupIdentity) -> Result<Vec<ProcessGroupMember>>;
    fn leader_is_retained(&self, identity: ProcessGroupIdentity) -> bool;
    fn now(&self) -> Instant;
    fn sleep(&mut self, duration: Duration);
}

#[cfg(unix)]
struct UnreapedLeader {
    child: Child,
    identity: ProcessGroupIdentity,
    exit_observed: bool,
    reaped: bool,
    panic_cleanup_limits: Option<RunLimits>,
}

#[cfg(unix)]
impl UnreapedLeader {
    fn new(child: Child, leader_pid: i32) -> Self {
        Self {
            child,
            identity: ProcessGroupIdentity::new(leader_pid),
            exit_observed: false,
            reaped: false,
            panic_cleanup_limits: None,
        }
    }

    fn is_retained(&self) -> bool {
        !self.reaped
    }

    fn observe_exit_unreaped(&mut self) -> Result<bool> {
        if self.exit_observed {
            return Ok(true);
        }
        // SAFETY: this observes only our direct child and WNOWAIT retains its
        // identity until process-group cleanup is complete.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is valid output storage and the PID belongs to Child.
        let result = unsafe {
            libc::waitid(
                libc::P_PID,
                self.identity.leader_pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            )
        };
        if result != 0 {
            return Err(process_error(format!(
                "could not observe native process-group leader without reaping it: {}",
                io::Error::last_os_error()
            )));
        }
        if info.si_signo != 0 {
            self.exit_observed = true;
        }
        Ok(self.exit_observed)
    }

    fn reap_after_group_cleanup(&mut self) -> Result<ExitStatus> {
        if self.reaped {
            return Err(process_error(
                "native process-group leader was reaped twice",
            ));
        }
        self.observe_exit_unreaped()?;
        let status = self
            .child
            .try_wait()
            .map_err(|error| process_error(format!("could not reap native child: {error}")))?
            .ok_or_else(|| {
                process_error("native process-group leader remained running after bounded cleanup")
            })?;
        self.reaped = true;
        Ok(status)
    }

    fn terminate_owned_leader_bounded(&mut self, grace: Duration) -> Result<ExitStatus> {
        if self.reaped {
            return Err(process_error(
                "native process-group leader was released before owned cleanup",
            ));
        }
        if !self.observe_exit_unreaped()? {
            match self.child.kill() {
                Ok(()) => {}
                Err(error) if error.raw_os_error() == Some(libc::ESRCH) => {}
                Err(error) => {
                    return Err(process_error(format!(
                        "could not terminate owned native leader: {error}"
                    )))
                }
            }
        }
        let deadline = Instant::now() + grace;
        loop {
            match self.child.try_wait().map_err(|error| {
                process_error(format!("could not reap owned native leader: {error}"))
            })? {
                Some(status) => {
                    self.reaped = true;
                    return Ok(status);
                }
                None if Instant::now() >= deadline => {
                    return Err(process_error(
                        "owned native leader did not exit within bounded reap grace",
                    ))
                }
                None => thread::sleep(PROCESS_POLL_INTERVAL),
            }
        }
    }
}

#[cfg(unix)]
impl Drop for UnreapedLeader {
    fn drop(&mut self) {
        // A parallel worker may unwind independently of its coordinator. Retain
        // the unreaped ownership anchor through bounded group cleanup before
        // the worker's panic can be reported. Normal error paths keep their
        // explicit cleanup diagnostics and do not run this fallback twice.
        if std::thread::panicking() && !self.reaped {
            if let Some(limits) = self.panic_cleanup_limits.take() {
                let _ = terminate_process_group(self, &limits);
            }
        }
    }
}

#[cfg(unix)]
struct UnixProcessGroupControl<'a> {
    leader: &'a UnreapedLeader,
}

#[cfg(unix)]
impl ProcessGroupControl for UnixProcessGroupControl<'_> {
    fn group_members(&mut self, identity: ProcessGroupIdentity) -> Result<Vec<ProcessGroupMember>> {
        let output = Command::new("/bin/ps")
            .args(["-o", "stat=", "-g", &identity.pgid.to_string()])
            .output()
            .map_err(|error| {
                process_error(format!(
                    "could not inspect native process group {}: {error}",
                    identity.pgid
                ))
            })?;
        if !output.status.success() {
            if output.stdout.iter().all(u8::is_ascii_whitespace)
                && output.stderr.iter().all(u8::is_ascii_whitespace)
            {
                return Ok(Vec::new());
            }
            return Err(process_error(format!(
                "could not inspect native process group {}: {}",
                identity.pgid,
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        output
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.iter().all(u8::is_ascii_whitespace))
            .map(|line| {
                let status = std::str::from_utf8(line).map_err(|_| {
                    process_error(format!(
                        "native process group {} returned non-UTF-8 state",
                        identity.pgid
                    ))
                })?;
                if status.split_whitespace().count() != 1 {
                    return Err(process_error(format!(
                        "native process group {} returned malformed state",
                        identity.pgid
                    )));
                }
                Ok(ProcessGroupMember {
                    state: if status.starts_with('Z') {
                        ProcessGroupMemberState::Zombie
                    } else {
                        ProcessGroupMemberState::Live
                    },
                })
            })
            .collect()
    }

    fn signal_group(&mut self, identity: ProcessGroupIdentity, signal: i32) -> io::Result<()> {
        // SAFETY: this targets only the isolated group created with process_group(0).
        let result = unsafe { libc::kill(-identity.pgid, signal) };
        if result == 0 {
            return Ok(());
        }
        Err(io::Error::last_os_error())
    }

    fn leader_is_retained(&self, _identity: ProcessGroupIdentity) -> bool {
        self.leader.is_retained()
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&mut self, duration: Duration) {
        thread::sleep(duration);
    }
}

#[cfg(unix)]
fn process_group_has_live_members<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
) -> Result<bool> {
    Ok(control
        .group_members(identity)?
        .into_iter()
        .any(ProcessGroupMember::is_live))
}

#[cfg(unix)]
fn signal_process_group_with_control<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
    signal: i32,
) -> Result<()> {
    if !control.leader_is_retained(identity) {
        return Err(process_error(format!(
            "cannot signal native process group {} after leader release",
            identity.pgid
        )));
    }
    match control.signal_group(identity, signal) {
        Ok(()) => Ok(()),
        Err(error) if error.raw_os_error() == Some(libc::ESRCH) => Ok(()),
        // macOS refuses a group signal when the only member left is our
        // retained, already-exited leader (a zombie). That leader pins the
        // group ID, so a fresh check finding no live member means nothing is
        // left to signal. Any live member still fails closed.
        Err(error)
            if error.raw_os_error() == Some(libc::EPERM)
                && !process_group_has_live_members(control, identity)? =>
        {
            Ok(())
        }
        Err(error) if error.raw_os_error() == Some(libc::EPERM) => Err(process_error(format!(
            "could not signal native process group {}: permission denied; refusing unsafe PID fallback",
            identity.pgid
        ))),
        Err(error) => Err(process_error(format!(
            "could not signal native process group {}: {error}",
            identity.pgid
        ))),
    }
}

#[cfg(unix)]
fn wait_for_process_group_quiescence<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
    grace: Duration,
) -> Result<bool> {
    let deadline = control.now() + grace;
    loop {
        if !process_group_has_live_members(control, identity)? {
            return Ok(true);
        }
        let now = control.now();
        if now >= deadline {
            return Ok(false);
        }
        control.sleep(PROCESS_POLL_INTERVAL.min(deadline.saturating_duration_since(now)));
    }
}

#[cfg(unix)]
fn terminate_process_group_with_control<C: ProcessGroupControl>(
    control: &mut C,
    identity: ProcessGroupIdentity,
    term_grace: Duration,
    post_kill_reap: Duration,
) -> Result<bool> {
    signal_process_group_with_control(control, identity, libc::SIGTERM)?;
    if wait_for_process_group_quiescence(control, identity, term_grace)? {
        return Ok(false);
    }
    signal_process_group_with_control(control, identity, libc::SIGKILL)?;
    if wait_for_process_group_quiescence(control, identity, post_kill_reap)? {
        return Ok(true);
    }
    Err(process_error(format!(
        "native process group {} remained live after SIGKILL",
        identity.pgid
    )))
}

#[cfg(unix)]
struct ReaderCompletion {
    bytes: Vec<u8>,
    reached_eof: bool,
}

#[cfg(unix)]
struct ProcessReader {
    stop: Arc<StdAtomicBool>,
    failed: Arc<StdAtomicBool>,
    handle: JoinHandle<io::Result<ReaderCompletion>>,
}

#[cfg(unix)]
fn spawn_process_reader<R>(reader: R, cap: u64) -> Result<ProcessReader>
where
    R: Read + AsRawFd + Send + 'static,
{
    let cap = usize::try_from(cap)
        .map_err(|_| process_error("native stream byte cap does not fit usize"))?;
    set_nonblocking(reader.as_raw_fd()).map_err(|error| {
        process_error(format!("could not set native pipe nonblocking: {error}"))
    })?;
    let stop = Arc::new(StdAtomicBool::new(false));
    let reader_stop = Arc::clone(&stop);
    let failed = Arc::new(StdAtomicBool::new(false));
    let reader_failed = Arc::clone(&failed);
    let handle = thread::Builder::new()
        .name("powerscope-cell-process-reader".into())
        .spawn(move || {
            let mut reader = reader;
            let mut bytes = Vec::new();
            let mut buffer = [0_u8; 8192];
            let result: io::Result<ReaderCompletion> = loop {
                // A stop request may race with the writer closing. Make one
                // final nonblocking read so an already available EOF is observed.
                let stopping = reader_stop.load(Ordering::Acquire);
                match reader.read(&mut buffer) {
                    Ok(0) => {
                        break Ok(ReaderCompletion {
                            bytes,
                            reached_eof: true,
                        })
                    }
                    Ok(count) => {
                        let Some(new_length) = bytes.len().checked_add(count) else {
                            break Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "native stream length overflow",
                            ));
                        };
                        if new_length > cap {
                            break Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "native stream exceeds its configured byte cap",
                            ));
                        }
                        bytes.extend_from_slice(&buffer[..count]);
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted && !stopping => {
                        continue
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        if !stopping {
                            thread::sleep(PROCESS_POLL_INTERVAL);
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(error) => break Err(error),
                }
                if stopping {
                    break Ok(ReaderCompletion {
                        bytes,
                        reached_eof: false,
                    });
                }
            };
            if result.is_err() {
                reader_failed.store(true, Ordering::Release);
            }
            result
        })
        .map_err(|error| process_error(format!("could not start native stream reader: {error}")))?;
    Ok(ProcessReader {
        stop,
        failed,
        handle,
    })
}

#[cfg(unix)]
fn set_nonblocking(descriptor: i32) -> io::Result<()> {
    // SAFETY: the file descriptor belongs to the owned child pipe reader.
    let flags = unsafe { libc::fcntl(descriptor, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: this changes only the owned pipe endpoint.
    if unsafe { libc::fcntl(descriptor, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(unix)]
fn collect_process_reader(
    reader: ProcessReader,
    stream: &str,
    deadline: Instant,
) -> Result<ReaderCompletion> {
    while !reader.handle.is_finished() {
        if Instant::now() >= deadline {
            return Err(process_error(format!(
                "native {stream} reader did not stop within bounded cleanup grace"
            )));
        }
        thread::sleep(PROCESS_POLL_INTERVAL);
    }
    reader
        .handle
        .join()
        .map_err(|_| process_error(format!("native {stream} reader panicked")))?
        .map_err(|error| process_error(format!("could not read native {stream}: {error}")))
}

#[cfg(unix)]
fn finish_process_reader(
    reader: ProcessReader,
    stream: &str,
    deadline: Instant,
) -> Result<Vec<u8>> {
    let completion = collect_process_reader(reader, stream, deadline)?;
    if !completion.reached_eof {
        return Err(process_error(format!(
            "native {stream} pipe remained open after process-group cleanup"
        )));
    }
    Ok(completion.bytes)
}

#[cfg(unix)]
fn finish_process_readers(
    stdout: ProcessReader,
    stderr: ProcessReader,
    grace: Duration,
) -> Result<(Vec<u8>, Vec<u8>, Option<String>)> {
    let eof_deadline = Instant::now() + grace;
    while (!stdout.handle.is_finished() || !stderr.handle.is_finished())
        && Instant::now() < eof_deadline
    {
        thread::sleep(PROCESS_POLL_INTERVAL);
    }
    if !stdout.handle.is_finished() || !stderr.handle.is_finished() {
        stdout.stop.store(true, Ordering::Release);
        stderr.stop.store(true, Ordering::Release);
    }
    let deadline = Instant::now() + grace;
    let stdout_result = collect_process_reader(stdout, "stdout", deadline);
    let stderr_result = collect_process_reader(stderr, "stderr", deadline);
    match (stdout_result, stderr_result) {
        (Ok(stdout), Ok(stderr)) => {
            let errors: Vec<_> = [
                ("stdout", stdout.reached_eof),
                ("stderr", stderr.reached_eof),
            ]
            .into_iter()
            .filter(|(_, eof)| !eof)
            .map(|(stream, _)| {
                format!("native {stream} pipe remained open after process-group cleanup")
            })
            .collect();
            let error = (!errors.is_empty()).then(|| errors.join("; "));
            Ok((stdout.bytes, stderr.bytes, error))
        }
        (stdout, stderr) => Err(process_error(
            [stdout.err(), stderr.err()]
                .into_iter()
                .flatten()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )),
    }
}

#[cfg(unix)]
fn finish_optional_process_readers(
    stdout: Option<ProcessReader>,
    stderr: Option<ProcessReader>,
    grace: Duration,
) -> Vec<Error> {
    if let Some(reader) = stdout.as_ref() {
        reader.stop.store(true, Ordering::Release);
    }
    if let Some(reader) = stderr.as_ref() {
        reader.stop.store(true, Ordering::Release);
    }
    let deadline = Instant::now() + grace;
    [
        stdout.map(|reader| finish_process_reader(reader, "stdout", deadline)),
        stderr.map(|reader| finish_process_reader(reader, "stderr", deadline)),
    ]
    .into_iter()
    .flatten()
    .filter_map(Result::err)
    .collect()
}

#[cfg(unix)]
fn terminate_process_group(
    leader: &mut UnreapedLeader,
    limits: &RunLimits,
) -> Result<(ExitStatus, bool)> {
    let identity = leader.identity;
    let cleanup = {
        let mut control = UnixProcessGroupControl { leader: &*leader };
        terminate_process_group_with_control(
            &mut control,
            identity,
            limits.term_grace(),
            limits.post_kill_reap(),
        )
    };
    let required_sigkill = match cleanup {
        Ok(required_sigkill) => required_sigkill,
        Err(error) => {
            return match leader.terminate_owned_leader_bounded(limits.post_kill_reap()) {
                Ok(_) => Err(error),
                Err(cleanup_error) => Err(process_error(format!(
                    "{error}; owned native leader cleanup also failed: {cleanup_error}"
                ))),
            }
        }
    };
    match leader.reap_after_group_cleanup() {
        Ok(status) => Ok((status, required_sigkill)),
        Err(error) => match leader.terminate_owned_leader_bounded(limits.post_kill_reap()) {
            Ok(_) => Err(error),
            Err(cleanup_error) => Err(process_error(format!(
                "{error}; owned native leader cleanup also failed: {cleanup_error}"
            ))),
        },
    }
}

#[cfg(unix)]
fn fail_after_spawn(
    primary: Error,
    leader: &mut UnreapedLeader,
    stdout: Option<ProcessReader>,
    stderr: Option<ProcessReader>,
    limits: &RunLimits,
) -> Error {
    let mut messages = Vec::new();
    if let Err(error) = terminate_process_group(leader, limits) {
        messages.push(error.to_string());
    }
    messages.extend(
        finish_optional_process_readers(stdout, stderr, limits.post_kill_reap())
            .into_iter()
            .map(|error| error.to_string()),
    );
    if messages.is_empty() {
        primary
    } else {
        process_error(format!(
            "{primary}; cleanup also failed: {}",
            messages.join("; ")
        ))
    }
}

#[cfg(unix)]
fn run_bounded_unix(
    command: &Path,
    arguments: &[OsString],
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
    clear_environment: bool,
    on_spawn: &mut dyn FnMut(),
    output: ProcessOutput,
) -> Result<ProcessResult> {
    run_bounded_unix_with_clock(
        command,
        arguments,
        run_dir,
        limits,
        interrupted,
        clear_environment,
        on_spawn,
        output,
        &mut NativeWallInstant::now,
    )
}

#[cfg(unix)]
fn run_bounded_unix_with_clock(
    command: &Path,
    arguments: &[OsString],
    run_dir: &Path,
    limits: &RunLimits,
    interrupted: &AtomicBool,
    clear_environment: bool,
    on_spawn: &mut dyn FnMut(),
    output: ProcessOutput,
    wall_now: &mut dyn FnMut() -> Result<NativeWallInstant>,
) -> Result<ProcessResult> {
    if limits.per_child_wall_timeout().is_zero()
        || limits.term_grace().is_zero()
        || limits.post_kill_reap().is_zero()
    {
        return Err(process_error("native process limits must be positive"));
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    return Err(process_error(
        "sleep-inclusive native wall clock is unavailable on this platform",
    ));
    let started = wall_now()?;
    let mut last_observed = started;
    let mut process = Command::new(command);
    if clear_environment {
        process.env_clear();
    }
    process
        // These paths are resolved by the child after current_dir takes effect.
        .env("HOME", PRIVATE_HOME_NAME)
        .env("TMPDIR", PRIVATE_TMP_NAME)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .args(arguments)
        .current_dir(run_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let child = process
        .spawn()
        .map_err(|error| process_error(format!("could not spawn native process group: {error}")))?;
    on_spawn();
    let leader_pid = i32::try_from(child.id())
        .map_err(|_| process_error("native child PID does not fit pid_t"))?;
    let mut leader = UnreapedLeader::new(child, leader_pid);
    leader.panic_cleanup_limits = Some(limits.clone());
    if interrupted.load(Ordering::SeqCst) {
        let (exit_status, required_sigkill) = terminate_process_group(&mut leader, limits)?;
        return Ok(ProcessResult {
            exit_status: Some(exit_status),
            elapsed: started.observe_elapsed(&mut last_observed, wall_now()?)?,
            required_sigkill,
            ..ProcessResult::unstarted()
        });
    }
    let stdout = match leader.child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            return Err(fail_after_spawn(
                process_error("native child has no stdout pipe"),
                &mut leader,
                None,
                None,
                limits,
            ))
        }
    };
    let stdout_reader = match spawn_process_reader(stdout, limits.per_stream_byte_cap()) {
        Ok(reader) => reader,
        Err(error) => {
            return Err(fail_after_spawn(error, &mut leader, None, None, limits));
        }
    };
    let stderr = match leader.child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            return Err(fail_after_spawn(
                process_error("native child has no stderr pipe"),
                &mut leader,
                Some(stdout_reader),
                None,
                limits,
            ))
        }
    };
    let stderr_reader = match spawn_process_reader(stderr, limits.per_stream_byte_cap()) {
        Ok(reader) => reader,
        Err(error) => {
            return Err(fail_after_spawn(
                error,
                &mut leader,
                Some(stdout_reader),
                None,
                limits,
            ))
        }
    };

    let mut timed_out = false;
    let mut was_interrupted = false;
    loop {
        if stdout_reader.failed.load(Ordering::Acquire) {
            return Err(fail_after_spawn(
                process_error("native stdout exceeds its configured byte cap or reader failed"),
                &mut leader,
                Some(stdout_reader),
                Some(stderr_reader),
                limits,
            ));
        }
        if stderr_reader.failed.load(Ordering::Acquire) {
            return Err(fail_after_spawn(
                process_error("native stderr exceeds its configured byte cap or reader failed"),
                &mut leader,
                Some(stdout_reader),
                Some(stderr_reader),
                limits,
            ));
        }
        if let Err(error) = raw_file_within_cap(run_dir, limits.raw_byte_cap())
            .and_then(|()| private_outputs_within_cap(run_dir, limits))
        {
            return Err(fail_after_spawn(
                error,
                &mut leader,
                Some(stdout_reader),
                Some(stderr_reader),
                limits,
            ));
        }
        if interrupted.load(Ordering::SeqCst) {
            was_interrupted = true;
            break;
        }
        let elapsed =
            match wall_now().and_then(|now| started.observe_elapsed(&mut last_observed, now)) {
                Ok(elapsed) => elapsed,
                Err(error) => {
                    return Err(fail_after_spawn(
                        error,
                        &mut leader,
                        Some(stdout_reader),
                        Some(stderr_reader),
                        limits,
                    ))
                }
            };
        if elapsed >= limits.per_child_wall_timeout() {
            timed_out = true;
            break;
        }
        match leader.observe_exit_unreaped() {
            Ok(true) => break,
            Ok(false) => thread::sleep(PROCESS_POLL_INTERVAL),
            Err(error) => {
                return Err(fail_after_spawn(
                    error,
                    &mut leader,
                    Some(stdout_reader),
                    Some(stderr_reader),
                    limits,
                ))
            }
        }
    }

    // Child execution ends here; cleanup has its own separate grace/reap caps.
    let elapsed = match wall_now().and_then(|now| started.observe_elapsed(&mut last_observed, now))
    {
        Ok(elapsed) => elapsed,
        Err(error) => {
            return Err(fail_after_spawn(
                error,
                &mut leader,
                Some(stdout_reader),
                Some(stderr_reader),
                limits,
            ))
        }
    };
    timed_out |= elapsed >= limits.per_child_wall_timeout();
    let group_requires_cleanup = {
        let mut control = UnixProcessGroupControl { leader: &leader };
        match process_group_has_live_members(&mut control, leader.identity) {
            Ok(live) => live,
            Err(error) => {
                return Err(fail_after_spawn(
                    error,
                    &mut leader,
                    Some(stdout_reader),
                    Some(stderr_reader),
                    limits,
                ))
            }
        }
    };
    let (exit_status, required_sigkill) = if timed_out || was_interrupted || group_requires_cleanup
    {
        match terminate_process_group(&mut leader, limits) {
            Ok(result) => result,
            Err(error) => {
                let reader_errors = finish_optional_process_readers(
                    Some(stdout_reader),
                    Some(stderr_reader),
                    limits.post_kill_reap(),
                );
                if reader_errors.is_empty() {
                    return Err(error);
                }
                return Err(process_error(format!(
                    "{error}; reader cleanup also failed: {}",
                    reader_errors
                        .into_iter()
                        .map(|reader_error| reader_error.to_string())
                        .collect::<Vec<_>>()
                        .join("; ")
                )));
            }
        }
    } else {
        match leader.reap_after_group_cleanup() {
            Ok(status) => (status, false),
            Err(error) => {
                return Err(fail_after_spawn(
                    error,
                    &mut leader,
                    Some(stdout_reader),
                    Some(stderr_reader),
                    limits,
                ))
            }
        }
    };
    let (stdout, stderr, stream_cleanup_error) =
        finish_process_readers(stdout_reader, stderr_reader, limits.post_kill_reap())?;
    private_outputs_within_cap(run_dir, limits)?;
    // A contained, unsuccessful child may never have created output. Return
    // its bounded streams and exit/cancellation status for diagnostic retention.
    // Successful children still require raw output; any existing file still
    // undergoes the complete no-follow, type, size and hash checks.
    let unsuccessful = !exit_status.success()
        || timed_out
        || was_interrupted
        || required_sigkill
        || stream_cleanup_error.is_some();
    let missing_raw = unsuccessful
        && fs::symlink_metadata(run_dir.join(RAW_FILE_NAME))
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound);
    // Only the fixed Git identity operations are non-simulator processes.
    // They must not produce a trace; successful simulator calls still must.
    let raw_sha256 = if output == ProcessOutput::RepositoryProbe {
        match fs::symlink_metadata(run_dir.join(RAW_FILE_NAME)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            _ => {
                return Err(process_error(
                    "repository identity probe produced unexpected raw output",
                ))
            }
        }
    } else if missing_raw {
        None
    } else {
        Some(hash_raw_file(run_dir, limits.raw_byte_cap())?)
    };
    Ok(ProcessResult {
        exit_status: Some(exit_status),
        stdout,
        stderr,
        elapsed,
        raw_sha256,
        timed_out,
        interrupted: was_interrupted,
        required_sigkill,
        stream_cleanup_error,
    })
}

#[cfg(test)]
/// The exact stderr of the r2-2 pilot's event 1, slew 5, load 0, level 0
/// child, which ngspice-47 ended with exit code 1.
pub(crate) const R2_2_TIMESTEP_ABORT_STDERR: &[u8] = b"doAnalyses: TRAN:  Timestep too small; time = 1.89529e-08, timestep = 3.125e-25: trouble with node \"v_in_a#branch\"\n\n\nrun simulation(s) aborted\nError: incomplete or empty netlist\n       or no \".plot\", \".print\", or \".fourier\" lines in batch mode;\nno simulations run!\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_wall_time_counts_a_synthetic_suspend_and_rejects_backwards_time() {
        let started = NativeWallInstant(Duration::from_secs(100));
        let resumed = NativeWallInstant(Duration::from_secs(231));
        assert_eq!(
            started.elapsed_at(resumed).unwrap(),
            Duration::from_secs(131)
        );
        assert!(resumed.elapsed_at(started).is_err());
        let limits = test_limits_with_total_timeout(1, 120);
        let mut budget = AttemptBudget::try_new_at_for_test(&limits, started).unwrap();
        assert!(budget.check_deadline_at(resumed).is_err());
        assert!(budget.is_poisoned());
        assert!(budget.admit_launch().is_err());
        let mut budget = AttemptBudget::try_new_at_for_test(&limits, started).unwrap();
        assert!(budget
            .check_deadline_at(NativeWallInstant(Duration::from_secs(99)))
            .is_err());
        assert!(budget.is_poisoned());
        let mut budget = AttemptBudget::try_new_at_for_test(&limits, started).unwrap();
        budget
            .check_deadline_at(NativeWallInstant(Duration::from_secs(110)))
            .unwrap();
        assert!(budget
            .check_deadline_at(NativeWallInstant(Duration::from_secs(105)))
            .is_err());
        assert!(budget.is_poisoned());
    }

    #[test]
    fn native_wall_time_worker_fork_and_join_keep_the_latest_observation() {
        let limits = test_limits_with_total_timeout(1, 120);
        let at = |seconds| NativeWallInstant(Duration::from_secs(seconds));
        let mut parent = AttemptBudget::try_new_at_for_test(&limits, at(100)).unwrap();
        parent.check_deadline_at(at(110)).unwrap();
        let mut worker = AttemptBudget::try_new_at_for_test(&limits, at(105)).unwrap();
        assert!(parent.inherit_worker_clock(&mut worker).is_err());
        assert!(parent.is_poisoned());

        let mut parent = AttemptBudget::try_new_at_for_test(&limits, at(100)).unwrap();
        parent.check_deadline_at(at(110)).unwrap();
        let mut worker = AttemptBudget::try_new_at_for_test(&limits, at(111)).unwrap();
        parent.inherit_worker_clock(&mut worker).unwrap();
        assert_eq!(worker.started, parent.started);
        assert_eq!(worker.deadline, parent.deadline);
        assert_eq!(worker.last_observed, parent.last_observed);
        worker.check_deadline_at(at(120)).unwrap();
        worker.call_credit = Some(0);
        parent.parallel_calls = 1;
        parent.parallel_native_calls = 1;
        parent.join_calibration_call(worker).unwrap();
        assert!(parent.check_deadline_at(at(115)).is_err());
        assert!(parent.is_poisoned());
    }

    #[cfg(unix)]
    #[test]
    fn native_wall_time_backwards_after_progress_cleans_up_the_owned_child() {
        let directory = test_directory("suspend-clock-backwards");
        let executable = std::env::current_exe().unwrap();
        let arguments = [
            OsString::from("--exact"),
            OsString::from(CHILD_TIMEOUT),
            OsString::from("--nocapture"),
        ];
        let mut values = [100, 110, 105].into_iter();
        let mut clock = || {
            Ok(NativeWallInstant(Duration::from_secs(
                values.next().unwrap_or(105),
            )))
        };
        let error = run_bounded_unix_with_clock(
            &executable,
            &arguments,
            &directory,
            &test_limits(4096, 1024, 120),
            &AtomicBool::new(false),
            false,
            &mut || {},
            ProcessOutput::NativeTrace,
            &mut clock,
        )
        .unwrap_err();
        assert!(error
            .to_string()
            .contains("native wall clock moved backwards"));
        remove_test_directory(&directory);
    }

    #[cfg(unix)]
    #[test]
    fn native_wall_time_suspend_jump_times_out_the_owned_child() {
        let directory = test_directory("suspend-clock-jump");
        let executable = std::env::current_exe().unwrap();
        let arguments = [
            OsString::from("--exact"),
            OsString::from(CHILD_TIMEOUT),
            OsString::from("--nocapture"),
        ];
        let mut reads = 0;
        let mut clock = || {
            reads += 1;
            Ok(NativeWallInstant(Duration::from_secs(if reads == 1 {
                100
            } else {
                231
            })))
        };
        let result = run_bounded_unix_with_clock(
            &executable,
            &arguments,
            &directory,
            &test_limits(4096, 1024, 120),
            &AtomicBool::new(false),
            false,
            &mut || {},
            ProcessOutput::NativeTrace,
            &mut clock,
        )
        .unwrap();
        assert!(result.timed_out());
        assert!(result.exit_status().is_some());
        assert_eq!(result.elapsed(), Duration::from_secs(131));
        remove_test_directory(&directory);
    }

    #[cfg(unix)]
    #[test]
    fn native_wall_time_clock_failure_cleans_up_the_owned_child() {
        let directory = test_directory("suspend-clock-failure");
        let executable = std::env::current_exe().unwrap();
        let arguments = [
            OsString::from("--exact"),
            OsString::from(CHILD_TIMEOUT),
            OsString::from("--nocapture"),
        ];
        let mut reads = 0;
        let mut clock = || {
            reads += 1;
            if reads == 1 {
                Ok(NativeWallInstant(Duration::from_secs(100)))
            } else {
                Err(process_error("synthetic wall clock failure"))
            }
        };
        let error = run_bounded_unix_with_clock(
            &executable,
            &arguments,
            &directory,
            &test_limits(4096, 1024, 120),
            &AtomicBool::new(false),
            false,
            &mut || {},
            ProcessOutput::NativeTrace,
            &mut clock,
        )
        .unwrap_err();
        assert!(error.to_string().contains("synthetic wall clock failure"));
        remove_test_directory(&directory);
    }
    use crate::cell_current::types::{
        dto, CompatibilitySetting, InputManifest, InputSnapshot, NativeAttemptIssueStatus, Ngspice,
        ReferenceProfile, RelativePath, RunLimits, Sha256, SourceEntry, UpstreamIssueStatus,
    };
    use crate::cell_current::Result;
    use sha2::{Digest, Sha256 as DigestSha256};
    use std::ffi::OsString;
    #[cfg(unix)]
    use std::os::unix::{
        fs::{symlink, PermissionsExt},
        io::AsRawFd,
        net::UnixStream,
        process::CommandExt,
    };
    use std::{
        collections::VecDeque,
        fs,
        io::{self, Write},
        path::{Path, PathBuf},
        process::Command,
        sync::{
            atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
            Arc,
        },
        time::{Duration, Instant},
    };

    static TEST_DIRECTORY_COUNTER: AtomicU64 = AtomicU64::new(0);

    const CHILD_SUCCESS: &str = "cell_current::process::tests::child_success";
    const CHILD_NONZERO: &str = "cell_current::process::tests::child_nonzero";
    const CHILD_TIMEOUT: &str = "cell_current::process::tests::child_timeout";
    const CHILD_TERM_TRAP: &str = "cell_current::process::tests::child_term_trap";
    const CHILD_TERM_RESISTANT: &str = "cell_current::process::tests::child_term_resistant";
    const CHILD_OUTPUT_OVERFLOW: &str = "cell_current::process::tests::child_output_overflow";
    const CHILD_STDERR_OVERFLOW: &str = "cell_current::process::tests::child_stderr_overflow";
    const CHILD_CONTINUOUS_OUTPUT_OVERFLOW: &str =
        "cell_current::process::tests::child_continuous_output_overflow";
    const CHILD_RAW_OVERFLOW: &str = "cell_current::process::tests::child_raw_overflow";
    const CHILD_RAW_SYMLINK: &str = "cell_current::process::tests::child_raw_symlink";
    const CHILD_MISSING_RAW: &str = "cell_current::process::tests::child_missing_raw";
    const CHILD_INTERRUPTION: &str = "cell_current::process::tests::child_interruption";
    const CHILD_LIVE_DESCENDANT_WRAPPER: &str =
        "cell_current::process::tests::child_live_descendant_wrapper";
    const CHILD_LIVE_DESCENDANT: &str = "cell_current::process::tests::child_live_descendant";
    const CHILD_ESCAPED_PIPE_WRAPPER: &str =
        "cell_current::process::tests::child_escaped_pipe_wrapper";
    const CHILD_ESCAPED_PIPE_DESCENDANT: &str =
        "cell_current::process::tests::child_escaped_pipe_descendant";
    const CHILD_ESCAPED_WRITER_WRAPPER: &str =
        "cell_current::process::tests::child_escaped_writer_wrapper";
    const CHILD_ESCAPED_WRITER_DESCENDANT: &str =
        "cell_current::process::tests::child_escaped_writer_descendant";
    const PARENT_ENVIRONMENT_HELPER: &str =
        "cell_current::process::tests::parent_environment_helper";
    const PARENT_ENVIRONMENT_HELPER_WITHOUT_CLEAR: &str =
        "cell_current::process::tests::parent_environment_helper_without_clear";
    const CHILD_ENVIRONMENT_HELPER: &str = "cell_current::process::tests::child_environment_helper";
    const CHILD_MUTATION_WAIT_NONZERO: &str =
        "cell_current::process::tests::child_mutation_wait_nonzero";
    const PARENT_MARKER: &str = "POWERSCOPE_CELL_PARENT_MARKER";
    const CREDENTIAL_SENTINEL: &str = "POWERSCOPE_CELL_CREDENTIAL_SENTINEL";
    const R2_STAGE_SOURCE_PATHS: [&str; 12] = [
        "hd/cells/inv/sky130_fd_sc_hd__inv_1.spice",
        "hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice",
        "hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice",
        "hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice",
        "hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice",
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice",
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice",
        "pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice",
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice",
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice",
        "pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice",
        "orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib",
    ];

    #[test]
    fn amended_readiness_snapshots_change_only_approved_storage_and_binding() {
        let original = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/input-manifest-r2.json"
        ));
        let amended = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/input-manifest-r2-readiness.json"
        ));
        let old_profile = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/reference-profile-r2-provisional.json"
        ));
        let new_profile = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/reference-profile-r2-readiness-provisional.json"
        ));
        let settling_profile = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
        ));
        for (bytes, digest) in [
            (&original[..], super::REVIEWED_R2_INPUT_MANIFEST_SHA256),
            (&amended[..], super::AMENDED_R2_INPUT_MANIFEST_SHA256),
            (&old_profile[..], super::REVIEWED_R2_PROFILE_SHA256),
            (&new_profile[..], super::AMENDED_R2_PROFILE_SHA256),
            (&settling_profile[..], super::SETTLING_R2_PROFILE_SHA256),
        ] {
            assert_eq!(format!("{:x}", sha2::Sha256::digest(bytes)), digest);
        }
        let mut expected: serde_json::Value = serde_json::from_slice(original).unwrap();
        expected["phase_limits"]["readiness"]["raw_byte_cap"] = serde_json::json!(16 * 1024 * 1024);
        expected["phase_limits"]["readiness"]["attempt_byte_cap"] =
            serde_json::json!(16_u64 * 1024 * 1024 * 1024);
        assert_eq!(
            expected,
            serde_json::from_slice::<serde_json::Value>(amended).unwrap()
        );
        let mut expected: serde_json::Value = serde_json::from_slice(old_profile).unwrap();
        expected["input_manifest_sha256"] =
            serde_json::json!(super::AMENDED_R2_INPUT_MANIFEST_SHA256);
        expected["trace_limits"]["raw_byte_cap"] = serde_json::json!(16 * 1024 * 1024);
        assert_eq!(
            expected,
            serde_json::from_slice::<serde_json::Value>(new_profile).unwrap()
        );
        for grid in expected["event_grids"].as_array_mut().unwrap() {
            grid["preparation_settling_window"]["start_s"] = serde_json::json!(-5e-9);
            grid["preparation_settling_window"]["end_s"] = serde_json::json!(-4e-9);
        }
        assert_eq!(
            expected,
            serde_json::from_slice::<serde_json::Value>(settling_profile).unwrap()
        );
        let inputs = crate::cell_current::parse_inputs(amended).unwrap();
        let legacy = crate::cell_current::parse_inputs(original).unwrap();
        let amended_profile = crate::cell_current::parse_profile(new_profile, &inputs).unwrap();
        let settling_profile =
            crate::cell_current::parse_profile(settling_profile, &inputs).unwrap();
        assert!(super::amended_r2_profile(&amended_profile));
        assert!(super::amended_r2_profile(&settling_profile));
        let mut changed_settling = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json"
        ))
        .to_vec();
        changed_settling.push(b' ');
        let changed_settling =
            crate::cell_current::parse_profile(&changed_settling, &inputs).unwrap();
        assert!(!super::amended_r2_profile(&changed_settling));
        assert_eq!(
            super::r2_executable_path(&inputs),
            super::AMENDED_R2_EXECUTABLE_PATH
        );
        assert_eq!(
            super::r2_executable_path(&legacy),
            super::LEGACY_R2_EXECUTABLE_PATH
        );
        assert!(crate::cell_current::parse_profile(old_profile, &inputs).is_err());
        assert!(crate::cell_current::parse_profile(new_profile, &legacy).is_err());
        for path in [super::LEGACY_R2_EXECUTABLE_PATH, "/tmp/arbitrary-native"] {
            let error = CheckedRunInputs::try_new(
                &inputs,
                Path::new(path),
                Path::new("unused"),
                Sha256::try_new("a".repeat(64), "test").unwrap(),
            )
            .unwrap_err();
            assert!(error
                .to_string()
                .contains(super::AMENDED_R2_EXECUTABLE_PATH));
        }
    }

    #[test]
    #[cfg(unix)]
    fn amended_readiness_rejects_symlinked_executable_ancestors() {
        let root = test_directory("amended-executable-parent")
            .canonicalize()
            .unwrap();
        let real = root.join("real");
        fs::create_dir(&real).unwrap();
        fs::write(real.join("native"), b"fake bytes, never executed").unwrap();
        super::verify_executable_ancestors(&real.join("native")).unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(super::verify_executable_ancestors(&link.join("native")).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn amended_readiness_contains_child_on_temporary_output_overflow() {
        let run_dir = test_directory("amended-child-temporary-output");
        let limits = test_limits(4096, 1024, 3).with_private_temporary_byte_cap(8);
        let error = run_test_child(
            "cell_current::process::tests::child_amended_temporary_overflow",
            &run_dir,
            &limits,
        )
        .unwrap_err();
        assert!(error
            .to_string()
            .contains("private temporary output exceeds"));
        assert!(run_dir
            .join(super::PRIVATE_TMP_NAME)
            .join("retained")
            .exists());
        fs::remove_dir_all(run_dir).unwrap();
    }

    #[test]
    fn child_amended_temporary_overflow() {
        if !is_selected_child("cell_current::process::tests::child_amended_temporary_overflow") {
            return;
        }
        fs::write(
            Path::new(super::PRIVATE_TMP_NAME).join("retained"),
            b"123456789",
        )
        .unwrap();
        write_raw();
        // Finite escape bound if the containment regression itself fails.
        thread::sleep(Duration::from_secs(10));
    }

    #[test]
    fn proposed_acceptance_budget_covers_3024_fresh_calls_and_terminal_evidence() {
        let limits = amended_limits().for_proposed_acceptance();
        let mut parent = AttemptBudget::try_new(&limits).unwrap();
        parent.enable_proposed_acceptance_storage().unwrap();
        let base = (705 + 8) * 1024 * 1024 + 256;
        assert_eq!(parent.reserved_artifact_bytes(), base);
        for _ in 0..756 {
            let mut workers = (0..4)
                .map(|_| parent.fork_calibration_call().unwrap())
                .collect::<Vec<_>>();
            for worker in &mut workers {
                worker.admit_launch().unwrap();
                worker.record_child_spawn();
                worker
                    .reserve_native_diagnostic_streams(1024 * 1024, 1024 * 1024)
                    .unwrap();
                worker.reserve_artifact(1024 * 1024).unwrap();
                // Bookkeeping-only fake cleanup, matching the existing budget
                // tests: no directory or native process exists in this test.
                worker.release_readiness_staging_after_cleanup().unwrap();
            }
            for worker in workers {
                parent.join_calibration_call(worker).unwrap()
            }
        }
        assert_eq!(parent.launch_count(), 3024);
        assert_eq!(parent.spawned_child_count(), 3024);
        assert_eq!(
            parent.reserved_artifact_bytes(),
            base + 3024 * 37 * 1024 * 1024
        );
        assert!(
            parent.reserved_artifact_bytes() + 4 * 64 * 1024 * 1024 < limits.attempt_byte_cap()
        );
        assert!(parent.fork_calibration_call().is_err());
        let retained = parent.reserved_artifact_bytes();
        parent.reserve_proposed_acceptance_artifact(1024).unwrap();
        parent.reserve_terminal_summary(1024).unwrap();
        assert_eq!(parent.reserved_artifact_bytes(), retained);
        assert!(parent.admit_launch().is_err());
    }

    #[test]
    fn proposed_acceptance_budget_rejects_legacy_limits_reuse_and_extra_workers() {
        let mut wrong = AttemptBudget::try_new(&amended_limits()).unwrap();
        assert!(wrong.enable_proposed_acceptance_storage().is_err());
        assert!(wrong.readiness_storage.is_none());
        for action in 0..3 {
            let mut budget =
                AttemptBudget::try_new(&amended_limits().for_proposed_acceptance()).unwrap();
            budget.enable_proposed_acceptance_storage().unwrap();
            match action {
                0 => assert!(budget.fork_calibration_reuse().is_err()),
                1 => assert!(budget.enable_pooled_calibration_window(36).is_err()),
                _ => {
                    let workers = (0..4)
                        .map(|_| budget.fork_calibration_call().unwrap())
                        .collect::<Vec<_>>();
                    assert!(budget.fork_calibration_call().is_err());
                    assert_eq!(workers.len(), 4);
                }
            }
        }
    }

    #[test]
    fn proposed_acceptance_publication_cannot_spend_unreserved_or_worker_credit() {
        let mut budget =
            AttemptBudget::try_new(&amended_limits().for_proposed_acceptance()).unwrap();
        assert!(budget.reserve_proposed_acceptance_artifact(1).is_err());
        let mut budget =
            AttemptBudget::try_new(&amended_limits().for_proposed_acceptance()).unwrap();
        budget.enable_proposed_acceptance_storage().unwrap();
        let mut worker = budget.fork_calibration_call().unwrap();
        assert!(worker.reserve_proposed_acceptance_artifact(1).is_err());
        assert!(budget.reserve_proposed_acceptance_artifact(1).is_err());
    }

    fn amended_limits() -> RunLimits {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/input-manifest-r2-readiness.json"
        )))
        .unwrap();
        inputs.phase_limits().readiness().clone()
    }

    #[test]
    fn parallel_calibration_budget_prepays_two_calls_and_keeps_one_deadline() {
        let inputs = crate::cell_current::parse_inputs(include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/cell-current/input-manifest-r2-calibration.json"
        )))
        .unwrap();
        let mut parent = AttemptBudget::try_new(inputs.phase_limits().calibration()).unwrap();
        parent
            .enable_calibration_storage(CalibrationGrid::Legacy3x3)
            .unwrap();
        let base = parent.reserved_artifact_bytes();
        let per_call = parent.readiness_call_bytes().unwrap();
        for _ in 0..3402 {
            let mut first = parent.fork_calibration_call().unwrap();
            let mut second = parent.fork_calibration_call().unwrap();
            assert_eq!(first.deadline, parent.deadline);
            assert_eq!(second.deadline, parent.deadline);
            assert_eq!(parent.parallel_calls, 2);
            for worker in [&mut first, &mut second] {
                worker.admit_launch().unwrap();
                worker.record_child_spawn();
                worker.reserve_native_diagnostic_streams(50, 30).unwrap();
                worker.reserve_artifact(4096).unwrap();
                worker.release_readiness_staging_after_cleanup().unwrap();
            }
            parent.join_calibration_call(second).unwrap();
            parent.join_calibration_call(first).unwrap();
        }
        assert_eq!(parent.launch_count(), 6804);
        assert_eq!(parent.spawned_child_count(), 6804);
        assert_eq!(
            parent.reserved_artifact_bytes(),
            base + 6804 * (per_call - super::MAX_STAGED_NATIVE_SOURCE_TREE_BYTES)
        );
        assert!(
            parent.reserved_artifact_bytes() + 2 * super::MAX_STAGED_NATIVE_SOURCE_TREE_BYTES
                < inputs.phase_limits().calibration().attempt_byte_cap()
        );
        assert!(parent.fork_calibration_call().is_err());
        parent.reserve_terminal_summary(4096).unwrap();
    }

    #[test]
    fn pooled_budget_keeps_reused_calls_out_of_the_fresh_launch_limit() {
        let limits = amended_limits().for_source_point_quarter_qualification();
        let mut parent = AttemptBudget::try_new(&limits).unwrap();
        parent.enable_source_point_qualification_storage().unwrap();
        parent.enable_pooled_calibration_window(72).unwrap();
        // Reach the actual qualification's last 18 conditions without processes.
        for _ in 0..2538 {
            let mut worker = parent.fork_calibration_call().unwrap();
            worker.admit_launch().unwrap();
            worker.record_child_spawn();
            worker.release_readiness_staging_after_cleanup().unwrap();
            parent.join_calibration_call(worker).unwrap();
        }
        for conditions in [8, 8, 2] {
            let mut workers = Vec::new();
            for _ in 0..conditions {
                for _ in 0..3 {
                    workers.push(parent.fork_calibration_call().unwrap());
                }
                for _ in 0..6 {
                    workers.push(parent.fork_calibration_reuse().unwrap());
                }
            }
            assert_eq!(parent.parallel_calls, conditions * 9);
            assert_eq!(parent.parallel_native_calls, conditions * 3);
            // Join in reverse order to exercise both types of pending reservation.
            for mut worker in workers.into_iter().rev() {
                if !worker.reuse_call {
                    worker.admit_launch().unwrap();
                    worker.record_child_spawn();
                    worker.release_readiness_staging_after_cleanup().unwrap();
                }
                parent.join_calibration_call(worker).unwrap();
            }
            assert_eq!(parent.parallel_calls, 0);
            assert_eq!(parent.parallel_native_calls, 0);
        }
        assert_eq!(parent.launch_count(), 2592);
        assert_eq!(parent.spawned_child_count(), 2592);
        // An alias still fits at the fresh cap, but a 2,593rd child cannot be reserved.
        let alias = parent.fork_calibration_reuse().unwrap();
        parent.join_calibration_call(alias).unwrap();
        assert!(parent.fork_calibration_call().is_err());
        assert_eq!(parent.launch_count(), 2592);
    }

    #[test]
    fn pooled_budget_returns_an_unused_native_launch_reservation_on_join() {
        let mut parent = AttemptBudget::try_new(&amended_limits()).unwrap();
        parent.enable_five_case_probe_storage().unwrap();
        let native = parent.fork_calibration_call().unwrap();
        let alias = parent.fork_calibration_reuse().unwrap();
        parent.join_calibration_call(native).unwrap();
        assert_eq!(parent.parallel_native_calls, 0);
        let replacement = parent.fork_calibration_call().unwrap();
        parent.join_calibration_call(alias).unwrap();
        parent.join_calibration_call(replacement).unwrap();
        assert_eq!(parent.parallel_calls, 0);
        assert_eq!(parent.parallel_native_calls, 0);
        assert_eq!(parent.launch_count(), 0);
    }

    #[test]
    fn parallel_calibration_budget_refuses_extra_children_and_keeps_failed_staging_charged() {
        let mut parent = AttemptBudget::try_new(&amended_limits()).unwrap();
        parent
            .enable_calibration_storage(CalibrationGrid::Legacy3x3)
            .unwrap();
        let mut first = parent.fork_calibration_call().unwrap();
        let mut second = parent.fork_calibration_call().unwrap();
        let reserved = parent.reserved_artifact_bytes();
        assert!(parent.fork_calibration_call().is_err());
        first.admit_launch().unwrap();
        first.record_child_spawn();
        assert!(first.admit_launch().is_err());
        second.admit_launch().unwrap();
        second.record_child_spawn();
        second.poison_after_terminal_failure();
        parent.join_calibration_call(first).unwrap();
        parent.join_calibration_call(second).unwrap();
        assert_eq!(parent.reserved_artifact_bytes(), reserved);
        assert_eq!(parent.spawned_child_count(), 2);
        assert!(parent.is_poisoned());
        assert!(parent.admit_launch().is_err());
        parent.reserve_terminal_summary(4096).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn parallel_worker_unwind_cleans_its_owned_fake_process_group() {
        let child = Command::new("/bin/sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        let result = std::panic::catch_unwind(move || {
            let mut leader = super::UnreapedLeader::new(child, pid);
            leader.panic_cleanup_limits = Some(amended_limits());
            panic!("synthetic unwind while an owned fake child exists");
        });
        assert!(result.is_err());
        wait_for_process_absence(pid, "owned fake child after worker unwind");
    }

    #[test]
    fn amended_readiness_storage_accounts_for_all_calls_and_reclaims_only_staging() {
        let mut budget = AttemptBudget::try_new(&amended_limits()).unwrap();
        budget.enable_readiness_storage().unwrap();
        let base = budget.reserved_artifact_bytes();
        let retained_per_call = 21 * 1024 * 1024;
        for index in 0..756 {
            budget.reserve_readiness_invocation().unwrap();
            assert_eq!(
                budget.reserved_artifact_bytes(),
                base + (index + 1) * retained_per_call + super::MAX_STAGED_NATIVE_SOURCE_TREE_BYTES
            );
            let child_limits = budget.admit_launch().unwrap();
            assert_eq!(
                child_limits.private_temporary_byte_cap(),
                Some(super::MAX_PRIVATE_TEMP_BYTES)
            );
            budget.reserve_artifact(4096).unwrap();
            budget.release_readiness_staging_after_cleanup().unwrap();
            assert_eq!(
                budget.reserved_artifact_bytes(),
                base + (index + 1) * retained_per_call
            );
        }
        assert!(budget.reserved_artifact_bytes() < amended_limits().attempt_byte_cap());
        budget.reserve_summary(12345).unwrap();
        assert!(budget.admit_launch().is_err());
    }

    #[test]
    fn amended_readiness_storage_exhaustion_keeps_terminal_summary_and_no_retry() {
        let mut budget = AttemptBudget::try_new(&amended_limits()).unwrap();
        budget.enable_readiness_storage().unwrap();
        budget.reserve_readiness_invocation().unwrap();
        budget.reserve_artifact(1).unwrap();
        let retained_with_staging = budget.reserved_artifact_bytes();
        assert!(budget.reserve_readiness_invocation().is_err());
        assert!(budget.release_readiness_staging_after_cleanup().is_err());
        assert_eq!(budget.reserved_artifact_bytes(), retained_with_staging);
        budget
            .reserve_terminal_summary(super::super::evidence::MAX_SUMMARY_BYTES as u64)
            .unwrap();
        assert!(budget.reserve_terminal_summary(1).is_err());

        let mut budget = AttemptBudget::try_new(&amended_limits()).unwrap();
        budget.enable_readiness_storage().unwrap();
        // Simulate previously retained owned bytes up to the exact aggregate cap.
        let available = amended_limits().attempt_byte_cap() - budget.reserved_artifact_bytes();
        budget.reserve_bytes(available).unwrap();
        assert!(budget.reserve_readiness_invocation().is_err());
        assert_eq!(budget.launch_count(), 0);
        assert!(budget.admit_launch().is_err());
        budget.reserve_terminal_summary(4096).unwrap();
    }

    #[test]
    fn amended_readiness_artifact_limit_does_not_spend_unreserved_bytes() {
        let mut budget = AttemptBudget::try_new(&amended_limits()).unwrap();
        budget.enable_readiness_storage().unwrap();
        budget.reserve_readiness_invocation().unwrap();
        let before = budget.reserved_artifact_bytes();
        assert!(budget
            .reserve_artifact(amended_limits().artifact_byte_cap() + 1)
            .is_err());
        assert_eq!(budget.reserved_artifact_bytes(), before);
        budget.reserve_terminal_summary(4096).unwrap();
    }

    #[test]
    fn amended_readiness_temporary_outputs_are_bounded_without_cleanup() {
        let run_dir = test_directory("amended-temporary-output");
        super::prepare_run_directory(&run_dir).unwrap();
        let limits = amended_limits().with_private_temporary_byte_cap(8);
        let home = run_dir.join(super::PRIVATE_HOME_NAME).join("one");
        let temp = run_dir.join(super::PRIVATE_TMP_NAME).join("two");
        fs::write(&home, b"1234").unwrap();
        fs::write(&temp, b"1234").unwrap();
        super::private_outputs_within_cap(&run_dir, &limits).unwrap();
        fs::write(&temp, b"12345").unwrap();
        assert!(super::private_outputs_within_cap(&run_dir, &limits)
            .unwrap_err()
            .to_string()
            .contains("byte cap"));
        assert!(home.exists() && temp.exists());
        fs::remove_file(&temp).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&home, &temp).unwrap();
            assert!(super::private_outputs_within_cap(&run_dir, &limits)
                .unwrap_err()
                .to_string()
                .contains("symlink"));
            fs::remove_file(&temp).unwrap();
        }
        fs::write(run_dir.join("unexpected-output"), b"x").unwrap();
        assert!(super::private_outputs_within_cap(&run_dir, &limits).is_err());
        fs::remove_dir_all(run_dir).unwrap();
    }

    #[test]
    fn amended_readiness_temporary_monitor_allows_removed_entries_but_keeps_guards() {
        let run_dir = test_directory("amended-temporary-disappearance");
        super::prepare_run_directory(&run_dir).unwrap();
        let temp = run_dir.join(super::PRIVATE_TMP_NAME);
        for is_directory in [false, true] {
            let path = temp.join("transient");
            if is_directory {
                fs::create_dir(&path).unwrap();
            } else {
                fs::write(&path, b"1234").unwrap();
            }
            let enumerated = fs::read_dir(&temp).unwrap().next().unwrap().unwrap();
            if is_directory {
                fs::remove_dir(&path).unwrap();
            } else {
                fs::remove_file(&path).unwrap();
            }
            let (mut bytes, mut entries) = (4, 2);
            super::count_private_output(&enumerated.path(), 1, &mut bytes, &mut entries, 8)
                .unwrap();
            assert_eq!((bytes, entries), (4, 3));
        }
        let missing = temp.join("absent");
        for (depth, mut entries) in [(17, 0), (1, 1024)] {
            assert!(
                super::count_private_output(&missing, depth, &mut 0, &mut entries, 8)
                    .unwrap_err()
                    .to_string()
                    .contains("entry or depth cap")
            );
        }
        let regular = temp.join("regular");
        fs::write(&regular, b"12345678").unwrap();
        let limits = amended_limits().with_private_temporary_byte_cap(8);
        super::private_outputs_within_cap(&run_dir, &limits).unwrap();
        // ENOTDIR is not a vanished entry and remains an error.
        assert!(super::count_private_output(&regular.join("child"), 1, &mut 0, &mut 0, 8).is_err());
        fs::write(&regular, b"123456789").unwrap();
        assert!(super::private_outputs_within_cap(&run_dir, &limits)
            .unwrap_err()
            .to_string()
            .contains("byte cap"));
        fs::remove_file(&regular).unwrap();
        #[cfg(unix)]
        {
            let link = temp.join("dangling");
            std::os::unix::fs::symlink(&missing, &link).unwrap();
            assert!(super::private_outputs_within_cap(&run_dir, &limits)
                .unwrap_err()
                .to_string()
                .contains("symlink"));
            fs::remove_file(&link).unwrap();
            fs::write(&regular, b"1234").unwrap();
            fs::hard_link(&regular, &link).unwrap();
            assert!(super::private_outputs_within_cap(&run_dir, &limits)
                .unwrap_err()
                .to_string()
                .contains("hard link"));
            fs::remove_file(&link).unwrap();
            fs::remove_file(&regular).unwrap();
        }
        for name in [super::PRIVATE_HOME_NAME, super::PRIVATE_TMP_NAME] {
            let root = run_dir.join(name);
            fs::remove_dir(&root).unwrap();
            assert!(super::private_outputs_within_cap(&run_dir, &limits)
                .unwrap_err()
                .to_string()
                .contains("metadata"));
            fs::create_dir(&root).unwrap();
        }
        fs::remove_dir_all(run_dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn amended_readiness_temporary_monitor_counts_unlinked_files_and_rejects_extra_links() {
        use std::os::unix::fs::MetadataExt;
        let run_dir = test_directory("amended-temporary-link-count");
        let path = run_dir.join("transient");
        fs::write(&path, b"1234").unwrap();
        let file = fs::File::open(&path).unwrap();
        let metadata = file.metadata().unwrap();
        assert_eq!(metadata.nlink(), 1);
        let mut bytes = 0;
        super::count_private_regular_output(&metadata, &mut bytes, 4).unwrap();
        assert_eq!(bytes, 4);

        let alias = run_dir.join("alias");
        fs::hard_link(&path, &alias).unwrap();
        let metadata = file.metadata().unwrap();
        assert_eq!(metadata.nlink(), 2);
        assert!(super::count_private_regular_output(&metadata, &mut 0, 4)
            .unwrap_err()
            .to_string()
            .contains("hard link (link count 2)"));
        fs::remove_file(&alias).unwrap();
        fs::remove_file(&path).unwrap();
        // Holding the inode open makes the zero-link observation deterministic,
        // without depending on scheduler timing in a concurrent lstat/unlink.
        let metadata = file.metadata().unwrap();
        assert!(metadata.is_file());
        assert_eq!(metadata.nlink(), 0);
        let mut bytes = 0;
        super::count_private_regular_output(&metadata, &mut bytes, 4).unwrap();
        assert_eq!(bytes, 4);
        assert!(super::count_private_regular_output(&metadata, &mut 0, 3)
            .unwrap_err()
            .to_string()
            .contains("byte cap"));
        let mut maximum_bytes = u64::MAX;
        assert!(
            super::count_private_regular_output(&metadata, &mut maximum_bytes, u64::MAX)
                .unwrap_err()
                .to_string()
                .contains("byte overflow")
        );
        drop(file);
        fs::remove_dir_all(run_dir).unwrap();
    }

    #[test]
    fn diagnostic_retention_budget_keeps_prepaid_streams_after_poisoning() {
        let limits = amended_limits();
        let mut budget = AttemptBudget::try_new(&limits).unwrap();
        budget.enable_readiness_storage().unwrap();
        budget.reserve_readiness_invocation().unwrap();
        let before = budget.reserved_artifact_bytes();
        budget.poison_after_terminal_failure();
        budget
            .reserve_native_diagnostic_streams(
                limits.per_stream_byte_cap(),
                limits.per_stream_byte_cap(),
            )
            .unwrap();
        assert_eq!(budget.reserved_artifact_bytes(), before);
        assert!(budget.reserve_native_diagnostic_streams(0, 0).is_err());
        assert!(budget.admit_launch().is_err());
        budget.reserve_terminal_summary(4096).unwrap();

        let mut legacy = AttemptBudget::try_new(&limits).unwrap();
        legacy.reserve_native_diagnostic_streams(3, 5).unwrap();
        assert_eq!(legacy.reserved_artifact_bytes(), 8);
        assert!(legacy
            .reserve_native_diagnostic_streams(limits.per_stream_byte_cap() + 1, 0)
            .is_err());
        assert!(legacy.is_poisoned());
    }

    #[test]
    fn terminal_process_artifact_uses_only_one_bounded_prepaid_credit() {
        let limits = amended_limits();
        let make = || {
            let mut budget = AttemptBudget::try_new(&limits).unwrap();
            budget.enable_readiness_storage().unwrap();
            budget.reserve_readiness_invocation().unwrap();
            budget.reserve_native_diagnostic_streams(3, 5).unwrap();
            budget
        };
        let mut budget = make();
        let before = budget.reserved_artifact_bytes();
        budget.poison_after_incomplete_child();
        budget.reserve_native_process_failure(8192).unwrap();
        assert_eq!(budget.reserved_artifact_bytes(), before);
        assert!(budget.is_poisoned());
        assert!(budget.reserve_native_process_failure(1).is_err());
        assert!(budget.reserve_artifact(1).is_err());
        assert!(budget.admit_launch().is_err());
        assert!(budget.reserve_readiness_invocation().is_err());
        for bytes in [0, 8193, u64::MAX] {
            assert!(make().reserve_native_process_failure(bytes).is_err());
        }
        let mut spent = make();
        spent.reserve_artifact(1).unwrap();
        assert!(spent.reserve_native_process_failure(1).is_err());
        let mut missing = AttemptBudget::try_new(&limits).unwrap();
        assert!(missing.reserve_native_process_failure(1).is_err());
        let mut no_streams = make();
        no_streams
            .readiness_storage
            .as_mut()
            .unwrap()
            .streams_retained = false;
        assert!(no_streams.reserve_native_process_failure(1).is_err());
        let mut no_call = make();
        no_call.readiness_storage.as_mut().unwrap().staging_reserved = false;
        assert!(no_call.reserve_native_process_failure(1).is_err());
        let mut exhausted = make();
        exhausted
            .readiness_storage
            .as_mut()
            .unwrap()
            .artifact_credit = 4;
        assert!(exhausted.reserve_native_process_failure(5).is_err());

        let mut parent = AttemptBudget::try_new(&limits).unwrap();
        parent
            .enable_calibration_storage(CalibrationGrid::Legacy3x3)
            .unwrap();
        let mut worker = parent.fork_calibration_call().unwrap();
        worker.reserve_native_diagnostic_streams(3, 5).unwrap();
        worker.poison_after_incomplete_child();
        let worker_before = worker.reserved_artifact_bytes();
        worker.reserve_native_process_failure(1024).unwrap();
        assert_eq!(worker.reserved_artifact_bytes(), worker_before);
        parent.join_calibration_call(worker).unwrap();
        assert!(parent.is_poisoned());
        assert!(parent.fork_calibration_call().is_err());
    }

    #[test]
    fn native_arguments_are_exact_and_not_caller_selected() {
        assert_eq!(
            super::native_arguments(),
            [
                OsString::from("-n"),
                OsString::from("-D"),
                OsString::from("ngbehavior=hsa"),
                OsString::from("-b"),
                OsString::from("deck.cir"),
            ]
        );
    }

    #[test]
    fn r2_checked_run_rejects_any_absolute_executable_except_the_pinned_path() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();
        let error = CheckedRunInputs::try_new(
            &fixture.inputs,
            Path::new("/tmp/unreviewed-ngspice"),
            &fixture.run_dir,
            Sha256::try_new("0".repeat(64), "synthetic deck hash").unwrap(),
        )
        .expect_err("R2 must reject an arbitrary absolute executable");
        assert!(
            error.to_string().contains("/opt/homebrew/bin/ngspice"),
            "the error names the only permitted native executable"
        );
    }

    #[test]
    fn r2_attempt_admission_requires_the_current_noncontradictory_fossi_reply_snapshot() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();
        let issue = fixture
            .inputs
            .license_assumption()
            .expect("R2 has one exact user license assumption")
            .upstream_issue_url()
            .to_owned();
        let stale_open = NativeAttemptIssueStatus::try_new(
            UpstreamIssueStatus::OpenNoReply,
            issue.clone(),
            Vec::new(),
            "The recorded issue remains open with no replies.".to_owned(),
        )
        .expect("an exact unanswered issue status is valid");
        assert!(super::NativeAttemptAdmission::try_new(
            &fixture.inputs,
            &fixture.profile,
            stale_open,
        )
        .is_err());

        let replied = NativeAttemptIssueStatus::try_new(
            UpstreamIssueStatus::RepliedNonContradictory,
            issue.clone(),
            vec![
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465847439".to_owned(),
                "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-5465895330".to_owned(),
            ],
            "Both recorded maintainer replies are non-contradictory provenance leads and do not bind the exact pinned blob to a licensed build.".to_owned(),
        )
        .expect("the exact current non-contradictory reply snapshot is valid");
        assert!(
            super::NativeAttemptAdmission::try_new(&fixture.inputs, &fixture.profile, replied,)
                .is_ok()
        );

        let contradiction = NativeAttemptIssueStatus::try_new(
            UpstreamIssueStatus::Contradicted,
            issue,
            vec!["https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5#issuecomment-1".to_owned()],
            "The recorded reply contradicts the assumed exact-blob disposition.".to_owned(),
        )
        .expect("a contradicted status is a valid record");
        assert!(super::NativeAttemptAdmission::try_new(
            &fixture.inputs,
            &fixture.profile,
            contradiction,
        )
        .is_err());
    }

    #[test]
    fn r2_attempt_admission_rejects_schema_valid_nonreviewed_manifest_or_profile_bytes() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();
        let issue = fixture
            .inputs
            .license_assumption()
            .expect("R2 has one exact user license assumption")
            .upstream_issue_url()
            .to_owned();
        let issue_status = NativeAttemptIssueStatus::try_new(
            UpstreamIssueStatus::RepliedNonContradictory,
            issue,
            R2_REQUIRED_ATTEMPT_ISSUE_COMMENT_IDENTITIES
                .into_iter()
                .map(ToOwned::to_owned)
                .collect(),
            "Both recorded maintainer replies are non-contradictory provenance leads and do not bind the exact pinned blob to a licensed build.".to_owned(),
        )
        .expect("the exact current non-contradictory issue status is valid");

        let mut changed_manifest =
            fs::read("fixtures/cell-current/input-manifest-r2.json").expect("read R2 manifest");
        changed_manifest.push(b'\n');
        let changed_inputs =
            crate::cell_current::load_inputs(&changed_manifest, &fixture.source_root)
                .expect("whitespace-only R2 manifest mutation remains schema-valid");
        let mut changed_profile: serde_json::Value = serde_json::from_slice(
            &fs::read("fixtures/cell-current/reference-profile-r2-provisional.json")
                .expect("read R2 profile"),
        )
        .expect("R2 profile is JSON");
        changed_profile["input_manifest_sha256"] =
            serde_json::json!(format!("{:x}", DigestSha256::digest(&changed_manifest)));
        let changed_profile = serde_json::to_vec(&changed_profile)
            .expect("schema-valid changed R2 profile serializes");
        let changed_profile = crate::cell_current::parse_profile(&changed_profile, &changed_inputs)
            .expect("changed profile binds the changed manifest");
        assert!(
            super::NativeAttemptAdmission::try_new(
                &changed_inputs,
                &changed_profile,
                issue_status.clone(),
            )
            .is_err(),
            "admission must reject a schema-valid R2 manifest/profile substitute"
        );

        let mut whitespace_profile =
            fs::read("fixtures/cell-current/reference-profile-r2-provisional.json")
                .expect("read R2 profile");
        whitespace_profile.push(b'\n');
        let whitespace_profile =
            crate::cell_current::parse_profile(&whitespace_profile, &fixture.inputs)
                .expect("whitespace-only R2 profile mutation remains schema-valid");
        assert!(
            super::NativeAttemptAdmission::try_new(
                &fixture.inputs,
                &whitespace_profile,
                issue_status
            )
            .is_err(),
            "admission must reject a schema-valid R2 profile substitute"
        );
    }

    #[test]
    fn r2_staging_copies_only_the_checked_deck_reachable_snapshot_tree() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();

        super::stage_native_sources(&fixture.inputs, &fixture.run_dir)
            .expect("R2 staging copies the checked deck-reachable source tree");
        let staged = fixture.run_dir.join("sources");
        assert!(staged
            .join("pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice")
            .is_file());
        assert!(staged
            .join("pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice")
            .is_file());
        assert!(
            !staged
                .join("orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib")
                .exists(),
            "the Liberty source is snapshot-checked but is not deck-reachable"
        );

        fs::write(
            staged.join("hd/cells/inv/sky130_fd_sc_hd__inv_1.spice"),
            b"changed after staging\n",
        )
        .expect("mutate staged test source");
        assert!(super::verify_staged_native_sources(&fixture.inputs, &fixture.run_dir).is_err());
    }

    #[test]
    fn r2_staging_returns_the_exact_checked_tree_index() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();

        let staged = super::stage_native_sources(&fixture.inputs, &fixture.run_dir)
            .expect("R2 staging returns its checked tree index");
        let rechecked = super::verify_staged_native_sources(&fixture.inputs, &fixture.run_dir)
            .expect("the untouched R2 staged tree rechecks");

        assert_eq!(staged, rechecked);
        assert_eq!(staged.entries().len(), 11);
        assert_eq!(staged.sha256(), rechecked.sha256());
        assert!(staged.entries().iter().all(|entry| {
            !entry.relative_path().starts_with("orfs/") && entry.sha256().as_str().len() == 64
        }));
    }

    #[test]
    fn r2_staging_cleanup_rechecks_the_exact_index_before_removing_only_sources() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();
        let index = super::stage_native_sources(&fixture.inputs, &fixture.run_dir)
            .expect("R2 staging creates its checked source tree");

        super::cleanup_staged_native_sources(&fixture.inputs, &fixture.run_dir, &index)
            .expect("cleanup removes an unchanged owned staged tree");
        assert!(
            !fixture.run_dir.join("sources").exists(),
            "cleanup must remove only the staged source root"
        );
        assert!(
            fixture.run_dir.is_dir(),
            "cleanup preserves its owned run directory"
        );

        let second_index = super::stage_native_sources(&fixture.inputs, &fixture.run_dir)
            .expect("a fresh staging tree is separately owned");
        fs::write(
            fixture.run_dir.join("sources/unexpected.spice"),
            b"unexpected\n",
        )
        .expect("add a disposable unexpected staged file");
        assert!(
            super::cleanup_staged_native_sources(&fixture.inputs, &fixture.run_dir, &second_index)
                .is_err(),
            "cleanup must fail closed when its exact pre-delete recheck sees a changed tree"
        );
        assert!(
            fixture.run_dir.join("sources").exists(),
            "failed cleanup must not traverse a changed staging tree"
        );
    }

    #[test]
    fn checked_raw_reader_rejects_a_raw_file_changed_after_the_runner_hash() {
        let fixture = CheckedRunFixture::new("raw-recheck");
        let raw = fixture.run_dir.join(RAW_FILE_NAME);
        fs::write(&raw, b"original raw bytes\n").expect("write synthetic raw output");
        let result = ProcessResult {
            exit_status: None,
            stdout: Vec::new(),
            stderr: Vec::new(),
            elapsed: Duration::ZERO,
            raw_sha256: Some(
                super::hash_regular_file(&raw, "synthetic raw")
                    .expect("hash the synthetic raw output"),
            ),
            timed_out: false,
            interrupted: false,
            required_sigkill: false,
            stream_cleanup_error: None,
        };
        fs::write(&raw, b"changed raw bytes\n").expect("mutate raw after runner hash");

        assert!(
            super::read_checked_native_raw(
                &fixture.run_dir,
                &result,
                fixture.inputs.phase_limits().readiness().raw_byte_cap(),
            )
            .is_err(),
            "the workflow must not parse raw bytes that no longer match the checked child output"
        );
    }

    #[cfg(unix)]
    #[test]
    fn r2_staged_tree_rejects_extra_files_and_hard_linked_expected_bytes() {
        if crate::cell_current::private_inputs_missing() {
            return;
        }
        let fixture = R2StagingFixture::new();
        super::stage_native_sources(&fixture.inputs, &fixture.run_dir)
            .expect("R2 staging succeeds before adversarial mutations");
        let staged = fixture.run_dir.join("sources");

        fs::write(staged.join("unexpected.spice"), b"unexpected\n")
            .expect("write an extra staged file");
        assert!(super::verify_staged_native_sources(&fixture.inputs, &fixture.run_dir).is_err());
        fs::remove_file(staged.join("unexpected.spice")).expect("remove extra staged file");

        let expected = staged.join("hd/cells/inv/sky130_fd_sc_hd__inv_1.spice");
        let external = fixture.root.join("outside-linked-source.spice");
        fs::copy(&expected, &external).expect("copy expected bytes outside staging");
        fs::remove_file(&expected).expect("remove staged file before hard-link attack");
        fs::hard_link(&external, &expected).expect("replace expected source with a hard link");
        assert!(
            super::verify_staged_native_sources(&fixture.inputs, &fixture.run_dir).is_err(),
            "a staged source may not share an external hard link"
        );
    }

    #[test]
    fn checked_run_inputs_reject_prelaunch_source_tool_and_deck_mutations() {
        for target in [
            IdentityTarget::Source,
            IdentityTarget::Tool,
            IdentityTarget::Deck,
        ] {
            let fixture = CheckedRunFixture::new("pre-identity");
            mutate_identity_target(&fixture, target);

            let error = fixture
                .checked_inputs()
                .expect_err("identity mutation before launch must be rejected");
            assert!(
                error.to_string().contains(target.label()),
                "prelaunch {:?} mutation returned an unrelated error: {error}",
                target
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn checked_run_inputs_reject_symlinked_tool_and_deck_paths() {
        for target in [IdentityTarget::Tool, IdentityTarget::Deck] {
            let fixture = CheckedRunFixture::new("symlinked-identity");
            let path = fixture.target_path(target);
            let outside = fixture.root.join(format!("{}-target", target.label()));
            fs::write(&outside, b"outside synthetic identity\n")
                .expect("write external synthetic target");
            fs::remove_file(&path).expect("remove checked synthetic target before swap");
            symlink(&outside, &path).expect("replace checked synthetic target with a symlink");

            let error = fixture
                .checked_inputs()
                .expect_err("symlinked checked identity must be rejected");
            assert!(error.to_string().contains("regular non-symlink"));
        }
    }

    #[test]
    fn checked_runner_rechecks_source_tool_and_deck_after_a_nonzero_child_and_poisoning_stops_calls(
    ) {
        for target in [
            IdentityTarget::Source,
            IdentityTarget::Tool,
            IdentityTarget::Deck,
        ] {
            let fixture = CheckedRunFixture::new("post-identity");
            let checked = fixture
                .checked_inputs()
                .expect("synthetic identities begin valid");
            // The test child re-execs this full unit-test binary.  Give that
            // startup enough room under a parallel full suite; the test still
            // proves the post-launch identity check, not a one-second timing
            // property. Hashing the full debug executable before launch also
            // needs a separate allowance under parallel test load.
            let mut budget = AttemptBudget::try_new(&test_limits_with_total_timeout(5, 60))
                .expect("synthetic budget begins valid");
            let mutation = trigger_identity_mutation(&fixture, target);
            let arguments = [
                OsString::from("--exact"),
                OsString::from(CHILD_MUTATION_WAIT_NONZERO),
                OsString::from("--nocapture"),
            ];

            let error = run_checked_bounded_for_test(
                &checked,
                fixture.run_dir(),
                &mut budget,
                &arguments,
                &AtomicBool::new(false),
            )
            .expect_err("postlaunch identity mutation must invalidate a nonzero child result");
            mutation.join().expect("identity mutation completes");

            assert!(
                error.to_string().contains(target.label()),
                "postlaunch {:?} mutation returned an unrelated error: {error}",
                target
            );
            assert!(budget.is_poisoned());
            assert!(budget.admit_launch().is_err());
        }
    }

    #[test]
    fn checked_timeout_retains_its_observed_result_but_stops_the_attempt() {
        let fixture = CheckedRunFixture::new("checked-timeout");
        let checked = fixture
            .checked_inputs()
            .expect("synthetic identities begin valid");
        // This synthetic child first has to re-exec the full test binary and
        // write its raw fixture.  The timeout assertion is about containment
        // after it starts, so use a scheduling-safe test allowance.
        let mut budget = AttemptBudget::try_new(&test_limits_with_total_timeout(5, 60))
            .expect("synthetic budget begins valid");
        let arguments = [
            OsString::from("--exact"),
            OsString::from(CHILD_TIMEOUT),
            OsString::from("--nocapture"),
        ];

        let result = run_checked_bounded_for_test(
            &checked,
            fixture.run_dir(),
            &mut budget,
            &arguments,
            &AtomicBool::new(false),
        )
        .expect("the bounded timeout remains an observed result for invalid reporting");

        assert!(result.timed_out());
        assert!(budget.is_poisoned());
        assert!(budget.admit_launch().is_err());
    }

    #[test]
    fn only_a_clean_ngspice_timestep_abort_transcript_is_a_solver_abort() {
        use std::os::unix::process::ExitStatusExt;
        let abort = super::R2_2_TIMESTEP_ABORT_STDERR;
        assert_eq!(abort.len(), 265);
        let exited = |code: i32| Some(ExitStatus::from_raw(code << 8));
        let result =
            |status, timed_out, interrupted, sigkill, stream: Option<&str>, stderr: &[u8]| {
                ProcessResult::synthetic_completion(status, timed_out, interrupted, sigkill, stream)
                    .with_stderr(stderr)
            };
        assert!(result(exited(1), false, false, false, None, abort).is_solver_convergence_abort());
        let with = |extra: &str| [abort, extra.as_bytes()].concat();
        let rejected: Vec<Vec<u8>> = vec![
            // An independent file or resource error anywhere in the transcript.
            with("trace.raw: Too many open files in system\n"),
            [b"trace.raw: No space left on device\n".as_slice(), abort].concat(),
            with("Error: unknown subckt: x1\n"),
            // Unobserved convergence messages stay fatal.
            b"Too many iterations without convergence\nrun simulation(s) aborted\n".to_vec(),
            b"Warning: gmin stepping failed\nrun simulation(s) aborted\n".to_vec(),
            b"source stepping failed\nrun simulation(s) aborted\n".to_vec(),
            // Each required line exactly once, in order.
            b"run simulation(s) aborted\n".to_vec(),
            b"doAnalyses: TRAN:  Timestep too small; time = 1e-08, timestep = 1e-25\n".to_vec(),
            b"run simulation(s) aborted\ndoAnalyses: TRAN:  Timestep too small; time = 1e-08, timestep = 1e-25\n".to_vec(),
            with("run simulation(s) aborted\n"),
            [abort, b"\xff\n".as_slice()].concat(),
        ];
        for stderr in &rejected {
            assert!(
                !result(exited(1), false, false, false, None, stderr).is_solver_convergence_abort(),
                "{}",
                String::from_utf8_lossy(stderr)
            );
        }
        for (status, timed_out, interrupted, sigkill, stream) in [
            (exited(0), false, false, false, None),
            (
                Some(ExitStatus::from_raw(libc::SIGTERM)),
                false,
                false,
                false,
                None,
            ),
            (None, false, false, false, None),
            (exited(1), true, false, false, None),
            (exited(1), false, true, false, None),
            (exited(1), false, false, true, None),
            (exited(1), false, false, false, Some("pipe")),
        ] {
            assert!(
                !result(status, timed_out, interrupted, sigkill, stream, abort)
                    .is_solver_convergence_abort()
            );
        }
    }

    #[test]
    fn only_a_pilot_contained_timeout_leaves_the_attempt_usable() {
        use std::os::unix::process::ExitStatusExt;
        // (record, timed out, interrupted, SIGKILL, stream error) -> usable
        for (record, timed_out, interrupted, sigkill, stream, usable) in [
            (true, true, false, false, None, true),
            (true, true, false, true, None, true),
            (false, true, false, false, None, false),
            (true, true, true, false, None, false),
            (true, true, false, false, Some("pipe"), false),
            (true, false, true, false, None, false),
            (true, false, false, true, None, false),
        ] {
            let fixture = CheckedRunFixture::new("checked-pilot-timeout");
            let checked = fixture.checked_inputs().unwrap();
            let mut budget =
                AttemptBudget::try_new(&test_limits_with_total_timeout(5, 60)).unwrap();
            let result = run_checked_recording(
                &checked,
                fixture.run_dir(),
                &mut budget,
                record,
                |_, on_spawn| {
                    on_spawn();
                    Ok(ProcessResult::synthetic_completion(
                        Some(ExitStatus::from_raw(libc::SIGTERM)),
                        timed_out,
                        interrupted,
                        sigkill,
                        stream,
                    ))
                },
            )
            .expect("the observed child result is returned for retention");
            assert_eq!(result.timed_out(), timed_out);
            assert_eq!(budget.is_poisoned(), !usable);
            assert_eq!(budget.admit_launch().is_ok(), usable);
        }
    }

    #[test]
    fn checked_incomplete_stream_retains_facts_but_stops_the_attempt() {
        use std::os::unix::process::ExitStatusExt;
        let fixture = CheckedRunFixture::new("checked-incomplete-stream");
        let checked = fixture.checked_inputs().unwrap();
        let mut budget = AttemptBudget::try_new(&test_limits_with_total_timeout(5, 60)).unwrap();
        let result = run_checked(&checked, fixture.run_dir(), &mut budget, |_, on_spawn| {
            on_spawn();
            Ok(ProcessResult::synthetic_completion(
                Some(ExitStatus::from_raw(0)),
                false,
                false,
                false,
                Some("native stderr pipe remained open after process-group cleanup"),
            ))
        })
        .expect("incomplete stream facts remain available for failure retention");
        assert!(result.exit_status().unwrap().success());
        assert!(result.stream_cleanup_error().is_some());
        assert_eq!(result.stdout(), b"synthetic stdout\n");
        assert_eq!(result.stderr(), b"synthetic stderr\n");
        assert!(budget.is_poisoned());
        assert!(budget.admit_launch().is_err());
    }

    #[test]
    fn checked_cancellation_counts_only_successfully_spawned_children() {
        for cancel_after_spawn in [false, true] {
            let fixture = CheckedRunFixture::new("cancel-spawn-count");
            let checked = fixture.checked_inputs().unwrap();
            let mut budget =
                AttemptBudget::try_new(&test_limits_with_total_timeout(5, 60)).unwrap();
            let interrupted = AtomicBool::new(!cancel_after_spawn);
            let arguments = [
                OsString::from("--exact"),
                OsString::from(CHILD_TIMEOUT),
                OsString::from("--nocapture"),
            ];
            let result = run_checked(
                &checked,
                fixture.run_dir(),
                &mut budget,
                |limits, record_spawn| {
                    run_bounded_observing_spawn(
                        checked.executable(),
                        &arguments,
                        fixture.run_dir(),
                        limits,
                        &interrupted,
                        &mut || {
                            record_spawn();
                            interrupted.store(true, Ordering::SeqCst);
                        },
                    )
                },
            )
            .unwrap();
            assert!(result.interrupted());
            assert_eq!(result.exit_status().is_some(), cancel_after_spawn);
            assert_eq!(budget.launch_count(), 1, "the reservation remains consumed");
            assert_eq!(budget.spawned_child_count(), u64::from(cancel_after_spawn));
            assert!(budget.is_poisoned());
            assert!(budget.admit_launch().is_err());
        }
    }

    #[test]
    fn attempt_budget_enforces_checked_bytes_call_inventory_and_permanent_stop() {
        let limits = test_limits(4_096, 1_024, 1);
        let mut oversized = AttemptBudget::try_new(&limits).expect("synthetic budget begins valid");
        assert!(oversized
            .reserve_artifact(limits.artifact_byte_cap() + 1)
            .is_err());
        assert!(oversized.is_poisoned());
        let mut bytes = AttemptBudget::try_new(&limits).expect("synthetic budget begins valid");
        let whole_artifacts = limits.attempt_byte_cap() / limits.artifact_byte_cap();
        for _ in 0..whole_artifacts {
            bytes
                .reserve_artifact(limits.artifact_byte_cap())
                .expect("bounded per-artifact reservation fits the aggregate cap");
        }
        let remainder = limits.attempt_byte_cap() % limits.artifact_byte_cap();
        if remainder != 0 {
            bytes
                .reserve_artifact(remainder)
                .expect("the final checked aggregate remainder fits");
        }
        assert_eq!(bytes.reserved_artifact_bytes(), limits.attempt_byte_cap());
        assert!(bytes.reserve_artifact(1).is_err());
        assert!(bytes.is_poisoned());
        assert!(bytes.admit_launch().is_err());

        let mut calls = AttemptBudget::try_new(&limits).expect("synthetic budget begins valid");
        for _ in 0..limits.maximum_child_invocations() {
            calls
                .admit_launch()
                .expect("each declared invocation remains admissible");
        }
        assert!(calls.admit_launch().is_err());
        assert!(calls.is_poisoned());
        assert!(calls.admit_launch().is_err());
    }

    #[test]
    fn attempt_budget_reserves_a_bounded_summary_separately_from_case_artifacts() {
        let limits = RunLimits::new(
            dto::RunLimitsDto {
                per_child_wall_timeout_s: 1,
                total_attempt_wall_timeout_s: 2,
                term_grace_s: 1,
                post_kill_reap_s: 1,
                per_stream_byte_cap: 1,
                raw_byte_cap: 1,
                maximum_samples: 1,
                artifact_byte_cap: 1_024,
                attempt_byte_cap: 4_096,
                maximum_child_invocations: 756,
            },
            "readiness",
        )
        .expect("synthetic storage limits are valid");
        let mut budget = AttemptBudget::try_new(&limits).expect("synthetic budget begins valid");

        budget
            .reserve_summary(2_048)
            .expect("a bounded summary may exceed the one-case backstop");
        budget
            .reserve_artifact(1_024)
            .expect("a bounded ordinary artifact still fits");
        budget
            .reserve_artifact(1_024)
            .expect("the aggregate cap includes the prepared summary");
        assert_eq!(budget.reserved_artifact_bytes(), 4_096);
        assert!(budget.reserve_summary(1).is_err());
        assert!(budget.is_poisoned());

        let mut ordinary = AttemptBudget::try_new(&limits).expect("synthetic budget begins valid");
        assert!(ordinary.reserve_artifact(1_025).is_err());
        assert!(ordinary.is_poisoned());
    }

    #[test]
    fn attempt_budget_caps_child_timeout_to_the_remaining_attempt_deadline() {
        let limits = test_limits_with_total_timeout(1, 1);
        let started =
            NativeWallInstant(NativeWallInstant::now().unwrap().0 - Duration::from_millis(800));
        let mut budget = AttemptBudget::try_new_at_for_test(&limits, started)
            .expect("synthetic budget deadline is representable");
        let child_limits = budget
            .admit_launch()
            .expect("remaining attempt time admits one capped child");
        assert!(
            child_limits.per_child_wall_timeout() < Duration::from_millis(300),
            "the child timeout must be capped to the roughly 200ms remaining attempt time"
        );
        assert!(!child_limits.per_child_wall_timeout().is_zero());
    }

    #[test]
    fn bounded_child_missing_raw_retains_failure_streams_but_rejects_success() {
        let directory = test_directory("missing-raw-failure");
        let result = run_test_child(
            "cell_current::process::tests::child_without_raw_nonzero",
            &directory,
            &test_limits(4096, 1024, 1),
        )
        .unwrap();
        assert!(!result.exit_status().unwrap().success());
        assert!(result.raw_sha256().is_none());
        assert!(String::from_utf8_lossy(result.stdout()).contains("original child diagnostic"));
        assert!(String::from_utf8_lossy(result.stderr()).contains("failure without raw"));
        remove_test_directory(&directory);
        let directory = test_directory("missing-raw-success");
        let error = run_test_child(
            "cell_current::process::tests::child_without_raw_success",
            &directory,
            &test_limits(4096, 1024, 1),
        )
        .unwrap_err();
        assert!(error.to_string().contains("did not produce trace.raw"));
        remove_test_directory(&directory);
    }

    #[test]
    fn repository_probe_accepts_success_without_raw_but_refuses_a_trace() {
        for (child, expect_success) in [(CHILD_MISSING_RAW, true), (CHILD_SUCCESS, false)] {
            let directory = test_directory("repository-probe-output");
            let arguments = [
                OsString::from("--exact"),
                OsString::from(child),
                OsString::from("--nocapture"),
            ];
            let result = run_bounded_observing_spawn_output(
                &std::env::current_exe().unwrap(),
                &arguments,
                &directory,
                &test_limits(4096, 1024, 5).for_acceptance_code_probe(),
                &AtomicBool::new(false),
                &mut || {},
                ProcessOutput::RepositoryProbe,
            );
            if expect_success {
                let result = result.expect("a repository probe does not generate simulator raw");
                assert!(result.exit_status().unwrap().success());
                assert!(result.raw_sha256().is_none());
                assert!(String::from_utf8_lossy(result.stdout())
                    .contains("child exited without raw output"));
            } else {
                assert!(result
                    .unwrap_err()
                    .to_string()
                    .contains("unexpected raw output"));
            }
            remove_test_directory(&directory);
        }
    }

    #[test]
    fn repository_probe_retains_the_shared_stream_bound() {
        let directory = test_directory("repository-probe-overflow");
        let arguments = [
            OsString::from("--exact"),
            OsString::from(CHILD_OUTPUT_OVERFLOW),
            OsString::from("--nocapture"),
        ];
        let error = run_bounded_observing_spawn_output(
            &std::env::current_exe().unwrap(),
            &arguments,
            &directory,
            &test_limits(32, 1024, 5),
            &AtomicBool::new(false),
            &mut || {},
            ProcessOutput::RepositoryProbe,
        )
        .unwrap_err();
        assert!(error.to_string().contains("stdout"));
        remove_test_directory(&directory);
    }

    #[test]
    fn acceptance_code_probes_read_the_repository_without_simulator_output() {
        // Other tests generate files in the developer checkout. Exercise the
        // fixed commands against an owned, clean fixture with bounded output.
        let repository = test_directory("repository-fixture");
        fs::create_dir_all(repository.join("src/cell_current")).unwrap();
        fs::write(
            repository.join("src/cell_current/process.rs"),
            b"// synthetic\n",
        )
        .unwrap();
        fs::write(repository.join(".gitignore"), b"/probe-*/\n").unwrap();
        let setup = |arguments: &[&str]| {
            let result = Command::new("/usr/bin/git")
                .args([
                    "-c",
                    "core.hooksPath=/dev/null",
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "user.name=Software test",
                    "-c",
                    "user.email=software@example.invalid",
                ])
                .args(arguments)
                .current_dir(&repository)
                .env_clear()
                .env("HOME", &repository)
                .env("PATH", "/usr/bin:/bin")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "owned Git fixture setup failed: {:?}",
                result.stderr
            );
        };
        setup(&["init", "--quiet", "--template="]);
        setup(&["add", "--", ".gitignore", "src/cell_current/process.rs"]);
        setup(&[
            "commit",
            "--quiet",
            "-m",
            "Synthetic repository probe fixture",
        ]);
        for probe in [
            AcceptanceCodeProbe::Head,
            AcceptanceCodeProbe::Status,
            AcceptanceCodeProbe::BuildFiles,
        ] {
            let directory = repository.join(format!(
                "probe-{}",
                match probe {
                    AcceptanceCodeProbe::Head => "head",
                    AcceptanceCodeProbe::Status => "status",
                    AcceptanceCodeProbe::BuildFiles => "files",
                }
            ));
            fs::create_dir(&directory).unwrap();
            let bytes = acceptance_code_probe(
                &repository,
                &directory,
                probe,
                &test_limits(4096, 1024, 5),
                &AtomicBool::new(false),
            )
            .expect("the fixed read-only Git operation needs no simulator trace");
            match probe {
                AcceptanceCodeProbe::Head => {
                    assert_eq!(bytes.len(), 41);
                    assert_eq!(bytes[40], b'\n');
                    assert!(bytes[..40].iter().all(u8::is_ascii_hexdigit));
                }
                AcceptanceCodeProbe::BuildFiles => assert!(bytes
                    .split(|b| *b == 0)
                    .any(|path| path == b"src/cell_current/process.rs")),
                AcceptanceCodeProbe::Status => assert!(bytes.is_empty()),
            }
            assert!(!directory.join(RAW_FILE_NAME).exists());
            remove_test_directory(&directory);
        }
        remove_test_directory(&repository);
    }

    #[test]
    fn repository_probe_failures_name_their_cause() {
        use std::os::unix::process::ExitStatusExt;
        let ok = ExitStatus::from_raw(0);
        let mut quiet = ProcessResult::synthetic_completion(Some(ok), false, false, false, None);
        quiet.stderr.clear();
        assert_eq!(probe_failure_reason(&quiet), None);
        // Any stderr still fails; its bounded, escaped text is kept.
        let mut noisy = quiet.clone();
        noisy.stderr = b"warning: \x1b".to_vec();
        noisy.stderr.extend(std::iter::repeat_n(b'x', 300));
        let reason = probe_failure_reason(&noisy).unwrap();
        assert!(reason.starts_with("wrote 310 stderr bytes: warning: \\x1b"));
        assert!(reason.len() < 260);
        for (result, expected) in [
            (
                ProcessResult::synthetic_completion(Some(ok), true, false, false, None),
                "timed out",
            ),
            (
                ProcessResult::synthetic_completion(Some(ok), false, true, false, None),
                "was interrupted",
            ),
            (
                ProcessResult::synthetic_completion(Some(ok), false, false, true, None),
                "required SIGKILL",
            ),
            (
                ProcessResult::synthetic_completion(Some(ok), false, false, false, Some("pipe")),
                "stream cleanup failed (pipe)",
            ),
            (
                ProcessResult::synthetic_completion(
                    Some(ExitStatus::from_raw(128 << 8)),
                    false,
                    false,
                    false,
                    None,
                ),
                "exited with",
            ),
            (
                ProcessResult::synthetic_completion(None, false, false, false, None),
                "exited with None",
            ),
        ] {
            assert!(
                probe_failure_reason(&result).unwrap().starts_with(expected),
                "{expected}"
            );
        }
    }

    #[test]
    fn bounded_child_missing_raw_retains_cancellation_status_and_streams() {
        let directory = test_directory("missing-raw-cancel");
        let interrupted = AtomicBool::new(false);
        let result = std::thread::scope(|scope| {
            let handle = scope.spawn(|| {
                run_test_child_with_interrupted(
                    "cell_current::process::tests::child_without_raw_wait",
                    &directory,
                    &test_limits(4096, 1024, 2),
                    &interrupted,
                )
            });
            wait_for_test_file(&directory.join("child.ready"), "child before cancellation");
            interrupted.store(true, Ordering::SeqCst);
            handle.join().unwrap().unwrap()
        });
        assert!(result.interrupted());
        assert!(result.exit_status().is_some());
        assert!(result.raw_sha256().is_none());
        assert!(String::from_utf8_lossy(result.stdout()).contains("cancelled child diagnostic"));
        remove_test_directory(&directory);
    }

    #[test]
    fn child_without_raw_nonzero() {
        if !is_selected_child("cell_current::process::tests::child_without_raw_nonzero") {
            return;
        }
        println!("original child diagnostic");
        panic!("failure without raw");
    }

    #[test]
    fn child_without_raw_success() {
        if !is_selected_child("cell_current::process::tests::child_without_raw_success") {
            return;
        }
        println!("successful child without required output");
    }

    #[test]
    fn child_without_raw_wait() {
        if !is_selected_child("cell_current::process::tests::child_without_raw_wait") {
            return;
        }
        println!("cancelled child diagnostic");
        std::io::stdout().flush().unwrap();
        fs::write("child.ready", b"ready").unwrap();
        thread::sleep(Duration::from_secs(5));
    }

    #[test]
    fn bounded_child_captures_regular_raw_output_and_exit_status() {
        let directory = test_directory("success");
        let result = run_test_child(CHILD_SUCCESS, &directory, &test_limits(1_024, 1_024, 1))
            .expect("the marked child completes");

        assert!(result.exit_status().expect("child started").success());
        assert!(
            result
                .stdout()
                .windows(b"child stdout\n".len())
                .any(|bytes| bytes == b"child stdout\n"),
            "the bounded runner retains child stdout"
        );
        assert_eq!(result.stderr(), b"");
        assert!(result.raw_sha256().is_some());
        assert!(!result.timed_out());
        assert!(!result.interrupted());
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_preserves_a_nonzero_exit_after_raw_capture() {
        let directory = test_directory("nonzero");
        let result = run_test_child(CHILD_NONZERO, &directory, &test_limits(4_096, 1_024, 1))
            .expect("a nonzero child is an observed result");

        assert!(!result.exit_status().expect("child started").success());
        assert!(result.raw_sha256().is_some());
        assert!(!result.timed_out());
        assert!(!result.interrupted());
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_timeout_terminates_the_owned_process_group() {
        let directory = test_directory("timeout");
        let result = run_test_child(CHILD_TIMEOUT, &directory, &test_limits(1_024, 1_024, 1))
            .expect("timed-out child is collected after bounded cleanup");

        assert!(result.timed_out());
        assert!(!result.interrupted());
        assert!(result.raw_sha256().is_some());
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_allows_cooperative_sigterm_before_escalation() {
        let directory = test_directory("term-trap");
        let result = run_test_child(CHILD_TERM_TRAP, &directory, &test_limits(1_024, 1_024, 1))
            .expect("cooperative SIGTERM child is collected");

        assert!(result.timed_out());
        assert!(!result.required_sigkill());
        assert_eq!(fs::read(directory.join("term-handled")).unwrap(), b"term");
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_escalates_sigterm_resistance_to_sigkill() {
        let directory = test_directory("term-resistant");
        let result = run_test_child(
            CHILD_TERM_RESISTANT,
            &directory,
            &test_limits(1_024, 1_024, 1),
        )
        .expect("SIGKILL-cleaned child is collected");

        assert!(result.timed_out());
        assert!(result.required_sigkill());
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_rejects_stdout_overflow() {
        let directory = test_directory("stdout-overflow");
        let error = run_test_child(
            CHILD_OUTPUT_OVERFLOW,
            &directory,
            &test_limits(32, 1_024, 1),
        )
        .expect_err("capped stdout overflow is not accepted");

        assert!(error.to_string().contains("stdout"));
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_rejects_stderr_overflow() {
        let directory = test_directory("stderr-overflow");
        let error = run_test_child(
            CHILD_STDERR_OVERFLOW,
            &directory,
            &test_limits(32, 1_024, 1),
        )
        .expect_err("capped stderr overflow is not accepted");

        assert!(error.to_string().contains("stderr"));
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_reader_stops_an_overflowing_live_child_without_waiting_for_timeout() {
        let directory = test_directory("continuous-stdout-overflow");
        let started = Instant::now();
        let error = run_test_child(
            CHILD_CONTINUOUS_OUTPUT_OVERFLOW,
            &directory,
            &test_limits(32, 1_024, 1),
        )
        .expect_err("live stdout overflow is rejected");

        assert!(error.to_string().contains("stdout"));
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "reader overflow must stop the owned child before its full one-second timeout"
        );
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_rejects_raw_file_overflow_while_it_is_running() {
        let directory = test_directory("raw-overflow");
        let error = run_test_child(CHILD_RAW_OVERFLOW, &directory, &test_limits(1_024, 32, 1))
            .expect_err("raw file overflow triggers bounded cleanup");

        assert!(error.to_string().contains("trace.raw"));
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_rejects_a_raw_file_symlink_while_it_is_running() {
        let directory = test_directory("raw-symlink");
        let error = run_test_child(CHILD_RAW_SYMLINK, &directory, &test_limits(1_024, 1_024, 1))
            .expect_err("a raw-file symlink is not accepted from the child");

        assert!(error.to_string().contains("regular non-symlink"));
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_rejects_a_successful_exit_without_raw_output() {
        let directory = test_directory("missing-raw");
        let error = run_test_child(CHILD_MISSING_RAW, &directory, &test_limits(1_024, 1_024, 1))
            .expect_err("a successful exit without raw output is incomplete");

        assert!(error.to_string().contains("did not produce trace.raw"));
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_honors_an_interruption_after_spawn() {
        let directory = test_directory("interruption");
        let interrupted = Arc::new(AtomicBool::new(false));
        let trigger = {
            let interrupted = Arc::clone(&interrupted);
            let ready = directory.join("interruption.ready");
            thread::spawn(move || {
                wait_for_test_file(&ready, "interruption child readiness");
                interrupted.store(true, Ordering::SeqCst);
            })
        };

        let result = run_test_child_with_interrupted(
            CHILD_INTERRUPTION,
            &directory,
            &test_limits(1_024, 1_024, 1),
            &interrupted,
        )
        .expect("an interrupted child is collected after bounded cleanup");
        trigger.join().expect("interruption trigger completed");

        assert!(result.interrupted());
        assert!(!result.timed_out());
        assert!(result.raw_sha256().is_some());
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_cleans_a_live_descendant_after_its_wrapper_exits() {
        let directory = test_directory("live-descendant");
        let result = run_test_child(
            CHILD_LIVE_DESCENDANT_WRAPPER,
            &directory,
            &test_limits(1_024, 1_024, 1),
        )
        .expect("the direct wrapper result is preserved after descendant cleanup");
        let descendant = read_recorded_pid(&directory.join("live-descendant.pid"));

        assert!(result.exit_status().expect("wrapper started").success());
        assert!(!result.timed_out());
        assert!(!result.interrupted());
        assert!(result.required_sigkill());
        wait_for_process_absence(descendant, "live descendant after runner cleanup");
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_rejects_an_escaped_pipe_holder_without_signaling_it() {
        let directory = test_directory("escaped-pipe-holder");
        let started = Instant::now();
        let outcome = run_test_child(
            CHILD_ESCAPED_PIPE_WRAPPER,
            &directory,
            &test_limits(1_024, 1_024, 1),
        );
        let escaped = read_recorded_pid(&directory.join("escaped-pipe.pid"));
        let runner_signaled_escaped_child = directory.join("escaped-pipe-signaled").exists();
        terminate_recorded_process(escaped, "escaped pipe holder after test cleanup");
        let result = outcome.expect("retain bounded facts from the incomplete child");

        assert!(
            started.elapsed() < Duration::from_secs(3),
            "reader cleanup remains bounded when an escaped child retains a pipe"
        );
        assert!(result
            .stream_cleanup_error()
            .expect("an escaped pipe holder leaves incomplete output")
            .contains("pipe remained open"));
        assert!(result.exit_status().unwrap().success());
        assert!(result.raw_sha256().is_some());
        assert!(!result.stdout().is_empty());
        assert!(read_checked_native_raw(&directory, &result, 1_024).is_err());
        assert!(
            !runner_signaled_escaped_child,
            "the runner must not signal an escaped, unrelated process group"
        );
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_stops_and_joins_a_continuous_escaped_writer() {
        let directory = test_directory("escaped-writer");
        let started = Instant::now();
        let outcome = run_test_child(
            CHILD_ESCAPED_WRITER_WRAPPER,
            &directory,
            &test_limits(32, 1_024, 1),
        );
        let escaped = read_recorded_pid(&directory.join("escaped-writer.pid"));
        let runner_signaled_escaped_child = directory.join("escaped-writer-signaled").exists();
        terminate_recorded_process(escaped, "escaped writer after test cleanup");
        let error = outcome.expect_err("an escaped continuous writer leaves incomplete output");

        assert!(
            started.elapsed() < Duration::from_millis(500),
            "reader stop and join remain bounded while an escaped child keeps writing"
        );
        assert!(
            error.to_string().contains("stdout")
                || error.to_string().contains("pipe remained open"),
            "the escaped writer is rejected through bounded stream handling"
        );
        assert!(
            !runner_signaled_escaped_child,
            "the runner must not signal the escaped writer's unrelated process group"
        );
        remove_test_directory(&directory);
    }

    #[test]
    fn process_reader_observes_eof_available_when_stop_is_requested() {
        struct PausedRead {
            inner: UnixStream,
            pause: Option<(Arc<std::sync::Barrier>, Arc<std::sync::Barrier>)>,
        }
        impl Read for PausedRead {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                let result = self.inner.read(buffer);
                if let Some((entered, resume)) = self.pause.take() {
                    assert!(result
                        .as_ref()
                        .is_err_and(|e| e.kind() == io::ErrorKind::WouldBlock));
                    entered.wait();
                    resume.wait();
                }
                result
            }
        }
        impl AsRawFd for PausedRead {
            fn as_raw_fd(&self) -> i32 {
                self.inner.as_raw_fd()
            }
        }
        let (inner, writer) = UnixStream::pair().unwrap();
        let entered = Arc::new(std::sync::Barrier::new(2));
        let resume = Arc::new(std::sync::Barrier::new(2));
        let reader = spawn_process_reader(
            PausedRead {
                inner,
                pause: Some((Arc::clone(&entered), Arc::clone(&resume))),
            },
            1_024,
        )
        .unwrap();
        entered.wait();
        drop(writer);
        reader.stop.store(true, Ordering::Release);
        resume.wait();
        assert!(
            finish_process_reader(reader, "stdout", Instant::now() + Duration::from_secs(1))
                .expect("EOF must be checked after a stop request")
                .is_empty()
        );
    }

    #[test]
    fn process_reader_stops_and_joins_after_continuous_successful_reads() {
        let (reader_stream, mut writer_stream) =
            UnixStream::pair().expect("create an owned stream pair");
        writer_stream
            .set_nonblocking(true)
            .expect("writer stream can be nonblocking");
        let writer_stop = Arc::new(AtomicBool::new(false));
        let writer_stop_worker = Arc::clone(&writer_stop);
        let writer = thread::spawn(move || {
            let bytes = [b'x'; 256];
            while !writer_stop_worker.load(Ordering::Acquire) {
                match writer_stream.write(&bytes) {
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::yield_now(),
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::BrokenPipe
                                | io::ErrorKind::NotConnected
                                | io::ErrorKind::ConnectionReset
                        ) =>
                    {
                        break;
                    }
                    Err(error) => panic!("continuous writer failed: {error}"),
                }
            }
        });
        let successful_reads = Arc::new(AtomicUsize::new(0));
        let reader = spawn_process_reader(
            ObservedReader {
                inner: reader_stream,
                successful_reads: Arc::clone(&successful_reads),
            },
            1_000_000,
        )
        .expect("start a bounded reader");
        let readiness_deadline = Instant::now() + Duration::from_secs(1);
        while successful_reads.load(Ordering::Acquire) == 0 {
            assert!(
                Instant::now() < readiness_deadline,
                "reader should observe a successful stream read before it is stopped"
            );
            thread::yield_now();
        }

        let started = Instant::now();
        reader.stop.store(true, Ordering::Release);
        let error =
            finish_process_reader(reader, "stdout", Instant::now() + Duration::from_secs(1))
                .expect_err("a stopped reader with a writer-held pipe is incomplete");
        writer_stop.store(true, Ordering::Release);
        writer.join().expect("continuous writer stopped");

        assert!(
            started.elapsed() < Duration::from_secs(1),
            "a reader joins within its fixed deadline despite continuous successful reads"
        );
        assert!(error.to_string().contains("pipe remained open"));
    }

    #[test]
    fn pre_recorded_interruption_does_not_spawn_the_target() {
        let directory = test_directory("pre-interrupted");
        let interrupted = AtomicBool::new(true);
        let result = run_bounded(
            &directory.join("does-not-exist"),
            &[],
            &directory,
            &test_limits(1_024, 1_024, 1),
            &interrupted,
        )
        .expect("pre-recorded interruption is an unstarted result");

        assert!(result.interrupted());
        assert!(result.exit_status().is_none());
        assert!(result.raw_sha256().is_none());
        remove_test_directory(&directory);
    }

    #[test]
    fn missing_executable_is_rejected_before_any_child_result_exists() {
        let directory = test_directory("missing-executable");
        let error = run_bounded(
            &directory.join("does-not-exist"),
            &[],
            &directory,
            &test_limits(1_024, 1_024, 1),
            &AtomicBool::new(false),
        )
        .expect_err("a missing executable cannot become a child result");

        assert!(error
            .to_string()
            .contains("could not spawn native process group"));
        assert!(!directory.join(RAW_FILE_NAME).exists());
        remove_test_directory(&directory);
    }

    #[test]
    fn bounded_child_environment_clears_parent_markers_and_credentials() {
        let directory = test_directory("environment");
        let output = run_parent_environment_helper(PARENT_ENVIRONMENT_HELPER, &directory);

        assert!(
            output.status.success(),
            "parent helper failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        remove_test_directory(&directory);
    }

    #[test]
    fn environment_regression_without_env_clear_is_detected_by_the_child() {
        let directory = test_directory("environment-without-clear");
        let output =
            run_parent_environment_helper(PARENT_ENVIRONMENT_HELPER_WITHOUT_CLEAR, &directory);

        assert!(
            output.status.success(),
            "parent helper did not detect the missing env_clear: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        remove_test_directory(&directory);
    }

    #[test]
    fn process_group_refuses_signals_after_the_leader_identity_is_released() {
        let mut control = FakeProcessGroupControl::new();
        control.leader_retained = false;
        let identity = ProcessGroupIdentity::new(41);

        let error = signal_process_group_with_control(&mut control, identity, libc::SIGTERM)
            .expect_err("released leader identity cannot authorize a group signal");

        assert!(error.to_string().contains("leader release"));
        assert!(control.group_signals.is_empty());
    }

    #[test]
    fn process_group_permission_denied_fails_closed_without_a_pid_fallback() {
        let mut control = FakeProcessGroupControl::new();
        control.group_signal_results.push_back(Some(libc::EPERM));
        control.member_snapshots.push_back(vec![
            ProcessGroupMember {
                state: ProcessGroupMemberState::Zombie,
            },
            ProcessGroupMember {
                state: ProcessGroupMemberState::Live,
            },
        ]);
        let identity = ProcessGroupIdentity::new(43);

        let error = signal_process_group_with_control(&mut control, identity, libc::SIGTERM)
            .expect_err("permission denial does not authorize numeric PID fallback");

        assert!(error.to_string().contains("refusing unsafe PID fallback"));
        assert_eq!(control.group_signals, vec![libc::SIGTERM]);
        assert_eq!(control.member_queries, 1);
    }

    #[test]
    fn real_exited_leader_group_cleanup_succeeds() {
        use std::os::unix::process::CommandExt;
        // On macOS a group signal to only an exited, unreaped leader fails
        // with EPERM; cleanup must still finish without a PID fallback.
        let child = Command::new("/usr/bin/true")
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = i32::try_from(child.id()).unwrap();
        let mut leader = UnreapedLeader::new(child, pid);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !leader.observe_exit_unreaped().unwrap() {
            assert!(Instant::now() < deadline, "test child did not exit");
            std::thread::sleep(Duration::from_millis(5));
        }
        let (status, required_sigkill) =
            terminate_process_group(&mut leader, &test_limits(4096, 1024, 5)).unwrap();
        assert!(status.success() && !required_sigkill);
    }

    #[test]
    fn permission_denied_for_only_the_retained_zombie_leader_means_nothing_to_signal() {
        for snapshot in [
            vec![ProcessGroupMember {
                state: ProcessGroupMemberState::Zombie,
            }],
            Vec::new(),
        ] {
            let mut control = FakeProcessGroupControl::new();
            control.group_signal_results.push_back(Some(libc::EPERM));
            control.member_snapshots.push_back(snapshot);
            signal_process_group_with_control(
                &mut control,
                ProcessGroupIdentity::new(44),
                libc::SIGKILL,
            )
            .unwrap();
            assert_eq!(control.group_signals, vec![libc::SIGKILL]);
            assert_eq!(control.member_queries, 1);
        }
        // A released leader no longer pins the group, so nothing is signalled.
        let mut control = FakeProcessGroupControl::new();
        control.leader_retained = false;
        control.group_signal_results.push_back(Some(libc::EPERM));
        assert!(signal_process_group_with_control(
            &mut control,
            ProcessGroupIdentity::new(45),
            libc::SIGKILL
        )
        .is_err());
        assert!(control.group_signals.is_empty());
    }

    #[test]
    fn process_group_cleanup_waits_for_term_then_escalates_to_sigkill() {
        let mut control = FakeProcessGroupControl::new();
        control.member_snapshots.extend([
            vec![ProcessGroupMember {
                state: ProcessGroupMemberState::Live,
            }],
            vec![ProcessGroupMember {
                state: ProcessGroupMemberState::Live,
            }],
            Vec::new(),
        ]);
        let identity = ProcessGroupIdentity::new(47);

        let required_sigkill = terminate_process_group_with_control(
            &mut control,
            identity,
            Duration::from_millis(5),
            Duration::from_millis(5),
        )
        .expect("fake process group reaches bounded quiescence");

        assert!(required_sigkill);
        assert_eq!(control.group_signals, vec![libc::SIGTERM, libc::SIGKILL]);
    }

    #[test]
    fn process_group_cleanup_reports_a_bounded_failure_after_sigkill() {
        let mut control = FakeProcessGroupControl::new();
        control.member_snapshots.extend(std::iter::repeat_n(
            vec![ProcessGroupMember {
                state: ProcessGroupMemberState::Live,
            }],
            8,
        ));
        let identity = ProcessGroupIdentity::new(53);

        let error = terminate_process_group_with_control(
            &mut control,
            identity,
            Duration::from_millis(5),
            Duration::from_millis(5),
        )
        .expect_err("a surviving group remains an error after the cleanup deadline");

        assert!(error.to_string().contains("remained live after SIGKILL"));
        assert_eq!(control.group_signals, vec![libc::SIGTERM, libc::SIGKILL]);
    }

    #[test]
    fn process_group_signal_failures_do_not_enter_an_unbounded_cleanup_loop() {
        let identity = ProcessGroupIdentity::new(59);
        let mut term_failure = FakeProcessGroupControl::new();
        term_failure.group_signal_results.push_back(Some(libc::EIO));
        let term_started = term_failure.now;

        let term_error = terminate_process_group_with_control(
            &mut term_failure,
            identity,
            Duration::from_millis(5),
            Duration::from_millis(5),
        )
        .expect_err("a TERM failure is a bounded cleanup error");

        assert!(term_error.to_string().contains("could not signal"));
        assert_eq!(term_failure.group_signals, vec![libc::SIGTERM]);
        assert_eq!(term_failure.now, term_started);

        let mut sigkill_failure = FakeProcessGroupControl::new();
        sigkill_failure.member_snapshots.extend(std::iter::repeat_n(
            vec![ProcessGroupMember {
                state: ProcessGroupMemberState::Live,
            }],
            2,
        ));
        sigkill_failure
            .group_signal_results
            .extend([None, Some(libc::EIO)]);
        let sigkill_started = sigkill_failure.now;

        let sigkill_error = terminate_process_group_with_control(
            &mut sigkill_failure,
            identity,
            Duration::from_millis(5),
            Duration::from_millis(5),
        )
        .expect_err("a SIGKILL failure is a bounded cleanup error");

        assert!(sigkill_error.to_string().contains("could not signal"));
        assert_eq!(
            sigkill_failure.group_signals,
            vec![libc::SIGTERM, libc::SIGKILL]
        );
        assert!(
            sigkill_failure.now - sigkill_started <= Duration::from_millis(5),
            "SIGKILL failure consumes only the configured TERM grace"
        );
    }

    #[test]
    fn child_success() {
        if !is_selected_child(CHILD_SUCCESS) {
            return;
        }
        write_raw();
        print!("child stdout\n");
    }

    #[test]
    fn child_nonzero() {
        if !is_selected_child(CHILD_NONZERO) {
            return;
        }
        write_raw();
        panic!("planned nonzero child");
    }

    #[test]
    fn child_timeout() {
        if !is_selected_child(CHILD_TIMEOUT) {
            return;
        }
        write_raw();
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_term_trap() {
        if !is_selected_child(CHILD_TERM_TRAP) {
            return;
        }
        write_raw();
        let handled = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register(libc::SIGTERM, Arc::clone(&handled))
            .expect("child registers SIGTERM flag");
        while !handled.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::write("term-handled", b"term").expect("child records cooperative signal");
    }

    #[test]
    fn child_term_resistant() {
        if !is_selected_child(CHILD_TERM_RESISTANT) {
            return;
        }
        write_raw();
        // SAFETY: this marked, disposable child deliberately exercises SIGKILL escalation.
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_output_overflow() {
        if !is_selected_child(CHILD_OUTPUT_OVERFLOW) {
            return;
        }
        write_raw();
        print!("{}", "x".repeat(128));
    }

    #[test]
    fn child_stderr_overflow() {
        if !is_selected_child(CHILD_STDERR_OVERFLOW) {
            return;
        }
        write_raw();
        eprint!("{}", "x".repeat(128));
    }

    #[test]
    fn child_continuous_output_overflow() {
        if !is_selected_child(CHILD_CONTINUOUS_OUTPUT_OVERFLOW) {
            return;
        }
        write_raw();
        print!("{}", "x".repeat(128));
        std::io::stdout()
            .flush()
            .expect("child flushes overflowing stdout");
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_raw_overflow() {
        if !is_selected_child(CHILD_RAW_OVERFLOW) {
            return;
        }
        fs::write("trace.raw", vec![b'x'; 128]).expect("child writes oversized raw file");
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_raw_symlink() {
        if !is_selected_child(CHILD_RAW_SYMLINK) {
            return;
        }
        fs::write("raw-target", b"synthetic raw\n").expect("child writes symlink target");
        symlink("raw-target", "trace.raw").expect("child writes raw-file symlink");
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_missing_raw() {
        if !is_selected_child(CHILD_MISSING_RAW) {
            return;
        }
        print!("child exited without raw output\n");
    }

    #[test]
    fn child_interruption() {
        if !is_selected_child(CHILD_INTERRUPTION) {
            return;
        }
        write_raw();
        fs::write("interruption.ready", b"ready").expect("child records interruption readiness");
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_live_descendant_wrapper() {
        if !is_selected_child(CHILD_LIVE_DESCENDANT_WRAPPER) {
            return;
        }
        write_raw();
        spawn_test_grandchild(CHILD_LIVE_DESCENDANT, false);
        wait_for_test_file(
            Path::new("live-descendant.ready"),
            "live descendant readiness",
        );
    }

    #[test]
    fn child_live_descendant() {
        if !is_selected_child(CHILD_LIVE_DESCENDANT) {
            return;
        }
        // SAFETY: this marked disposable descendant exercises SIGKILL escalation.
        unsafe { libc::signal(libc::SIGTERM, libc::SIG_IGN) };
        fs::write("live-descendant.pid", format!("{}\n", std::process::id()))
            .expect("descendant records its PID");
        fs::write("live-descendant.ready", b"ready").expect("descendant records readiness");
        loop {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_escaped_pipe_wrapper() {
        if !is_selected_child(CHILD_ESCAPED_PIPE_WRAPPER) {
            return;
        }
        write_raw();
        spawn_test_grandchild(CHILD_ESCAPED_PIPE_DESCENDANT, true);
        wait_for_test_file(
            Path::new("escaped-pipe.ready"),
            "escaped pipe descendant readiness",
        );
    }

    #[test]
    fn child_escaped_pipe_descendant() {
        if !is_selected_child(CHILD_ESCAPED_PIPE_DESCENDANT) {
            return;
        }
        let signaled = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register(libc::SIGTERM, Arc::clone(&signaled))
            .expect("escaped descendant registers SIGTERM flag");
        fs::write("escaped-pipe.pid", format!("{}\n", std::process::id()))
            .expect("escaped descendant records its PID");
        fs::write("escaped-pipe.ready", b"ready").expect("escaped descendant records readiness");
        while !signaled.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::write("escaped-pipe-signaled", b"term")
            .expect("escaped descendant records test cleanup signal");
    }

    #[test]
    fn child_escaped_writer_wrapper() {
        if !is_selected_child(CHILD_ESCAPED_WRITER_WRAPPER) {
            return;
        }
        write_raw();
        spawn_test_grandchild(CHILD_ESCAPED_WRITER_DESCENDANT, true);
        wait_for_test_file(
            Path::new("escaped-writer.started"),
            "escaped writer readiness",
        );
    }

    #[test]
    fn child_escaped_writer_descendant() {
        if !is_selected_child(CHILD_ESCAPED_WRITER_DESCENDANT) {
            return;
        }
        let signaled = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register(libc::SIGTERM, Arc::clone(&signaled))
            .expect("escaped writer registers SIGTERM flag");
        fs::write("escaped-writer.pid", format!("{}\n", std::process::id()))
            .expect("escaped writer records its PID");
        fs::write("escaped-writer.ready", b"ready").expect("escaped writer records readiness");
        let mut stdout = std::io::stdout();
        stdout
            .write_all(&[b'x'; 128])
            .expect("escaped writer emits an initial oversized chunk");
        stdout
            .flush()
            .expect("escaped writer flushes its first chunk");
        fs::write("escaped-writer.started", b"started")
            .expect("escaped writer records active output");
        while !signaled.load(Ordering::SeqCst) {
            match stdout.write_all(&[b'x'; 128]) {
                Ok(()) => {
                    let _ = stdout.flush();
                }
                Err(_) => thread::sleep(Duration::from_millis(5)),
            }
        }
        fs::write("escaped-writer-signaled", b"term")
            .expect("escaped writer records test cleanup signal");
    }

    #[test]
    fn parent_environment_helper() {
        if !is_selected_child(PARENT_ENVIRONMENT_HELPER) {
            return;
        }
        assert_eq!(std::env::var(PARENT_MARKER).as_deref(), Ok("present"));
        assert!(
            std::env::var_os(CREDENTIAL_SENTINEL).is_some(),
            "the parent helper must receive the harmless credential-shaped sentinel"
        );
        let result = run_test_child(
            CHILD_ENVIRONMENT_HELPER,
            Path::new("."),
            &test_limits(4_096, 1_024, 1),
        )
        .expect("clean child environment completes");
        assert!(result.exit_status().expect("child started").success());
    }

    #[test]
    fn parent_environment_helper_without_clear() {
        if !is_selected_child(PARENT_ENVIRONMENT_HELPER_WITHOUT_CLEAR) {
            return;
        }
        assert_eq!(std::env::var(PARENT_MARKER).as_deref(), Ok("present"));
        assert!(std::env::var_os(CREDENTIAL_SENTINEL).is_some());
        let executable = std::env::current_exe().expect("test executable path is available");
        let args = [
            OsString::from("--exact"),
            OsString::from(CHILD_ENVIRONMENT_HELPER),
            OsString::from("--nocapture"),
        ];
        let result = run_bounded_without_env_clear_for_test(
            &executable,
            &args,
            Path::new("."),
            &test_limits(4_096, 1_024, 1),
            &AtomicBool::new(false),
        )
        .expect("deliberately inherited child returns an observed nonzero result");
        assert!(
            !result.exit_status().expect("child started").success(),
            "the child must reject the inherited parent environment"
        );
    }

    #[test]
    fn child_environment_helper() {
        if !is_selected_child(CHILD_ENVIRONMENT_HELPER) {
            return;
        }
        write_raw();
        assert!(std::env::var_os(PARENT_MARKER).is_none());
        assert!(std::env::var_os(CREDENTIAL_SENTINEL).is_none());
        let mut keys = std::env::vars_os()
            .map(|(key, _)| key.into_string().expect("child environment key is UTF-8"))
            .collect::<Vec<_>>();
        keys.sort();
        assert_eq!(keys, ["HOME", "LANG", "LC_ALL", "TMPDIR"]);
        let cwd = std::env::current_dir().unwrap();
        for (variable, private_name) in [("HOME", PRIVATE_HOME_NAME), ("TMPDIR", PRIVATE_TMP_NAME)]
        {
            let configured = PathBuf::from(std::env::var_os(variable).unwrap());
            assert_eq!(
                fs::canonicalize(configured).unwrap(),
                cwd.join(private_name)
            );
        }
    }

    #[test]
    fn bounded_child_private_environment_resolves_from_a_nested_relative_run_directory() {
        let directory = PathBuf::from(format!(
            "powerscope-cell-env-{}-{}",
            std::process::id(),
            TEST_DIRECTORY_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir(&directory).unwrap();
        let relative = directory.join("nested");
        fs::create_dir(&relative).unwrap();
        let result = run_test_child(
            CHILD_ENVIRONMENT_HELPER,
            &relative,
            &test_limits(4096, 1024, 2),
        )
        .unwrap();
        assert!(
            result.exit_status().unwrap().success(),
            "{}",
            String::from_utf8_lossy(result.stdout())
        );
        remove_test_directory(&directory);
    }

    const SIGNAL_PARENT: &str = "cell_current::process::tests::native_signal_parent_helper";
    const SIGNAL_CHILD: &str = "cell_current::process::tests::native_signal_child_helper";

    #[test]
    fn native_signal_cancellation_contains_the_separate_child_group() {
        let directory = test_directory("native-signal-cancellation");
        let result =
            run_test_child(SIGNAL_PARENT, &directory, &test_limits(16384, 1024, 8)).unwrap();
        assert!(
            result.exit_status().unwrap().success(),
            "{}",
            String::from_utf8_lossy(result.stdout())
        );
        remove_test_directory(&directory);
    }

    #[test]
    fn native_signal_parent_helper() {
        if !is_selected_child(SIGNAL_PARENT) {
            return;
        }
        write_raw();
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            let guard = NativeInterruptGuard::register().unwrap();
            let flag = guard.flag();
            let directory = PathBuf::from(format!("signal-{signal}"));
            fs::create_dir(&directory).unwrap();
            fs::write(directory.join("signal"), signal.to_string()).unwrap();
            let result = run_test_child_with_interrupted(
                SIGNAL_CHILD,
                &directory,
                &test_limits(4096, 1024, 2),
                &flag,
            )
            .unwrap();
            assert!(result.interrupted());
            let pid: i32 = fs::read_to_string(directory.join("pid"))
                .unwrap()
                .parse()
                .unwrap();
            // This is a read-only absence check for the group created by our bounded child.
            assert_eq!(unsafe { libc::kill(-pid, 0) }, -1);
            assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ESRCH));
            drop(guard);
            assert_eq!(
                Arc::strong_count(&flag),
                1,
                "all callbacks released their flag"
            );
        }
    }

    #[test]
    fn native_signal_child_helper() {
        if !is_selected_child(SIGNAL_CHILD) {
            return;
        }
        write_raw();
        fs::write("pid", std::process::id().to_string()).unwrap();
        let signal = fs::read_to_string("signal")
            .unwrap()
            .parse::<i32>()
            .unwrap();
        assert!(matches!(
            signal,
            libc::SIGINT | libc::SIGTERM | libc::SIGHUP
        ));
        // The selected disposable helper signals only its direct test parent.
        assert_eq!(unsafe { libc::kill(libc::getppid(), signal) }, 0);
        // Even a broken parent signal handler cannot leave this fake running indefinitely.
        thread::sleep(Duration::from_secs(1));
    }

    #[test]
    fn child_mutation_wait_nonzero() {
        if !is_selected_child(CHILD_MUTATION_WAIT_NONZERO) {
            return;
        }
        fs::write("mutation.ready", b"ready").expect("child records mutation readiness");
        wait_for_test_file(Path::new("mutation.done"), "identity mutation completion");
        write_raw();
        panic!("synthetic child exits nonzero after identity mutation");
    }

    fn run_test_child(
        child_name: &str,
        directory: &Path,
        limits: &RunLimits,
    ) -> Result<ProcessResult> {
        run_test_child_with_interrupted(child_name, directory, limits, &AtomicBool::new(false))
    }

    fn run_test_child_with_interrupted(
        child_name: &str,
        directory: &Path,
        limits: &RunLimits,
        interrupted: &AtomicBool,
    ) -> Result<ProcessResult> {
        let executable = std::env::current_exe().expect("test executable path is available");
        let args = [
            OsString::from("--exact"),
            OsString::from(child_name),
            OsString::from("--nocapture"),
        ];
        run_bounded(&executable, &args, directory, limits, interrupted)
    }

    fn run_parent_environment_helper(helper: &str, directory: &Path) -> std::process::Output {
        Command::new(std::env::current_exe().expect("test executable path is available"))
            .args(["--exact", helper, "--nocapture"])
            .current_dir(directory)
            .env(PARENT_MARKER, "present")
            .env(CREDENTIAL_SENTINEL, "harmless-test-sentinel")
            .output()
            .expect("parent helper launches")
    }

    #[derive(Debug, Clone, Copy)]
    enum IdentityTarget {
        Source,
        Tool,
        Deck,
    }

    impl IdentityTarget {
        fn label(self) -> &'static str {
            match self {
                Self::Source => "source",
                Self::Tool => "native executable",
                Self::Deck => DECK_FILE_NAME,
            }
        }
    }

    struct CheckedRunFixture {
        root: PathBuf,
        run_dir: PathBuf,
        source_root: PathBuf,
        executable: PathBuf,
        deck_sha256: Sha256,
        inputs: InputManifest,
    }

    struct R2StagingFixture {
        root: PathBuf,
        run_dir: PathBuf,
        source_root: PathBuf,
        inputs: InputManifest,
        profile: ReferenceProfile,
    }

    impl R2StagingFixture {
        fn new() -> Self {
            let root = test_directory("r2-staging");
            let source_root = root.join("candidate");
            let run_dir = root.join("run");
            fs::create_dir(&source_root).expect("create R2 candidate root");
            fs::create_dir(&run_dir).expect("create R2 run directory");
            for relative in R2_STAGE_SOURCE_PATHS {
                let source = Path::new(
                    ".superpowers/sdd/2026-08-28-cell-current-validation/native-source-candidate",
                )
                .join(relative);
                let destination = source_root.join(relative);
                fs::create_dir_all(
                    destination
                        .parent()
                        .expect("reviewed R2 source has a parent"),
                )
                .expect("create R2 candidate source parent");
                fs::copy(&source, &destination).unwrap_or_else(|error| {
                    panic!(
                        "copy reviewed R2 candidate source {}: {error}",
                        source.display()
                    )
                });
            }
            let manifest = fs::read("fixtures/cell-current/input-manifest-r2.json")
                .expect("R2 manifest fixture exists");
            let inputs = crate::cell_current::load_inputs(&manifest, &source_root)
                .expect("R2 manifest verifies the prepared candidate snapshot");
            let profile = crate::cell_current::parse_profile(
                &fs::read("fixtures/cell-current/reference-profile-r2-provisional.json")
                    .expect("R2 profile fixture exists"),
                &inputs,
            )
            .expect("R2 profile binds the exact R2 manifest bytes");
            Self {
                root,
                run_dir,
                source_root,
                inputs,
                profile,
            }
        }
    }

    impl Drop for R2StagingFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    impl CheckedRunFixture {
        fn new(label: &str) -> Self {
            let root = test_directory(label);
            let run_dir = root.join("run");
            let source_root = run_dir.join("snapshot");
            fs::create_dir(&run_dir).expect("create checked native run directory");
            fs::create_dir(&source_root).expect("create synthetic input snapshot");
            let source_files = synthetic_source_files();
            for (relative, bytes) in &source_files {
                fs::write(source_root.join(relative), bytes)
                    .expect("write synthetic snapshot file");
            }
            let executable = run_dir.join("fake-ngspice");
            fs::copy(
                std::env::current_exe().expect("test executable path is available"),
                &executable,
            )
            .expect("copy synthetic native child executable");
            #[cfg(unix)]
            fs::set_permissions(&executable, fs::Permissions::from_mode(0o700))
                .expect("make synthetic child executable");
            let deck = run_dir.join(DECK_FILE_NAME);
            let deck_bytes = b"* synthetic checked deck\n";
            fs::write(&deck, deck_bytes).expect("write synthetic deck");
            let ngspice = Ngspice::new(
                sha256_file(&executable, "synthetic executable hash"),
                "47".into(),
                "synthetic".into(),
                vec![
                    CompatibilitySetting::new("compatibility".into(), "all".into())
                        .expect("synthetic compatibility setting is valid"),
                ],
            )
            .expect("synthetic ngspice record is valid");
            let inputs = crate::cell_current::inputs::test_manifest_for_events()
                .with_test_checked_runtime(
                    synthetic_source_entries(&source_files),
                    ngspice,
                    InputSnapshot::new(source_root.clone()),
                );
            verify_snapshot_inputs(&inputs).expect("synthetic checked snapshot is valid");
            Self {
                root,
                run_dir,
                source_root,
                executable,
                deck_sha256: sha256_bytes(deck_bytes, "synthetic deck hash"),
                inputs,
            }
        }

        fn checked_inputs(&self) -> Result<CheckedRunInputs<'_>> {
            CheckedRunInputs::try_new(
                &self.inputs,
                &self.executable,
                &self.run_dir,
                self.deck_sha256.clone(),
            )
        }

        fn run_dir(&self) -> &Path {
            &self.run_dir
        }

        fn target_path(&self, target: IdentityTarget) -> PathBuf {
            match target {
                IdentityTarget::Source => self.source_root.join("cells.sp"),
                IdentityTarget::Tool => self.executable.clone(),
                IdentityTarget::Deck => self.run_dir.join(DECK_FILE_NAME),
            }
        }
    }

    impl Drop for CheckedRunFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn synthetic_source_files() -> Vec<(String, Vec<u8>)> {
        let mut cells = ".lib \"models.sp\"\n+ tt\n".to_owned();
        for (subcircuit, ports) in [
            ("sky130_fd_sc_hd__inv_1", "A VGND VNB VPB VPWR Y"),
            ("sky130_fd_sc_hd__nand2_1", "A B VGND VNB VPB VPWR Y"),
            ("sky130_fd_sc_hd__mux2_2", "A0 A1 S VGND VNB VPB VPWR X"),
            ("sky130_fd_sc_hd__clkbuf_16", "A VGND VNB VPB VPWR X"),
            ("sky130_fd_sc_hd__edfxtp_1", "CLK D DE VGND VNB VPB VPWR Q"),
        ] {
            cells.push_str(&format!(
                ".subckt {subcircuit} {ports}\n.ends {subcircuit}\n"
            ));
        }
        let liberty = (1..=24)
            .map(|line| format!("synthetic liberty line {line}\n"))
            .collect::<String>()
            .into_bytes();
        vec![
            ("cells.sp".into(), cells.into_bytes()),
            (
                "models.sp".into(),
                b".lib tt\n* synthetic TT model\n.endl tt\n".to_vec(),
            ),
            ("liberty.lib".into(), liberty),
        ]
    }

    fn synthetic_source_entries(files: &[(String, Vec<u8>)]) -> Vec<SourceEntry> {
        files
            .iter()
            .map(|(relative, bytes)| {
                let dependencies = if relative == "cells.sp" {
                    vec![
                        RelativePath::try_new("models.sp".into(), "synthetic dependency")
                            .expect("synthetic dependency path is valid"),
                    ]
                } else {
                    Vec::new()
                };
                SourceEntry::new(
                    RelativePath::try_new(relative.clone(), "synthetic source path")
                        .expect("synthetic source path is valid"),
                    sha256_bytes(bytes, "synthetic source hash"),
                    format!("https://example.invalid/{relative}"),
                    "synthetic".into(),
                    "Apache-2.0".into(),
                    None,
                    dependencies,
                )
                .expect("synthetic source record is valid")
            })
            .collect()
    }

    fn sha256_file(path: &Path, field: &str) -> Sha256 {
        sha256_bytes(&fs::read(path).expect("read synthetic checked file"), field)
    }

    fn sha256_bytes(bytes: &[u8], field: &str) -> Sha256 {
        Sha256::try_new(format!("{:x}", DigestSha256::digest(bytes)), field)
            .expect("synthetic SHA-256 is valid")
    }

    fn mutate_identity_target(fixture: &CheckedRunFixture, target: IdentityTarget) {
        fs::write(
            fixture.target_path(target),
            b"synthetic identity mutation\n",
        )
        .expect("mutate checked synthetic identity");
    }

    fn trigger_identity_mutation(
        fixture: &CheckedRunFixture,
        target: IdentityTarget,
    ) -> thread::JoinHandle<()> {
        let ready = fixture.run_dir.join("mutation.ready");
        let done = fixture.run_dir.join("mutation.done");
        let target_path = fixture.target_path(target);
        thread::spawn(move || {
            wait_for_checked_mutation_ready(&ready);
            fs::write(target_path, b"synthetic postlaunch identity mutation\n")
                .expect("mutate checked identity after child spawn");
            fs::write(done, b"done").expect("release checked child after identity mutation");
        })
    }

    fn wait_for_checked_mutation_ready(path: &Path) {
        // Match the test-only attempt allowance: identity hashing happens
        // before the child starts and can dominate under parallel test load.
        let deadline = Instant::now() + Duration::from_secs(60);
        while !path.is_file() {
            assert!(
                Instant::now() < deadline,
                "checked child mutation readiness did not appear before the bounded deadline"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn test_limits(per_stream_byte_cap: u64, raw_byte_cap: u64, timeout_s: u64) -> RunLimits {
        test_limits_with_values(per_stream_byte_cap, raw_byte_cap, timeout_s, timeout_s + 3)
    }

    fn test_limits_with_total_timeout(per_child_timeout_s: u64, total_timeout_s: u64) -> RunLimits {
        test_limits_with_values(4_096, 1_024, per_child_timeout_s, total_timeout_s)
    }

    fn test_limits_with_values(
        per_stream_byte_cap: u64,
        raw_byte_cap: u64,
        per_child_timeout_s: u64,
        total_timeout_s: u64,
    ) -> RunLimits {
        RunLimits::new(
            dto::RunLimitsDto {
                per_child_wall_timeout_s: per_child_timeout_s,
                total_attempt_wall_timeout_s: total_timeout_s,
                term_grace_s: 1,
                post_kill_reap_s: 1,
                per_stream_byte_cap,
                raw_byte_cap,
                maximum_samples: 100,
                artifact_byte_cap: 4_096,
                attempt_byte_cap: 1_000_000,
                maximum_child_invocations: 756,
            },
            "readiness",
        )
        .expect("test limits are valid")
    }

    fn test_directory(label: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "powerscope-cell-process-{}-{}-{}",
            std::process::id(),
            label,
            TEST_DIRECTORY_COUNTER.fetch_add(1, Ordering::SeqCst),
        ));
        fs::create_dir(&directory).expect("test directory is new");
        directory
    }

    fn remove_test_directory(directory: &Path) {
        fs::remove_dir_all(directory).expect("owned test directory is removed");
    }

    fn is_selected_child(name: &str) -> bool {
        std::env::args()
            .collect::<Vec<_>>()
            .windows(2)
            .any(|args| args[0] == "--exact" && args[1] == name)
    }

    fn write_raw() {
        fs::write("trace.raw", b"synthetic raw\n").expect("child writes raw trace");
    }

    fn spawn_test_grandchild(child_name: &str, detached: bool) {
        let executable = std::env::current_exe().expect("test executable path is available");
        let mut command = Command::new(executable);
        command
            .args(["--exact", child_name, "--nocapture"])
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit());
        if detached {
            // SAFETY: this disposable test grandchild intentionally creates a
            // separate process group to prove the runner leaves it untouched.
            unsafe {
                command.pre_exec(|| {
                    if libc::setsid() < 0 {
                        Err(io::Error::last_os_error())
                    } else {
                        Ok(())
                    }
                });
            }
        }
        command
            .spawn()
            .expect("wrapper starts the marked test grandchild");
    }

    fn wait_for_test_file(path: &Path, description: &str) {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !path.is_file() {
            assert!(
                Instant::now() < deadline,
                "{description} did not appear before the bounded deadline"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn read_recorded_pid(path: &Path) -> i32 {
        let raw = fs::read_to_string(path).expect("test child records a PID");
        let pid = raw
            .trim()
            .parse::<i32>()
            .expect("recorded child PID is a signed integer");
        assert!(pid > 0, "recorded test PID is positive");
        pid
    }

    fn wait_for_process_absence(pid: i32, description: &str) {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            // SAFETY: the PID came from a disposable test child, and signal
            // zero checks its existence without changing process state.
            let result = unsafe { libc::kill(pid, 0) };
            if result != 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{description} remained present after its bounded cleanup"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn terminate_recorded_process(pid: i32, description: &str) {
        // SAFETY: this is an escaped disposable test child identified by its
        // own recorded PID, after the runner has returned.
        let result = unsafe { libc::kill(pid, libc::SIGTERM) };
        if result != 0 {
            let error = io::Error::last_os_error();
            assert_eq!(
                error.raw_os_error(),
                Some(libc::ESRCH),
                "test cleanup could not signal escaped child: {error}"
            );
        }
        wait_for_process_absence(pid, description);
    }

    struct ObservedReader {
        inner: UnixStream,
        successful_reads: Arc<AtomicUsize>,
    }

    impl Read for ObservedReader {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let count = self.inner.read(buffer)?;
            if count > 0 {
                self.successful_reads.fetch_add(1, Ordering::Release);
            }
            Ok(count)
        }
    }

    impl AsRawFd for ObservedReader {
        fn as_raw_fd(&self) -> i32 {
            self.inner.as_raw_fd()
        }
    }

    struct FakeProcessGroupControl {
        now: Instant,
        group_signal_results: VecDeque<Option<i32>>,
        member_snapshots: VecDeque<Vec<ProcessGroupMember>>,
        group_signals: Vec<i32>,
        member_queries: usize,
        leader_retained: bool,
    }

    impl FakeProcessGroupControl {
        fn new() -> Self {
            Self {
                now: Instant::now(),
                group_signal_results: VecDeque::new(),
                member_snapshots: VecDeque::new(),
                group_signals: Vec::new(),
                member_queries: 0,
                leader_retained: true,
            }
        }
    }

    impl ProcessGroupControl for FakeProcessGroupControl {
        fn signal_group(&mut self, _identity: ProcessGroupIdentity, signal: i32) -> io::Result<()> {
            self.group_signals.push(signal);
            match self.group_signal_results.pop_front().flatten() {
                Some(errno) => Err(io::Error::from_raw_os_error(errno)),
                None => Ok(()),
            }
        }

        fn group_members(
            &mut self,
            _identity: ProcessGroupIdentity,
        ) -> Result<Vec<ProcessGroupMember>> {
            self.member_queries += 1;
            Ok(self.member_snapshots.pop_front().unwrap_or_default())
        }

        fn leader_is_retained(&self, _identity: ProcessGroupIdentity) -> bool {
            self.leader_retained
        }

        fn now(&self) -> Instant {
            self.now
        }

        fn sleep(&mut self, duration: Duration) {
            self.now += duration;
        }
    }
}
