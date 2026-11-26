# Independent final software and diagnostic-evidence review

Verdict: **approved** for the iteration-only candidate implementation.
No actionable or blocking findings. Reviewer role: independent.
Reviewed at 2026-09-22T02:07:22.697027+00:00.
This is not an official native admission record or held-out approval.

## Scope and findings

Reviewed the current-turn changes in `process.rs`, `inputs.rs`, `types.rs`,
`workflow.rs` and native-calibration tests, the new provisional profile and
development document, and retained diagnostic/component evidence.

The new profile SHA-256 is
`850388e70f4358749bfdeacaae24aa751c5e3639765f92febeb79ea4212bc04a`.
Its only JSON change from the preceding uniform-charge profile is
`transient_iteration_limit: 100 -> 200`. Exact profile/manifest registration,
parser binding, runtime iteration selection and inherited comparison flags are
consistent. The existing observed-option check requires the selected iteration
value; expanded tests cover rejecting 100 or 400 for the new profile. Previous
profiles retain their behavior and cannot supply the new review identity.
All scientific pass limits, charge/timestep/voltage settings and external
resource limits remain unchanged.

The regression test covers all 6,804 event/control decks and requires only the
ITL4 token to change. It checks retained flags and limits, malformed/altered
profile rejection, exact review binding and preservation of the old profile.
No comparator or condition-specific retry behavior was introduced.

## Evidence checked

The reviewer verified current source/profile hashes against
`software-source-identities.json`, all retained deck/raw/stdout/stderr hashes
for the 75 diagnostic calls, and numeric payload hashes for all 60 confirmation
traces. The records support 27 identical 200/400 event/control/level pairs,
six identical 100/200 event baseline pairs, and all 33 current-component
comparisons passing with successful independent reconstructions. The separate
pre-execution reviews remain the record of the frozen diagnostic boundaries.

The temporary probe restoration identity matches current production source.
The four portable script copies differ from their executed originals only by
the documented executable-path parameterization and import; their recorded
portable hashes match. Original execution identities and negative outcomes
remain preserved. Result claims clearly distinguish solver/current-component
evidence from full condition, signature-resampling, complete calibration and
held-out validation. Internal Newton iterations were not instrumented; the
source-based explanation is appropriately limited to supporting the observed
iteration-allowance interaction.

Reviewed `full-ebnditrh` logs: 1,036 Rust tests passed, five ignored; 21 Python
tests ran, 18 passed and three skipped; formatting and whitespace passed.
Existing compiler warnings remain. No test suite or native process was rerun
by this reviewer. No official calibration or held-out result is asserted.

## Reviewed source identities

- `src/cell_current/process.rs`: `45687e2b973613d2d8d7f370b01729fdf51b6f9d31bef85f6406af1421a96105`.
- `src/cell_current/inputs.rs`: `fb6cac1601a13c00ed69eed1a703114efc624fe5f9c6409b46ad4c69bfa03134`.
- `src/cell_current/types.rs`: `2bfabd7999356ec5b4e1eefa0032a4540bb7bb1b73137d5229184f669197236b`.
- `src/cell_current/workflow.rs`: `6a0e4fdbfb624b950781b6a57845d832d56030fc77bb45c2b610ee153105a12a`.
- `src/cell_current/workflow/native_calibration/tests.rs`: `6cff16a58b22941079416447ab4f36860170cd398b272b94a19064a14b97f105`.
- `src/cell_current/workflow/saved_replay.rs`: `30f87d84acf342e55942f45ed2b2f798a8fcaaa162d39fd0d7d196fde01f7c64`.
- `fixtures/cell-current/reference-profile-r2-calibration-uniform-charge-iterations-provisional.json`: `850388e70f4358749bfdeacaae24aa751c5e3639765f92febeb79ea4212bc04a`.

## Simple Explanation

The candidate gives the solver more iterations while keeping the accuracy limits
unchanged. Focused evidence supports the fix; a separately admitted full
calibration still must verify every condition.
