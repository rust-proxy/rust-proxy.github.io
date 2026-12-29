# Architecture and Crates

Wind decomposes a proxy runtime into focused Rust crates (Edition 2024). Data-plane traits are decoupled from concrete protocols, allowing applications such as the standalone `wind` binary, TUIC, and Breeze to assemble runtimes declaratively via `App` and `Plugin`.

## Layered Architecture

```text
+----------------------------------------------------------------------+
|             Application Assembly (wind CLI / tuic / breeze)          |
+----------------------------------------------------------------------+
|  Protocols   wind-socks  wind-tuic  wind-hysteria2  wind-naive       |
+----------------------------------------------------------------------+
|  Services    wind-base   wind-quic   wind-acl   wind-dns  wind-acme  |
|                         wind-geodata  wind-rule  wind-sniff          |
+----------------------------------------------------------------------+
|  Core Traits                      wind-core                          |
+----------------------------------------------------------------------+
```

A typical flow traverses three stages:

1. **Inbound (`AbstractInbound`)** accepts a client connection, performs protocol handshake and authentication (optionally via `InboundHooks`), and builds a `FlowContext` carrying target address, network type, source address, and user identity.
2. **Dispatcher (`Dispatcher<R, O>`)** routes the flow:
    - If the inbound is pinned to an outbound (`with_outbound`), it forwards directly without consulting the router.
    - Otherwise, `Router::route` accepts `RouteRequest::Flow` or `RouteRequest::Sniffed` and returns a `RouteDecision`. Its `action` rejects, selects the first registered outbound or forwards by exact name. Unknown names fail. The optional `checked_target` carries the validated address.
    - The first UDP packet selects the session outbound. Subsequent datagrams use `RouteRequest::UdpPacket` to check each destination while retaining the same outbound.
3. **Outbound (`Outbound`)** dials the target or upstream relay and transfers bytes via `copy_bidirectional` or `UdpStream`.

## Workspace Crates

Wind 0.5.0 has 15 workspace members. The `wind` binary uses `AGPL-3.0-or-later`. The other members inherit the workspace `MPL-2.0` license.

| Crate | Default features | Key responsibilities | Verification |
| --- | --- | --- | --- |
| `wind` | `[]` | Standalone CLI binary and runtime plugin: YAML/TOML config, `socks`/`http`/`mixed`/`tunnel` inbounds, `socks`/`tuic`/`hysteria2`/`naive`/`load-balance` outbounds | — |
| `wind-core` | `[]` | Core abstractions: `App`/`Plugin`, `Dispatcher`/`Router`, `AbstractInbound`/`Outbound`, `FlowContext`, `TargetAddr`, `ActiveConnections`, `InboundHooks`, `StatsCollector`, `copy_bidirectional`, `Resolver` | Verus |
| `wind-base` | None | Protocol-agnostic primitives: `DirectOutbound`, `LazyOutbound`, `LoadBalanceOutbound`, `TunnelTcpInbound`/`TunnelUdpInbound` | Verus |
| `wind-quic` | `["quiche"]` | Backend-neutral QUIC handles (`QuicConnection`/`QuicSendStream`/`QuicRecvStream`) unifying `quinn` and `tokio-quiche`, plus `CertStore`, ECH, and `h3_adapter` | — |
| `wind-tuic` | `["server", "client", "quinn", "quiche", "masquerade"]` | TUIC v5 server and client generic over `wind-quic`, with dual backends, UDP fragmentation/reassembly, and HTTP/3 masquerading | Verus + Vest |
| `wind-hysteria2` | `["client"]` | Hysteria 2 client, HTTP/3 authentication, TCP relay and UDP fragmentation | Verus |
| `wind-sniff` | `[]` | Bounded TLS ClientHello inspection and replay of buffered bytes | — |
| `wind-socks` | None | SOCKS4/4a/5 and HTTP/1.1 inbounds (including `Mixed` first-byte sniffing, auth, and UDP ASSOCIATE) plus SOCKS5 TCP/UDP outbound | Verus + Vest |
| `wind-naive` | `[]` | NaïveProxy outbound over `libcronet` (HTTP/2 & QUIC CONNECT + padding), UoT v2 UDP, and `SocketPolicy` | Verus + Vest |
| `wind-acl` | None | nftables-inspired ACL IR (`Ruleset`/`Chain`/`NamedSet`/`VerdictMap`), Verus-verified optimizer, `apernet` & `metacubex` parsers, `AclEngine`, loopback/private guards | Verus |
| `wind-rule` | None | Leaf crate with zero internal Wind dependencies: MetaCubeX/Clash rule parser and `MatchContext` evaluator | — |
| `wind-geodata` | `["dat", "mmdb"]` | v5 snapshots of GeoSite, GeoIP, ASN and named rule sets with per-block validation | Verus, Vest |
| `wind-dns` | None | `hickory-resolver` custom DNS (UDP/TCP/DoT/DoH) with `StackPrefer` filtering | — |
| `wind-acme` | `["resolver"]` | ACME HTTP-01 provisioning and renewal (`resolver` in-memory for rustls/Quinn; `http01` file-backed for Quiche) plus ECDSA P-256 self-signed cert generation | — |
| `wind-test` | `[]` | Cross-crate integration harnesses and benchmarks (`arc_bench`, `acl_routing`, `tcp_relay`) | — |

