# HTTP 代理协议规范

- **文档标识**：HTTP/HTTPS Proxy Protocol Specification (RFC 9110 / RFC 9112 / RFC 9113 / RFC 9114)
- **类别**：Informational
- **英文版本**：[English](/wind/en/protocols/http/)

## 备忘录状态

本文档整理基于 HTTP/1.1 [RFC9112]、HTTP/2 [RFC9113] 与 HTTP/3 [RFC9114] 的 HTTP/HTTPS 正向代理转发与 `CONNECT` TCP 隧道规范，并记录 Wind 工作区 `wind-socks` crate 中 HTTP/1.1 代理入站（`http` / `mixed`）的实际实现约束。权威互联网标准以所引用的 IETF RFC 原文为准。

## 摘要

HTTP 代理提供两种核心代理模式：面向明文 HTTP 请求的正向代理转发（Forward Proxying），以及面向任意 TCP 流量的 `CONNECT` 隧道（Tunneling）。当客户端与代理之间的传输受 TLS 或 QUIC 保护时，即构成 HTTPS 代理，并可在 HTTP/2 或 HTTP/3 上对多个并发隧道与请求进行单连接多路复用。本文档定义其传输分层、身份认证、URI 转换、逐跳标头处理、`CONNECT` 生命周期、错误处理与安全考量。

## 1. 引言

### 1.1. 设计目标与代理模式

标准 HTTP 代理在单个协议框架下支持两类互为补充的流量转发模式：

- **明文 HTTP 正向转发（Forward Proxying）**：代理作为应用层中介解析客户端发出的明文 `http://` 请求，校验并重写请求目标与逐跳标头后转发至源站，再将源站响应传回客户端。
- **`CONNECT` TCP 隧道（Tunneling）**：代理依据客户端提供的 `host:port` 建立到目标主机的原始 TCP 连接，并在握手成功后将双方连接切换为不透明的双向字节流中继（典型承载端到端加密的 HTTPS/TLS、SSH 或其他 TCP 协议）。

### 1.2. 协议分层与传输变体

```text
+-------------------------------------------------------------------+
|                   内层应用流量（HTTP / TLS / TCP）                |
+-------------------------------------------------------------------+
|          明文 HTTP 正向转发  /  HTTP CONNECT TCP 隧道             |
+-----------------------+-----------------------+-------------------+
|   HTTP/1.1 (RFC 9112) |    HTTP/2 (RFC 9113)  |  HTTP/3 (RFC 9114)|
+-----------------------+-----------------------+-------------------+
|     TCP  或  TLS/TCP  |        TLS/TCP        |   QUIC (TLS 1.3)  |
+-----------------------+-----------------------+-------------------+
```

- **明文 HTTP 代理**：客户端通过未加密 TCP 连接至 HTTP/1.1 代理，仅适用于受信任本地或内网环境。
- **HTTPS 代理**：客户端与代理间使用 TLS（ALPN `http/1.1` / `h2`）或 QUIC（ALPN `h3`）加密，保护代理认证凭据与目标主机信息免遭被动窃听。
- **相关扩展规范**：在标准 HTTP/2、HTTP/3 `CONNECT` 之上叠加头部与初期负载填充及反探测伪装的协议见 [NaïveProxy](naive.md)；通过 Extended CONNECT、HTTP 数据报与 Capsule 协议将代理扩展至 UDP 与三层 IP 隧道的标准族见 [MASQUE](masque.md)。

## 2. 约定与术语

### 2.1. 要求级别用语

本文档中的中文规范词“必须”、“禁止”、“要求”、“应该”、“不应该”、“建议”、“不建议”、“可以”和“可选”按 BCP 14 [RFC2119] [RFC8174] 分别对应英文大写关键字 `MUST`、`MUST NOT`、`REQUIRED`、`SHOULD`、`SHOULD NOT`、`RECOMMENDED`、`NOT RECOMMENDED`、`MAY` 和 `OPTIONAL`。

### 2.2. 术语

