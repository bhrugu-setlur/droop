# Five-cell native readiness R2 attempt 6

Outcome: **READY**.

The single authorized attempt `readiness-20260905-r2-6` ran from clean commit
`61820282273c8cb80e77b5ee284b3643ad4d4f53` from
2026-09-05 15:45:10.974751 UTC through 16:54:07.122681 UTC. The runner exited
zero after 4,136.147930 seconds. Its only stdout was
`READY readiness-20260905-r2-6`; stderr was empty.

All **756 expected invocations** were reserved, launched and completed, and all
756 exact invocation proofs were accepted. The inventory covers 84 event
classes, each with the measured calibration case, initial static control and
final static control at all three refinement levels. `first_failure` is null.
The code-enforced retained-storage upper bound was 16,655,581,440 bytes, within
the authorized 16 GiB cap.

The exact amended manifest has SHA-256
`3305537660fca7c84cbfbb3ad9e040891ebc27393614b5139f3e8f5b8d3579e4`.
The approved settling-window profile has SHA-256
`2e06f8f415cc1fa9b9452ff4fe1450ce1892c8491c46e91bdd4cf7f241e292c8`.
The release runner is 2,118,272 bytes with SHA-256
`e92c24f1ee02e50c33478932137381dd0e1caa3a080a0b17c60405f56437311a`.
The pinned native executable has SHA-256
`5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511`.
The exact version-2 record binds the independent review, clean commit, inputs,
profile and runner.

A fresh official issue observation immediately before launch found the issue
open with the same two maintainer replies and unchanged substantive content.
They remain noncontradictory provenance leads and do not establish exact-blob
license confirmation. All twelve source files and both executable identities
matched before launch; no source was provisioned.

This archive retains every proof and diagnostic stream, all 756 exact decks and
all 756 raw traces in lossless gzip form. The raw identity index covers
4,860,519,659 uncompressed bytes and 829,535,929 compressed bytes. Every gzip
round trip, raw hash, deck hash, proof hash and diagnostic-stream hash was
checked against the published READY summary. `sha256.json` covers all 3,796
portable archive files other than itself.

This result establishes native readiness only for the exact five-cell R2
readiness inventory and approved inputs. It does not evaluate accuracy, produce
a calibrated model, validate held-out references or authorize any later run.
The summary explicitly records `accuracy_claim` as `not_evaluated`. Calibration,
held-out acceptance, Task 10, Docker and final-4 were not run. The attempt label
and native output prefix are consumed and must never be reused.
