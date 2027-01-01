//! `knowledge.doc_json` (DATABASE.md). Origin: user, dictionary, document, diagram, fk, inferred, ai-draft.

use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KnowledgeModel {
    pub dialect: String,
    pub description: String,
    pub tables: Vec<TableInfo>,
    pub joins: Vec<JoinInfo>,
    pub glossary: Vec<GlossaryTerm>,
    /// Not written when empty, so a document without views reads and writes as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<ViewInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TableInfo {
    pub schema: String,
    pub name: String,
    pub meaning: String,
    pub usage: String,
    pub excluded: bool,
    pub origin: String,
    /// The uploaded file or schema file the text came from; empty when a person typed it or it is not known. Not
    /// written when empty, so a document from before reads and writes as it was. Never written into a prompt.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    pub columns: Vec<ColumnInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ColumnInfo {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub pk: bool,
    pub meaning: String,
    pub values: Values,
    pub excluded: bool,
    pub origin: String,
    /// The uploaded file or schema file the text came from; empty when a person typed it or it is not known. Not
    /// written when empty, so a document from before reads and writes as it was. Never written into a prompt.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JoinInfo {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub origin: String,
    pub confirmed: bool,
    /// A person marked the join wrong: it is not sent to the model and not used to pick tables. SQL that uses it is
    /// not refused. Not written when false, so a document from before reads and writes as it was.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub excluded: bool,
    /// The uploaded file or schema file the text came from; empty when a person typed it or it is not known. Not
    /// written when empty, so a document from before reads and writes as it was. Never written into a prompt.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

impl Default for JoinInfo {
    fn default() -> Self {
        Self {
            from: String::new(),
            to: String::new(),
            kind: "many-to-one".into(),
            origin: String::new(),
            confirmed: false,
            excluded: false,
            file: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub term: String,
    pub meaning: String,
    pub origin: String,
    /// The uploaded file or schema file the text came from; empty when a person typed it or it is not known. Not
    /// written when empty, so a document from before reads and writes as it was. Never written into a prompt.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
}

/// A virtual view (PLAN.md 11.3, step 4): a named `SELECT` a person wrote, offered to the model like a table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewInfo {
    pub name: String,
    pub meaning: String,
    /// Hostile text, like model SQL: only the guard's printed text of it may run.
    pub sql: String,
    pub columns: Vec<ViewColumn>,
    pub notes: Vec<String>,
    pub confirmed: bool,
    /// `user` or `dictionary`.
    pub origin: String,
    /// The guard's printed text of the last good check; empty before one.
    pub checked: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub meaning: String,
}

/// A column's coded values and what they mean, in the order they were written (the prompt lists them so).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values(Vec<(String, String)>);

impl Values {
    /// A known key keeps its place and takes the new meaning.
    pub fn insert(&mut self, key: String, meaning: String) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = meaning,
            None => self.0.push((key, meaning)),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for Values {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.iter())
    }
}

impl<'de> Deserialize<'de> for Values {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Values;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object of value meanings")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Values, A::Error> {
                let mut values = Values::default();
                while let Some((key, meaning)) = map.next_entry()? {
                    values.insert(key, meaning);
                }
                Ok(values)
            }
        }
        deserializer.deserialize_map(Entries)
    }
}
