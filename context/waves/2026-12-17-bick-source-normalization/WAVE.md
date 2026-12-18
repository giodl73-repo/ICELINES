# IceLines source normalization ownership

At 617ea522, portable normalization called core scoring and built core
identity and season-stat types. Move its implementation beside those
types in icelines-core. The native fetch loader and browser adapter call
that same module. Existing icelines-data imports re-export its functions
and error type for Rust callers.

The source contract still owns the decoded input records. Normalization
keeps its existing field mappings and bundled goalie fixture tests.

On Windows, the locked data, fetch, and WASM package checks passed.
Both normalization fixture tests and both regular-season and playoff
native/browser parity tests passed. The locked wasm32-unknown-unknown
check passed with default settings and with sparse-storage. BICK
reported 22 internal normal edges, down from 25 at the base.
