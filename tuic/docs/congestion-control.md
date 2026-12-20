# 拥塞控制

TUIC v2.5.0 默认使用 Quinn 后端和 `bbr` 算法。拥塞控制由发送端执行，两端可以选择不同的算法。

| 要调整的方向 | 修改哪一端 |
| --- | --- |
| 下载 | [服务端](server.md#quic-backends)，它向客户端发送数据 |
| 上传 | [客户端](client.md#quic-backends)，它向服务端发送数据 |

## 配置示例

按发送端当前使用的后端选择一个片段。已有同名表时，只修改 `controller`。算法配置本身不会切换后端。

### Quinn

在高带宽、长时延链路上，可以对比默认的 `bbr` 和 v2.5.0 新增的 `bbr3-lfn`。后者在排队时延较低时提高对丢包的容忍度。

```toml
[backend.quinn.congestion_control]
controller = "bbr3-lfn"
```

### Quiche

Quiche 不支持 `bbr3-lfn`。选择该值时会记录警告并回退到 BBR。以下示例使用 Quiche 支持的 CUBIC。

```toml
[backend.quiche.congestion_control]
controller = "cubic"
```

## 后端与算法对照

[配置工作室](/config-studio/) 在切换后端时会保留所选的 `controller`。下表列出实际生效的算法。

| `controller` | Quinn | Quiche |
| --- | --- | --- |
| `bbr` | BBR | BBR（`bbr2_gcongestion`） |
| `bbr3`、`bbr3-lfn` | BBRv3、BBRv3 LFN | 记录警告并回退到 BBR |
| `vivace-loss`、`vivace-latency` | PCC Vivace 丢包模式、时延敏感模式 | 记录警告并回退到 BBR |
| `cubic` | CUBIC | CUBIC |
| `newreno` | New Reno | Reno |

## 初始拥塞窗口

只有服务端支持在上述拥塞控制表中设置 `initial_window`，单位为字节。它控制连接开始时允许在途的数据量。客户端配置中请省略此字段。

- **Quinn** 默认使用 1 MiB（`1048576` 字节）。两种 Vivace 模式均忽略此字段。
- **Quiche** 省略时使用后端默认值。显式设置时，后端将字节数除以最大发送 UDP 载荷的字节数，向下取整后限制在 1 至 20,000 个包之间。

## 如何比较效果

先用默认的 `bbr` 测量目标方向的吞吐量和传输期间的往返时延。保持后端、测试目标和窗口设置不变，只修改发送端的 `controller`。重新建立连接，检查日志中是否有算法回退警告，再重复相同的传输测试。

拥塞控制根据网络状况调节发送节奏。[QUIC 流控](flow-control.md)还会限制可靠流可发送的数据量。如果接收窗口或发送额度已经用尽，单独更换拥塞控制算法无法解除这一限制。
