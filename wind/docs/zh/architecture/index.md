# 框架与工程

本节面向将 Wind 作为 Rust 库集成或参与工作区开发的贡献者，涵盖核心架构、路由与基础服务、运行时状态机及形式化验证。

- **[架构与 Crate 总览](overview.md)**：`App`/`Plugin`/`Dispatcher` 核心抽象，以及工作区全部 13 个 crate 的职责与 feature 矩阵。
- **[路由与基础服务](routing-and-services.md)**：`wind-acl`、`wind-rule`、`wind-geodata`、`wind-dns`、`wind-acme` 与 `wind-base` 的设计与当前能力边界。
- **[运行时状态机](state-machines.md)**：连接、流、认证、重连、证书轮换与任务排空的状态转换及排障对照表。
- **[形式化验证](verification.md)**：使用 Verus 证明的关键并发/路由/协议不变量、Vest 线格式编解码器与本地验证命令。
