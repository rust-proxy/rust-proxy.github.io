# NaïveProxy 协议规范

- **文档标识**：NaïveProxy Protocol Specification
- **类别**：Informational
- **英文版本**：[English](/wind/en/protocols/naive/)

## 备忘录状态

本文档整理 NaïveProxy 协议的线路格式与服务端/客户端行为，供兼容实现参考（Wind 工作区中的客户端出站实现位于 `wind-naive` crate）。本文档不是互联网标准。

## 摘要

NaïveProxy 是一种运行在标准 HTTP/2 与 HTTP/3 之上的抗审查代理协议。它复用主流浏览器的网络栈行为，对连接头与初期负载施加随机填充，并对未授权探测呈现普通 Web 服务器的响应特征，从而缓解被动流量分析与主动探测。

## 1. 引言

深度包检测（DPI）系统常通过 TLS 指纹、数据帧长度分布以及服务器对主动探测的响应来识别代理流量。NaïveProxy 严格遵循 HTTP/2 [RFC9113] 与 HTTP/3 [RFC9114] 规范，并辅以头部与初期负载填充来隐藏代理帧长特征。

本文档描述实现合规 NaïveProxy 客户端与服务端所需遵循的线路格式与核心行为。

## 2. 约定与术语

本文档中的中文规范词“必须”、“禁止”、“要求”、“应该”、“不应该”、“建议”、“不建议”、“可以”和“可选”按 BCP 14 [RFC2119] [RFC8174] 解释。

## 3. 传输协议

NaïveProxy 隧道必须运行在标准 HTTP/2（基于 TLS/TCP）[RFC9113] 或 HTTP/3（基于 QUIC/UDP）[RFC9114] 之上，并通过 HTTP `CONNECT` 方法 [RFC9110] 建立。

## 4. 连接建立与身份验证

客户端向代理服务器发送 HTTP `CONNECT` 请求以建立隧道。该请求必须包含携带 HTTP Basic 凭据的 `Proxy-Authorization` 头部：

```http
CONNECT target.example.com:443 HTTP/2
Host: target.example.com:443
Proxy-Authorization: Basic dXNlcjpwYXNz
Padding: !#$()+<>?@[]^`{}~~~~~~~~~~~~~~~~~~~
```

如果凭据有效，服务器必须建立到目标的连接并返回 `200 OK` 响应。

### 4.1. 快速打开行为（Fast Open）

为降低首包延迟，服务器应该实现快速打开：在完成客户端身份校验后，服务器可以在上游目标 TCP/UDP 连接完全建立之前，立即向客户端返回 HTTP `200 OK` 响应头。

## 5. 流量分析缓解与填充

标准 HTTP/2 与 HTTP/3 多路复用可能暴露初期交互帧长度，NaïveProxy 在 HTTP 头部与隧道初期负载两层引入填充机制。

### 5.1. 头部填充

客户端的 `CONNECT` 请求与服务端的 `200 OK` 响应都必须包含自定义 `Padding` 头部，用于随机化初始 `HEADERS` 帧长度以增加指纹识别难度。

`Padding` 值的总长度为 **30 至 61 字节**：

- 前 **16 个字符**必须从以下 16 个非霍夫曼编码 ASCII 字符集中随机选取：

```text
! # $ ( ) + < > ? @ [ ] ^ ` { }
```

- 剩余字节（直至所选随机总长度）必须全部使用波浪号（`~`）填充。

### 5.2. 负载填充

负载填充仅应用于新建隧道上每个方向的前 8 次读写操作（`FIRST_PADDINGS = 8`）。

在每个方向的前 8 个数据块中，数据必须按以下二进制帧封装：

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|         Orig_Size (2B)        |  Pad_Len (1B) |               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+               +
|                                                               |
+                   Original Data (Orig_Size B)                 +
|                                                               |
+               +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|               |              Zeros (Pad_Len B)                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Orig_Size`（2B）**：大端序无符号 16 位整数，表示原始有效载荷长度。
- **`Pad_Len`（1B）**：无符号 8 位整数（`0–255`），表示尾部填充字节数。
- **`Original Data`**：未经修改的原始载荷字节。
- **`Zeros`**：值为 `0x00` 的填充字节。

在某方向完成 8 帧的收发后，必须禁用该方向的填充编解码器，后续所有数据必须作为原始字节流直接传输以减少开销。

## 6. 主动探测抵抗与伪装

面对扮演客户端向疑似服务器发送未授权或畸形请求的主动探测器，NaïveProxy 服务端禁止暴露其代理身份。

当收到满足以下任一条件的请求时：

1. HTTP 方法不是 `CONNECT`（例如 `GET`、`POST`）；
2. 方法是 `CONNECT`，但缺少 `Proxy-Authorization` 头部或凭据无效。

服务端必须将请求转发给预配置的伪装上游（合法 Web 服务器）或直接返回无害静态网页。响应头、状态码与响应体必须严格匹配普通 Web 服务器的表现（例如合法路径返回 `200 OK`、不存在路径返回 `404 Not Found`、未授权 `CONNECT` 由上游返回 `405 Method Not Allowed`）。

## 7. 安全考量

- 机密性与完整性完全依赖底层 TLS 与 QUIC 实现；
- Basic 认证凭据在加密信道内传输，客户端应始终开启严格证书校验以防中间人窃取凭据；
- 服务端与客户端必须严格校验负载填充帧的长度与边界，防止越界读取或内存泄漏。

## 8. 错误处理

对于已通过身份认证的合法 `CONNECT` 请求，若上游目标连接出现故障，服务端必须返回恰当的 HTTP 状态码通知客户端，同时不向未授权观察者暴露代理特征：

- 目标主机名无法解析（DNS 失败）：服务端应该返回 `502 Bad Gateway`；
- 连接目标主机的 TCP/UDP 握手超时或被拒绝：服务端应该返回 `504 Gateway Timeout` 或 `502 Bad Gateway`；
- 发生协议冲突或上游提前重置连接：服务端应该返回 `502 Bad Gateway`；
- 客户端发送畸形负载填充帧：服务端必须立即终止该隧道（例如发送 HTTP/2 `RST_STREAM` 或 HTTP/3 `STOP_SENDING` / `RESET_STREAM`）并记录异常日志。

## 9. 参考资料

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- **[RFC9110]** Fielding, R., Ed., Nottingham, M., Ed., and J. Reschke, Ed., "HTTP Semantics", STD 97, RFC 9110, June 2022.
- **[RFC9113]** Thomson, M., Ed., and C. Benfield, Ed., "HTTP/2", RFC 9113, June 2022.
- **[RFC9114]** Bishop, M., Ed., "HTTP/3", RFC 9114, June 2022.
