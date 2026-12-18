use std::path::Path;
use std::sync::Arc;

use domain::ports::{Directories, ProjectRepository, RecentDirectories};
use domain::{DomainError, Project, ProjectId, Result};

const MAX_RECENT: usize = 100;

pub struct ProjectService {
    repository: Arc<dyn ProjectRepository>,
    directories: Arc<dyn Directories>,
    recent: Vec<Arc<dyn RecentDirectories>>,
}

/// What the add-project field offers for its text: recent directories that match
/// the words typed, or the subdirectories of a path that starts with `/`, `~` or `.`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidates {
    pub paths: Vec<String>,
    pub from_recent: bool,
}

impl ProjectService {
    pub fn new(repository: Arc<dyn ProjectRepository>, directories: Arc<dyn Directories>) -> Self {
        Self {
            repository,
            directories,
            recent: Vec::new(),
        }
    }

    pub fn with_recent(mut self, sources: Vec<Arc<dyn RecentDirectories>>) -> Self {
        self.recent = sources;
        self
    }

    pub fn list(&self) -> Result<Vec<Project>> {
        self.repository.list()
    }

    pub fn add(&self, raw_path: &Path) -> Result<Project> {
        let path = self.directories.canonical_dir(raw_path)?;
        let mut projects = self.repository.list()?;
        if projects.iter().any(|p| p.path == path) {
            return Err(DomainError::DuplicateProject(path));
        }
        let project = Project::from_path(path);
        projects.push(project.clone());
        projects.sort_by_key(|p| p.name.to_lowercase());
        self.repository.save_all(&projects)?;
        Ok(project)
    }

    pub fn remove(&self, id: &ProjectId) -> Result<()> {
        let mut projects = self.repository.list()?;
        projects.retain(|p| &p.id != id);
        self.repository.save_all(&projects)
    }

    /// Existing directories from every recent source, in source order, without
    /// duplicates and without the projects already added.
    pub fn recent(&self) -> Vec<String> {
        let projects: Vec<_> = self
            .repository
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.path)
            .collect();
        let mut seen = Vec::new();
        for path in self.recent.iter().flat_map(|source| source.recent()) {
            let Ok(dir) = self.directories.canonical_dir(&path) else {
                continue;
            };
            if !projects.contains(&dir) && !seen.contains(&dir) {
                seen.push(dir);
            }
            if seen.len() == MAX_RECENT {
                break;
            }
        }
        seen.iter().map(|p| p.display().to_string()).collect()
    }

    pub fn candidates(&self, recent: &[String], text: &str) -> Candidates {
        if text.starts_with(['/', '~', '.']) {
            return Candidates {
                paths: self.directories.complete(text),
                from_recent: false,
            };
        }
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        Candidates {
            paths: recent
                .iter()
                .filter(|path| {
                    let path = path.to_lowercase();
                    words.iter().all(|word| path.contains(word))
                })
                .cloned()
                .collect(),
            from_recent: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use domain::testing::{FixedRecent, IdentityDirectories, MemoryProjects};

    use super::*;

    fn service() -> ProjectService {
        ProjectService::new(
            Arc::new(MemoryProjects::default()),
            Arc::new(IdentityDirectories),
        )
    }

    fn names(service: &ProjectService) -> Vec<String> {
        service
            .list()
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect()
    }

    #[test]
    fn add_keeps_projects_sorted_by_name_case_insensitively() {
        let service = service();
        service.add(Path::new("/w/zeta")).unwrap();
        service.add(Path::new("/w/Alpha")).unwrap();
        service.add(Path::new("/w/beta")).unwrap();

        assert_eq!(names(&service), ["Alpha", "beta", "zeta"]);
    }

    #[test]
    fn add_rejects_a_path_that_is_already_a_project() {
        let service = service();
        service.add(Path::new("/w/zeta")).unwrap();

        let error = service.add(Path::new("/w/zeta")).unwrap_err();

        assert!(matches!(error, DomainError::DuplicateProject(_)));
        assert_eq!(names(&service), ["zeta"]);
    }

    #[test]
    fn add_of_an_invalid_directory_saves_nothing() {
        let service = service();

        let error = service.add(Path::new("/w/missing")).unwrap_err();

        assert!(matches!(error, DomainError::NotADirectory(_)));
        assert!(names(&service).is_empty());
    }

    #[test]
    fn add_returns_the_stored_project() {
        let project = service().add(Path::new("/w/lazyai")).unwrap();

        assert_eq!(project, Project::from_path("/w/lazyai".into()));
    }

    #[test]
    fn remove_deletes_only_the_given_project_and_ignores_unknown_ids() {
        let service = service();
        let alpha = service.add(Path::new("/w/alpha")).unwrap();
        service.add(Path::new("/w/beta")).unwrap();

        service.remove(&alpha.id).unwrap();
        service.remove(&ProjectId::new("nope")).unwrap();

        assert_eq!(names(&service), ["beta"]);
    }

    fn with_recent(projects: &[&str], sources: &[&[&str]]) -> ProjectService {
        ProjectService::new(
            Arc::new(MemoryProjects::with(projects)),
            Arc::new(IdentityDirectories),
        )
        .with_recent(
            sources
                .iter()
                .map(|paths| Arc::new(FixedRecent::of(paths)) as Arc<dyn RecentDirectories>)
                .collect(),
        )
    }

    #[test]
    fn recent_merges_sources_in_order_without_duplicates_projects_or_missing_dirs() {
        let service = with_recent(
            &["/w/added"],
            &[
                &["/w/api", "/w/added", "/w/missing", "/w/web"],
                &["/w/web", "/w/docs"],
            ],
        );

        assert_eq!(service.recent(), ["/w/api", "/w/web", "/w/docs"]);
    }

    #[test]
    fn recent_stops_at_its_limit() {
        let many: Vec<String> = (0..MAX_RECENT + 5).map(|i| format!("/w/{i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();

        let recent = with_recent(&[], &[&many]).recent();

        assert_eq!(recent.len(), MAX_RECENT);
        assert_eq!(recent.last().unwrap(), &format!("/w/{}", MAX_RECENT - 1));
    }

    #[test]
    fn words_filter_recent_directories_case_insensitively() {
        let recent = [
            "/w/Bank-API".to_string(),
            "/w/bank-web".into(),
            "/w/api".into(),
        ];

        let found = service().candidates(&recent, "api BANK");
        let everything = service().candidates(&recent, "");

        assert_eq!(found.paths, ["/w/Bank-API"]);
        assert!(found.from_recent);
        assert_eq!(everything.paths, recent);
    }

    #[test]
    fn a_path_completes_subdirectories_instead_of_searching() {
        let recent = ["/w/api".to_string()];

        for path in ["~/c", "/w", "./x"] {
            let candidates = service().candidates(&recent, path);
            assert_eq!(candidates.paths, [format!("{path}a/"), format!("{path}b/")]);
            assert!(!candidates.from_recent);
        }
    }
}
