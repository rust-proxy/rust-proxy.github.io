# TUIC v5 Protocol Specification

- **Document**: TUIC Protocol Specification Version `0x05`
- **Category**: Informational
- **Chinese edition**: [简体中文](/wind/zh/protocols/tuic/)

## Status of This Memo

This document specifies version `0x05` of the TUIC protocol. TUIC relays multiplexed TCP streams and UDP datagrams over encrypted QUIC connections with TLS 1.3, and serves as the wire-format reference for `wind-tuic` and compatible implementations.

## Abstract

TUIC is a command-driven proxy protocol for relaying TCP and UDP traffic over a single encrypted QUIC connection. It supports stream multiplexing, 0-RTT UDP session establishment, TLS keying-material-exporter authentication, and fragmentation and reassembly for large UDP datagrams. This specification defines the protocol architecture, command wire formats, address encoding, operational procedures, header overhead calculations, and security considerations.

## 1. Introduction

### 1.1. Purpose

TUIC provides secure, multiplexed TCP and UDP traffic relaying over QUIC, addressing the following goals:

- Efficient multiplexing of concurrent TCP connections and UDP sessions over a single QUIC connection;
- Zero round-trip time (0-RTT) UDP association establishment;
- Transparent handling of TCP byte streams and Full Cone NAT UDP datagrams;
- Robust fragmentation and reassembly for UDP datagrams exceeding the QUIC datagram limit.

### 1.2. Protocol Version

This document specifies TUIC protocol version `0x05`.

### 1.3. Relation to Other Protocols

TUIC uses QUIC [RFC9000] as its primary transport and can coexist with HTTP/3 [RFC9114] on the same listener (for example, via lazy masquerading based on 2-byte stream-prefix classification; see Section 7.6).

## 2. Conventions and Terminology

### 2.1. Requirements Language

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.2. Terminology

- **Client**: The endpoint initiating the TUIC connection and relay requests.
- **Server**: The endpoint accepting the TUIC connection and performing relay operations.
- **Command**: A protocol control message consisting of a fixed header and type-specific payload.
- **Association**: A UDP session identified by a unique 16-bit identifier.
- **Fragment**: A slice of a UDP datagram carried in an individual `Packet` command.
- **Target**: The final destination of relayed traffic.

### 2.3. Numeric Conventions

Unless explicitly stated otherwise, all multi-byte numeric fields are encoded in network byte order (big-endian). Field sizes are abbreviated as:

- `1B` = 1 byte (8 bits)
- `2B` = 2 bytes (16 bits)
- `4B` = 4 bytes (32 bits)
- `16B` = 16 bytes (128 bits)

## 3. Protocol Architecture

### 3.1. Layering Model

```text
+---------------------------+
|         App Data          |
+---------------------------+
|       TUIC Protocol       |
+---------------------------+
|   QUIC (with TLS 1.3)     |
+---------------------------+
|            UDP            |
+---------------------------+
```

### 3.2. Connection Model

A TUIC session runs over a single QUIC connection. Multiple TCP connections and UDP associations MAY be multiplexed concurrently over that connection.

### 3.3. Stream and Datagram Usage

- **Unidirectional streams**: Used for commands that do not require an in-stream response (`Authenticate`, `Packet`, `Dissociate`, and `Heartbeat` when datagrams are unavailable). Each unidirectional stream MUST carry exactly one command: the sender SHOULD finish the stream with `FIN` immediately after writing the command frame, and the receiver finishes handling the stream once the command's declared bytes have been consumed.
- **Bidirectional streams**: Used for TCP relaying via `Connect`.
- **QUIC datagrams**: MAY be used for `Packet` and `Heartbeat` commands to reduce latency and head-of-line blocking [RFC9221].
- **Transport selection and decoupling**:
    - A sender MUST NOT use QUIC DATAGRAM frames to relay `Packet` commands unless the peer has advertised the `max_datagram_frame_size` transport parameter [RFC9221]. When the peer has not advertised DATAGRAM support, the sender MUST fall back to unidirectional streams for `Packet` commands so peers that cannot receive datagrams still receive replies.
    - Outgoing relay mode selection (QUIC DATAGRAM vs. unidirectional stream) is decoupled from reception: both endpoints MUST accept incoming `Packet` commands on both QUIC DATAGRAM frames and unidirectional streams.
    - `Packet` commands sent over unidirectional streams are not fragmented (`Frag Total = 1`, `Frag ID = 0`) because streams are flow-controlled rather than MTU-bounded; however, each payload MUST NOT exceed the `Payload Size` field limit (`65535` bytes), giving a maximum single `Packet` frame length of `2 + 8 + 259 + 65535 = 65804` bytes.

