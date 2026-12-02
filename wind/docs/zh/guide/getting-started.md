# 快速开始

本页介绍如何从源码构建独立 `wind` 程序、生成初始配置、启动本地代理并验证转发链路。完整字段参考见 [CLI 与配置](cli-and-config.md) 和 [入站与出站](inbounds-and-outbounds.md)。

## 环境要求

- **Rust 工具链**：1.85 及以上版本（工作区使用 Rust Edition 2024）。
- **Git**：Cargo 会拉取 `quinn`、`quinn-congestions`、`rust-proxy/quiche` 等固定 Git 依赖。
- **按需依赖**：
  - 使用 `naive` 出站时，默认在运行时动态加载 Chromium `libcronet`，也可以在编译期启用预编译下载或静态链接；详见 [传输与构建](building-and-transports.md#naive-cronet)。
  - 在库模式中启用 `quiche` 后端需要目标平台的 C/C++ 工具链、CMake、libclang（Windows 还需 NASM）；独立 `wind` 二进制默认仅依赖 `wind-tuic` 的 `quinn` 后端，无需额外构建 BoringSSL。

## 构建 `wind`

```console
git clone https://github.com/rust-proxy/wind.git
cd wind
cargo build --locked --release -p wind
```

如果计划使用 `naive` 出站，并希望在编译时自动下载经 SHA-256 校验的 `libcronet` 预编译库，可启用 `download` 或静态下载组合：

```console
# 动态加载模式：编译期下载预编译共享库到 OUT_DIR
cargo build --locked --release -p wind --features download

# 静态链接模式：下载并静态嵌入 Cronet 归档，运行时无需额外共享库
cargo build --locked --release -p wind --features naive-static,naive-download
```

构建完成后，可执行文件位于 `target/release/wind`（Windows 为 `target\release\wind.exe`）。

## 生成初始配置

使用 `init` 子命令可输出一份默认的配置文件，支持 YAML（默认）与 TOML：

=== "YAML"

    ```console
    wind init
    # 在当前目录生成 config.yaml
    ```

=== "TOML"

    ```console
    wind init --format toml
    # 在当前目录生成 config.toml
    ```

配合 `-C` / `--config-dir` 可将默认配置直接生成到指定目录（目录不存在时自动创建）：

```console
wind -C /etc/wind init --format toml
```

!!! warning "替换默认凭据"
    `wind init` 生成的配置包含示例 UUID、密码和本机地址，仅用于展示结构。上线前请替换为真实的服务器地址、SNI、UUID 和密码。

## 最小配置示例

以下示例开放一个同时接受 HTTP 和 SOCKS4/4a/5 的 `mixed` 本地入口，并通过 TUIC 出站转发流量：

=== "YAML"

    ```yaml
    inbounds:
      - type: mixed
        tag: local-in
        listen_addr: "127.0.0.1:1080"

    outbounds:
      - type: tuic
        tag: tuic-out
        server_addr: "203.0.113.10:8443"
        sni: "tuic.example.com"
        uuid: "00000000-0000-4000-8000-000000000001"
        password: "change-this-password"
        alpn:
          - h3
    ```

=== "TOML"

    ```toml
    [[inbounds]]
    type = "mixed"
    tag = "local-in"
    listen_addr = "127.0.0.1:1080"

    [[outbounds]]
    type = "tuic"
    tag = "tuic-out"
    server_addr = "203.0.113.10:8443"
    sni = "tuic.example.com"
    uuid = "00000000-0000-4000-8000-000000000001"
    password = "change-this-password"
    alpn = ["h3"]
    ```

- `tuic` 出站的 `server_addr` 在独立 `wind` 中要求为 `IP:端口` 形式；证书校验默认开启（`skip_cert_verify = false`），并通过 `sni` 指定证书域名。
- 声明列表中的第一个出站为默认出口。

## 启动与验证

```console
# 显式指定配置文件
wind -c ./config.yaml

# 或加载指定目录下的 config.toml / config.yaml
wind -C /etc/wind --log-level debug
```

启动后，通过本地端口分别测试 SOCKS5 与 HTTP 代理：

```console
curl --socks5-hostname 127.0.0.1:1080 https://example.com
curl -x http://127.0.0.1:1080 https://example.com
```

按下 `Ctrl-C`（或发送 `SIGTERM`）会触发优雅关停：Wind 会取消所有监听任务并在关停超时内排空活跃转发任务。
