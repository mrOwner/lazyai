mod browser;
mod remote;
mod urls;

pub use browser::GitRepositoryBrowser;
pub use remote::{Remote, parse_remote};
pub use urls::merge_request_search_url;
