# TUIC

TUIC 通过 QUIC 中继 TCP 和 UDP 流量。本手册以 Itsusinn/tuic v2.5.0 正式版为基准。该版本实现 TUIC v5 协议，默认关闭 0-RTT。[发布说明](https://github.com/Itsusinn/tuic/releases/tag/v2.5.0) · [协议规范](/wind/zh/protocols/tuic/)

v2.5.0 官方构建默认优先使用 [X25519MLKEM768 混合密钥交换](client.md#post-quantum)，同时兼容只支持传统密钥交换的对端。[TLS 嗅探](server.md#tls-sniffer)默认关闭，客户端和服务端均可按需开启。

## 文档导览

- **初次上手**　[快速开始](getting-started.md) · [Docker 部署](docker.md) · [容器排错](docker.md#排错)
- **生成配置文件**　[服务端配置工作室](/config-studio/?schema=tuic-server) · [客户端配置工作室](/config-studio/?schema=tuic-client)
- **配置服务端**　[服务端手册](server.md) · [TLS 与证书](server.md#tls) · [出站与 ACL](server.md#出站与-acl) · [管理 API 与连接上限](server.md#management)
- **配置客户端**　[客户端手册](client.md) · [证书与 SNI](client.md#tls) · [SOCKS5 上游代理](client.md#socks5-upstream) · [端口转发](client.md#端口转发)
- **调整连接参数**　[拥塞控制](server.md#congestion-control) · [收发窗口](server.md#transport-windows) · [重连与域名解析](client.md#reconnect)
- **进阶指南**　[安全与实验选项](experimental.md) · [ECH 配置](ech.md) · [后量子密钥交换](client.md#post-quantum)

## 从 2.4.x 升级

原有配置可继续使用。v2.5.0 新增 [`bbr3-lfn` 拥塞控制](server.md#congestion-control)，供 Quinn 客户端和服务端按需选择。两端默认仍使用 `bbr`。如果对端仍在使用旧版，只在已升级的一端配置新算法即可。

## 从 2.3.x 升级

客户端和服务端现在都能在 `[backend]` 中[设置收发窗口](server.md#transport-windows)。连接发送窗口的默认值从 16 MiB 调为 20 MiB，默认接收窗口为每条流 8 MiB、每条连接 20 MiB。已有的后端子表仍可使用。

客户端按需连接时，首次连接暂时失败后，新请求可触发[重试](client.md#reconnect)。客户端或服务端的运行任务异常退出时，命令行程序会报告原因并返回非零退出码。

## 相关链接

[全部版本](https://github.com/Itsusinn/tuic/releases) · [项目源码](https://github.com/Itsusinn/tuic)