- **客户端（Client / User Agent）**：向 HTTP 代理发起转发请求或 `CONNECT` 隧道请求的端点。
- **代理服务端（Proxy）**：接受代理请求、执行认证与访问控制并将流量转发到目标的中间件。
- **源站 / 目标（Origin Server / Target）**：被代理请求的最终目的服务器与端口。
- **`absolute-form`**：包含完整方案与主机信息的请求目标形式（如 `http://example.com:8080/path?q=1`），用于 HTTP/1.1 正向代理请求。
- **`origin-form`**：仅包含路径与查询串的请求目标形式（如 `/path?q=1`），用于代理向源站直接发起的 HTTP/1.1 请求。
- **`authority-form`**：仅包含 `host:port` 的请求目标形式（如 `example.com:443` 或 `[2001:db8::1]:443`），专用于 `CONNECT` 请求。
- **逐跳标头（Hop-by-Hop Header）**：仅对单段传输连接生效、代理转发时必须移除的标头。
- **端到端标头（End-to-End Header）**：需完整透传给最终接收方的标头。

## 3. 传输层与协议版本

### 3.1. HTTP/1.1 代理（RFC 9112）

- 可运行于明文 TCP 或 TLS（ALPN `http/1.1`）之上。
- 对于明文正向代理请求，客户端与代理之间可以复用持久化连接（Keep-Alive）串行或管线化处理多个请求。
- 对于 `CONNECT` 请求，一旦代理返回 `2xx` 成功响应，该 TCP 连接立即从 HTTP/1.1 消息解析切换为原始双向字节流，直至隧道关闭，不可再复用承载后续 HTTP 请求。
- *混合端口分流*：在 Wind 的 `mixed` 入站中，同一 TCP 监听端口依据首字节自动识别协议——`0x04` 交由 SOCKS4/4a、`0x05` 交由 SOCKS5、其余字节交由 HTTP/1.1 代理处理。

### 3.2. HTTP/2 与 HTTP/3 代理（RFC 9113 / RFC 9114）

- 运行于 TLS（ALPN `h2`）或 QUIC（ALPN `h3`）之上，支持在单条传输连接上并发多路复用多个独立 `CONNECT` 隧道流与普通正向代理请求流。
- 每条成功的 `CONNECT` 流表现为独立的全双工字节流，通过 `DATA` 帧承载双向原始载荷，支持独立流控、半关闭（`END_STREAM` / QUIC `FIN`）与异常重置（HTTP/2 `RST_STREAM`、HTTP/3 `RESET_STREAM` / `STOP_SENDING`）。

## 4. 代理身份验证

### 4.1. 质询与凭据格式（RFC 7617 / RFC 9110）

当代理配置了身份验证而客户端未提供有效凭据时，代理必须返回 `407 Proxy Authentication Required` 并携带 `Proxy-Authenticate` 质询头（在需要抗主动探测的部署中见第 8 节）：

```http
HTTP/1.1 407 Proxy Authentication Required
Proxy-Authenticate: Basic realm="Wind"
Content-Length: 0
```

客户端随后在请求中通过 `Proxy-Authorization` 携带 HTTP Basic 凭据：

```http
Proxy-Authorization: Basic dXNlcjpwYXNz
```

解码与校验规则：

- 认证方案名（`Basic`）必须按 ASCII 大小写不敏感匹配；
- 凭据值按标准 Base64 解码为 UTF-8 字符串，并按**首个冒号（`:`）**拆分为 `username` 与 `password`（允许密码本身包含 `:`）；
- 解码失败、缺少冒号或凭据不匹配时必须视为认证失败。

### 4.2. 凭据隔离要求

`Proxy-Authorization` 与 `Proxy-Authenticate` 属于客户端与代理之间的逐跳认证头：

- 在明文 HTTP 正向转发模式中，代理必须先剥离 `Proxy-Authorization` 再向上游源站发送请求，禁止将代理凭据泄露给源站；
- 响应方向同理必须剥离代理侧无需透传的 `Proxy-Authenticate` 逐跳头。

## 5. 明文 HTTP 请求转发

### 5.1. 请求目标格式与转换

在 HTTP/1.1 下，客户端向正向代理发出的非 `CONNECT` 请求必须使用 `absolute-form`（在 HTTP/2 与 HTTP/3 中则通过 `:scheme`、`:authority` 与 `:path` 伪标头表达）：

