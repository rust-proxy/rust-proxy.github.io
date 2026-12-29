# 形式化验证与线格式生成

Wind 使用 **[Verus](https://github.com/verus-lang/verus)** 对核心协议状态机、路由编译器、GeoIP/GeoSite 查询和传输中继逻辑进行静态形式化验证，并使用 **[Vest](https://github.com/secure-foundations/vest)** 从声明式二进制模式生成经检查的线格式编解码器。

与这些不变量对应的动态交互关系见 [运行时状态机](state-machines.md)。

## TUIC 协议与会话

| 组件 | 源码位置 | 已验证属性 | 运行时前置假设与边界 |
| --- | --- | --- | --- |
| TUIC v5 编解码器与 Vest 模式 | `wind-tuic/src/wire/codec.rs`<br>`wind-tuic/src/wire/tuic.vest` | 任意成功编码的帧都能无损解析回相同的命令体，且精确消费写入的字节数；覆盖全部 5 种命令、4 种地址形式与定长 UDP 载荷 | 流适配器负责提供字节；对于 `Connect` 命令仅读取地址部分，使后续 TCP 字节保留在流上 |
| 原生 UDP 发送与分片规划 | `wind-tuic/src/proto/udp_stream.rs`<br>`wind-tuic/src/udp/send_plan.rs` | `plan_datagrams` 精确选择单包、分片或拒绝；每片加头部后不超过限制；分片 ID 为 `0..total-1` 且仅第 0 片携带目标地址；按序拼接精确还原原始载荷 | 发送方在发送前采样两种头长与最大数据报限制；若首片头刚好占满上限，空载荷成功发出 1 包，非空载荷拒绝；最多 255 片，需第 256 片则报错 |
| 分片重组缓冲、槽位与驱逐 | `wind-tuic/src/udp/runtime.rs`<br>`wind-tuic/src/udp/slots.rs`<br>`wind-tuic/src/udp/eviction.rs` | 重复分片覆盖对应 ID 而不额外占用计数；完整组按 ID 顺序拼装；过期或容量驱逐后，复用该键从空槽位开始 | 生命周期证明以 `(assoc_id, pkt_id)` 为键；清理移除达到存活期的组；满容驱逐最近最少更新的组（平局按遍历顺序） |
| 发送到接收端到端往返 | `wind-tuic/src/udp/lifecycle/roundtrip.rs` | 收到一次成功分片计划的全部 ID 后，无论乱序到达、出现重复片还是后续片先于第 0 片到达，均精确还原原始字节与目标地址 | 证明从空组开始，且交付前该组未被驱逐或混入其他计划的分片 |
| 服务端认证状态机 | `wind-tuic/src/server/authentication.rs` | 每条连接最多受理 3 次认证；结果严格按受理顺序生效；成功后仅发布单一身份；关闭后阻止任何迟到结果再发布身份 | `wind-tuic/src/server/mod.rs` 向状态机提供凭据核验结果与断开事件 |
| 客户端心跳与重连决策 | `wind-tuic/src/client/session/policy.rs` | 心跳仅在发送历史出现连续 3 次失败时进入 `Lost`，此前任意一次成功清零计数；监控器仅在会话丢失、允许重连且未收到关停信号时决定重连 | `wind-tuic/src/client/session.rs` 为 Quinn 和 Quiche 后端统一提供发送结果、结束原因和关停快照 |
| 客户端 UDP 关联 ID 分配 | `wind-tuic/src/client/association/slots.rs` | 从任意起始 ID 出发，完整扫描恰访问每个 16 位 ID 一次；注册不覆盖已占用槽位；即使同一 ID 已被复用，清理也只能移除拥有该槽位的流 | 关联表在 Moka 单键原子 compute 契约下应用决策 |

## 路由与 GeoData

| 组件 | 源码位置 | 已验证属性 | 运行时前置假设与边界 |
| --- | --- | --- | --- |
| TCP 一致性哈希出站选择 | `wind-base/src/load_balance/ring.rs` | 从大于等于目标哈希的首个节点开始顺环查找（平局取首个），选择首个观察到健康的节点，遍历一圈无健康节点则回退起始节点；在固定环与稳定健康状态下，单个节点失效只会改变原先落到该节点上的目标选择 | 负载均衡器提供按位置排序且索引合法的非空哈希环，并在访问每个虚拟节点时读取健康状态 |
| 私有地址分类器 | `wind-core/src/utils/private_ip.rs` | IPv4 精确覆盖 RFC 1918、链路本地与 CGNAT；IPv4-mapped IPv6 与对应 IPv4 一致；其余 IPv6 仅匹配唯一本地（`fc00::/7`）和链路本地（`fe80::/10`） | Rust 提供地址位模式；`wind-acl` 将结果用于 `drop_private`，并单独检查 `drop_loopback` |
| ACL 端口 Verdict Map 折叠 | `wind-acl/src/port_map.rs` | 将同侧、范围两两不相交的合规端口规则折叠为 `VerdictMap` 精确保持命中 verdict 与未命中 fallthrough；折叠失败时准确给出可安全跳过的候选起点 | 优化器消费跳过计数，其回归测试另行检查候选检查次数 |
| ACL 命名集合折叠与匹配求值 | `wind-acl/src/bucket.rs`<br>`wind-acl/src/matches.rs` | 合并同 verdict 的域名、IP 与端口叶子精确等价于它们的逻辑析取；标量求值与集合求值完全一致；不透明谓词保持原有短路求值顺序 | 运行时求值器提供连接字段、叶子谓词结果及旧回调副作用 |
| ACL 编译器、解释器与路由等价性 | `wind-acl/src/optimize.rs`<br>`wind-acl/src/routing.rs`<br>`wind-acl/src/route_equivalence.rs` | 编译优化后的 ruleset 与优化前产出完全一致的路由决策（含出站名或拒绝原因）以及相同的最终旧回调状态；覆盖跳转、尾调用、返回、链耗尽、入口默认策略与 64 层链深度上限 | 假设合法入口、有效集合引用与有限 map 查找；解释器另以 map 表长度限制跳转并拒绝非法索引和环 |
| GeoData v5 | `wind-geodata/src/snapshot.vest` | Vest 生成的快照头、索引头和带长度字段的数据段编解码器通过 Verus 验证 | Wind 另行校验借用的记录、偏移和排序 |
| GeoIP CIDR 区间转换 | `wind-geodata/src/ranges/intervals.rs` | 闭区间精确包含共享给定前缀的全部地址；前缀长度 0 覆盖整个地址族；前缀长度大于等于地址位宽仅选中输入地址本身 | 构建器提供解码后的 IPv4/IPv6 地址和原始前缀长度 |
| GeoIP 区间合并与成员判定 | `wind-geodata/src/ranges/intervals.rs` | IPv4/IPv6 合并均保持集合成员不变，并产出有序、两两不相交且相邻已合并的闭区间；在已校验的国家切片上，二分查找与线性扫描完全等价（含端点） | 构建器负责合并区间；查询路径提供经校验的归档切片和解码端点 |
| GeoSite 与 GeoIP 名称查找 | `wind-geodata/src/query/search.rs` | 二分查找在有序分类、国家或域名切片上精确判定存在性；后缀匹配精确覆盖整域名及 ASCII 点号边界的子域；切片校验严格区分偏移溢出与越界 | 归档适配器读取偏移、验证有序性并按 UTF-8 字节序比较名称 |

## 传输层

| 组件 | 源码位置 | 已验证属性 | 运行时前置假设与边界 |
| --- | --- | --- | --- |
| TCP 中继单向推进 | `wind-core/src/io/direction.rs` | 写入确认的字节始终是已读字节的前缀；短写精确保留未写后缀；仅在读到 EOF 且排空最后字节后才启动写端 shutdown；字节计数按 `usize::MAX + 1` 模运算回绕；返回 `Ok` 时精确报告是否产生进展 | 底层流提供 poll 结果；双向中继据此决定自唤醒与重置半关闭计时器 |
| TCP 半关闭空闲计时器 | `wind-core/src/io/half_close.rs` | 零超时禁用计时器；否则任一侧首次 EOF 激活计时器；每次检查仅 poll 一次就绪状态；产生进展时先续期再 poll（即便旧截止时间已过），无进展则沿用既有截止时间 | 双向中继提供两侧 EOF 与进展标志，Tokio 提供时钟与定时就绪状态 |
| Naive UoT v2 编解码与 Vest 模式 | `wind-naive/src/uot/codec.rs`<br>`wind-naive/src/uot/wire.vest` | 请求头与数据报分别使用各自的地址标签；对任意可编码地址与载荷，编码后再解码精确还原目标、端口与载荷，且即便后续紧跟任意字节也只消费恰好一帧 | 流适配器负责实际 I/O 及线格式字段与 Wind 地址类型的转换 |
| SOCKS 线格式 | `wind-socks/src/socks.vest` | Vest 生成对照二进制模式检查的解析器与序列化器 | 流适配器提供帧字节、读取 NUL 结尾 SOCKS4 字符串并在证明边界外转换目标地址 |
| SOCKS5 UDP 源地址准入 | `wind-socks/src/udp/source.rs` | 预设或首个观测到的客户端 IP 即被锁定（即便首帧畸形）；IPv4 与其 IPv4-mapped IPv6 视为等价；拒绝帧不修改回复端点；合法帧更新回复端点，源端口为 `0` 时清空 | UDP 中继提供对端地址与解析结果；准入要求合法来源、解析成功、`FRAG == 0` 且载荷未超限 |

## 本地运行验证器

在 `wind` 仓库根目录，使用 `.github/workflows/verus.yml` 中固定版本的 Rust 工具链与 Verus 发行版运行以下命令（CI 会分别在 `x86_64-unknown-linux-gnu` 与 `i686-unknown-linux-gnu` 两个 `CARGO_BUILD_TARGET` 下各执行一次）：

```console
cargo verus verify --locked \
  -p wind-tuic -p wind-hysteria2 -p wind-geodata -p wind-acl -p wind-naive \
  -p wind-socks -p wind-core -p wind-base \
  --no-default-features --fwd-verus-args-to roots -- --no-cheating
```

当修改已验证组件的生产保证或其运行时假设，或新增开启 `package.metadata.verus.verify` 的 crate 时，请同步更新仓库根 `VERSU.md`、验证工作流及本文档。
