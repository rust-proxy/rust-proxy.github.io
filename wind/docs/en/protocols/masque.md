# MASQUE Protocol Specification

- **Document**: MASQUE Protocol Suite Specification (RFC 9297 / RFC 9298 / RFC 9484)
- **Category**: Informational
- **Chinese edition**: [简体中文](/wind/zh/protocols/masque/)

## Status of This Memo

This document summarizes the wire formats, capability negotiation, and endpoint behavior of the core IETF MASQUE (Multiplexed Application Substrate over QUIC Encryption) protocol suite—HTTP Datagrams and the Capsule Protocol [RFC9297], Proxying UDP in HTTP (`CONNECT-UDP`) [RFC9298], and Proxying IP in HTTP (`CONNECT-IP`) [RFC9484]—along with real-world proxy ecosystem interoperability notes (such as Cloudflare WARP's `cf-connect-ip` variant), for Wind and compatible implementations. The authoritative Internet Standards are the referenced IETF RFCs.

## Abstract

MASQUE is a suite of standardized proxy tunneling protocols running over standard HTTP/3 (QUIC), HTTP/2, and HTTP/1.1. By combining Extended CONNECT, QUIC Unreliable Datagrams, and the Capsule Protocol, MASQUE multiplexes ordinary web traffic alongside Layer 4 UDP proxying (`CONNECT-UDP`) and Layer 3 IP packet tunneling (`CONNECT-IP`) over a single encrypted HTTP connection, eliminating head-of-line blocking while reusing standard HTTPS/HTTP/3 infrastructure.

## 1. Introduction

### 1.1. Design Goals

MASQUE carries arbitrary transport- and network-layer tunnels over standard HTTP semantics to satisfy the following goals:

- **Standard HTTP/QUIC stack reuse**: Share ports and connections with ordinary HTTPS/HTTP/3 traffic without custom transport-layer handshakes;
- **Low-latency datagram delivery**: Map tunneled datagrams directly onto QUIC Unreliable Datagram frames [RFC9221] under HTTP/3 to avoid head-of-line blocking;
- **Seamless reliable fallback**: Carry identical payloads inside in-stream Capsules [RFC9297] whenever QUIC datagrams are unavailable or traffic traverses HTTP/2 or HTTP/1.1 intermediaries;
- **Unified Layer 4 and Layer 3 tunneling**: Support both per-target UDP proxying and full IP routing tunnels on top of the same Extended CONNECT and Capsule foundation.

### 1.2. Protocol Suite and Layering

```text
+---------------------------------------------------------------+
|                   Proxied UDP / IP Traffic                    |
+---------------------------------------------------------------+
|        CONNECT-UDP (RFC 9298) / CONNECT-IP (RFC 9484)         |
+---------------------------------------------------------------+
|        HTTP Datagrams & Capsule Protocol (RFC 9297)           |
+---------------------------------------------------------------+
|  HTTP/3 (RFC 9114) / HTTP/2 (RFC 9113) / HTTP/1.1 (RFC 9112)  |
+---------------------------------------------------------------+
|       QUIC + DATAGRAM (RFC 9000, RFC 9221) / TLS + TCP        |
+---------------------------------------------------------------+
```

## 2. Conventions and Terminology

### 2.1. Requirements Language

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.2. Terminology

- **Client**: The endpoint initiating an Extended CONNECT tunnel request to a MASQUE proxy.
- **Proxy (MASQUE Server)**: The endpoint accepting Extended CONNECT requests and forwarding UDP or IP traffic between the client and target networks.
- **Target**: The destination host, port, prefix, or network of proxied traffic.
- **Extended CONNECT**: The HTTP tunnel establishment mechanism using the `:protocol` pseudo-header (HTTP/2, HTTP/3) or `Upgrade` header (HTTP/1.1).
- **HTTP Datagram**: An unreliable datagram payload associated with an HTTP request stream, carried inside a QUIC DATAGRAM frame under HTTP/3.
- **Capsule**: A generic TLV (Type-Length-Value) control or data unit transmitted on an Extended CONNECT HTTP data stream.
- **Context ID**: A variable-length integer at the start of an HTTP Datagram payload distinguishing payload semantics or extension contexts.
- **Quarter Stream ID**: A variable-length integer at the start of an HTTP/3 Datagram equal to the associated client-initiated bidirectional QUIC stream ID divided by 4.

### 2.3. Numeric and Wire Encoding Conventions

- **Byte order**: All fixed-width multi-byte integers are encoded in network byte order (big-endian).
- **Variable-length integers (varints)**: Encoded as specified in QUIC [RFC9000] Section 16 (1, 2, 4, or 8 bytes; 2-bit length prefix; maximum value `2^62 - 1`). Per [RFC9297], decoders MUST accept non-minimal varint encodings.
- **Field size abbreviations**: `1B` = 1 byte, `4B` = 4 bytes, `16B` = 16 bytes.

## 3. Underlying Transport and Capability Negotiation

### 3.1. HTTP Versions and QUIC Requirements

Implementations SHOULD prefer HTTP/3 [RFC9114] over QUIC [RFC9000] with the QUIC Unreliable Datagram Extension [RFC9221] enabled (`max_datagram_frame_size > 0`).

When operating over HTTP/2 [RFC9113] or HTTP/1.1 [RFC9112], or when an HTTP/3 peer has not enabled datagrams, endpoints MUST carry datagram payloads reliably inside `DATAGRAM` Capsules (Section 4.4) on the request stream.

### 3.2. HTTP SETTINGS Negotiation

Endpoints negotiate MASQUE capabilities via HTTP `SETTINGS` frames before establishing tunnels:

| Setting | ID | HTTP Version | Allowed Values and Semantics |
| --- | --- | --- | --- |
| `SETTINGS_ENABLE_CONNECT_PROTOCOL` | `0x08` | HTTP/2 [RFC8441] / HTTP/3 [RFC9220] | `0` or `1`; server sends `1` to accept Extended CONNECT requests carrying `:protocol` |
| `SETTINGS_H3_DATAGRAM` | `0x33` | HTTP/3 [RFC9297] | MUST be `0` or `1`; any other value MUST terminate the connection with `H3_SETTINGS_ERROR` (`0x0109`) |

Transmission rules:

- Clients SHOULD NOT send Extended CONNECT requests before receiving `SETTINGS_ENABLE_CONNECT_PROTOCOL = 1` from the server (unless remembered for 0-RTT).
- Endpoints MUST NOT send HTTP/3 Datagrams until both peers have exchanged `SETTINGS_H3_DATAGRAM = 1` and QUIC has negotiated `max_datagram_frame_size > 0`.

### 3.3. Extended CONNECT and the `Capsule-Protocol` Header

- **HTTP/2 and HTTP/3**: The client sends `:method: CONNECT`, `:protocol: <upgrade-token>`, `:scheme: https`, `:authority: <proxy>`, `:path: <expanded-uri-path>`, and the Structured Field Boolean header [RFC8941] `Capsule-Protocol: ?1`. On success, the server MUST reply with a `2xx` status code (typically `200`) including `Capsule-Protocol: ?1`.
- **HTTP/1.1**: The client sends `GET <path> HTTP/1.1` with `Connection: Upgrade`, `Upgrade: <upgrade-token>`, and `Capsule-Protocol: ?1`; on success, the server responds with `101 Switching Protocols` and `Capsule-Protocol: ?1`.
- **Error diagnostics**: On failure, the server MAY include a `Proxy-Status` header [RFC9209] indicating the structured error reason (for example, `dns_error`, `connection_refused`, or `destination_ip_prohibited`).

## 4. HTTP Datagrams and the Capsule Protocol (RFC 9297)

### 4.1. HTTP/3 Datagram Wire Format

Each HTTP/3 Datagram is sent as the payload of a single QUIC DATAGRAM frame:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                  Quarter Stream ID (varint)...                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                HTTP Datagram Payload (var)...                 |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Quarter Stream ID` (varint)**: Equal to the associated client-initiated bidirectional QUIC stream ID divided by 4 (such stream IDs are always multiples of 4). Valid range is `0..=(2^60 - 1)`. Receiving a value greater than `2^60 - 1` or referencing an invalid stream type MUST be treated as connection error `H3_DATAGRAM_ERROR` (`0x33`).
- **`HTTP Datagram Payload` (var)**: Format defined by the negotiated `:protocol` (Sections 5.2 and 6.2).

### 4.2. Generic Capsule Wire Format

On an HTTP request/response stream where `Capsule-Protocol: ?1` is active, the data stream consists of a sequence of Capsules:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                    Capsule Type (varint)...                   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Capsule Length (varint)...                  |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                Capsule Value (Capsule Length B)...            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Capsule Type` (varint)**: Identifies the capsule type.
- **`Capsule Length` (varint)**: Length in bytes of `Capsule Value`.
- **`Capsule Value` (var)**: `Capsule Length` bytes of type-specific payload.

Extensibility and error handling:

- **Endpoints**: Upon receiving an unknown `Capsule Type`, an endpoint MUST skip `Capsule Length` bytes and silently ignore it.
- **Intermediaries**: Upon receiving an unknown `Capsule Type`, an intermediary MUST forward it unmodified.
- **Truncation or malformation**: If the stream ends mid-capsule or the payload violates type-specific syntax, the receiver MUST abort the request stream.

### 4.3. Capsule Type Registry

| Type | Name | Reference | Purpose |
| --- | --- | --- | --- |
| `0x00` | `DATAGRAM` | [RFC9297] | Carries an HTTP Datagram payload reliably on an HTTP stream |
| `0x01` | `ADDRESS_ASSIGN` | [RFC9484] | Communicates IP addresses/prefixes assigned to the peer |
| `0x02` | `ADDRESS_REQUEST` | [RFC9484] | Requests IP address/prefix assignment from the peer |
| `0x03` | `ROUTE_ADVERTISEMENT` | [RFC9484] | Advertises IP address ranges routable by the sender |

### 4.4. `DATAGRAM` Capsule (`0x00`)

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   Type=0x00   |           Capsule Length (varint)...          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                HTTP Datagram Payload (var)...                 |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

The `Capsule Value` of a `DATAGRAM` Capsule is identical to the `HTTP Datagram Payload` of an HTTP/3 Datagram (without `Quarter Stream ID`, since the stream context is implicit). It provides reliable datagram delivery over HTTP/2, HTTP/1.1, or HTTP/3 connections without QUIC datagram support.

## 5. UDP Proxying: `CONNECT-UDP` (RFC 9298)

### 5.1. URI Template and Request Format

- **Upgrade Token**: `connect-udp`
- **Default well-known URI template** (Level 3 URI Template [RFC6570]):

```text
https://<proxy>/.well-known/masque/udp/{target_host}/{target_port}/
```

- **`{target_host}`**: Target IPv4 literal, percent-encoded IPv6 literal without brackets (e.g., `2001%3Adb8%3A%3A1`), or hostname.
- **`{target_port}`**: Decimal target UDP port (`1..=65535`).

Example HTTP/3 request and success response:

```http
:method: CONNECT
:protocol: connect-udp
:scheme: https
:authority: proxy.example.com
:path: /.well-known/masque/udp/192.0.2.1/443/
capsule-protocol: ?1
```

```http
:status: 200
capsule-protocol: ?1
```

### 5.2. UDP Datagram Payload Format

Whether sent inside an HTTP/3 QUIC DATAGRAM frame or a `DATAGRAM` Capsule, the `CONNECT-UDP` `HTTP Datagram Payload` has the following format:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Context ID (varint)...                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                UDP Proxying Payload (var)...                  |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Context ID` (varint)**: `0` (`0x00`) indicates a raw UDP application payload (without IP or UDP headers). Non-zero `Context ID` values are reserved for extensions; unknown `Context ID` values MUST be silently discarded.
- **`UDP Proxying Payload` (var)**: Raw UDP datagram payload bytes.

### 5.3. Session Lifecycle and Socket Mapping

- Each `connect-udp` Extended CONNECT stream binds 1:1 to a single `(target_host, target_port)` destination; the proxy typically allocates a connected outbound UDP socket for the stream.
- When either side closes or resets the HTTP stream, the proxy MUST close the associated outbound UDP socket and stop forwarding datagrams for that `Quarter Stream ID`.
- *Comparison note*: Standard [RFC9298] binds one stream per target 2-tuple, unlike [TUIC v5](tuic.md)'s single-association multi-target Full Cone relay; multi-target UDP binding requires an extension such as `CONNECT-UDP-Bind`.

## 6. IP Proxying: `CONNECT-IP` (RFC 9484)

### 6.1. URI Template and Tunnel Scope

- **Upgrade Token**: `connect-ip`
- **Default well-known URI template** (Level 3 URI Template [RFC6570]):

```text
https://<proxy>/.well-known/masque/ip/{target}/{ipproto}/
```

- **`{target}`**: `*` for a full tunnel, or scoped to a single IP address, percent-encoded CIDR prefix (e.g., `192.0.2.0%2F24`), or hostname.
- **`{ipproto}`**: `*` for any IP protocol, or a decimal IANA IP protocol number (`0..=255`).

Example full-tunnel HTTP/3 request and success response:

```http
:method: CONNECT
:protocol: connect-ip
:scheme: https
:authority: proxy.example.com
:path: /.well-known/masque/ip/*/*/
capsule-protocol: ?1
```

```http
:status: 200
capsule-protocol: ?1
```

### 6.2. IP Datagram Payload Format

The `CONNECT-IP` `HTTP Datagram Payload` format is:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Context ID (varint)...                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                      IP Packet (var)...                       |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Context ID` (varint)**: `0` (`0x00`) indicates a complete, uncompressed Layer 3 IP packet. Non-zero `Context ID` values are reserved for extensions (such as header compression), and unknown values MUST be silently discarded.
- **`IP Packet` (var)**: A complete IPv4 or IPv6 packet starting with the IP header.

### 6.3. Control Capsule Formats

#### 6.3.1. `ADDRESS_ASSIGN` (`0x01`) and `ADDRESS_REQUEST` (`0x02`)

Both capsules carry zero or more concatenated address entries of identical layout:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Request ID (varint)...                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|  IP Version   |                                               |
+-+-+-+-+-+-+-+-+        IP Address (4B or 16B)                 +
|                                                               |
+               +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|               |  Prefix Len   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Request ID` (varint)**: Correlates address requests with assignments.
- **`IP Version` (1B)**: MUST be `4` (4-byte IPv4 address, `Prefix Len` in `0..=32`) or `6` (16-byte IPv6 address, `Prefix Len` in `0..=128`).
- **`IP Address` (4B / 16B)**: Network-byte-order IP address; all host bits beyond `Prefix Len` MUST be zero (otherwise malformed).
- **`Prefix Len` (1B)**: Unsigned 8-bit prefix length.

Semantic rules:

- **`ADDRESS_REQUEST` (`0x02`)**: MUST contain at least one entry, and every entry's `Request ID` MUST be non-zero. Sending `0.0.0.0/32` or `::/128` requests any available IPv4 or IPv6 address.
- **`ADDRESS_ASSIGN` (`0x01`)**: Each capsule completely replaces the peer's set of assigned prefixes. `Request ID = 0` indicates an unsolicited assignment; returning `0.0.0.0/32` or `::/128` for a non-zero `Request ID` rejects that request.

#### 6.3.2. `ROUTE_ADVERTISEMENT` (`0x03`)

`ROUTE_ADVERTISEMENT` carries zero or more concatenated `IP Address Range` entries:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|  IP Version   |                                               |
+-+-+-+-+-+-+-+-+     Start IP Address (4B or 16B)              +
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     End IP Address (4B or 16B)                |
+               +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|               |  IP Protocol  |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`IP Version` (1B)**: `4` (4B addresses) or `6` (16B addresses).
- **`Start IP Address` / `End IP Address` (4B or 16B each)**: Inclusive range boundaries; MUST satisfy `Start IP Address <= End IP Address`.
- **`IP Protocol` (1B)**: `0` matches any IP protocol; a non-zero value matches that IANA protocol number (while ICMP/ICMPv6 control errors remain permitted).

Strict ordering and non-overlap rules ([RFC9484] Section 4): for any entry A preceding entry B in the same `ROUTE_ADVERTISEMENT` capsule:

1. `A.IP Version <= B.IP Version`;
2. If `A.IP Version == B.IP Version`, then `A.IP Protocol <= B.IP Protocol`;
3. If both version and protocol match, then `A.End IP Address < B.Start IP Address` (strictly ascending and non-overlapping).

Any capsule violating ordering, overlapping ranges, or containing truncated fields MUST be treated as malformed and terminate the tunnel. Each `ROUTE_ADVERTISEMENT` completely replaces previously advertised routes; an empty payload advertises no routes.

### 6.4. IP Forwarding, MTU, and ICMP Handling

- **Minimum link MTU**: `CONNECT-IP` endpoints MUST support an IP payload MTU of at least **1280 bytes** (the IPv6 minimum MTU).
- **Oversized datagrams**: When an outgoing IP packet exceeds the available QUIC DATAGRAM payload budget (`max_datagram_payload - len(Quarter Stream ID) - len(Context ID)`), the sender SHOULD drop it and synthesize an ICMPv4 Type 3 Code 4 (Fragmentation Needed) or ICMPv6 Type 2 Code 0 (Packet Too Big) error carrying the effective MTU, or fall back to a `DATAGRAM` Capsule if policy permits.
- **TTL / Hop Limit decrement**: Before forwarding, endpoints MUST decrement IPv4 TTL (recomputing the IPv4 header checksum) or IPv6 Hop Limit; if the value is `<= 1`, the packet MUST be dropped and an ICMP Time Exceeded error returned.
- **Source and destination validation**:
    - If the source address is outside both the peer's assigned prefixes and its advertised routes, drop the packet and return an ICMP Source Address Failed Ingress/Egress Policy error;
    - If the destination address is outside locally advertised routes, drop the packet and return an ICMP Destination Unreachable (No Route) error;
    - Endpoints MUST NOT forward link-local unicast/multicast or interface-local multicast packets.

## 7. Proxy Ecosystem Interoperability Notes

Standard IETF MASQUE endpoints strictly follow [RFC9297] and [RFC9484]. However, **Cloudflare WARP / Consumer MASQUE** servers exhibit several known non-standard divergences that interoperable clients need to handle explicitly:

- **Non-standard `:protocol` token and URI**: Uses `:protocol: cf-connect-ip` instead of `connect-ip` and connects to a fixed URI without URI template variables.
- **Legacy SETTINGS compatibility**: Clients commonly send the deprecated draft setting `SETTINGS_H3_DATAGRAM_00` (`0x276 = 1`) alongside standard `SETTINGS_H3_DATAGRAM` (`0x33 = 1`), and servers may omit advertising `SETTINGS_ENABLE_CONNECT_PROTOCOL` (`0x08`).
- **Authentication and key pinning**: Uses mutual TLS (mTLS) client certificate authentication and server ECDSA public-key pinning rather than HTTP `Proxy-Authorization`.

Implementations SHOULD isolate such workarounds behind an explicit opt-in compatibility mode rather than relaxing standard [RFC9297] / [RFC9484] validation globally.

## 8. Security Considerations

- **Transport security and authentication**: Confidentiality and integrity rely entirely on TLS 1.3 / QUIC. Clients MUST enforce strict certificate chain verification or explicit public-key pinning to prevent interception of `Proxy-Authorization` credentials or tunnel hijacking.
- **Active probing resistance and camouflage**: In censorship-resistant deployments, servers receiving unauthorized or non-Extended-CONNECT requests SHOULD respond identically to a standard HTTPS/HTTP/3 web server (e.g., serving camouflage content or `404 Not Found`), and it is NOT RECOMMENDED to emit `407 Proxy Authentication Required` to unauthenticated probes.
- **SSRF and routing isolation**: Servers MUST restrict reachable targets, ports, and advertised IP ranges via ACL/policy (blocking loopback, link-local, and unauthorized private ranges) and MUST enforce source-address checks in `CONNECT-IP` to prevent IP spoofing.
- **DoS and amplification mitigation**: Implementations MUST enforce a maximum `Capsule Length` limit before allocating buffers, bound concurrent tunnels and IP address pool leases, and rate-limit UDP forwarding and ICMP error synthesis.

## 9. References

### 9.1. Normative References

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC6570]** Gregorio, J., Fielding, R., Hadley, M., Nottingham, M., and D. Orchard, "URI Template", RFC 6570, March 2012.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- **[RFC8441]** McManus, P., "Bootstrapping WebSockets with HTTP/2", RFC 8441, September 2018.
- **[RFC8941]** Nottingham, M., and P-H. Kamp, "Structured Field Values for HTTP", RFC 8941, February 2021.
- **[RFC9000]** Iyengar, J., Ed., and M. Thomson, Ed., "QUIC: A UDP-Based Multiplexed and Secure Transport", RFC 9000, May 2021.
- **[RFC9110]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP Semantics", STD 97, RFC 9110, June 2022.
- **[RFC9113]** Thomson, M., Ed., and C. Benfield, Ed., "HTTP/2", RFC 9113, June 2022.
- **[RFC9114]** Bishop, M., Ed., "HTTP/3", RFC 9114, June 2022.
- **[RFC9220]** Hamilton, R., "Bootstrapping WebSockets with HTTP/3", RFC 9220, June 2022.
- **[RFC9221]** Pauly, T., Kinnear, E., and D. Schinazi, "An Unreliable Datagram Extension to QUIC", RFC 9221, March 2022.
- **[RFC9297]** Schinazi, D., and L. Pardue, "HTTP Datagrams and the Capsule Protocol", RFC 9297, August 2022.
- **[RFC9298]** Schinazi, D., "Proxying UDP in HTTP", RFC 9298, August 2022.
- **[RFC9484]** Pauly, T., Ed., Schinazi, D., Chernyakhovsky, A., Kühlewind, M., and M. Westerlund, "Proxying IP in HTTP", RFC 9484, October 2023.

### 9.2. Informative References

- **[RFC9112]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP/1.1", STD 99, RFC 9112, June 2022.
- **[RFC9209]** Nottingham, M., and P. Sikora, "The Proxy-Status HTTP Response Header Field", RFC 9209, June 2022.

## Appendix A. Wire-Format Encoding Examples

### A.1. HTTP/3 `CONNECT-UDP` Datagram

```text
QUIC Stream ID:    4 (client-initiated bidirectional stream)
Quarter Stream ID: 1 (4 / 4 -> varint 0x01)
Context ID:        0 (raw UDP payload -> varint 0x00)
UDP Payload:       de ad be ef (4 bytes)

Hex encoding (6 bytes):
01 00 de ad be ef
```

### A.2. `DATAGRAM` Capsule (`0x00`)

```text
Capsule Type:   0x00 (DATAGRAM -> varint 0x00)
Capsule Length: 5    (1B Context ID + 4B Payload -> varint 0x05)
Context ID:     0    (varint 0x00)
UDP Payload:    de ad be ef

Hex encoding (7 bytes):
00 05 00 de ad be ef
```

### A.3. `ADDRESS_REQUEST` Capsule (`0x02`)

```text
Capsule Type:   0x02 (ADDRESS_REQUEST -> varint 0x02)
Capsule Length: 26   (7B + 19B -> varint 0x1a)
Entry 1:        Request ID=1, IPv4, 0.0.0.0/32 (01 04 00 00 00 00 20)
Entry 2:        Request ID=2, IPv6, ::/128     (02 06 00..00 80)

Hex encoding (28 bytes):
02 1a 01 04 00 00 00 00 20 02 06 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 80
```

### A.4. `ROUTE_ADVERTISEMENT` Capsule (`0x03`)

```text
Capsule Type:   0x03 (ROUTE_ADVERTISEMENT -> varint 0x03)
Capsule Length: 10   (1B + 4B + 4B + 1B -> varint 0x0a)
Entry 1:        IPv4, 0.0.0.0 - 255.255.255.255, IP Protocol=0 (any)

Hex encoding (12 bytes):
03 0a 04 00 00 00 00 ff ff ff ff 00
```

## Appendix B. Implementation Checklist

Implementers SHOULD verify compliance with the following requirements:

- [ ] Negotiate `SETTINGS_ENABLE_CONNECT_PROTOCOL` (`0x08`) and `SETTINGS_H3_DATAGRAM` (`0x33`), rejecting invalid `SETTINGS_H3_DATAGRAM` values with `H3_SETTINGS_ERROR` (`0x0109`)
- [ ] Do not send HTTP/3 Datagrams until both peers have enabled `SETTINGS_H3_DATAGRAM = 1` and QUIC `max_datagram_frame_size > 0`
- [ ] Include `Capsule-Protocol: ?1` on Extended CONNECT requests and successful responses
- [ ] Encode and decode `Quarter Stream ID` (`stream_id / 4`), rejecting values above `2^60 - 1` or invalid streams with `H3_DATAGRAM_ERROR` (`0x33`)
- [ ] Parse `Capsule` TLVs with a maximum `Capsule Length` cap, silently skipping unknown types at endpoints while forwarding them unmodified at intermediaries
- [ ] Support `DATAGRAM` Capsule (`0x00`) fallback over HTTP/2, HTTP/1.1, and datagram-disabled HTTP/3 connections
- [ ] Parse `CONNECT-UDP` URI templates and tie outbound UDP socket lifetimes 1:1 to their HTTP streams
- [ ] Silently discard unknown non-zero `Context ID` values in both `CONNECT-UDP` and `CONNECT-IP`
- [ ] Validate zero host bits and `Request ID` semantics in `CONNECT-IP` `ADDRESS_ASSIGN` and `ADDRESS_REQUEST` capsules
- [ ] Enforce strict ascending `(IP Version, IP Protocol, Start IP)` order and non-overlapping ranges in `ROUTE_ADVERTISEMENT`
- [ ] Support a minimum link MTU of 1280 bytes along with TTL/Hop Limit decrement, source/destination route checks, and ICMP error generation
- [ ] Enforce target ACL/SSRF filtering, credential protection, and anti-probing camouflage, isolating `cf-connect-ip` workarounds behind an explicit compatibility option