- **方案校验**：仅允许代理支持的明文方案（通常为 `http`）；收到不支持的方案时代理应该返回 `400 Bad Request` 或 `501 Not Implemented`。
- **Authority 校验**：禁止接受 authority 中包含 `userinfo`（即 `@` 字符，如 `http://user@host/`），以防地址混淆或凭据走私；非法目标必须返回 `400 Bad Request`。
- **端口默认值**：明文 `http://` 省略端口时默认使用端口 `80`；IPv6 字面量在 authority 中必须使用方括号包裹（如 `[2001:db8::1]:8080`），解析为目标地址时去除方括号。
- **目标重写**：转发给源站前，代理必须将 HTTP/1.1 请求行中的 `absolute-form` 重写为 `origin-form`（提取路径与查询串，为空时默认为 `/`），并确保请求头中的 `Host` 与目标 authority 一致。

### 5.2. 逐跳标头清理

在请求与响应两个方向转发前，代理必须移除所有逐跳标头：

1. 解析 `Connection` 标头（以及历史客户端可能发送的 `Proxy-Connection` 标头）中以逗号分隔列出的所有标头名称，并将其全部移除；
2. 固定移除以下标准与常见逐跳标头：
    - `Connection`
    - `Proxy-Connection`
    - `Keep-Alive`
    - `Proxy-Authorization`
    - `Proxy-Authenticate`
    - `TE`
    - `Trailer`
    - `Transfer-Encoding`
    - `Upgrade`

代理在客户端侧与源站侧分别独立维护 HTTP 消息成帧（例如 `Content-Length` 与 `chunked` 传输编码），不得将一侧的逐跳传输编码状态未经解析地直接拼接至另一侧。

## 6. TCP 隧道：`CONNECT` 方法

### 6.1. HTTP/1.1 `CONNECT` 请求与响应

HTTP/1.1 下，`CONNECT` 请求目标必须使用 `authority-form`（显式 `host:port`，禁止包含 scheme、path、query 或 `userinfo`）：

```http
CONNECT target.example.com:443 HTTP/1.1
Host: target.example.com:443
```

隧道建立成功时，代理返回 `2xx` 响应（通常为 `200 Connection Established` 或 `200 OK`）：

```http
HTTP/1.1 200 Connection Established

```

规范约束（[RFC9110] 第 9.3.6 节、[RFC9112]）：

- 任何针对 `CONNECT` 的 `2xx` 响应都禁止携带 `Content-Length` 或 `Transfer-Encoding` 标头；若客户端收到此类标头，必须忽略之；
- 响应头结束空行（`\r\n\r\n`）之后的第一个字节起即属于透明中继的原始 TCP 字节流。

### 6.2. HTTP/2 与 HTTP/3 `CONNECT` 请求与响应

在 HTTP/2 [RFC9113] 与 HTTP/3 [RFC9114] 中，传统 TCP `CONNECT` 请求必须满足以下伪标头约束：

- 必须包含 `:method: CONNECT` 与 `:authority: <host>:<port>`；
- **必须省略** `:scheme` 与 `:path` 伪标头（这与 [MASQUE](masque.md) 中携带 `:protocol`、`:scheme`、`:path` 的 Extended CONNECT 严格区分）。

示例请求与响应：

```http
:method: CONNECT
:authority: target.example.com:443
```

```http
:status: 200
```

响应头发送后，双方通过该流上的 `DATA` 帧双向中继原始 TCP 载荷。

### 6.3. 连接升级、半关闭与错误处理

- **建连时机**：
    - 标准代理可以在返回 `200` 之前先完成目标域名解析与上游 TCP 握手，从而在失败时向客户端返回精确的 `502` / `504` 状态码；
    - 也可在校验完认证与目标格式后立即返回 `200` 并升级连接（快速打开 / 延迟派发），若后续上游建连失败则立即关闭或重置隧道。
- **半关闭传播**：在 HTTP/2 与 HTTP/3 隧道中，任一端在流上收到 `END_STREAM`（或 QUIC `FIN`）时，应该向对应的目标 TCP 连接执行写方向半关闭，同时保持反方向数据继续传输直至对端关闭。
- **常见响应状态码**：

