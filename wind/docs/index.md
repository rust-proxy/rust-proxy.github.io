---
hide:
  - toc
  - navigation
---

# Wind

Wind 是一个代理框架，为 TUIC、AnyTLS、NaïveProxy、Hysteria 2 等协议实现提供共用的传输、路由和配置组件。

本手册收录 Wind 的中文协议规范与设计文档，并同时提供 [English specifications](specs/index.md)。

## 协议规范

- [TUIC](tuic.md)：基于 QUIC 的代理协议。
- [AnyTLS](anytls.md)：在 TLS 之上多路复用的代理协议。
- [NaïveProxy](naive.md)：基于 HTTP/2 与 TLS 的代理协议。
- [Hysteria 2](hyteria.md)：基于 QUIC 的代理协议。

## 配置与路由

- [入站固定出口与链式代理](chain-proxy.md)：Tunnel、SOCKS5 UDP 出站与 TUIC 上游代理。
- [Config DSL](config-dsl.md)：静态配置描述语言。
- [ACL 中间表示](acl-ir.md)：借鉴 nftables 规则模型的路由中间表示。

[源码仓库](https://github.com/rust-proxy/wind) · [文档仓库](https://github.com/rust-proxy/rust-proxy.github.io)
