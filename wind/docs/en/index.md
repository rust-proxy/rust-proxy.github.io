---
hide:
  - toc
  - navigation
---

# Wind

Wind is a modular proxy framework and standalone proxy binary written in Rust (Edition 2024). It provides shared async transport abstractions, protocol codecs, routing, DNS, ACME, and traffic accounting components for projects such as [TUIC](https://github.com/Itsusinn/tuic) and [Breeze](https://github.com/rust-proxy/breeze), while also shipping a ready-to-run standalone CLI.

This documentation targets the `wind` workspace (`0.5.0`) and is maintained in both English and [简体中文](/wind/zh/). Use the language switcher in the top header to switch languages on any page.

## User Guide

For users building, configuring, or running the standalone `wind` binary:

- **[Getting Started](guide/getting-started.md)**: Build `wind` from source, initialize a config file, and verify proxying.
- **[CLI and Configuration](guide/cli-and-config.md)**: Command-line flags, YAML/TOML discovery order, `WIND_` environment overrides, and strict validation.
- **[Inbounds and Outbounds](guide/inbounds-and-outbounds.md)**: Complete field references for `socks`, `http`, `mixed`, `tunnel` inbounds and `socks`, `tuic`, `hysteria2`, `naive`, `load-balance` outbounds.
- **[Chained Proxies](guide/chain-proxy.md)**: Combine pinned inbound outbounds, `tunnel` inbounds, and SOCKS5 UDP outbounds to build multi-hop transports.
- **[Transports and Building](guide/building-and-transports.md)**: Quinn vs. Quiche QUIC backends, ECH, Cronet dynamic/static linking, and `SocketPolicy`.

## Architecture

For developers integrating Wind crates or contributing to the workspace:

- **[Architecture and Crates](architecture/overview.md)**: `App`/`Plugin`/`Dispatcher` abstractions and an overview of all 15 workspace crates and feature flags.
- **[Routing and Services](architecture/routing-and-services.md)**: Capabilities and current boundaries of `wind-acl`, `wind-rule`, `wind-geodata`, `wind-dns`, `wind-acme`, and `wind-base`.
- **[Runtime State Machines](architecture/state-machines.md)**: State transitions across connections, streams, authentication, reconnects, certificate rotation, and troubleshooting.
- **[Formal Verification](architecture/verification.md)**: Verus-proved concurrency, routing, and protocol invariants, Vest wire-format codecs, and local verification commands.

## Specifications

Chinese and English editions share identical section numbering and normative requirements:

- **Protocol Specifications**: [TUIC v5](protocols/tuic.md) · [AnyTLS v2](protocols/anytls.md) · [NaïveProxy](protocols/naive.md) · [Hysteria 2](protocols/hysteria2.md) · [MASQUE](protocols/masque.md) · [HTTP Proxy](protocols/http.md) · [SOCKS](protocols/socks.md)
- **Design Specifications**: [ACL IR](design/acl-ir.md) · [Config DSL v6](design/config-dsl.md) · [RFC Template](design/rfc-template.md)

---

[Source repository](https://github.com/rust-proxy/wind) · [Documentation repository](https://github.com/rust-proxy/rust-proxy.github.io) · [TUIC Documentation](/tuic/)
