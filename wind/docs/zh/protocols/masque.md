# MASQUE 协议规范

- **文档标识**：MASQUE Protocol Suite Specification (RFC 9297 / RFC 9298 / RFC 9484)
- **类别**：Informational
- **英文版本**：[English](/wind/en/protocols/masque/)

## 备忘录状态

本文档整理 IETF MASQUE（Multiplexed Application Substrate over QUIC Encryption）核心协议族——HTTP 数据报与 Capsule 协议 [RFC9297]、HTTP 中代理 UDP（`CONNECT-UDP`）[RFC9298] 与 HTTP 中代理 IP（`CONNECT-IP`）[RFC9484] 的线路格式、能力协商与端点行为要求，并补充代理生态（如 Cloudflare WARP `cf-connect-ip`）的常见互操作差异，供 Wind 工作区及兼容实现参考。权威互联网标准以所引用的 IETF RFC 原文为准。

## 摘要

MASQUE 是一组运行在标准 HTTP/3（QUIC）、HTTP/2 与 HTTP/1.1 之上的标准化代理隧道协议。借助 Extended CONNECT 机制、QUIC 不可靠数据报扩展与 Capsule 协议，MASQUE 允许在同一条加密 HTTP 连接上复用普通 Web 请求、四层 UDP 流量代理（`CONNECT-UDP`）与三层 IP 分组隧道（`CONNECT-IP`），在避免队头阻塞的同时复用既有 HTTPS/HTTP/3 基础设施。

## 1. 引言

### 1.1. 设计目标

MASQUE 通过标准 HTTP 语义承载任意网络层与传输层隧道，重点解决以下需求：

- **复用标准 HTTP/QUIC 栈**：与普通 HTTPS/HTTP/3 流量共端口共享连接，避免定制传输层握手带来的特征暴露；
- **无队头阻塞的高性能数据报传输**：在 HTTP/3 下直接映射至 QUIC 不可靠数据报帧 [RFC9221]，降低重传延迟与队头阻塞；
- **跨 HTTP 版本的可靠回退**：当 QUIC 数据报不可用、经由 HTTP/2 或 HTTP/1.1 中介转发时，自动通过流内 Capsule 协议 [RFC9297] 无缝承载相同载荷；
- **统一的四层与三层隧道框架**：基于相同的 Extended CONNECT 与 Capsule 基础设施，同时覆盖按目标绑定的 UDP 代理与完整 IP 路由隧道。

### 1.2. 协议族与分层模型

```text
+---------------------------------------------------------------+
|                      被代理的 UDP / IP 流量                   |
+---------------------------------------------------------------+
|        CONNECT-UDP (RFC 9298) / CONNECT-IP (RFC 9484)         |
+---------------------------------------------------------------+
|            HTTP 数据报与 Capsule 协议 (RFC 9297)              |
+---------------------------------------------------------------+
|  HTTP/3 (RFC 9114) / HTTP/2 (RFC 9113) / HTTP/1.1 (RFC 9112)  |
+---------------------------------------------------------------+
|       QUIC + DATAGRAM (RFC 9000, RFC 9221) / TLS + TCP        |
+---------------------------------------------------------------+
```

## 2. 约定与术语

### 2.1. 要求级别用语

本文档中的中文规范词“必须”、“禁止”、“要求”、“应该”、“不应该”、“建议”、“不建议”、“可以”和“可选”按 BCP 14 [RFC2119] [RFC8174] 分别对应英文大写关键字 `MUST`、`MUST NOT`、`REQUIRED`、`SHOULD`、`SHOULD NOT`、`RECOMMENDED`、`NOT RECOMMENDED`、`MAY` 和 `OPTIONAL`。

### 2.2. 术语

