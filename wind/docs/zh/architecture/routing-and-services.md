# 路由与基础服务

除核心协议外，Wind 将规则匹配、ACL 编译、GeoData 快照、自定义 DNS、ACME 证书管理和通用出站/入站拆分为独立 crate，方便上层应用按需组合。

## ACL 与规则引擎（`wind-acl` / `wind-rule`） {#wind-acl}

### `wind-rule`：叶子规则模型

`wind-rule` 零依赖任何其他 `wind-*` crate，负责解析和求值 MetaCubeX / Clash 风格规则行，支持：

- **域名**：`DOMAIN`、`DOMAIN-SUFFIX`、`DOMAIN-KEYWORD`（均拒绝空值）、`DOMAIN-WILDCARD`（预编译正则）、`DOMAIN-REGEX`、`GEOSITE`；
- **目标与源 IP**：`IP-CIDR`、`IP-CIDR6`、`IP-SUFFIX`、`IP-ASN`、`GEOIP`、`SRC-GEOIP`、`SRC-IP-ASN`、`SRC-IP-CIDR`、`SRC-IP-SUFFIX`；
- **端口、协议与元数据**：`DST-PORT`、`SRC-PORT`（支持闭区间范围）、`NETWORK`（`tcp`/`udp`）、`IN-PORT`、`IN-TYPE`、`IN-USER`、`IN-NAME`、`PROCESS-PATH`、`PROCESS-PATH-REGEX`、`PROCESS-NAME`、`PROCESS-NAME-REGEX`、`UID`、`DSCP`；
- **组合与兜底**：`AND`、`OR`、`NOT`、`MATCH`。

当前边界：`RULE-SET` 恒返回 `false`；`SUB-RULE` 仅作为包含子规则的占位条件，尚未支持按名称引用外部 sub-rule 块。

### `wind-acl`：中间表示、优化与防护

`wind-acl` 将多种表层规则语法降低为 nftables 风格的 `Ruleset`（详见 [ACL 中间表示规范](../design/acl-ir.md)），并实现 `wind_core::Router`：

- **多前端优先级**：`AclEngineBuilder` 按固定优先级合并三种来源：**`apernet`（Hysteria 2 函数调用语法）→ `rules`（直接传入的 `wind_rule::Rule`）→ `clash`（Clash/Mihomo 规则）**。
- **保序优化**：编译器在入口链执行两趟经 Verus 形式化证明保序的优化：
  1. 连续同终结 verdict（`Forward`/`Reject`/`Drop`/`Return`）的强类型 `Domain`/`Ip`/`Port` 叶子折叠为 `NamedSet`；
  2. 连续、同侧、无语句且范围两两不相交的 `Port` 规则折叠为 `VerdictMap`。
- **上下文与 GeoData 接线**：`AclEngine` 自动将 `FlowContext` 的目标/源地址、端口、网络协议、入站名称/类型与 UTF-8 `IN-USER` 填入 `MatchContext`；通过 `AclEngineBuilder::geodata(Arc<GeoData>)` 自动接入 `GEOIP`/`SRC-GEOIP`/`GEOSITE` 查找（若规则引用了 Geo 条件但未提供 `GeoData`，`build()` 会发出告警）。`IP-ASN`/`SRC-IP-ASN` 以及 `PROCESS-*`/`UID`/`DSCP` 当前尚未自动填充。
- **环回与私网防护（`GuardConfig`）**：
  - 在 IR 规则求值**之前**执行；开启 `drop_loopback` 或 `drop_private` 时必须在构建阶段提供 `Resolver`，否则 `build()` 报错；
  - `drop_loopback` 规范化 IPv4-mapped IPv6 后拒绝 `127.0.0.0/8`、`::1` 及未指定地址 `0.0.0.0`/`::`；
  - `drop_private` 调用经 Verus 验证的 `wind_core::is_private_ip`，覆盖 RFC 1918（`10/8`、`172.16/12`、`192.168/16`）、链路本地（`169.254/16`、`fe80::/10`）、CGNAT（`100.64/10`）与 IPv6 唯一本地地址（`fc00::/7`）及其 IPv4-mapped 形式；
  - 通过 `Router::route_with_target` 钉住校验通过的解析 IP 传递给出站，防止二次 DNS 解析造成的 DNS rebinding；UDP 会话通过 `prepare_udp_target` 对每个后续数据报重复校验。

---

## GeoData 零拷贝快照（`wind-geodata`） {#wind-geodata}

`wind-geodata` 将 V2Ray / sing-box 格式的 `geosite.dat` 与 `geoip.dat` 编译为二进制快照缓存，以 `memmap2` 零拷贝映射供 ACL 实时查询：

