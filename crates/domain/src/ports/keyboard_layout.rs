use crate::Result;

/// The system keyboard layout (input source).
pub trait KeyboardLayout: Send + Sync {
    /// Id of the selected layout.
    fn current(&self) -> Result<String>;
    fn select(&self, id: &str) -> Result<()>;
}
