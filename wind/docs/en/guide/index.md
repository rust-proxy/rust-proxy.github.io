# User Guide

This section is for users building, configuring, or deploying the standalone `wind` binary, covering installation, configuration, inbounds and outbounds, chained proxies, and transport build options.

- **[Getting Started](getting-started.md)**: Build `wind` from source, initialize a configuration file, and verify proxying.
- **[CLI and Configuration](cli-and-config.md)**: Command-line flags, YAML/TOML discovery order, `WIND_` environment overrides, and strict validation rules.
- **[Inbounds and Outbounds](inbounds-and-outbounds.md)**: Complete field references for `socks`, `http`, `mixed`, and `tunnel` inbounds and `socks`, `tuic`, `hysteria2`, `naive`, and `load-balance` outbounds.
- **[Chained Proxies](chain-proxy.md)**: Combine pinned inbound outbounds, `tunnel` inbounds, and SOCKS5 UDP outbounds to build multi-hop transports.
- **[Transports and Building](building-and-transports.md)**: Quinn vs. Quiche QUIC backends, ECH, Cronet dynamic/static linking, and `SocketPolicy`.
