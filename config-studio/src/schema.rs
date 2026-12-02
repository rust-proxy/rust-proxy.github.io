//! Optional embedded application description; all engine APIs accept any Document.
use std::{collections::BTreeMap, sync::OnceLock};

use serde::Serialize;
use serde_json::Value;

use crate::dsl::{Document, DslError, Membership, Text};
pub use crate::dsl::{InputField, InputKind};

include!(concat!(env!("OUT_DIR"), "/embedded_schemas.rs"));

/// One embedded application description with its selector labels per locale.
#[derive(Serialize)]
pub struct SchemaInfo {
	pub name: &'static str,
	pub labels: Vec<(&'static str, &'static str)>,
	pub locales: Vec<String>,
	pub default_locale: String,
}

fn documents() -> Result<&'static [Document], DslError> {
	static DOCUMENTS: OnceLock<Result<Vec<Document>, DslError>> = OnceLock::new();
	DOCUMENTS
		.get_or_init(|| SOURCES.iter().map(|(_, _, source)| Document::parse(source)).collect())
		.as_deref()
		.map_err(Clone::clone)
}

pub fn schemas() -> Result<Vec<SchemaInfo>, DslError> {
	let docs = documents()?;
	Ok(SOURCES
		.iter()
		.zip(docs)
		.map(|((name, labels, _), doc)| SchemaInfo {
			name,
			labels: labels.to_vec(),
			locales: doc.locales.clone(),
			default_locale: doc.default_locale.clone(),
		})
		.collect())
}

pub fn document_for(name: &str) -> Result<&'static Document, DslError> {
	let index = SOURCES
		.iter()
		.position(|(candidate, _, _)| *candidate == name)
		.ok_or_else(|| DslError("配置方案不存在".into()))?;
	documents()?.get(index).ok_or_else(|| DslError("配置方案不存在".into()))
}

pub fn document() -> Result<&'static Document, DslError> {
	documents()?.first().ok_or_else(|| DslError("没有可用的配置方案".into()))
}
pub fn input_fields() -> &'static [InputField] {
	document().map(|d| d.fields.as_slice()).unwrap_or_default()
}
pub fn options(name: &str) -> &'static [(String, Text)] {
	input_fields()
		.iter()
		.find(|f| f.key == name)
		.map(|f| f.options.as_slice())
		.unwrap_or_default()
}

/// UI identity is separate from input data: user schemas may freely use a field named id.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
	pub data: Value,
	ids: BTreeMap<String, Vec<u64>>,
	next_id: u64,
}
impl State {
	pub fn new(doc: &Document) -> Self {
		let mut state = Self {
			data: doc.defaults(),
			ids: BTreeMap::new(),
			next_id: 0,
		};
		for c in &doc.collections {
			let count = state.data[&c.name].as_array().map_or(0, Vec::len);
			let ids = (0..count)
				.map(|_| {
					let id = state.next_id;
					state.next_id += 1;
					id
				})
				.collect();
			state.ids.insert(c.name.clone(), ids);
		}
		state
	}
	pub fn rows(&self, name: &str) -> Vec<u64> {
		self.ids.get(name).cloned().unwrap_or_default()
	}
	pub fn index(&self, name: &str, id: u64) -> Option<usize> {
		self.ids.get(name)?.iter().position(|v| *v == id)
	}
	pub fn row(&self, name: &str, id: u64) -> Option<&Value> {
		self.data.get(name)?.get(self.index(name, id)?)
	}
	pub fn row_mut(&mut self, name: &str, id: u64) -> Option<&mut Value> {
		let i = self.index(name, id)?;
		self.data.get_mut(name)?.get_mut(i)
	}
	pub fn add(&mut self, doc: &Document, name: &str) -> Result<u64, DslError> {
		let collection = doc
			.collections
			.iter()
			.find(|c| c.name == name)
			.ok_or_else(|| DslError("输入集合不存在".into()))?;
		if !collection.visible_in(doc, &self.data)? || collection.membership(doc, &self.data) == Membership::Fixed {
			return Err(DslError("当前集合不可添加项目".into()));
		}
		let row = doc.collection_defaults(name)?;
		let rows = self
			.data
			.get_mut(name)
			.and_then(Value::as_array_mut)
			.ok_or_else(|| DslError("输入集合不存在".into()))?;
		let id = self.next_id;
		self.next_id += 1;
		rows.push(row);
		self.ids.entry(name.into()).or_default().push(id);
		Ok(id)
	}
	pub fn remove(&mut self, doc: &Document, name: &str, id: u64) -> bool {
		let Some(c) = doc.collections.iter().find(|c| c.name == name) else {
			return false;
		};
		if c.membership(doc, &self.data) != Membership::AddAndRemove {
			return false;
		}
		let Some(i) = self.index(name, id) else {
			return false;
		};
		let Some(rows) = self.data.get_mut(name).and_then(Value::as_array_mut) else {
			return false;
		};
		rows.remove(i);
		if let Some(ids) = self.ids.get_mut(name) {
			ids.remove(i);
		}
		if let Some(key) = &c.selected_by
			&& let Some(selected) = self.data[key].as_u64()
		{
			self.data[key] = if selected == i as u64 {
				0
			} else if selected > i as u64 {
				selected - 1
			} else {
				selected
			}
			.into();
		}
		true
	}
}
