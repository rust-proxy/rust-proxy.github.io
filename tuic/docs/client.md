# 客户端

`tuic-client` 是 TUIC 协议的客户端实现，提供本地 SOCKS5 服务与 TCP/UDP 端口转发。它保持精简，只包含一个可用 TUIC 客户端所需的核心能力；如需 HTTP 入站、负载均衡等功能，可自行实现或选用其它实现。

本页介绍客户端的安装、启动与配置。最小配置与验证步骤见[快速入门](getting-started.md)。

## 安装

预编译二进制文件和源码构建步骤见[快速入门](getting-started.md)。

## 启动

```console
tuic-client -c /etc/tuic/client.toml
```

客户端默认在收到第一个请求时连接服务端。本地 SOCKS5 和 TCP/UDP 端口转发共享同一条中继连接。将应用的 SOCKS5 代理设为 `local.server` 指定的地址。

```console
curl --socks5-hostname 127.0.0.1:1080 https://example.com
```

### 重连与域名解析 {#reconnect}

`lazy` 和 `reconnect` 默认均为 `true`。首次按需连接暂时失败时，客户端会把错误返回给等待这次连接的请求。新请求会触发下一次尝试，若退避时间尚未结束，则先等待剩余时间。等待时间默认从 500 毫秒开始，连续失败时翻倍，最长 30 秒。本地 TLS 配置错误不会触发重试，需要修正配置后重启。

设置 `reconnect = false` 可关闭自动重试。设置 `lazy = false` 时，客户端在启动时立即连接，首次连接失败就退出。

