# 服务端

`tuic-server` 是 TUIC v5 服务端，支持自签证书、ACME 自动签发和续期、ACL 路由、直连与 SOCKS5 出站、管理 API 及 HTTP/3 伪装。

本页介绍服务端的安装、启动与配置。容器部署见 [Docker 部署](docker.md)。

## 安装

预编译二进制文件和源码构建步骤见[快速入门](getting-started.md)。

## 启动

```console
# 指定配置文件
tuic-server -c /etc/tuic/config.toml

# 指定配置目录：按字母序使用首个可识别的配置文件
tuic-server -d /etc/tuic

# 在当前目录生成示例配置 config.toml
tuic-server --init
```

同时提供 `-c` 和 `-d` 时，优先使用 `-c`。`-d` 按文件名排序，选取目录中首个扩展名可识别的配置文件。若文件扩展名无法识别，请用 `TUIC_CONFIG_FORMAT` 指定解析格式，并用 `-c` 指定文件。

## 配置

配置文件格式根据扩展名判断：

- **TOML**：`.toml`（推荐）
- **JSON5**：`.json`、`.json5`（兼容旧配置）
- **YAML**：`.yaml`、`.yml`

若文件扩展名无法识别，请用环境变量 `TUIC_CONFIG_FORMAT` 指定格式，支持 `toml`、`json`、`json5`、`yaml` 和 `yml`。服务端会自动迁移 `[quic]`、`[camouflage]` 等旧字段。编写新配置时请使用下文的字段名。

### 配置编辑器

在编辑器表单填写常用配置项，预览区会实时生成配置。逐行悬浮或聚焦可查看字段说明。

[在配置工作室中打开服务端模板](/config-studio/?schema=tuic-server){ .md-button .md-button--primary }

