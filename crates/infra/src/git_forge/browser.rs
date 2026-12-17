use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use app::config::ForgeKind;
use domain::ports::{RepositoryBrowser, UrlOpener};
use domain::{DomainError, Result};

use super::remote::{Remote, parse_remote};
use super::urls::merge_request_search_url;

/// Opens GitHub/GitLab pages of a checkout, preferring `gh`/`glab` for the current MR/PR.
pub struct GitRepositoryBrowser {
    opener: Arc<dyn UrlOpener>,
    hosts: BTreeMap<String, ForgeKind>,
    forge_cli: bool,
}

impl GitRepositoryBrowser {
    pub fn new(opener: Arc<dyn UrlOpener>, hosts: BTreeMap<String, ForgeKind>) -> Self {
        Self {
            opener,
            hosts,
            forge_cli: true,
        }
    }

    /// Never delegates to `gh`/`glab`; always opens the merge request search page.
    pub fn without_forge_cli(mut self) -> Self {
        self.forge_cli = false;
        self
    }

    fn remote(&self, path: &Path) -> Result<Remote> {
        let url = git(path, &["remote", "get-url", "origin"]).or_else(|_| {
            let first = git(path, &["remote"])?
                .lines()
                .next()
                .map(str::to_owned)
                .ok_or_else(|| DomainError::External("the repository has no remotes".into()))?;
            git(path, &["remote", "get-url", &first])
        })?;
        parse_remote(&url, &self.hosts)
            .ok_or_else(|| DomainError::External(format!("cannot understand remote {url}")))
    }
}

impl RepositoryBrowser for GitRepositoryBrowser {
    fn open_repository(&self, project_path: &Path) -> Result<()> {
        self.opener.open(&self.remote(project_path)?.web_url)
    }

    fn open_merge_request(&self, project_path: &Path) -> Result<()> {
        let remote = self.remote(project_path)?;
        let kind = remote.kind.ok_or_else(|| {
            DomainError::External(format!(
                "unknown forge for {}; set [forge.hosts] in config",
                remote.host
            ))
        })?;
        let cli: [&str; 4] = match kind {
            ForgeKind::Github => ["gh", "pr", "view", "--web"],
            ForgeKind::Gitlab => ["glab", "mr", "view", "--web"],
        };
        let branch = git(project_path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
        let search = merge_request_search_url(&remote.web_url, kind, &branch);
        if !self.forge_cli || which::which(cli[0]).is_err() {
            return self.opener.open(&search);
        }
        let opener = self.opener.clone();
        let path = project_path.to_path_buf();
        std::thread::spawn(move || {
            if !run_quietly(&path, &cli)
                && let Err(error) = opener.open(&search)
            {
                tracing::warn!("opening {search}: {error}");
            }
        });
        Ok(())
    }
}

fn git(path: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| DomainError::io("running git", err))?;
    if !output.status.success() {
        return Err(DomainError::External(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn run_quietly(path: &Path, argv: &[&str]) -> bool {
    Command::new(argv[0])
        .args(&argv[1..])
        .current_dir(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use domain::testing::RecordingOpener;

    use super::*;

    fn repo(remotes: &[(&str, &str)], branch: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q", "-b", branch]).unwrap();
        for (name, url) in remotes {
            git(dir.path(), &["remote", "add", name, url]).unwrap();
        }
        git(
            dir.path(),
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "init",
            ],
        )
        .unwrap();
        dir
    }

    fn browser(hosts: &[(&str, ForgeKind)]) -> (Arc<RecordingOpener>, GitRepositoryBrowser) {
        let opener = Arc::new(RecordingOpener::default());
        let hosts = hosts.iter().map(|(h, k)| (h.to_string(), *k)).collect();
        (
            opener.clone(),
            GitRepositoryBrowser::new(opener, hosts).without_forge_cli(),
        )
    }

    #[test]
    fn opens_the_web_page_of_origin() {
        let repo = repo(
            &[
                ("upstream", "git@github.com:up/x.git"),
                ("origin", "git@github.com:me/x.git"),
            ],
            "main",
        );
        let (opener, browser) = browser(&[]);

        browser.open_repository(repo.path()).unwrap();

        assert_eq!(opener.opened(), ["https://github.com/me/x"]);
    }

    #[test]
    fn falls_back_to_the_first_remote_without_origin() {
        let repo = repo(&[("fork", "https://gitlab.com/g/sub/x.git")], "main");
        let (opener, browser) = browser(&[]);

        browser.open_repository(repo.path()).unwrap();

        assert_eq!(opener.opened(), ["https://gitlab.com/g/sub/x"]);
    }

    #[test]
    fn merge_request_opens_the_search_for_the_current_branch() {
        let repo = repo(&[("origin", "git@git.corp:team/svc.git")], "feature/x");
        let (opener, browser) = browser(&[("git.corp", ForgeKind::Gitlab)]);

        browser.open_merge_request(repo.path()).unwrap();

        assert_eq!(
            opener.opened(),
            [
                "https://git.corp/team/svc/-/merge_requests?scope=all&state=opened&source_branch=feature%2Fx"
            ]
        );
    }

    #[test]
    fn merge_request_on_an_unknown_forge_asks_for_config_and_opens_nothing() {
        let repo = repo(&[("origin", "git@git.corp:team/svc.git")], "main");
        let (opener, browser) = browser(&[]);

        let error = browser.open_merge_request(repo.path()).unwrap_err();

        assert!(error.to_string().contains("[forge.hosts]"));
        assert!(opener.opened().is_empty());
    }

    #[test]
    fn repository_without_remotes_is_an_error() {
        let repo = repo(&[], "main");
        let (opener, browser) = browser(&[]);

        assert!(browser.open_repository(repo.path()).is_err());
        assert!(opener.opened().is_empty());
    }
}