- **客户端（Client）**：向 MASQUE 代理发起 Extended CONNECT 隧道请求的端点。
- **代理服务端（Proxy / MASQUE Server）**：接受 Extended CONNECT 请求并在客户端与目标网络间转发 UDP/IP 流量的端点。
- **目标（Target）**：被代理流量的最终目的主机、端口、前缀或网络。
- **Extended CONNECT**：携带 `:protocol` 伪标头（HTTP/2、HTTP/3）或 `Upgrade` 标头（HTTP/1.1）的 HTTP 隧道建立机制。
- **HTTP 数据报（HTTP Datagram）**：与某条 HTTP 请求流关联的不可靠数据报载荷，在 HTTP/3 下承载于 QUIC DATAGRAM 帧。
- **Capsule**：在 Extended CONNECT 对应的 HTTP 数据流上传输的通用 TLV（类型-长度-值）控制或数据分组。
- **Context ID**：位于 HTTP 数据报载荷起始处的变长整数，用于区分载荷语义或扩展上下文。
- **Quarter Stream ID**：HTTP/3 数据报起始处的变长整数，等于关联的客户端发起双向 QUIC 流 ID 除以 4。

### 2.3. 数值与编码约定

- **字节序**：所有多字节定长整数字段均采用网络字节序（大端序）。
- **变长整数（varint）**：遵循 QUIC [RFC9000] 第 16 节定义（长度 1、2、4 或 8 字节，最高 2 位指示字节长度，最大取值 `2^62 - 1`）。依据 [RFC9297]，接收端解码 varint 时不要求发送端必须采用最短字节表示。
- **字段长度缩写**：`1B` = 1 字节，`4B` = 4 字节，`16B` = 16 字节。

## 3. 底层传输与能力协商

### 3.1. 传输版本与 QUIC 要求

实现应该优先运行在基于 QUIC [RFC9000] 的 HTTP/3 [RFC9114] 之上，并启用 QUIC 不可靠数据报扩展 [RFC9221]（在传输参数中通告 `max_datagram_frame_size > 0`）。

当底层连接运行在 HTTP/2 [RFC9113] 或 HTTP/1.1 [RFC9112] 之上，或者 HTTP/3 对端未启用数据报扩展时，端点必须通过请求流内的 `DATAGRAM` Capsule（见第 4.4 节）可靠传输数据报载荷。

### 3.2. HTTP SETTINGS 协商

建立 MASQUE 隧道前，端点通过 HTTP `SETTINGS` 帧协商扩展能力：

| 设置项 | ID | 适用版本 | 允许取值与语义 |
| --- | --- | --- | --- |
| `SETTINGS_ENABLE_CONNECT_PROTOCOL` | `0x08` | HTTP/2 [RFC8441] / HTTP/3 [RFC9220] | `0` 或 `1`；服务端发送 `1` 表示接受携带 `:protocol` 的 Extended CONNECT 请求 |
| `SETTINGS_H3_DATAGRAM` | `0x33` | HTTP/3 [RFC9297] | 必须为 `0` 或 `1`；收到其他值必须以 `H3_SETTINGS_ERROR`（`0x0109`）终止连接 |

发送限制：

- 客户端在收到服务端通告 `SETTINGS_ENABLE_CONNECT_PROTOCOL = 1` 之前，不应该发送 Extended CONNECT 请求（除非基于 0-RTT 记住先前设置）；
- 除非本端与对端均已交换 `SETTINGS_H3_DATAGRAM = 1` 且底层 QUIC 已协商 `max_datagram_frame_size > 0`，否则禁止发送 HTTP/3 数据报。

### 3.3. Extended CONNECT 与 `Capsule-Protocol` 标头

- **HTTP/2 与 HTTP/3**：客户端发送 `:method: CONNECT`、`:protocol: <upgrade-token>`、`:scheme: https`、`:authority: <proxy>`、`:path: <expanded-uri-path>`，并包含结构化布尔标头 [RFC8941] `Capsule-Protocol: ?1`。服务端接受隧道时必须返回 `2xx` 状态码（通常为 `200`）并携带 `Capsule-Protocol: ?1`。
- **HTTP/1.1**：客户端发送 `GET <path> HTTP/1.1`，并携带 `Connection: Upgrade`、`Upgrade: <upgrade-token>` 与 `Capsule-Protocol: ?1`；服务端接受时返回 `101 Switching Protocols` 并携带 `Capsule-Protocol: ?1`。
- **错误诊断**：请求失败时，服务端可以通过 `Proxy-Status` 响应头 [RFC9209] 提供结构化错误原因（例如 `dns_error`、`connection_refused`、`destination_ip_prohibited`）。