### 3.4. TLS 1.3 and ALPN Conventions

- TUIC transport MUST run over QUIC [RFC9000] with TLS 1.3 [RFC8446].
- **ALPN negotiation**: The default and RECOMMENDED ALPN protocol identifier is `h3` to support coexistence and masquerading with HTTP/3 [RFC9114]. Deployments MAY negotiate custom ALPN identifiers; when a non-empty ALPN list is explicitly configured, implementations SHOULD advertise it verbatim and SHOULD NOT implicitly inject an undeclared `h3` entry. A client with an empty ALPN configuration MAY fall back to `h3`.

## 4. Message Format

### 4.1. Base Command Header

Every TUIC command begins with a 2-byte base header:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Version    |     Type      |                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+                               +
|                  Type-Specific Payload (var)...               |
+                                                               +
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Version (1B)**: Protocol version identifier, fixed to `0x05`.
- **Type (1B)**: Command type identifier (Section 4.2).
- **Type-Specific Payload**: Variable-length body determined by `Type`.

### 4.2. Command Type Registry

| Value | Command Name | Reference |
| --- | --- | --- |
| `0x00` | `Authenticate` | Section 5.1 |
| `0x01` | `Connect` | Section 5.2 |
| `0x02` | `Packet` | Section 5.3 |
| `0x03` | `Dissociate` | Section 5.4 |
| `0x04` | `Heartbeat` | Section 5.5 |

All other values are reserved for future use.

## 5. Command Definitions

### 5.1. Authenticate (`0x00`)

Establishes client identity and authorization.

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Version    |     0x00      |                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+                               +
|                                                               |
+                         UUID (16B)                            +
|                                                               |
+                                                               +
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                                                               |
+                                                               +
|                                                               |
+                        TOKEN (32B)                            +
|                                                               |
+                                                               +
|                                                               |
+                                                               +
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **UUID (16B)**: Client identifier encoded as 16 raw big-endian UUID bytes [RFC4122].
- **TOKEN (32B)**: Authentication token derived via the TLS 1.3 Keying Material Exporter [RFC8446] (Section 7.5, extending [RFC5705]) with:
    - **Label**: the client's 16 raw UUID bytes (MUST NOT use the 36-character hyphenated ASCII representation);
    - **Context**: the raw password byte sequence (MUST be supplied as an explicit zero-length context even when the password is empty);
    - **Length**: 32 bytes.

**Procedure**:

1. The client normally MUST send `Authenticate` on a unidirectional stream before any other relay command (see Section 9.1.1 for 0-RTT resumption behavior).
2. The server MUST enforce an authentication deadline (`auth_timeout`, RECOMMENDED default: 3 seconds) on every new connection: if the connection neither authenticates nor transitions to HTTP/3 masquerading (Section 7.6) before the deadline expires, the server MUST close the connection.
3. The server MUST verify that `TOKEN` matches the expected credential for `UUID`. A server MAY either terminate the connection on the first failed verification or permit a bounded number of attempts within the original authentication deadline (for example, at most 3 attempts serialized in admission order, discarding excess attempts and terminating the connection once attempts are exhausted).
4. If verification succeeds, the server publishes a single authenticated identity and enables processing of subsequent relay commands. Receiving another `Authenticate` command on an already-authenticated connection is a protocol error and MUST immediately close the connection.

*Note: A server MAY accept other commands before authentication completes and suspend processing for at most the authentication deadline; if authentication fails or times out, all suspended commands MUST be discarded without forwarding. For QUIC DATAGRAM frames arriving pre-authentication, servers SHOULD bound concurrency or handle them inline so unauthenticated peers cannot spawn unbounded waiting tasks.*

### 5.2. Connect (`0x01`)

Initiates bidirectional TCP relaying to a target address.

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Version    |     0x01      |                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+                               +
|                   Target Address (var)...                     |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Target Address**: Encoded per Section 6; MUST NOT be `None (0xFF)`.

**Procedure**:

1. The client opens a new bidirectional QUIC stream.
2. The client sends `Connect` with the target address, immediately followed by application bytes if desired.
3. The server MUST read only the exact bytes belonging to the `Connect` base header and target address without over-consuming any trailing TCP application bytes, and then establish a TCP connection to the target.
4. Bidirectional data relaying proceeds between the QUIC stream and the target TCP connection.
5. Closing the stream in either direction ends relaying for that direction or connection.

### 5.3. Packet (`0x02`)

