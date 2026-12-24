use domain::Project;
use domain::ports::EditorLaunch;

use crate::app::{App, Focus};
use crate::normal_mode::link_target;
use crate::popup::{Confirmed, Popup};
use crate::ui::layout;

impl App {
    pub(crate) fn confirm_delete_project(&mut self) {
        let Some(project) = self.selected_project().cloned() else {
            return;
        };
        self.popup = Some(Popup::Confirm {
            title: "Remove project".into(),
            message: format!(
                "Remove {} from lazyai?\nFiles and sessions on disk are kept.",
                project.name
            ),
            on_yes: Confirmed::DeleteProject(project.id),
        });
    }

    pub(crate) fn choose_editor(&mut self) {
        let names = self.services.editors.names();
        match names.as_slice() {
            [] => self.error("no editors configured"),
            [only] => {
                let only = only.clone();
                self.open_editor(&only);
            }
            _ => self.popup = Some(Popup::ChooseEditor { names, selected: 0 }),
        }
    }

    pub(crate) fn open_editor(&mut self, name: &str) {
        let Some(project) = self.selected_project().cloned() else {
            return;
        };
        let launch = self.services.editors.open(name, &project);
        self.show_launch(launch, &project, name);
    }

    pub(crate) fn open_git_ui(&mut self) {
        let Some(project) = self.selected_project().cloned() else {
            return;
        };
        let launch = self.services.editors.open_git_ui(&project);
        self.show_launch(launch, &project, "the git UI");
    }

    fn show_launch(&mut self, launch: domain::Result<EditorLaunch>, project: &Project, name: &str) {
        match launch {
            Ok(EditorLaunch::Detached) => self.info(format!("opened {} in {name}", project.name)),
            Ok(EditorLaunch::Embedded(spec)) => {
                match self.services.host.spawn(&spec, self.full_size()) {
                    Ok(process) => self.embedded = Some(process),
                    Err(error) => self.error(error),
                }
            }
            Err(error) => self.error(error),
        }
    }

    pub(crate) fn open_repository(&mut self, merge_request: bool) {
        let Some(project) = self.selected_project().cloned() else {
            return;
        };
        let result = if merge_request {
            self.services.browser.open_merge_request(&project.path)
        } else {
            self.services.browser.open_repository(&project.path)
        };
        if let Err(error) = result {
            self.error(error);
        }
    }

    pub(crate) fn open_link(&mut self, text: &str) {
        let dir = self.selected_project().map(|project| project.path.clone());
        let target = link_target(text, dir.as_deref());
        match self.services.opener.open(&target) {
            Ok(()) => self.info(format!("opened {target}")),
            Err(error) => self.error(error),
        }
    }

    pub(crate) fn toggle_terminal(&mut self) {
        if self.terminal_open && self.focus == Focus::Terminal {
            self.terminal_open = false;
            self.focus = self.return_focus;
            self.areas = layout::areas(self.areas.full, self);
            return;
        }
        let Some(project) = self.selected_project().cloned() else {
            self.error("select a project first");
            return;
        };
        if self.focus != Focus::Terminal {
            self.return_focus = self.focus;
        }
        self.terminal_open = true;
        self.areas = layout::areas(self.areas.full, self);
        match self.services.shells.ensure(&project, self.terminal_size()) {
            Ok(_) => self.focus = Focus::Terminal,
            Err(error) => {
                self.terminal_open = false;
                self.error(error);
            }
        }
    }
}
