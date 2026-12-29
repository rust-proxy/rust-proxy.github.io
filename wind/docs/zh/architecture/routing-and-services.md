# 路由与基础服务

除核心协议外，Wind 将规则匹配、ACL 编译、GeoData 快照、自定义 DNS、ACME 证书管理和通用出站/入站拆分为独立 crate，方便上层应用按需组合。

## ACL 与规则引擎（`wind-acl` / `wind-rule`） {#wind-acl}

### `wind-rule`：叶子规则模型

`wind-rule` 零依赖任何其他 `wind-*` crate，负责解析和求值 MetaCubeX / Clash 风格规则行，支持：

- **域名**：`DOMAIN`、`DOMAIN-SUFFIX`、`DOMAIN-KEYWORD`（均拒绝空值）、`DOMAIN-WILDCARD`（预编译正则）、`DOMAIN-REGEX`、`GEOSITE`；
- **目标与源 IP**：`IP-CIDR`、`IP-CIDR6`、`IP-SUFFIX`、`IP-ASN`、`GEOIP`、`SRC-GEOIP`、`SRC-IP-ASN`、`SRC-IP-CIDR`、`SRC-IP-SUFFIX`；
- **端口、协议与元数据**：`DST-PORT`、`SRC-PORT`（支持闭区间范围）、`NETWORK`（`tcp`/`udp`）、`IN-PORT`、`IN-TYPE`、`IN-USER`、`IN-NAME`、`PROCESS-PATH`、`PROCESS-PATH-REGEX`、`PROCESS-NAME`、`PROCESS-NAME-REGEX`、`UID`、`DSCP`；
- **组合与兜底**：`AND`、`OR`、`NOT`、`MATCH`。

`RULE-SET` 可引用 `GeoDataBuilder::rule_set` 写入的快照或 `AclEngineBuilder::rule_set_bytes` 导入的内存规则集。名称重复或引用未注册的名称会导致构建失败。

### `wind-acl`：中间表示、优化与防护

`wind-acl` 将多种表层规则语法降低为 nftables 风格的 `Ruleset`（详见 [ACL 中间表示规范](../design/acl-ir.md)），并实现 `wind_core::Router`：

- **多前端优先级**：`AclEngineBuilder` 按固定优先级合并三种来源：**`apernet`（Hysteria 2 函数调用语法）→ `rules`（直接传入的 `wind_rule::Rule`）→ `clash`（Clash/Mihomo 规则）**。
- **保序优化**：编译器在入口链执行两趟经 Verus 形式化证明保序的优化：
    1. 连续同终结 verdict（`Forward`/`Reject`/`Drop`/`Return`）的强类型 `Domain`/`Ip`/`Port` 叶子折叠为 `NamedSet`；
    2. 连续、同侧、无语句且范围两两不相交的 `Port` 规则折叠为 `VerdictMap`。
- `AclEngine` 从 `FlowContext` 取得目标与源地址、端口、网络协议、入站名称和类型及 UTF-8 用户标识。`AclEngineBuilder::geodata` 可绑定 GeoIP、GeoSite 与 ASN 数据。调用方需另行提供 `PROCESS-*`、`UID` 和 `DSCP` 等元数据。
- **环回与私网防护（`GuardConfig`）**：
    - 在 IR 规则求值**之前**执行；开启 `drop_loopback` 或 `drop_private` 时必须在构建阶段提供 `Resolver`，否则 `build()` 报错；
    - `drop_loopback` 规范化 IPv4-mapped IPv6 后拒绝 `127.0.0.0/8`、`::1` 及未指定地址 `0.0.0.0`/`::`；
    - `drop_private` 调用经 Verus 验证的 `wind_core::is_private_ip`，覆盖 RFC 1918（`10/8`、`172.16/12`、`192.168/16`）、链路本地（`169.254/16`、`fe80::/10`）、CGNAT（`100.64/10`）与 IPv6 唯一本地地址（`fc00::/7`）及其 IPv4-mapped 形式；
    - `AclEngine` 将校验过的地址放入 `RouteDecision::checked_target`，避免出站重新解析域名。调度器以 `RouteRequest::UdpPacket` 检查后续数据报，保持会话出站不变。

---

## GeoData 零拷贝快照（`wind-geodata`） {#wind-geodata}

`wind-geodata` 将 GeoSite、GeoIP、ASN 和命名规则集编译为可内存映射的 v5 快照。默认启用 `dat` 和 `mmdb`。按需启用 `mrs`、`srs`、`clash-yaml`、`clash-text`、`sing-box-json`，或用 `all-formats` 启用全部导入器。

- `GeoData::open` 打开快照时校验文件头和目录。首次使用各数据块时才校验 SHA-256、Vest 分段边界、偏移和排序。规则程序还需校验跳转目标与行号。后续绑定共享校验结果。
- 升级 v1–v4 快照时，用原始输入调用 `GeoDataBuilder::open_or_build` 重建。已有 v5 快照的内存缓冲区可交给 `GeoData::from_snapshot_vec`，无需复制。
- `GEOSITE,media@ads@cn,REJECT` 要求同一条域名记录同时具有 `ads` 和 `cn` 属性。属性名忽略 ASCII 大小写。正则表达式匹配去掉一个末尾根点并转为 ASCII 小写的主机名。
- 目标 IP 规则需要通过 DNS 获取地址时，应通过 `AclEngineBuilder::resolver` 提供解析器。`no-resolve` 可避免为该规则触发解析。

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

`wind-acme` 基于 `aster_acme` 实现 HTTP-01 验证。两种接口共用签发流程。

| Feature | 适用后端 | 工作机制 |
| --- | --- | --- |
| `resolver`（默认） | rustls / Quinn | `start_acme_with_cert` 提供证书解析器和 PEM 更新通知，供新连接使用续期后的证书 |
| `http01` | BoringSSL / Quiche 或文件部署 | `ensure_acme_cert` 单次签发，`watch_acme_cert` 持续续期并推送配对的证书与私钥，供 `CertStore::update` 热更新 |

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
