# Protocol Specifications

This section collects protocol specifications implemented or referenced by the Wind workspace. Chinese and English editions maintain matching section numbering and normative requirements for implementation and interoperability testing.

| Protocol | Summary |
| --- | --- |
| **[TUIC v5](tuic.md)** | Command-driven TCP/UDP multiplexed proxy protocol (`0x05`) over QUIC and TLS 1.3, implemented by `wind-tuic`. |
| **[AnyTLS v2](anytls.md)** | Multiplexed proxy protocol over standard TLS with dynamic padding schemes and active-probe fallback. |
| **[NaïveProxy](naive.md)** | Censorship-resistant proxy protocol over standard HTTP/2 and HTTP/3 reusing browser network stack behavior, implemented by `wind-naive`. |
| **[Hysteria 2](hysteria2.md)** | High-speed QUIC TCP/UDP proxy protocol with HTTP/3 masquerade authentication and congestion rate signaling. |
| **[MASQUE](masque.md)** | IETF HTTP Datagrams and Capsules proxy tunnel family (`CONNECT-UDP`, `CONNECT-IP`) and ecosystem interoperability notes. |
| **[HTTP Proxy](http.md)** | HTTP/1.1, HTTP/2, and HTTP/3 forward proxying and `CONNECT` TCP tunneling, with `wind-socks` inbound notes. |
| **[SOCKS](socks.md)** | SOCKS4, SOCKS4a, and SOCKS5 (including `UDP ASSOCIATE`) wire format and state machines, implemented by `wind-socks`. |

For workspace design documents and the authoring template, see [Design Specifications](../design/index.md).
