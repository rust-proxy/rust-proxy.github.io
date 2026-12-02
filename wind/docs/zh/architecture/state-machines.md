# 运行时状态机

本页汇总 `wind` 工作区中的关键运行时状态机，说明每个组件负责的状态转换及其可观察行为。在单条连接上，发送、接收与认证可以独立推进；排查连接停滞时，可先定位调用方正在等待哪个事件，再对照下表找到负责产出该事件的组件。

关于这些状态转换经形式化证明的性质与前置假设，见 [形式化验证](verification.md)。

## 连接与流

| 归属组件 | 源码位置 | 状态转换与可观察行为 |
| --- | --- | --- |
| 双向 TCP 中继与单向 `Phase` | `wind-core/src/io.rs`<br>`wind-core/src/io/direction.rs` | 两个方向各自在 `Reading → Writing → Reading` 间独立循环；短写会保留偏移量供下次继续写出。读到 EOF 后进入 `ShuttingDown → Done`。非零半关闭超时下，任一侧读到 EOF 即把 `HalfCloseTimer` 从 `AwaitingEof` 置为 `Armed`，同时覆盖两侧待完成写操作与关闭；零超时选择 `Disabled`；任一方向有进展均重置计时器。 |
| Quiche 握手 `HandshakeState` | `wind-quic/src/quiche/driver.rs` | `Negotiating` 持有连接句柄及交付用的 oneshot 发送端。握手回调执行 ECH 校验并记录协商参数后进入 `Established`。连接关闭时，驱动先保存最终流量计数，再唤醒等待 `closed()` 的调用者。 |
| Quiche 接收半流 `ReceivePhase` | `wind-quic/src/quiche/driver.rs` | `Open` 转换为 `FinPending` 或 `ResetPending(code)`。读端在看到任一终结事件前会先消费完缓冲数据；reset 错误码需要通道槽位，因此驱动会保留它直到读端腾出槽位；丢弃发送端会让读端观察到 EOF。 |
| Quiche 发送半流 `SendPhase` | `wind-quic/src/quiche/driver.rs` | 无本地写端的流始于 `Absent`。优雅关闭遵循 `Open → Draining → Finished`，在排空排队数据后发送 FIN；显式 RESET 直接进入 `Failed`；写错误进入 `FailedPendingFin` 并尽力发送 FIN。达到出站队列上限时，`Backpressured` 暂存接收端；队列回落到上限以下后恢复 `Open` 并归还接收端。 |
| HTTP/3 适配器与前缀回放 | `wind-quic/src/h3_adapter.rs`<br>`wind-quic/src/prefixed.rs` | `H3Send.pending` 缓存部分写出的帧，完成当前帧并 flush 底层写端后才接受下一帧或结束流。双向与单向流各自拥有独立的 `OpenAttempt` 槽位，`Opening` 跨 poll 复用同一 future，成功或出错后回到 `Idle`。接收侧 `PrefixedRecv` 先回放协议分类期已读出的前缀字节，再读底层流。 |
| Quinn 共享 UDP 套接字 | `wind-quic/src/quinn/udp.rs` | 遇到特定对端网络错误时，`retry` 持有一个定时器并在到期后恢复接收；本地套接字错误直接向调用者传播。 |
| TUIC 服务端认证 `AuthState` | `wind-tuic/src/server/mod.rs`<br>`wind-tuic/src/server/authentication.rs` | 每条连接在原始认证截止时间内最多受理 3 条 `Authenticate` 命令。处于 `Pending` 时按受理顺序核验并丢弃超额命令；未知用户或令牌错误消耗一次机会，前两次失败允许重试，第三次关闭连接。成功则发布 `Authenticated(user)`、唤醒等待请求并丢弃排队尝试。认证后再收到 `Authenticate`、TLS 错误或准入钩子否决均关闭连接。断开时 `Closed` 保留已发布身份供 `on_disconnect` 使用，并阻止迟到结果再次发布。 |
| TUIC 流分类与 HTTP/3 伪装 | `wind-tuic/src/server/mod.rs`<br>`wind-tuic/src/server/masquerade.rs` | 通过流前缀区分 TUIC（`0x05`）与 HTTP/3。路由首条 HTTP/3 流时将共享 `H3Phase` 从 `Parked` 切为 `Active`，HTTP/3 服务与认证超时检查均观察该状态。取消连接会停止其 accept 循环与全部子任务。 |
| TUIC 客户端会话与重连 | `wind-tuic/src/client/session.rs`<br>`wind-tuic/src/{quinn,quiche}/outbound.rs` | 客户端建连并发送认证后启动会话。心跳成功清零连续失败计数；连续 3 次失败或连接关闭产出 `Lost`；`Shutdown` 终止监控器。双后端在每轮重连起始均进入 `ReconnectPhase::DialImmediately`：首次拨号失败后等待初始退避时长，后续失败逐次翻倍直至上限。关停会取消准备、拨号或退避等待；只有拨号成功才替换已发布连接。Quinn 在重试间保留上次解析的对端地址；启用早期数据的 Quiche 客户端可复用缓存的会话票据。 |
| HTTP 与 SOCKS 入站 | `wind-socks/src/inbound.rs`<br>`wind-socks/src/http.rs` | 固定 `Http` 与 `Socks5` 模式直接进入对应协议；`Socks` 与 `Mixed` 监听器嗅探首字节选择 `SessionProtocol`。仅 `Socks5Admission::Admitted` 会进入命令处理。HTTP 启用认证时每次请求均核验；合法 `CONNECT` 将 `HttpPhase` 从 `Forwarding` 切至 `UpgradePending`，等待 Hyper 移交升级流。关闭 TCP 控制连接会立即结束关联的 UDP 会话。 |
| SOCKS5 入站 UDP 对端锁定 | `wind-socks/src/udp.rs` | 客户端 IP 由预设值或首个收到的数据报锁定。合法、未分片且未超长的数据报将其来源发布为回复地址；源端口为 `0` 时清空回复地址（清空期间回包无目标）；后续来自同一 IP 的合法数据报可更新回复端口。 |
| SOCKS5 UDP 出站 `AssociationState` | `wind-socks/src/udp_outbound.rs` | 初始协商失败直接向调用者报错。已建立关联断开后，按配置结束或进入 `Reconnecting`；退避与重新协商期间到达的报文被丢弃，协商成功后回到 `Relaying`。输入通道关闭会终止重试；取消或回包接收端丢失会结束关联。 |
| Naive TCP 与 UoT v2 | `wind-naive/src/lib.rs` | 后续连接复用进程首次成功动态加载的 Cronet 库。TCP 双方向独立转发与半关闭；UoT v2 等待首个数据报后才发起 `CONNECT`，随后写入请求头并收发成帧报文。`CancelOnDrop` 将取消信号传播到底层原生流，`JoinSession` 将仍需回收的阻塞线程移交清理任务。 |

