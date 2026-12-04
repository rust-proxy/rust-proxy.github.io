# 配置描述 DSL

编辑器使用 **Config DSL v6**。`schema/schemas.txt` 注册默认构建内嵌的应用级 schema；每行格式为 `name | <locale>:标签（可多列） | XML`。当前 `tuic-server.xml` 与 `tuic-client.xml` 分别定义 TUIC 服务端和客户端，`clash-rs.xml` 定义 clash-rs 客户端配置。品牌、版本、链接、字段、集合、默认值、校验、联动、提示、启动命令及输出结构均在 XML 中。Rust 实现通用注册、XML 解释器、编辑状态、表单视图、随机字节编码和序列化；Svelte 渲染通用控件。两者都不认识服务端、客户端或 TUIC 配置字段。

v6 新增根属性 `locales`/`default-locale` 与顶层 `strings` 字符串池：`<strings><locale code="…"><entry name="…" text="…"/></locale></strings>`，展示属性用 `@string/<name>` 引用，缺失语言回退默认语言；以 `builtin.` 开头的 id 保留给框架文案，XML 可覆盖。配置值、`default`、枚举 `value`、`filename`、`command`、条件与路径从不本地化。v5 及更早的 XML 需迁移到 `version="6"`。

v5 把逐行说明并入 `outputs` 节点和枚举选项并移除 `config-desc`，旧 XML 需要迁移；已生成的 TUIC 配置保持兼容。测试目录中的旧版类型和期望输出仅用于 TUIC 回归验证，不编译进应用。

## 更换描述

默认构建嵌入 `schema/schemas.txt` 列出的全部 XML。清单每行是 `schema-id | 显示名称 | XML 文件名`；ID 只允许小写 ASCII 字母、数字和连字符，顺序决定默认项。新增 `wind` 等应用时添加独立 XML 和一行清单项即可。浏览器只接受已注册 ID，不读取 URL 指定的文件或网络配置。可使用 `CONFIG_SCHEMA` 选择一份独立 XML 进行复用测试，路径相对 `config-studio/`，也支持绝对路径。库调用不依赖嵌入文件：`Document::parse(xml)` → `State::new(&document)` → `model::build_configs(&document, &state.data)`。

```powershell
$env:CONFIG_SCHEMA = 'schema/example.xml'
try {
    npm run build --prefix config-studio -- --outDir ../.cache/generic-site
    npm run test:generic --prefix tests/config-studio
} finally {
    Remove-Item Env:CONFIG_SCHEMA
    npm run wasm --prefix config-studio
}
```

`schema/example.xml` 是不含 TUIC 字段的任务清单示例，具有不同的品牌、输入名、集合、三个输出和导出命令。相同 Rust/Svelte 代码直接呈现它，不需要增加分支或修改 HTML。环境变量变更和选中文件变更均会触发 Cargo 重新嵌入；这是构建时切换，网页不下载外部 XML、不读取网络配置。上面的 `--outDir` 相对 `config-studio/`，保留默认 `dist/` 和组合站点产物；最后重新生成默认 `pkg/`，避免后续 Vite 开发会话继续使用示例 WASM。

