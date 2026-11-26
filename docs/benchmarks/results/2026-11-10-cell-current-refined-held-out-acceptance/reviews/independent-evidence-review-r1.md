changes required

Independent evidence review, round 1. Reviewer: Claude Opus 5.5, review sub-agent.
November 10, 2026.
Run: acceptance-20261109-r2-refined-drawn-1, contract
cc5d6dea0c830b1886bbbfc4d1a425fd685213e6e2b3fc77abfdfbf275b900b1.
Note reviewed: docs/development/uneven-grid-refined-held-out-results.md at b4032cd05
(branch cell-current-fast-calibration). R, X and P have the meanings in the review request.

Verdict
The automatic PASS is supported. The run used the approved contract, executable and
bundle. Every bound file matches. All 336 points pass when I recompute them under the frozen
rules. The saved predictions were used unchanged. Every number in the note reproduces.
One wording change is needed: the note understates which reference simulations existed
before the predictions were saved. It does not change the PASS.

P1
None.

P2

P2-1. The note understates the earlier static-control simulations.
- Where: results note lines 10-11 ("saved before any reference") and lines 50-52
  ("same-event static controls at 122 event-and-load pairs had been simulated").
- Evidence. I searched every .cir file under R (2.83 million) for the run's 40 exact
  C_LOAD lines. 8,394 earlier decks match, all in uneven-refined-probe-20261108-r2-1-q
  (summary 10649cb4) and uneven-closer-load-pilot-20261103-r2-1-q (summary d6603d05).
  The newest was written 12:00 UTC November 9, before the predictions. 813 of them are
  byte-identical to decks this run used. They cover 1,992 of the run's 2,016
  static-control calls: all six controls at 332 of 336 points, 166 of 168 event-and-load
  pairs. Every matching earlier call returned.
- Only 122 of those pairs match through the same event. The other 44 match through a
  different event that holds the same inputs at the same load. Example: held-out clkbuf
  event 34's initial control at level 1 is byte-identical to the pilot's event 35 final
  control. Decks carry no run or event label, and ngspice is deterministic here (in this
  run, the 825 repeated decks gave raws that differ only in the Date line). So these are
  the same simulations.
- The 122 figure is right as a same-event count, and the approval request and contract
  review used the same wording. But "saved before any reference" is not true of the static
  controls, and lines 50-52 read as if the other static controls were new.
- Why the PASS stands. Grading compares each prediction only with the finest switching
  trace (X/src/cell_current/native_acceptance/coordinator.rs:806-850). Controls only gate
  reference validity. None of the run's 1,008 switching decks existed earlier. The nearest
  earlier same-event switching deck at a held-out load is 18.2% away in slew (event 3,
  probe), as the contract review found. Neither run is a model source: the candidate
  summary 932c26dd lists nine sources, and neither is one.
- Fix. Lines 10-11: "saved before any switching reference at these points". Lines 50-52,
  for example: "No switching reference existed at these points before the predictions
  were saved; the nearest earlier same-event switching deck at a held-out load is 18.2%
  away in slew. Static controls had mostly been run before: 1,992 of the 2,016
  static-control calls repeat, byte for byte, decks run by the closer-load pilot and the
  refined probe (122 event-and-load pairs through the same event, 44 more through another
  event with the same held inputs and load). Static controls check reference validity and
  are not compared with predictions. Neither run is a model source, but both guided the
  format 7 fix." The last clause also makes line 47's "calibration points" specific, as
  the approval request did.

P3

P3-1. The run's evidence lives only in git-ignored folders.
- AGENTS.md, "Measurement boundaries", says to keep immutable evidence in
  docs/benchmarks/results/. This run's summary, case reports, reviews and hash indexes are
  only under X/scratch and P (target/). The October sets used the same layout, so this is
  not new. Before any promotion or cleanup, consider filing a portable copy without local
  paths or session UUIDs.

What I recomputed

1. Identity and integrity
- P/bundle/contract.json hashes to cc5d6dea. summary.json (caed7a75) governing block binds
  that contract, model 34d48aab, code review f26a1454, contract review 425debd5 and
  approval 97596076.
- P/retained-acceptance-executable and X/target/release/cell_current are both fbce6bf1,
  15,009,712 bytes, as in the contract and build record b2050dc4 (commit 8b669f4d4, build
  inputs 2d41103a). The supervisor launches P's executable with P's bundle, candidate,
  predictions and archive.
- governing/: all 13 logical files reassemble from their chunks to their hashes and are
  byte-identical to P/bundle.
- private-authority/: 10 records hash to their names (grant 81786bb3). The grant binds both
  review records, reports and app exports, the request (position 10661, with the approval
  phrase and the full contract hash) and the reply "yes" (position 10663, user,
  23:15:35 UTC). The context query is thread fcabf8fc, afterPosition 10660, limit 2,
  items 10661 and 10663. All match grant-publication.json.
- All 9,774 summary-bound files exist and match. No unbound files. Every
  .powerscope-tmp file is a hard link to a bound file.
- 3,024 invocation records: keys and deck and raw hashes match the summary. All name
  8b669f4d4 as the commit and as the clean head before and after. Allowlists empty. All
  stderr files empty.
- Native folder: 3,024 call folders, exactly the 6,048 files and 9,072 directories
  indexed. All sizes and hashes match. The deck and raw pairs equal the summary's 3,024
  pairs. Raws total 47,465,283,552 bytes (44.2 GiB).
- X is at 8b669f4d4 with an empty status, untracked files included. scratch/ and target/
  are ignored. X/scratch holds only this attempt.