## 应用、路由与资源

| 归属组件 | 源码位置 | 状态转换与可观察行为 |
| --- | --- | --- |
| 配置解析与插件装配 | `wind/src/conf/resolved.rs`<br>`wind/src/plugin.rs` | 将持久化配置解析为强类型运行配置；负载均衡组在其全部依赖就绪后进入构建队列，缺失依赖或环依赖会导致启动失败；声明顺序中的首个出站为默认出站。 |
| 应用与入站生命周期 | `wind-core/src/app.rs`<br>`wind-core/src/inbound.rs` | 启动入站后等待信号或取消事件，随后取消子任务并在关停超时内排空。每个监听器一经启动即有明确归属（`RunningInbound`），构建中途被取消时已启动的监听器会自动释放。 |
| 流量上报 `FlushOutcome` | `wind-core/src/hooks/stats.rs`<br>`wind-core/src/app.rs` | 上报器原子认领计数器排空权：空批次产出 `Idle`，提交成功产出 `Delivered`，失败则无损恢复批次并产出 `Restored`。关停阶段对恢复的批次执行有界次数重试。 |
| 活跃连接追踪 | `wind-core/src/active.rs` | 注册时递增用户连接数；踢出连接仅请求取消其 token；注销时递减计数；复用同一 `conn_id` 会把计数转移到新注册项。 |
| UDP 调度、隧道与直连出站 | `wind-core/src/dispatcher.rs`<br>`wind-base/src/tunnel.rs`<br>`wind-base/src/direct.rs` | 调度器等待首包到达后选择出站并重放首包再转发后续流量。连接式隧道仅面向单一对端；多源 UDP 隧道满表时丢弃新来源，出站通道满时丢包、通道关闭移除表项、GC 周期清理空闲项。直连 UDP 出站的收发循环共享会话生命周期，任一退出即停止另一方。 |
| 延迟出站与负载均衡 | `wind-base/src/lazy.rs`<br>`wind-base/src/load_balance.rs` | `LazyState` 持有初始化 future、就绪出站或永久失败；首个调用者取消后，后续调用者可继续推进同一 future。`HealthChecks` 仅在首次启动时创建单个探测任务，出站丢弃时取消任务及活跃探测。当全部子出站不健康时回退至全集；粘性 TCP 映射在子出站健康且未满 10 分钟内有效，否则在下次选择时替换。 |
| TUIC 服务端 UDP 与分片重组 | `wind-tuic/src/server/mod.rs`<br>`wind-tuic/src/udp/runtime.rs` | 缓存持有每个新关联，取消关联、驱逐或连接关闭均取消其任务。`FragmentGroup` 以 `(assoc_id, pkt_id)` 为键，仅首次见到的分片序号减少缺失计数，重复片覆盖原槽位；集齐后在锁内取出并按 `frag_id` 顺序拼装。清理移除达到存活上限的组；达到容量上限时驱逐最近最少更新的组；复用被移除的键从空槽位重新开始。 |
| TUIC 客户端 UDP 关联 | `wind-tuic/src/client/association.rs`<br>`wind-tuic/src/client/association/slots.rs`<br>`wind-tuic/src/proto/udp_stream.rs` | `RegisteredAssociation` 原子保留未占用的 16 位关联 ID 并持有注册时的连接。通道关闭、发送失败或取消会结束转发；清理阶段会尝试在原连接上发送 `Dissociate` 再释放 ID（调用方消失时最多等待 5 秒，全局关停立即结束等待）。中继模式与对端能力共同决定使用 DATAGRAM 还是单向流。 |
| ACME 解析器与文件型 HTTP-01 | `wind-acme/src/resolver.rs`<br>`wind-acme/src/http01.rs` | 解析器驱动 `rustls-acme` 事件流。文件型消费者可通过 `ensure_acme_cert` 单次签发或通过 `watch_acme_cert` 持续订阅：临期有效缓存从 `RenewalCheck::Due` 启动，成功切至 `Daily`，失败切至 1 小时后 `Retry` 同时保持当前证书在线；安装时先暂存双文件、先落盘私钥，若证书落盘失败则回滚私钥，仅发布完整匹配的证书对；丢弃最后一个接收端后停止监控并关闭挂起的 HTTP 挑战监听。 |
| Quiche 证书轮换 | `wind-quic/src/quiche/tls.rs` | `CertStore::update` 先完整解析新证书与私钥再原子发布；解析失败时后续握手继续沿用旧证书。 |
| ACL 求值与规则 | `wind-acl/src/eval.rs`<br>`wind-rule/src/lib.rs` | `Resolution` 区分转发、拒绝、丢弃、链返回与链耗尽；调用链据此继续求值或产出最终路由决策。 |
| DNS 与 GeoData 快照 | `wind-dns/src/resolver.rs`<br>`wind-geodata/src/lib.rs` | Hickory 执行 DNS 查询，Wind 处理字面 IP 与地址栈筛选。GeoData 构建器先写独立临时文件再原子重命名、内存映射并完成偏移与有序性校验，之后才开放查询。 |

