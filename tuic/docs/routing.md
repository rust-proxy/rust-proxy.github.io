# 路由与 ACL

TUIC v2.5.0 服务端先按顺序检查旧式 `acl`，再按顺序检查 `rules`。**首条命中的规则决定结果**，没有命中时使用默认出站。

## 按域名分流

以下片段假设服务端本机已有监听 `127.0.0.1:1080` 的 SOCKS5 服务。请替换上游地址，再合并到[服务端配置](server.md#配置)。

`rules` 是顶层数组，写在第一个 TOML 表头之前。已有 `rules` 时，把下面两条规则插入现有数组，放在能匹配这些域名的宽泛规则之前。

```toml
rules = [
    "DOMAIN,ads.example.org,reject",
    "DOMAIN-SUFFIX,example.org,upstream",
]

[outbound.upstream]
type = "socks5"
addr = "127.0.0.1:1080"
```

假设没有其他规则先命中，服务端收到以下 TCP 目标域名时会这样处理。

| 目标 | 匹配结果 |
| --- | --- |
| `ads.example.org` | 精确匹配第一条，拒绝连接 |
| `www.example.org` | 匹配第二条，使用 `upstream` |
| `www.example.net` | 两条都不匹配，使用默认出站 |

交换两条规则后，`ads.example.org` 会先命中后缀规则，改走 SOCKS5 上游。同理，`MATCH,default` 会匹配所有到达它的请求，如需显式兜底，请放在数组末尾。

## 配置出站

- `[outbound.default]` 是默认出站，省略时直连。`[outbound.<name>]` 定义 ACL 或 `rules` 可引用的具名出站。
- `direct` 出站支持 `bind_ipv4`/`bind_ipv6`（单个或多个地址，多个时按轮询负载均衡）、`bind_device`、`tfo`、`routing_mark`。
- `socks5` 出站通过 `addr` 指定上游，认证需要同时设置 `username` 和 `password`。默认拒绝 UDP。设置 `allow_udp = true` 后，UDP 通过上游 SOCKS5 的 UDP ASSOCIATE 转发。上游需要支持该命令。

## 与旧式 ACL 共存

下面的旧式 ACL 拒绝发往 `www.example.org` 的 TCP 443 端口的请求。即使将它作为独立的数组表追加到示例末尾，也会先于顶层 `rules` 生效。

```toml
[[acl]]
outbound = "reject"
addr = "www.example.org"
ports = "tcp/443"
```

迁移时先检查旧 ACL 中是否已有相同目标和端口的规则。旧字段 `hijack` 会被忽略，原规则的匹配条件和出站仍然生效。

## 排查分流结果

- **域名规则没有命中**。确认客户端传给服务端的是域名还是 IP。可参考[快速开始](getting-started.md)中的 `--socks5-hostname` 示例。对于目标为 IP 的 TLS 连接，服务端还可通过 [TLS 嗅探](server.md#tls-sniffer)获取可见的 SNI。
- **选中了出站却无法连接**。检查出站名称和上游地址。路由不能绕过[目标地址限制](server.md#destination-restrictions)，域名解析出的 IP 也受限制。
- **TCP 正常，UDP 不通**。检查 SOCKS5 出站的 `allow_udp` 和上游对 UDP ASSOCIATE 的支持。
- **地理规则加载失败**。使用 `GEOIP` 或 `GEOSITE` 时，需要同时提供 `[geodata]` 的 `geoip` 和 `geosite` 文件。
