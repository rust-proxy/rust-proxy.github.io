# Architecture

This section is for developers integrating Wind crates or contributing to the workspace, covering core architecture, routing and services, runtime state machines, and formal verification.

- **[Architecture and Crates](overview.md)**: `App`/`Plugin`/`Dispatcher` abstractions and an overview of all 13 workspace crates and feature flags.
- **[Routing and Services](routing-and-services.md)**: Capabilities and current boundaries of `wind-acl`, `wind-rule`, `wind-geodata`, `wind-dns`, `wind-acme`, and `wind-base`.
- **[Runtime State Machines](state-machines.md)**: State transitions across connections, streams, authentication, reconnects, certificate rotation, and task draining, with troubleshooting references.
- **[Formal Verification](verification.md)**: Verus-proved concurrency, routing, and protocol invariants, Vest wire-format codecs, and local verification commands.
