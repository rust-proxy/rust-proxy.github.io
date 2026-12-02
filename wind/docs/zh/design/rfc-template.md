# RFC 规范撰写模板

本页用于起草新的 Wind 协议或设计规范。英文版规范模板见 [English](/wind/en/design/rfc-template/)；撰写中文规范时，请保持与英文版一致的章节编号、BCP 14 要求级别与技术常数，并在“约定与术语”节中统一映射规范词。

```markdown
# [文档标题]

- **文档标识**：[规范编号或草案名]
- **类别**：[Standards Track | Informational | Experimental | Best Current Practice]
- **英文版本**：[English](/wind/en/protocols/<name>/)

## 备忘录状态

说明本文档的定位（例如工作区内部规范或资料性协议整理，而非互联网标准）以及对应的规范性实现 crate。

## 摘要

用 1–2 段简洁概括协议或设计要解决的问题、核心机制及本文档覆盖的范围。

## 1. 引言

给出背景动机、设计目标与高层概览。

## 2. 约定与术语

本文档中的中文规范词“必须”、“禁止”、“要求”、“应该”、“不应该”、“建议”、“不建议”、“可以”和“可选”按 BCP 14 [RFC2119] [RFC8174] 解释。

- **[术语 1]**：定义。
- **[术语 2]**：定义。

## 3. 架构与流程

描述分层模型、连接生命周期、状态转换与交互步骤。

## 4. 消息格式

使用等宽 ASCII 字节图与字段表定义二进制线格式、字节序及约束。

## 5. 安全考量

讨论威胁模型、加密依赖、认证边界、DoS 缓解措施与显式前提假设。

## 6. 参考资料

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.

## 附录 A. 编码示例与实现检查表

补充十六进制测试向量或实现自查清单。
```
