accepted

Independent evidence review, round 2. Reviewer: Claude Opus 5.5, review sub-agent.
November 10, 2026.
Run: acceptance-20261109-r2-refined-drawn-1, contract
cc5d6dea0c830b1886bbbfc4d1a425fd685213e6e2b3fc77abfdfbf275b900b1.
Scope: the wording fix for round 1's P2-1 only. Round 1 file sha256 60dca5e6.
Note reviewed: docs/development/uneven-grid-refined-held-out-results.md at commit
d25cc6987 (branch cell-current-fast-calibration, which is at that commit). Note sha256
7d6850ce at d25cc6987; 1be66f74 at b4032cd05. R, X and P have the meanings in round 1.

Verdict
The fix resolves P2-1. Its text is round 1's suggested text, word for word. Every number
in it matches the evidence when I recount it myself. The rest of the note is unchanged
apart from two small edits that go with the fix. Nothing overclaims. No change is needed.

1. Does the new text resolve P2-1?
- Line 11 now says "saved before any switching reference at these points". This is
  round 1's fix.
- Lines 49-55 replace the old 122-pair sentence with round 1's suggested paragraph,
  unchanged. It no longer reads as if the other static controls were new.
- Line 45 now says "fresh ngspice switching references". That is narrower than before
  and true.

Numbers, recounted from the decks on disk (my own scripts, run with python3 -I -B):
- This run: 3,024 calls, 2,016 static-control and 1,008 switching. Its 1,833 distinct
  deck files hash to exactly the 1,833 distinct deck hashes in summary.json.
- Probe (summary 10649cb4): 15,210 records, all returned. Its 7,245 deck files hash to
  exactly the summary's deck hashes. Pilot (summary d6603d05): 5,346 records, 5,344
  returned and 2 numerical failures (event 34 switching calls). Its deck files equal the
  summary's hashes plus those 2 failed decks. Neither failed deck equals a run deck or
  sits at an event-34 held-out load.
- 1,992 of the 2,016 static-control calls have a byte-identical earlier deck (813
  distinct decks). Of those calls, 1,116 match only probe decks, 852 match both runs and
  24 match only pilot decks. Every matching earlier record returned. The newest matching
  earlier deck was written 09:29 UTC November 9, before the predictions (22:34 UTC).
- All six controls match at 332 of 336 points. That covers 166 of 168 event-and-load
  pairs. Control decks never differ between a pair's two slews. 122 of the 166 pairs
  match through the same event at every call. The other 44 need another event's deck.
  This matches "122 ... through the same event, 44 more through another event".
- 0 of the 1,008 switching calls have a byte-identical earlier deck.
- 18.2%: I parsed the input ramps and C_LOAD line of every held-out finest switching
  deck and every earlier same-event switching deck. Among earlier decks with the same
  C_LOAD line, the nearest is probe event 3: ramp 1.868 ns against the held-out 2.284 ns,
  18.2% of the held-out slew. The contract review (c0f3309e) gives the same figure.
- "Neither run is a model source": candidate summary 932c26dd lists nine sources (the
  October calibration and its rungs a-d, the refined calibration n and refined reruns
  a-c). Neither the probe nor the pilot is among them.
- "Both guided the format 7 fix": uneven-grid-refined-miss-fix.md grades candidates on
  the 1,675 probe points and the 1,150 closer-pilot anchors. The contract review and the
  approval request's wording (contract review lines 187-189 and 279-280) say the same.
- "Static controls ... are not compared with predictions": X/src/cell_current/
  native_acceptance/coordinator.rs:806-850 uses controls only in check_controls and
  assess_reference. compare_curves gets only the finest switching trace.

2. Is the rest of the note unchanged, and is anything overclaimed?
- d25cc6987 changes only this file (16 insertions, 9 deletions). git diff --check is
  clean.
- Changes beyond the P2-1 text: line 47 drops "which was designed after seeing
  calibration points"; lines 57-59 are rewrapped with the same words; the Next section now
  records round 1's result. Round 1 suggested keeping "calibration points" and letting the
  new last clause make it specific. Dropping it is fine, because "both guided the format 7
  fix" now says the same thing more exactly.
- The Next line states round 1 correctly: changes required, wording only, PASS supported.
- Lines 57-59 still exclude general accuracy, silicon behaviour, signoff, speed and scale.
  Nothing else in the note makes such a claim. No local absolute paths or session UUIDs.
  The design-note link resolves.

3. Round 1's P3 (portable copy of the evidence)
- Noted. Still open, as round 1 allowed. The note does not mention it. It should be
  settled before any promotion or cleanup of X/scratch or P.

Observations (no change required)
- "18.2% away in slew" is measured against the held-out slew. Against the earlier deck's
  slew it is 22.3%. Either way, no earlier switching deck is close.
- Line 3 still says "pending independent evidence review". The author should update it,
  and the Next line, after this round.

What I did not do
- I launched nothing: no accept, launchctl, ngspice, Docker, cargo build or test.
- I did not read the authority store. I did not repeat round 1's checks outside P2-1.
- My deck comparison covers only the probe and pilot folders. Round 1's search of every
  .cir file under R found matching loads only in those two runs. Deleted decks or work
  outside R cannot be ruled out.
- I wrote only this file. My scripts are outside the project.

Simple Explanation
Round 1 asked for one sentence to be fixed. The note had said only a few of the
"inputs held still" simulations were run before. In fact almost all were. The author
pasted in the suggested wording. I counted again from the files myself and got the same
numbers. The rest of the note is the same, and it still claims only what the run showed.

accepted