See [Transports and Building](../guide/building-and-transports.md#quic-backends) for stable Rust settings, QUIC dependencies and feature selection.

## `wind-core` Core Abstractions

### Application Lifecycle (`App` / `Plugin`)

`App<R, O>` assembles a concrete router and outbound type. A `Plugin<R, O>` registers outbounds, routing and listeners through `Startup`. Duplicate outbound names fail. Use `Startup::start_dependency` for tunnels needed during setup.

- **Startup** has a default deadline of 30 seconds. Each listener calls `InboundStart::ready`. The `run_with_ready` callback fires once all listeners are ready. Failed startup rolls back. An unexpected listener exit stops the group and returns an error.
- **Authentication and admission** use `TuicAuthenticator` from `wind-tuic` and `UserPassAuthenticator` from `wind-socks`. The default `TcpAdmission` limits TCP sessions to 4096 total and 512 per source. Each permit covers the handshake and the connection lifetime.
- `set_sample_interval` and `set_flush_interval` control sampling and reporting independently. Both default to 60 seconds. Startup timeout and both intervals must be positive.
- **Shutdown and reporting** belong to the host holding `AppHandle`. Components spawn tasks via `AppContext`. `App::run` waits for `AppHandle::cancel` without installing OS signal handlers. Pass a shutdown future to `run_until` to handle signals. Shutdown finishes any periodic submission, drains connections and samplers, then submits remaining traffic. The default deadline is 10 seconds for the entire sequence. A timeout or undelivered final report returns an error.

### Stream Traits and Bidirectional Relay

- **TCP**: `AbstractTcpStream` requires `AsyncRead + AsyncWrite + Send + Unpin` (intentionally omitting `Sync` for compatibility with quiche's `PollSender`).
- **Destinations**. `RoutedFlow::original_target()` retains the original request. Outbounds use `forward_target()`, which prioritizes the router-checked address.
- **UDP**. Inbounds submit `UdpChannels`. Outbounds pull approved packets on demand using the `DatagramReceiver` in `UdpStream<R>` and send replies through `tx`.
- **Bidirectional copy with half-close**: `copy_bidirectional(a, b, half_close_timeout)` uses 64 KiB per-direction buffers so backpressure in one direction never stalls the reverse direction. Observing EOF on either reader drains its paired writer, calls `poll_shutdown` to propagate FIN, and arms the half-close idle timer (`Duration::ZERO` disables it; progress in either direction renews the deadline).
