# Routing and Services

Beyond core proxy protocols, Wind separates rule evaluation, ACL compilation, GeoData snapshots, custom DNS, ACME certificate management, and protocol-agnostic forwarders into independent crates.

## ACL and Rule Engine (`wind-acl` / `wind-rule`) {#wind-acl}

### `wind-rule`: Leaf Rule Model

`wind-rule` has zero internal Wind dependencies and parses/evaluates MetaCubeX/Clash rules:

- **Domains**: `DOMAIN`, `DOMAIN-SUFFIX`, `DOMAIN-KEYWORD` (all reject empty values), `DOMAIN-WILDCARD` (precompiled regex), `DOMAIN-REGEX`, `GEOSITE`.
- **Destination & source IPs**: `IP-CIDR`, `IP-CIDR6`, `IP-SUFFIX`, `IP-ASN`, `GEOIP`, `SRC-GEOIP`, `SRC-IP-ASN`, `SRC-IP-CIDR`, `SRC-IP-SUFFIX`.
- **Ports, network & metadata**: `DST-PORT`, `SRC-PORT` (single or inclusive ranges), `NETWORK` (`tcp`/`udp`), `IN-PORT`, `IN-TYPE`, `IN-USER`, `IN-NAME`, `PROCESS-PATH`, `PROCESS-PATH-REGEX`, `PROCESS-NAME`, `PROCESS-NAME-REGEX`, `UID`, `DSCP`.
- **Combinators & fallback**: `AND`, `OR`, `NOT`, `MATCH`.

`RULE-SET` can reference a snapshot built with `GeoDataBuilder::rule_set` or an in-memory set imported with `AclEngineBuilder::rule_set_bytes`. Duplicate or unknown names fail the build.

### `wind-acl`: IR, Verified Optimization, and Guards

`wind-acl` lowers multiple surface syntaxes into an nftables-style `Ruleset` (see [ACL IR Specification](../design/acl-ir.md)) and implements `wind_core::Router`:

- **Multi-dialect precedence**: `AclEngineBuilder` merges three rule sources in fixed order: **`apernet` (Hysteria 2 function-call syntax) → `rules` (raw `wind_rule::Rule`) → `clash` (Clash/Mihomo)**.
- **Verus-verified optimization**: Two order-preserving passes run on the entry chain:
    1. Adjacent side-effect-free typed `Domain`/`Ip`/`Port` leaves sharing the same `(stmts, terminal_verdict)` (`Forward`/`Reject`/`Drop`/`Return`) fold into `NamedSet`s.
    2. Adjacent same-side `Port` rules with empty `stmts` and pairwise-disjoint ranges fold into a `VerdictMap`.
- `AclEngine` obtains addresses, ports, network protocol, inbound name and type, and UTF-8 user identity from `FlowContext`. `AclEngineBuilder::geodata` binds GeoIP, GeoSite and ASN data. Callers must supply metadata such as `PROCESS-*`, `UID` and `DSCP` separately.
- **Loopback and private guards (`GuardConfig`)**:
    - Run **before** IR evaluation and require a `Resolver` at build time when enabled;
    - `drop_loopback` canonicalizes IPv4-mapped IPv6 addresses and blocks `127.0.0.0/8`, `::1`, and unspecified `0.0.0.0`/`::`;
    - `drop_private` calls Verus-verified `wind_core::is_private_ip` covering RFC 1918 (`10/8`, `172.16/12`, `192.168/16`), link-local (`169.254/16`, `fe80::/10`), CGNAT (`100.64/10`), and IPv6 unique-local (`fc00::/7`) plus IPv4-mapped forms;
    - `AclEngine` puts the validated address in `RouteDecision::checked_target` to avoid a second DNS lookup. The dispatcher checks later datagrams with `RouteRequest::UdpPacket` while retaining the session outbound.

---

## Zero-Copy GeoData Snapshots (`wind-geodata`) {#wind-geodata}

`wind-geodata` compiles GeoSite, GeoIP, ASN and named rule sets into a memory-mapped v5 snapshot. The default import features are `dat` and `mmdb`. Enable `mrs`, `srs`, `clash-yaml`, `clash-text` or `sing-box-json` as needed, or select `all-formats` for all importers.

