use std::path::{Component, Path};

pub(super) fn is_invalid_portable_text(text: &str) -> bool {
    text.contains(['\\', ':']) || text.split('/').any(is_navigation_segment)
}

pub(super) fn is_invalid_native_path(path: &Path) -> bool {
    path.components().any(is_navigation_component)
        || path.to_str().is_none()
        || is_invalid_portable_text(&to_portable_text(path))
}

pub(super) fn to_portable_text(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn is_navigation_segment(segment: &str) -> bool {
    matches!(segment, "" | "." | "..")
}

fn is_navigation_component(component: Component) -> bool {
    match component {
        Component::Normal(_) => false,
        Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::ParentDir => {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn native_components_are_joined_with_forward_slashes() {
        let path: PathBuf = ["src", "source", "mod.rs"].iter().collect();
        assert_eq!(to_portable_text(&path), "src/source/mod.rs");
    }

    #[test]
    fn names_that_cannot_round_trip_are_invalid() {
        assert!(is_invalid_native_path(Path::new("bad:name.rs")));
        assert!(is_invalid_native_path(Path::new("")));
    }
}
