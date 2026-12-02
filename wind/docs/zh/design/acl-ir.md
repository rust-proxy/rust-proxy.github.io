# Wind ACL 中间表示（`acl-ir`）

- **文档标识**：Wind ACL Intermediate Representation (`acl-ir`)
- **类别**：Informational
- **英文版本**：[English](/wind/en/design/acl-ir/)

## 备忘录状态

本文档定义 `wind-acl` 在 Wind 工作区中使用的 ACL 中间表示，不是互联网标准，也不定义线路协议。规范性实现以本工作区内的 `wind-acl`、`wind-rule`、`wind-geodata` 与 `wind-core` crate 为准。

## 摘要

`acl-ir` 是 `wind-acl` 内部的路由程序格式。它将 apernet（Hysteria 2）ACL、外部转换得到的 `wind_rule::Rule`（例如 `tuic-server` 的 legacy ACL 方言）以及 Clash/Mihomo 规则行统一降低为同一个 `Ruleset`，在完整保留 first-match-wins 路由语义与默认出站兜底的前提下，通过经 Verus 形式化证明保序的优化器将可合并叶子折叠为集合与端口 verdict map。

## 1. 引言

ACL 路由器回答一个核心问题：给定一次连接请求上下文，应当由哪个出站处理，还是应当拒绝？早期实现依赖扁平的 `Vec<wind_rule::Rule>` 顺序扫描，模型简单但难以优化，也没有为多种表层方言提供统一的结构化编译目标。

`acl-ir` 旨在提供这个结构化目标：

- 对既有规则精确保持 first-match-wins 路由语义；
- 暴露足够的强类型结构，使优化器能够在形式化保序约束下构造集合（`NamedSet`）与裁决表（`VerdictMap`）；
- 为多链控制流、语句副作用与更多表层方言预留扩展点，而不强迫 v1 一次实现全部能力。

IR 在形态上借鉴了 nftables 的集合、映射、有序链、语句与 verdict 概念，但它运行于 Wind 进程内部，直接消费 `wind_rule::MatchContext`，并保留域名、入站元数据、GeoIP/GeoSite 等七层代理路由语义。

## 2. 约定与术语

本文档中的中文规范词“必须”、“禁止”、“要求”、“应该”、“不应该”、“建议”、“可以”和“可选”按 BCP 14 [RFC2119] [RFC8174] 解释。

- **Match（匹配）**：针对 `MatchContext` 求值的布尔表达式。
- **Predicate（谓词）**：作为不透明匹配器嵌入 IR 的 `Arc<wind_rule::Rule>`。
- **Statement（语句）**：与命中规则关联的非终结动作。
- **Verdict（裁决）**：路由或控制流决策（`Forward`、`Reject`、`Drop`、`Return`、`Jump`、`Goto` 或 `Map`）。
- **Rule（规则）**：一条匹配表达式、零或多个语句与一个 verdict 的组合。
- **Chain（链）**：有序规则列表；入口链附带兜底 `policy`。
- **Set（集合）**：供 `Match::InSet` 查询的无序查找表。
- **Verdict map**：从键范围到 verdict 的无序查找表。
- **退化嵌入**：与扁平规则列表等价的单链 IR 形式。
- **First-match-wins**：按声明顺序，首条匹配为真的规则决定路由。

文中 Rust 代码片段用于说明结构，与 `crates/wind-acl/src/model.rs` 中的公开类型保持一致。

## 3. 编译流水线

`AclEngineBuilder` 按以下固定顺序构建路由引擎：

1. 通过 `syntax::apernet` 解析 Hysteria 2（apernet）ACL 条目，并用 `apernet::acl_to_rules` 降低为 `wind_rule::Rule`。
2. 收集通过 `AclEngineBuilder::rules` 直接传入的原始 `wind_rule::Rule`（例如 `tuic-server` 通过 `tuic_server::legacy::acl_to_rules` 转换后的 legacy 规则）。
3. 通过 `syntax::metacubex` 解析 Clash/Mihomo 规则行。
4. 按 **`apernet` → 原始 `rules` → `clash`** 的规范顺序拼接规则列表。
5. 调用 `Ruleset::from_rules` 构建退化 `Ruleset`。
6. 运行经 Verus 形式化验证保序的优化器 `compile`。
7. 路由阶段，先在启用 `GuardConfig` 时执行环回/私网防护，再通过 `FlowContext::apply_to_match_context` 填充 `MatchContext` 并对 `Ruleset` 求值。

