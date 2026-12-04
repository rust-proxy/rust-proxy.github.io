//! Static XML configuration descriptions, deserialized with Serde. No callbacks or scripts.
mod metadata;
mod parser;
mod preview;
mod rules;
mod wire;
mod xml;
use std::{
	collections::{BTreeMap, BTreeSet},
	fmt,
	net::IpAddr,
};

pub use metadata::{Export, Generator, Notice, Section, Ui};
pub use preview::PreviewLine;
pub(crate) use rules::Membership;
use serde_json::{Map, Value};

use crate::messages;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectionMode {
	Strict,
	Preview,
}

/// Display-only substitute for invalid input values in the preview. Never exported.
pub const PLACEHOLDER: &str = "<placeholder>";

/// Prefix marking a display string that references the schema string pool.
pub const STRING_REF_PREFIX: &str = "@string/";

/// A display string is either a literal (default locale only) or a pool reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Text {
	Lit(String),
	Ref(String),
}
impl Text {
	pub fn from_attr(value: &str) -> Self {
		match value.strip_prefix(STRING_REF_PREFIX) {
			Some(id) => Self::Ref(id.to_owned()),
			None => Self::Lit(value.to_owned()),
		}
	}
	pub fn reference(&self) -> Option<&str> {
		match self {
			Self::Ref(id) => Some(id),
			Self::Lit(_) => None,
		}
	}
}
impl Default for Text {
	fn default() -> Self {
		Self::Lit(String::new())
	}
}
impl From<&str> for Text {
	fn from(value: &str) -> Self {
		Self::Lit(value.to_owned())
	}
}
impl From<String> for Text {
	fn from(value: String) -> Self {
		Self::Lit(value)
	}
}

/// One string pool entry resolved across every declared locale.
#[derive(Debug, Clone, Default)]
pub struct Localized {
	values: BTreeMap<String, String>,
}
impl Localized {
	pub fn insert(&mut self, locale: &str, text: String) -> Option<String> {
		self.values.insert(locale.to_owned(), text)
	}
	pub fn get(&self, locale: &str) -> Option<&str> {
		self.values.get(locale).map(String::as_str)
	}
}

/// Schema-local string pool. Display text is referenced by stable id and resolved per locale;
/// unresolved ids fall back to the Rust built-in catalog in [`crate::messages`].
#[derive(Debug, Clone, Default)]
pub struct StringPool {
	pub default_locale: String,
	pub locales: Vec<String>,
	entries: BTreeMap<String, Localized>,
}
impl StringPool {
	pub fn contains(&self, id: &str) -> bool {
		self.entries.contains_key(id)
	}
	pub fn insert(&mut self, locale: &str, id: &str, text: String) -> Option<String> {
		self.entries.entry(id.to_owned()).or_default().insert(locale, text)
	}
	pub fn resolve(&self, id: &str, locale: &str) -> Option<&str> {
		let entry = self.entries.get(id)?;
		entry.get(locale).or_else(|| entry.get(&self.default_locale))
	}
	/// First entry missing the default locale, if any: translations may be incomplete but the
	/// fallback locale must define every string.
	pub fn lacks_default(&self) -> Option<&str> {
		self.entries
			.iter()
			.find(|(_, entry)| entry.get(&self.default_locale).is_none())
			.map(|(id, _)| id.as_str())
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DslError(pub String);
impl fmt::Display for DslError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "配置描述错误：{}", self.0)
	}
}
impl std::error::Error for DslError {}

