//! The review catalog of this prototype: `Column`, `Text` and `ReviewFlags`.
//! `catalog/review.json` states the same shapes for agents.

use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::value::RawValue;

use super::binding::{self, TextSource as Source};
use super::envelope::CreateSurface;
use super::graph::{self, Component, Node};
use crate::problem::Problem;
use crate::safe_text::AgentText;

pub use super::binding::TextSource;

pub const CATALOG_ID: &str = "https://github.com/mrspacerobot/domain-lens/catalogs/review/v1";
/// The only place the flags may come from, so a layout cannot swap the list.
pub const FLAGS_PATH: &str = "/flags";

const ENVELOPE: [&str; 3] = ["@catalogId", "@accessibility", "@metadata"];

#[derive(Debug, PartialEq, Eq)]
pub enum Item {
    Text { id: AgentText, source: Source },
    Flags { id: AgentText },
    Problem(Problem),
}

/// What the layout asks to show, top to bottom. `Column` only sets the order,
/// so the tree flattens into this list.
pub fn layout(created: &CreateSurface) -> Vec<Item> {
    match tree(created) {
        Ok(items) => items,
        Err(problem) => vec![Item::Problem(problem)],
    }
}

fn tree(created: &CreateSurface) -> Result<Vec<Item>, Problem> {
    let catalog: String = field(created.catalog_id.as_deref(), "catalogId", "text")?;
    if catalog != CATALOG_ID {
        return Err(Problem::UnknownCatalog(AgentText::name(&catalog)));
    }
    let list: Vec<Value> = field(created.components.as_deref(), "components", "a list")?;
    if list.is_empty() {
        return Err(Problem::NoComponents);
    }
    let components = graph::index(&list)?;
    let mut items = Vec::new();
    for node in graph::walk(&components, column_children) {
        match node {
            Node::Component(component) => read(component, &mut items),
            Node::Broken(problem) => items.push(Item::Problem(problem)),
        }
    }
    Ok(items)
}

/// An absent field is empty; one of the wrong type is a layout problem.
fn field<T: DeserializeOwned + Default>(
    raw: Option<&RawValue>,
    name: &'static str,
    expected: &'static str,
) -> Result<T, Problem> {
    let Some(raw) = raw else {
        return Ok(T::default());
    };
    serde_json::from_str(raw.get()).map_err(|_| Problem::WrongField { name, expected })
}

fn column_children(component: &Component) -> Vec<&str> {
    match component.kind.as_str() {
        "Column" => graph::common_children(component),
        _ => Vec::new(),
    }
}

fn read(component: &Component, items: &mut Vec<Item>) {
    let id = AgentText::name(&component.id);
    let item = match other_catalog(component) {
        Some(problem) => Err(problem),
        None => match component.kind.as_str() {
            "Column" => column(&id, component, items),
            "Text" => text(&id, component, items).map(Some),
            "ReviewFlags" => flags(&id, component, items).map(Some),
            other => Err(unknown_component(&id, other)),
        },
    };
    match item {
        Ok(item) => items.extend(item),
        Err(problem) => items.push(Item::Problem(problem)),
    }
}

fn other_catalog(component: &Component) -> Option<Problem> {
    let named = component.properties.get("@catalogId")?;
    (named.as_str() != Some(CATALOG_ID))
        .then(|| Problem::UnknownCatalog(AgentText::name(&named.to_string())))
}

fn unknown_component(id: &AgentText, kind: &str) -> Problem {
    let name = AgentText::name(kind);
    Problem::UnknownComponent {
        id: id.clone(),
        name,
    }
}

fn column(
    id: &AgentText,
    component: &Component,
    items: &mut Vec<Item>,
) -> Result<Option<Item>, Problem> {
    let children = property(id, component, "children", items)?;
    let listed = children.as_array();
    if listed.is_some_and(|list| list.iter().all(Value::is_string)) {
        return Ok(None);
    }
    Err(Problem::WrongProperty {
        id: id.clone(),
        name: "children",
        expected: "a list of component IDs (templates are not supported)",
    })
}

fn text(id: &AgentText, component: &Component, items: &mut Vec<Item>) -> Result<Item, Problem> {
    let value = property(id, component, "text", items)?;
    let source = binding::text_source(id, value)?;
    Ok(Item::Text {
        id: id.clone(),
        source,
    })
}

fn flags(id: &AgentText, component: &Component, items: &mut Vec<Item>) -> Result<Item, Problem> {
    let value = property(id, component, "flags", items)?;
    let must_bind = || Problem::FlagsMustBind { id: id.clone() };
    let object = value.as_object().ok_or_else(must_bind)?;
    if binding::path(id, object)? != FLAGS_PATH {
        return Err(must_bind());
    }
    Ok(Item::Flags { id: id.clone() })
}

/// The component's one property, reporting any it should not have.
fn property<'a>(
    id: &AgentText,
    component: &'a Component,
    name: &'static str,
    items: &mut Vec<Item>,
) -> Result<&'a Value, Problem> {
    let allowed = |key: &&String| *key == name || ENVELOPE.contains(&key.as_str());
    if let Some(key) = component.properties.keys().find(|key| !allowed(key)) {
        let name = AgentText::name(key);
        let id = id.clone();
        items.push(Item::Problem(Problem::UnknownProperty { id, name }));
    }
    let missing = || Problem::MissingProperty {
        id: id.clone(),
        name,
    };
    component.properties.get(name).ok_or_else(missing)
}