## 4. HTTP 数据报与 Capsule 协议（RFC 9297）

### 4.1. HTTP/3 数据报线格式

每条 HTTP/3 数据报作为单个 QUIC DATAGRAM 帧的载荷发送：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                  Quarter Stream ID (varint)...                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                 HTTP Datagram Payload (变长)...               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Quarter Stream ID`（varint）**：等于所关联客户端发起双向 QUIC 流 ID 除以 4（该类流 ID 恒为 4 的倍数）。合法取值范围为 `0..=(2^60 - 1)`。若收到超过 `2^60 - 1` 的值或引用无效流类型，接收端必须将其视为 `H3_DATAGRAM_ERROR`（`0x33`）连接错误。
- **`HTTP Datagram Payload`（变长）**：具体格式由所协商的 `:protocol` 决定（见第 5.2 节与第 6.2 节）。

### 4.2. Capsule 通用线格式

在启用了 `Capsule-Protocol: ?1` 的 HTTP 请求流与响应流中，数据流由连续排列的 Capsule 组成：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                    Capsule Type (varint)...                   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Capsule Length (varint)...                  |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                Capsule Value (Capsule Length B)...            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Capsule Type`（varint）**：标识 Capsule 类型。
- **`Capsule Length`（varint）**：后续 `Capsule Value` 的字节长度。
- **`Capsule Value`（变长）**：长度为 `Capsule Length` 字节的载荷。

可扩展性与错误处理规则：

- **终端（Endpoints）**：收到未识别的 `Capsule Type` 时，必须完整跳过 `Capsule Length` 字节并静默忽略；
- **中间盒（Intermediaries）**：收到未识别的 `Capsule Type` 时，必须原样转发而不做修改；
- **截断或畸形**：若流在单个 Capsule 完整读取前结束，或载荷违背对应类型的格式约束，接收端必须中止该请求流。

### 4.3. Capsule 类型注册表

| 类型值 | 名称 | 定义规范 | 用途 |
| --- | --- | --- | --- |
| `0x00` | `DATAGRAM` | [RFC9297] | 在可靠 HTTP 流中承载 HTTP 数据报载荷 |
| `0x01` | `ADDRESS_ASSIGN` | [RFC9484] | 通告分配给对端的 IP 地址/前缀集合 |
| `0x02` | `ADDRESS_REQUEST` | [RFC9484] | 向对端请求分配 IP 地址/前缀 |
| `0x03` | `ROUTE_ADVERTISEMENT` | [RFC9484] | 向对端通告本端可路由的 IP 地址范围 |

### 4.4. `DATAGRAM` Capsule（`0x00`）

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   Type=0x00   |           Capsule Length (varint)...          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                 HTTP Datagram Payload (变长)...               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

`DATAGRAM` Capsule 的 `Capsule Value` 与 HTTP/3 数据报中的 `HTTP Datagram Payload` 完全一致（不含 `Quarter Stream ID`，因为其已绑定在当前 HTTP 请求流上），用于在 HTTP/2、HTTP/1.1 或 QUIC 数据报未启用时可靠中继数据报。

## 5. UDP 代理：`CONNECT-UDP`（RFC 9298）

### 5.1. URI 模板与请求格式

- **Upgrade Token**：`connect-udp`
- **默认知名 URI 模板**（Level 3 URI Template [RFC6570]）：

```text
https://<proxy>/.well-known/masque/udp/{target_host}/{target_port}/
```

- **`{target_host}`**：目标 IPv4 字面量、不含方括号且经百分号编码的 IPv6 字面量（例如 `2001%3Adb8%3A%3A1`）或域名；
- **`{target_port}`**：十进制目标 UDP 端口号（`1..=65535`）。

HTTP/3 请求与成功响应示例：

