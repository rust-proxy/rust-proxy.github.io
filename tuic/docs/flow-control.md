# QUIC 流控

TUIC v2.5.0 的每条 QUIC 连接默认有 20 MiB 发送额度。接收端默认允许每条可靠流接收 8 MiB，所有流合计共享 20 MiB 的连接接收窗口。原生 DATAGRAM 不占用可靠流的发送额度。

## 按传输方向检查窗口

| 可靠流的传输方向 | 发送端的 `send_window` | 接收端的 `receive_window` |
| --- | --- | --- |
| 下载 | [服务端](server.md#quic-backends) | [客户端](client.md#quic-backends) |
| 上传 | [客户端](client.md#quic-backends) | [服务端](server.md#quic-backends) |

单条流要同时遵守单流和连接接收窗口。多条流并发时，即使每条流都还有可用窗口，也可能耗尽连接的共享额度。

## 配置收发窗口

从 v2.4.0 起，客户端和服务端都可以在各自的 `[backend]` 中设置窗口。以下为默认值，单位是字节。已有 `[backend]` 段时，将两行设置加入该段即可。

```toml
[backend]
send_window = 20971520
receive_window = 8388608
```

## Quinn 与 Quiche 的差异

| 字段 | Quinn | Quiche |
| --- | --- | --- |
| `send_window`（默认 20 MiB） | 每条连接的所有可靠流共享额度，计入排队和在途的流数据，原生 DATAGRAM 不占用额度 | 与 Quinn 相同 |
| `receive_window` 为 8 MiB（默认值，含显式填写） | 客户端和服务端均固定为单流 8 MiB、连接 20 MiB | 两端均为单流 8 MiB、连接 20 MiB，初始值与最大值相同 |
| `receive_window` 为其他值 | 仅设置单流窗口，连接窗口沿用 Quinn 默认值 | 同时设置流和连接的初始窗口，保留后端自动调节 |

将 `send_window` 设为 `0` 会阻塞流数据，无法正常传输。

## 配置优先级与旧版兼容

两项设置独立生效。`[backend]` 中明确填写的值优先，省略的字段沿用旧配置。共享的 `receive_window` 最大为 `4294967295`。需要为两个后端设置不同的值，或需要更大的 Quiche 接收窗口时，请删除相应的共享字段，改在 `[backend.quinn]` 或 `[backend.quiche]` 中单独设置。

如果仍在使用 2.3.x，请将编辑器导出的两个窗口字段移到所用后端的子表中。旧版 Quiche 不执行连接级发送窗口限制。

## 调整后如何验证

先记录默认配置下单流和多流并发时的吞吐量，再按传输方向一次只改一个字段，在相同网络条件下复测。修改接收窗口也会改变后端的连接窗口策略，增大数值未必能提高吞吐量。若表现变差，先恢复默认值，再检查[拥塞控制](server.md#congestion-control)。
