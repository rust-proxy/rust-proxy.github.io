# 协议规范

本节收录 Wind 工作区涉及或参考的代理协议规范。中英文版本保持章节编号与规范性要求同步，供协议实现与互操作性测试参考。

| 协议 | 说明 |
| --- | --- |
| **[TUIC v5](tuic.md)** | 基于 QUIC 与 TLS 1.3 的命令驱动 TCP/UDP 多路复用代理协议（`0x05`），对应 `wind-tuic`。 |
| **[AnyTLS v2](anytls.md)** | 运行在标准 TLS 连接之上的多路复用代理协议，支持动态填充方案与主动探测回退。 |
| **[NaïveProxy](naive.md)** | 基于标准 HTTP/2 与 HTTP/3 的抗审查代理协议，复用浏览器网络栈行为，对应 `wind-naive`。 |
| **[Hysteria 2](hysteria2.md)** | 基于 QUIC、HTTP/3 伪装认证与拥塞控制速率信令的高速 TCP/UDP 代理协议。 |
| **[MASQUE](masque.md)** | IETF 基于 HTTP 数据报与 Capsule 的代理隧道协议族（`CONNECT-UDP`、`CONNECT-IP`）及生态互操作差异。 |
| **[HTTP 代理](http.md)** | 基于 HTTP/1.1、HTTP/2 与 HTTP/3 的正向代理转发及 `CONNECT` TCP 隧道规范，对应 `wind-socks` 入站。 |
| **[SOCKS](socks.md)** | SOCKS4、SOCKS4a 与 SOCKS5（含 `UDP ASSOCIATE`）线路格式与状态机规范，对应 `wind-socks`。 |

相关内部设计文档与规范模板见 [设计规范](../design/index.md)。
