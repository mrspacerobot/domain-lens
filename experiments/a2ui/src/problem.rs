//! Everything that can be wrong with a surface, worded for the developer.

use std::fmt::{Display, Formatter};

use crate::safe_text::SafeText;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    TooLarge {
        bytes: usize,
        limit: usize,
    },
    NotAMessage(SafeText),
    UnsupportedVersion(SafeText),
    UnsupportedMessage(SafeText),
    WritesFacts,
    UnreadableData(SafeText),
    NoData,
    InvalidData(SafeText),
    UnknownCatalog(SafeText),
    WrongField {
        name: &'static str,
        expected: &'static str,
    },
    NoComponents,
    TooManyComponents {
        count: usize,
        limit: usize,
    },
    InvalidComponent(SafeText),
    InvalidId(SafeText),
    DuplicateId(SafeText),
    NoRoot,
    MissingChild {
        parent: SafeText,
        child: SafeText,
    },
    Cycle(SafeText),
    UsedTwice(SafeText),
    TooDeep {
        limit: usize,
    },
    Unreachable {
        count: usize,
        first: SafeText,
    },
    UnknownComponent {
        id: SafeText,
        name: SafeText,
    },
    UnknownProperty {
        id: SafeText,
        name: SafeText,
    },
    MissingProperty {
        id: SafeText,
        name: &'static str,
    },
    WrongProperty {
        id: SafeText,
        name: &'static str,
        expected: &'static str,
    },
    ReservedKey {
        id: SafeText,
        key: SafeText,
    },
    OldBinding {
        id: SafeText,
    },
    FunctionsUnsupported {
        id: SafeText,
    },
    FlagsMustBind {
        id: SafeText,
    },
    BindingMissing {
        id: SafeText,
        path: SafeText,
    },
    BindingWrongType {
        id: SafeText,
        path: SafeText,
    },
    RelativePath {
        id: SafeText,
        path: SafeText,
    },
}

/// One arm per problem, long on purpose: the compiler then refuses a new
/// problem that has no message.
impl Display for Problem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { bytes, limit } => {
                write!(f, "The surface is {bytes} bytes; the limit is {limit}.")
            }
            Self::NotAMessage(why) => write!(f, "This is not an A2UI message: {why}"),
            Self::UnsupportedVersion(found) => write!(
                f,
                "This surface uses A2UI version {found}; Domain Lens reads 1.0 only."
            ),
            Self::UnsupportedMessage(kind) => {
                write!(f, "Domain Lens reads createSurface only, not {kind}.")
            }
            Self::WritesFacts => write!(
                f,
                "The surface writes to /facts, which only Domain Lens may supply."
            ),
            Self::UnreadableData(why) => write!(
                f,
                "The dataModel cannot be checked for /facts, so the surface is rejected: {why}"
            ),
            Self::NoData => write!(f, "The surface has no dataModel, so there is no flow data."),
            Self::InvalidData(why) => write!(f, "The flow data is invalid: {why}"),
            Self::UnknownCatalog(id) => write!(f, "Unknown catalog `{id}`."),
            Self::WrongField { name, expected } => write!(f, "`{name}` must be {expected}."),
            Self::NoComponents => write!(f, "The surface has no components."),
            Self::TooManyComponents { count, limit } => {
                write!(
                    f,
                    "The surface has {count} components; the limit is {limit}."
                )
            }
            Self::InvalidComponent(why) => write!(f, "A component is malformed: {why}"),
            Self::InvalidId(id) => write!(f, "`{id}` is not a valid component ID or type name."),
            Self::DuplicateId(id) => write!(f, "Two components have the ID `{id}`."),
            Self::NoRoot => write!(f, "No component has the ID `root`."),
            Self::MissingChild { parent, child } => {
                write!(f, "`{parent}` names a child `{child}` that does not exist.")
            }
            Self::Cycle(id) => write!(f, "`{id}` contains itself; it is not expanded again."),
            Self::UsedTwice(id) => write!(f, "`{id}` is used twice; it is shown once."),
            Self::TooDeep { limit } => write!(f, "Components nest deeper than {limit}."),
            Self::Unreachable { count, first } => write!(
                f,
                "{count} component(s) are not reachable from `root`, first `{first}`."
            ),
            Self::UnknownComponent { id, name } => {
                write!(f, "Unknown component `{name}` (`{id}`) is not shown.")
            }
            Self::UnknownProperty { id, name } => {
                write!(f, "`{id}` has an unknown property `{name}`.")
            }
            Self::MissingProperty { id, name } => write!(f, "`{id}` has no `{name}`."),
            Self::WrongProperty { id, name, expected } => {
                write!(f, "`{id}`: `{name}` must be {expected}.")
            }
            Self::ReservedKey { id, key } => write!(f, "`{id}` uses a reserved key `{key}`."),
            Self::OldBinding { id } => write!(
                f,
                "`{id}` binds with `path`; A2UI 1.0 bindings use `@path`."
            ),
            Self::FunctionsUnsupported { id } => {
                write!(f, "`{id}` calls a function; this catalog has none.")
            }
            Self::FlagsMustBind { id } => {
                write!(f, "`{id}` must bind flags to {{\"@path\": \"/flags\"}}.")
            }
            Self::BindingMissing { id, path } => {
                write!(f, "`{id}`: nothing is at `{path}`.")
            }
            Self::BindingWrongType { id, path } => {
                write!(f, "`{id}`: `{path}` holds a list or object, not text.")
            }
            Self::RelativePath { id, path } => {
                write!(f, "`{id}`: `{path}` is not an absolute path.")
            }
        }
    }
}
