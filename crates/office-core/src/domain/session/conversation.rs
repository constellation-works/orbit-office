//! Conversation sources parsed for the brief.
use serde_json::Value;

use crate::Result;
use crate::domain::knowledge::frontmatter;
use crate::domain::metrics::metadata;
use crate::domain::source::LibraryText;

use super::entry::{Entry, entries};
use super::handoff;
use super::helpers::{markdown, optional_text, text, time_key};
use super::item::Item;

pub(crate) struct Conversation {
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) title: String,
    pub(crate) time: String,
    pub(crate) log: Vec<Entry>,
    pub(crate) project: Option<String>,
}

impl Conversation {
    pub(crate) fn item(&self, entry: &Entry) -> Item {
        // conversations() validates the effective entries before projection.
        let structured_handoff = (entry.kind == "handoff")
            .then(|| handoff::decode(&entry.text).ok().flatten())
            .flatten();
        let legacy = (entry.kind == "handoff" && structured_handoff.is_none()).then_some(true);
        let text = structured_handoff
            .as_ref()
            .map_or_else(|| entry.text.clone(), |h| handoff::render(&entry.text, h));
        Item {
            id: format!("{}#L{}", self.id, entry.line),
            link: format!("{}#L{}", self.path, entry.line),
            text,
            time: Some(entry.time.clone()),
            entry_kind: Some(entry.kind.clone()),
            status: None,
            template: None,
            workspace: None,
            corrected: entry.corrected.then_some(true),
            by: entry.by.clone(),
            structured_handoff,
            legacy,
        }
    }
    pub(crate) fn reference(&self) -> Item {
        Item {
            id: self.id.clone(),
            link: self.path.clone(),
            text: self.title.clone(),
            time: Some(self.time.clone()),
            entry_kind: None,
            status: None,
            template: None,
            workspace: None,
            corrected: None,
            by: None,
            structured_handoff: None,
            legacy: None,
        }
    }
}

pub(crate) fn conversations(files: &[LibraryText]) -> Result<Vec<Conversation>> {
    let mut result = Vec::new();
    for file in files {
        let raw = markdown(file)?;
        let fields = Value::Object(metadata(raw)?);
        if text(&fields, "kind")? != "conversation" {
            continue;
        }
        let (_, body) = frontmatter::split(raw)?;
        let log = crate::domain::source::conversation::corrections::effective_entries(body)?;
        let mut time = text(&fields, "captured_at")?.to_string();
        let mut key = time_key(&time)?;
        // Activity includes correction/removal audit records even when the
        // effective evidence is empty or retains an older timestamp.
        for entry in entries(body)? {
            let next = time_key(&entry.time)?;
            if next >= key {
                time.clone_from(&entry.time);
                key = next;
            }
        }
        result.push(Conversation {
            id: text(&fields, "id")?.into(),
            title: text(&fields, "title")?.into(),
            path: file.path.clone(),
            time,
            log,
            project: optional_text(&fields, "project")?,
        });
    }
    // Keys were validated above; sorting never maps an unknown timestamp to zero.
    let mut keyed = result
        .into_iter()
        .map(|c| Ok((time_key(&c.time)?, c)))
        .collect::<Result<Vec<_>>>()?;
    keyed.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| y.id.cmp(&x.id)));
    Ok(keyed.into_iter().map(|(_, c)| c).collect())
}
