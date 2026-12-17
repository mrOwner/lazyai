use crate::{Project, Result};

pub trait ProjectRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Project>>;
    fn save_all(&self, projects: &[Project]) -> Result<()>;
}
