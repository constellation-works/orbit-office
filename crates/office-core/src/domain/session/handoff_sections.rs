//! The handoff, global, projects and other-sessions sections. The latest
//! SCR per scope is the handoff; legacy `handoff` log entries retired with
//! the scribe v2 window and no longer surface in any section.

use crate::Result;

use super::item::{Item, Section};
use super::scope::{
    OTHER_SESSIONS_LIMIT, OTHER_SESSIONS_WINDOW_SECONDS, PROJECTS_LIMIT, SessionContext,
    scoped_project,
};
use super::scr;

/// The handoff sections, in contract order: `handoff` (the project's
/// latest SCR), `global` (the latest global SCR), `projects` (manual mode
/// only) and, when `include_others` and a project is given,
/// `other_sessions` (the project's other SCRs within seven days of its
/// newest).
pub(crate) fn handoff_sections(
    scrs: &[scr::ScrHandoff],
    context: &SessionContext,
    include_others: bool,
) -> Result<Vec<Section>> {
    let global_scr = scr::latest_global(scrs);
    let mut lead: Option<&scr::ScrHandoff> = None;
    let mut others_section = None;
    if let Some(wanted) = scoped_project(context) {
        let project_scrs = scr::in_project(scrs, &wanted);
        if let Some((newest, rest)) = project_scrs.split_first() {
            lead = Some(newest);
            if include_others {
                let others: Vec<&scr::ScrHandoff> = rest
                    .iter()
                    .copied()
                    .filter(|other| {
                        other.at.0 >= newest.at.0 - OTHER_SESSIONS_WINDOW_SECONDS
                            && other.at.0 <= newest.at.0
                    })
                    .collect();
                if !others.is_empty() {
                    let total = others.len();
                    let mut section = Section::new(
                        "other_sessions",
                        others
                            .iter()
                            .take(OTHER_SESSIONS_LIMIT)
                            .map(|other| other.item())
                            .collect(),
                    );
                    section.total = total;
                    section.truncated = total > section.items.len();
                    others_section = Some(section);
                }
            }
        }
    } else if !context.manual {
        // No project named: the newest project SCR overall leads.
        lead = scrs.iter().find(|scr| scr.project().is_some());
    }
    let mut sections = Vec::new();
    if let Some(lead) = lead {
        sections.push(Section::new("handoff", vec![lead.item()]));
    }
    if let Some(global) = global_scr {
        sections.push(Section::new("global", vec![global.item()]));
    }
    if context.manual {
        let projects = project_scrs(scrs);
        if !projects.is_empty() {
            let total = projects.len();
            let mut section = Section::new(
                "projects",
                projects.into_iter().take(PROJECTS_LIMIT).collect(),
            );
            section.total = total;
            section.truncated = total > section.items.len();
            sections.push(section);
        }
    }
    sections.extend(others_section);
    Ok(sections)
}

/// One item per project with an SCR, newest first. `id` and `text` name
/// the project; `link` and `time` are its latest SCR's.
fn project_scrs(scrs: &[scr::ScrHandoff]) -> Vec<Item> {
    fn project_item(project: &str, link: String, time: String) -> Item {
        Item {
            id: project.to_string(),
            link,
            text: project.to_string(),
            time: Some(time),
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
    let mut rows: Vec<((i64, String), String, Item)> = Vec::new();
    for (project, scr) in scr::latest_per_project(scrs) {
        rows.push((
            scr.at.clone(),
            project.clone(),
            project_item(
                &project,
                scr.scr.path.clone(),
                scr.scr.front.updated.clone(),
            ),
        ));
    }
    rows.sort_by(|(a_at, x, _), (b_at, y, _)| (b_at.clone(), y).cmp(&(a_at.clone(), x)));
    rows.into_iter().map(|(_, _, item)| item).collect()
}
