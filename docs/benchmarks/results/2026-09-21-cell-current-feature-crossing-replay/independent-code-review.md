# Independent working-tree software review — September 21, 2026

No actionable or blocking findings.

Reviewed the crossing calculation, pairing and mapping, profile dispatch, input
parsing, admission, tests, and design note. Confirmed:

- New profile SHA is `c9f0d2c88965dce0677b415677494c1dcce507ac021eddf7cba9a91ecbfd35e5`;
  its only JSON change is `raw_feature_timing`.
- Timing is computed independently, with ambiguous crossings falling back to
  existing behavior.
- Current limits, shift limits, source-corner protection, landmark ordering, and
  raw waveform checks remain enforced.
- Exact-byte profile binding and review identity checks prevent the prior review
  from admitting this profile.
- Pre-existing diagnostic edits were excluded from findings.

Limitations: I inspected code and tests and relied on the reported passing
checks; I did not rerun them or launch simulations. Final production replay
results remain for the parent to verify. This software review does not authorize
native calibration.

## Simple Explanation

The change adjusts how clearly identified transitions are timed while preserving
the existing numerical limits and approval checks. I found no implementation
issue blocking handoff.

---

Parent's record: this is the independent reviewer's completed assessment of the
working-tree change, including the requested focused input/admission security
check. It is not a version-2 native approval record or review of a clean build
commit. Source hashes are retained alongside the final replay. The parent
verifies the completed replay separately.