Svelte 通过 WASM `Engine` 提交 `set`、`set-row`、`add`、`remove`、`generate` 和 `generate-row` 操作。Rust `Session` 统一处理状态和 XML 联动，再返回已计算可见性、错误及预览的显示快照。前端不接收条件表达式，也不解释 DSL。集合行以独立字符串标识作为 Svelte 的 keyed each 键，业务字段 `id` 不受影响；复制下载另行请求原始导出文本。校验不通过时预览不再隐藏：无效输入值在预览中显示为 `<placeholder>`，并保留警告；导出仍走严格投影，校验通过前复制和下载保持禁用。此界面重构不改变 DSL v6 语法。前端 chrome 文案用 [Paraglide JS](https://paraglidejs.com/)（inlang）编译为类型安全的消息函数：`project.inlang/settings.json`、`messages/{zh-CN,en}.json`、生成目录 `ui/paraglide/`（被忽略）；`vite.config.js` 注册 `paraglideVitePlugin`，`ui/state/locale.svelte.ts` 在启动时用 `overwriteGetLocale` 固定当前语言，切换语言写 URL `lang` 后整页重载（允许丢失内存中的输入）。产品文案来自 XML 字符串池，与前端目录互不重叠。

前端采用分区目录、卡片表单和固定预览组成的响应式工作台。宽屏显示三栏，中等宽度将目录收为分区选择器，小屏幕通过“编辑配置／预览与导出”切换并保留各自滚动位置和表单状态。目录高亮当前分区并显示可见字段错误数；查找配置项仅匹配当前可见字段的标签、说明和路径，不索引输入值。目录与搜索操作会展开目标分区并移动键盘焦点；错误列表会先切回编辑视图，再展开字段所在分区并定位输入框。集合新增后聚焦新行，删除后聚焦相邻可见行。主题和展开状态仅存在于当前页面，不持久化。

前端代码按职责分层：`ui/bridge/` 只负责 WASM `Engine` 生命周期与 JSON 边界；`ui/state/` 提供 `SessionStore`（会话、命令与派生选择器）、`WorkbenchStore`（分栏、滚动位置与跨栏导航）、`ThemeStore`、`ViewportStore`、URL 同步和 Svelte context；`ui/lib/` 提供 DOM 焦点/下载与 Prism 高亮工具；`ui/components/` 渲染 `AppHeader`、`SectionNav`、`FieldSearch`、`FormSection`、`FieldControl`、`CollectionEditor`/`CollectionRow`、`PreviewPanel`、`PreviewDocument`、`ExportActions` 和 `Notices`。组件通过 context 读取 `SessionStore`，不再逐层传递控制器。组件样式用 Svelte 原生 `<style>`（scoped）写在各自文件内，类名采用 BEM，跨组件的字段与按钮基元集中在 `ui/styles/primitives.css`；`ui/styles/theme.css` 内嵌 Catppuccin（MIT）的 Latte／Frappé／Macchiato／Mocha 四套 flavor 的 `--ctp-*` 原始调色板，并映射为语义 `--color-*`／`--syntax-*` 令牌，`base.css` 只保留元素基样式与启动占位。主题由 `ThemeStore` 注册表驱动，新增主题只需一条注册项和一个 `[data-theme]` 调色板块；无新增运行时依赖。前端测试分两层：`ui/**/*.spec.ts` 用 Vitest + jsdom 覆盖桥接、状态与工具模块；`ui/**/*.browser.spec.ts` 用 Vitest Browser Mode（Playwright provider，Chromium + Firefox）在真实浏览器里渲染 `ui/testing/` 下的 harness 并以真实 WASM 驱动 `FieldControl`、`CollectionEditor`、`PreviewDocument` 等组件，`npm run test:browser` 运行（需先 `npm run wasm`）。跨浏览器端到端回归在 `tests/config-studio/e2e/` 下用 Playwright Test 驱动（见仓库根 `AGENTS.md`）。`tests/decoupled.rs` 的无产品标识检查覆盖全部生产前端文件。

## 编辑器状态与回归入口

| 状态 | 归属与转换 | 回归入口 |
| --- | --- | --- |
| 启动与关闭 | `ui/main.ts` 等待 WASM、挂载应用。挂载失败或热替换时按相反顺序释放已取得的资源。 | 浏览器端到端测试的 `waitReady` |
| 方案与快照 | `SessionStore` 取得新方案的首个快照后才替换旧引擎。随机初始化失败时仍可编辑。后续快照读取失败会清空预览并暂停导出，下次读取成功后恢复。关闭为终态。 | `ui/state/session.spec.ts` |
| 编辑与集合 | Rust `Session::dispatch` 原子提交字段、联动重置与行操作。`schema::State` 管理行标识和选择索引。`Membership` 决定能否增删，行内字段可见性由 XML 单独控制。 | `tests/session.rs`、`tests/decoupled.rs` |
| 预览与导出 | `Session::selected` 将输出偏好解析为当前可见输出。`ProjectionMode` 区分严格投影和占位预览。显示密码只影响预览。 | `tests/session.rs`、`tests/xml_dsl.rs` |
| 复制与反馈 | `SessionStore.copy` 一次只允许一次剪贴板写入。等待期间发生编辑、下载或方案切换时，保留较新操作的提示。 | `ui/state/session.spec.ts`、`../tests/config-studio/e2e/editor.spec.ts` |
| 布局与焦点 | `ViewportStore` 区分窄、中、宽屏。`WorkbenchStore` 保存各栏滚动位置，渲染后只执行最近的导航请求。切换方案会重置导航。集合增删后的焦点使用稳定行标识。 | `ui/state/workbench.spec.ts`、`ui/components/CollectionEditor.browser.spec.ts` |
| 局部视图 | 主题取注册表中的单个值，语言随页面加载固定。搜索结果从查询和可见字段派生。分区展开由原生 `details` 管理，目录高亮来自可见位置，行提示随焦点、悬停和取消事件更新。 | `ui/state/theme.spec.ts`、`ui/components/PreviewDocument.browser.spec.ts`、端到端测试 |
| 描述解析 | `dsl/xml.rs` 跟踪根元素之前、内部和结束后的状态。`dsl/parser.rs` 区分依赖图中正在访问和已完成的定义。 | `tests/xml_dsl.rs` |

## DSL 概要

描述文件为 `config-dsl version="6"`。顶层区块：`ui`、`strings`、`validators`、`inputs`（必需）、`conditions`、`values`、`outputs`（必需）、`rules`、`effects`；每个区块至多一个，顺序无关。逐行预览说明直接声明在 `outputs` 节点和枚举 `option` 的 `description` 上，是展示元数据，不参与投影、校验、脱敏或导出。

完整的元素、属性、默认值、约束与示例见 [`../wind/docs/zh/design/config-dsl.md`](../wind/docs/zh/design/config-dsl.md)（英文版 [`../wind/docs/en/design/config-dsl.md`](../wind/docs/en/design/config-dsl.md)，发布地址 <https://rust-proxy.github.io/wind/zh/design/config-dsl/> 与 <https://rust-proxy.github.io/wind/en/design/config-dsl/>）。

维护规则：

- 产品信息只写进 XML；只有新增通用表达能力或控件才修改 Rust，并用 `schema/example.xml` 和通用测试验证。
- `description` 必须与 `outputs` 结构一致；没有说明的输出行不显示提示。
- 不引入脚本、网络查询或可执行表达式；XML 子集与资源上限由 `dsl/xml.rs` 检查。

## 解析边界与维护

`dsl/xml.rs` 检查 XML 子集和资源上限；`dsl/wire.rs` 使用 quick-xml + Serde 反序列化；`dsl/parser.rs` 与 `dsl/metadata.rs` 检查结构及引用；`dsl/rules.rs` 解释校验和联动；`dsl.rs` 投影、脱敏；`dsl/preview.rs` 沿输出结构生成带说明的预览行；`schema.rs` 处理嵌入描述和通用页面状态。

支持单双引号、配对/自闭合标签、注释、五种标准实体和字符引用。不支持 BOM、XML 声明、DTD、外部实体、命名空间、处理指令、CDATA 或混合文本。属性空白按解码结果保留。大小上限 1 MiB，最大元素深度 64，在递归反序列化前检查。未知标签/属性、非法默认值、重复名称、未声明引用、循环条件/值依赖、错误界面绑定和随机生成参数会被拒绝。v6 额外校验字符串池：语言标记合法且不与根 `locales` 冲突、同一语言内 `entry` 名唯一、被引用的 `@string/<id>` 在默认语言存在（其余语言回退）。错误带位置或路径，不回显输入值。

新增目标应用的信息时编辑 XML；新增通用表达能力或控件才修改 Rust，并用 `schema/example.xml` 和通用测试验证。运行 README 中的测试、两种目标的 Clippy、格式化、三格式往返及浏览器回归。TUIC 解析测试只作为独立兼容性检查，编辑器构建不依赖相邻 TUIC 仓库。
