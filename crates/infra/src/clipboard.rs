use std::io::Write;
use std::sync::Mutex;

use base64::Engine;
use domain::ports::Clipboard;
use domain::{DomainError, Result};

/// The system clipboard, falling back to OSC 52 over SSH or when no clipboard is reachable.
pub struct SystemClipboard {
    native: Option<Mutex<arboard::Clipboard>>,
}

impl SystemClipboard {
    pub fn new() -> Self {
        let remote =
            std::env::var_os("SSH_TTY").is_some() || std::env::var_os("SSH_CONNECTION").is_some();
        let native = if remote {
            None
        } else {
            arboard::Clipboard::new().ok().map(Mutex::new)
        };
        Self { native }
    }

    fn copy_native(&self, text: &str) -> bool {
        let Some(native) = &self.native else {
            return false;
        };
        match native.lock() {
            Ok(mut clipboard) => clipboard.set_text(text.to_owned()).is_ok(),
            Err(_) => false,
        }
    }
}

impl Default for SystemClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Clipboard for SystemClipboard {
    fn copy(&self, text: &str) -> Result<()> {
        if self.copy_native(text) {
            return Ok(());
        }
        let mut tty = std::fs::OpenOptions::new()
            .write(true)
            .open("/dev/tty")
            .map_err(|err| DomainError::io("opening /dev/tty for OSC 52", err))?;
        tty.write_all(osc52(text).as_bytes())
            .and_then(|()| tty.flush())
            .map_err(|err| DomainError::io("writing OSC 52", err))
    }
}

fn osc52(text: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(text);
    format!("\x1b]52;c;{encoded}\x07")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc52_wraps_base64_text() {
        assert_eq!(osc52("hi"), "\x1b]52;c;aGk=\x07");
    }
}