编辑器默认输出 TOML，也可切换为 JSON 或 YAML，并可直接复制或下载。服务端模板可切换 Quinn 和 Quiche，[收发窗口](#transport-windows)只在 `[backend]` 中写一次，切换后端会保留这两个值。`rules`、`[dns]`、`[geodata]`、`[restful]`、`[masquerade]` 等段落同样可以在编辑器中配置。

安全分区默认勾选「优先使用后量子密钥交换」，导出时会将开关状态写入 `security.prefer-post-quantum`。如需启用 TLS 嗅探，请在导出的配置中添加顶层 `[sniffer]`。

!!! note "预留字段"

    `udp_relay_ipv6` 和 `task_negotiation_timeout` 保留用于兼容旧配置。`dual_stack` 已接入两个后端，可手动在顶层设置，控制 IPv6 监听套接字是否接受 IPv4 流量，默认开启。

### QUIC 后端 {#quic-backends}

默认使用 Quinn。设定 `[backend]` 中的 `mode = "quiche"` 可切换到 Quiche。v2.5.0 的 LoongArch64 构建只提供 Quinn。后端专用参数分别放在 `[backend.quinn]` 和 `[backend.quiche]`。

以下 Quiche 服务端参数可手动加入配置，省略时使用后端默认值。

| 配置项 | 作用 |
| --- | --- |
| `backend.quiche.congestion_control.initial_window` | 初始拥塞窗口，单位为字节。该值除以最大发送 UDP 载荷的字节数后向下取整，结果限制在 1–20,000 个包。 |
| `backend.quiche.max_outstanding_sent_packets` | 每条 QUIC 连接跟踪的已发送包上限，填写正整数。 |

两种后端均可启用 `[masquerade]`，把收到的非 TUIC HTTP/3 请求反向代理到 `upstream`。用作 HTTP/3 入口时，应在 `tls.alpn` 中包含 `h3`。

0-RTT 默认关闭，可通过顶层 `zero_rtt_handshake` 启用。Quiche 也接受 `backend.quiche.zero_rtt`。客户端仍需启用 0-RTT 且会话可恢复，早期数据可能被重放。

Quinn 服务端可在 `[experimental]` 中设置 `early_auth` 和 `handshake_copy`，空闲上限仍由 `backend.quinn.max_idle_time` 指定。提前认证默认关闭，开启后可能在握手完成前转发可重放的业务数据。详见[安全与实验选项](experimental.md)。

#### 拥塞控制 {#congestion-control}

客户端和服务端分别控制本端的发送速率，默认算法为 `bbr`。要调整下载方向，在服务端配置。要调整上传方向，在客户端配置。两端无需选择相同的算法。

v2.5.0 新增的 `bbr3-lfn` 面向高带宽、长时延链路，在排队时延较低时提高对丢包的容忍度。使用默认的 Quinn 后端时，将以下片段合并到需要调整的一端。

```toml
[backend.quinn.congestion_control]
controller = "bbr3-lfn"
```

使用 Quiche 时，表名改为 `[backend.quiche.congestion_control]`。Config Studio 会在切换后端时保留所选的 `controller`，下表列出运行时实际使用的算法。

| `controller` | Quinn | Quiche |
| --- | --- | --- |
| `bbr` | BBR | BBR（`bbr2_gcongestion`） |
| `bbr3`、`bbr3-lfn` | BBRv3、BBRv3 LFN | 记录警告并回退到 BBR |
| `vivace-loss`、`vivace-latency` | PCC Vivace 丢包模式、时延敏感模式 | 记录警告并回退到 BBR |
| `cubic` | CUBIC | CUBIC |
| `newreno` | New Reno | Reno |

Quinn 服务端的 `initial_window` 默认是 1 MiB，单位为字节。两种 Vivace 模式不使用这个参数。

#### 收发窗口 {#transport-windows}

从 v2.4.0 起，客户端和服务端都可以在各自的 `[backend]` 中设置窗口。以下为默认值，单位是字节。已有 `[backend]` 段时，将两行设置加入该段即可。

```toml
[backend]
send_window = 20971520
receive_window = 8388608
```

| 字段 | Quinn | Quiche |
| --- | --- | --- |
| `send_window`（默认 20 MiB） | 每条连接的所有可靠流共享额度，计入排队和在途的流数据，原生 DATAGRAM 不占用额度 | 与 Quinn 相同 |
| `receive_window` 为 8 MiB（默认值，含显式填写） | 客户端和服务端均固定为单流 8 MiB、连接 20 MiB | 两端均为单流 8 MiB、连接 20 MiB，初始值与最大值相同 |
| `receive_window` 为其他值 | 仅设置单流窗口，连接窗口沿用 Quinn 默认值 | 同时设置流和连接的初始窗口，保留后端自动调节 |

将 `send_window` 设为 `0` 会阻塞流数据，无法正常传输。

两项设置独立生效。`[backend]` 中明确填写的值优先，省略的字段沿用旧配置。共享的 `receive_window` 最大为 `4294967295`。需要为两个后端设置不同的值，或需要更大的 Quiche 接收窗口时，请删除相应的共享字段，改在 `[backend.quinn]` 或 `[backend.quiche]` 中单独设置。

如果仍在使用 2.3.x，请将编辑器导出的两个窗口字段移到所用后端的子表中。旧版 Quiche 不执行连接级发送窗口限制。

### 出站与 ACL

- `[outbound.default]` 是默认出站，省略时直连。`[outbound.<name>]` 定义 ACL 或 `rules` 可引用的具名出站。
- `direct` 出站支持 `bind_ipv4`/`bind_ipv6`（单个或多个地址，多个时按轮询负载均衡）、`bind_device`、`tfo`、`routing_mark`。
- `socks5` 出站通过 `addr` 指定上游，认证需要同时设置 `username` 和 `password`。默认拒绝 UDP。设置 `allow_udp = true` 后，UDP 通过上游 SOCKS5 的 UDP ASSOCIATE 转发。上游需要支持该命令。
- 服务端先匹配旧式 `acl`，再匹配 `rules`，使用首条命中的规则。未匹配的流量使用默认出站。旧 ACL 的 `hijack` 字段会被忽略，原规则的匹配条件和出站仍然生效。使用 `GEOIP` 或 `GEOSITE` 时，需要同时提供 `[geodata]` 的 `geoip` 和 `geosite` 文件。

#### 目标地址限制 {#destination-restrictions}

`security.drop_loopback` 和 `security.drop_private` 默认均为 `true`。前者拒绝回环与未指定地址（如 `127.0.0.1`、`::1`、`0.0.0.0`、`::`），后者拒绝私有、链路本地、IPv6 ULA 和 IPv4 CGNAT 地址。限制覆盖 TCP 与 UDP，包括域名解析得到的目标，允许出站的路由规则无法覆盖这些检查。

需要访问内网时，只关闭对应限制，再用认证和路由规则约束可访问的目标。只要有一项目标限制开启，服务端就会解析 SOCKS5 出站的目标域名，并把检查后的 IP 交给 SOCKS5 上游。

### TLS 嗅探 {#tls-sniffer}

启用顶层 `[sniffer]` 后，服务端可读取代理 TCP 连接中 TLS ClientHello 的 SNI，用它匹配域名路由规则。以下示例检查目标端口 443，最多等待 300 毫秒，并保留原始连接目标。

```toml
[sniffer]
enabled = true
ports = [443]
timeout = "300ms"
override_destination = false
```

默认 `enabled = false`，其余三项采用示例中的值。启用后默认检查目标为 IP 的连接。要检查目标已是域名的连接，请设置 `rewrite_domain = true`。要让出站连接使用嗅探到的域名，请设置 `override_destination = true`。未取得可用 SNI 时，服务端按原目标处理。嗅探只检查 TCP，能读取 ClientHello 的外层 SNI，无法读取 ECH 加密的内部名称。

### 管理 API 与连接上限 {#management}

`restful.enabled` 默认为 `false`，管理 API 的默认监听地址为 `127.0.0.1:13471`。设置 `restful.secret` 后，请求须携带 `Authorization: Bearer <令牌>`。留空会关闭鉴权，建议保持回环监听。

`restful.maximum_clients_per_user` 按用户限制并发 TUIC 连接数，默认为 `0`（不限）。此限制独立于管理 API，`restful.enabled = false` 时也会执行。

## TLS 与证书 {#tls}

官方 v2.5.0 构建默认启用 `security.prefer-post-quantum`。Quinn 服务端按客户端提供的顺序选择双方均支持的密钥交换组。开启此选项时，Quiche 服务端优先选择 `X25519MLKEM768`，同时接受传统组。调整优先级的方法见[后量子密钥交换](client.md#post-quantum)。

TLS 是必需项，可通过以下方式之一提供证书。

### 内置 ACME

服务端内置 ACME，可通过 Let's Encrypt 自动申请并续期证书。

```toml
[tls]
auto_ssl = true
hostname = "your.domain.com"
acme_email = "admin@your.domain.com"
```

注意事项：

- 服务器必须能从公网访问 **TCP 80** 端口以完成 HTTP-01 验证。
- 在 Linux 上以非 root 用户运行时，可能需要允许绑定特权端口：
  ```sh
  setcap CAP_NET_BIND_SERVICE=+eip <tuic-server 可执行文件路径>
  ```
- `data_dir` 用于持久化 ACME 状态，需可写。缺省时使用工作目录。可用 `tls.acme_staging = true` 测试签发流程，测试证书通常不受客户端信任。
- 签发失败时请检查日志、域名解析和 80/TCP 连通性。若同时启用 `self_sign`，服务端会直接选择自签证书，跳过 ACME。

### 手动签发

也可以使用 [acme.sh](https://github.com/acmesh-official/acme.sh) 等工具手动获取证书。

```sh
acme.sh --issue -d www.yourdomain.org --standalone
acme.sh --install-cert -d www.yourdomain.org \
  --key-file       /CERT_PATH/key.crt  \
  --fullchain-file /CERT_PATH/cert.crt
```

将 PEM 格式的完整证书链和私钥分别填入 `[tls]` 的 `certificate`、`private_key`。相对路径按 `data_dir` 解析；`data_dir` 的相对路径按进程工作目录解析。切换到手动证书时，保持 `self_sign` 和 `auto_ssl` 关闭。更新手动证书文件后应重启服务端以加载新证书。

### 自签名证书

测试时可设 `tls.self_sign = true`，并用 `tls.hostname` 指定生成证书的名称。该方式在服务端启动时生成证书。客户端示例见[快速入门](getting-started.md)。

如需加密客户端发送的内部服务名，可参阅 [ECH 配置](ech.md)。ECH 服务端使用 Quiche。

## Docker

使用官方镜像运行服务端的完整步骤（`docker run`、Docker Compose、数据目录与证书挂载、排错）见 [Docker 部署](docker.md)。

## 许可证

本仓库代码依据 [GNU General Public License v3.0 or later](https://github.com/Itsusinn/tuic/blob/main/LICENSE) 发布。欢迎提交 Issue 与 Pull Request。
