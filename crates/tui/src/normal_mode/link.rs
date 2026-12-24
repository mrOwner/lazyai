use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

static LOCATION: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r":\d+(?::\d+)?$").ok());

/// What to hand to the system opener for `text`: a URL as it is, a path
/// without its `:line:column` suffix, a relative path joined to `dir`.
pub fn link_target(text: &str, dir: Option<&Path>) -> String {
    if text.contains("://") {
        return text.to_string();
    }
    let path = match LOCATION.as_ref() {
        Some(location) => location.replace(text, ""),
        None => text.into(),
    };
    match dir {
        Some(dir) if Path::new(path.as_ref()).is_relative() && !path.starts_with('~') => {
            dir.join(path.as_ref()).display().to_string()
        }
        _ => path.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_stay_as_they_are() {
        assert_eq!(
            link_target("https://x.io/a:1", Some(Path::new("/p"))),
            "https://x.io/a:1"
        );
    }

    #[test]
    fn paths_lose_the_location_and_relative_ones_join_the_dir() {
        let dir = Some(Path::new("/p"));
        assert_eq!(link_target("src/a.rs:42:7", dir), "/p/src/a.rs");
        assert_eq!(link_target("/etc/hosts:3", dir), "/etc/hosts");
        assert_eq!(link_target("~/notes.md", dir), "~/notes.md");
        assert_eq!(link_target("src/a.rs", None), "src/a.rs");
    }
}