Relays UDP datagrams with optional fragmentation and reassembly.

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Version    |     0x02      |          Assoc ID             |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|           Packet ID           |  Frag Total   |    Frag ID    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|         Payload Size          |                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+                               +
|                   Target Address (var)...                     |
+                                                               +
|                         Payload...                            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Assoc ID (2B)**: UDP association identifier (Section 7.3).
- **Packet ID (2B)**: Sequence identifier shared by all fragments of a UDP datagram.
- **Frag Total (1B)**: Total fragment count; MUST satisfy `1 <= Frag Total <= 255`.
- **Frag ID (1B)**: Zero-based fragment index; MUST be strictly less than `Frag Total`.
- **Payload Size (2B)**: Byte length of `Payload` in this fragment (excluding `Target Address`).
- **Target Address**: Encoded per Section 6. Non-initial fragments (`Frag ID > 0`) SHOULD use `None (0xFF)`.
- **Payload**: Fragment slice of the original UDP datagram.

**Fragmentation rules**:

- Fragments sharing `(Assoc ID, Packet ID)` belong to the same UDP datagram;
- All fragments of a datagram MUST carry the same `Frag Total`;
- `Frag ID` MUST span `0` through `Frag Total - 1`;
- Receivers MUST validate fragment headers up front and drop any fragment with `Frag Total == 0`, `Frag ID >= Frag Total`, or a `Frag Total` that disagrees with an already-open reassembly group for `(Assoc ID, Packet ID)`, without creating an empty group or mutating the existing group;
- Receivers SHOULD reject or discard any fragment with `Frag ID == 0` carrying `None (0xFF)` as its target address;
- Receivers MUST consume exactly `Payload Size` payload bytes and reject truncated frames containing fewer than `Payload Size` remaining bytes;
- Receivers MUST reassemble fragments in `Frag ID` order before forwarding and reject any fragment that would push the reassembled payload beyond `65535` bytes;
- Incomplete fragment groups SHOULD be bounded by both an idle timeout since the last received fragment (RECOMMENDED: 30 seconds) and a hard maximum lifetime since group creation (RECOMMENDED: `2 * lifetime`, i.e., 60 seconds), after which they are discarded and their resources reclaimed.

### 5.4. Dissociate (`0x03`)

Explicitly terminates a UDP association.

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Version    |     0x03      |          Assoc ID             |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Assoc ID (2B)**: Identifier of the UDP association to terminate.

**Procedure**:

1. The client sends `Dissociate` on a unidirectional stream and SHOULD keep that `Assoc ID` reserved until `Dissociate` has been queued or its cleanup grace period expires, preventing a new association on the same connection from colliding with teardown.
2. The server closes the associated UDP socket, cancels that association generation's relay tasks, and releases all resources bound to `Assoc ID`.
3. Because `Dissociate` travels on a reliable unidirectional stream while `Packet` MAY travel in unreliable QUIC DATAGRAM frames, they can arrive out of order; combined with 0-RTT implicit association creation, a late or reused `Packet` carrying the same `Assoc ID` may cause the server to open a new association. Clients SHOULD therefore rotate 16-bit `Assoc ID` values rather than immediately reusing a freshly released ID.

### 5.5. Heartbeat (`0x04`)

Keeps the connection alive and detects liveness loss.