`apernet` 先于原始 `rules`、原始 `rules` 先于 `clash` 的优先级对 `AclEngine` 是规范性的：当多种来源均可匹配同一连接时，顺序靠前的规则获胜。

`AclEngine` 自动填充的 `MatchContext` 字段包括：目标域名或 IP、目标端口、源 IP 与源端口、网络协议、入站端口、入站名称、入站类型与 UTF-8 `IN-USER`；若构建时调用了 `AclEngineBuilder::geodata(Arc<GeoData>)`，还会自动绑定 `geoip_lookup` 与 `geosite_lookup`。`IP-ASN` / `SRC-IP-ASN` 查找函数以及进程元信息（`PROCESS-*`、`UID`、`DSCP`）不会自动填充，除非调用方直接构造更完整的 `MatchContext` 求值 `Ruleset`。

## 4. 数据模型

### 4.1. 匹配表达式

```rust
enum Side {
    Dst,
    Src,
}

enum Match {
    All(Vec<Match>),
    Any(Vec<Match>),
    Not(Box<Match>),
    Always,

    Ip     { side: Side, net: IpNet },
    Port   { side: Side, range: RangeInclusive<u16> },
    Proto  (NetworkType),
    Domain (DomainTest),

    InSet { side: Side, set: usize },
    Predicate(Arc<wind_rule::Rule>),
}

enum DomainTest {
    Exact(String),
    Suffix(String),
    Keyword(String),
}
```

按常规布尔语义，`All([])` 为真、`Any([])` 为假，降低逻辑应该避免构造空逻辑节点。`Always` 对应 `MATCH`。

`DomainTest::Suffix` 同时匹配该后缀本身及其子域（按 ASCII 点号边界）。`Exact`、`Suffix` 与 `Keyword` 均按 ASCII 大小写不敏感匹配。

`DOMAIN`、`DOMAIN-SUFFIX` 与 `DOMAIN-KEYWORD` 的值必须非空。空的 keyword 会退化为全匹配、空的 suffix 会几乎永不匹配，导致一条误写的规则行静默覆盖后续规则（包括 `REJECT`）。为此 `wind_rule::Rule::parse` 在解析阶段即拒绝空值。

`Predicate` 是兼容性逃逸口，必须通过调用 `Rule::matches(ctx)` 求值，从而精确保留 `wind_rule` 的全部行为（包括 `RULE-SET` 当前恒为 `false`、`SUB-RULE` 沿用旧有包含子规则语义）。

### 4.2. 集合

```rust
struct NamedSet {
    data: SetData,
}

enum SetData {
    Domains(DomainSet),
    Ips(Vec<IpNet>),
    Ports(Vec<RangeInclusive<u16>>),
}

struct DomainSet {
    exact: Vec<String>,
    suffix: Vec<String>,
    keyword: Vec<String>,
}
```

集合存入 `Ruleset::sets` 并通过表索引引用。成员检查按集合类型读取对应上下文字段：

- `Domains` 读取 `ctx.domain`（忽略 `side`）；
- `Ips` 按 `side` 读取 `ctx.dst_ip` 或 `ctx.src_ip`；
- `Ports` 按 `side` 读取 `ctx.dst_port` 或 `ctx.src_port`。

### 4.3. 语句与裁决

```rust
enum Statement {
    Counter,
    Log(String),
    Mark(u32),
    Dnat(String),
}

enum Verdict {
    Forward(String),
    Reject(String),
    Drop,
    Return,
    Jump(String),
    Goto(String),
    Map(usize),
}
```

语句是非终结动作。若实现暴露语句副作用，必须在应用 `verdict` 之前按顺序执行 `stmts`。当前 `RouteAction` 仅观察路由决策，内置求值器忽略语句副作用，退化嵌入也不产生语句。

`Forward` 指向命名出站，`Reject` 携带拒绝原因。`Drop` 在 IR 中独立存在，但在当前 `wind_core::RouteAction` 中映射为原因为 `"dropped"` 的拒绝。

### 4.4. Verdict map、链与 Ruleset

