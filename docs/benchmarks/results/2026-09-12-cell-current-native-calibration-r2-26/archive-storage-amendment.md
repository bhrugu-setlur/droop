# Calibration archive storage

The native calculation budget is unchanged: 150,827,172,096 bytes of conservative
reservation within the approved 144 GiB limit. The earlier local operator
preflight required twice that reservation (about 281 GiB free) so that a complete
native run and a separately copied archive could coexist. That doubling was an
operator allowance, not a solver accuracy condition or a new native allocation.

Starting with the next reviewed attempt, the local archive helper uses APFS
the `clonefile` family (`fclonefileat` with retained, no-follow file/directory
descriptors) for completed evidence on this same filesystem. Each destination is
created exclusively with a distinct inode and identical checked bytes. The
filesystem shares existing data blocks until a later write; it does not create
hard links. The archive retains raw files verbatim as `native/call-NNNN/trace.raw`
and records their encoding, relative path, byte count and SHA-256. Other retained
files are independently cloned as well. Earlier compressed archives stay intact.

There is no fallback to full copies and no overwrite of occupied destinations.
A different filesystem, unsupported clone operation, irregular source, or
identity mismatch stops archive creation and preserves the native source. The
archive is sealed only after all required copies and hashes pass. The helper
operates only after the runner completes. No measured source, raw output or
previous archive is rewritten or deleted to recover space.

The corresponding operator preflight reserves the same native worst-case total
plus 8 GiB for archive directory/file metadata and local bookkeeping: about
148.47 GiB free. This removes the duplicate-data allowance by changing how the
archive is stored; it does not reduce native evidence caps, change numerical
limits, omit evidence or assume a compression ratio. Same-filesystem checks and
successful clone support are prerequisites. A retained probe verifies equal
bytes, distinct inodes, and that writing a temporary copy leaves its source
unchanged; the probe copy is removed afterward.

The actual independent final review covers these task-owned operator helpers
alongside the numerical amendment before native use. Repository snapshots also
use independent APFS clones. Portable reports retain ordinary file bytes and
SHA-256 identities and do not depend on shared blocks remaining shared after
export. Future export/copy operations must provide their own physical space.