```text
 0                   1
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Version    |     0x04      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

`Heartbeat` carries no payload beyond the 2-byte base header.

- Either endpoint MAY send `Heartbeat` periodically;
- `Heartbeat` SHOULD be sent over QUIC datagrams to minimize overhead; when the peer does not advertise DATAGRAM support or the current maximum datagram payload size is less than `2` bytes, the sender SHOULD fall back to a unidirectional stream;
- Receivers MUST accept `Heartbeat` on both QUIC datagrams and unidirectional streams;
- RECOMMENDED interval during active relaying: 30–60 seconds; clients operating in on-demand reconnect mode MAY disable periodic heartbeats and dial only when new traffic arrives after a disconnect;
- Clients MAY detect liveness loss after consecutive heartbeat send failures (for example, 3 consecutive failures triggering reconnect, resetting the counter on any success);
- No response is required or expected.

## 6. Address Encoding

Target addresses use a Type-Length-Value (TLV) encoding.

### 6.1. Generic Format

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   Addr Type   |                 Address (var)...              |
+-+-+-+-+-+-+-+-+                                               +
|                           Port (2B)                           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

### 6.2. Address Type Registry

| Value | Type | Address Body Size | Total Size |
| --- | --- | --- | --- |
| `0x00` | `Domain` | `1 + N` bytes | `4 + N` bytes |
| `0x01` | `IPv4` | 4 bytes | 7 bytes |
| `0x02` | `IPv6` | 16 bytes | 19 bytes |
| `0xFF` | `None` | 0 bytes | 1 byte |

### 6.3. Type Specifications

#### Domain (`0x00`)

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|     0x00      |    Length     |       Domain Name (var)...    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|           Port (2B)           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Length (1B)**: Byte length of the UTF-8 encoded domain name (`1..=255`, counted in UTF-8 bytes rather than Unicode scalar values); encoders MUST reject domains exceeding 255 bytes, and decoders SHOULD reject empty domains (`Length == 0`);
- **Domain Name**: Valid UTF-8 (including ASCII) encoded hostname; decoders MUST validate UTF-8 and reject invalid byte sequences;
- **Port (2B)**: Big-endian TCP or UDP port number.

#### IPv4 (`0x01`)

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|     0x01      |               IPv4 Address (4B)               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
| IPv4 last byte|           Port (2B)           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **IPv4 Address (4B)**: Network-order IPv4 address;
- **Port (2B)**: Big-endian port number.

#### IPv6 (`0x02`)

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|     0x02      |                                               |
+-+-+-+-+-+-+-+-+                                               +
|                                                               |
+                       IPv6 Address (16B)                      +
|                                                               |
+                                                               +
|                                                               |
+               +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|               |           Port (2B)           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **IPv6 Address (16B)**: Network-order IPv6 address;
- **Port (2B)**: Big-endian port number.

#### None (`0xFF`)

```text
 0                   1
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5
+-+-+-+-+-+-+-+-+
|     0xFF      |
+-+-+-+-+-+-+-+-+
```

- Used only in non-initial `Packet` fragments to save header space;
- MUST NOT be used in `Connect` commands or initial fragments (`Frag ID == 0`).

## 7. Protocol Operations

### 7.1. Connection Establishment

1. The client completes a QUIC handshake with the server.
2. The client sends `Authenticate` on a new unidirectional stream.
3. The server validates the authentication token within the initial authentication deadline (Sections 5.1 and 9.1).
4. Once authenticated, the connection is bound to a single user identity and is ready to relay TCP and UDP traffic; on timeout, exhausted attempts, duplicate `Authenticate`, or admission rejection, the server MUST close the connection without publishing an identity.

### 7.2. TCP Relay

- **Client to server**: The client opens a bidirectional QUIC stream, sends `Connect` with the target address, and writes application bytes; the server connects to the target and forwards data.
- **Server to client**: The server reads from the target TCP socket and writes directly to the bidirectional QUIC stream.
- **Half-close and termination**: Either side MAY independently close its send half (`FIN`) to propagate TCP half-close semantics: upon observing EOF and draining buffered bytes in one direction, an implementation SHOULD shut down the peer write half while keeping the reverse direction open, optionally applying a half-close idle timeout once both directions stop making progress. When the bidirectional QUIC stream closes or resets completely, the server MUST close the target TCP connection.

### 7.3. UDP Relay

- **Connection scope**: `Assoc ID` values are scoped strictly to a single QUIC connection and MUST NOT migrate across reconnects. When the underlying QUIC connection closes, is replaced, or fails a send, the client MUST tear down the local association bridge so callers can recreate it on the live connection.
- **Association setup and ID allocation**: The client scans and atomically reserves an unused 16-bit `Assoc ID` (skipping both active associations and IDs whose `Dissociate` cleanup is still pending) and sends the first `Packet` command; the server binds a UDP socket for that `Assoc ID`, and both sides track the mapping. If all 65536 IDs are occupied, the client MUST fail new association creation rather than overwriting a live slot.
- **Datagram forwarding**:
    - Client to server: the server extracts the destination address from `Packet` and sends the UDP datagram;
    - Server to client: when a datagram arrives on the associated UDP socket, the server sends a `Packet` command carrying the remote source address.
- **Full Cone NAT semantics**: Once associated, the UDP socket accepts datagrams from any remote source and relays them back to the client with their encoded source addresses.
- **Association teardown and capacity eviction**: When the client sends `Dissociate`, the server closes the UDP socket, cancels that generation's relay tasks, and removes the mapping. When the server evicts an association due to a per-connection association cap (e.g., 1024 concurrent associations), it MUST immediately cancel the evicted generation without affecting any subsequent generation created under the same `Assoc ID`.

### 7.4. UDP Fragmentation and Reassembly

Fragmentation is REQUIRED whenever a UDP payload exceeds `max_datagram_size - header_overhead`:

**Sending**:

1. Compute maximum payload sizes for initial and continuation fragments per Section 8.
2. Split the UDP payload into `Frag Total` slices and assign a unique `Packet ID`.
3. Include the full target address in fragment `0`; subsequent fragments MAY use `None (0xFF)`.
4. Send each slice as a separate `Packet` command.

**Reassembly**:

1. Validate `Frag Total >= 1` and `Frag ID < Frag Total`, and consume exactly `Payload Size` bytes (rejecting truncated frames).
2. Look up or open a reassembly group keyed by `(Assoc ID, Packet ID)`:
    - If an open group exists with a different `Frag Total`, drop the incoming fragment;
    - Support out-of-order delivery: continuation fragments (`Frag ID > 0` with `None` address) MAY arrive before fragment `0` and be buffered; when fragment `0` arrives, update the group's destination with its real address, and MUST NOT allow continuation fragments or placeholder addresses to overwrite an established destination;
    - Handle duplicates safely: a duplicate `Frag ID` replaces its slot payload and adjusts the memory budget by the length delta, and MUST NOT decrement the missing-fragment count again;
    - Drop any fragment that would cause the group's total reassembled payload to exceed `65535` bytes.
3. Once fragments `0..Frag Total - 1` have all arrived, atomically remove the group from the table, concatenate payloads in ascending `Frag ID` order, and forward the datagram to the destination carried by fragment `0`.
4. **Expiration and eviction**:
    - Incomplete groups MUST expire once their idle time since the last fragment reaches `lifetime` (RECOMMENDED: 30 seconds) OR their total age since creation reaches `2 * lifetime` (RECOMMENDED: 60 seconds), preventing periodic duplicate fragments from pinning a group indefinitely;
    - When the table reaches capacity, evict the least-recently-updated incomplete group;
    - After completion, expiration, or eviction, subsequent reuse of the same `(Assoc ID, Packet ID)` MUST start from fresh empty slots with no stale fragments or addresses retained.

### 7.5. Error Handling

TUIC follows a fail-silent error model:

- **Invalid commands and version mismatches**:
    - On QUIC DATAGRAM frames, receivers SHOULD silently ignore frames with an unknown `Version` or `Type`;
    - On unidirectional or bidirectional streams, when HTTP/3 masquerading (Section 7.6) is disabled, receivers MAY abort the stream or terminate the connection upon encountering an unknown `Version`, unknown `Type`, or malformed command.
- **Channel mismatches**: When a `Connect` arrives on a unidirectional stream, a non-`Connect` command arrives on a bidirectional stream, a non-`Packet`/non-`Heartbeat` arrives in a QUIC DATAGRAM, or a client receives a server-initiated bidirectional stream, the receiver SHOULD log and ignore or close only that stream without affecting other multiplexed streams.
- **Authentication failure and close reasons**: On authentication timeout, exhausted attempts, duplicate `Authenticate`, or admission rejection, the server MUST immediately terminate the connection and SHOULD send a QUIC `CONNECTION_CLOSE` frame (for example, application error code `0` with a generic reason phrase); close reasons MUST NOT leak sensitive details such as whether a UUID exists.
- **Network errors**: Stream errors close only the affected stream without explicit signaling; connection errors terminate the QUIC connection.
- **Implementation guidance**: Log errors for diagnostics, reset connections on fatal authentication failures, and isolate recoverable stream failures from other multiplexed streams.

### 7.6. HTTP/3 Coexistence and Masquerading Classification (Informative)

When a server serves both TUIC and an HTTP/3 [RFC9114] reverse-proxy masquerade on the same QUIC listener (typically negotiating `h3` ALPN), implementations SHOULD follow these practices to preserve interoperability and bound unauthenticated resource usage:

- **2-byte prefix classification**: Read the first 2 bytes of each newly accepted unidirectional or bidirectional stream; classify the stream as TUIC if and only if `byte[0] == 0x05` and `byte[1]` is a valid TUIC command type (`0x00..=0x04`), and route all other streams to the HTTP/3 masquerade (or close the connection when masquerading is disabled). The peeked 2 bytes MUST be replayed losslessly to the selected protocol handler.
- **Lazy activation**: The server SHOULD initialize HTTP/3 server state (opening HTTP/3 control streams and sending `SETTINGS`) only when the first non-TUIC stream arrives, and suppress the TUIC `auth_timeout` guard once activated. Pure TUIC connections MUST NOT have HTTP/3 control streams opened on them.
- **Non-TUIC datagrams**: The HTTP/3 reverse-proxy masquerade does not consume QUIC DATAGRAM frames; servers SHOULD silently ignore datagrams whose leading 2 bytes do not match a valid TUIC prefix.
- **Masquerade resource isolation**: Because masquerading handles unauthenticated peers, servers MUST enforce independent process-wide and per-connection budgets (concurrent masquerade connections, per-connection and global in-flight requests, request/response body caps, retained body byte ceilings, and body/upstream timeouts), SHOULD NOT follow upstream redirects automatically, and MUST preserve the configured upstream origin when rewriting `:path`.

## 8. Header Size and Fragmentation Calculations

### 8.1. Base Command Header

`Version (1B) + Type (1B) = 2B`

### 8.2. Fixed Packet Overhead (Excluding Address)

```text
Version    (1B)
Type       (1B)
Assoc ID   (2B)
Packet ID  (2B)
Frag Total (1B)
Frag ID    (1B)
Size       (2B)
----------------
Total: 10 bytes
```

### 8.3. Address Field Sizes

| Address Type | Formula | Size |
| --- | --- | --- |
| `None (0xFF)` | `1` | `1B` |
| `IPv4 (0x01)` | `1 + 4 + 2` | `7B` |
| `IPv6 (0x02)` | `1 + 16 + 2` | `19B` |
| `Domain (0x00)` | `1 + 1 + N + 2` (`N <= 255`) | `4 + N` bytes |

### 8.4. Total Packet Header Overhead

- **Initial fragment (full address)**: `10 + addr_size`

| Address Type | Initial Fragment Overhead |
| --- | --- |
| IPv4 | `17B` |
| IPv6 | `29B` |
| Domain `"example.com"` (11B) | `25B` |

- **Subsequent fragments (`None` address)**: `10 + 1 = 11B`

### 8.5. Maximum Unfragmented Payload

For a given QUIC maximum datagram payload `D`:

```text
max_payload = D - header_overhead
```

Example for `D = 1200`:

| Address Type | Max Payload |
| --- | --- |
| IPv4 | `1183B` |
| IPv6 | `1171B` |
| 11-byte Domain | `1175B` |

### 8.6. Fragment Size Formulas

Let `first_header = 10 + addr_size` and `later_header = 11`. Before planning, the sender MUST verify `D >= first_header`; otherwise no valid fragment can be emitted for that address and the send MUST be rejected.

- **Single-packet branch (including empty payloads)**:

```text
first_payload = D - first_header
if total_payload <= first_payload:
    frag_count = 1 (Frag Total = 1, Frag ID = 0)
