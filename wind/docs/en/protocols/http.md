# HTTP Proxy Protocol Specification

- **Document**: HTTP/HTTPS Proxy Protocol Specification (RFC 9110 / RFC 9112 / RFC 9113 / RFC 9114)
- **Category**: Informational
- **Chinese edition**: [简体中文](/wind/zh/protocols/http/)

## Status of This Memo

This document summarizes HTTP/HTTPS forward proxying and `CONNECT` TCP tunneling across HTTP/1.1 [RFC9112], HTTP/2 [RFC9113], and HTTP/3 [RFC9114], together with the concrete constraints implemented by Wind's `wind-socks` HTTP/1.1 proxy inbound (`http` / `mixed` modes). The authoritative Internet Standards are the referenced IETF RFCs.

## Abstract

An HTTP proxy provides two core modes of operation: forward proxying for plaintext HTTP requests and `CONNECT` tunneling for arbitrary TCP traffic. When the client-to-proxy hop is protected by TLS or QUIC, the deployment functions as an HTTPS proxy capable of multiplexing concurrent tunnels and requests over a single HTTP/2 or HTTP/3 connection. This specification defines transport layering, proxy authentication, URI rewriting, hop-by-hop header stripping, `CONNECT` lifecycle semantics, error handling, and security considerations.

## 1. Introduction

### 1.1. Design Goals and Proxy Modes

Standard HTTP proxying supports two complementary traffic-forwarding modes within a single protocol framework:

- **Plain HTTP Forward Proxying**: The proxy acts as an application-layer intermediary, parsing plaintext `http://` requests, validating and rewriting request targets and hop-by-hop headers before forwarding to the origin server, and relaying the response back to the client.
- **`CONNECT` TCP Tunneling**: The proxy opens a raw TCP connection to the requested `host:port` and, upon success, switches both ends into an opaque full-duplex byte-stream tunnel (typically carrying end-to-end encrypted HTTPS/TLS, SSH, or other TCP protocols).

### 1.2. Protocol Layering and Transport Variants

```text
+-------------------------------------------------------------------+
|               Inner Application Traffic (HTTP / TLS / TCP)        |
+-------------------------------------------------------------------+
|         Plain HTTP Forward Proxy  /  HTTP CONNECT TCP Tunnel      |
+-----------------------+-----------------------+-------------------+
|   HTTP/1.1 (RFC 9112) |    HTTP/2 (RFC 9113)  |  HTTP/3 (RFC 9114)|
+-----------------------+-----------------------+-------------------+
|     TCP  or  TLS/TCP  |        TLS/TCP        |   QUIC (TLS 1.3)  |
+-----------------------+-----------------------+-------------------+
```

- **Plain HTTP Proxy**: Clients connect over unencrypted TCP to an HTTP/1.1 proxy; appropriate only on trusted local or private networks.
- **HTTPS Proxy**: The client-to-proxy hop is encrypted with TLS (ALPN `http/1.1` / `h2`) or QUIC (ALPN `h3`), protecting proxy credentials and target hostnames from passive eavesdropping.
- **Related specifications**: For HTTP/2 and HTTP/3 `CONNECT` tunnels augmented with header/payload padding and anti-probing camouflage, see [NaïveProxy](naive.md); for standardized UDP and Layer 3 IP proxying via Extended CONNECT, HTTP Datagrams, and Capsules, see [MASQUE](masque.md).

## 2. Conventions and Terminology

### 2.1. Requirements Language

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

### 2.2. Terminology

- **Client (User Agent)**: The endpoint sending forward-proxy or `CONNECT` requests to the proxy.
- **Proxy**: The intermediary accepting proxy requests, enforcing authentication and policy, and relaying traffic toward targets.
- **Origin Server / Target**: The final destination host and port of proxied traffic.
- **`absolute-form`**: A request-target containing scheme and authority (e.g., `http://example.com:8080/path?q=1`), used for HTTP/1.1 forward-proxy requests.
- **`origin-form`**: A request-target containing only path and optional query (e.g., `/path?q=1`), used when the proxy forwards an HTTP/1.1 request to an origin server.
- **`authority-form`**: A request-target consisting solely of `host:port` (e.g., `example.com:443` or `[2001:db8::1]:443`), used exclusively for `CONNECT`.
- **Hop-by-Hop Header**: A header field meaningful only for a single transport hop that MUST be stripped before forwarding.
- **End-to-End Header**: A header field intended to be preserved through intermediaries to the ultimate recipient.

## 3. Transport Layer and HTTP Versions

### 3.1. HTTP/1.1 Proxy (RFC 9112)

