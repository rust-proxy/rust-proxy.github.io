# SOCKS Protocol Specification

- **Document**: SOCKS Protocol Specification (SOCKS4 / SOCKS4a / SOCKS5 — RFC 1928 & RFC 1929)
- **Category**: Informational
- **Chinese edition**: [简体中文](/wind/zh/protocols/socks/)

## Status of This Memo

This document summarizes the binary wire formats, negotiation state machines, and UDP relay rules of SOCKS4, SOCKS4a, and SOCKS5 ([RFC1928], [RFC1929]), together with the concrete behavior implemented by Wind's `wind-socks` crate (including its Vest-verified wire codecs and inbound/outbound implementations). The authoritative Internet Standards for SOCKS5 are [RFC1928] and [RFC1929].

## Abstract

SOCKS is a lightweight session-layer proxy protocol suite operating between the application and transport layers to relay TCP streams and UDP datagrams in a protocol-agnostic manner. SOCKS4 supports IPv4-only TCP proxying; SOCKS4a extends it with server-side hostname resolution via a sentinel IP range; SOCKS5 adds extensible authentication negotiation, unified IPv4/domain/IPv6 address encoding, and UDP relaying through `UDP ASSOCIATE`.

## 1. Introduction

### 1.1. Protocol Versions and Capabilities

| Capability | SOCKS4 | SOCKS4a | SOCKS5 (RFC 1928 / 1929) |
| --- | --- | --- | --- |
| Version byte (`VER` / `VN`) | `0x04` | `0x04` | `0x05` |
| Address types | IPv4 | IPv4, Domain (`0.0.0.x`) | IPv4, Domain, IPv6 |
| TCP `CONNECT` / `BIND` | Yes | Yes | Yes |
| UDP relaying (`UDP ASSOCIATE`) | No | No | Yes |
| Authentication | Unverified `USERID` only | Unverified `USERID` only | Extensible method negotiation (None, Username/Password, etc.) |

### 1.2. Protocol Layering

```text
+-----------------------------------+-----------------------------------+
|         Proxied TCP Stream        |       Proxied UDP Datagrams       |
+-----------------------------------+-----------------------------------+
| SOCKS4/4a/5 Handshake (Control)   |   SOCKS5 UDP Header (Data Plane)  |
+-----------------------------------+-----------------------------------+
|                TCP                |                UDP                |
+-----------------------------------+-----------------------------------+
```

## 2. Conventions and Terminology

### 2.1. Requirements Language

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.2. Numeric and Byte Order Conventions

- **Byte order**: All multi-byte integer fields (such as port numbers) use network byte order (big-endian).
- **String encoding**:
    - SOCKS5 uses **1-byte length-prefixed** octet strings (`1..=255` bytes, no trailing `NUL`).
    - SOCKS4 and SOCKS4a use **NUL-terminated** (`0x00`) strings.
- **Field size abbreviations**: `1B` = 1 byte, `2B` = 2 bytes, `4B` = 4 bytes, `16B` = 16 bytes.

## 3. SOCKS5 Method Negotiation and Authentication (RFC 1928 / RFC 1929)

Upon establishing a TCP connection, client and server MUST complete authentication method selection.

### 3.1. Client Greeting

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VER (0x05)  |   NMETHODS    |      METHODS (1..=255B)...    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`VER` (1B)**: Fixed to `0x05`.
- **`NMETHODS` (1B)**: Number of method identifier octets in `METHODS` (`1..=255`).
- **`METHODS` (var)**: List of authentication methods supported by the client, 1 byte each:

| Value | Name | Meaning |
| --- | --- | --- |
| `0x00` | `NO AUTHENTICATION REQUIRED` | Proceed directly to command phase |
| `0x01` | `GSSAPI` | GSSAPI authentication ([RFC1961]) |
| `0x02` | `USERNAME/PASSWORD` | Username/Password authentication ([RFC1929]) |
| `0xFF` | `NO ACCEPTABLE METHODS` | Server-only rejection indicating no acceptable method |

