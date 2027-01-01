use std::ffi::OsString;
use std::path::PathBuf;

/// The XDG state directory for Domain Lens. Relative values are ignored, as
/// the XDG base directory specification requires.
pub fn locate(xdg_state_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let absolute = |value: Option<OsString>| value.map(PathBuf::from).filter(|p| p.is_absolute());
    absolute(xdg_state_home)
        .or_else(|| absolute(home).map(|home| home.join(".local/state")))
        .map(|state| state.join("domain-lens"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(xdg: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
        locate(xdg.map(OsString::from), home.map(OsString::from))
    }

    #[test]
    fn an_absolute_xdg_state_home_wins() {
        let expected = Some(PathBuf::from("/state/domain-lens"));
        assert_eq!(found(Some("/state"), Some("/home/u")), expected);
    }

    #[test]
    fn unset_or_relative_values_fall_back_to_home() {
        let expected = Some(PathBuf::from("/home/u/.local/state/domain-lens"));
        for xdg in [None, Some(""), Some("relative")] {
            assert_eq!(found(xdg, Some("/home/u")), expected, "{xdg:?}");
        }
        assert_eq!(found(None, Some("relative")), None);
        assert_eq!(found(None, None), None);
    }
}
