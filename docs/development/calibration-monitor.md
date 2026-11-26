# Mac calibration alerts

Attempt `calibration-20260926-r2-39` has a separate, read-only Mac monitor. It
does not change, stop or restart the measured run. It works with this chat closed.

The user's LaunchAgent `local.droop.calibration-r2-39-watch` checks every 60 seconds
while logged in and awake. After two consecutive observations of completion or
the original runner disappearing, it shows a dialog with a sound. The dialog
stays until **Acknowledge** is clicked. Failed delivery is retried. It checks the
process start time and command as well as PID, so PID reuse is not mistaken for
the original run. A reboot or logout is detected on the next login; no alert can
be displayed while the Mac is asleep, off or logged out.

A success alert requires a `candidate` summary bound to this attempt/profile and
manifest, a library entry, all 4,116 distinct case records validated with non-null
references, and no reported process error. Exit zero alone is never success.
An unreadable or inconsistent result produces a monitoring-error alert. The
candidate still needs archival/review and does not establish held-out accuracy.
The monitor does not detect an indefinitely hung but still-existing process.

The deployed script, exact process identity, state, logs and acknowledged test
receipt are in `~/Library/Application Support/Droop Run Monitor/calibration-20260926-r2-39/`.
The LaunchAgent is in `~/Library/LaunchAgents/local.droop.calibration-r2-39-watch.plist`.
The implementation is [calibration-watch.py](../../tools/calibration-watch.py).
The measured build and its review identities are untouched.

Read the `state.json` file to see the last check or saved alert. After a terminal
alert is acknowledged, checks become no-ops. To unload the observer manually:

```sh
launchctl bootout "gui/$(id -u)/local.droop.calibration-r2-39-watch"
```

That does not affect the calibration. The plist must also be removed if the
observer should not load at the next login. No automatic rerun is configured.

Verification: 11 synthetic monitor tests passed; the complete Python suite
passed 29 tests with three skips. Independent review found no blocking issues.
A real test dialog launched through the Mac background service was acknowledged
September 26, 2026 at 21:48:19 UTC. No simulator tests were launched for this change.

## Simple Explanation

The Mac checks the run every minute and displays an alert when it finishes or
stops. You do not need to open this chat to find out. Alerts wait for your
acknowledgement; sleep or shutdown postpones them until the Mac is available.


The initial test job mistakenly restarted after acknowledgement, producing repeated
pop-ups. It was removed immediately after the user reported this. The test now
checks its saved receipt and cannot repeat once acknowledged; monitoring-error
alerts also deduplicate after acknowledgement while continuing to watch for the
real terminal result. Both behaviours have regression tests. The one-minute real
observer remained installed and the calibration was never interrupted.


A separate instance monitored the 10 fs pilot using its exact selected conditions,
108 completed calls and explicitly recorded spacing. It reported all 12 conditions
validated and its success alert was acknowledged at 22:28:33 UTC. Pilot success
never means official calibration or held-out acceptance success. The next full
run's operator handoff includes `install-monitor.py`; invoke it immediately after
launch and verify the observer is watching the new runner. No test popup is needed.
