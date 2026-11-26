// Exposes cell-current analysis while keeping implementation and evidence internals private.

mod acceptance;
mod acceptance_reference;
pub mod accepted;
mod calibration;
mod deck;
mod discontinuity;
mod events;
mod evidence;
#[cfg(test)]
mod evidence_sibling_tests;
mod full51_precision;
mod inputs;
mod metrics;
mod model;
mod native_acceptance;
mod pilot;
mod process;
mod recovery;
mod review;
mod trace;
mod types;
mod uneven_grid;
mod uneven_model;
mod uneven_rerun;
mod workflow;

pub use deck::render_deck;
pub use events::{
    cases, catalogue, expected_output, invocation_inventory, prepare, prepare_control,
    validate_invocation_inventory,
};
pub use inputs::{load_inputs, parse_inputs, parse_profile, verify_inputs, verify_snapshot_inputs};
pub use native_acceptance::{
    publish_native_full54_acceptance, verify_full53_acceptance_preparation,
    verify_full54_acceptance_preparation, verify_full54_outer_twelfths_acceptance_preparation,
    verify_native_full54_plan, verify_refined_acceptance_preparation,
    verify_uneven_acceptance_preparation, NativeAcceptancePaths,
};
pub use trace::{check_controls, parse_trace};
pub(crate) use types::HeldOutSet;
pub use types::{
    Bit, Case, CaseId, CaseKind, Cell, CellFunction, ControlNumericalBudgets, Curve, Edge,
    EffectiveSettingsEvidence, Endpoints, Error, Event, EventGrid, EventId, EventNumericalBudgets,
    InputManifest, InputMove, InputVoltage, IntegrationMethod, InvocationInventory, InvocationKey,
    InvocationPhase, Outcome, Pin, Point, Readiness, ReferenceProfile, RefinementLevel, ReportPath,
    Result, RunContext, SettlingLimits, SignalFloors, StaticControlRecipe, StaticControlState,
    Trace, TraceLimits, TraceProvenance, ValidatedControls, Window,
};
pub use uneven_model::{
    publish_refined_model_assembly, publish_uneven_model_assembly, AssemblyPublication,
};
pub use workflow::{publish_blocked_readiness, publish_readiness, ReadinessPublication};
pub use workflow::{
    publish_native_bounded_recovery_diagnostic, publish_native_calibration,
    publish_native_five_case_probe, publish_native_full51_precision_diagnostic,
    publish_native_nand_baseline_probe, publish_native_preparation_diagnostic,
    publish_native_preparation_precision_probe, publish_native_preparation_qualification,
    publish_native_refined_calibration, publish_native_settling_probe,
    publish_native_uneven_calibration, publish_native_uneven_grid_pilot,
    publish_native_uneven_rerun, CalibrationPublication, PreparationDiagnosticPublication,
    RerunPublication,
};

/// Test helper: whether the private inputs some cell-current tests read are missing from this
/// checkout. They are not in git: the SKY130 source copies may not be published, and the r3
/// files are local copies (docs/development/checks.md). Tests that need them return early, after
/// saying so, instead of failing on a fresh copy; any one missing path skips them all. With
/// `DROOP_REQUIRE_PRIVATE_INPUTS` set to a value other than empty or 0, a missing input fails the
/// test instead.
#[cfg(test)]
pub(crate) fn private_inputs_missing() -> bool {
    const PATHS: [&str; 3] = [
        ".superpowers/sdd/2026-08-28-cell-current-validation",
        "docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md",
        "fixtures/cell-current/native-readiness-r3-approval.json",
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let missing: Vec<&str> = PATHS
        .iter()
        .copied()
        .filter(|path| !root.join(path).exists())
        .collect();
    if missing.is_empty() {
        return false;
    }
    let strict = std::env::var_os("DROOP_REQUIRE_PRIVATE_INPUTS").unwrap_or_default();
    if !strict.is_empty() && strict != "0" {
        panic!("private cell-current inputs are missing (DROOP_REQUIRE_PRIVATE_INPUTS is set): {missing:?}");
    }
    eprintln!("skipped: private cell-current inputs are not in this checkout: {missing:?}");
    true
}