#[derive(Debug, Clone)]
struct Element {
	tag: String,
	attrs: BTreeMap<String, String>,
	children: Vec<Element>,
	line: usize,
	column: usize,
}
impl Element {
	fn attr(&self, key: &str) -> Option<&str> {
		self.attrs.get(key).map(String::as_str)
	}
	fn error(&self, message: &str) -> DslError {
		DslError(format!("{}:{} <{}> {message}", self.line, self.column, self.tag))
	}
	fn required(&self, key: &str) -> Result<&str, DslError> {
		self.attr(key).ok_or_else(|| self.error(&format!("缺少属性 {key}")))
	}
	fn single(&self) -> Result<&Element, DslError> {
		if self.children.len() != 1 {
			return Err(self.error("需要且只能有一个子元素"));
		}
		Ok(&self.children[0])
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
	Text,
	Password,
	Number,
	Email,
	Toggle,
	Select,
}
#[derive(Debug, Clone)]
pub struct InputField {
	pub key: String,
	pub label: Text,
	pub placeholder: Text,
	pub hint: Text,
	pub section: String,
	pub kind: InputKind,
	pub options: Vec<(String, Text)>,
	pub option_descriptions: BTreeMap<String, Text>,
	pub rule: String,
	pub generator: Option<Generator>,
	default: Value,
	when: Option<String>,
}
impl InputField {
	pub fn read_value(&self, row: &Value) -> String {
		row.get(&self.key).map(scalar_text).unwrap_or_default()
	}
	pub fn write_value(&self, row: &mut Value, text: &str) -> bool {
		let value = match &self.default {
			Value::Bool(_) => match text.parse::<bool>() {
				Ok(v) => Value::Bool(v),
				Err(_) => return false,
			},
			Value::Number(_) => match text.parse::<u64>() {
				Ok(v) => v.into(),
				Err(_) => return false,
			},
			_ => Value::String(text.into()),
		};
		if let Some(row) = row.as_object_mut() {
			row.insert(self.key.clone(), value);
			true
		} else {
			false
		}
	}
	pub fn visible_in(&self, doc: &Document, root: &Value, row: &Value) -> Result<bool, DslError> {
		match &self.when {
			Some(name) => doc.condition(name, root, row),
			None => Ok(true),
		}
	}
}
#[derive(Debug, Clone)]
pub struct Collection {
	pub name: String,
	pub fields: Vec<InputField>,
	pub label: Text,
	pub section: String,
	pub hint: Text,
	pub add_label: Text,
	pub generate_label: Text,
	pub min_items: usize,
	pub selected_by: Option<String>,
	pub all_when: Option<String>,
	pub select_when: Option<String>,
	initial_items: usize,
	when: Option<String>,
}
impl Collection {
	pub fn visible_in(&self, doc: &Document, root: &Value) -> Result<bool, DslError> {
		match &self.when {
			Some(name) => doc.condition(name, root, root),
			None => Ok(true),
		}
	}
}

#[derive(Debug, Clone)]
pub struct Document {
	pub target_version: String,
	pub ui: Ui,
	pub exports: Vec<Export>,
	pub pool: StringPool,
	pub locales: Vec<String>,
	pub default_locale: String,
	validators: BTreeMap<String, Element>,
	rules: Vec<Element>,
	resets: Vec<(String, String)>,
	pub fields: Vec<InputField>,
	pub collections: Vec<Collection>,
	conditions: BTreeMap<String, Element>,
	values: BTreeMap<String, Element>,
	outputs: Element,
}
impl Document {
	pub fn parse(source: &str) -> Result<Self, DslError> {
		parser::parse(source)
	}
	/// Resolves a display string for a locale, then the pool default locale, then the built-in
	/// catalog, then the raw id.
	pub fn text(&self, text: &Text, locale: &str) -> String {
		match text {
			Text::Lit(value) => value.clone(),
			Text::Ref(id) => self
				.pool
				.resolve(id, locale)
				.or_else(|| messages::builtin(id, locale, &self.default_locale))
				.unwrap_or(id)
				.to_owned(),
		}
	}
	/// Whether a locale is declared by this description.
	pub fn has_locale(&self, locale: &str) -> bool {
		self.locales.iter().any(|l| l == locale)
	}
	pub fn defaults(&self) -> Value {
		let mut fields = defaults(&self.fields);
		for collection in &self.collections {
			fields.insert(
				collection.name.clone(),
				Value::Array(vec![Value::Object(defaults(&collection.fields)); collection.initial_items]),
			);
		}
		Value::Object(fields)
	}
	pub fn collection_defaults(&self, name: &str) -> Result<Value, DslError> {
		self.collections
			.iter()
			.find(|c| c.name == name)
			.map(|c| Value::Object(defaults(&c.fields)))
			.ok_or_else(|| DslError("未声明的输入集合".into()))
	}
	pub fn condition(&self, name: &str, root: &Value, row: &Value) -> Result<bool, DslError> {
		let node = self.conditions.get(name).ok_or_else(|| DslError("未声明的条件".into()))?;
		self.test(node, root, row)
	}
	pub fn value(&self, name: &str, root: &Value) -> Result<Value, DslError> {
		let node = self.values.get(name).ok_or_else(|| DslError("未声明的值".into()))?;
		self.eval(node, root, root)
	}
	fn visible(&self, node: &Element, root: &Value, row: &Value) -> Result<bool, DslError> {
		match node.attr("when") {
			Some(name) => self.condition(name, root, row),
			None => Ok(true),
		}
	}
	fn test(&self, node: &Element, root: &Value, row: &Value) -> Result<bool, DslError> {
		match node.tag.as_str() {
			"all" => {
				for c in &node.children {
					if !self.test(c, root, row)? {
						return Ok(false);
					}
				}
				Ok(true)
			}
			"any" => {
				for c in &node.children {
					if self.test(c, root, row)? {
						return Ok(true);
					}
				}
				Ok(false)
			}
			"not" => Ok(!self.test(node.single()?, root, row)?),
			"use" => self.condition(node.required("ref")?, root, row),
			"valid" => self.check_validator(node.required("rule")?, &self.source(node, root, row)?),
			"compare" => {
				let left = self.eval(&node.children[0], root, row)?;
				let right = self.eval(&node.children[1], root, row)?;
				match node.required("op")? {
					"ne" => Ok(left != right),
					"gte" => Ok(left.as_u64().zip(right.as_u64()).is_some_and(|(a, b)| a >= b)),
					_ => Err(node.error("未知比较操作")),
				}
			}
			"eq" => {
				let value = self.source(node, root, row)?;
				if !matches!(value, Value::String(_) | Value::Bool(_) | Value::Number(_)) {
					return Err(node.error("比较条件要求标量"));
				}
				Ok(scalar_text(&value) == node.required("value")?)
			}
			"truthy" => self
				.source(node, root, row)?
				.as_bool()
				.ok_or_else(|| node.error("条件要求布尔值")),
			"ip" => Ok(self
				.source(node, root, row)?
				.as_str()
				.ok_or_else(|| node.error("IP 条件要求字符串"))?
				.parse::<IpAddr>()
				.is_ok()),
			_ => Err(node.error("不是条件元素")),
		}
	}
	fn source(&self, node: &Element, root: &Value, row: &Value) -> Result<Value, DslError> {
		if let Some(path) = node.attr("from") {
			return lookup(node, path, root, row).cloned();
		}
		if let Some(name) = node.attr("ref") {
			return self.value(name, root);
		}
		Err(node.error("缺少数据来源"))
	}
	fn eval(&self, node: &Element, root: &Value, row: &Value) -> Result<Value, DslError> {
		if !self.visible(node, root, row)? {
			return Ok(Value::Null);
		}
		let value = match node.tag.as_str() {
			"coalesce" => {
				let mut result = Value::String(String::new());
				for child in &node.children {
					let value = self.eval(child, root, row)?;
					if !value.is_null() && value.as_str() != Some("") {
						result = value;
						break;
					}
				}
				result
			}
			"endpoint" => {
				let host = self.eval(&node.children[0], root, row)?;
				let host = host.as_str().ok_or_else(|| node.error("端点主机必须是字符串"))?;
				let port = self.eval(&node.children[1], root, row)?;
				let port = port
					.as_u64()
					.filter(|p| *p > 0 && *p <= 65535)
					.ok_or_else(|| node.error("端点端口无效"))?;
				if host.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv6()) {
					format!("[{host}]:{port}").into()
				} else {
					format!("{host}:{port}").into()
				}
			}
			"select" => {
				let items = lookup(node, node.required("from")?, root, row)?
					.as_array()
					.ok_or_else(|| node.error("选择来源必须是列表"))?;
				let index = lookup(node, node.required("index")?, root, row)?
					.as_u64()
					.and_then(|v| usize::try_from(v).ok())
					.ok_or_else(|| node.error("选择索引必须是非负整数"))?;
				let selected = items.get(index).ok_or_else(|| node.error("选择索引超出列表范围"))?;
				self.eval(node.single()?, root, selected)?
			}
			_ => {
				if let Some(value) = node.attr("value") {
					match node.tag.as_str() {
						"boolean" => value
							.parse::<bool>()
							.map(Value::Bool)
							.map_err(|_| node.error("布尔常量无效"))?,
						"integer" => value
							.parse::<i64>()
							.map(Value::from)
							.map_err(|_| node.error("整数常量无效"))?,
						_ => Value::String(value.into()),
					}
				} else if node.children.len() == 1 {
					self.eval(node.single()?, root, row)?
				} else {
					self.source(node, root, row)?
				}
			}
		};
		let value = transform(node, value, node.attr("transform"))?;
		if let Some(unit) = node.attr("unit") {
			if !value.is_number() {
				return Err(node.error("单位要求整数来源"));
			}
			return Ok(format!("{}{unit}", scalar_text(&value)).into());
		}
		Ok(value)
	}
	pub fn project(&self, root: &Value) -> Result<Value, DslError> {
		self.output_mode(&self.outputs, root, root, ProjectionMode::Strict)?
			.ok_or_else(|| self.outputs.error("根输出不可省略"))
	}
	/// Best-effort projection for the preview: invalid inputs become [`PLACEHOLDER`] so the
	/// output structure stays visible. Export always uses the strict [`Self::project`].
	pub fn project_preview(&self, root: &Value) -> Option<Value> {
		let state = self.preview_state(root);
		self.output_mode(&self.outputs, &state, &state, ProjectionMode::Preview)
			.ok()
			.flatten()
	}
	/// Replaces values flagged by validation with the placeholder, leaving structural fields
	/// (output format, mode, collection selection) untouched.
	fn preview_state(&self, root: &Value) -> Value {
		let mut state = root.clone();
		let errors = self.validate(root);
		if errors.is_empty() {
			return state;
		}
		let excluded: BTreeSet<&str> = self
			.ui
			.mode_field
			.iter()
			.chain(self.ui.format_field.iter())
			.chain(self.collections.iter().filter_map(|c| c.selected_by.as_ref()))
			.map(String::as_str)
			.collect();
		for path in errors.keys() {
			if let Some((collection, index, key)) = self.row_error_path(path) {
				if excluded.contains(key)
					|| !self
						.collections
						.iter()
						.any(|c| c.name == collection && c.fields.iter().any(|f| f.key == key))
				{
					continue;
				}
				if let Some(object) = state
					.get_mut(collection)
					.and_then(Value::as_array_mut)
					.and_then(|rows| rows.get_mut(index))
					.and_then(Value::as_object_mut)
				{
					object.insert(key.into(), Value::String(PLACEHOLDER.into()));
				}
			} else if !excluded.contains(path.as_str()) && self.fields.iter().any(|f| &f.key == path) {
				state[path.as_str()] = Value::String(PLACEHOLDER.into());
			}
		}
		state
	}
	fn row_error_path<'a>(&self, path: &'a str) -> Option<(&'a str, usize, &'a str)> {
		let mut parts = path.split('.');
		let collection = parts.next()?;
		let index = parts.next()?.parse::<usize>().ok()?;
		let key = parts.next()?;
		if parts.next().is_some() {
			return None;
		}
		Some((collection, index, key))
	}
	/// Renders one top-level output as annotated lines from its declared descriptions.
	pub fn preview_lines(&self, export: &str, value: &Value, format: &str) -> Result<Vec<PreviewLine>, DslError> {
		self.preview_lines_in(export, value, format, &self.default_locale)
	}
	/// Locale-aware variant used by the live session snapshot.
	pub fn preview_lines_in(
		&self,
		export: &str,
		value: &Value,
		format: &str,
		locale: &str,
	) -> Result<Vec<PreviewLine>, DslError> {
		let node = self
			.outputs
			.children
			.iter()
			.find(|candidate| candidate.attr("name") == Some(export))
			.ok_or_else(|| DslError("请选择输出。".into()))?;
		preview::render(node, value, &self.fields, format, self, locale)
	}
	fn output_mode(&self, node: &Element, root: &Value, row: &Value, mode: ProjectionMode) -> Result<Option<Value>, DslError> {
		if !self.visible(node, root, row)? {
			return Ok(None);
		}
		let result = (|| {
			let value = match node.tag.as_str() {
				"outputs" | "object" => {
					let mut output = Map::new();
					for child in &node.children {
						if let Some(value) = self.output_mode(child, root, row, mode)? {
							output.insert(child.required("name")?.into(), value);
						}
					}
					Value::Object(output)
				}
				"list" | "record" => {
					let literal = [row.clone()];
					let rows = if let Some(path) = node.attr("from") {
						lookup(node, path, root, row)?
							.as_array()
							.ok_or_else(|| node.error("集合来源必须是列表"))?
							.as_slice()
					} else {
						&literal
					};
					let mut items = Vec::new();
					let mut record = Map::new();
					for item in rows {
						if let Some(field) = node.attr("where-field") {
							let expected = match (node.attr("equals"), node.attr("equals-from")) {
								(Some(value), _) => value.to_owned(),
								(None, Some(path)) => scalar_text(lookup(node, path, root, row)?),
								(None, None) => return Err(node.error("列表过滤需要比较值")),
							};
							if scalar_text(lookup(node, field, root, item)?) != expected {
								continue;
							}
						}
						if let Some(value) = self.output_mode(node.single()?, root, item, mode)? {
							if node.tag == "record" {
								let key = transform(
									node,
									lookup(node, node.required("key")?, root, item)?.clone(),
									node.attr("key-transform"),
								);
								let key = match key {
									Ok(key) => key,
									Err(_) if mode == ProjectionMode::Preview => Value::String(PLACEHOLDER.into()),
									Err(error) => return Err(error),
								};
								let key = match key.as_str().filter(|s| !s.is_empty()) {
									Some(key) => key.to_owned(),
									None if mode == ProjectionMode::Preview => PLACEHOLDER.into(),
									None => return Err(node.error("映射键必须是非空字符串")),
								};
								if record.contains_key(&key) {
									if mode == ProjectionMode::Preview {
										continue;
									}
									return Err(node.error("映射键在规范化后重复"));
								}
								record.insert(key, value);
							} else {
								items.push(value);
							}
						}
					}
					if node.tag == "record" {
						Value::Object(record)
					} else {
						Value::Array(items)
					}
				}
				_ => match self.eval(node, root, row).and_then(|v| {
					self.scalar_type(node, &v)?;
					Ok(v)
				}) {
					Ok(v) => v,
					Err(_) if mode == ProjectionMode::Preview => Value::String(PLACEHOLDER.into()),
					Err(e) => return Err(e),
				},
			};
			if node.attr("omit-empty") == Some("true")
				&& (value.as_array().is_some_and(Vec::is_empty) || value.as_object().is_some_and(Map::is_empty))
			{
				Ok(None)
			} else {
				Ok(Some(value))
			}
		})();
		result.map_err(|e: DslError| DslError(format!("{}.{}", node.attr("name").unwrap_or("[]"), e.0)))
	}
	fn scalar_type(&self, node: &Element, value: &Value) -> Result<(), DslError> {
		let valid = match node.tag.as_str() {
			"string" => value.is_string(),
			"boolean" => value.is_boolean(),
			"integer" => value.as_i64().is_some(),
			"enum" => value.as_str().is_some_and(|v| {
				self.fields
					.iter()
					.any(|f| Some(f.key.as_str()) == node.attr("options") && f.options.iter().any(|(option, _)| option == v))
			}),
			_ => false,
		};
		if valid {
			Ok(())
		} else {
			Err(node.error("输出类型或枚举值不匹配"))
		}
	}
	pub fn redact(&self, value: &Value) -> Result<Value, DslError> {
		self.redact_node(&self.outputs, value)
	}
	fn redact_node(&self, node: &Element, value: &Value) -> Result<Value, DslError> {
		let result = match node.tag.as_str() {
			"outputs" | "object" => {
				let values = value.as_object().ok_or_else(|| node.error("预览对象类型不匹配"))?;
				let mut result = Map::new();
				for (key, value) in values {
					let child = node
						.children
						.iter()
						.find(|n| n.attr("name") == Some(key))
						.ok_or_else(|| node.error("预览含有未声明的字段"))?;
					result.insert(key.clone(), self.redact_node(child, value)?);
				}
				Value::Object(result)
			}
			"list" => value
				.as_array()
				.ok_or_else(|| node.error("预览列表类型不匹配"))?
				.iter()
				.map(|v| self.redact_node(node.single()?, v))
				.collect::<Result<Vec<_>, _>>()?
				.into(),
			"record" => {
				let mut result = Map::new();
				for (k, v) in value.as_object().ok_or_else(|| node.error("预览映射类型不匹配"))? {
					result.insert(k.clone(), self.redact_node(node.single()?, v)?);
				}
				Value::Object(result)
			}
			_ => {
				if value.as_str() != Some(PLACEHOLDER) {
					self.scalar_type(node, value)?;
				}
				value.clone()
			}
		};
		if node.attr("secret") == Some("true") {
			Ok("••••••••".into())
		} else {
			Ok(result)
		}
	}
}
fn defaults(fields: &[InputField]) -> Map<String, Value> {
	fields.iter().map(|f| (f.key.clone(), f.default.clone())).collect()
}
fn scalar_text(value: &Value) -> String {
	match value {
		Value::String(s) => s.clone(),
		Value::Bool(_) | Value::Number(_) => value.to_string(),
		_ => String::new(),
	}
}
fn lookup<'a>(node: &Element, path: &str, root: &'a Value, row: &'a Value) -> Result<&'a Value, DslError> {
	let mut value = if path.starts_with('/') { root } else { row };
	for part in path.trim_start_matches('/').split('/') {
		value = value.get(part).ok_or_else(|| node.error("来源字段不存在"))?;
	}
	Ok(value)
}
fn transform(node: &Element, mut value: Value, transforms: Option<&str>) -> Result<Value, DslError> {
	for op in transforms.unwrap_or_default().split_whitespace() {
		let text = value.as_str().ok_or_else(|| node.error("转换要求字符串来源"))?;
		value = match op {
			"trim" => text.trim().into(),
			"lowercase" => text.to_lowercase().into(),
			"unbracket" => text
				.strip_prefix('[')
				.and_then(|v| v.strip_suffix(']'))
				.unwrap_or(text)
				.into(),
			"socket" => crate::validation::endpoint(text, true)
				.map(|(host, port)| {
					format!("{}:{port}", host.parse::<IpAddr>().map(|ip| ip.to_string()).unwrap_or(host)).into()
				})
				.ok_or_else(|| node.error("端点转换失败"))?,
			"port" => crate::validation::endpoint(text, true)
				.map(|(_, port)| Value::from(port))
				.ok_or_else(|| node.error("端点转换失败"))?,
			"integer" => {
				if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
					return Err(node.error("整数转换失败"));
				}
				text.parse::<u64>().map(Value::from).map_err(|_| node.error("整数溢出"))?
			}
			_ => return Err(node.error("未知转换")),
		};
	}
	Ok(value)
}