```

When `D == first_header` (`first_payload == 0`), an empty payload (`total_payload == 0`) is permitted as a single fragment with `Size = 0`; any non-empty payload MUST be rejected rather than emitting a payload-less initial fragment.

- **Uniform fragment sizing (simplified, when `total_payload > first_payload` and `first_payload > 0`)**:

```text
max_frag_payload = D - first_header
frag_count       = ceil(total_payload / max_frag_payload)
```

- **Optimized fragment sizing (full address in fragment 0, `None` thereafter, when `total_payload > first_payload`, `first_payload > 0`, and `D > later_header`)**:

```text
first_payload      = D - first_header
subsequent_payload = D - later_header
remaining          = total_payload - first_payload
extra_frags        = ceil(remaining / subsequent_payload)
frag_count         = 1 + extra_frags
```

In the multi-fragment branch, senders MUST require `first_payload > 0` and `subsequent_payload > 0` so every fragment of a non-empty UDP datagram carries at least 1 payload byte.

### 8.7. Implementation Limits

- **65535-byte hard ceiling**: A single outgoing UDP payload (whether relayed over QUIC DATAGRAM frames or unidirectional streams) MUST NOT exceed `65535` bytes (`u16::MAX`). Senders MUST reject oversized payloads rather than silently truncating them.
- Fragment count MUST NOT exceed `255` (`Frag Total` is a 1-byte unsigned integer).
- Combining the fragment count limit with the `65535`-byte ceiling, the maximum fragmentable UDP payload (IPv4 example) is `min(65535, (D - 17) + 254 * (D - 11))`.
- **Atomic rejection**: If `D` cannot fit the header overhead, the payload exceeds `65535` bytes, or more than `255` fragments would be needed, planning MUST fail atomically without emitting any partial fragments onto the wire.
- **Dynamic MTU sampling**: Senders SHOULD sample `D` once per packet plan and handle transport send errors gracefully if path MTU (PMTU) shrinks between planning and transmission.
- Implementations SHOULD use saturating arithmetic to prevent underflow.
- Implementations MUST account for underlying QUIC and TLS framing overhead when determining `D`.

## 9. Security Considerations

### 9.1. Authentication

Authentication relies on the TLS 1.3 Keying Material Exporter [RFC8446] (also [RFC5705]):

- Binds tokens to the active TLS session, preventing cross-session replay;
- Requires high-entropy passwords and secure credential storage;
- Implementations MUST enforce a per-connection authentication deadline and attempt limit (closing on first failure, or serializing a bounded number of attempts within the original deadline and terminating once exhausted) and MUST reject duplicate `Authenticate` commands after authentication succeeds;
- **Anti-enumeration and constant-time verification**: Servers MUST NOT short-circuit on an unknown `UUID`. Servers MUST still run the TLS exporter with a fixed dummy password and perform a constant-time comparison across all 32 token bytes, returning indistinguishable errors and close reasons for unknown users and invalid tokens.

#### 9.1.1. 0-RTT and Authentication

During session resumption, a client may send early (0-RTT) data alongside its initial handshake flight. Because the standard TLS 1.3 Keying Material Exporter (`exporter_master_secret`) is only available after the TLS 1.3 handshake completes [RFC8446], implementations distinguish two 0-RTT modes:

1. **Standard 0-RTT resumption (default interoperable mode)**:
    - During 0-RTT resumption, a client MAY open a bidirectional stream and send a `Connect` header early, but MUST NOT invoke the standard exporter before handshake completion and MUST wait for TLS handshake completion before sending a standard-exporter `Authenticate` command;
    - A server accepting a connection at 0.5-RTT MAY classify an early `Connect` stream by its 2-byte prefix and suspend it, MUST NOT read the target address or initiate outbound connections before authentication succeeds, and MUST wait for TLS handshake completion before verifying standard tokens;
    - If the server rejects 0-RTT, the client MUST reopen the `Connect` stream on the 1-RTT connection and send standard `Authenticate`.
2. **Optional extension: Early-Auth (TLS 1.3 Early Exporter)**:
    - MUST be disabled by default and used only when **both** client and server explicitly opt in;
    - The client derives a 32-byte early token via the TLS 1.3 early keying material exporter (`early_exporter_master_secret`, [RFC8446] Section 7.5) with the same `Label` (16 raw UUID bytes) and `Context` (raw password bytes), sending `Authenticate` and bounded replayable early data in 0-RTT (for example, retrying at most 16 KiB of TCP payload only on explicit `ZeroRttRejected`, while never requeuing early UDP packets or retrying ambiguous writes);
    - An opted-in server MAY first test the early exporter against known users (MUST NOT admit an unknown user via the dummy credential), and MUST fall back to waiting for handshake completion and verifying with the standard exporter on mismatch so standard 0-RTT clients remain interoperable;
    - **Interoperability and replay warning**: A server that only supports the standard exporter cannot verify early tokens. Implementations enabling 0-RTT or Early-Auth MUST NOT rely on 0-RTT for replay protection, as early data (including early `Connect`/`Packet` side effects) is inherently replayable.

### 9.2. Encryption

All TUIC commands and payloads are protected by the underlying QUIC (TLS 1.3) layer, providing confidentiality, integrity, and transport-level replay protection.

### 9.3. Denial of Service (DoS) Mitigation

- **Resource exhaustion**:
    - Bound concurrent UDP associations per connection (e.g., 1024) and incomplete fragment groups per association (e.g., 1000), and enforce both idle and creation-age expiration on incomplete groups;
    - Enforce dual-tier reassembly memory budgets per association (e.g., 2 MiB) and per connection (e.g., 16 MiB), charging slot metadata overhead as well as payload bytes so an attacker cannot exhaust memory with empty or tiny fragments;
    - Cap concurrent QUIC DATAGRAM handler tasks per connection (e.g., 256) and drop excess unreliable datagrams under overload instead of letting queues grow unbounded.
- **Slow-association backpressure isolation**: On the QUIC DATAGRAM receive path, when an individual UDP association's delivery queue is full, implementations SHOULD drop incoming packets rather than blocking the shared connection receive loop, preventing one slow association from stalling other associations, heartbeats, or shutdown. Unidirectional-stream `Packet` handlers MAY wait on per-association capacity under QUIC flow control.
- **Amplification abuse**: Servers SHOULD rate-limit UDP forwarding and MAY restrict reachable target addresses (such as blocking loopback and private networks via ACLs).

### 9.4. Privacy Considerations

Target addresses are encrypted inside QUIC, but packet sizes and timing may still leak traffic patterns. Deployments requiring stronger resistance SHOULD consider traffic padding.

## 10. References

### 10.1. Normative References

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC4122]** Leach, P., Mealling, M., and R. Salz, "A Universally Unique Identifier (UUID) URN Namespace", RFC 4122, July 2005.
- **[RFC5705]** Rescorla, E., "Keying Material Exporters for Transport Layer Security (TLS)", RFC 5705, March 2010.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- **[RFC8446]** Rescorla, E., "The Transport Layer Security (TLS) Protocol Version 1.3", RFC 8446, August 2018.
- **[RFC9000]** Iyengar, J., Ed., and M. Thomson, Ed., "QUIC: A UDP-Based Multiplexed and Secure Transport", RFC 9000, May 2021.
- **[RFC9221]** Pauly, T., Kinnear, E., and D. Schinazi, "An Unreliable Datagram Extension to QUIC", RFC 9221, March 2022.

### 10.2. Informative References

- **[RFC9114]** Bishop, M., Ed., "HTTP/3", RFC 9114, June 2022.

## Appendix A. Example Packet Encodings

### A.1. Authenticate Command

```text
Version: 0x05
Type:    0x00
UUID:    550e8400-e29b-41d4-a716-446655440000
TOKEN:   [32 bytes of derived key material]