- Operates over plain TCP or TLS (ALPN `http/1.1`).
- Forward-proxy requests MAY reuse persistent connections (`keep-alive`) sequentially.
- Once a `CONNECT` request succeeds with a `2xx` response, the TCP connection transitions permanently from HTTP/1.1 framing to a raw full-duplex byte stream until closed and cannot be reused for subsequent HTTP requests.
- *Mixed-port dispatch*: In Wind's `mixed` inbound, a single TCP listener classifies connections by their first byte: `0x04` routes to SOCKS4/4a, `0x05` routes to SOCKS5, and all other bytes route to the HTTP/1.1 proxy handler.

### 3.2. HTTP/2 and HTTP/3 Proxy (RFC 9113 / RFC 9114)

- Operates over TLS (ALPN `h2`) or QUIC (ALPN `h3`), multiplexing multiple concurrent `CONNECT` tunnels and forward-proxy requests as independent streams on one connection.
- Each established `CONNECT` stream acts as an independent full-duplex byte stream carried in `DATA` frames, with per-stream flow control, half-close (`END_STREAM` / QUIC `FIN`), and reset (`RST_STREAM` in HTTP/2; `RESET_STREAM` / `STOP_SENDING` in HTTP/3).

## 4. Proxy Authentication

### 4.1. Challenge and Credential Format (RFC 7617 / RFC 9110)

When authentication is required and the client omits or supplies invalid credentials, the proxy MUST respond with `407 Proxy Authentication Required` and a `Proxy-Authenticate` challenge (see Section 8 for anti-probing considerations):

```http
HTTP/1.1 407 Proxy Authentication Required
Proxy-Authenticate: Basic realm="Wind"
Content-Length: 0
```

The client then retries with HTTP Basic credentials in `Proxy-Authorization`:

```http
Proxy-Authorization: Basic dXNlcjpwYXNz
```

Parsing and validation rules:

- The scheme name (`Basic`) MUST be matched ASCII case-insensitively.
- The token is decoded with standard Base64 as UTF-8 and split on the **first colon (`:`)** into `username` and `password` (allowing colons inside the password).
- Invalid Base64, invalid UTF-8, a missing colon, or mismatched credentials MUST fail authentication.

### 4.2. Credential Isolation Requirements

`Proxy-Authorization` and `Proxy-Authenticate` are strictly hop-by-hop between client and proxy:

- During plain HTTP forward proxying, the proxy MUST remove `Proxy-Authorization` before sending the request upstream and MUST NOT leak proxy credentials to origin servers.
- Similarly, hop-by-hop `Proxy-Authenticate` headers MUST be stripped before forwarding responses.

## 5. Plain HTTP Request Forwarding

### 5.1. Request-Target Form and Rewriting

In HTTP/1.1, non-`CONNECT` requests sent to a forward proxy MUST use `absolute-form` (HTTP/2 and HTTP/3 express the same components via `:scheme`, `:authority`, and `:path`):

- **Scheme validation**: Only supported plaintext schemes (typically `http`) are accepted; unsupported schemes SHOULD receive `400 Bad Request` or `501 Not Implemented`.
- **Authority validation**: Authorities containing `userinfo` (the `@` delimiter, e.g., `http://user@host/`) MUST be rejected (`400 Bad Request`) to prevent authority confusion and credential smuggling.
- **Default port**: Plain `http://` targets omitting a port default to port `80`. IPv6 literals MUST be enclosed in brackets (e.g., `[2001:db8::1]:8080`), with brackets stripped when parsing the target IP address.
- **Target rewriting**: Before forwarding to the origin server, the proxy MUST rewrite the HTTP/1.1 `absolute-form` target into `origin-form` (path and optional query, defaulting to `/` when absent) and set `Host` from the target authority.

### 5.2. Hop-by-Hop Header Removal

Before forwarding in either the request or response direction, the proxy MUST remove all hop-by-hop headers:

1. Remove every header name listed (comma-separated) in `Connection` as well as legacy `Proxy-Connection` headers.
2. Unconditionally remove the standard and legacy hop-by-hop headers:
    - `Connection`
    - `Proxy-Connection`
    - `Keep-Alive`
    - `Proxy-Authorization`
    - `Proxy-Authenticate`
    - `TE`
    - `Trailer`
    - `Transfer-Encoding`
    - `Upgrade`

The proxy independently owns HTTP message framing (such as `Content-Length` and `chunked` transfer coding) on its client-facing and origin-facing connections.

## 6. TCP Tunneling: The `CONNECT` Method

### 6.1. HTTP/1.1 `CONNECT` Request and Response

In HTTP/1.1, a `CONNECT` request-target MUST use `authority-form` (an explicit `host:port` with no scheme, path, query, or `userinfo`):

```http
CONNECT target.example.com:443 HTTP/1.1
Host: target.example.com:443
```

Upon success, the proxy replies with a `2xx` status (typically `200 Connection Established` or `200 OK`):

```http
HTTP/1.1 200 Connection Established

```

