# 入站与出站

独立 `wind` 进程支持 4 种入站类型和 5 种出站类型。本页列出每种类型的字段定义、默认值和运行时行为。

## 入站（`inbounds`）

所有入站均接受 `tag`（同一列表中唯一）和可选的 `outbound`（将入站直接绑定到指定出站并跳过路由选择）。

### `socks` / `http` / `mixed`

这三种入站共享同一套配置结构，区别在于接受的客户端协议：

| `type` | 接受的客户端请求 |
| --- | --- |
| `socks` | 按首字节自动识别 SOCKS4/4a `CONNECT`、SOCKS5 `CONNECT` 及 SOCKS5 `UDP ASSOCIATE` |
| `http` | HTTP/1.1 绝对 URI 代理请求（`http://...`）与 `CONNECT` 隧道 |
| `mixed` | 同一 TCP 端口复用：首字节 `0x04` 走 SOCKS4/4a、`0x05` 走 SOCKS5、其余走 HTTP/1.1 |

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | `socks`、`http` 或 `mixed` |
| `tag` | 字符串 | 是 | — | 入站标识，用于日志与路由上下文 |
| `listen_addr` | `IP:端口` | 是 | — | TCP 监听地址（IPv6 需加方括号，如 `[::1]:1080`） |
| `outbound` | 字符串 | 否 | 无 | 固定转发到指定标签的出站，跳过路由器 |
| `public_addr` | `IP` | 否 | 无 | SOCKS5 `UDP ASSOCIATE` 回复的 `BND.ADDR`；省略时回退为 `listen_addr` 的 IP |
| `auth` | 对象/枚举 | 否 | `NoAuth` | 认证配置，见下方说明 |
| `skip_auth` | 布尔 | 否 | `false` | 是否跳过认证要求 |
| `allow_udp` | 布尔 | 否 | `true` | 是否允许 SOCKS5 `UDP ASSOCIATE` |

#### 认证行为

`auth` 默认为 `NoAuth`（无需认证）。启用用户名/密码认证时，HTTP Basic（`Proxy-Authorization`）与 SOCKS5 RFC 1929 共用同一组凭据，且 SOCKS4/4a 请求会被直接拒绝（返回状态码 `91`），因为 SOCKS4 协议不支持密码认证：

=== "YAML"

    ```yaml
    inbounds:
      - type: mixed
        tag: local-auth
        listen_addr: "127.0.0.1:1080"
        auth:
          Password:
            username: "alice"
            password: "change-this-password"
        allow_udp: true
    ```

=== "TOML"

    ```toml
    [[inbounds]]
    type = "mixed"
    tag = "local-auth"
    listen_addr = "127.0.0.1:1080"
    allow_udp = true

    [inbounds.auth.Password]
    username = "alice"
    password = "change-this-password"
    ```

- HTTP 代理未通过认证时返回 `407 Proxy Authentication Required`（`Basic realm="Wind"`），转发明文 `http://` 请求时会自动剥离 `Proxy-Authorization` 等 hop-by-hop 头。
- SOCKS5 `UDP ASSOCIATE` 会按 TCP 控制连接来源 IP 校验 UDP 数据报，忽略非授权源 IP、分片标志 `FRAG != 0` 以及超过最大包长（默认 65535 字节）的数据报；TCP 控制连接关闭时立即结束关联。

### `tunnel`

将本地端口收到的 TCP 连接或 UDP 数据报转发到固定的远端目标地址。

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | 固定为 `tunnel` |
| `tag` | 字符串 | 是 | — | 入站标识 |
| `listen_addr` | `IP:端口` | 是 | — | 本地监听地址；端口为 `0` 时由操作系统分配 |
| `remote_addr` | `目标:端口` | 是 | — | 目标域名、IPv4 或带方括号 IPv6 及非零端口 |
| `network` | 字符串 | 是 | — | `tcp` 或 `udp` |
| `outbound` | 字符串 | 否 | 无 | 固定绑定到指定出站 |
| `timeout` | 时长字符串 | 否 | `60s` | 仅 `network: udp` 生效；单来源会话空闲超时，最小 `4ns` |

