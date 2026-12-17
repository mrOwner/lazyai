use app::config::ForgeKind;

/// A page listing merge/pull requests from `branch`, used when no forge CLI is installed.
pub fn merge_request_search_url(web_url: &str, kind: ForgeKind, branch: &str) -> String {
    let branch = percent_encode(branch);
    match kind {
        ForgeKind::Github => format!("{web_url}/pulls?q=is%3Apr+head%3A{branch}"),
        ForgeKind::Gitlab => {
            format!("{web_url}/-/merge_requests?scope=all&state=opened&source_branch={branch}")
        }
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_and_gitlab_search_urls_encode_the_branch() {
        assert_eq!(
            merge_request_search_url("https://github.com/o/r", ForgeKind::Github, "feat/x y"),
            "https://github.com/o/r/pulls?q=is%3Apr+head%3Afeat%2Fx%20y"
        );
        assert_eq!(
            merge_request_search_url("https://gitlab.com/g/r", ForgeKind::Gitlab, "fix-1"),
            "https://gitlab.com/g/r/-/merge_requests?scope=all&state=opened&source_branch=fix-1"
        );
    }
}
