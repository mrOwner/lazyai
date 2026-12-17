use std::sync::Arc;

use domain::ports::{EditorLaunch, EditorLauncher, EditorSpec};
use domain::{DomainError, Project, Result};

pub struct EditorService {
    launcher: Arc<dyn EditorLauncher>,
    editors: Vec<EditorSpec>,
    default: String,
}

impl EditorService {
    pub fn new(
        launcher: Arc<dyn EditorLauncher>,
        editors: Vec<EditorSpec>,
        default: String,
    ) -> Self {
        Self {
            launcher,
            editors,
            default,
        }
    }

    /// Editor names, the default one first.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = self.editors.iter().map(|e| e.name.clone()).collect();
        names.sort_by_key(|n| *n != self.default);
        names
    }

    pub fn open(&self, name: &str, project: &Project) -> Result<EditorLaunch> {
        let editor = self
            .editors
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| DomainError::External(format!("unknown editor: {name}")))?;
        self.launcher.launch(editor, &project.path)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use domain::ports::EditorPlacement;
    use domain::testing::FakeEditorLauncher;

    use super::*;

    fn spec(name: &str, placement: EditorPlacement) -> EditorSpec {
        EditorSpec {
            name: name.into(),
            command: vec![name.into(), "{path}".into()],
            terminal: true,
            placement,
        }
    }

    fn service(default: &str) -> (Arc<FakeEditorLauncher>, EditorService) {
        let launcher = Arc::new(FakeEditorLauncher::default());
        let editors = vec![
            spec("helix", EditorPlacement::Embedded),
            spec("nvim", EditorPlacement::Tab),
            spec("vscode", EditorPlacement::Window),
        ];
        (
            launcher.clone(),
            EditorService::new(launcher, editors, default.into()),
        )
    }

    #[test]
    fn names_put_the_default_first_and_keep_the_rest_in_order() {
        assert_eq!(service("vscode").1.names(), ["vscode", "helix", "nvim"]);
        assert_eq!(service("unknown").1.names(), ["helix", "nvim", "vscode"]);
    }

    #[test]
    fn open_launches_the_named_editor_in_the_project() {
        let (launcher, service) = service("nvim");
        let project = Project::from_path(PathBuf::from("/w/app"));

        let launch = service.open("helix", &project).unwrap();

        assert_eq!(
            launcher.launched(),
            [("helix".to_string(), PathBuf::from("/w/app"))]
        );
        assert!(matches!(launch, EditorLaunch::Embedded(_)));
    }

    #[test]
    fn open_of_an_unknown_editor_launches_nothing() {
        let (launcher, service) = service("nvim");
        let project = Project::from_path(PathBuf::from("/w/app"));

        assert!(service.open("emacs", &project).is_err());
        assert!(launcher.launched().is_empty());
    }
}