| 状态码 | 典型触发场景 |
| --- | --- |
| `200` | `CONNECT` 隧道建立成功，或明文转发请求成功 |
| `400 Bad Request` | 目标 URI 语法非法、`CONNECT` 缺少端口、携带不允许的 scheme/path/`userinfo` |
| `403 Forbidden` | 目标主机、IP 网段或端口被代理策略/ACL 拒绝 |
| `407 Proxy Authentication Required` | 缺少 `Proxy-Authorization` 或凭据校验失败 |
| `502 Bad Gateway` | 目标域名解析失败、上游连接被拒或上游返回非法 HTTP 响应 |
| `504 Gateway Timeout` | 上游建连或响应超时 |

服务端可选附加 `Proxy-Status` 响应头 [RFC9209]（例如 `dns_error`、`connection_refused`、`destination_ip_prohibited`）向客户端提供结构化排障信息。

## 7. Wind 实现对照

Wind 工作区中的 HTTP 代理能力分布如下：

- **HTTP/1.1 代理入站（`wind-socks`，`crates/wind-socks/src/http.rs`）**：
    - 基于 `hyper` HTTP/1.1 服务端实现，通过 `http` 与 `mixed` 入站对外提供服务，单连接 HTTP/1.1 头部缓冲上限为 `32 KiB`（`max_buf_size`）。
    - 启用密码认证时与 SOCKS5 共用同一组凭据，认证失败返回 `407 Proxy Authentication Required` 与 `Proxy-Authenticate: Basic realm="Wind"`。
    - `CONNECT` 请求严格要求无 scheme、无 path/query、无 `@` userinfo 且显式提供端口，校验通过后返回 `200 OK` 并升级连接交由路由与出站派发 TCP 中继。
    - 明文转发仅接受 `http://` 方案且拒绝 `@` userinfo，未指定端口时默认 `80`；转发前将 URI 重写为 `origin-form`、剥离全部逐跳标头并设置 `Host` 与上游 `Connection: close`，请求失败时返回 `502 Bad Gateway`。
- **HTTP/2 与 HTTP/3 `CONNECT` 出站（`wind-naive`）**：通过 Cronet 网络栈提供加密的 HTTP/2 与 HTTP/3 `CONNECT` 隧道出站，详见 [NaïveProxy 协议规范](naive.md)。

## 8. 安全考量

- **明文代理凭据暴露**：HTTP Basic 仅执行 Base64 编码而非加密；通过未加密 HTTP 代理传输凭据或明文 `http://` 内容极易在不可信网络中被窃听或篡改。跨公网部署必须使用 HTTPS 代理（TLS / QUIC）并严格校验服务端证书。
- **SSRF 与目标端口滥用**：代理必须通过 ACL 限制 `CONNECT` 与明文转发的可达地址与端口（例如拦截环回地址、链路本地地址、云元数据地址与未授权内网端口），防止成为开放中继或 SSRF 跳板。
- **HTTP 请求走私防护**：在明文转发模式中必须严格解析并规范化 `Content-Length`、`Transfer-Encoding` 与 `Host`，彻底剥离 `Connection` 声明的逐跳头，避免前后端代理对消息边界理解不一致导致请求走私。
- **抗主动探测**：常规本地/企业代理按规范返回 `407 Proxy Authentication Required`；面向抗审查公网场景的 HTTPS 代理不应向未认证探测返回 `407`，而应伪装为普通 Web 服务器（参见 [NaïveProxy](naive.md) 与 [MASQUE](masque.md)）。

## 9. 参考资料

### 9.1. 规范性引用

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC7617]** Reschke, J., "The 'Basic' HTTP Authentication Scheme", RFC 7617, September 2015.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- **[RFC9110]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP Semantics", STD 97, RFC 9110, June 2022.
- **[RFC9112]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP/1.1", STD 99, RFC 9112, June 2022.
- **[RFC9113]** Thomson, M., Ed., and C. Benfield, Ed., "HTTP/2", RFC 9113, June 2022.
- **[RFC9114]** Bishop, M., Ed., "HTTP/3", RFC 9114, June 2022.

