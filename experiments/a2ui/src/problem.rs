//! Everything that can be wrong with a surface, worded for the developer.

use crate::safe_text::AgentText;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    TooLarge {
        bytes: usize,
        limit: usize,
    },
    NotAMessage(AgentText),
    UnsupportedVersion(AgentText),
    UnsupportedMessage(&'static str),
    WritesFacts,
    UnreadableData(AgentText),
    NoData,
    InvalidData(AgentText),
    UnknownCatalog(AgentText),
    WrongField {
        name: &'static str,
        expected: &'static str,
    },
    NoComponents,
    TooManyComponents {
        count: usize,
        limit: usize,
    },
    InvalidComponent(&'static str),
    InvalidId(AgentText),
    DuplicateId(AgentText),
    NoRoot,
    MissingChild {
        parent: AgentText,
        child: AgentText,
    },
    Cycle(AgentText),
    UsedTwice(AgentText),
    TooDeep {
        limit: usize,
    },
    Unreachable {
        count: usize,
        first: AgentText,
    },
    UnknownComponent {
        id: AgentText,
        name: AgentText,
    },
    UnknownProperty {
        id: AgentText,
        name: AgentText,
    },
    MissingProperty {
        id: AgentText,
        name: &'static str,
    },
    WrongProperty {
        id: AgentText,
        name: &'static str,
        expected: &'static str,
    },
    ReservedKey {
        id: AgentText,
        key: AgentText,
    },
    OldBinding {
        id: AgentText,
    },
    FunctionsUnsupported {
        id: AgentText,
    },
    FlagsMustBind {
        id: AgentText,
    },
    BindingMissing {
        id: AgentText,
        path: AgentText,
    },
    BindingWrongType {
        id: AgentText,
        path: AgentText,
    },
    RelativePath {
        id: AgentText,
        path: AgentText,
    },
}

/// What a problem says: a sentence of the host's, then the agent's text it is
/// about, each with a label. The sentence cannot hold that text, since
/// [`AgentText`] cannot be formatted into it.
pub type Message<'a> = (String, Vec<(&'static str, &'a AgentText)>);

fn plain<'a>(sentence: impl Into<String>) -> Message<'a> {
    (sentence.into(), Vec::new())
}

fn about<'a>(sentence: impl Into<String>, label: &'static str, text: &'a AgentText) -> Message<'a> {
    (sentence.into(), vec![(label, text)])
}

fn two<'a>(
    sentence: impl Into<String>,
    first: (&'static str, &'a AgentText),
    second: (&'static str, &'a AgentText),
) -> Message<'a> {
    (sentence.into(), vec![first, second])
}

impl Problem {
    /// One arm per problem, long on purpose: the compiler then refuses a new
    /// problem that has no message.
    pub fn message(&self) -> Message<'_> {
        match self {
            Self::TooLarge { bytes, limit } => plain(format!(
                "The surface is {bytes} bytes; the limit is {limit}."
            )),
            Self::NotAMessage(why) => about("This is not an A2UI message.", "why", why),
            Self::UnsupportedVersion(found) => about(
                "Unsupported A2UI version; Domain Lens reads 1.0 only.",
                "version",
                found,
            ),
            Self::UnsupportedMessage(kind) => {
                plain(format!("Domain Lens reads createSurface only, not {kind}."))
            }
            Self::WritesFacts => {
                plain("The surface writes to /facts, which only Domain Lens may supply.")
            }
            Self::UnreadableData(why) => about(
                "The dataModel cannot be checked for /facts, so the surface is rejected.",
                "why",
                why,
            ),
            Self::NoData => plain("The surface has no dataModel, so there is no flow data."),
            Self::InvalidData(why) => about("The flow data is invalid.", "why", why),
            Self::UnknownCatalog(id) => about("Unknown catalog.", "catalog", id),
            Self::WrongField { name, expected } => plain(format!("`{name}` must be {expected}.")),
            Self::NoComponents => plain("The surface has no components."),
            Self::TooManyComponents { count, limit } => plain(format!(
                "The surface has {count} components; the limit is {limit}."
            )),
            Self::InvalidComponent(why) => plain(format!("A component is malformed: {why}.")),
            Self::InvalidId(id) => about("Not a valid component ID or type name.", "name", id),
            Self::DuplicateId(id) => about("Two components have the same ID.", "ID", id),
            Self::NoRoot => plain("No component has the ID `root`."),
            Self::MissingChild { parent, child } => two(
                "A component names a child that does not exist.",
                ("component", parent),
                ("child", child),
            ),
            Self::Cycle(id) => about(
                "A component contains itself; it is not expanded again.",
                "component",
                id,
            ),
            Self::UsedTwice(id) => about(
                "A component is used twice; it is shown once.",
                "component",
                id,
            ),
            Self::TooDeep { limit } => plain(format!("Components nest deeper than {limit}.")),
            Self::Unreachable { count, first } => about(
                format!("{count} component(s) are not reachable from `root`."),
                "first",
                first,
            ),
            Self::UnknownComponent { id, name } => two(
                "Unknown component, not shown.",
                ("type", name),
                ("component", id),
            ),
            Self::UnknownProperty { id, name } => two(
                "A component has an unknown property.",
                ("component", id),
                ("property", name),
            ),
            Self::MissingProperty { id, name } => {
                about(format!("A component has no `{name}`."), "component", id)
            }
            Self::WrongProperty { id, name, expected } => {
                about(format!("`{name}` must be {expected}."), "component", id)
            }
            Self::ReservedKey { id, key } => two(
                "A component uses a reserved key.",
                ("component", id),
                ("key", key),
            ),
            Self::OldBinding { id } => about(
                "A binding uses `path`; A2UI 1.0 bindings use `@path`.",
                "component",
                id,
            ),
            Self::FunctionsUnsupported { id } => about(
                "A component calls a function; this catalog has none.",
                "component",
                id,
            ),
            Self::FlagsMustBind { id } => about(
                "Flags must bind to {\"@path\": \"/flags\"}.",
                "component",
                id,
            ),
            Self::BindingMissing { id, path } => two(
                "Nothing is at a bound path.",
                ("component", id),
                ("path", path),
            ),
            Self::BindingWrongType { id, path } => two(
                "A bound path holds a list or object, not text.",
                ("component", id),
                ("path", path),
            ),
            Self::RelativePath { id, path } => two(
                "A bound path is not absolute.",
                ("component", id),
                ("path", path),
            ),
        }
    }
}