```rust
enum MapField {
    Port,
}

struct VerdictMap {
    side: Side,
    field: MapField,
    entries: Vec<(RangeInclusive<u16>, Verdict)>,
    default: Option<Verdict>,
}

struct IrRule {
    matches: Match,
    stmts: Vec<Statement>,
    verdict: Verdict,
}

struct Chain {
    name: String,
    policy: Verdict,
    rules: Vec<IrRule>,
}

struct Ruleset {
    sets: Vec<NamedSet>,
    maps: Vec<VerdictMap>,
    chains: Vec<Chain>,
    entry: usize,
}
```

v1 中 `VerdictMap` 仅以源端口或目标端口闭区间为键，优化器只生成范围两两不相交的 map。`entry` 为入口链在 `chains` 中的索引。

## 5. 求值语义

求值从 `Ruleset::entry` 开始，自上而下扫描入口链中的每条规则：

1. 对 `rule.matches` 求值；
2. 为假则继续下一条规则；
3. 为真则先处理 `rule.stmts`，再应用 `rule.verdict`。

终结 verdict：

- `Forward(outbound)` 终结为 `RouteAction::Forward(outbound)`；
- `Reject(reason)` 终结为 `RouteAction::Reject(reason)`；
- `Drop` 在当前公开 API 中终结为拒绝（`"dropped"`）。

控制流 verdict：

- `Return` 向调用链返回 fallthrough；
- `Jump(name)` 求值目标链；若产生终结 verdict 则立即返回，否则从 `Jump` 之后的下一条规则继续；
- `Goto(name)` 跳转目标链但不建立返回点；当前求值器中目标链未命中终结规则时仍表现为调用点 fallthrough，配置应该在 `Goto` 目标链末尾放置显式终结规则；
- `Map(index)` 在 `Ruleset::maps[index]` 中查找当前键：命中则应用对应 verdict，未命中但设了 `default` 则应用 `default`，否则 fallthrough 到下一条规则。

若入口链最终 fallthrough，`Ruleset::route` 应用入口链的 `policy`。非入口链 `policy` 留作未来多 base-chain 语义使用；v1 子链应该使用显式终结兜底规则。

实现必须防止无限递归与 map 环路：当前最大链深度为 **64**（超限按 fallthrough 处理），map 查找链长度受 `maps.len()` 限制并拒绝非法索引或循环跳转。

## 6. 退化嵌入

`Ruleset::from_rules(rules, default_outbound)` 将扁平 `wind_rule::Rule` 嵌入为单链 `Ruleset`：

```rust
Ruleset {
    sets: vec![],
    maps: vec![],
    entry: 0,
    chains: vec![Chain {
        name: "main".to_string(),
        policy: Verdict::Forward(default_outbound),
        rules: rules.into_iter().map(rule_to_ir).collect(),
    }],
}
```

退化嵌入是规范性的：优化前与优化后，对同一 `MatchContext` 产出的路由决策必须与旧扁平引擎完全一致。

以下 `wind_rule::RuleType` 变为强类型 IR 叶子：

| `wind_rule::RuleType` | IR 匹配节点 |
| --- | --- |
| `Domain` | `Domain(Exact)` |
| `DomainSuffix` | `Domain(Suffix)` |
| `DomainKeyword` | `Domain(Keyword)` |
| `IpCidr`、`IpSuffix` | `Ip { side: Dst }` |
| `IpCidr6` | `Ip { side: Dst }` |
| `SrcIpCidr`、`SrcIpSuffix` | `Ip { side: Src }` |
| `DstPort`、`DstPortRange` | `Port { side: Dst }` |
| `SrcPort`、`SrcPortRange` | `Port { side: Src }` |
| `Network` | `Proto` |
| `Match` | `Always` |

其余所有规则类型嵌入为 `Match::Predicate(Arc<Rule>)`。

目标字符串到 verdict 的映射：

- `reject`、`block`、`deny` 按大小写不敏感匹配为 `Verdict::Reject`（携带规范化原因）；
- 其余所有目标保留原始拼写并映射为 `Verdict::Forward(target)`。

## 7. 表层方言降低

### 7.1. Clash / Mihomo

规则行由 `wind_rule::Rule::parse` 解析，多行解析器跳过空行与 `#` 注释，覆盖域名、目标/源 IP、端口、入站元数据、进程与 UID、协议与 DSCP 以及逻辑组合规则。其中第 6 节列出的子集转为强类型 IR 叶子，其余通过 `Predicate` 保留原语义。