Hex (first 18 bytes):
05 00 55 0e 84 00 e2 9b 41 d4 a7 16 44 66 55 44
00 00 [32-byte TOKEN...]
```

### A.2. Connect Command (IPv4)

```text
Version:   0x05
Type:      0x01
Addr Type: 0x01 (IPv4)
Address:   192.0.2.1
Port:      80

Hex:
05 01 01 c0 00 02 01 00 50
```

### A.3. Packet Command (Initial Fragment)

```text
Version:        0x05
Type:           0x02
Association ID: 0x0001
Packet ID:      0x0042
Frag Total:     2
Frag ID:        0
Size:           1183
Addr Type:      0x01 (IPv4)
Address:        203.0.113.1
Port:           53

Hex (header only, 17 bytes):
05 02 00 01 00 42 02 00 04 9f 01 cb 00 71 01 00 35
[Payload follows...]
```

### A.4. Packet Command (Subsequent Fragment)

```text
Version:        0x05
Type:           0x02
Association ID: 0x0001
Packet ID:      0x0042
Frag Total:     2
Frag ID:        1
Size:           500
Addr Type:      0xFF (None)

Hex (header only, 11 bytes):
05 02 00 01 00 42 02 01 01 f4 ff
[Payload follows...]
```

## Appendix B. Implementation Checklist

Implementers SHOULD verify support for:

- [ ] QUIC over TLS 1.3 with default `h3` or verbatim explicitly configured ALPN lists
- [ ] Protocol version `0x05` and command tag `0x00..=0x04` validation, plus one-command-per-unidirectional-stream framing with `FIN`
- [ ] All five commands (`Authenticate`, `Connect`, `Packet`, `Dissociate`, `Heartbeat`) with isolated channel-mismatch handling
- [ ] All four address types (`Domain`, `IPv4`, `IPv6`, `None`), with UTF-8 byte-length checks, UTF-8 validation, and empty-domain rejection
- [ ] Big-endian encoding for all multi-byte integers
- [ ] TLS 1.3 Keying Material Exporter authentication (16 raw UUID bytes as label, raw password bytes as context), with authentication deadline, attempt bounds, duplicate-auth rejection, and constant-time anti-enumeration verification
- [ ] Bidirectional QUIC stream TCP relaying with exact `Connect` header/address reads and bidirectional half-close propagation
- [ ] Connection-scoped Full Cone UDP relaying with unidirectional-stream fallback for both `Packet` and `Heartbeat` when the peer lacks DATAGRAM support, and reception on both transports
- [ ] Hard `65535`-byte payload ceiling, `<= 255` fragment limit, atomic rejection of invalid plans and empty-payload fragmentation edges, and saturating arithmetic for header overhead calculations
- [ ] Deterministic reassembly rejecting invalid/conflicting fragment fields and truncated frames, handling out-of-order fragment-0 targets and duplicates safely, enforcing dual idle/creation lifetimes, and resetting state on key reuse after eviction
- [ ] Per-association and per-connection reassembly memory budgets, DATAGRAM task caps, slow-association backpressure isolation, and (when HTTP/3 masquerading is enabled) 2-byte lazy prefix classification with independent masquerade budgets