- **文件格式与原子构建**：文件带 16 字节对齐头部（`MAGIC = "WINDGEO\0"`、`FORMAT_VERSION = 1` + 4 字节保留），主体使用 `rkyv 0.8` 序列化。`build_and_open` 先写入进程唯一的临时文件，再通过原子 `rename` 发布，避免并发损坏。
- **加载期安全校验**：打开快照时除 `rkyv::access` 结构验证外，还会运行 `validate_offsets()` 校验全部切片偏移不溢出、分类/国家名有序、域名字典序以及 IPv4/IPv6 区间有序且两两不相交；查询期直接使用二分查找（逻辑经 Verus 证明），支持同一 IP 命中多个重叠国家/标签。
- **当前边界**：支持 GeoSite 的精确匹配（`Full`）、后缀匹配（`Domain`）与关键字匹配（`Plain`），不支持正则规则和 `@attr` 属性过滤；不内置 `.dat` 文件下载逻辑。

---

## 自定义 DNS 解析（`wind-dns`） {#wind-dns}

`wind-dns` 基于 `hickory-resolver 0.26` 实现 `wind_core::Resolver`，并提供 `DnsConfig`（启用 `deny_unknown_fields`）：

| 字段 | 默认值 | 说明 |
| --- | --- | --- |
| `mode` | `system` | 预设或自定义模式：`system`、`cloudflare` / `cloudflare-tls` / `cloudflare-https`、`google` / `google-tls` / `google-https`、`quad9` / `quad9-tls` / `quad9-https`、`custom` |
| `servers` | `[]` | `custom` 模式下的上游列表，支持裸 `IP[:53]`（UDP+TCP 回退）或 `udp://`、`tcp://`、`tls://ip[:853][#sni]`、`https://ip[:443][#sni]` |
| `timeout` | 系统默认 | 单次查询超时 |
| `attempts` | 系统默认 | 重试次数 |
| `stack_prefer` | `V4first` | 地址栈偏好（`V4only`、`V6only`、`V4first`、`V6first`） |

- 当 `mode` 为 `system` 时，`wind_dns::build` 返回 `Ok(None)`，由调用方回退到 `wind_core::SystemResolver`。
- 字面 IP 目标绕过网络直接返回；若按 `stack_prefer` 过滤后没有可用地址，明确返回错误。
- **当前边界**：不支持 DoQ/DoH3、域名分流、自定义 hosts 映射表与 FakeIP；DoT/DoH 加密固定使用 `aws-lc-rs` 与 `webpki-roots`。

---

## ACME 证书与自签管理（`wind-acme`） {#wind-acme}

`wind-acme` 独立于其他 `wind-*` crate，针对两种 TLS 后端提供两种可按需裁剪的 feature 模式：

| Feature | 适用后端 | 工作机制 |
| --- | --- | --- |
| `resolver`（默认） | rustls / Quinn | 基于 `rustls-acme` fork，通过 `start_acme_with_cert` 返回 `(Arc<dyn ResolvesServerCert>, watch::Receiver<Option<CertPem>>)`，仅在需要响应 HTTP-01 challenge 时按需启动 TCP 80 端口服务，完成后自动关闭 |
| `http01` | BoringSSL / Quiche 或文件落盘场景 | 基于 `instant-acme 0.8` 签发并续期证书文件；通过 `ensure_acme_cert`（单次）或 `watch_acme_cert`（持续监控并推送完整匹配 cert/key PEM 对供 `CertStore::update` 热更新），账户凭据持久化到 `<key>.account.json`（Unix `0600` 权限，按 `directory_url` 校验防 staging/prod 混用） |

`http01` feature 同时提供 `selfsigned::ensure_self_signed_cert_files`，用于生成有效期 45 天的 ECDSA P-256 终端实体自签证书并在临期时自动重建。

- **当前边界**：ACME 仅支持 HTTP-01 挑战，不支持 DNS-01 或 TLS-ALPN-01。

---

## 基础入站与出站（`wind-base`） {#wind-base}

`wind-base` 提供不依赖特定代理协议的通用连接原语：

- **`DirectOutbound`**：TCP/UDP 直连出站，支持 `bind_ipv4`、`bind_ipv6`、`bind_device`、`stream_timeout`、`tcp_keepalive`、按出站覆盖 `ip_mode`（`StackPrefer`）、TCP Fast Open（`tfo`），以及 Linux/Android 专用的 `routing_mark`（`SO_MARK`）与 `mptcp`（`IPPROTO_MPTCP`）。
- **`LazyOutbound`**：包装任意异步出站工厂，推迟到首个连接请求才真正初始化；并发请求共享同一个初始化 future 且具备取消安全性（首个调用者被取消不会丢弃已推进的初始化）；初始化失败进入永久 `Failed` 状态。
- **`LoadBalanceOutbound`**：见 [入站与出站：load-balance](../guide/inbounds-and-outbounds.md#load-balance)。
- **`TunnelTcpInbound` / `TunnelUdpInbound`**：固定目标端口转发入站，见 [链式代理](../guide/chain-proxy.md)。
- **`loopback::check_loopback`**：轻量回环地址检查（仅拒绝 `127.0.0.0/8` 与 `::1`）；涉及域名解析防护或私有/未指定地址拦截的生产场景，请使用 `wind-acl` 的 `GuardConfig`。
