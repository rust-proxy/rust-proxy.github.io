# CLI 与配置

本页说明独立 `wind` 二进制的命令行参数、配置文件发现与合并规则、环境变量覆盖以及配置解析期的严格校验行为。各入站和出站的具体字段请参见 [入站与出站](inbounds-and-outbounds.md)。

## 命令行参数

| 选项 | 别名 | 参数 | 默认值 | 说明 |
| --- | --- | --- | --- | --- |
| `-c`, `--config` | `-f` | `<PATH>` | 无 | 指定额外的配置文件路径；扩展名必须为 `.toml`、`.yaml` 或 `.yml` |
| `-C`, `--config-dir` | `-d` | `<PATH>` | 当前工作目录 | 指定配置目录，从中自动查找 `config.toml` 与 `config.yaml` |
| `-D`, `--work-dir` | — | `<PATH>` | 继承进程目录 | 在加载配置或执行 `init` 之前切换进程工作目录 |
| `--log-level` | `-l` | `<LEVEL>` | `info` | 日志级别：`trace`、`debug`、`info`、`warn` 或 `error` |
| `-v`, `--version` | `-V` | — | — | 输出 `wind <version>` 并退出（构建期可通过 `WIND_OVERRIDE_VERSION` 覆盖） |

### 子命令

- `wind init [--format yaml|toml]`：生成一份默认配置并写入当前目录（或 `--config-dir` 指定的目录）下的 `config.yaml` 或 `config.toml`。`--format` / `-f` 默认为 `yaml`。

### 日志过滤范围

`--log-level` 仅调节 `wind` 工作区内部各 crate 的日志目标级别，第三方依赖的日志目标保持 `info` 级别。未识别的日志级别会导致启动直接失败并列出合法取值。

## 配置加载与合并优先级