```http
:method: CONNECT
:protocol: connect-udp
:scheme: https
:authority: proxy.example.com
:path: /.well-known/masque/udp/192.0.2.1/443/
capsule-protocol: ?1
```

```http
:status: 200
capsule-protocol: ?1
```

### 5.2. UDP 数据报载荷格式

无论是承载于 HTTP/3 QUIC DATAGRAM 帧还是 `DATAGRAM` Capsule，`CONNECT-UDP` 的 `HTTP Datagram Payload` 均采用如下格式：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Context ID (varint)...                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                 UDP Proxying Payload (变长)...                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Context ID`（varint）**：`0`（`0x00`）表示原始 UDP 应用载荷（不含 IP/UDP 头部）。非零 `Context ID` 保留给协议扩展；接收端对未协商或未知的 `Context ID` 必须静默丢弃。
- **`UDP Proxying Payload`（变长）**：待转发或回传的原始 UDP 数据报应用载荷字节。

### 5.3. 会话生命周期与套接字映射

- 每条 `connect-udp` Extended CONNECT 流与单个 `(target_host, target_port)` 目标 1:1 绑定，代理服务端通常为该流创建对应的已连接出站 UDP 套接字。
- 当任一端关闭或重置该 HTTP 请求流时，代理服务端必须关闭对应的出站 UDP 套接字并停止转发与该 `Quarter Stream ID` 关联的全部数据报。
- *对比说明*：标准 [RFC9298] 采用单流单目标二元组绑定模型，不同于 [TUIC v5](tuic.md) 的单关联 Full Cone 多目标中继；若需在单条流上代理任意目标地址，需使用后续扩展（如 `CONNECT-UDP-Bind`）。

## 6. IP 代理：`CONNECT-IP`（RFC 9484）

### 6.1. URI 模板与隧道范围

- **Upgrade Token**：`connect-ip`
- **默认知名 URI 模板**（Level 3 URI Template [RFC6570]）：

```text
https://<proxy>/.well-known/masque/ip/{target}/{ipproto}/
```

- **`{target}`**：`*` 表示全流量隧道；也可限定为单个 IP、经百分号编码的 CIDR 前缀（例如 `192.0.2.0%2F24`）或域名；
- **`{ipproto}`**：`*` 表示任意 IP 协议，或十进制 IANA IP 协议号（`0..=255`）。

全隧道 HTTP/3 请求与成功响应示例：

```http
:method: CONNECT
:protocol: connect-ip
:scheme: https
:authority: proxy.example.com
:path: /.well-known/masque/ip/*/*/
capsule-protocol: ?1
```

```http
:status: 200
capsule-protocol: ?1
```

### 6.2. IP 数据报载荷格式

`CONNECT-IP` 的 `HTTP Datagram Payload` 格式如下：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Context ID (varint)...                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                      IP Packet (变长)...                      |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Context ID`（varint）**：`0`（`0x00`）表示未压缩的完整三层 IP 数据包。非零 `Context ID` 保留给扩展（如头部压缩），接收端对未知 `Context ID` 必须静默丢弃。
- **`IP Packet`（变长）**：从 IP 首部开始的完整 IPv4 或 IPv6 数据包。

### 6.3. 控制 Capsule 格式

#### 6.3.1. `ADDRESS_ASSIGN`（`0x01`）与 `ADDRESS_REQUEST`（`0x02`）

