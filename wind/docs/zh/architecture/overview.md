# 架构与 Crate 总览

Wind 将代理运行时拆分为一组职责单一、边界清晰的 Rust crate（Edition 2024，MSRV 1.85）。核心数据面抽象与协议实现解耦，上层应用（如独立 `wind` 二进制、TUIC 与 Breeze）通过 `App` 和 `Plugin` 按需装配所需组件。

## 分层架构

```text
+----------------------------------------------------------------------+
|                应用装配层（wind CLI / tuic / breeze）                |
+----------------------------------------------------------------------+
|  协议实现层    wind-socks      wind-tuic          wind-naive         |
+----------------------------------------------------------------------+
|  基础能力层    wind-base   wind-quic   wind-acl   wind-dns  wind-acme |
|                           wind-geodata  wind-rule                    |
+----------------------------------------------------------------------+
|  核心抽象层                       wind-core                          |
+----------------------------------------------------------------------+
```

数据流在一次请求中的典型路径如下：

1. **入站（`AbstractInbound`）**接受客户端连接，完成协议握手与认证（可接入 `InboundHooks`），构造包含目标地址、网络类型、来源与用户身份的 `FlowContext`。
2. **调度器（`Dispatcher<R>`）**接管流：
   - 若入站绑定了固定出站（`with_outbound`），直接转发至该出站并跳过路由器；
   - 否则调用静态分发的 **`Router`** 决定 `RouteAction::Forward(tag)` 或 `RouteAction::Reject(reason)`；对于带安全防护的路由器（如 `wind-acl`），还可经 `route_with_target` 钉住校验通过的目标 IP。
   - 对于 UDP 会话，`Dispatcher` 等待首个数据报到达后再按真实目标地址触发路由，并在后续对每个数据报调用 `prepare_udp_target` 做逐包校验。
3. **出站（`Outbound`）**建立到目标或上游代理的连接，并通过双向中继（`copy_bidirectional` 或 `UdpStream` 通道）转发数据。

## Workspace Crate 总览

工作区包含 13 个成员 crate，除顶层二进制 `wind` 采用 `AGPL-3.0-or-later` 外，其余库 crate 均为 `MIT OR Apache-2.0`（`wind-naive` 另附 `MPL-2.0` 声明）：

| Crate | 默认 Features | 关键能力 | 验证 |
| --- | --- | --- | --- |
| `wind` | `[]` | 独立 CLI 二进制与装配插件；支持 YAML/TOML 配置、`socks`/`http`/`mixed`/`tunnel` 入站及 `socks`/`tuic`/`naive`/`load-balance` 出站 | — |
| `wind-core` | `["quic"]` | 核心抽象：`App`/`Plugin`、`Dispatcher`/`Router`、`AbstractInbound`/`Outbound`、`FlowContext`、`TargetAddr`、`ActiveConnections`、`InboundHooks`、`StatsCollector`、`copy_bidirectional`、`Resolver` | Verus |
| `wind-base` | 无 | 通用转发组件：`DirectOutbound`、`LazyOutbound`、`LoadBalanceOutbound`、`TunnelTcpInbound`/`TunnelUdpInbound` | Verus |
| `wind-quic` | `["quiche"]` | 后端无关 QUIC 句柄抽象（`QuicConnection`/`QuicSendStream`/`QuicRecvStream`），统一 `quinn` 与 `tokio-quiche`，提供 `CertStore`、ECH 与 `h3_adapter` | — |
| `wind-tuic` | `["server", "client", "quinn", "quiche", "aws-lc-rs", "masquerade"]` | TUIC v5 服务端与客户端实现；泛化在 `wind-quic` 上，支持双后端、UDP 分片重组与 HTTP/3 伪装 | Verus + Vest |
| `wind-socks` | 无 | SOCKS4/4a/5 与 HTTP/1.1 入站（含 `Mixed` 首字节嗅探、认证与 UDP ASSOCIATE）及 SOCKS5 TCP/UDP 出站 | Verus + Vest |
| `wind-naive` | `[]` | 基于 `cronet-rs` 的 NaïveProxy 出站（HTTP/2 & QUIC CONNECT + padding）、UoT v2 UDP 与 `SocketPolicy` | Verus + Vest |
| `wind-acl` | 无 | nftables 风格 ACL 中间表示（`Ruleset`/`Chain`/`NamedSet`/`VerdictMap`）、保序优化器、`apernet` 与 `metacubex` 前端、`AclEngine` 与环回/私网防护 | Verus |
| `wind-rule` | 无 | 零内部依赖的叶子 crate：MetaCubeX/Clash 规则模型、解析器与 `MatchContext` 匹配 | — |
| `wind-geodata` | 无 | 将 `geosite.dat` / `geoip.dat` 编译为带 16 字节头部的 `rkyv` 零拷贝 `memmap2` 快照，启动期全量校验 | Verus |
| `wind-dns` | 无 | 基于 `hickory-resolver` 的自定义 DNS（UDP/TCP/DoT/DoH）与地址栈偏好（`StackPrefer`） | — |
| `wind-acme` | `["aws-lc-rs", "resolver"]` | ACME HTTP-01 自动签发与续期（`resolver` 内存热解析与 `http01` 文件落盘两种模式）及 ECDSA P-256 自签证书生成 | — |
| `wind-test` | `["aws-lc-rs"]` | 跨 crate 集成测试 harness 与基准测试（`arc_bench`、`acl_routing`、`tcp_relay`） | — |