Normative framing constraints ([RFC9110] Section 9.3.6, [RFC9112]):

- Any `2xx` response to `CONNECT` MUST NOT include `Content-Length` or `Transfer-Encoding`; if present, the client MUST ignore them.
- Immediately after the blank line (`\r\n\r\n`) terminating the response headers, all bytes belong to the raw tunneled TCP stream.

### 6.2. HTTP/2 and HTTP/3 `CONNECT` Request and Response

In HTTP/2 [RFC9113] and HTTP/3 [RFC9114], standard TCP `CONNECT` requests MUST obey the following pseudo-header rules:

- MUST include `:method: CONNECT` and `:authority: <host>:<port>`.
- MUST omit `:scheme` and `:path` (distinct from Extended CONNECT in [MASQUE](masque.md), which adds `:protocol`, `:scheme`, and `:path`).

Example request and response:

```http
:method: CONNECT
:authority: target.example.com:443
```

```http
:status: 200
```

Once response headers are sent, both peers relay raw TCP payload bytes over `DATA` frames on that stream.

### 6.3. Connection Upgrade, Half-Close, and Error Handling

- **Upstream dial timing**:
    - A proxy MAY complete DNS resolution and upstream TCP connection establishment before sending `200`, allowing accurate `502` / `504` status responses on failure;
    - Alternatively, a proxy MAY send `200` immediately after validating authentication and target syntax (fast-open / upgrade-then-dispatch) and close or reset the tunnel if upstream dialing subsequently fails.
- **Half-close propagation**: Over HTTP/2 and HTTP/3, receiving `END_STREAM` (or QUIC `FIN`) on a `CONNECT` stream SHOULD shut down the write half of the paired TCP socket while keeping the reverse direction open until the peer finishes.
- **Common status codes**:

| Status Code | Typical Condition |
| --- | --- |
| `200` | `CONNECT` tunnel established, or forwarded HTTP request succeeded |
| `400 Bad Request` | Malformed target URI, missing port on `CONNECT`, or disallowed scheme/path/`userinfo` |
| `403 Forbidden` | Target host, IP range, or port denied by proxy ACL/policy |
| `407 Proxy Authentication Required` | Missing `Proxy-Authorization` or invalid credentials |
| `502 Bad Gateway` | Target DNS failure, upstream connection refused, or malformed upstream HTTP response |
| `504 Gateway Timeout` | Upstream dial or response timeout |

Servers MAY additionally emit the `Proxy-Status` header [RFC9209] (e.g., `dns_error`, `connection_refused`, `destination_ip_prohibited`) for structured error diagnostics.

## 7. Wind Implementation Notes

HTTP proxy support in the Wind workspace is organized as follows:

- **HTTP/1.1 proxy inbound (`wind-socks`, `crates/wind-socks/src/http.rs`)**:
    - Built on `hyper`'s HTTP/1.1 server and exposed through the `http` and `mixed` inbounds, with a `32 KiB` HTTP/1.1 header buffer limit (`max_buf_size`).
    - Shares the same credential store as SOCKS5 when password auth is enabled, challenging unauthenticated requests with `407 Proxy Authentication Required` and `Proxy-Authenticate: Basic realm="Wind"`.
    - Validates `CONNECT` targets strictly (no scheme, no path/query, no `@` userinfo, explicit port required), replies `200 OK`, upgrades the connection, and dispatches TCP relay through the router/outbound.
    - Accepts only `http://` targets without `@` userinfo for plain forwarding (defaulting omitted port to `80`), rewrites the URI to `origin-form`, strips all nominated and standard hop-by-hop headers on both request and response, sets `Host` and upstream `Connection: close`, and returns `502 Bad Gateway` on upstream failure.
- **HTTP/2 and HTTP/3 `CONNECT` outbound (`wind-naive`)**: Provided via the Cronet network stack; see the [NaïveProxy Protocol Specification](naive.md).

## 8. Security Considerations

- **Cleartext credential exposure**: HTTP Basic uses Base64 encoding rather than encryption; transmitting `Proxy-Authorization` or plain `http://` traffic over an unencrypted HTTP proxy exposes credentials and content on untrusted networks. Public deployments MUST use an HTTPS proxy (TLS / QUIC) with strict server certificate verification.
- **SSRF and port abuse**: Proxies MUST enforce ACL/routing restrictions on `CONNECT` and forward-proxy targets (blocking loopback, link-local, cloud metadata endpoints, and unauthorized internal networks/ports) to prevent SSRF and open-relay abuse.
- **HTTP request smuggling**: In forward-proxy mode, strict validation of `Content-Length`, `Transfer-Encoding`, and `Host`, combined with complete removal of `Connection`-nominated hop-by-hop headers, prevents request-boundary desynchronization across proxy hops.
- **Active probing resistance**: Local and enterprise proxies normally respond with `407 Proxy Authentication Required`; censorship-resistant public HTTPS proxies SHOULD NOT emit `407` to unauthenticated probes and should instead behave like a normal web server (see [NaïveProxy](naive.md) and [MASQUE](masque.md)).

