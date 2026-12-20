# 安全设置

客户端和服务端都可以设置密钥交换偏好。服务端还可以限制代理允许访问的目标地址。

## 默认配置

```toml
[security]
prefer-post-quantum = true
# 以下两项仅服务端使用
drop_loopback = true
drop_private = true
```

三项默认均为 true。两端接受 `prefer_post_quantum` 别名。优先协商混合后量子密钥交换仍允许经典算法，实际结果取决于双方支持的组和后端的协商顺序。两个 drop 选项继续保护服务端的出站目标。

## 相关配置

- [后量子密钥交换](client.md#post-quantum)
- [服务端目标地址限制](server.md#destination-restrictions)
- [ECH 配置](ech.md)
- [兼容旧配置](experimental.md#兼容旧配置)
