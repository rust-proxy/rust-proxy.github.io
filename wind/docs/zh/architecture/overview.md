# 架构与 Crate 总览

Wind 将代理运行时拆分为一组职责单一、边界清晰的 Rust crate（Edition 2024）。核心数据面抽象与协议实现解耦，上层应用（如独立 `wind` 二进制、TUIC 与 Breeze）通过 `App` 和 `Plugin` 按需装配所需组件。

## 分层架构

```text
+----------------------------------------------------------------------+
|                应用装配层（wind CLI / tuic / breeze）                |
+----------------------------------------------------------------------+
|  协议实现层  wind-socks  wind-tuic  wind-hysteria2  wind-naive       |
+----------------------------------------------------------------------+
|  基础能力层    wind-base   wind-quic   wind-acl   wind-dns  wind-acme |
|                           wind-geodata  wind-rule  wind-sniff        |
+----------------------------------------------------------------------+
|  核心抽象层                       wind-core                          |
+----------------------------------------------------------------------+
```

数据流在一次请求中的典型路径如下：

1. **入站（`AbstractInbound`）**接受客户端连接，完成协议握手与认证（可接入 `InboundHooks`），构造包含目标地址、网络类型、来源与用户身份的 `FlowContext`。
2. **调度器（`Dispatcher<R, O>`）**接管流：
    - 若入站绑定了固定出站（`with_outbound`），直接转发至该出站并跳过路由器；
    - 否则，`Router::route` 接收 `RouteRequest::Flow` 或 `RouteRequest::Sniffed`，返回 `RouteDecision`。`action` 可拒绝、选择首个注册的出站或按名称精确转发。未知标签会报错。`checked_target` 可携带策略校验过的地址。
    - UDP 首包确定会话出站。后续数据报通过 `RouteRequest::UdpPacket` 单独检查目的地址，保持原出站。
3. **出站（`Outbound`）**建立到目标或上游代理的连接，并通过双向中继（`copy_bidirectional` 或 `UdpStream` 通道）转发数据。

## Workspace Crate 总览

Wind 0.5.0 包含 15 个成员。`wind` 二进制使用 `AGPL-3.0-or-later`，其余成员继承工作区的 `MPL-2.0` 许可证。

| Crate | 默认 Features | 关键能力 | 验证 |
| --- | --- | --- | --- |
| `wind` | `[]` | 独立 CLI 二进制与装配插件；支持 YAML/TOML 配置、`socks`/`http`/`mixed`/`tunnel` 入站及 `socks`/`tuic`/`hysteria2`/`naive`/`load-balance` 出站 | — |
| `wind-core` | `[]` | 核心抽象：`App`/`Plugin`、`Dispatcher`/`Router`、`AbstractInbound`/`Outbound`、`FlowContext`、`TargetAddr`、`ActiveConnections`、`InboundHooks`、`StatsCollector`、`copy_bidirectional`、`Resolver` | Verus |
| `wind-base` | 无 | 通用转发组件：`DirectOutbound`、`LazyOutbound`、`LoadBalanceOutbound`、`TunnelTcpInbound`/`TunnelUdpInbound` | Verus |
| `wind-quic` | `["quiche"]` | 后端无关 QUIC 句柄抽象（`QuicConnection`/`QuicSendStream`/`QuicRecvStream`），统一 `quinn` 与 `tokio-quiche`，提供 `CertStore`、ECH 与 `h3_adapter` | — |
| `wind-tuic` | `["server", "client", "quinn", "quiche", "masquerade"]` | TUIC v5 服务端与客户端实现；泛化在 `wind-quic` 上，支持双后端、UDP 分片重组与 HTTP/3 伪装 | Verus + Vest |
| `wind-hysteria2` | `["client"]` | Hysteria 2 客户端、HTTP/3 认证、TCP 中继与 UDP 分片 | Verus |
| `wind-sniff` | `[]` | 有界读取 TLS ClientHello 并向上游回放已读字节 | — |
| `wind-socks` | 无 | SOCKS4/4a/5 与 HTTP/1.1 入站（含 `Mixed` 首字节嗅探、认证与 UDP ASSOCIATE）及 SOCKS5 TCP/UDP 出站 | Verus + Vest |
| `wind-naive` | `[]` | 基于 `libcronet` 的 NaïveProxy 出站（HTTP/2 & QUIC CONNECT + padding）、UoT v2 UDP 与 `SocketPolicy` | Verus + Vest |
| `wind-acl` | 无 | nftables 风格 ACL 中间表示（`Ruleset`/`Chain`/`NamedSet`/`VerdictMap`）、保序优化器、`apernet` 与 `metacubex` 前端、`AclEngine` 与环回/私网防护 | Verus |
| `wind-rule` | 无 | 零内部依赖的叶子 crate：MetaCubeX/Clash 规则模型、解析器与 `MatchContext` 匹配 | — |
| `wind-geodata` | `["dat", "mmdb"]` | GeoSite、GeoIP、ASN 与命名规则集的 v5 快照，按块校验 | Verus, Vest |
| `wind-dns` | 无 | 基于 `hickory-resolver` 的自定义 DNS（UDP/TCP/DoT/DoH）与地址栈偏好（`StackPrefer`） | — |
| `wind-acme` | `["resolver"]` | ACME HTTP-01 自动签发与续期（`resolver` 内存热解析与 `http01` 文件落盘两种模式）及 ECDSA P-256 自签证书生成 | — |
| `wind-test` | `[]` | 跨 crate 集成测试 harness 与基准测试（`arc_bench`、`acl_routing`、`tcp_relay`） | — |

