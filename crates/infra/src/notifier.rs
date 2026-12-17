use domain::Result;
use domain::ports::Notifier;

/// Native desktop notifications. Delivery runs on a background thread so the UI never waits.
#[derive(Debug, Default)]
pub struct DesktopNotifier;

impl Notifier for DesktopNotifier {
    fn notify(&self, title: &str, body: &str) -> Result<()> {
        let mut notification = notify_rust::Notification::new();
        notification.summary(title).body(body);
        std::thread::spawn(move || {
            if let Err(err) = notification.show() {
                tracing::warn!("desktop notification failed: {err}");
            }
        });
        Ok(())
    }
}
