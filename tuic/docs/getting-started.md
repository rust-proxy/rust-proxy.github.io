# 快速入门

用 `tuic-server` 和 `tuic-client` 建立一条代理链路，再通过本地 SOCKS5 发起请求。完整配置见[服务端](server.md)和[客户端](client.md)。

## 先决条件

- 客户端可访问的服务器，该服务器需拥有公共 IP 地址或可解析的域名。
- 服务器必须允许 **UDP** 监听端口；TCP 流量也会通过 UDP 进行代理，且 QUIC 不使用 TCP 监听端口。
- 客户端和服务器的时间大致同步，并且能够解析彼此的地址。

## 获取软件

下载与你的操作系统和 CPU 架构匹配的服务端、客户端二进制文件。Windows 文件带 `.exe` 后缀。在 Linux 和 macOS 上，可用 `chmod +x` 为下载的文件添加执行权限。[GitHub Releases](https://github.com/Itsusinn/tuic/releases/tag/v2.4.0)

以下示例假设 `tuic-server` 和 `tuic-client` 已安装到 `PATH`。也可以把示例中的程序名替换为下载文件的实际路径。

从源码构建需要当前稳定版 Rust、Git 及目标平台的原生构建工具。Cargo 会按锁文件从 crates.io 获取 Wind、Quinn 和 TLS 依赖，无需初始化子模块或手动打补丁。

```console
git clone --branch v2.4.0 https://github.com/Itsusinn/tuic.git
cd tuic
cargo build --locked --release --package tuic-server --package tuic-client
```

可执行文件位于 `target/release/`，Windows 上带有 `.exe` 后缀。

## 服务器

### 生成示例配置

```console
tuic-server --init
```

此命令会在当前目录生成包含 5 组随机账户的 `config.toml`。如果文件已存在，命令将报错退出。启动服务端前请检查证书与监听配置。

### 最小配置

以下示例使用自签名证书，供连通性测试。将 `tuic.example.com` 换成自己的服务端域名，并用 `--init` 生成的凭据或自行生成的随机凭据替换示例 UUID 和密码。客户端使用同一组凭据。

```toml
log_level = "info"
server = "[::]:8443"

[users]
"00000000-0000-4000-8000-000000000001" = "change-this-password"

[tls]
self_sign = true
hostname = "tuic.example.com"
alpn = ["h3"]
```

### 启动

```console
# 指定配置文件
tuic-server -c /etc/tuic/config.toml

# 或指定一个目录；系统将自动使用按字母顺序排列的首个可识别配置文件
tuic-server -d /etc/tuic
```

若未提供 `-c` 或 `-d`，服务端会报错退出。配置格式根据文件扩展名推断，支持 `.toml`、`.json`、`.json5`、`.yaml` 和 `.yml`。

### 防火墙

至少需允许 UDP 监听端口（例如 `8443`）上的流量通过。切换到内置 ACME 后，还需从公网开放 **TCP 80** 以完成 HTTP-01 验证。证书配置见[服务端](server.md#tls)。


## 客户端

### 最小配置

```toml
log_level = "info"
server = "tuic.example.com:8443"
uuid = "00000000-0000-4000-8000-000000000001"
password = "change-this-password"

[tls]
sni = "tuic.example.com"
alpn = ["h3"]
skip_cert_verify = true # 仅用于上面的自签名测试

[local]
server = "127.0.0.1:1080"
```

- `server` 是客户端可访问的 `主机:端口` 地址；对于 IPv6，必须写为 `[地址]:端口`。
- `tls.sni` 应填写证书覆盖的域名。通过 IP 连接时也应显式填写。
- 部署时请改用受信任的证书，并删除 `skip_cert_verify` 或设为 `false`。Quinn 客户端也可以用 `tls.certificates` 加载自建 CA 的 PEM 文件。见[客户端 TLS 配置](client.md#tls)。

### 启动客户端

```console
tuic-client -c /etc/tuic/client.toml
```

客户端默认按需连接（`lazy = true`），收到第一个代理请求时才建立 QUIC 连接。如果首次连接暂时失败，可再次发起请求，详见[重连与域名解析](client.md#reconnect)。

### 配置应用程序以使用代理

`local.server` 指定客户端的 SOCKS5 监听地址。启动客户端后，将应用的 SOCKS5 代理设为 `127.0.0.1:1080`。

```console
curl --socks5-hostname 127.0.0.1:1080 https://example.com
```

`--socks5-hostname` 会把目标域名交给 SOCKS5 代理，使目标解析按服务端的路由和出站配置进行。

### 端口转发

除了 SOCKS5，客户端还可以将本地端口直接转发至远程目标。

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

服务端默认拒绝回环和私有目标。访问内网时请参阅[目标地址限制](server.md#destination-restrictions)。

## 开始使用配置编辑器

[打开配置工作室](/config-studio/){ .md-button .md-button--primary }

配置编辑器在浏览器中本地运行。用顶部的方案选择器切换服务端和客户端配置，在左侧填写多用户、TLS、SOCKS5 认证、出站路由或端口转发等设置。右侧实时预览 TOML、JSON 或 YAML，悬停或聚焦某一行可查看字段说明。

## 验证

1. 服务器日志应显示其正在监听并已准备好进行 TLS 连接。
2. 启动客户端后，从本地机器向外部地址发送一个 SOCKS5 请求。
3. 如果请求失败，请按以下顺序检查：UDP 端口是否已打开、`tls.sni` 是否与证书匹配、双方的 `uuid` 和 `password` 是否一致，以及 `tls.alpn` 是否匹配。

配置校验通过后，请通过实际代理请求检查 DNS 解析、TLS 证书、防火墙和代理链路。