## 排查停滞转换对照表

| 现象 | 排查重点 | 本地回归测试 |
| --- | --- | --- |
| 一端发送 FIN 后 TCP 中继仍保持打开 | 检查反方向是否仍在推进；非零半关闭计时器仅在双方向均停止进展后超时 | `cargo test -p wind-core --lib half_close` |
| SOCKS5 或 HTTP 客户端无法到达目标 | 检查 SOCKS5 准入回复，或 HTTP 认证结果与 `CONNECT` 升级移交 | `cargo test -p wind-socks --test socks_tcp` |
| TUIC 对端失联后未及时恢复 | 首次替代拨号应立即触发；后续尝试按前次失败的指数退避等待 | `cargo test -p wind-tuic --lib redial` |
| HTTP/3 流无法打开或 Quiche 写端停滞 | 挂起的 open 必须复用同一 future；背压写端需等待驱动队列降至上限以下 | `cargo test -p wind-quic --features h3,quiche --lib` |
| ACME 证书续期失败 | 监控器应继续提供旧证书并按小时重试；待处理订单须先注册 challenge 响应再标记就绪 | `cargo test -p wind-acme --features http01 --lib renewal` |

跨 crate 数据面集成测试位于 `crates/wind-test/`；单项状态转换的回归测试通常与对应实现放在一起（例如 `wind-socks/tests/udp_source_check.rs` 与 `wind-socks/src/udp_outbound/tests.rs`）。