## 9. References

### 9.1. Normative References

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC7617]** Reschke, J., "The 'Basic' HTTP Authentication Scheme", RFC 7617, September 2015.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- **[RFC9110]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP Semantics", STD 97, RFC 9110, June 2022.
- **[RFC9112]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP/1.1", STD 99, RFC 9112, June 2022.
- **[RFC9113]** Thomson, M., Ed., and C. Benfield, Ed., "HTTP/2", RFC 9113, June 2022.
- **[RFC9114]** Bishop, M., Ed., "HTTP/3", RFC 9114, June 2022.

### 9.2. Informative References

- **[RFC9209]** Nottingham, M., and P. Sikora, "The Proxy-Status HTTP Response Header Field", RFC 9209, June 2022.
- **[RFC9297]** Schinazi, D., and L. Pardue, "HTTP Datagrams and the Capsule Protocol", RFC 9297, August 2022.
- **[RFC9298]** Schinazi, D., "Proxying UDP in HTTP", RFC 9298, August 2022.
- **[RFC9484]** Pauly, T., Ed., Schinazi, D., Chernyakhovsky, A., Kühlewind, M., and M. Westerlund, "Proxying IP in HTTP", RFC 9484, October 2023.

## Appendix A. Message Exchange Examples

### A.1. HTTP/1.1 Basic Authentication and `CONNECT` Tunnel

```http
# 1. Client sends unauthenticated CONNECT
CONNECT target.example.com:443 HTTP/1.1
Host: target.example.com:443

# 2. Proxy challenges with 407
HTTP/1.1 407 Proxy Authentication Required
Proxy-Authenticate: Basic realm="Wind"
Content-Length: 0

# 3. Client retries with Basic credentials
CONNECT target.example.com:443 HTTP/1.1
Host: target.example.com:443
Proxy-Authorization: Basic dXNlcjpwYXNz

# 4. Proxy responds 200; raw bidirectional byte stream starts after the blank line
HTTP/1.1 200 Connection Established

```

### A.2. HTTP/1.1 Forward Proxy Request Rewriting

Client to proxy:

```http
GET http://example.com/status?v=1 HTTP/1.1
Host: example.com
Proxy-Authorization: Basic dXNlcjpwYXNz
Proxy-Connection: keep-alive
User-Agent: curl/8.0
```

Proxy to origin server (`example.com:80`) after rewriting and hop-by-hop stripping:

```http
GET /status?v=1 HTTP/1.1
Host: example.com
Connection: close
User-Agent: curl/8.0
```

### A.3. HTTP/2 and HTTP/3 `CONNECT` Stream Exchange

```http
# Client sends HEADERS on a new bidirectional stream (no :scheme or :path)
:method: CONNECT
:authority: [2001:db8::1]:443
proxy-authorization: Basic dXNlcjpwYXNz

# Proxy replies with HEADERS on the same stream
:status: 200

# Both sides relay raw TCP bytes in DATA frames until END_STREAM / FIN
```

## Appendix B. Implementation Checklist

Implementers SHOULD verify compliance with the following requirements:

- [ ] Validate `absolute-form` and the `http` scheme for HTTP/1.1 forward proxying, defaulting omitted port to `80`
- [ ] Reject authorities containing `@` (`userinfo`) with `400 Bad Request`
- [ ] Enforce `authority-form` on `CONNECT` (explicit port, no scheme/path/query) and handle bracketed IPv6 literals properly
- [ ] Omit `Content-Length` and `Transfer-Encoding` on HTTP/1.1 `2xx` `CONNECT` responses, and ignore them on the client side
- [ ] Send only `:method: CONNECT` and `:authority` (omitting `:scheme` and `:path`) for standard HTTP/2 and HTTP/3 `CONNECT`
- [ ] Strip all headers nominated in `Connection` / `Proxy-Connection` plus the 9 standard hop-by-hop headers in both directions, never leaking `Proxy-Authorization` to origin servers
- [ ] Match the `Basic` scheme case-insensitively, split UTF-8 credentials on the first `:`, and return `407` with `Proxy-Authenticate` when unauthorized
- [ ] Propagate half-close cleanly and reclaim resources on stream resets for HTTP/2 and HTTP/3 `CONNECT` streams
- [ ] Enforce an explicit request header buffer cap (e.g., `32 KiB`) to prevent memory exhaustion
- [ ] Protect proxy credentials with TLS/QUIC on untrusted networks and enforce ACL/routing restrictions against SSRF and open-relay abuse
