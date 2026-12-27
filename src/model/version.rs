use std::fmt::{Display, Formatter};
use std::marker::PhantomData;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A document family with its own version number.
pub trait VersionedDocument {
    const FAMILY: &'static str;
    const VERSION: u32;
}

/// The `schema_version` field of a document. It only ever holds the supported version.
pub struct SchemaVersion<T>(PhantomData<fn() -> T>);

impl<T> SchemaVersion<T> {
    pub const fn current() -> Self {
        Self(PhantomData)
    }
}

impl<T> Clone for SchemaVersion<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for SchemaVersion<T> {}

impl<T> std::fmt::Debug for SchemaVersion<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("SchemaVersion")
    }
}

impl<T> PartialEq for SchemaVersion<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> Eq for SchemaVersion<T> {}

impl<T: VersionedDocument> Serialize for SchemaVersion<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(T::VERSION)
    }
}

impl<'de, T: VersionedDocument> Deserialize<'de> for SchemaVersion<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let found = u64::deserialize(deserializer)?;
        if found != u64::from(T::VERSION) {
            return Err(D::Error::custom(unsupported::<T>(found.to_string())));
        }
        Ok(Self::current())
    }
}

#[derive(Debug)]
pub enum DecodeError {
    MissingVersion {
        family: &'static str,
    },
    UnsupportedVersion {
        family: &'static str,
        found: String,
        supported: u32,
    },
    Malformed(serde_json::Error),
}

impl Display for DecodeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingVersion { family } => write!(f, "{family} has no schema_version"),
            Self::UnsupportedVersion {
                family,
                found,
                supported,
            } => write!(
                f,
                "unsupported {family} version {found} (supported: {supported})"
            ),
            Self::Malformed(error) => write!(f, "malformed document: {error}"),
        }
    }
}

impl std::error::Error for DecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Malformed(error) => Some(error),
            Self::MissingVersion { .. } | Self::UnsupportedVersion { .. } => None,
        }
    }
}

/// Decodes a versioned document, reporting a version problem before any shape problem.
pub fn decode<T: VersionedDocument + DeserializeOwned>(json: &str) -> Result<T, DecodeError> {
    check_version::<T>(json)?;
    serde_json::from_str(json).map_err(DecodeError::Malformed)
}

#[derive(Deserialize)]
struct VersionProbe {
    schema_version: Option<serde_json::Value>,
}

fn check_version<T: VersionedDocument>(json: &str) -> Result<(), DecodeError> {
    let probe: VersionProbe = serde_json::from_str(json).map_err(DecodeError::Malformed)?;
    let Some(found) = probe.schema_version else {
        return Err(DecodeError::MissingVersion { family: T::FAMILY });
    };
    if found.as_u64() != Some(u64::from(T::VERSION)) {
        return Err(unsupported::<T>(found.to_string()));
    }
    Ok(())
}

fn unsupported<T: VersionedDocument>(found: String) -> DecodeError {
    DecodeError::UnsupportedVersion {
        family: T::FAMILY,
        found,
        supported: T::VERSION,
    }
}