外部项目的稳定版 Rust 设置、QUIC 依赖及 feature 组合见[传输与构建](../guide/building-and-transports.md#quic-backends)。

## `wind-core` 核心抽象

### 应用组装与生命周期（`App` / `Plugin`）

`App<R, O>` 以具体的路由器和出站类型装配应用。`Plugin<R, O>` 在启动阶段通过 `Startup` 注册出站、路由和监听器。重复出站名会报错。需要提前启动的隧道使用 `Startup::start_dependency`。

- **启动** 默认时限为 30 秒。每个监听器通过 `InboundStart::ready` 报告就绪，全部就绪后才触发 `run_with_ready` 的回调。启动失败时回滚，运行中必要监听器意外退出会停止整组并返回错误。
- **认证与准入** `wind-tuic` 提供 `TuicAuthenticator`，`wind-socks` 提供 `UserPassAuthenticator`。`TcpAdmission` 默认允许 4096 个 TCP 会话，每个来源最多 512 个。许可覆盖握手和连接生命周期。
- `set_sample_interval` 和 `set_flush_interval` 分别控制采样与提交周期，默认均为 60 秒。启动时限、采样周期和提交周期都必须大于零。
- **关停与流量** 宿主持有 `AppHandle`，组件通过 `AppContext` 创建任务。`App::run` 等待宿主调用 `AppHandle::cancel`，不自动安装系统信号处理器。可用 `run_until` 传入关停信号。关停时先结束进行中的周期上报，再排空连接与采样任务，最后提交剩余流量。整个过程默认限时 10 秒，超时或最终提交失败会返回错误。

### 流抽象与双向中继

- **TCP 流**：`AbstractTcpStream` 要求 `AsyncRead + AsyncWrite + Send + Unpin`（不要求 `Sync`，以兼容 `quiche` 的 `PollSender`）。
- **转发地址** `RoutedFlow::original_target()` 保留原始请求。出站使用 `forward_target()`，优先采用路由器校验过的地址。
- **UDP 流** 入站提交 `UdpChannels`，出站通过 `UdpStream<R>` 中的 `DatagramReceiver` 按需读取已通过检查的数据报，并通过 `tx` 回送响应。
- **双向复制与半关闭**：`copy_bidirectional(a, b, half_close_timeout)` 使用 64 KiB 双向缓冲区，两个方向独立在 `Reading → Writing` 间循环，单向背压不会阻塞反方向。当任一读端观察到 EOF 后，对应写端排空缓存并执行 `poll_shutdown` 传播 FIN，同时启动半关闭空闲计时器（`Duration::ZERO` 表示禁用；任意方向产生读写或关闭进展都会续期计时器）。
