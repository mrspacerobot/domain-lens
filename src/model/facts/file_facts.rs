use std::fmt::{Display, Formatter};

use super::{CallSite, Coverage, Declaration, Import, Language, Package, SymbolId};
use crate::model::review::InventoryPath;
use crate::source::{RepoPath, SourceCodeRange};

/// What was found in one file, before it has been checked for consistency.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileFactsParts {
    pub path: InventoryPath,
    pub coverage: Coverage,
    /// Absent for a language the analyzer does not support.
    pub language: Option<Language>,
    /// The Java package declaration. `None` for the unnamed package and for Rust.
    pub package: Option<Package>,
    pub declarations: Vec<Declaration>,
    pub imports: Vec<Import>,
    pub call_sites: Vec<CallSite>,
}

/// Facts of one file. Everything in them comes from that file and language, and
/// its coverage allows them to be there.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "FileFactsParts", into = "FileFactsParts")]
pub struct FileFacts(FileFactsParts);

#[derive(Debug, PartialEq, Eq)]
pub enum FileFactsError {
    OtherPath,
    OtherLanguage,
    CoverageNeedsLanguage,
    CoverageForbidsFacts,
}

impl Display for FileFactsError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OtherPath => write!(f, "a fact points at another path than its file"),
            Self::OtherLanguage => write!(f, "a fact is in another language than its file"),
            Self::CoverageNeedsLanguage => {
                write!(f, "analyzed and partial coverage need a language")
            }
            Self::CoverageForbidsFacts => {
                write!(f, "unsupported, failed and skipped files carry no facts")
            }
        }
    }
}

impl std::error::Error for FileFactsError {}

impl FileFacts {
    pub fn new(parts: FileFactsParts) -> Result<Self, FileFactsError> {
        check_coverage(&parts)?;
        check_paths(&parts)?;
        check_languages(&parts)?;
        Ok(Self(parts))
    }

    pub fn path(&self) -> &InventoryPath {
        &self.0.path
    }

    pub fn coverage(&self) -> &Coverage {
        &self.0.coverage
    }

    pub fn language(&self) -> Option<Language> {
        self.0.language
    }

    pub fn package(&self) -> Option<&Package> {
        self.0.package.as_ref()
    }

    pub fn declarations(&self) -> &[Declaration] {
        &self.0.declarations
    }

    pub fn imports(&self) -> &[Import] {
        &self.0.imports
    }

    pub fn call_sites(&self) -> &[CallSite] {
        &self.0.call_sites
    }
}

fn check_coverage(parts: &FileFactsParts) -> Result<(), FileFactsError> {
    let extracted = parts.package.is_some()
        || !parts.declarations.is_empty()
        || !parts.imports.is_empty()
        || !parts.call_sites.is_empty();
    match parts.coverage {
        Coverage::Analyzed {} | Coverage::Partial { .. } if parts.language.is_none() => {
            Err(FileFactsError::CoverageNeedsLanguage)
        }
        Coverage::Unsupported { .. } | Coverage::Failed { .. } | Coverage::Skipped { .. }
            if extracted =>
        {
            Err(FileFactsError::CoverageForbidsFacts)
        }
        _ => Ok(()),
    }
}

/// Every range and enclosing caller must be in this file. Candidates and
/// resolved targets may be elsewhere.
fn check_paths(parts: &FileFactsParts) -> Result<(), FileFactsError> {
    let path: Option<&RepoPath> = parts.path.portable();
    let here = |range: &SourceCodeRange| Some(&range.repo_path()) == path;
    let ranges = (parts.declarations.iter().map(Declaration::range))
        .chain(parts.imports.iter().map(|import| &import.range))
        .chain(parts.package.iter().map(|package| &package.range))
        .chain(parts.call_sites.iter().map(|call| &call.range));
    let mut callers = parts
        .call_sites
        .iter()
        .filter_map(|call| call.caller.as_ref());
    if ranges.into_iter().all(here) && callers.all(|caller| Some(caller.path()) == path) {
        Ok(())
    } else {
        Err(FileFactsError::OtherPath)
    }
}

fn check_languages(parts: &FileFactsParts) -> Result<(), FileFactsError> {
    let callers = parts
        .call_sites
        .iter()
        .filter_map(|call| call.caller.as_ref());
    let mut symbols = parts
        .declarations
        .iter()
        .map(Declaration::symbol)
        .chain(callers);
    let same = |symbol: &SymbolId| Some(symbol.language()) == parts.language;
    let foreign_package = parts.package.is_some() && parts.language != Some(Language::Java);
    if foreign_package || !symbols.all(same) {
        return Err(FileFactsError::OtherLanguage);
    }
    Ok(())
}

impl TryFrom<FileFactsParts> for FileFacts {
    type Error = FileFactsError;

    fn try_from(parts: FileFactsParts) -> Result<Self, Self::Error> {
        Self::new(parts)
    }
}

impl From<FileFacts> for FileFactsParts {
    fn from(facts: FileFacts) -> Self {
        facts.0
    }
}
