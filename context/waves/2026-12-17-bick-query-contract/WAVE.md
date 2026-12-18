# IceLines query provider contract

Base c1033ed7 exposed a provider interface shared by the planner and
snapshot adapters through icelines-core. Move the interface and its career
history and season records to a BICK contract with zero internal normal
dependencies. Query and fetch import the provider interface directly.

The existing core module paths re-export the same types. The query planner
and adapters retain their other core dependencies for behavior and data
outside this interface. The BICK report identifies the new package as a
declared contract with zero internal normal dependencies.

On Windows, cargo test --locked -p icelines-query-contract passed all nine
tests. cargo check --locked -p icelines-core -p icelines-query -p icelines-fetch
also passed.