两类 Capsule 的载荷均由零个或多个结构相同的地址条目顺序拼接而成：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     Request ID (varint)...                    |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|  IP Version   |                                               |
+-+-+-+-+-+-+-+-+         IP Address (4B 或 16B)                +
|                                                               |
+               +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|               |  Prefix Len   |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Request ID`（varint）**：关联请求与分配结果的标识符；
- **`IP Version`（1B）**：仅允许 `4`（IPv4，4 字节地址，`Prefix Len` 范围 `0..=32`）或 `6`（IPv6，16 字节地址，`Prefix Len` 范围 `0..=128`）；
- **`IP Address`（4B / 16B）**：网络字节序 IP 地址，超出 `Prefix Len` 的主机位必须全部置零（否则视为畸形）；
- **`Prefix Len`（1B）**：无符号 8 位前缀长度。

语义规则：

- **`ADDRESS_REQUEST`（`0x02`）**：必须至少包含一条记录，且每条记录的 `Request ID` 必须非零；发送 `0.0.0.0/32` 或 `::/128` 表示向对端请求任意可用的 IPv4 或 IPv6 地址。
- **`ADDRESS_ASSIGN`（`0x01`）**：每次发送均完整替换对端当前已分配的地址前缀集合；`Request ID = 0` 表示主动分配（非响应特定请求）；针对某个非零 `Request ID` 返回 `0.0.0.0/32` 或 `::/128` 表示拒绝该请求。

#### 6.3.2. `ROUTE_ADVERTISEMENT`（`0x03`）

`ROUTE_ADVERTISEMENT` 载荷由零个或多个 `IP Address Range` 条目顺序拼接而成：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|  IP Version   |                                               |
+-+-+-+-+-+-+-+-+      Start IP Address (4B 或 16B)             +
|                                                               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                      End IP Address (4B 或 16B)               |
+               +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|               |  IP Protocol  |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`IP Version`（1B）**：`4`（4B 地址）或 `6`（16B 地址）；
- **`Start IP Address` / `End IP Address`（各 4B 或 16B）**：闭区间起止地址，必须满足 `Start IP Address <= End IP Address`；
- **`IP Protocol`（1B）**：`0` 表示匹配任意 IP 协议；非零值表示仅路由该 IANA 协议号（用于差错信令的 ICMP/ICMPv6 仍应允许通行）。

严格排序与不重叠约束（[RFC9484] 第 4 节）：同一 `ROUTE_ADVERTISEMENT` 中任意位于条目 B 之前的条目 A 必须满足：

1. `A.IP Version <= B.IP Version`；
2. 若 `A.IP Version == B.IP Version`，则 `A.IP Protocol <= B.IP Protocol`；
3. 若版本与协议号均相同，则必须满足 `A.End IP Address < B.Start IP Address`（严格递增且禁止重叠）。

违背上述排序、存在区间重叠或字段截断的 Capsule 必须视为畸形并终止隧道。每次 `ROUTE_ADVERTISEMENT` 完整替换先前通告的路由表；空载荷表示不通告任何路由。

### 6.4. IP 转发、MTU 与 ICMP 处理

- **最小链路 MTU**：`CONNECT-IP` 端点必须支持至少 **1280 字节** 的 IP 载荷 MTU（IPv6 最小 MTU）。
- **数据报超限处理**：当待发送 IP 包超出当前 QUIC 数据报可用空间（`max_datagram_payload - len(Quarter Stream ID) - len(Context ID)`）时，发送端应该丢弃该包并向源端生成 ICMPv4 Type 3 Code 4（需要分片）或 ICMPv6 Type 2 Code 0（数据包过大）差错包并填入有效 MTU；若策略允许，也可回退至 `DATAGRAM` Capsule 发送。
- **TTL / Hop Limit 递减**：作为路由器转发包前必须递减 IPv4 TTL（并重算 IPv4 首部校验和）或 IPv6 Hop Limit；若递减前 `<= 1`，必须丢弃并回复 ICMP 超时差错。
- **源与目的地址校验**：
    - 源地址既不在对端已分配前缀内也不在对端通告路由内时，应该丢弃并回复 ICMP 源地址策略失败；
    - 目的地址不在本端通告路由内时，应该丢弃并回复 ICMP 目的不可达（无路由）；
    - 禁止转发链路本地单播/多播及接口本地多播地址。

## 7. 代理生态互操作说明

标准 IETF MASQUE 实现（如通用 `CONNECT-IP` 代理端点）严格遵循 [RFC9297] 与 [RFC9484]，但在现实代理生态中，**Cloudflare WARP / Consumer MASQUE** 服务端存在若干已知非标准差异，兼容客户端实现需要显式区分：

- **非标准 `:protocol` 令牌与 URI**：使用 `:protocol: cf-connect-ip` 而非 `connect-ip`，并请求不含 URI 模板变量的固定连接 URI；
- **历史 SETTINGS 兼容**：客户端除标准 `SETTINGS_H3_DATAGRAM`（`0x33 = 1`）外，常同时发送早期草案设置 `SETTINGS_H3_DATAGRAM_00`（`0x276 = 1`），且服务端可能省略通告 `SETTINGS_ENABLE_CONNECT_PROTOCOL`（`0x08`）；
- **认证与证书校验方式**：依赖双向 TLS（mTLS）客户端证书认证与服务端 ECDSA 公钥固定（Public Key Pinning），而非 HTTP `Proxy-Authorization` 标头。

实现者应该将此类兼容性处理限定在显式配置的兼容模式中，禁止全局放宽标准 [RFC9297] / [RFC9484] 校验规则。

## 8. 安全考量

- **传输安全与认证**：隧道机密性与完整性完全依赖底层 TLS 1.3 / QUIC。客户端必须启用严格的证书链校验或显式公钥固定，防止中间人窃取 `Proxy-Authorization` 或劫持隧道。
- **抗主动探测与伪装**：在抗审查部署中，服务端面对未携带有效凭据的普通 HTTP 请求或未授权 Extended CONNECT 请求，应该表现得与标准 HTTPS/HTTP/3 Web 服务器一致（例如返回伪装站点内容或 `404 Not Found`），不建议直接向未认证探测返回 `407 Proxy Authentication Required` 以免暴露代理身份。
- **SSRF 与路由隔离**：服务端必须结合 ACL 与路由策略限制可访问的目标主机、端口及 IP 网段（拦截环回地址、链路本地地址与未授权私网网段），并在 `CONNECT-IP` 中严格执行源地址过滤以防 IP 欺骗。
- **DoS 与资源耗尽缓解**：实现必须在分配缓冲区之前对 `Capsule Length` 施加明确上限，限制单连接并发隧道数与 IP 地址池租约数量，并对 UDP 转发与 ICMP 差错合成实施速率限制以防放大攻击。

## 9. 参考资料

### 9.1. 规范性引用

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC6570]** Gregorio, J., Fielding, R., Hadley, M., Nottingham, M., and D. Orchard, "URI Template", RFC 6570, March 2012.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- **[RFC8441]** McManus, P., "Bootstrapping WebSockets with HTTP/2", RFC 8441, September 2018.
- **[RFC8941]** Nottingham, M., and P-H. Kamp, "Structured Field Values for HTTP", RFC 8941, February 2021.
- **[RFC9000]** Iyengar, J., Ed., and M. Thomson, Ed., "QUIC: A UDP-Based Multiplexed and Secure Transport", RFC 9000, May 2021.
- **[RFC9110]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP Semantics", STD 97, RFC 9110, June 2022.
- **[RFC9113]** Thomson, M., Ed., and C. Benfield, Ed., "HTTP/2", RFC 9113, June 2022.
- **[RFC9114]** Bishop, M., Ed., "HTTP/3", RFC 9114, June 2022.
- **[RFC9220]** Hamilton, R., "Bootstrapping WebSockets with HTTP/3", RFC 9220, June 2022.
- **[RFC9221]** Pauly, T., Kinnear, E., and D. Schinazi, "An Unreliable Datagram Extension to QUIC", RFC 9221, March 2022.
- **[RFC9297]** Schinazi, D., and L. Pardue, "HTTP Datagrams and the Capsule Protocol", RFC 9297, August 2022.
- **[RFC9298]** Schinazi, D., "Proxying UDP in HTTP", RFC 9298, August 2022.
- **[RFC9484]** Pauly, T., Ed., Schinazi, D., Chernyakhovsky, A., Kühlewind, M., and M. Westerlund, "Proxying IP in HTTP", RFC 9484, October 2023.

### 9.2. 资料性引用

- **[RFC9112]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP/1.1", STD 99, RFC 9112, June 2022.
- **[RFC9209]** Nottingham, M., and P. Sikora, "The Proxy-Status HTTP Response Header Field", RFC 9209, June 2022.

## 附录 A. 线格式编码示例

### A.1. HTTP/3 `CONNECT-UDP` 数据报

```text
QUIC Stream ID:    4 (客户端发起双向流)
Quarter Stream ID: 1 (4 / 4 -> varint 0x01)
Context ID:        0 (原始 UDP 载荷 -> varint 0x00)
UDP Payload:       de ad be ef (4 字节)

