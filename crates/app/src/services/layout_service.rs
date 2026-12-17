use std::sync::Arc;

use domain::Result;
use domain::ports::KeyboardLayout;

/// Keeps the keyboard layout English for commands and restores the user's
/// layout while they type to the AI.
pub struct LayoutService {
    layout: Option<Arc<dyn KeyboardLayout>>,
    english: String,
    typing_layout: Option<String>,
    typing: Option<bool>,
}

impl LayoutService {
    pub fn new(layout: Option<Arc<dyn KeyboardLayout>>, english: String) -> Self {
        Self {
            layout,
            english,
            typing_layout: None,
            typing: None,
        }
    }

    pub fn disabled() -> Self {
        Self::new(None, String::new())
    }

    /// Called whenever it may have changed whether keys go to the AI. After the
    /// first failure the service turns itself off, so a missing tool is reported once.
    pub fn set_typing(&mut self, typing: bool) -> Result<()> {
        let Some(layout) = self.layout.clone() else {
            return Ok(());
        };
        if self.typing == Some(typing) {
            return Ok(());
        }
        self.typing = Some(typing);
        let result = if typing {
            match &self.typing_layout {
                Some(id) => layout.select(id),
                None => Ok(()),
            }
        } else {
            layout.current().and_then(|id| {
                self.typing_layout = Some(id);
                layout.select(&self.english)
            })
        };
        if result.is_err() {
            self.layout = None;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use domain::testing::RecordingLayout;

    use super::*;

    fn service(layout: &Arc<RecordingLayout>) -> LayoutService {
        LayoutService::new(Some(layout.clone()), "en".into())
    }

    #[test]
    fn commands_get_english_and_typing_gets_back_the_layout_typed_with() {
        let layout = Arc::new(RecordingLayout::starting_on("ru"));
        let mut service = service(&layout);

        service.set_typing(false).unwrap();
        assert_eq!(layout.selected(), ["en"]);

        service.set_typing(true).unwrap();
        assert_eq!(layout.selected(), ["en", "ru"]);

        layout.switch_to("uk");
        service.set_typing(false).unwrap();
        service.set_typing(true).unwrap();
        assert_eq!(layout.selected(), ["en", "ru", "en", "uk"]);
    }

    #[test]
    fn repeated_calls_without_a_change_switch_nothing() {
        let layout = Arc::new(RecordingLayout::starting_on("ru"));
        let mut service = service(&layout);

        service.set_typing(true).unwrap();
        service.set_typing(true).unwrap();
        assert!(layout.selected().is_empty());

        service.set_typing(false).unwrap();
        service.set_typing(false).unwrap();
        assert_eq!(layout.selected(), ["en"]);
    }

    #[test]
    fn a_failing_tool_is_reported_once_then_left_alone() {
        let mut service =
            LayoutService::new(Some(Arc::new(RecordingLayout::failing())), "en".into());

        assert!(service.set_typing(false).is_err());
        assert!(service.set_typing(true).is_ok());
        assert!(service.set_typing(false).is_ok());
    }

    #[test]
    fn disabled_does_nothing() {
        assert!(LayoutService::disabled().set_typing(false).is_ok());
    }
}
