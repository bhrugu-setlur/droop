# Two-condition timestep/charge diagnostic

User authorized this specific experiment after reviewing the proposed factorial.
This is a local development diagnostic, not native readiness/calibration admission,
not an acceptance run and not a change to an official result. No approval records
or production profile bindings are created or bypassed. The checked native
calibration route remains unchanged and must be satisfied before an official run.

Use archived event decks for 52/0/0 and 55/0/2, each at all eight combinations of
125/62.5 fs maximum timestep, 5e-22/2.5e-22 C charge tolerance and
5e-7/2.5e-7 V voltage tolerance (the third changing setting found in the decks). Preserve all
stimulus/model/other solver bytes; the .tran output step follows its maximum step
as in the original deck. Two combinations reproduce archived levels 1 and 2;
verify raw arrays exactly, excluding the raw header's wall-clock date. Six crossed
combinations isolate the settings. This first matrix is sixteen event invocations;
no controls are rerun and no condition can be declared validated from this matrix.

Pinned ngspice executable and every source file must match the existing manifest.
Private copied sources and decks, exclusive output creation, private HOME/TMPDIR,
cleared environment, fixed -n -D ngbehavior=hsa -b arguments. At most two children,
120 seconds per child, 1 MiB per text stream, 16 MiB raw file, checked continuously;
terminate only each owned process group on failure. No deletion or Docker. Freeze
scripts, decks and sources during execution and verify hashes afterward.

Compare full-window raw curves and the two known failure neighborhoods. Feed
selected pairs to the unchanged production comparator in an explicitly labeled
software diagnostic; do not forge native trace contexts or profile admission.
A promising setting requires further refinement and later controls/full native
validation. An estimator hypothesis must preserve every raw sample and all frozen
limits. No error-minimized alignment, arbitrary smoothing or widened stencil.
