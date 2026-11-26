# Refined held-out acceptance and model promotion (November 10, 2026)

Result: PASS, 336 of 336. Model `34d48aab` is the project's accepted five-cell
cell-current model from November 10, 2026, by user decision ("proceed with both")
after the PASS and the independent evidence review. No model had been promoted before.

## Accepted model

- Identity: SHA-256 `34d48aab3d368452573ddc7c3e896345eff35f7c656a1be352108642c0d42764`
  of the ordered concatenation of its 2,518 chunks (2,639,451,099 bytes, model format 7,
  refined uneven grid). Assembly `uneven-refined-aligned-model-20261109-r2-1`.
- `model/summary.json` (`932c26dd0890ebaa1bfb738a3f99a1abc209adb0151d286e5d067b0ebef485b4`)
  lists every chunk hash and the nine calibration sources.
- The library itself (2.5 GB) is not in this folder. It stays at
  `target/uneven-refined-acceptance-preparation-20261109-r1/candidate/library/` and was
  re-hashed against `model/summary.json` when this folder was sealed.
- Calibration sources (summary hash prefix): `uneven-calibration-20261025-r2-2` (`a4ca9acf`),
  `uneven-rerun-20261028-r2-1-a/b/c` (`45a77638`, `1d85550e`, `117a4bc2`),
  `uneven-corner-rerun-20261028-r2-1-d` (`431d5f86`),
  `uneven-refined-calibration-20261103-r2-1-n` (`2bcf8bd4`) and
  `uneven-refined-rerun-20261107-r2-1-a/b/c` (`b28a1688`, `0800b53e`, `141dee9a`).

## Run

- Label `acceptance-20261109-r2-refined-drawn-1`, held-out set `refined_drawn` (336 drawn
  points), contract `cc5d6dea0c830b1886bbbfc4d1a425fd685213e6e2b3fc77abfdfbf275b900b1`.
- Clean build at `8b669f4d4b66e7483bab6e40ea3b349c0dd91519`, executable `fbce6bf1`,
  reference policy `69f8d166`, metrics policy `457de874`, deck index `e783a0b8`.
- Predictions index `1c9de33e` (336 files, 130,167,978 bytes) saved at 22:34 UTC
  November 9, before any switching reference at these points.
- The user approved this exact run at 23:15 UTC November 9. It ran from 23:16:06 UTC
  November 9 to 05:26:20 UTC November 10 (6 h 10 min).
- Automatic outcome: PASS. 336 pass, 0 fail, 0 invalid, no retries; 3,024 of 3,024
  simulator calls returned with no failures. Summary `caed7a75`.
- Margins (error over allowance, 1.0 is the limit): largest 0.78 (NAND2 event 7, slow slew,
  light load, integrated shape); 332 of 336 points below 0.45; median point 0.09.

## Reviews

- Code and security review: record `f26a1454`, report `ff240da3`. Pass.
- Contract review: record `425debd5`. Pass. Its report (`c0f3309e`) names an app thread and
  is kept privately; see `not-copied.json`.
- Evidence review r1 `60dca5e6`: PASS supported; asked for one wording fix about earlier
  static-control simulations. r2 `0e51375f`: accepted.

## What this supports

The model matched fresh ngspice switching references within the frozen allowances at these
336 points, under these policies, with the pinned inputs, ngspice and this build. No
switching reference existed at these points before the predictions were saved. 1,992 of the
2,016 static-control calls repeat decks run earlier by the closer-load pilot and the refined
probe; static controls check reference validity and are not compared with predictions.

It does not show general accuracy across the grid, silicon behaviour, signoff readiness,
speed or scale. The pinned Liberty data's licence is still an open upstream question.

## Contents

- `attempt/`: the run's published evidence, byte for byte: summary, case reports, invocation
  records, saved predictions, governing files and the native file and directory indexes.
- `native/`: the 3,024 simulator decks. The 44.2 GiB of raw outputs are not copied; their
  sizes and hashes are in `attempt/native-files.json`, and they are kept with the run.
- `preparation/`: run, launch, supervisor, upstream and prediction records.
- `reviews/` and `analysis/` (`margins.py` produces `margins.json`).
- `not-copied.json`: every file left out, with size, hash and reason (records with local
  paths or app thread IDs, duplicate copies, git-ignored logs, calibration summaries and the
  model library).
- `sha256.json`: size and hash of every other file in this folder.

## Simple Explanation

The fixed model passed its final test at all 336 new points, an independent reviewer
confirmed it, and it is now the project's accepted model. This folder keeps a permanent,
checkable copy of the test records. The large model file and raw simulator outputs stay
where they are, and their hashes are listed here.
