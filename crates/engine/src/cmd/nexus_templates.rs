//! NexusOffice (W1.3): the list of Vietnamese office templates (`crate::nexus_templates_vi`), for
//! the Home gallery and the automation interface. `file.new {"sample": id}` opens one.

use serde_json::{Value as Json, json};

use super::{CommandSpec, Result, Session, always, cmd};
use crate::nexus_templates_vi::CATALOG;

pub const ID: &str = "file.templatesVi";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "file.templatesVi",
        "Vietnamese Templates",
        ["File", "New"],
        None,
        "{} → {templates: [{id (pass to file.new as sample), name, group, keywords (without marks, for search)}]}: payroll, timesheet, quotation, debt ledger, sales slip and cash book, with working formulas",
        always,
        list
    )]
}

fn list(_: &mut Session, _: &Json) -> Result<Json> {
    let templates: Vec<Json> = CATALOG.iter().map(|t| json!({"id": t.id, "name": t.name, "group": t.group, "keywords": t.keywords})).collect();
    Ok(json!({ "templates": templates }))
}
