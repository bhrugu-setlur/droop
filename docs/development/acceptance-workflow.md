# Acceptance workflow development

The private `cell_current::acceptance` coordinator can be developed and tested
while calibration runs in a different worktree. Its tests use synthetic curves
and the existing interpolation, control, refinement, comparison and evidence
code. They do not launch ngspice or generate measured held-out references.

The workflow validates the complete 336-case catalogue and binds the metric
contract, input, profile, model, tool, reviewed source, build inputs, executable,
review record and user record. It saves all predictions and their ordered hash
index through one owned attempt before requesting any reference. The same
attempt is moved into the comparison stage, which requests exactly 3,024
event/control traces in the canonical order. No model-building operation is
reachable from that stage.

Identity checks run around every request. The index and current prediction are
read back through retained directory handles before and after each request;
the complete saved artifact inventory is checked at phase boundaries and before
publication. Each completed comparison retains its control/refinement evidence.
The summary accounts for every case and invocation, including those not run.
Process, identity and resource failures stop dispatch. A valid model mismatch
does not discard other cases; any invalid result prevents an overall PASS.

Prediction/index writes and terminal output are bounded. Space for all case
records and the summary is reserved before reference dispatch. A publication
failure leaves an incomplete, consumed attempt with its earlier files intact.
Altered artifacts cannot receive a committed summary. A detected source change
can receive an INVALID summary naming the approved identities without asserting
a successful post-run identity check.

## Boundary before native acceptance

`AcceptanceApproval` has private fields and no production constructor or JSON
parser. Only the unit-test module can supply synthetic approval evidence.
`AcceptanceIdentityCheck` likewise has no native implementation. These types
test workflow binding; they do not authenticate a real review or user approval.
The separate candidate54 [native route](native-acceptance.md) does not construct
these legacy software capabilities. Its `accept` command refuses missing actual
authority before reserving native work. Existing readiness/calibration behavior
is unchanged.

The software report formats explicitly state `accuracy_claim: not_evaluated`.
They are development formats, not a frozen acceptance/evidence contract.
The current discontinuous calibration model is rejected by this legacy metric
contract. Native integration must follow a separate acceptance amendment that
expresses its jump and residual checks, a completed calibration candidate, and
the explicit contract/review/user checkpoint. That integration must add actual
clean-tree/build identity measurement, authenticated record loading, bounded
native execution and raw/diagnostic retention before it can enable the command.

Run the synthetic checks with `tools/check focused cell_current::acceptance::tests`.
During another measurement, keep build/test resources modest and use this
worktree's own Cargo output directory.