Hex 编码（共 6 字节）：
01 00 de ad be ef
```

### A.2. `DATAGRAM` Capsule（`0x00`）

```text
Capsule Type:   0x00 (DATAGRAM -> varint 0x00)
Capsule Length: 5    (Context ID 1B + Payload 4B -> varint 0x05)
Context ID:     0    (varint 0x00)
UDP Payload:    de ad be ef

Hex 编码（共 7 字节）：
00 05 00 de ad be ef
```

### A.3. `ADDRESS_REQUEST` Capsule（`0x02`）

```text
Capsule Type:   0x02 (ADDRESS_REQUEST -> varint 0x02)
Capsule Length: 26   (7B + 19B -> varint 0x1a)
Entry 1:        Request ID=1, IPv4, 0.0.0.0/32 (01 04 00 00 00 00 20)
Entry 2:        Request ID=2, IPv6, ::/128     (02 06 00..00 80)

Hex 编码（共 28 字节）：
02 1a 01 04 00 00 00 00 20 02 06 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 80
```

### A.4. `ROUTE_ADVERTISEMENT` Capsule（`0x03`）

```text
Capsule Type:   0x03 (ROUTE_ADVERTISEMENT -> varint 0x03)
Capsule Length: 10   (1B + 4B + 4B + 1B -> varint 0x0a)
Entry 1:        IPv4, 0.0.0.0 - 255.255.255.255, IP Protocol=0 (任意)