### 3.2. Server Method Selection

```text
 0                   1
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VER (0x05)  |    METHOD     |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- The server selects one supported `METHOD` from the client's list and returns it.
- If none of the offered methods is acceptable, the server MUST reply with `0xFF`, and the client MUST close the TCP connection immediately.

### 3.3. Username/Password Subnegotiation (RFC 1929)

When `0x02` is selected, the client MUST send a subnegotiation request:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VER (0x01)  |     ULEN      |       UNAME (1..=255B)...     |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|     PLEN      |                PASSWD (1..=255B)...           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`VER` (1B)**: Subnegotiation version, fixed to `0x01` (not `0x05`).
- **`ULEN` (1B)** / **`UNAME` (var)**: Username length (`1..=255`) and octets.
- **`PLEN` (1B)** / **`PASSWD` (var)**: Password length (`1..=255`) and octets.

The server verifies the credentials and replies with 2 bytes:

```text
 0                   1
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VER (0x01)  |    STATUS     |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`STATUS` (1B)**: `0x00` indicates success; any non-zero value (typically `0x01`) indicates failure, after which the server MUST close the connection.

## 4. SOCKS5 Address Encoding and Requests (RFC 1928)

### 4.1. Address Encoding (`ATYP` / `ADDR` / `PORT`)

SOCKS5 requests, replies, and UDP datagram headers share a single address layout:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|     ATYP      |              ADDR (var)...                    |
+-+-+-+-+-+-+-+-+                                               +
|                           PORT (2B)                           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

| `ATYP` Value | Type | `ADDR` Encoding | Total Size (with `ATYP` & `PORT`) |
| --- | --- | --- | --- |
| `0x01` | IPv4 | 4-byte network-order IPv4 address | `7B` |
| `0x03` | Domain | 1-byte length `N` (`1..=255`) + `N` hostname octets (no trailing `NUL`) | `4 + N` bytes |
| `0x04` | IPv6 | 16-byte network-order IPv6 address | `19B` |

*Note: SOCKS5 `ATYP` values (`0x01`/`0x03`/`0x04`) differ from [TUIC v5](tuic.md) address types (`0x00`/`0x01`/`0x02`); cross-protocol bridges must map them explicitly.*

### 4.2. Request Format

After authentication completes, the client sends a command request:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VER (0x05)  |      CMD      |   RSV (0x00)  |     ATYP      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                  DST.ADDR (var)...                            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|         DST.PORT (2B)         |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`VER` (1B)**: `0x05`.
- **`CMD` (1B)**: Command code:
    - `0x01`: `CONNECT` (establish bidirectional TCP relay to target);
    - `0x02`: `BIND` (listen for an inbound TCP connection on the server; rarely enabled in modern proxies);
    - `0x03`: `UDP ASSOCIATE` (establish a UDP relay association).
- **`RSV` (1B)**: Reserved, MUST be `0x00`.

### 4.3. Reply Format

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VER (0x05)  |      REP      |   RSV (0x00)  |     ATYP      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                  BND.ADDR (var)...                            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|         BND.PORT (2B)         |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

`REP` reply code registry ([RFC1928] Section 6):

| `REP` Value | Meaning |
| --- | --- |
| `0x00` | Succeeded |
| `0x01` | General SOCKS server failure |
| `0x02` | Connection not allowed by ruleset |
| `0x03` | Network unreachable |
| `0x04` | Host unreachable |
| `0x05` | Connection refused |
| `0x06` | TTL expired |
| `0x07` | Command not supported |
| `0x08` | Address type not supported |

- For `CONNECT` (`0x01`): when `REP == 0x00`, the TCP connection transitions immediately into raw full-duplex byte-stream forwarding; when `REP != 0x00`, the server MUST close the connection.
- For `UDP ASSOCIATE` (`0x03`): `BND.ADDR` and `BND.PORT` identify the UDP relay socket allocated by the server.

## 5. SOCKS5 UDP Relaying (`UDP ASSOCIATE`)

