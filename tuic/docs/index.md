---
hide:
  - toc
  - navigation
---

# TUIC

TUIC 通过 QUIC 中继 TCP 和 UDP 流量。本手册以 Itsusinn/tuic v2.3.0 正式版为基准。该版本实现 TUIC v5 协议，默认关闭 0-RTT。[发布说明](https://github.com/Itsusinn/tuic/releases/tag/v2.3.0) · [协议规范](/wind/zh/protocols/tuic/)

v2.3.0 官方构建默认优先使用 [X25519MLKEM768 混合密钥交换](client.md#post-quantum)，同时兼容只支持传统密钥交换的对端。[TLS 嗅探](server.md#tls-sniffer)默认关闭，客户端和服务端均可按需开启。

## 手册导航

- 获取程序、生成最小配置并验证代理链路。[快速开始](getting-started.md)
- 配置服务端的 TLS、路由和管理 API。[服务端](server.md)
- 配置客户端的 SOCKS5 上游和端口转发。[客户端](client.md)
- 生成 ECH 密钥与配置，并在两端启用。[ECH 配置](ech.md)
- 使用官方镜像运行服务端。[Docker 部署](docker.md)
- 配置[安全与实验选项](experimental.md)，了解提前认证的重放风险和关闭心跳后的重连行为。
- 在浏览器中生成两端配置，并逐行查看字段说明。[配置工作室](/config-studio/)

## 其他链接

[全部版本](https://github.com/Itsusinn/tuic/releases) · [项目源码](https://github.com/Itsusinn/tuic)