### 7.2. `tuic-server` Legacy ACL

`tuic-server` 特有的空格分隔旧方言（与 Hysteria 2 的函数调用语法不同），解析与降低逻辑位于 `tuic-server` 的 `legacy` 模块，行格式为：

```text
<outbound> [address] [ports] [hijack]
```

地址降低：

| Legacy 地址 | 降低后的规则类型 |
| --- | --- |
| 省略或 `*` | `MATCH` |
| IPv4 字面量 | `IP-CIDR` 主机路由 `/32` |
| IPv6 字面量 | `IP-CIDR` 主机路由 `/128` |
| CIDR | `IP-CIDR` |
| 精确域名 | `DOMAIN` |
| `*.example.com` / `suffix:example.com` | `DOMAIN-SUFFIX,example.com` |
| `localhost` | `127.0.0.0/8` 与 `::1/128` |
| `private` | `10.0.0.0/8`、`172.16.0.0/12`、`192.168.0.0/16`、`127.0.0.0/8`、`169.254.0.0/16`、`::1/128`、`fc00::/7`、`fe80::/10` |

端口降低：省略不加端口条件；`80` 转为 `DST-PORT,80`；`1000-2000` 转为 `DST-PORT,1000-2000`；`tcp/443` 或 `udp/53` 转为 `AND(NETWORK, DST-PORT)`。同时存在地址与端口条件时，为每个组合发出 `AND(address, port)`。

出站降低：`allow` 与 `default` 规范化为 `default`；其余原样进入第 6 节目标映射。`hijack` 仅解析保留，当前不执行（预留给 `Statement::Dnat`）。

### 7.3. apernet ACL（Hysteria 2）

真正的 Hysteria 2 ACL 为函数调用形式 `outbound(address[, proto/port[, hijack]])`，由 `wind-acl` 的 `syntax::apernet` 解析并按以下优先级（小写化并去除尾随 `.` 后先匹配者胜）降低：

| apernet 地址 | 降低后的规则类型 |
| --- | --- |
| `all` 或 `*` | `MATCH` |
| IPv4 / IPv6 字面量 | `IP-CIDR` `/32` 或 `/128` |
| CIDR（v4/v6） | `IP-CIDR` |
| `geoip:<cc>` | `GEOIP,<cc>` |
| `geosite:<name>[@attr...]` | `GEOSITE,<name>`（属性丢弃并告警） |
| `suffix:<domain>` | `DOMAIN-SUFFIX,<domain>` |
| 含 `*` 的域名（如 `*.example.com`） | `DOMAIN-WILDCARD,<pattern>` |
| 精确域名 | `DOMAIN,<domain>` |

`suffix:` 同时匹配根域名与子域；`*.example.com` 仅匹配子域而不匹配裸根域。端口降低规则（`<proto>` ∈ `{tcp, udp, *}`，`<port>` ∈ `{*, 单端口, lo-hi}`）：省略/`*`/`*/*` 不加约束；`tcp`/`tcp/*`（及 `udp`）转为 `NETWORK`；`*/<port>` 转为 `DST-PORT`；`tcp/<port>`（及 `udp`）转为 `AND(NETWORK, DST-PORT)`；起始端口为 `0` 视作任意端口哨兵。

出站名称原样透传至第 6 节映射。`geosite:name@attr` 的 `@attr` 属性与第三参数 `hijack` 会被忠实解析，但 v1 降低时会丢弃并发出警告。对退化输入（空地址、空白参数、含字面量 `)` 的参数）解析器比上游更严格；含 `*` 模式中的 `?` 视为单字符通配，匹配不对主机做 IDNA `ToUnicode`，大小写折叠仅限 ASCII。

## 8. 保序优化

有序链是语义事实来源。集合与 verdict map 均为无序结构，优化器仅在可证明完全不改变 first-match-wins 语义与可观测回调顺序时引入它们。两趟优化均经 Verus 形式化证明等价，当前仅作用于入口链。

### 8.1. Pass 1：连续同终结 Verdict 分桶

从当前位置向后扫描最长连续片段，要求片段内每条规则同时满足：