2. Predictions
- The predictions folder has 337 files, 130,167,978 bytes. index.json is 1c9de33e, as in
  predictions-complete.json, and every row matches its file. Latest mtime and ctime
  22:34:33 UTC, before the completion record (22:34:47) and the launch (23:16:06). It is
  identical (diff -r) to the development export.
- The run's 337 copies are byte-identical. They were written 23:17:22-25 UTC, before the
  first deck (23:17:27).
- All 336 predictions name model 34d48aab, set refined_drawn, inputs 8182cf60, profile
  5e5a16e0 and no fill.

3. Outcome
- Every model check recomputed as error <= allowance: 336 pass, 0 fail. Every passed flag
  agrees. Timing is available at all 336. Case, comparison and summary outcomes are all
  pass.
- Summary: outcome pass, 336 main conditions, 0 mismatches, 0 invalid, no failures,
  retries needed 0 and not run, no retry calls, 3,024 returned and spawned, 0 request
  failures, no terminal failure, accepted library not updated.
- Each case report's three event and six control deck hashes equal the summary's records
  for that point. Each held-out deck's load equals its prediction's load bit for bit.
- For all 336, each endpoint error equals |saved prediction endpoint - reference endpoint|
  exactly. For 24 random points, the reference endpoints equal time-weighted means of
  i(v_vpwr) in this run's finest raw within 5e-16 relative. So the comparisons used the
  saved predictions and this run's references.

4. Reference checks
- all_checks_pass recomputed from the stored checks for all 336: timing classes valid
  (active at all levels) and every pair check passes. It agrees with the reports.
- static_control_activity_gated is false in all 336. Policy 69f8d166 says
  "reported_not_gated_control_convergence_budgets_apply". 54 reported checks exceed their
  ceilings: events 53 (6), 57 (24) and 65 (24); worst 1.869 at event 57, slow slew, heavy
  load.
- The gated 3e-17 C quiescence limit is a hard error (X/src/cell_current/metrics.rs:556-578).
  The largest static-control charge is 0.73 of it (event 81).

5. Margins
- margins.py (519a610d) rerun into my scratch folder: byte-identical to margins.json
  (d8844495).
- My own recomputation agrees. Worst point 0.7766, event 7, slow slew, light load,
  integrated shape; t90 0.6303 and t50 0.5156 there. Event 73 fast slew 0.6453 and
  0.6451, averaged current. Event 3 0.6123. Next 0.4447. Median 0.0876 or 0.0886.
  Event 40 at most 0.125, event 58 at most 0.160, event 0 at most 0.057.
- Precision: averaged current 1.0716% at event 28. Largest adjacent timing difference
  0.0838% of 2 ps at event 4, where the ceiling is 2 ps.
- Cell names follow the catalogue order: events 0-1 inverter, 2-9 NAND2, 10-33 MUX2,
  34-35 clkbuf, 36-83 flip-flop. All names in the note are right.
- Drawn slews: event 0 at 95 and 870 ps (earlier issue at 190 and 269 ps), event 40 at 34
  and 1,121 ps (miss 1,252-1,500 ps), event 58 at 12 and 1,121 ps (miss near 190 ps).
  This supports line 37.

6. Run conduct
- Launch 23:16:06Z, supervisor start 23:16:06.82, runner start 23:16:07.65, first deck
  23:17:27, last raw 05:23:22, case reports 05:26:11-14, summary 05:26:19, runner exit 0
  at 05:26:20.08: 6 h 10 min 14 s. launchd-execution-complete: exit 0, outcome pass, no
  promotion, no retry. No launchd-execution-error.json.
- launchctl print (read-only): plist P/acceptance-job.plist, runs = 1, last exit code = 0,
  not running.
- Streams: runner stdout "acceptance PASS" (16 bytes, matching runner-streams.json),
  runner stderr 0 bytes, no overflow, closure verified. Supervisor stdout and stderr
  0 bytes.
- Space: 141,756,755,968 bytes available at start against the 117,009,077,866 floor;
  87.0 GiB free now. Longest native call 50.4 s. The lowest free space during the run is
  not recorded, but there was no terminal failure, so the 8 GiB stop did not fire.
- No cell_current, ngspice or supervisor process is running.

7. Claims
- Lines 45-49 match the contract review's allowed claim and AGENTS.md limits. Nothing
  claims general accuracy, silicon behaviour, signoff, speed or scale. No local absolute
  paths or session UUIDs. The Status and Next lines are accurate.
- compare_curves (metrics/proposed_acceptance.rs) is unchanged since October 30's frozen
  commit 4d58878f5.
- The earlier-simulation sentence: see P2-1.

What I did not do
- I launched nothing: no accept, launchctl bootstrap, bootout or kickstart, ngspice,
  Docker, cargo build or test. I ran only launchctl print.
- I did not read or list the authority store. I used only the attempt's private-authority
  copies and did not refetch the app thread.
- I did not replay the 336 comparisons in Rust. Apart from endpoints, I did not recompute
  shape, energy, averaged-current or timing errors from the raws.
- I did not rebuild the executable, re-render decks, re-enumerate the draw or rehash the
  model's 2,518 chunks.
- The deck search covers files that still exist under R. It cannot rule out deleted decks
  or work outside R.
- I wrote only this file. My scripts and outputs are outside the project.

Simple Explanation
The run's PASS holds up. Every file matches its fingerprint, the program and rules are the
approved ones, and the predictions were saved before the run and used unchanged. When I
redid the math, all 336 points passed, and every number in the results note is right. One
sentence needs fixing. The note says only some of the "inputs held still" simulations had
been run before. In fact almost all of them had, some under other event names. Those
simulations only check that a reference is sound. They are never compared with the
model's predictions, so the PASS stands.

changes required
