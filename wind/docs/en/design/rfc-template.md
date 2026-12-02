# [Document Title]

- **Document**: [RFC Number or Draft Name]
- **Category**: [Standards Track | Informational | Experimental | Best Current Practice]
- **Author**: [Author Name]

*This is the English RFC template for drafting new Wind specifications; see [简体中文](/wind/zh/design/rfc-template/) for the Chinese drafting template.*

## Status of This Memo

[Insert appropriate status boilerplate here. For example:]
This document specifies an informational protocol or internal design within the Wind workspace. It is not an Internet Standard.

## Abstract

[A concise summary of the document's purpose and content. Usually 1–2 paragraphs explaining what the protocol or mechanism does and what problem it solves.]

## 1. Introduction

[Provide the context, motivation, and high-level overview of the protocol or system being defined. Explain why this specification is necessary and what it aims to achieve.]

## 2. Conventions and Terminology

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this document are to be interpreted as described in BCP 14 [RFC2119] [RFC8174] when, and only when, they appear in all capitals, as shown here.

- **[Term 1]**: [Definition]
- **[Term 2]**: [Definition]

## 3. Protocol Overview

[Describe the general operation of the protocol. Use subsections as needed to break down complex workflows, state machines, or lifecycle events.]

### 3.1. Subsection

[Detailed explanation of a specific part of the protocol operation.]

## 4. Message Format

[Define the structure of messages, packets, or frames. ASCII diagrams are recommended for binary wire formats to clearly show byte and bit boundaries.]

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|    Field 1    |    Field 2    |            Field 3            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                            Field 4                            |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **`Field 1` (1B)**: [Description, data type, and constraints.]
- **`Field 2` (1B)**: [Description, data type, and constraints.]
- **`Field 3` (2B)**: [Description, data type, and constraints.]
- **`Field 4` (4B)**: [Description, data type, and constraints.]

## 5. Security Considerations

[Discuss the security implications, threat model, mitigations, and explicit assumptions (such as reliance on TLS/QUIC).]

## 6. IANA Considerations

[Specify any required IANA actions, or state: "This document has no IANA actions."]

## 7. References

### 7.1. Normative References

- **[RFC2119]** Bradner, S., "Key words for use in RFCs to Indicate Requirement Levels", BCP 14, RFC 2119, March 1997.
- **[RFC8174]** Leiba, B., "Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words", BCP 14, RFC 8174, May 2017.

### 7.2. Informative References

- **[Reference Name]** [Author, Title, Date/Link]

## Appendix A. [Optional Appendix Title]

[Include supplementary material such as encoding examples, test vectors, or implementation checklists.]
