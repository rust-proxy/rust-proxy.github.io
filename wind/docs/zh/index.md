---
hide:
  - toc
  - navigation
---

# Wind

Wind 是一个使用 Rust（Edition 2024）编写的模块化代理框架与独立代理工具。它面向 [TUIC](https://github.com/Itsusinn/tuic)、[Breeze](https://github.com/rust-proxy/breeze) 等代理软件提供共享的异步传输、协议编解码、路由引擎、DNS、ACME 与流量统计基础设施，同时也提供一个开箱即用的独立 CLI 进程。

本手册以 `wind` 工作区（`0.5.0`）源码为基准，提供完整的简体中文与 [English](/wind/en/) 双语文档，可通过右上角语言按钮在任意页面实时切换。

## 使用指南

适合需要构建、配置或部署独立 `wind` 进程的用户：

- **[快速开始](guide/getting-started.md)**：从源码构建 `wind`，生成初始配置并验证代理链路。
- **[CLI 与配置](guide/cli-and-config.md)**：命令行参数、YAML/TOML 配置发现优先级、环境变量与静态校验规则。
- **[入站与出站](guide/inbounds-and-outbounds.md)**：`socks`、`http`、`mixed`、`tunnel` 入站与 `socks`、`tuic`、`hysteria2`、`naive`、`load-balance` 出站的完整字段参考。
- **[链式代理](guide/chain-proxy.md)**：使用入站固定出口、`tunnel` 入站与 SOCKS5 UDP 出站组装多跳传输链路。
- **[传输与构建](guide/building-and-transports.md)**：Quinn / Quiche 双 QUIC 后端、ECH、Cronet 动态加载与静态链接选项。

## 框架与工程

适合将 Wind 作为 Rust 库集成或参与开发的贡献者：

- **[架构与 Crate 总览](architecture/overview.md)**：`App`/`Plugin`/`Dispatcher` 核心抽象与工作区全部 15 个 crate 的职责和 feature 矩阵。
- **[路由与基础服务](architecture/routing-and-services.md)**：`wind-acl`、`wind-rule`、`wind-geodata`、`wind-dns`、`wind-acme` 与 `wind-base` 的设计与能力边界。
- **[运行时状态机](architecture/state-machines.md)**：连接、流、认证、重连、证书轮换与任务排空的状态转换及排障对照表。
- **[形式化验证](architecture/verification.md)**：使用 Verus 验证的关键并发/路由/协议不变量、Vest 线格式编解码器与本地验证命令。

## 协议与设计规范

中英文规范保持章节编号与规范性要求严格同步：

- **协议规范**：[TUIC v5](protocols/tuic.md) · [AnyTLS v2](protocols/anytls.md) · [NaïveProxy](protocols/naive.md) · [Hysteria 2](protocols/hysteria2.md) · [MASQUE](protocols/masque.md) · [HTTP 代理](protocols/http.md) · [SOCKS](protocols/socks.md)
- **设计规范**：[ACL 中间表示](design/acl-ir.md) · [Config DSL v6](design/config-dsl.md) · [RFC 模板](design/rfc-template.md)

---

[源码仓库](https://github.com/rust-proxy/wind) · [文档仓库](https://github.com/rust-proxy/rust-proxy.github.io) · [TUIC 用户手册](/tuic/)