- `remote_addr` 中的域名不会由 `tunnel` 在本地解析，而是原样交给所选出站处理。
- UDP 隧道按源地址维护独立会话表（上限 4096 个活跃来源，满表时丢弃新来源，GC 周期为 `timeout / 4`）。

---

## 出站（`outbounds`）

### `tuic`

通过 TUIC v5 协议（基于 Quinn QUIC 后端）中继 TCP 与 UDP 流量。

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | 固定为 `tuic` |
| `tag` | 字符串 | 是 | — | 出站标签 |
| `server_addr` | `IP:端口` | 是 | — | 服务端套接字地址（须为 IP + 端口） |
| `sni` | 字符串 | 否 | `"localhost"` | TLS SNI 主机名 |
| `uuid` | UUID | 是 | — | 客户端认证 UUID |
| `password` | 字符串 | 是 | — | 客户端认证密码 |
| `zero_rtt_handshake` | 布尔 | 否 | `false` | 是否启用 QUIC 0-RTT 握手 |
| `prefer-post-quantum` | 布尔 | 否 | `false` | 优先使用混合后量子密钥交换，也接受字段名 `prefer_post_quantum` |
| `congestion_control` | 字符串 | 否 | `bbr` | 本端发送算法，可选 `bbr`、`bbr3`、`bbr3-lfn`、`vivace-loss`、`vivace-latency`、`cubic`、`newreno` |
| `heartbeat_secs` | 整数（秒） | 否 | `10` | 心跳发送间隔（连续 3 次失败触发重连） |
| `gc_interval_secs` | 整数（秒） | 否 | `20` | UDP 分片重组缓存清理间隔 |
| `gc_lifetime_secs` | 整数（秒） | 否 | `20` | 未完成 UDP 分片组的保留时长 |
| `skip_cert_verify` | 布尔 | 否 | `false` | 是否跳过服务端 TLS 证书校验 |
| `alpn` | 字符串列表 | 否 | `["h3"]` | TLS ALPN 协议列表 |

!!! warning "TLS 证书校验"
    `skip_cert_verify` 默认为 `false`。仅在受控测试环境且使用自签证书时临时开启；在公网环境禁用证书校验会导致中间人攻击。

独立 `wind` 中的 `tuic` 出站默认使用 BBR 拥塞控制和 `Native` UDP 中继模式（若对端未通告 QUIC DATAGRAM 支持会自动降级为单向流），并启用默认重连退避（首次立即重拨，随后从 `500ms` 指数退避至 `30s`）。如需 Quiche 后端、ECH 或自定义 TLS/传输参数，请通过 `wind-tuic` 库集成或使用 [TUIC 客户端](/tuic/client/)。