- 匹配表达式属于可入集的强类型无副作用叶子（仅限 `Match::Domain`、`Match::Ip` 或 `Match::Port`）；
- `(stmts, verdict)` 完全一致，且 `verdict` 为终结裁决（`Forward`、`Reject`、`Drop` 或 `Return`）。

符合条件的片段替换为单条规则，其内部按类别归并：

- 域名 exact/suffix/keyword 叶子归入同一个 `SetData::Domains` 集合；
- 目标 IP 与源 IP 叶子分别归入各自 `SetData::Ips` 集合；
- 目标端口与源端口叶子分别归入各自 `SetData::Ports` 集合；
- 最终生成单个 `Match::InSet` 或 `Match::Any(alts)`。

`Proto`、`Predicate`、`Always`、复合表达式以及控制流裁决（`Jump`、`Goto`、`Map`）均不参与分桶，以保证短路顺序与旧回调副作用完全不变。

### 8.2. Pass 2：端口 Verdict Map

若 Pass 1 未消费当前位置，优化器向后扫描最长连续片段，要求每条规则均为同一 `Side` 上的单个 `Match::Port` 叶子且 `stmts` 为空。

当且仅当片段内所有闭区间端口范围**两两不相交**时，将其折叠为单个 `VerdictMap`。若存在任意重叠区间，必须保持原有顺序，例如：

```text
DST-PORT,1000-2000,proxy
DST-PORT,1500,direct
```

端口 `1500` 必须仍命中第一条规则路由至 `proxy`。

### 8.3. 不做其它重排

v1 不做非相邻规则上提、IP/域名 verdict map 或跨链优化。未来新增任何变换都必须遵守相同的保序等价约束。

## 9. 实现范围与扩展

- `RULE-SET` 仍作为 `Predicate` 恒返回 `false`；`SUB-RULE` 沿用旧有包含子规则语义；
- `GEOIP`、`SRC-GEOIP` 与 `GEOSITE` 已可通过 `AclEngineBuilder::geodata` 接入 `wind-geodata` 自动求值（未配置时构建期告警且恒不匹配）；
- `IP-ASN` / `SRC-IP-ASN` 尚无内置查找器，配置了相关规则时构建期告警且恒不匹配；
- 进程元数据（`PROCESS-*`、`UID`、`DSCP`）需调用方自行填入 `MatchContext`；
- `Statement::Dnat` 与 `Verdict::Drop` 已在 IR 中预留，分别等待未来重定向执行与独立 drop 动作支持。

## 10. 安全考虑

- **优化器 fail-closed**：无法证明保序的转换必须保持原始顺序，防止路由绕过或拦截失效。
- **缺失上下文**：引用未填充 `MatchContext` 字段或查找器的规则恒不匹配；依赖 GeoIP/GeoSite、ASN 或进程身份的部署必须确认对应数据源已接入。
- **环回与私网防护（`GuardConfig`）**：在 IR 求值之前运行。启用 `drop_loopback` 或 `drop_private` 时构建阶段要求提供 `Resolver`。`drop_loopback` 经 IPv4-mapped IPv6 规范化后拒绝 `127.0.0.0/8`、`::1` 及未指定地址 `0.0.0.0`/`::`；`drop_private` 覆盖 RFC 1918、链路本地、CGNAT 与 IPv6 唯一本地地址。`AclEngine` 通过 `route_with_target` 钉住校验通过的解析 IP 防止 DNS rebinding，并通过 `prepare_udp_target` 对 UDP 会话的每个后续数据报重复执行防护。
- **重定向行为**：`hijack` 当前仅解析不执行；未来启用 `Dnat` 应当显式开关并记录日志。
- **链与映射防环**：最大链深度为 64，map 索引与跳转步数受表长约束。
- **保留拒绝关键字**：`reject`、`block`、`deny`（大小写不敏感）始终映射为拒绝裁决。

## 11. 参考资料

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.
- `crates/wind-acl/src/{model,embed,eval,optimize,bucket,port_map,matches,routing,route_equivalence,engine}.rs` 及 `syntax/{apernet,metacubex}.rs`
- `crates/wind-rule/src/lib.rs`
- `crates/wind-geodata/src/lib.rs`
- MetaCubeX / Mihomo 规则语法与 apernet / Hysteria 2 ACL 语法
- `tuic-server` crate `legacy` 模块
- nftables 概念：set、map、chain、statement 与 verdict
