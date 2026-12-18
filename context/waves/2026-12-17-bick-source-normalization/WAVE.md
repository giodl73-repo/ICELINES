# IceLines source normalization ownership

At 617ea522, portable normalization called core scoring and built core
identity and season-stat types. Move its implementation beside those
types in icelines-core. The native fetch loader and browser adapter call
that same module. Existing icelines-data imports re-export its functions
and error type for Rust callers.

The source contract still owns the decoded input records. Normalization
keeps its existing field mappings and bundled goalie fixture tests.