在 `type: tuic` 出站中直接写 `congestion_control: bbr3-lfn`。独立 `wind` 使用字符串，`tuic-client` 使用[后端子表](/tuic/server/#congestion-control)。`heartbeat_secs`、`gc_interval_secs` 和 `gc_lifetime_secs` 都必须大于零。

### `hysteria2`

[Hysteria 2](../protocols/hysteria2.md) 客户端按需建立 QUIC 连接，供 TCP 流和 UDP 会话共用。UDP 需要服务端允许中继且连接支持 QUIC DATAGRAM。请使用单一 UDP 端口，当前不支持端口跳跃和混淆。

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | 固定为 `hysteria2` |
| `tag` | 字符串 | 是 | — | 唯一出站标签 |
| `server_addr` | 字符串 | 是 | — | 域名或 IP 加非零端口 |
| `password` | 字符串 | 是 | — | 非空，且可作为 HTTP 请求头值 |
| `sni` | 字符串 | 否 | 服务器主机 | TLS 服务名。用 IP 连接时可填写证书对应的域名 |
| `skip_cert_verify` | 布尔 | 否 | `false` | 跳过服务端证书校验 |
| `upload_bytes_per_second` | 整数 | 否 | `0` | 上传速率（字节/秒）。本端填零或服务端要求自动时使用自动控制。否则使用 Brutal，受服务端非零接收上限约束 |
| `download_bytes_per_second` | 整数 | 否 | `0` | 向服务端通告的接收速率（字节/秒），零表示自动 |
| `disable_loss_compensation` | 布尔 | 否 | `false` | 禁用 Brutal 丢包补偿 |

```yaml
outbounds:
  - type: hysteria2
    tag: hy2-out
    server_addr: "hy2.example.com:443"
    password: "<password>"
    skip_cert_verify: false
```

### `naive`

基于 Chromium Cronet（`libcronet`）实现的 NaïveProxy 出站，支持 HTTP/2 与 HTTP/3（QUIC）`CONNECT` 隧道，以及基于 sing-box UoT v2 的 UDP 中继。

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | 固定为 `naive` |
| `tag` | 字符串 | 是 | — | 出站标签 |
| `server_address` | `主机:端口` | 是 | — | NaïveProxy 服务端地址 |
| `server_name` | 字符串 | 否 | 从 `server_address` 提取 | TLS SNI 覆盖值 |
| `username` | 字符串 | 否 | 无 | HTTP Basic 认证用户名 |
| `password` | 字符串 | 否 | 无 | HTTP Basic 认证密码 |
| `concurrency` | 正整数 | 否 | `1` | Cronet 连接池并发度 |
| `quic_enabled` | 布尔 | 否 | `false` | `false` 使用 HTTP/2，`true` 启用 HTTP/3 / QUIC |
| `quic_congestion_control` | 字符串 | 否 | `default` | 仅 `quic_enabled: true` 有效：`default`、`bbr`、`bbrv2`、`cubic` 或 `reno` |
| `trusted_root_certificates` | 字符串 | 否 | 系统根证书 | 自定义 CA PEM 证书内容或路径配置 |
| `ech_enabled` | 布尔 | 否 | `false` | 是否启用 Encrypted Client Hello |
| `extra_headers` | 键值映射 | 否 | `{}` | 附加到 `CONNECT` 请求的额外 HTTP 头 |
| `cronet_lib_path` | 字符串 | 否 | 自动搜索 | 可信共享库或目录的绝对路径。指定后加载失败不会回退 |

```yaml
outbounds:
  - type: naive
    tag: naive-out
    server_address: "naive.example.com:443"
    username: "alice"
    password: "change-this-password"
    quic_enabled: true
    quic_congestion_control: "bbr"
    concurrency: 2
```

!!! note "进程内共享 Cronet 库与 UDP 要求"
    - 进程中**首次成功动态加载**的 `libcronet` 路径会固定为当前进程的 Cronet 库；如需更换共享库文件，请重启进程。
    - UDP 流量通过 sing-box UoT v2（目标魔术域名 `sp.v2.udp-over-tcp.arpa`）复用单条 `CONNECT` 隧道传输，要求上游服务端支持 UoT v2（例如 sing-box 的 `naive` 入站）；原版 Chromium NaïveProxy 服务端仅支持 TCP。
    - 更多关于 `libcronet` 路径搜索、静态链接及 `SocketPolicy` 的说明，见 [传输与构建](building-and-transports.md#naive-cronet)。

### `socks`

连接上游 SOCKS5 代理服务器，支持 TCP `CONNECT` 与可选的 `UDP ASSOCIATE`。

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | 固定为 `socks` |
| `tag` | 字符串 | 是 | — | 出站标签 |
| `server_addr` | `主机:端口` | 是 | — | SOCKS5 服务器地址（域名、IPv4 或带方括号 IPv6 + 非零端口） |
| `username` | 字符串 | 否 | 无 | 认证用户名（1–255 字节，须与 `password` 同时提供或同时省略） |
| `password` | 字符串 | 否 | 无 | 认证密码（1–255 字节，须与 `username` 同时提供或同时省略） |
| `allow_udp` | 布尔 | 否 | `false` | 是否启用 SOCKS5 `UDP ASSOCIATE` |
| `udp` | 对象 | 否 | 见下表 | UDP 会话与重连选项 |

`udp` 子项字段：

| 字段 | 类型 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `timeout` | 时长字符串 | `8s` | 建立 SOCKS5 UDP 会话的握手超时，必须为正 |
| `buffer_size` | 整数 | `2048` | 有界缓冲分配提示（不限制完整数据报接收） |
| `reconnect` | 布尔 | `false` | 控制连接断开后是否自动重建 UDP 关联 |
| `initial_backoff` | 时长字符串 | `500ms` | 启用 `reconnect` 时的初始重连等待，必须为正 |
| `max_backoff` | 时长字符串 | `30s` | 启用 `reconnect` 时的指数退避上限，必须为正 |

- 当 `allow_udp` 为 `false` 时，UDP 请求会显式报错而不会静默回退直连。
- UDP 目标域名交由上游 SOCKS5 服务器解析，仅接受协商所得 UDP 中继发来的回包，且会丢弃分片与畸形报文。

### `load-balance`

将流量按指定策略分发到多个子出站（支持嵌套引用其它 `load-balance` 组），并可选周期性执行 HTTP 健康检查。

| 字段 | 类型 | 必填 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `type` | 字符串 | 是 | — | 固定为 `load-balance` |
| `tag` | 字符串 | 是 | — | 出站标签 |
| `proxies` | 字符串列表 | 否（实际须非空） | `[]` | 子出站标签列表，支持引用声明在后面的出站 |
| `strategy` | 字符串 | 否 | `consistent-hashing` | 调度策略（大小写不敏感），见下表 |
| `url` | 字符串 | 否 | `https://www.gstatic.com/generate_204` | 健康检查探测 URL |
| `interval` | 整数（秒） | 否 | `300` | 健康检查周期 |
| `lazy` | 布尔 | 否 | `false` | 为 `true` 时关闭周期探测，将全部子出站视为健康 |

#### 调度策略

TCP 按连接选择子出站。UDP 按首包路由后的目标选择一次，后续数据报即使发往其他目标，也沿用同一子出站。旧版 UDP 固定轮询，升级后若需保留该行为，请显式设置 `strategy: round-robin`。

| 策略名 | 别名 | 行为 |
| --- | --- | --- |
| `consistent-hashing` | `consistent_hashing`、`ch` | 每子出站映射 64 个虚拟节点到哈希环（经 Verus 形式化证明）；单个节点失效时仅影响原先落在该节点上的目标 |
| `round-robin` | `round_robin`、`rr` | 在当前健康的子出站之间轮询 |
| `sticky-sessions` | `sticky_sessions`、`ss` | 为同一目标保留至多 10 分钟的粘性映射；节点不健康或过期后重新选择 |

当所有子出站都被健康检查标记为不可用时，调度器会自动回退到全部子出站集合，避免整体流量完全中断。

```yaml
outbounds:
  - type: load-balance
    tag: edge-pool
    proxies: [tuic-a, naive-b]
    strategy: consistent-hashing
    url: "https://www.gstatic.com/generate_204"
    interval: 120
    lazy: false

  - type: tuic
    tag: tuic-a
    server_addr: "203.0.113.10:8443"
    sni: "a.example.com"
    uuid: "00000000-0000-4000-8000-000000000001"
    password: "change-this-password"

  - type: naive
    tag: naive-b
    server_address: "b.example.com:443"
    username: "alice"
    password: "change-this-password"
```
