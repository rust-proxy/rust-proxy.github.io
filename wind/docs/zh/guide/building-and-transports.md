# 传输后端与构建选项

Wind 将底层传输实现解耦到独立 crate，允许消费方在编译期精确选择 QUIC 引擎和 Cronet 链接模式。

## QUIC 双后端（`wind-quic` / `wind-tuic`） {#quic-backends}

`wind-quic` 为 `quinn` 与 `tokio-quiche` 提供统一的异步句柄抽象，`wind-tuic` 的协议状态机运行在这层抽象之上，因此两种后端可以单独启用，也可以在同一二进制中共存。

### Feature 选型

| Crate | Default Features | 说明 |
| --- | --- | --- |
| `wind-quic` | `["quiche"]` | 可按需启用 `quiche`、`quinn`、`h3` |
| `wind-tuic` | `["server", "client", "quinn", "quiche", "masquerade"]` | `masquerade` 隐含 `server` 与 `wind-quic/h3` |

仅集成 Quinn 客户端时，关闭默认特性并启用 `client` 和 `quinn`。Quinn 使用 `wind-rustls` 和 AWS-LC。

```toml
[dependencies]
wind-tuic = { version = "0.5.0", default-features = false, features = ["client", "quinn"] }
```

### 构建依赖与工具链

启用 `quiche` 后端需要编译 BoringSSL：

- 目标平台的 C/C++ 编译器、CMake 与 `libclang`；
- Windows 平台额外需要 NASM；
- 交叉编译需准备好目标架构对应的编译器与 sysroot。

`wind-quinn` 和 `wind-tokio-quiche` 来自 crates.io，后者固定匹配的 `wind-quiche` 与 `wind-datagram-socket` 版本。

Wind 工作区用以下设置启用部分不稳定的 Rust 特性。Cargo 不继承依赖的配置，使用稳定版 Rust 的外部项目需将以下设置合并到自己的 `.cargo/config.toml`。

```toml
[env]
RUSTC_BOOTSTRAP = "wind_core,wind_quic,wind_tuic,wind_socks,wind_naive"
```

### 双后端能力对比

| 能力 | Quinn 后端 | Quiche 后端 |
| --- | --- | --- |
| 加密库 | `wind-rustls`（AWS-LC） | BoringSSL |
| `wind-tuic` 拥塞控制 | `Bbr`（默认）、`Bbr3`、`Bbr3Lfn`、`VivaceLoss`、`VivaceLatency`、`Cubic`、`NewReno` | `Cubic`（库默认）、`Bbr`、`Reno` |
| 流控调窗 | 固定流/连接接收窗口、支持 `initial_window` / GSO / PMTU | 支持初始与最大流/连接自动扩窗、HyStart++、`pacing` 限速 |
| 证书热更新 | 通过 `TlsProvider::Resolver` 对接 `rustls::server::ResolvesServerCert`（如 `wind-acme`） | 通过 `CertStore::update` 原子切换，保留既有连接与 ECH 密钥 |
| ECH（Encrypted Client Hello） | 不支持（传入 `ech_config_list` 直接报错） | 支持服务端 `CertStore::with_ech_key` 与客户端 `ech_config_list` 强制验收 |
| 0-RTT 会话恢复 | 由 rustls / quinn 原生会话缓存处理 | 客户端自动抓取并缓存 `NewSessionTicket` 供重连复用 |
| HTTP/3 伪装 | 支持（`masquerade` feature） | 支持（`masquerade` feature） |

Wind 0.5.0 的 Quinn 入站和出站均支持 `CongestionControl::Bbr3Lfn`，适用于高带宽、长时延链路。出站还可用 `TuicOutboundBuilder::congestion_controller_factory` 覆盖枚举选择。每条新连接都会创建独立的控制器，已有连接继续使用原控制器。自定义实现应使用 `wind_tuic::quinn::congestion` 导出的接口。

!!! note "ECH 强制验收语义"
    当 Quiche 客户端配置了 `ech_config_list` 时，连接要求 BoringSSL 明确确认 ECH 已被服务端接受，拒绝或无可用配置会直接返回错误，不会静默降级为明文 SNI，也不会自动采用服务端下发的 retry configs。

---

## NaïveProxy 与 Cronet（`wind-naive`） {#naive-cronet}

