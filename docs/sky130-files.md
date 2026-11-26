# SKY130 files

The public repository leaves out 83 files that Droop's cell-current runs copied
from SkyWater's SKY130 process kit and from OpenROAD's flow scripts. No Droop
code or test reads them; the runs fed them to ngspice. The records that name
them keep each file's SHA-256, so a copy downloaded from upstream can be checked.

The 11 standard-cell netlists in `fixtures/cell-char/hd/cells/` come from
[skywater-pdk-libs-sky130_fd_sc_hd](https://github.com/google/skywater-pdk-libs-sky130_fd_sc_hd)
at commit `cda3df2a`, under Apache 2.0.
[`fixtures/cell-char/sources.json`](../fixtures/cell-char/sources.json) gives
each one's path, download URL and SHA-256.

Six evidence folders of the
[mux charge run](benchmarks/results/2026-10-04-cell-current-mux-charge8/) each
held the same 12 files under `data/sources/`: `mux-screen-2e22`,
`mux-screen-8e22`, `mux-screen-8e22-remainder`, `precision-2e22`,
`precision-8e22` and `precision-8e22-regression`. Each folder's
`input-manifest.json` lists them too.

| File | Upstream | Licence | SHA-256 |
| --- | --- | --- | --- |
| `sky130_fd_sc_hd__inv_1.spice` | [skywater-pdk-libs-sky130_fd_sc_hd@cda3df2a](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_sc_hd/cda3df2a40a56fbc51a320205445be338492363e/cells/inv/sky130_fd_sc_hd__inv_1.spice) | Apache-2.0 | `1099e3641c46d241852db47974540b3ad161e20e01b74f2fd5cc152627011909` |
| `sky130_fd_sc_hd__nand2_1.spice` | [skywater-pdk-libs-sky130_fd_sc_hd@cda3df2a](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_sc_hd/cda3df2a40a56fbc51a320205445be338492363e/cells/nand2/sky130_fd_sc_hd__nand2_1.spice) | Apache-2.0 | `1e2261e7a2f4e20b2ecbde8d1f16fe2071281487a83aa03846bb9f68b61ad30d` |
| `sky130_fd_sc_hd__mux2_2.spice` | [skywater-pdk-libs-sky130_fd_sc_hd@cda3df2a](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_sc_hd/cda3df2a40a56fbc51a320205445be338492363e/cells/mux2/sky130_fd_sc_hd__mux2_2.spice) | Apache-2.0 | `269a52c37a62358e0cb9f4bf38a8d93896621c70fbe2615b39ba05afdffb97ea` |
| `sky130_fd_sc_hd__clkbuf_16.spice` | [skywater-pdk-libs-sky130_fd_sc_hd@cda3df2a](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_sc_hd/cda3df2a40a56fbc51a320205445be338492363e/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice) | Apache-2.0 | `9b06a4257c1be90d1b1722511b7017bef75f6c70f35c876cf0857fb62968f9bb` |
| `sky130_fd_sc_hd__edfxtp_1.spice` | [skywater-pdk-libs-sky130_fd_sc_hd@cda3df2a](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_sc_hd/cda3df2a40a56fbc51a320205445be338492363e/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice) | Apache-2.0 | `e758b3843d313bd4e8c2584fe583f9fc679541d84f5b3e2110a377da1d384c5f` |
| `sky130_fd_pr__nfet_01v8__mismatch.corner.spice` | [skywater-pdk-libs-sky130_fd_pr@bb8c710f](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_pr/bb8c710ff202ac6324861b4c1c1e978bbca38d2d/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice) | Apache-2.0 | `24a3b29d7d7f26f99098811c31eb5497950a3aed520ab83768a96f35467fe818` |
| `sky130_fd_pr__nfet_01v8__tt.corner.spice` | [skywater-pdk-libs-sky130_fd_pr@bb8c710f](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_pr/bb8c710ff202ac6324861b4c1c1e978bbca38d2d/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice) | Apache-2.0 | `0c03b2e5727c414942f1d2b27e19a68724fb84be90b2c73b361ad41779311130` |
| `sky130_fd_pr__nfet_01v8__tt.pm3.spice` | [skywater-pdk-libs-sky130_fd_pr@bb8c710f](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_pr/bb8c710ff202ac6324861b4c1c1e978bbca38d2d/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.pm3.spice) | Apache-2.0 | `3d706d50cf2e57175aea78bcf27e4ee07d9f750b154a4b06e6090531364a831b` |
| `sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice` | [skywater-pdk-libs-sky130_fd_pr@bb8c710f](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_pr/bb8c710ff202ac6324861b4c1c1e978bbca38d2d/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice) | Apache-2.0 | `05e258ab6724c8276cc058f6dba732e8024c5f0bb79ff3131ca219143491d631` |
| `sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice` | [skywater-pdk-libs-sky130_fd_pr@bb8c710f](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_pr/bb8c710ff202ac6324861b4c1c1e978bbca38d2d/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice) | Apache-2.0 | `69401f9b657f9ebb20d201d39e3fbf36b68628307d6fa982168fa51db3e77b03` |
| `sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice` | [skywater-pdk-libs-sky130_fd_pr@bb8c710f](https://raw.githubusercontent.com/google/skywater-pdk-libs-sky130_fd_pr/bb8c710ff202ac6324861b4c1c1e978bbca38d2d/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.pm3.spice) | Apache-2.0 | `f575eef5caea7f9638fa7e1b0078aedcf6d8513f5499b5bb79399186557881f2` |
| `sky130_fd_sc_hd__tt_025C_1v80.lib` | [OpenROAD-flow-scripts@b5dceb3c](https://raw.githubusercontent.com/The-OpenROAD-Project/OpenROAD-flow-scripts/b5dceb3c08fd30c9a1c5c0587bc6a57e0392080a/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib) | unsettled | `ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9` |

The Liberty file (`.lib`) has no licence notice; the question is open upstream
as [google/skywater-pdk issue 449](https://github.com/google/skywater-pdk/issues/449).

To restore a file, download its URL to the path its record gives and check the
SHA-256.