### 5.1. Association Establishment and Control Connection Lifecycle

1. On an authenticated TCP connection, the client sends `CMD = 0x03` with its expected UDP source in `DST.ADDR` and `DST.PORT` (or `0.0.0.0:0` / `[::]:0` if unknown in advance).
2. The server binds a UDP relay socket and replies with `REP = 0x00`, setting `BND.ADDR` and a non-zero `BND.PORT` reachable by the client.
    - *Interoperability rule*: If the server returns an unspecified IP (`0.0.0.0` or `::`) in `BND.ADDR`, the client SHOULD substitute the peer IP of the TCP control connection while keeping `BND.PORT`.
3. **Control-connection lifetime**: The original TCP control connection MUST remain open for the lifetime of the UDP association; if the TCP control connection closes or yields unexpected data, the server MUST immediately tear down the UDP relay socket and end the association.

### 5.2. UDP Datagram Encapsulation Format

Every UDP datagram exchanged between client and server over the UDP relay socket MUST carry the following header:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|          RSV (0x0000)         |     FRAG      |     ATYP      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                  DST.ADDR (var)...                            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|         DST.PORT (2B)         |       DATA (var)...           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`RSV` (2B)**: Reserved, MUST be `0x0000`; non-zero values MUST be treated as malformed and dropped.
- **`FRAG` (1B)**: Fragment number. `0x00` denotes a standalone unfragmented datagram; non-zero values indicate RFC 1928 fragmentation. **Implementations that do not support reassembly MUST drop all datagrams with `FRAG != 0x00`** rather than forwarding truncated payloads.
- **`ATYP` / `DST.ADDR` / `DST.PORT`**:
    - Client → Server: destination host and port to transmit to;
    - Server → Client: MUST identify the **remote source** host and port that originated the reply datagram (not the client address).
- **`DATA` (var)**: Raw UDP application payload.

### 5.3. Client Source Restriction and Reply Validation

- **Server source IP restriction ([RFC1928] Section 6)**: The server SHOULD accept UDP datagrams only from the client IP of the paired TCP control connection (or latch the first valid source IP if unspecified), silently dropping packets from other IPs to prevent unauthorized relaying and amplification.
- **Client reply validation**: When a client sends a datagram addressed by domain name, remote replies typically carry the resolved IP address. Clients validating replies SHOULD trust the negotiated UDP relay socket and permit matching IP replies for domain targets without re-resolving the domain locally.

## 6. SOCKS4 and SOCKS4a Protocols

### 6.1. Request Format

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VN (0x04)   |      CD       |         DSTPORT (2B)          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                          DSTIP (4B)                           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|              USERID (NUL-terminated)...       |   0x00        |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|      [SOCKS4a only] DOMAIN (NUL-terminated)...|   0x00        |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`VN` (1B)**: Version byte, fixed to `0x04`.
- **`CD` (1B)**: Command code: `0x01` = `CONNECT`, `0x02` = `BIND`.
- **`DSTPORT` (2B)**: Big-endian destination port.
- **`DSTIP` (4B)**: Destination IPv4 address.
    - **SOCKS4a detection rule**: When `DSTIP` matches `0.0.0.x` with `x != 0` (first three octets `0x00`, fourth octet non-zero), the request is SOCKS4a and MUST append a non-empty NUL-terminated UTF-8/ASCII hostname `DOMAIN` immediately after the NUL byte terminating `USERID`, to be resolved by the server.
- **`USERID`**: NUL-terminated user identifier string (may be empty, i.e., a single `0x00` byte). SOCKS4/4a has no password authentication mechanism.

### 6.2. Reply Format

The server returns a fixed **8-byte** reply:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   VN (0x00)   |      CD       |         DSTPORT (2B)          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                          DSTIP (4B)                           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`VN` (1B)**: Reply version byte, fixed to `0x00` (not `0x04`).
- **`CD` (1B)**: Reply status code:

