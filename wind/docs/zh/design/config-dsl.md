# Config DSL v6：静态配置描述规范

- **文档标识**：`config-dsl-02`（Language version `6`）
- **类别**：Experimental / Specification Draft
- **英文版本**：[English](/wind/en/design/config-dsl/)

## 备忘录状态

本文档是仓库级静态配置描述语言提案，不是已采纳的 Wind 运行时 API 或互联网标准。它规范了 `rust-proxy` 配置编辑器使用的静态 XML 方言，供其他配置编辑器参考实现。Wind 二进制目前不直接消费此 DSL。草案修订号 `config-dsl-02` 与根属性 `version="6"` 分别标识草案版本与语言版本。

正文第 1–13 节与第 15 节为规范性内容；第 14 节与附录 A 为说明性内容。中英文版本使用一致的章节编号并同步维护。

## 摘要

Config DSL 使用静态 XML 描述表单输入、默认值、适用条件、跨字段规则、固定转换、输出结构与敏感值脱敏。消费者据此渲染编辑界面、校验用户输入并投影结构化配置；TOML、JSON 与 YAML 作为下游编码格式输出。描述文件不包含任何可执行脚本或表达式。

## 1. 范围与术语

本文档中的中文规范词“必须”、“禁止”、“应该”、“不应该”和“可以”按 BCP 14（[RFC 2119](https://www.rfc-editor.org/rfc/rfc2119)、[RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)）分别对应 `MUST`、`MUST NOT`、`SHOULD`、`SHOULD NOT` 和 `MAY`。

| 术语 | 含义 |
| --- | --- |
| 描述（Description） | 独立于单次编辑会话的 DSL 文档 |
| 消费者（Consumer） | 解析、校验并投影描述文档的实现 |
| 宿主（Host） | 提供编辑交互、目标校验与导出能力的应用 |
| 根（Root） | 包含顶层输入字段与集合的对象 |
| 行（Row） | 当前求值所处的输入对象；初始为根，进入集合映射或选择后切换为对应行 |
| 投影（Projection） | 从一份输入快照生成的结构化输出数据 |

DSL 不替代目标应用的配置解析器或线路协议。导入、迁移、文件包含、任意函数、赋值、递归、网络查询和可执行表达式均不属于版本 6。消费者禁止将任何字符串作为 Rust、JavaScript、Shell、模板或其他编程语言求值。Serde、quick-xml 与 Rust 仅为参考实现选择，不是语言要求。

## 2. 词法格式

### 2.1. 编码与结构语法

文档必须采用无 BOM 的 UTF-8 编码。允许的字符范围为 `U+0009`、`U+000A`、`U+000D`、`U+0020–U+D7FF`、`U+E000–U+FFFD` 和 `U+10000–U+10FFFF`，即 [XML 1.0](https://www.w3.org/TR/xml/#charsets) 的 `Char` 集合。本语言是受限 XML 子集，不引入通用 XML 处理器的其他特性。

元素与属性名区分大小写；起止标签名与属性引号必须严格匹配。重复属性、元素之间的非空白字符以及根元素之外的额外内容必须被拒绝。元素间允许注释，但注释内部禁止出现 `--`。XML 声明、DTD、实体声明、命名空间、处理指令、CDATA 与混合内容必须被拒绝。

以下 PEG 使用 `~` 表示顺序、`|` 表示有序选择、`*`/`+` 表示重复、`!` 表示否定前瞻、`ANY` 表示单个允许字符。标签匹配、实体合法性与语义约束在语法之外另行检查：

```text
Document  <- SOI ~ Gap* ~ Element ~ Gap* ~ EOI
Gap       <- Space | Comment
Space     <- " " | "\t" | "\r" | "\n"
Comment   <- "<!--" ~ (!"--" ~ ANY)* ~ "-->"
Element   <- Empty | Paired
Empty     <- "<" ~ XmlName ~ (Space+ ~ Attribute)* ~ Space* ~ "/>"
Paired    <- "<" ~ XmlName ~ (Space+ ~ Attribute)* ~ Space* ~ ">"
             ~ Gap* ~ (Element ~ Gap*)* ~ "</" ~ XmlName ~ Space* ~ ">"
XmlName   <- [A-Za-z_] ~ [A-Za-z0-9_-]*
Attribute <- XmlName ~ Space* ~ "=" ~ Space* ~ Quoted
Quoted    <- '"' ~ (!('"' | "<") ~ ANY)* ~ '"'
           | "'" ~ (!("'" | "<") ~ ANY)* ~ "'"
```

### 2.2. 属性解码与字面量语法

命名实体仅允许 `&amp;`、`&lt;`、`&gt;`、`&quot;` 和 `&apos;`。十进制 `&#DIGITS;` 与十六进制 `&#xHEXDIGITS;` 字符引用必须至少含一位数字并指向合法允许字符。裸 `&`、未知实体、缺失分号、代理码点及越界码点必须被拒绝。实体解码仅执行一次：`&amp;lt;` 解码为 `&lt;`，而不是 `<`。

解码后的全部空白字符（包括字面制表符与换行）必须原样保留。消费者禁止隐式执行 XML 属性空白规范化、换行改写、Unicode 规范化或裁剪；使用通用 XML 库时必须适配此规则。

| 实体解码后的类别 | 语法 |
| --- | --- |
| 标识符 | `[A-Za-z_][A-Za-z0-9_-]*` |
| 布尔值 | 仅 `true` 或 `false` |
| 无符号整数 | `[0-9]+`（十进制） |
| 有符号整数 | `-?[0-9]+`（十进制） |

整数允许前导零，不允许正号 `+`、小数、科学计数法或两侧空白；`-0` 等价于 `0`。展示标签、普通字符串和枚举选项值不必满足标识符语法。

## 3. 文档结构

根元素必须为 `config-dsl`，且仅接受必需的 `version="6"` 与 `target-version` 属性，以及可选的 `locales`、`default-locale` 属性。`target-version` 为不透明元数据，不充当语言版本选择器。`locales` 为空白分隔的语言标记列表，默认 `zh-CN`；`default-locale` 必须属于 `locales`，默认取首项。

根元素包含以下顶层区块。未知或重复区块必须被拒绝；区块顺序无关，除 `inputs` 和 `outputs` 必需外其余均可省略，每类至多出现一次。除 `ui` 外，其余所有顶层区块禁止携带任何属性。

| 区块 | 必需 | 作用 |
| --- | --- | --- |
| `ui` | 否 | 品牌、分区、提示等界面元数据 |
| `strings` | 否 | 按语言组织的字符串池 |
| `validators` | 否 | 可复用的字段校验器 |
| `inputs` | 是 | 顶层输入字段与集合 |
| `conditions` | 否 | 命名条件 |
| `values` | 否 | 命名值 |
| `outputs` | 是 | 输出结构与导出元数据 |
| `rules` | 否 | 跨字段约束 |
| `effects` | 否 | 字段联动重置 |

### 3.1. 字符串池 `strings`

`strings` 将界面文案集中为按语言分块的可复用条目：

```xml
<strings>
  <locale code="zh-CN"><entry name="ui.title" text="配置编辑器"/></locale>
  <locale code="en"><entry name="ui.title" text="Configuration editor"/></locale>
</strings>
```

- `locale` 必须带 `code` 且属于根 `locales`，同一语言块至多出现一次；
- `locale` 的子元素只能是 `entry`；`entry` 必须带非空 `name` 与 `text` 且不得含子元素；同一语言块内 `name` 必须唯一；
- `entry` 的 `name` 为字符串池键名：必须非空、不以 ASCII 数字开头，且仅由 `[A-Za-z0-9._-]` 组成（允许使用 `.` 分隔命名空间，如 `ui.title`、`builtin.add`）；
- 每个被引用的 `name` 必须至少存在于 `default-locale` 块中，其他语言缺失时回退至默认语言；允许存在未被引用的条目。

任何展示文本属性均可通过 `@string/<name>` 引用字符串池条目（例如 `label="@string/ui.title"`）；不以 `@string/` 开头的值按默认语言字面量处理；引用的条目必须存在。配置值、`default`、枚举 `value`、`filename`、`command`、条件及路径等行为字段绝不本地化。

参考实现保留以 `builtin.` 开头的键名用于框架自有文案（如 `builtin.add`、`builtin.generate`、`builtin.error.select`）；描述文件可以在池中定义同名条目覆盖它们，未定义时回退至内置文案。

## 4. 界面 `ui`

`ui` 声明页面品牌、分区和提示。展示属性（`title`、`brand`、`eyebrow`、`description`、`export-hint`）以及 `section` 的 `label`/`detail` 和 `notice` 的 `text` 均支持 `@string/<name>` 引用。在语法上各属性均为可选，参考实现要求提供 `title` 与 `brand`。

| 属性 | 含义 |
| --- | --- |
| `title` | 页面标题 |
| `brand` | 品牌名称 |
| `mark` | 品牌短标记字符 |
| `eyebrow` | 标题上方辅助标签 |
| `description` | 标题下方说明 |
| `export-hint` | 导出区域提示 |
| `mode-field` | 引用顶层 `enum` 字段，渲染为模式切换控件 |
| `format-field` | 引用顶层 `enum` 字段，渲染为输出格式选择器 |

`mode-field` 与 `format-field` 引用的字段必须是顶层 `enum`。`format-field` 的选项值只能取自 `json`、`toml`、`yaml`（允许非空子集）；未绑定格式字段时默认输出 JSON。

`ui` 的子元素为 `section` 与 `notice`。

`section` 声明界面分区：

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `name` | 是 | 分区标识，供输入字段的 `section` 引用 |
| `label` | 是 | 分区标题 |
| `detail` | 否 | 标题补充说明 |
| `collapsed` | 否 | 为 `true` 时使用折叠面板，默认 `false` |
| `when` | 否 | 控制整个分区显示的命名条件 |

`notice` 声明纯文本提示：

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `text` | 是 | 提示文字，按纯文本呈现，不解析 HTML |
| `when` | 否 | 控制显示的命名条件 |

置于 `ui` 下的 `notice` 渲染在导出区域，置于 `section` 内的渲染在该分区。未声明任何 `section` 时，消费者按输入字段的 `section` 自动生成通用分区；一旦显式声明了 `section`，所有普通字段和集合都必须绑定到已声明的分区。

## 5. 输入 `inputs`

`inputs` 的子元素为 `field` 与 `collection`。顶层字段与集合共享同一命名空间，名称必须唯一。

### 5.1. 字段 `field`

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `name` | 是 | 输入标识符 |
| `type` | 是 | `string`、`boolean`、`integer` 或 `enum` |
| `default` | 是 | 按 `type` 解码的初始值 |
| `label` | 是 | 纯文本标签 |
| `placeholder` | 否 | 占位提示文字 |
| `hint` | 否 | 字段说明 |
| `section` | 否 | 所属界面分区 |
| `widget` | 否 | `text`、`password`、`number` 或 `email`（仅 `string` 可用） |
| `when` | 否 | 同时控制显示与校验的命名条件 |
| `rule` | 否 | 引用的校验器名称 |
| `generator` | 否 | `uuid-v4` 或 `hex`（仅 `string` 可用） |
| `bytes` | 否 | 仅 `hex` 可用，随机字节数 `1–1024`，默认 `24` |

| 类型 | 默认值约束 | 控件 |
| --- | --- | --- |
| `string` | 原样字符串 | 文本框，由 `widget` 细化 |
| `boolean` | 仅 `true` / `false` | 复选框 |
| `integer` | 非负十进制整数 | 数字输入 |
| `enum` | 必须匹配某个子元素 `option` | 下拉选择 |

`enum` 字段必须包含一个或多个 `option` 子元素；非枚举字段禁止包含子元素。

`option` 属性：

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `value` | 是 | 枚举值，同一字段内唯一 |
| `label` | 是 | 选项展示文字 |
| `description` | 否 | 该枚举值的预览行说明，见第 11.4 节 |

`widget` 不改变字段数据类型：`type="string" widget="number"` 仍保持文本值。`widget="password"` 仅影响输入控件呈现，不隐含输出脱敏；脱敏由输出节点的 `secret="true"` 显式声明。

`generator` 在初次加载、新增行或用户触发生成动作时产生随机值：`uuid-v4` 固定生成 16 字节并设置 RFC 4122 版本与 variant 位；`hex` 生成 `bytes` 字节的小写十六进制串。XML 默认值不存储生成后的凭据。

`when` 为假时将字段排除在显示与常规校验之外，但禁止清除已存储的值。适用条件不是访问控制，也不阻止输出节点读取该字段。

### 5.2. 集合 `collection`

`collection` 声明一组可增删的同构行，行内字段复用第 5.1 节的 `field` 定义（行内不渲染 `section`、`hint` 等分区布局属性）。

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `name` | 是 | 集合标识 |
| `initial-items` | 是 | 初始行数（`0–1000`） |
| `label` | 否 | 行名称，默认取 `name` |
| `section` | 否 | 所属界面分区 |
| `hint` | 否 | 集合说明 |
| `add-label` | 否 | 添加按钮文字，默认引用 `@string/builtin.add` |
| `generate-label` | 否 | 随机生成按钮文字，默认引用 `@string/builtin.generate` |
| `min-items` | 否 | 最少保留行数（`0–1000`），不得超过 `initial-items` |
| `selected-by` | 否 | 指向顶层 `integer` 字段，启用单行选择器 |
| `all-when` | 否 | 满足时允许编辑并校验全部行；否则仅显示并校验选中行 |
| `select-when` | 否 | 行选择器与索引校验的启用条件；缺省始终启用 |
| `when` | 否 | 集合整体显示与校验条件 |

`selected-by` 必须引用顶层 `integer` 字段，且每个字段至多被一个集合使用；`all-when` 与 `select-when` 仅在声明了 `selected-by` 时可用。集合的 `when` 在根作用域求值；行字段的 `when` 在每个适用行作用域求值。删除选中行后索引归零；删除其前方的行时索引递减。稳定 UI 行标识、选择交互、随机生成与删除逻辑均归属宿主，不自动导出。

## 6. 条件 `conditions`

`conditions` 包含若干 `condition name="ID"`，每个定义恰好含有一个条件子元素。条件名必须唯一。条件子元素自身不得带 `name`、`when` 或 `transform`：

| 元素 | 属性 | 子元素与求值规则 |
| --- | --- | --- |
| `all` / `any` | 无 | 一个或多个条件；全部 / 任一为真 |
| `not` | 无 | 恰好一个条件；逻辑取反 |
| `use` | 必需 `ref` | 无子元素；引用命名条件 |
| `eq` | `from`/`ref` 恰选其一，必需 `value` | 无子元素；比较标量文本表示与字面量 |
| `truthy` | `from`/`ref` 恰选其一 | 无子元素；要求布尔值并返回其真值 |
| `ip` | `from`/`ref` 恰选其一 | 无子元素；检查合法 IPv4/IPv6 字面量 |
| `valid` | `from`/`ref` 恰选其一，必需 `rule` | 无子元素；运行已声明的校验器 |
| `compare` | 必需 `op="ne|gte"` | 恰好两个值元素；值不等（`ne`）或非负整数大于等于（`gte`） |

`all` / `any` 必须自左向右短路求值，遇到错误时立即传播错误而不是视作假。`eq` 按标量文本表示比较：字符串原样保留，布尔为 `true`/`false`，整数为规范十进制（字符串 `"01"` 不等于 `value="1"`，而整数 `1` 相等）。`truthy` 不对数字或字符串做隐式转换。`ip` 不裁剪空白、不剥离方括号、不查询 DNS。

任何节点上的 `when` 属性都必须引用已声明条件；未声明引用必须被拒绝。

## 7. 值 `values`

`values` 包含若干 `value name="ID"`，每个定义恰好含有一个值子元素。值名必须唯一，与条件名分属不同命名空间。所有值元素均接受可选 `when`，在读取来源或求值子元素前判断；为假时产出缺失值。

| 元素 | `when` 之外的属性 | 子元素 |
| --- | --- | --- |
| `source` | `from`/`ref` 恰选其一，可选 `transform` | 无 |
| `coalesce` | 无 | 一个或多个值元素 |
| `endpoint` | 无 | 恰好两个值元素（主机与端口） |
| `select` | 必需 `from`、`index` | 恰好一个值元素 |

`coalesce` 返回首个既非缺失又非空字符串的结果，保留 `false`、`0`、空列表和空对象；若全部候选缺失或为空字符串，返回空字符串。`endpoint` 要求字符串主机与 `1–65535` 整数端口，当主机为裸 IPv6 时格式化为 `[host]:port`，否则为 `host:port`。`select` 在调用者上下文读取列表与从零开始的非负整数索引，再以选定行求值子元素；缺失数据、类型错误或索引越界必须报错。

### 7.1. 固定转换 `transform`

`transform` 与 `key-transform` 为空白分隔的非空操作序列，缺省不做转换。以下每个操作均要求字符串输入：

| 操作 | 结果 |
| --- | --- |
| `trim` | 移除首尾空白 |
| `lowercase` | 与区域设置无关的小写转换 |
| `unbracket` | 首尾同时为 `[` 与 `]` 时剥离一对，否则保持原样 |
| `integer` | 解析十进制非负整数 |
| `socket` | 将 IP 端点规范化为可比较键 |
| `port` | 从 IP 端点提取整数端口 |

语言不提供隐式类型转换：在 `integer` 后追加字符串操作会因中间值为整数而失败。`unit` 仅用于 `string` 输出节点，取值必须为 `s` 或 `ms`：要求转换后为整数，并在其规范十进制后直接追加单位后缀，不做量纲换算。

## 8. 校验器 `validators`

`validators` 包含若干 `validator`，声明可复用的单字段校验规则：

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `name` | 是 | 唯一校验器标识 |
| `kind` | 是 | 检查类别，见下表 |
| `message` | 是 | 失败提示文案 |
| `min` / `max` | 否 | 非负整数下限 / 上限 |
| `transform` | 否 | 校验前先执行的转换序列 |
| `nonblank` | 否 | 为 `true` 时要求去除首尾空白后非空 |

| `kind` | 校验语义 |
| --- | --- |
| `required` | 去除首尾空白后非空 |
| `length` | 字符串 UTF-8 字节数或列表项数落在 `min`/`max` 范围内 |
| `integer` | 非负十进制安全解析为 `u64` 并校验 `min`/`max` |
| `optional-integer` | 空字符串通过；非空按 `integer` 校验 |
| `host` | 可连接域名或 IP，拒绝通配监听地址 |
| `socket` | `IP:端口` |
| `endpoint` | `域名或IP:端口` |
| `email` | 基本邮箱语法 |
| `uuid` | 非零标准连字符 UUID |
| `domain` | DNS 域名 |
| `public-domain` | 含点号的 DNS 域名 |
| `loopback-socket` | IP 为回环地址的 `IP:端口` |

字段的 `rule` 必须引用已声明的校验器；未声明校验器必须拒绝，不得静默忽略。所有校验均为纯本地语法校验，不查询 DNS，也不验证网络可达性、邮件投递性或 TLS 信任链。

## 9. 跨字段规则 `rules`

`rules` 包含 `assert` 与 `unique`：

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `key` | 是 | 错误绑定的目标字段 |
| `message` | 是 | 失败提示文案 |
| `when` | 否 | 命名条件 |
| `collection` | 否 | 逐行检查的目标集合名 |

- `assert` 包含恰好一个条件子元素，条件为假时报告错误；
- `unique` 包含一个或多个值元素，对所有可见且参与校验的行检查复合键唯一性。

`key` 指定错误归属字段：顶层错误直接使用字段名，行错误自动构造 `collection.index.field`。同一字段已有错误时保留先前错误。跨字段比较前可用 `valid` 条件先过滤尚未合法的输入。

## 10. 联动 `effects`

`effects` 包含 `reset`：

| 属性 | 必需 | 含义 |
| --- | --- | --- |
| `on` | 是 | 监听变更的顶层源字段 |
| `target` | 是 | 被重置的顶层目标字段 |

当 `on` 的实际值发生变化时，将 `target` 恢复为其 XML 默认值。不支持脚本，也不级联递归触发重置。`on` 与 `target` 必须引用已声明的顶层字段。

## 11. 输出 `outputs`

`<outputs>` 无属性，其子元素定义顶层输出，通常以具名 `<object>` 对应一份导出文件。

| 输出元素 | 作用 |
| --- | --- |
| `object` | 对象；具名子节点名称同级唯一 |
| `list` | 列表；含恰好一个未命名子元素作为项模板 |
| `record` | 动态键映射；含恰好一个未命名子元素作为值模板 |
| `string` / `boolean` / `integer` | 严格标量类型 |
| `enum` | 受顶层枚举约束的字符串 |

除 `outputs` 外的所有输出节点支持以下公共属性：

| 属性 | 含义 |
| --- | --- |
| `name` | 具名字段键名，同级唯一 |
| `when` | 命名条件；为假时省略整棵子树且不读取来源 |
| `secret` | 为 `true` 时在预览中脱敏 |
| `description` | 该节点的预览行说明，见第 11.4 节 |

顶层 `object` 还可附带导出元数据：

| 属性 | 含义 |
| --- | --- |
| `label` | 输出显示名 |
| `filename` | 不含扩展名的安全基础文件名（扩展名由输出格式决定） |
| `command` | 仅作展示的启动命令；`{filename}` 替换为完整文件名 |

### 11.1. 标量输出

`string`、`boolean`、`integer`、`enum` 除公共属性外还接受：

| 属性 | 适用元素 | 含义 |
| --- | --- | --- |
| `from` / `ref` | 全部 | 数据来源（与 `value`、子值元素四选一） |
| `value` | 全部 | 按元素类型解码的字面常量 |
| `transform` | 全部 | 输出前应用的转换序列 |
| `unit` | 仅 `string` | `s` 或 `ms`，为整数来源追加后缀 |
| `options` | 仅 `enum` | 必需；引用顶层枚举输入 |

来源必须恰好为 `from`、`ref`、`value` 或单个子值元素之一。求值顺序固定为：读取来源 → `transform` → `unit` → 目标类型校验。`enum` 输出值必须属于所引用的顶层枚举。

### 11.2. 对象与集合输出

- `object` 接受公共属性与零或多个具名输出子元素，不改变当前输入作用域；
- `list` 接受公共属性及可选的 `from`、`where-field`、`equals`、`equals-from`、`omit-empty`。指定 `from` 时来源必须为列表，逐行求值模板并保序；省略 `from` 时在当前行求值一次产生 0 或 1 项。`where-field` 必须与 `equals` 或 `equals-from` 恰选其一同时出现且依赖 `from`，按 `eq` 标量文本语义过滤；`equals-from` 是数据路径，在调用者行作用域读取比较值，用于按父行字段把同一列表拆分为多个子列表；
- `record` 接受公共属性、必需的 `from` 与 `key`，以及可选的 `key-transform`、`omit-empty`。对来源列表逐行求值子模板后读取并转换 `key`，要求结果为非空字符串；转换后键冲突必须报错，禁止覆盖；动态键不必满足标识符语法；
- `omit-empty` 仅适用于 `list` 与 `record`（默认 `false`），为真时省略空集合。对象与标量不接受此属性；`false`、`0`、空字符串禁止隐式省略；条件隐藏的节点不读取来源。

### 11.3. 脱敏

预览脱敏作用于一次成功的投影结果：消费者必须对照声明的输出结构校验值，拒绝未知字段或类型不匹配，并将每个 `secret="true"` 节点的值替换为 8 个 `U+2022` 字符（`••••••••`）。整个对象或集合也可标记为 `secret="true"`；映射键保持可见，版本 6 不提供敏感键标记。脱敏过程禁止重新求值条件、读取输入或修改原始投影，也不参与导出与校验；复制与下载始终使用未脱敏的原始输出。

### 11.4. 预览说明

`description` 仅作界面展示元数据，禁止参与投影、校验、脱敏或序列化，也禁止按标记语言或代码解释。预览按输出结构逐行渲染对应说明：

- `object` 按成员名匹配；
- `list` 复用唯一项模板的说明；
- `record` 对每个动态键条目复用唯一子模板的说明；
- `enum` 优先显示所选 `option` 的 `description`，节点自身 `description` 作为回退。

## 12. 路径与作用域

数据路径仅支持 `/name`（根作用域）和 `name`（当前行作用域）两种单段形式，名称字符限于 ASCII 字母、数字、`_` 与 `-`；不支持点号路径、父级遍历、通配符或隐式数组下标。集合操作之外，当前行即根；输出 `object` 不改变输入作用域，输出键名也不作为输入路径解释。

`when` 与 `use ref` 引用条件命名空间，其余 `ref` 属性引用命名值命名空间。命名条件继承调用者当前行；命名值始终在根作用域求值（即使从集合内部引用）。消费者必须拒绝未声明符号及指向不存在输入的路径，并必须在所有定义上检测两个命名空间内的循环依赖（无论定义是否被实际使用）。

## 13. 限制与安全

描述文档大小禁止超过 `1,048,576` 个 UTF-8 字节；以根 `<config-dsl>` 为深度 `0`，元素嵌套深度超过 `64` 必须被拒绝；每个集合的 `initial-items` 上限为 `1000`。消费者必须在递归或大内存分配之前执行限制，超限时明确失败，不得截断或部分导出。

描述文档禁止触发文件访问、DNS 查询、HTTP 请求、子进程启动、环境变量展开或任意代码执行。诊断信息禁止回显用户提交的字段值或敏感源码片段，应该标明失败阶段（描述、输入、投影、序列化）与安全逻辑路径，并应该提供从 1 开始的行列号。生成的配置本身不验证目标环境的 DNS、文件路径、防火墙、TLS 或网络连通性。

## 14. 完整示例

以下示例中的敏感字段默认留空，仅用于展示语法与结构：

```xml
<config-dsl version="6" target-version="example" locales="zh-CN en" default-locale="zh-CN">
  <ui title="@string/ui.title" brand="Example" mark="E" format-field="encoding">
    <section name="general" label="@string/section.general"/>
  </ui>
  <strings>
    <locale code="zh-CN">
      <entry name="ui.title" text="示例配置"/>
      <entry name="section.general" text="常规"/>
    </locale>
    <locale code="en">
      <entry name="ui.title" text="Example Configuration"/>
      <entry name="section.general" text="General"/>
    </locale>
  </strings>
  <inputs>
    <field name="encoding" type="enum" default="json" label="输出格式">
      <option value="json" label="JSON"/>
      <option value="toml" label="TOML"/>
    </field>
    <field name="host" type="string" default=" [2001:db8::1] " label="主机" section="general"/>
    <field name="port" type="string" default="0443" label="端口" section="general" widget="number"/>
    <field name="auth" type="boolean" default="false" label="认证" section="general"/>
    <field name="active" type="integer" default="0" label="选中行" section="general"/>
    <collection name="users" initial-items="1" section="general">
      <field name="key" type="string" default="demo" label="键"/>
      <field name="secret" type="string" default="" label="密钥" widget="password"/>
    </collection>
  </inputs>
  <conditions>
    <condition name="auth"><truthy from="/auth"/></condition>
  </conditions>
  <values>
    <value name="host"><source from="/host" transform="trim unbracket"/></value>
  </values>
  <outputs>
    <object name="example" label="示例" filename="example" command="example --config {filename}">
      <string name="server" description="服务端端点。">
        <endpoint><source ref="host"/><source from="/port" transform="integer"/></endpoint>
      </string>
      <boolean name="enabled" from="/auth" description="是否启用。"/>
      <list name="alpn" description="ALPN 列表。"><string value="h3" description="HTTP/3 标识。"/></list>
      <string name="selected" description="当前选中的用户键。">
        <select from="/users" index="/active"><source from="key"/></select>
      </string>
      <record name="users" from="/users" key="key" key-transform="trim lowercase" when="auth" description="用户映射。">
        <string from="secret" secret="true" description="用户密钥。"/>
      </record>
    </object>
  </outputs>
</config-dsl>
```

默认投影（`auth = false`）：

```json
{"example":{"server":"[2001:db8::1]:443","enabled":false,"alpn":["h3"],"selected":"demo"}}
```

## 15. 参考资料

规范性引用包括要求级别术语 [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119)、[RFC 8174](https://www.rfc-editor.org/rfc/rfc8174) 以及第 2.1 节引用的 [XML 1.0 字符范围](https://www.w3.org/TR/xml/#charsets)。其余词法与求值行为均由本文档直接规定。

## 附录 A. 元素与属性速查（说明性）

顶层区块：`ui`、`strings`、`validators`、`inputs`*、`conditions`、`values`、`outputs`*、`rules`、`effects`（`*` 表示必需）。

| 元素 | 关键属性 | 子元素 |
| --- | --- | --- |
| `config-dsl` | `version`、`target-version`、`locales`、`default-locale` | 顶层区块 |
| `ui` | `title`、`brand`、`mark`、`eyebrow`、`description`、`export-hint`、`mode-field`、`format-field` | `section`、`notice` |
| `section` | `name`、`label`、`detail`、`collapsed`、`when` | `notice` |
| `notice` | `text`、`when` | — |
| `strings` | — | `locale` |
| `locale` | `code` | `entry` |
| `entry` | `name`、`text` | — |
| `field` | `name`、`type`、`default`、`label`、`placeholder`、`hint`、`section`、`widget`、`when`、`rule`、`generator`、`bytes` | `option` |
| `option` | `value`、`label`、`description` | — |
| `collection` | `name`、`initial-items`、`label`、`section`、`hint`、`add-label`、`generate-label`、`min-items`、`selected-by`、`all-when`、`select-when`、`when` | `field` |
| `condition` | `name` | 条件元素 |
| `value` | `name` | 值元素 |
| `validator` | `name`、`kind`、`message`、`min`、`max`、`transform`、`nonblank` | — |
| `assert` / `unique` | `key`、`message`、`when`、`collection` | 条件元素 / 值元素 |
| `reset` | `on`、`target` | — |
| `outputs` | — | 输出元素 |
| `object` | `name`、`when`、`secret`、`label`、`filename`、`command`、`description` | 输出元素 |
| `list` | `name`、`when`、`secret`、`from`、`where-field`、`equals`、`equals-from`、`omit-empty`、`description` | 1 个未命名输出元素 |
| `record` | `name`、`when`、`secret`、`from`、`key`、`key-transform`、`omit-empty`、`description` | 1 个未命名输出元素 |
| `string` / `boolean` / `integer` / `enum` | `name`、`when`、`secret`、`from`/`ref`/`value`、`transform`、`unit`、`options`、`description` | 至多 1 个值元素 |
