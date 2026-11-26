# Clock-buffer calibration precision

This calibration-only candidate continues the authorized recovery of attempt 46.
It does not authorize held-out references or change the separate acceptance gate.

The exact profile is
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-clkbuf-precision-fast-provisional.json`,
SHA-256 `c6e8fb4f5071a177a83344c6b04ca4b19a2ebffe3639cea50c299232a1a9ee5a`.
Compared with the multiplexer-timing fast profile, only the clock buffer's fixed
precision settings change. Its solver remains SPARSE, CHGTOL becomes 4e-20 C at
every level, and VNTOL becomes 2.5e-7 / 1.25e-7 / 6.25e-8 V. These settings apply
to every clock-buffer calibration condition and control, independently of the
observed error. Other cells keep their exact decks and settings.

All waveforms, timesteps, Gear integration, relative/current/truncation
tolerances, comparison rules, numerical pass limits, resource bounds, pooled
execution and in-attempt reuse remain unchanged. Older profiles preserve their
behavior, including the rejected clock-buffer KLU candidate.

## Diagnostic evidence

The complete 98-condition clock-buffer baseline screen reproduced attempt 46's
curve failure and found three native timeouts. KLU recovered the original two
conditions but introduced four timeouts and another curve failure. Reducing the
auxiliary knot spacing to 20 fs also introduced failures. Neither is a remedy.

SPARSE with CHGTOL 4e-20 C completed all 336 distinct native decks without a
timeout, but only 96 of 98 conditions validated. Clock-buffer conditions 34/2/2
and 35/0/3 exceeded the unchanged 1 µA smooth-current limit. Halving VNTOL left
those failures unchanged. Quartering VNTOL passed both plus the original timeout
condition 34/2/6. Their largest adjacent-level smooth-current differences were
0.511, 0.800 and 0.485 µA respectively. These are bounded calibration diagnostics,
not full calibration or held-out accuracy results.

The complete 98-condition screen must pass under the exact new profile with no
diagnostic overrides before an official restart. Default software tests use
synthetic runtime reports, retained fixtures and fake processes; they do not
launch a simulator. They bind every canonical deck, reject wrong runtime voltage,
charge and solver reports, retain the old profile behavior and reject an old
review as admission for the new profile.

Before an official run: full software checks, the complete exact-profile screen,
a fresh clean identified build, an independent exact-build code/contract review
and its version-2 record, actual readiness and resource checks, and recorded
standing authorization. Use a fresh label and preserve attempt 46's sealed
evidence. There are no automatic retries or relaxed pass limits.