`wind-naive` 通过 [`libcronet`](https://crates.io/crates/libcronet) 调用 Chromium Cronet C API 建立 HTTP/2 或 HTTP/3 `CONNECT` 隧道。

### 链接模式与 Feature 组合

`wind` 顶层包与 `wind-naive` 的 feature 对应关系如下：

| `wind` CLI feature | `wind-naive` feature | 行为 |
| --- | --- | --- |
| （默认无） | （默认无） | 桌面端运行时动态加载 `libcronet`，编译期不联网 |
| `download` | `download` | 编译期从 `rust-proxy/cronet-binaries` 下载匹配平台的预编译库并校验 SHA-256 |
| `naive-dynamic` | `dynamic` | 显式选择运行时动态加载；在桌面端与静态链接同时开启时优先动态加载 |
| `naive-static` | `static-link` | 静态链接本地 Cronet 归档（配合 `CRONET_LIB_DIR`），运行时无需外部共享库 |
| `naive-download` | `download-static` | 仅在启用静态链接时下载并校验预编译归档；动态模式下保持运行时加载且不联网 |

#### 常用构建命令

```console
# 1. 动态加载 + 编译期自动下载预编译 libcronet
cargo build --locked -p wind --features download

# 2. 静态链接本地准备好的 Cronet 归档
CRONET_LIB_DIR=/path/to/native/lib cargo build --locked -p wind --features naive-static

# 3. 静态链接 + 自动下载并校验预编译归档
cargo build --locked -p wind --features naive-static,naive-download
```

#### 静态归档与平台注意事项

- 预编译静态归档（Linux glibc/musl、Windows MSVC、Apple、Android）固定对应 SagerNet Chromium `v154.0.8037.49` 发布版本，下载时强制执行 SHA-256 校验。
- 若设置了 `CRONET_LIB_DIR`，本地归档优先于自动下载。
- Linux 的 glibc 与 musl 目标必须使用各自匹配的归档。
- Windows MSVC 需要 `cronet.lib` 与配套的 `link_flags.txt`。自动下载会按 Rust CRT 自动匹配：默认 `/MD` 归档无需额外 `RUSTFLAGS`；启用 `+crt-static` 时会自动选择 `/MT` 归档（建议同时传 `--target`）。使用自定义未固定产物时需通过 `CRONET_DOWNLOAD_SHA256`（以及 Windows 下的 `CRONET_DOWNLOAD_LINK_FLAGS_SHA256`）提供校验和。

### 动态库默认搜索顺序

显式设置 `cronet_lib_path` 时，请使用可信共享库或目录的绝对路径。加载失败后初始化终止。省略时先尝试 `download` 提供的预编译库（如有），再依次尝试以下路径。加载器不搜索当前工作目录，也不使用裸库名。

- Linux 使用 `/usr/local/lib/libcronet.so`、`/opt/cronet/libcronet.so`。
- macOS 使用 `/usr/local/lib/libcronet.dylib`、`/opt/cronet/libcronet.dylib`。
- Windows 只在可执行文件所在目录查找 `libcronet.dll`、`cronet.dll`。

### 库调用扩展能力

除独立 CLI 暴露的配置项外，直接调用 `wind-naive` crate 还可使用以下能力：

- **`host_resolver_rules`**：在 `NaiveOutboundOpts` 中传入 Cronet `HostResolverRules`（例如 `MAP proxy.example.com 203.0.113.7`），在固定拨号 IP 的同时保留原始 `server_name` 用于 SNI 与证书校验。
- **`SocketPolicy` 绑定**：通过 `NaiveOutbound::new_with_socket_policy(opts, policy, connect_timeout)` 为引擎内全部 TCP 与 QUIC 物理套接字统一配置网卡绑定或路由标记（不同策略需使用独立 `NaiveOutbound` 实例）：

| 平台 | 网卡绑定 | 路由标记 |
| --- | --- | --- |
| Linux | 按名称设置 `SO_BINDTODEVICE`（1–15 字节） | `SO_MARK` |
| macOS / iOS | 按非零接口索引设置 `IP_BOUND_IF` / `IPV6_BOUND_IF` | 不支持（显式报错） |
| Windows | 按非零接口索引设置 `IP_UNICAST_IF` / `IPV6_UNICAST_IF` | 不支持（显式报错） |
| Android 及其他 | 不支持（显式报错） | 不支持（显式报错） |

不支持的平台策略会立即返回错误，绝不会静默退化为未绑定拨号。

### UDP-over-TCP v2

`wind-naive` 使用 Vest 生成的编解码器在单条 `CONNECT` 隧道上复用 sing-box UoT v2 协议，以承载双向 UDP 会话：

- 连接目标固定为魔术域名 `sp.v2.udp-over-tcp.arpa`；
- 隧道建立后先发送一次 non-connect 请求头（`0x00` + SOCKS5 地址格式），允许单条隧道扇出到多个不同 UDP 目标；
- 随后每个数据报按 `UoT 地址（0x00 IPv4 / 0x01 IPv6 / 0x02 Domain）‖ u16 大端长度 ‖ 载荷` 成帧收发。