`wind` 使用 [Figment](https://docs.rs/figment/) 加载配置，按以下顺序逐层合并（后加载的层覆盖先前层）：

1. **目录默认文件**：
    - 若指定了 `--config-dir <DIR>`，依次检查并加载 `<DIR>/config.toml`、`<DIR>/config.yaml`（存在即合并）。
    - 若未指定 `--config-dir`，依次检查并加载当前工作目录下的 `config.toml`、`config.yaml`。
2. **显式配置文件**：若指定了 `--config <PATH>`，按扩展名加载 `.toml`、`.yaml` 或 `.yml`。传入不支持的扩展名（例如 `.json`）会立即报错退出，不会静默按 TOML 解析。
3. **环境变量**：合并带有 `WIND_` 前缀的环境变量。

!!! note "工作目录顺序"
    如果同时传入 `--work-dir` 和相对路径的 `--config` 或 `--config-dir`，`wind` 会先切换工作目录，再解析相对路径。

## 顶层结构

配置包含以下三个顶层键。

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `sniffer` | 对象 | 否（默认关闭） | 代理 TCP 的 TLS ClientHello 嗅探策略 |
| `inbounds` | 列表 | 否（默认空） | 入站监听器列表，每项通过 `type` 区分协议 |
| `outbounds` | 列表 | 是（至少 1 项） | 出站处理器列表，每项通过 `type` 区分协议 |

```yaml
inbounds:
  - type: socks   # socks | http | mixed | tunnel
    tag: local-in
    listen_addr: "127.0.0.1:1080"

outbounds:
  - type: tuic    # socks | tuic | hysteria2 | naive | load-balance
    tag: main-out
    server_addr: "203.0.113.10:8443"
    sni: "tuic.example.com"
    uuid: "00000000-0000-4000-8000-000000000001"
    password: "change-this-password"
```

## TLS 嗅探（`sniffer`）

顶层 `sniffer` 默认关闭。启用后，默认检查目标为 IP、端口为 443 的代理 TCP 流。Wind 最多读取 64 KiB，等待完整 ClientHello 的默认时限为 300 毫秒。超时或没有可用 SNI 时按原目标转发，已读字节原样回放。

以下片段可合并到上面的配置中，让 `local-in` 在取得 SNI 时用它替换目标主机，保留原端口。固定出站也支持这种替换。

```yaml
sniffer:
  enabled: true
  inbounds: [local-in]
  ports: [443]
  timeout: 300ms
  override_destination: true
```

- `override_destination` 默认关闭，此时 SNI 仅用于规则匹配。独立 `wind` 的 `DefaultRouter` 不按域名选择出站，固定出站会跳过仅供匹配的嗅探。
- `skip_src_address` 和 `skip_dst_address` 按 IP 或 CIDR 排除连接。`skip_domain` 忽略匹配的名称。遇到 ECH 时只能读取外层名称，可通过 `ech_public_names` 排除指定的公开名称。
- `parse_pure_ip` 默认开启。若目标已是域名，可用 `rewrite_domain` 或 `force_domain` 选择要检查的连接。`dns_mapping` 仅提供本地映射，`force_dns_mapping` 控制是否检查命中映射的连接。`rule_sets` 可定义命名列表，`geodata` 可指定 [v4 快照](../architecture/routing-and-services.md#wind-geodata)。

## 默认路由与静态校验

在构建任何网络连接或打开监听套接字之前，`wind` 会将持久化配置解析为强类型运行配置（`ResolvedConfig`）并执行以下检查：

- **拒绝未知字段**：所有配置结构体均启用 `deny_unknown_fields`。拼错顶层键或嵌套字段名（如 `outbunds`、`server_adr`、`proxys`）会在启动时立即报错，并指出误写的键名，不会静默回退默认值。
- **标签唯一性**：所有 `inbounds` 的 `tag` 必须互不相同，所有 `outbounds` 的 `tag` 也必须互不相同。
- **默认出站**：`outbounds` 不能为空；声明顺序中的**第一项**自动作为默认出站。
- **当前路由策略**：独立 `wind` 进程当前内置 `DefaultRouter`，所有未指定固定 `outbound` 的入站流量都转发给默认出站。若需要基于规则的 ACL 分流、GeoIP/GeoSite 匹配或环回/私有地址防护，请通过 Rust 库接入 [`wind-acl`](../architecture/routing-and-services.md#wind-acl) 或使用基于 Wind 构建的 [TUIC](/tuic/)。
- **固定出口校验**：入站若声明了 `outbound`，该标签必须存在于 `outbounds` 中；指向固定出口的流量会跳过路由器，且不会回退到默认出站。
- **负载均衡拓扑排序**：`load-balance` 组中的 `proxies` 允许引用声明在后面的出站或其它 `load-balance` 组。解析器会自动进行拓扑排序，并在发现未知标签、自引用或循环依赖时拒绝启动。
- **地址与参数检查**：`tuic.server_addr` 校验为合法 `SocketAddr`；`tunnel.remote_addr` 与 `socks.server_addr` 拒绝空域名、超 255 字节域名及 `0` 端口；`tunnel` UDP 的 `timeout` 不得小于 `4ns`；`socks` 出站的 `username`/`password` 须同填或同省且各为 1–255 字节。

## 启动阶段与资源释放

`wind` 按固定顺序装配运行时组件，以保证链式传输依赖就绪且失败时不泄漏端口：

1. 构造所有 `socks` 出站。
2. 提前绑定并启动固定指向已构造 `socks` 出站的 `tunnel` 入站（用于承载上游代理链路，见 [链式代理](chain-proxy.md)）。
3. 按拓扑顺序构造其余出站（`tuic`、`hysteria2`、`naive`、`load-balance`），并启动非 `lazy` 负载均衡组的健康检查任务。
4. 绑定并启动其余入站监听器。

插件通过 `Startup::start_dependency` 提前启动隧道。所有入站就绪后才完成启动。启动失败、取消或超时（默认 30 秒）会触发回滚，释放监听端口并停止已启动的任务。
