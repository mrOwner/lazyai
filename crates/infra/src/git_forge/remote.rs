use std::collections::BTreeMap;

use app::config::ForgeKind;

/// A git remote resolved to its web page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub host: String,
    pub web_url: String,
    pub kind: Option<ForgeKind>,
}

/// Parses scp-like (`git@host:group/repo.git`), `ssh://` and `http(s)://` remotes.
pub fn parse_remote(url: &str, hosts: &BTreeMap<String, ForgeKind>) -> Option<Remote> {
    let url = url.trim();
    let (host, path) = if let Some((_, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/')?;
        (strip_port(strip_user(authority)), path)
    } else {
        let (authority, path) = url.split_once(':')?;
        (strip_user(authority), path)
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    if host.is_empty() || path.is_empty() {
        return None;
    }
    Some(Remote {
        host: host.to_owned(),
        web_url: format!("https://{host}/{path}"),
        kind: forge_kind(host, hosts),
    })
}

fn strip_user(authority: &str) -> &str {
    authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
}

fn strip_port(authority: &str) -> &str {
    authority
        .split_once(':')
        .map_or(authority, |(host, _)| host)
}

fn forge_kind(host: &str, hosts: &BTreeMap<String, ForgeKind>) -> Option<ForgeKind> {
    if let Some(kind) = hosts.get(host) {
        return Some(*kind);
    }
    if host.contains("github") {
        Some(ForgeKind::Github)
    } else if host.contains("gitlab") {
        Some(ForgeKind::Gitlab)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(url: &str) -> Option<Remote> {
        parse_remote(url, &BTreeMap::new())
    }

    #[test]
    fn scp_like_remote() {
        let remote = parse("git@github.com:owner/repo.git").unwrap();
        assert_eq!(remote.web_url, "https://github.com/owner/repo");
        assert_eq!(remote.kind, Some(ForgeKind::Github));
    }

    #[test]
    fn nested_gitlab_groups_over_ssh_with_port() {
        let remote = parse("ssh://git@gitlab.example.com:2222/group/sub/repo.git").unwrap();
        assert_eq!(remote.web_url, "https://gitlab.example.com/group/sub/repo");
        assert_eq!(remote.kind, Some(ForgeKind::Gitlab));
    }

    #[test]
    fn https_remote_with_credentials_and_without_git_suffix() {
        let remote = parse("https://token@github.com/owner/repo/").unwrap();
        assert_eq!(remote.web_url, "https://github.com/owner/repo");
    }

    #[test]
    fn configured_host_sets_the_forge_kind() {
        let hosts = BTreeMap::from([("code.corp".to_string(), ForgeKind::Gitlab)]);
        let remote = parse_remote("git@code.corp:team/svc.git", &hosts).unwrap();
        assert_eq!(remote.kind, Some(ForgeKind::Gitlab));
        assert_eq!(parse("git@code.corp:team/svc.git").unwrap().kind, None);
    }

    #[test]
    fn garbage_is_rejected() {
        assert_eq!(parse("not a remote"), None);
        assert_eq!(parse("https://host.only"), None);
    }

    #[test]
    fn remote_without_host_or_path_is_rejected() {
        let hosts = BTreeMap::new();
        assert!(parse_remote("git@github.com:", &hosts).is_none());
        assert!(parse_remote("git@github.com:/.git", &hosts).is_none());
        assert!(parse_remote("https:///group/repo.git", &hosts).is_none());
    }
}
