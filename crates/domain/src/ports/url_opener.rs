use crate::Result;

pub trait UrlOpener: Send + Sync {
    fn open(&self, url: &str) -> Result<()>;
}