| `CD` Value (Dec / Hex) | Meaning |
| --- | --- |
| `90` (`0x5A`) | Request granted |
| `91` (`0x5B`) | Request rejected or failed |
| `92` (`0x5C`) | Request rejected because SOCKS server cannot connect to identd |
| `93` (`0x5D`) | Request rejected because client program and identd report different user-ids |

When `CD == 90`, raw TCP stream forwarding begins immediately; otherwise the server closes the connection.

## 7. Wind Implementation Notes

Wind's `wind-socks` crate implements both SOCKS inbounds and outbounds:

- **Formally verified wire codecs (`crates/wind-socks/src/socks.vest`, `wire.rs`)**: All SOCKS4/4a/5 handshake, authentication, command, and UDP header frames are specified in Vest DSL and compiled into bounds-safe parsers/serializers; `parse_udp` surfaces the raw `FRAG` byte so fragmented datagrams are dropped cleanly rather than silently truncated.
- **Multi-protocol inbound dispatch (`inbound.rs`)**:
    - The `socks` inbound dispatches by first TCP byte: `0x04` → SOCKS4/4a, `0x05` → SOCKS5; `mixed` routes any other leading byte to the HTTP/1.1 proxy handler.
    - When password auth is configured, SOCKS4/4a requests are automatically rejected with status `91`, and SOCKS5 negotiates method `0x02` (`0x00` when unauthenticated).
    - SOCKS4/4a accepts `CONNECT` (`0x01`) only, capping NUL-terminated `USERID` and `DOMAIN` strings at `255` bytes; SOCKS5 replies `REP = 0x07` for unsupported commands and `REP = 0x08` for unsupported address types.
- **Inbound UDP relay (`udp.rs`)**:
    - Uses configured `public_addr` for `BND.ADDR`, falling back to the local TCP listen IP with a warning log when unset.
    - Enforces client source IP matching against the TCP control connection, drops all `FRAG != 0` datagrams, and drops payloads exceeding `max_packet_size` (default `65535`, valid range `1..=65535`).
- **Outbound client (`action.rs`, `udp_outbound.rs`)**:
    - Supports SOCKS5 TCP `CONNECT` (`0x01`) and `UDP ASSOCIATE` (`0x03`) with optional `1..=255`-byte username/password authentication.
    - Substitutes the TCP control peer IP when `BND.ADDR` is unspecified (`0.0.0.0` / `::`), rejects `BND.PORT == 0`, supports exponential-backoff reconnects (`initial_backoff` / `max_backoff`), bounds tracked targets to `4096`, and drops outbound UDP datagrams exceeding `65507` bytes after encapsulation.

## 8. Security Considerations

- **No built-in encryption**: SOCKS4, SOCKS4a, and SOCKS5 (including RFC 1929 username/password authentication) transmit credentials, target addresses, and payloads in cleartext. Never expose raw SOCKS listeners directly on untrusted networks; wrap them inside an encrypted tunnel (TLS, SSH, WireGuard, or a chained proxy) or bind exclusively to loopback interfaces.
- **Authentication downgrade prevention**: On listeners accepting both SOCKS4/4a and SOCKS5, enabling password authentication MUST reject all SOCKS4/4a requests to prevent bypassing credential checks.
- **UDP spoofing and amplification mitigation**: Servers MUST tie UDP relay sockets to the TCP control connection lifetime, enforce client source IP validation, disable unauthenticated public `UDP ASSOCIATE`, and drop fragmented (`FRAG != 0`) or oversized datagrams.
- **SSRF and resource bounds**: Servers SHOULD enforce ACL/routing rules blocking loopback, link-local, and unauthorized private networks, and bound NUL-terminated string reads in SOCKS4/4a as well as concurrent sessions.

## 9. References

### 9.1. Normative References

- **[RFC1928]** Leech, M., Ganis, M., Lee, Y., Kuris, R., Koblas, D., and L. Jones, "SOCKS Protocol Version 5", RFC 1928, March 1996.
- **[RFC1929]** Leech, M., "Username/Password Authentication for SOCKS V5", RFC 1929, March 1996.
- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.

