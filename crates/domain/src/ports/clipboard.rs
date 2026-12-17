use crate::Result;

pub trait Clipboard: Send + Sync {
    fn copy(&self, text: &str) -> Result<()>;
}