工作区根 `Cargo.toml` 通过 `[patch.crates-io]` 将 `quiche`、`tokio-quiche` 和 `datagram-socket` 统一固定到 `rust-proxy/quiche` 的同一提交；`quinn` 使用 `bbrv3` 分支并配套 `quinn-congestions`。

## `wind-core` 核心抽象

### 应用组装与生命周期（`App` / `Plugin`）

`App<R: Router>` 采用构建器模式组合整个进程生命周期，内部共享由 `TaskTracker` 与 `CancellationToken` 组成的 `AppContext`：

- **可插拔组件**：支持 `add_plugin`、`add_outbound`、`set_router`、`add_inbound_with`、`add_inbound_with_outbound` 与 `own_running_inbound`（托管先于主构建流程启动的传输依赖型入站）。
- **认证与连接钩子**：
  - `TuicAuthenticator::lookup(&Uuid)` 返回 `(UserId, password_bytes)`，由核心层以常量时间完成令牌核验；
  - `UserPassAuthenticator::authenticate(user, pass)` 用于 HTTP Basic 与 SOCKS5 密码认证；内置 `StaticUserPass` 对用户名与密码均执行不短路的常量时间比较；
  - `ConnectionHooks` 提供 `on_connect`、`on_authenticated`（可返回 `ConnectDecision::Accept` 或 `Reject(reason)` 实施准入否决）和 `on_disconnect`，多个钩子自动通过 `FanOutConnectionHooks` 组合。
- **流量统计与活跃连接**：
  - `StatsCollector` 基于 `DashMap<UserId, UserStatsData>` 与 `portable_atomic::AtomicU64`（兼容 32 位平台），`reset_all()` 原子排空计数器并清理零值，当 `TrafficSink::submit` 失败时通过 `restore()` 无损回滚；
  - 采样周期（`set_sample_interval`）与上报周期（`set_flush_interval`，默认 `60s`）可独立配置；
  - `ActiveConnections` 增量维护每用户活跃连接数（`count_for` 为 O(1)）。调用 `kick_user` 会取消该用户所有连接的 token，但保留条目与计数直至连接真正完成注销，避免被踢连接退出前抢占配额。
- **优雅关停**：收到 `Ctrl-C` / `SIGTERM` 或外部取消信号后，`App::run` 先执行最终流量上报（最多重试 3 次，间隔 `100ms`），随后取消根 token、关闭 `TaskTracker`，并在 `shutdown_timeout`（默认 `10s`）上限内等待任务排空。

### 流抽象与双向中继

- **TCP 流**：`AbstractTcpStream` 要求 `AsyncRead + AsyncWrite + Send + Unpin`（不要求 `Sync`，以兼容 `quiche` 的 `PollSender`）。
- **UDP 流**：`UdpStream` 由一对 `mpsc` 通道组成，传输携带 `source`、`target` 与 `Bytes` 载荷的 `UdpPacket`。
- **双向复制与半关闭**：`copy_bidirectional(a, b, half_close_timeout)` 使用 64 KiB 双向缓冲区，两个方向独立在 `Reading → Writing` 间循环，单向背压不会阻塞反方向。当任一读端观察到 EOF 后，对应写端排空缓存并执行 `poll_shutdown` 传播 FIN，同时启动半关闭空闲计时器（`Duration::ZERO` 表示禁用；任意方向产生读写或关闭进展都会续期计时器）。