### 9.2. Informative References

- **[RFC1961]** McMahon, P., "GSS-API Authentication Method for SOCKS Version 5", RFC 1961, June 1996.
- **[SOCKS4]** Koblas, D., and M. R. Koblas, "SOCKS", Proceedings of the USENIX UNIX Security III Symposium, September 1992.
- **[SOCKS4a]** Lee, Y., "SOCKS 4A: A Simple Extension to SOCKS 4 Protocol", NEC Systems Laboratory.

## Appendix A. Wire-Format Encoding Examples

### A.1. SOCKS5 Method Selection and Username/Password Authentication

```text
# 1. Client greeting: offers NO AUTH (0x00) and USERNAME/PASSWORD (0x02)
05 02 00 02

# 2. Server selects USERNAME/PASSWORD (0x02)
05 02

# 3. Client sends RFC 1929 credentials: username="user", password="pass"
01 04 75 73 65 72 04 70 61 73 73

# 4. Server accepts authentication (VER=0x01, STATUS=0x00)
01 00
```

### A.2. SOCKS5 `CONNECT` Request (Domain)

```text
VER:      0x05
CMD:      0x01 (CONNECT)
RSV:      0x00
ATYP:     0x03 (Domain)
DST.ADDR: 11B "example.com"
DST.PORT: 443 (0x01bb)

Hex encoding (18 bytes):
05 01 00 03 0b 65 78 61 6d 70 6c 65 2e 63 6f 6d
01 bb
```

### A.3. SOCKS5 UDP Encapsulated Datagram (IPv4)

```text
RSV:      0x0000
FRAG:     0x00 (unfragmented)
ATYP:     0x01 (IPv4)
DST.ADDR: 192.0.2.1 (c0 00 02 01)
DST.PORT: 53 (00 35)
DATA:     de ad be ef (4 bytes)

Hex encoding (14 bytes):
00 00 00 01 c0 00 02 01 00 35 de ad be ef
```

### A.4. SOCKS4a `CONNECT` Request and Reply

```text
# Client request: CONNECT example.com:80, empty USERID, DSTIP=0.0.0.1 triggers SOCKS4a
04 01 00 50 00 00 00 01 00 65 78 61 6d 70 6c 65
2e 63 6f 6d 00

# Server granted reply: VN=0x00, CD=90 (0x5a), PORT=0, IP=0.0.0.0
00 5a 00 00 00 00 00 00
```

## Appendix B. Implementation Checklist

Implementers SHOULD verify compliance with the following requirements:

- [ ] Validate SOCKS5 version `0x05` during method selection, replying `0xFF` and closing when no offered method is acceptable
- [ ] Validate RFC 1929 subnegotiation version `0x01` and non-empty `1..=255`-byte credentials, closing immediately on non-zero `STATUS`
- [ ] Support all three SOCKS5 address types (`0x01` IPv4, `0x03` Domain, `0x04` IPv6) and reply `REP = 0x08` for unknown `ATYP`
- [ ] Encode all ports and multi-byte integers in big-endian byte order and enforce zero reserved bytes in command and UDP headers
- [ ] Return a client-reachable `BND.ADDR` in `UDP ASSOCIATE` replies, and substitute the TCP control peer IP on the client side when `0.0.0.0` / `::` is returned
- [ ] Tie UDP relay socket lifetimes strictly to the TCP control connection, tearing down the association when the control socket closes
- [ ] Restrict inbound UDP datagrams to the TCP control client's IP, drop all `FRAG != 0` fragments, and populate replies with the remote source address
- [ ] Support SOCKS4a `0.0.0.x` (`x != 0`) hostname resolution with bounded NUL-terminated string reads for `USERID` and `DOMAIN`
- [ ] Reject SOCKS4/4a connections (status `91`) whenever password authentication is enabled to prevent downgrade bypass
- [ ] Avoid exposing cleartext SOCKS listeners directly on untrusted networks and enforce ACL rules against internal/loopback SSRF
