# 链式代理与固定出口

在 Wind 入站中设置 `outbound`，可直接将该入站的流量绑定到已声明的出站并跳过路由器。结合 `tunnel` 入站与 `socks` 出站，可以在不修改传输协议实现的前提下组装多跳链路（例如通过上游 SOCKS5 UDP 代理承载 TUIC 的 QUIC 传输）。

## 固定出口语义

- 任意入站声明 `outbound: <tag>` 后，所有流量直接交由对应出站处理，不再经过路由器。
- 若引用的出站标签不存在，Wind 在配置解析期直接报错退出，**不会**静默回退到默认出站。
- 省略 `outbound` 时，入站沿用常规路由（在独立 `wind` 中转发至列表中的第一个出站）。

## 组装前置条件

手工组装多跳链路时，需要注意两项行为约束：

1. **固定本地监听端口**：`tunnel` 入站允许 `listen_addr` 端口填 `0`（由系统分配），但在独立 `wind` 配置中，下游出站（如 `tuic.server_addr`）必须填写明确的监听端口，因此手工配置时应为 `tunnel` 分配固定回环端口（如 `127.0.0.1:10900`）。
2. **域名延后解析**：`tunnel` 的 `remote_addr` 接受域名、IPv4 或带方括号 IPv6 及非零端口。域名不会在本地解析，而是原样交给上游出站（如 SOCKS5 服务器）解析。

## 示例：通过 SOCKS5 上游承载 TUIC

以下示例展示独立 `wind` 如何将本地 SOCKS5 流量经由 `tuic` 出站发出，同时把 `tuic` 本身的 QUIC UDP 数据报经由本地 UDP `tunnel` 转发到支持 `UDP ASSOCIATE` 的上游 SOCKS5 代理。使用前请替换所有示例地址和凭据：

=== "YAML"

    ```yaml
    inbounds:
      - type: socks
        tag: local
        listen_addr: "127.0.0.1:1080"
        outbound: tuic

      - type: tunnel
        tag: tuic-transport
        listen_addr: "127.0.0.1:10900"
        remote_addr: "tuic.example.com:8443"
        network: udp
        outbound: socks-upstream

    outbounds:
      - type: socks
        tag: socks-upstream
        server_addr: "socks.example.com:1080"
        allow_udp: true
        udp:
          timeout: 8s
          buffer_size: 2048
          reconnect: true
          initial_backoff: 500ms
          max_backoff: 30s

      - type: tuic
        tag: tuic
        server_addr: "127.0.0.1:10900"
        sni: "tuic.example.com"
        uuid: "00000000-0000-4000-8000-000000000001"
        password: "change-this-password"
    ```

=== "TOML"

    ```toml
    [[inbounds]]
    type = "socks"
    tag = "local"
    listen_addr = "127.0.0.1:1080"
    outbound = "tuic"

    [[inbounds]]
    type = "tunnel"
    tag = "tuic-transport"
    listen_addr = "127.0.0.1:10900"
    remote_addr = "tuic.example.com:8443"
    network = "udp"
    outbound = "socks-upstream"

    [[outbounds]]
    type = "socks"
    tag = "socks-upstream"
    server_addr = "socks.example.com:1080"
    allow_udp = true

    [outbounds.udp]
    timeout = "8s"
    buffer_size = 2048
    reconnect = true
    initial_backoff = "500ms"
    max_backoff = "30s"

    [[outbounds]]
    type = "tuic"
    tag = "tuic"
    server_addr = "127.0.0.1:10900"
    sni = "tuic.example.com"
    uuid = "00000000-0000-4000-8000-000000000001"
    password = "change-this-password"
    ```

### 启动顺序与安全要点

- **避免默认出口误选**：由于 `socks-upstream` 排在 `outbounds` 列表首位，本地入口 `local` 必须显式指定 `outbound: tuic`，否则未绑定出口的流量会直接落到 `socks-upstream`。
- **分阶段启动**：Wind 会先构造 `socks-upstream` 并提前启动固定指向它的 `tuic-transport` UDP 隧道，再建立 `tuic` 的 QUIC 连接，最后开放 `local` 业务监听。若建链阶段取消或失败，已提前绑定的本地 UDP 端口会被自动释放。
- **TLS 校验不变**：`tuic` 出站虽然向回环地址 `127.0.0.1:10900` 发送 UDP 数据报，但 TLS SNI 与证书校验仍严格针对 `tuic.example.com` 执行。
- **重连行为**：当上游 SOCKS5 控制连接中断且 `udp.reconnect` 为 `true` 时，重连间隔从 `initial_backoff` 逐次加倍直至 `max_backoff`；重连期间新到达的数据报会被丢弃，由内层 QUIC 协议自行恢复。

## 与 `tuic-client` 的关系

[tuic-client 的上游代理配置](/tuic/client/#socks5-upstream) 内置了上述链路的自动装配，并同时支持 Quinn 和 Quiche 后端。与独立 `wind` 的手工配置不同，`tuic-client` 会持续持有系统分配的临时回环端口，其内部隧道只接受预先绑定的 TUIC 本地发送套接字发出的数据报；普通 `tunnel` 入站则允许多个本地来源共享转发。
