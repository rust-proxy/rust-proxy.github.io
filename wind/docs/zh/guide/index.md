# 使用指南

本节面向需要构建、配置或部署独立 `wind` 进程的用户，按从入门到进阶的顺序介绍安装、配置、入站/出站、链式代理与传输构建选项。

- **[快速开始](getting-started.md)**：从源码构建 `wind`，生成初始配置并验证代理链路。
- **[CLI 与配置](cli-and-config.md)**：命令行参数、YAML/TOML 配置发现优先级、`WIND_` 环境变量覆盖与静态校验规则。
- **[入站与出站](inbounds-and-outbounds.md)**：`socks`、`http`、`mixed`、`tunnel` 入站与 `socks`、`tuic`、`hysteria2`、`naive`、`load-balance` 出站的完整字段参考。
- **[链式代理](chain-proxy.md)**：结合入站固定出口、`tunnel` 入站与 SOCKS5 UDP 出站组装多跳传输链路。
- **[传输与构建](building-and-transports.md)**：Quinn / Quiche 双 QUIC 后端、ECH、Cronet 动态加载与静态链接选项，以及 `SocketPolicy`。
