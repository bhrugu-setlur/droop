# Pooled calibration execution with in-attempt deck reuse

On October 4, 2026 the user asked for faster calibration and chose to stop
official attempt `calibration-20261003-r2-44` permanently to implement it. That
attempt was stopped with SIGTERM after about 12,900 of 37,044 calls; the runner
published its own `blocked` summary and its label is consumed. Its evidence is
preserved unchanged. This amendment changes only how calls are executed. Every
deck, numerical setting, comparison, pass limit and per-call resource bound of
the [tighter NAND charge-floor profile](calibration-nand-charge-floor-v2.md) is
unchanged. Held-out acceptance is not affected.

## Why

Attempt 44 ran two native children at a time on an 8-core machine. Each pair
waited for its slower call, and two code-identity measurements (`git status`
over about 140,000 tracked files, roughly 2.5 s each) bracketed every pair.
Its retained decks also showed that most calls repeated an earlier one: of the
37,044 canonical requests only **13,020** render distinct decks. Control decks
do not depend on input slew and are shared across events. Three sampled
attempt-44 traces of one repeated deck were identical apart from the raw header
date line, as expected from a deterministic simulator with pinned inputs and
executable.

## Exact profile

`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-fast-provisional.json`,
SHA-256 `ab9b99c12c18190ff4fa40ebcf2cf731bd2a6fa83103c0640fbd73a42342f12a`.
It differs from the 4e-20 C profile only in

```json
"calibration_execution": {"workers": 4, "numerical_failures": "collect_all_conditions", "identical_deck_reuse": "within_attempt"}
```

Every other profile keeps the reviewed two-call pair protocol byte for byte.

## Execution

- Conditions are processed in canonical windows of eight (72 requests). At
  most eight conditions' traces are held in memory.
- Up to four checked native children run from one shared queue. A worker takes
  the next call as soon as its previous child finishes; there is no pair
  barrier. Native run directories still use canonical call ordinals.
- Code identity is measured once before a window is dispatched and once after
  all of its calls return. Each call's proof is therefore still bracketed by
  measurements of the reviewed tree taken before its dispatch and after its
  completion.
- Control and refinement checks for the eight conditions of a window run
  concurrently; their outcomes are applied in canonical order, so failure
  records and their order are unchanged.

## Reuse inside one attempt

Each request's deck is rendered before dispatch. The first request with a given
deck SHA-256 runs ngspice. A later request with the same deck in the same
attempt is answered from that child only after the child returned a strictly
parsed trace and its proof was published. Reuse skips only source staging and
the native child. For the reused request the coordinator:

1. renders its own deck and requires the exact source deck hash;
2. retains the source's stdout and stderr again under the request's own key and
   re-validates them for the request's event and level;
3. re-reads the source `trace.raw` with the same no-symlink, size-cap and exact
   SHA-256 checks, then strictly re-parses it for the request's case and
   context; and
4. writes its own invocation proof, bound to the window's code identity, with
   `reused_native_call` naming the source key and canonical call ordinal.

A duplicate of a call that failed numerically is run natively, so its own
failure evidence is recorded. After a hard failure, undispatched calls are
reported as not dispatched and the attempt stops, as before. Results from
another attempt are never reused. A reused request launches no child and
counts no launch.

## Evidence and storage

- Summary invocation rows add `reused_from_ordinal` only when reused. The
  source is the first successful occurrence in dispatch order. That is an
  earlier canonical call for all 24,024 reuses of a fully successful attempt,
  but after a numerical failure it can be a later canonical call, because a
  window dispatches by role and level. Native children are published before
  the calls that reuse them.
  `native_evidence.reused_invocation_count` records the total. Launch counts
  are native children only (13,020 when every call succeeds).
- The per-call storage reservation is unchanged for native calls. A reused call
  prepays only its two stream copies and one artifact (3 MiB) and never holds
  a staging reservation. One window may prepay up to 72 calls.
- Expected native raw output falls from about 283 GB to about 100 GB
  (13,020 × the 7,646,083-byte attempt-37 average). Archive and seal tools must
  verify each reused row against its source call's retained raw and deck.

## Verification

Default tests use synthetic data, the saved settling trace and fake children:
all 37,044 fast-profile decks equal the 4e-20 profile's decks and exactly
13,020 are distinct; execution mutations are refused; reused calls cannot
launch or release staging; pooled windows count only launched calls; the pair
protocol rejects reused responses; four children overlap and a slow call does
not stall the queue; a duplicate of a numerical failure reruns natively; a hard
failure stops undispatched calls; and reuse refuses a different deck, a changed
raw file, a symlinked run directory or a native reservation.

Before official use: full software checks, a fresh clean build, one independent
exact-build review with its version-2 record, updated operator archive and
storage tools, and actual resource and readiness admission. Standing
authorization then covers a detached official calibration under a new label.

## Combined multiplexer-timing profile

Attempt 45 (`calibration-20261004-r2-45`) used the fast profile above, which does
not contain the multiplexer recovery. At the user's request the two were combined
on October 4, 2026. The
[isolated-crossing revision](calibration-isolated-crossing-timing.md) and its
[multiplexer charge setting](calibration-mux-charge.md) were merged unchanged, and

`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-mux-timing-fast-provisional.json`,
SHA-256 `f97bccf7108ba84ff51f2b117d130be02ddd2646f5fddbbcd91df404b783ecc4`,

differs from the mux-timing profile only in the `calibration_execution` object
above. Its 37,044 decks equal the mux-timing profile's decks byte for byte
(13,020 distinct), and it selects isolated-crossing timing. Every numerical
setting, comparison and limit is the mux-timing profile's. The original fast
profile and every earlier profile keep their exact behavior.
