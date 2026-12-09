# ECH 配置

ECH（Encrypted Client Hello）用于加密 TLS ClientHello 中的内部服务名，默认关闭。v2.2.0 的 Quiche 服务端可接受 Quinn 和 Quiche 客户端的 ECH 连接。Quinn 客户端构建时需要默认启用的 `aws-lc-rs` Cargo feature。Quinn 服务端不支持 `tls.ech`。

## 生成配置和密钥

使用带 `generate-ech` 命令的 BoringSSL `bssl` 工具生成文件，并将 `public.example` 替换为要公开发送的外层名称。

```console
bssl generate-ech -public-name public.example -config-id 1 -out-ech-config ech.config -out-ech-config-list ech.list -out-private-key ech.key
```

`ech.config` 是服务端的二进制 ECHConfig，`ech.key` 是对应的 32 字节原始 X25519 私钥。服务端须保护私钥，只需把二进制 ECHConfigList（`ech.list`）分发给客户端。

## 服务端

保留原有的 [TLS 证书配置](server.md#tls)，在已有 `[backend]` 中设置 `mode` 并加入 `[tls.ech]`。

```toml
[backend]
mode = "quiche"

[tls.ech]
config = "ech.config"
private_key = "ech.key"
```

相对路径以服务端 `data_dir` 为基准。服务端加载一组 ECH 配置和私钥，轮换时需重启，并同步向客户端分发对应的 `ech.list`。启用了 ECH 的服务端也接受普通 TLS 连接。

## 客户端

在已有 `[tls]` 中配置内部服务名与配置列表。客户端可以使用 Quinn 或 Quiche。

```toml
[tls]
sni = "private.example"
ech_config_list = "ech.list"
```

相对路径以客户端工作目录为基准。服务端证书须覆盖 `tls.sni` 指定的内部服务名，并受客户端信任。外层名称从 ECH 配置读取。`tls.ech_config_list` 与 `tls.disable_sni = true` 互斥。

启用后，客户端只在 ECH 成功协商后发送 TUIC 认证与代理流量。ECH 被拒绝或配置过期时，连接会失败，重连继续使用同一列表。客户端当前不从 DNS HTTPS 记录获取配置，也不会自动采用服务端返回的重试配置或降级到普通 TLS。
