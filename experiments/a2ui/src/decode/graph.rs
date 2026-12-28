//! The component list as a tree, independent of any catalog.
//!
//! The agent controls the list, so the walk is bounded: a component is expanded
//! at most once and never deeper than [`MAX_DEPTH`].

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::problem::Problem;
use crate::safe_text::SafeText;

pub const MAX_COMPONENTS: usize = 500;
/// Levels below `root`, the protocol's default structural limit.
pub const MAX_DEPTH: usize = 50;
pub const MAX_PROBLEMS: usize = 50;

#[derive(Debug)]
pub struct Component {
    pub id: String,
    pub kind: String,
    pub properties: Map<String, Value>,
}

/// One step of the tree from `root`, parents before their children.
pub enum Node<'a> {
    Component(&'a Component),
    Broken(Problem),
}

/// Indexes the list by ID. Any error here makes the whole layout ambiguous.
pub fn index(list: &[Value]) -> Result<HashMap<String, Component>, Problem> {
    if list.len() > MAX_COMPONENTS {
        let count = list.len();
        return Err(Problem::TooManyComponents {
            count,
            limit: MAX_COMPONENTS,
        });
    }
    let mut components = HashMap::new();
    for value in list {
        let component = component(value)?;
        let id = component.id.clone();
        if components.insert(id.clone(), component).is_some() {
            return Err(Problem::DuplicateId(SafeText::name(&id)));
        }
    }
    Ok(components)
}

fn component(value: &Value) -> Result<Component, Problem> {
    let invalid = |why| Problem::InvalidComponent(SafeText::name(why));
    let mut properties = value.as_object().cloned().ok_or(invalid("not an object"))?;
    let mut take = |key| match properties.remove(key) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(invalid("`id` and `component` must be strings")),
    };
    let (id, kind) = (take("id")?, take("component")?);
    if let Some(bad) = [&id, &kind].into_iter().find(|name| !is_identifier(name)) {
        return Err(Problem::InvalidId(SafeText::name(bad)));
    }
    Ok(Component {
        id,
        kind,
        properties,
    })
}

/// UAX #31, as `common_types.json` requires of a `ComponentId`.
pub fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    let first = chars.next();
    first.is_some_and(|c| c == '_' || unicode_ident::is_xid_start(c))
        && chars.all(unicode_ident::is_xid_continue)
}

/// Child references by the property names the published catalogs use most.
pub fn common_children(component: &Component) -> Vec<&str> {
    let one = component.properties.get("child").and_then(Value::as_str);
    let many = component
        .properties
        .get("children")
        .and_then(Value::as_array);
    let many = many.into_iter().flatten().filter_map(Value::as_str);
    one.into_iter().chain(many).collect()
}

pub type Children = fn(&Component) -> Vec<&str>;

/// The tree under `root`, with a [`Node::Broken`] wherever it cannot go on.
pub fn walk(components: &HashMap<String, Component>, children: Children) -> Vec<Node<'_>> {
    let mut walk = Walk {
        components,
        children,
        open: HashSet::new(),
        seen: HashSet::new(),
        nodes: Vec::new(),
        broken: 0,
    };
    match components.get("root") {
        Some(root) => walk.expand(root, 0),
        None => walk.report(Problem::NoRoot),
    }
    walk.report_unreachable();
    walk.nodes
}

struct Walk<'a> {
    components: &'a HashMap<String, Component>,
    children: Children,
    /// Ancestors of the component being expanded.
    open: HashSet<&'a str>,
    seen: HashSet<&'a str>,
    nodes: Vec<Node<'a>>,
    broken: usize,
}

impl<'a> Walk<'a> {
    fn expand(&mut self, component: &'a Component, depth: usize) {
        self.seen.insert(&component.id);
        self.open.insert(&component.id);
        self.nodes.push(Node::Component(component));
        for child in (self.children)(component) {
            self.visit(&component.id, child, depth + 1);
        }
        self.open.remove(component.id.as_str());
    }

    fn visit(&mut self, parent: &str, child: &str, depth: usize) {
        let name = SafeText::name(child);
        match self.components.get(child) {
            None => {
                let parent = SafeText::name(parent);
                self.report(Problem::MissingChild {
                    parent,
                    child: name,
                });
            }
            Some(_) if self.open.contains(child) => self.report(Problem::Cycle(name)),
            Some(_) if self.seen.contains(child) => self.report(Problem::UsedTwice(name)),
            Some(_) if depth > MAX_DEPTH => {
                self.report(Problem::TooDeep { limit: MAX_DEPTH });
            }
            Some(next) => self.expand(next, depth),
        }
    }

    fn report(&mut self, problem: Problem) {
        if self.broken < MAX_PROBLEMS {
            self.broken += 1;
            self.nodes.push(Node::Broken(problem));
        }
    }

    fn report_unreachable(&mut self) {
        let mut lost: Vec<&str> = self.components.keys().map(String::as_str).collect();
        lost.retain(|id| !self.seen.contains(id));
        lost.sort_unstable();
        if let Some(first) = lost.first() {
            let first = SafeText::name(first);
            self.report(Problem::Unreachable {
                count: lost.len(),
                first,
            });
        }
    }
}