### 9.2. 资料性引用

- **[RFC9209]** Nottingham, M., and P. Sikora, "The Proxy-Status HTTP Response Header Field", RFC 9209, June 2022.
- **[RFC9297]** Schinazi, D., and L. Pardue, "HTTP Datagrams and the Capsule Protocol", RFC 9297, August 2022.
- **[RFC9298]** Schinazi, D., "Proxying UDP in HTTP", RFC 9298, August 2022.
- **[RFC9484]** Pauly, T., Ed., Schinazi, D., Chernyakhovsky, A., Kühlewind, M., and M. Westerlund, "Proxying IP in HTTP", RFC 9484, October 2023.

## 附录 A. 报文交互示例

### A.1. HTTP/1.1 Basic 认证与 `CONNECT` 隧道

```http
# 1. 客户端未带凭据发起 CONNECT
CONNECT target.example.com:443 HTTP/1.1
Host: target.example.com:443

# 2. 代理返回 407 质询
HTTP/1.1 407 Proxy Authentication Required
Proxy-Authenticate: Basic realm="Wind"
Content-Length: 0

# 3. 客户端附带 Basic 凭据重试
CONNECT target.example.com:443 HTTP/1.1
Host: target.example.com:443
Proxy-Authorization: Basic dXNlcjpwYXNz

# 4. 代理返回 200，空行后直接进入双向原始字节流
HTTP/1.1 200 Connection Established

```

### A.2. HTTP/1.1 明文转发目标重写

客户端发往代理：

```http
GET http://example.com/status?v=1 HTTP/1.1
Host: example.com
Proxy-Authorization: Basic dXNlcjpwYXNz
Proxy-Connection: keep-alive
User-Agent: curl/8.0
```

代理重写并剥离逐跳头后发往源站（`example.com:80`）：

```http
GET /status?v=1 HTTP/1.1
Host: example.com
Connection: close
User-Agent: curl/8.0
```

### A.3. HTTP/2 与 HTTP/3 `CONNECT` 流交互

```http
# 客户端在新建双向流上发送 HEADERS 帧（不含 :scheme 与 :path）
:method: CONNECT
:authority: [2001:db8::1]:443
proxy-authorization: Basic dXNlcjpwYXNz

# 代理在同一流上回复 HEADERS 帧
:status: 200

# 此后双方在同流上通过 DATA 帧中继原始字节流，直至 END_STREAM / FIN
```

## 附录 B. 实现检查表

实现者应该核对以下各项是否符合规范：

- [ ] HTTP/1.1 明文转发正确验证 `absolute-form` 与 `http` 方案，并在未指定端口时默认使用 `80`
- [ ] 拒绝 authority 中包含 `@`（`userinfo`）的代理请求，返回 `400 Bad Request`
- [ ] `CONNECT` 严格验证 `authority-form`（显式端口，无 scheme/path/query），并正确处理方括号包裹的 IPv6 地址
- [ ] HTTP/1.1 `CONNECT` 的 `2xx` 响应不携带 `Content-Length` 与 `Transfer-Encoding`，且客户端收到时忽略之
- [ ] HTTP/2 与 HTTP/3 普通 `CONNECT` 仅发送 `:method: CONNECT` 与 `:authority`，不附加 `:scheme` 与 `:path`
- [ ] 转发请求与响应时剥离 `Connection`/`Proxy-Connection` 声明的全部标头及 9 个固定逐跳标头，绝不向源站泄露 `Proxy-Authorization`
- [ ] Basic 认证按大小写不敏感匹配方案名，按首个 `:` 拆分 UTF-8 凭据，未授权时返回 `407` 与 `Proxy-Authenticate`
- [ ] 正确处理 HTTP/2 与 HTTP/3 `CONNECT` 流的单向半关闭传播与流重置资源回收
- [ ] 对请求头大小施加明确上限（如 `32 KiB`）以防止内存耗尽
- [ ] 公网部署通过 TLS/QUIC 保护代理凭据，并配置目标 ACL/路由策略防 SSRF 与开放中继滥用