- `GeoData::open` validates the header and directory. First use of each block checks its SHA-256, Vest section boundaries, offsets and ordering. Rule programs also require valid jump targets and row IDs. Subsequent bindings share the result.
- Rebuild v1–v4 files from the original inputs with `GeoDataBuilder::open_or_build`. For an in-memory v5 snapshot, `GeoData::from_snapshot_vec` takes ownership of the buffer without copying it.
- `GEOSITE,media@ads@cn,REJECT` requires both `ads` and `cn` on the same domain entry. Attribute names ignore ASCII case. Regular expressions match the ASCII-lowercased host after removing one trailing DNS root dot.
- Supply `AclEngineBuilder::resolver` when destination IP rules require DNS. Use `no-resolve` to avoid triggering a lookup for that rule.

---

## Custom DNS (`wind-dns`) {#wind-dns}

`wind-dns` implements `wind_core::Resolver` on top of `hickory-resolver 0.26` with `DnsConfig` (`deny_unknown_fields`):

| Field | Default | Description |
| --- | --- | --- |
| `mode` | `system` | Preset or custom: `system`, `cloudflare` / `-tls` / `-https`, `google` / `-tls` / `-https`, `quad9` / `-tls` / `-https`, `custom` |
| `servers` | `[]` | Custom upstreams: bare `IP[:53]` (UDP+TCP fallback), `udp://`, `tcp://`, `tls://ip[:853][#sni]`, `https://ip[:443][#sni]` |
| `timeout` | Resolver default | Per-query timeout |
| `attempts` | Resolver default | Query retry count |
| `stack_prefer` | `V4first` | Address-family preference (`V4only`, `V6only`, `V4first`, `V6first`) |

- In `system` mode, `wind_dns::build` returns `Ok(None)` so callers fall back to `wind_core::SystemResolver`.
- Literal IP targets bypass DNS lookup; an empty post-filter address set returns an explicit error.
- **Current boundaries**: No DoQ/DoH3, split-horizon domain routing, custom hosts table, or FakeIP; encrypted transports use `aws-lc-rs` and `webpki-roots`.

---

## ACME and Self-Signed Certificates (`wind-acme`) {#wind-acme}

`wind-acme` uses `aster_acme` for HTTP-01 validation. Both interfaces share the issuance workflow.

| Feature | Target backend | Mechanism |
| --- | --- | --- |
| `resolver` (default) | rustls / Quinn | `start_acme_with_cert` provides a certificate resolver and PEM notifications so new connections can use renewed certificates |
| `http01` | BoringSSL / Quiche or file-backed setups | `ensure_acme_cert` issues once. `watch_acme_cert` renews certificates and publishes matched certificate and key pairs for `CertStore::update` |

The `http01` feature also provides `selfsigned::ensure_self_signed_cert_files` for generating and auto-renewing 45-day ECDSA P-256 end-entity self-signed certificates.

- **Current boundaries**: HTTP-01 challenges only (no DNS-01 or TLS-ALPN-01).

---

## Base Primitives (`wind-base`) {#wind-base}

`wind-base` supplies protocol-independent building blocks:

- **`DirectOutbound`**: Direct TCP/UDP egress supporting `bind_ipv4`, `bind_ipv6`, `bind_device`, `stream_timeout`, `tcp_keepalive`, per-outbound `ip_mode` (`StackPrefer`), TCP Fast Open (`tfo`), and Linux/Android `routing_mark` (`SO_MARK`) and `mptcp` (`IPPROTO_MPTCP`).
- **`LazyOutbound`**: Defers async outbound construction until the first flow. Concurrent callers share one initialization future safely even if the first caller cancels; construction failures enter a permanent `Failed` state.
- **`LoadBalanceOutbound`**: See [Inbounds and Outbounds: load-balance](../guide/inbounds-and-outbounds.md#load-balance).
- **`TunnelTcpInbound` / `TunnelUdpInbound`**: Fixed-target forwarding listeners; see [Chained Proxies](../guide/chain-proxy.md).
- **`loopback::check_loopback`**: Lightweight literal check rejecting `127.0.0.0/8` and `::1`; use `wind-acl`'s `GuardConfig` when domain resolution or private/unspecified IP blocking is needed.
