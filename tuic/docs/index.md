---
hide:
  - toc
  - navigation
---

# TUIC

TUIC 是基于 QUIC 的低延迟代理协议，支持 TCP 和 UDP 流量。本文档以 Itsusinn/tuic 的 [v2.0.0 正式版](https://github.com/Itsusinn/tuic/releases/tag/v2.0.0)为基准。程序实现的是 [TUIC v5 协议](/wind/tuic/)，0-RTT 默认关闭。


## 手册导航

- [快速开始](getting-started.md)：获取程序、最小配置、启动与验证。
- [服务端](server.md)：启动、TLS、路由和管理 API。
- [客户端](client.md)：启动、SOCKS5 上游和端口转发。
- [ECH 配置](ech.md)：生成密钥与配置，设置服务端和客户端。
- [Docker 部署](docker.md)：使用官方镜像运行服务端。
- [配置编辑器](/config-editor/)：在浏览器本地分别生成服务端与客户端配置，预览区逐行显示字段说明。

## 其他链接

[程序下载](https://github.com/Itsusinn/tuic/releases) · [项目源码](https://github.com/Itsusinn/tuic) · [协议规范](/wind/tuic/)

