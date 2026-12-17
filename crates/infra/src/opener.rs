use domain::ports::UrlOpener;
use domain::{DomainError, Result};

/// Opens URLs in the default browser.
#[derive(Debug, Default)]
pub struct BrowserOpener;

impl UrlOpener for BrowserOpener {
    fn open(&self, url: &str) -> Result<()> {
        open::that_detached(url).map_err(|err| DomainError::io(format!("opening {url}"), err))
    }
}
