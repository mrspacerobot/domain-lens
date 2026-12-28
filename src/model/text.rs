use std::fmt::{Display, Formatter};

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidText {
    pub expected: &'static str,
}

impl Display for InvalidText {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "expected {}", self.expected)
    }
}

impl std::error::Error for InvalidText {}

pub(crate) fn is_present(text: &str) -> bool {
    !text.trim().is_empty()
}

/// Reads a defaulted list, treating `null` like an absent field.
pub(crate) fn null_as_empty<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    let list: Option<Vec<T>> = serde::Deserialize::deserialize(deserializer)?;
    Ok(list.unwrap_or_default())
}

pub(crate) fn is_commit_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && is_lower_hex(text)
}

pub(crate) fn is_hex_bytes(text: &str) -> bool {
    !text.is_empty() && text.len() % 2 == 0 && is_lower_hex(text)
}

fn is_lower_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Declares a string newtype that cannot hold a value failing `$check`.
macro_rules! validated_text {
    ($(#[$meta:meta])* $name:ident, $check:path, $expected:literal) => {
        $(#[$meta])*
        #[derive(
            Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord,
            serde::Deserialize, serde::Serialize,
        )]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn new(text: impl Into<String>) -> Result<Self, $crate::model::InvalidText> {
                let text = text.into();
                if !$check(&text) {
                    return Err($crate::model::InvalidText { expected: $expected });
                }
                Ok(Self(text))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = $crate::model::InvalidText;

            fn try_from(text: String) -> Result<Self, Self::Error> {
                Self::new(text)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

pub(crate) use validated_text;

validated_text!(
    /// Text that says something: not empty and not only white space.
    NonBlankText,
    is_present,
    "non-blank text"
);