Hex 编码（共 12 字节）：
03 0a 04 00 00 00 00 ff ff ff ff 00
```

## 附录 B. 实现检查表

实现者应该核对以下各项是否符合规范：

- [ ] 正确协商 `SETTINGS_ENABLE_CONNECT_PROTOCOL`（`0x08`）与 `SETTINGS_H3_DATAGRAM`（`0x33`），并对非法 `SETTINGS_H3_DATAGRAM` 值触发 `H3_SETTINGS_ERROR`（`0x0109`）
- [ ] 在双方均启用 `SETTINGS_H3_DATAGRAM = 1` 且 QUIC 通告 `max_datagram_frame_size > 0` 前不发送 HTTP/3 数据报
- [ ] Extended CONNECT 请求与成功响应均携带 `Capsule-Protocol: ?1`
- [ ] 正确编解码 `Quarter Stream ID`（`stream_id / 4`），拒绝超过 `2^60 - 1` 或非法流引用并上报 `H3_DATAGRAM_ERROR`（`0x33`）
- [ ] 正确解析 `Capsule` TLV，终端静默跳过未知类型，中间盒原样转发，并对 `Capsule Length` 施加内存上限
- [ ] 支持 HTTP/2、HTTP/1.1 及无数据报连接下的 `DATAGRAM` Capsule（`0x00`）可靠回退
- [ ] 正确解析 `CONNECT-UDP` URI 模板并按流 1:1 管理出站 UDP 套接字生命周期
- [ ] 在 `CONNECT-UDP` 与 `CONNECT-IP` 中静默丢弃未知非零 `Context ID`
- [ ] 在 `CONNECT-IP` 中校验 `ADDRESS_ASSIGN`/`ADDRESS_REQUEST` 前缀主机位清零与 `Request ID` 语义
- [ ] 在 `CONNECT-IP` 中严格校验 `ROUTE_ADVERTISEMENT` 按 `(IP Version, IP Protocol, Start IP)` 升序且无重叠
- [ ] 保证最小链路 MTU 1280，并正确执行 TTL/Hop Limit 递减、源/目的路由校验与 ICMP 差错生成
- [ ] 实施目标 ACL/SSRF 防护、认证凭据保护与抗主动探测响应，并将 `cf-connect-ip` 等生态差异隔离在显式兼容选项内