Quinn 和 Quiche 都会在重拨前重新解析服务端域名。显式指定 `ip` 或直接使用 IP 地址时跳过解析。通过 [SOCKS5 上游](#socks5-upstream)连接时，服务端域名由上游解析。

## 配置

配置文件格式根据扩展名判断：

- **TOML**：`.toml`（推荐）
- **JSON5**：`.json`、`.json5`（兼容旧配置）
- **YAML**：`.yaml`、`.yml`

若文件扩展名无法识别，请用环境变量 `TUIC_CONFIG_FORMAT` 指定格式，支持 `toml`、`json`、`json5`、`yaml` 和 `yml`。客户端会把旧 `[relay]` 段中的配置迁移到顶层连接字段和 `[tls]`。编写新配置时请使用下文的字段名。

旧 `[relay]` 的传输调优字段按 `[backend] mode` 迁移。`congestion_control`、`send_window` 和 `receive_window` 写入所选后端（`[backend.quinn]` 或 `[backend.quiche]`）。使用 Quiche 时，`initial_mtu`、`min_mtu`、`gso` 和 `pmtu` 仍保留在 `[backend.quinn]`，客户端会在警告中列出这些没有对应字段的键。

客户端的 `log_level` 默认为 `"info"`，可设为 `"trace"`、`"debug"`、`"info"`、`"warn"` 或 `"error"`。

### QUIC 后端 {#quic-backends}

`[backend]` 的 `mode` 默认为 `"quinn"`。支持 Quiche 的平台可设为 `"quiche"`，并在 `[backend.quiche]` 中调优。Quinn 的传输参数置于 `[backend.quinn]`。两端可以使用不同的后端，只需使用兼容的 TLS 设置和 TUIC v5 协议。LoongArch64 的 v2.5.0 客户端仅支持 Quinn。

从 v2.4.0 起，可以直接在 `[backend]` 下设置 `send_window` 和 `receive_window`。这两项分别优先于后端子表和旧 `[relay]` 中的同名字段。示例及两个后端的具体行为见[收发窗口](server.md#transport-windows)。

客户端的拥塞控制影响上传方向，默认使用 `bbr`。在 `[backend.quinn.congestion_control]` 中设置 `controller = "bbr3-lfn"` 可启用 v2.5.0 新增的 BBRv3 LFN。Quiche 会记录警告并回退到 BBR。完整选项和两端共用的示例见[拥塞控制](server.md#congestion-control)。

顶层 `zero_rtt_handshake` 默认关闭。Quiche 也可通过 `backend.quiche.zero_rtt` 启用 0-RTT。0-RTT 需要对端允许并能恢复会话，早期数据可能被重放。

客户端可在 `[experimental]` 中设置 `disable_heartbeat = true` 停止保活，用 `max_idle_time` 调整 Quinn 空闲上限。提前认证默认关闭，开启后可能在握手完成前转发可重放的业务数据。详见[安全与实验选项](experimental.md)。

### TLS 证书与 SNI {#tls}

`tls.sni` 默认取 `server` 中的域名。通过 IP 连接时，显式填写证书覆盖的域名。`tls.alpn` 应与服务端配置有交集，例如两端都使用 `["h3"]`。

以下设置仅支持 Quinn。Quiche 模式下启用任一项（或填写非空 `certificates`）会在读取配置时返回错误。

| `[tls]` 设置 | 行为 |
| --- | --- |
| `disable_sni = true` | 省略 ClientHello 中的 SNI 扩展。证书仍按 `tls.sni` 或 `server` 的域名校验。 |
| `disable_native_certs = true` | 改用内置 Mozilla 根证书集合。 |
| `certificates = ["/path/to/ca.pem"]` | 在当前根证书集合上追加 PEM 信任证书，一个文件可含多张证书。相对路径以客户端工作目录为基准。启用证书验证时，无法读取文件或没有可用证书会导致启动失败。 |

`skip_cert_verify = true` 会关闭服务端证书链及名称验证，仅用于受控测试。ECH 的客户端配置见 [ECH 配置](ech.md)。

#### 后量子密钥交换 {#post-quantum}

官方 v2.5.0 构建默认启用 `security.prefer-post-quantum`。Quinn 和 Quiche 客户端会优先提供混合密钥交换组 `X25519MLKEM768`，同时保留传统组供对端协商。要恢复 TLS 后端的默认组顺序，请在 `[security]` 中设置 `prefer-post-quantum = false`。

### TLS 嗅探 {#tls-sniffer}

如果应用只向本地 SOCKS5 提供目标 IP，可以在顶层 `[sniffer]` 中将 `enabled` 和 `override_destination` 都设为 `true`，用嗅探到的域名替换发给 TUIC 服务端的 TCP 目标。字段和默认值见[服务端配置](server.md#tls-sniffer)。

## 配置编辑器

在编辑器表单填写常用配置项，预览区会实时生成配置。逐行悬浮或聚焦可查看字段说明。

[在配置工作室中打开客户端模板](/config-studio/?schema=tuic-client){ .md-button .md-button--primary }

编辑器默认导出 TOML，也可切换为 JSON 或 YAML。客户端模板默认使用 Quinn，也可切换到 Quiche。切换时保留 `[backend]` 的收发窗口，并只导出当前后端适用的选项。空闲超时留空时由客户端按[心跳设置](experimental.md)选择默认值。

安全分区默认勾选「优先使用后量子密钥交换」，导出时会将开关状态写入 `security.prefer-post-quantum`。ECH、自定义信任证书（仅 Quinn）、上游代理、TLS 嗅探及下表中的选项需在导出后手动配置。

| 配置项 | v2.5.0 行为 |
| --- | --- |
| 顶层 `ipstack_prefer` | 客户端解析 TUIC 服务端域名时的地址族偏好。默认 `"v4first"`，也可设为 `"v6first"`、`"v4only"` 或 `"v6only"`。显式设置 `ip` 或由 SOCKS5 上游解析时，TUIC 目标不走客户端的域名解析。 |
| 顶层 `timeout` | 默认 `"8s"`，用于创建 TUIC 出站及重连时的本地服务端域名解析。UDP 端口转发的空闲超时由各条规则的 `timeout` 设置。 |
| `local.dual_stack` | 控制本地 SOCKS5 的 IPv6 监听套接字是否也接收 IPv4 连接，默认沿用系统行为。 |

## SOCKS5 上游代理 {#socks5-upstream}

在现有客户端配置中添加 `[proxy]`，可让 TUIC 的 QUIC 连接经过 SOCKS5 上游。Quinn 和 Quiche 后端均支持，上游必须提供 **UDP ASSOCIATE**；仅支持 TCP CONNECT 的 SOCKS 服务无法承载 QUIC。

```toml
# 以下字段位于配置顶层，放在其他 [section] 之前。
server = "tuic.example.com:8443"
timeout = "8s"
reconnect = true
reconnect_initial_backoff = "500ms"
reconnect_max_backoff = "30s"

[proxy]
server = "socks.example.com:1080"
udp_buffer_size = 2048
# 需要认证时，同时填写 username 和 password。
```

将示例片段加入现有配置，保留 TUIC 身份凭据和 TLS 设置。上游的用户名和密码须同时填写，长度各为 1–255 字节。同时省略时采用无认证方式。`udp_buffer_size` 为有界分配提示，较小的值不会截断 QUIC 报文。

代理模式下，TUIC 服务器域名交给 SOCKS5 上游解析。若顶层显式设置 `ip`，则上游直接连接该 IP。客户端解析 SOCKS5 服务器自身的域名。TLS 验证名称与 TUIC 凭据仍取自原服务器配置。

设为 `lazy = true` 时，客户端收到首个业务请求才连接上游。设为 `lazy = false` 时，客户端在启动期间握手，握手失败则退出。`timeout` 限制上游会话建立和代理模式下的初次 TUIC 握手。代理控制连接断开后，客户端按重连参数恢复，禁用重连时链路停止。代理故障时客户端不会回退到直连 TUIC 服务端。

## 端口转发

除 SOCKS5 外，客户端还可以将本地端口直接转发至远端目标。

```toml
[local]
server = "127.0.0.1:1080"

[[local.tcp_forward]]
listen = "127.0.0.1:8080"
remote = "example.com:80"

[[local.udp_forward]]
listen = "127.0.0.1:5353"
remote = "8.8.8.8:53"
timeout = "60s"
```

`local.tcp_forward` 和 `local.udp_forward` 分别监听本地 TCP、UDP 端口，并通过 TUIC 服务端访问 `remote`。UDP 转发的空闲超时默认为 `"60s"`。访问内网时请参阅[服务端目标地址限制](server.md#destination-restrictions)。

## 许可证

本仓库代码依据 [GNU General Public License v3.0 or later](https://github.com/Itsusinn/tuic/blob/main/LICENSE) 发布。欢迎提交 Issue 与 Pull Request。
