use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use domain::{DomainError, HookMessage, ProviderId, Result};
use serde::{Deserialize, Serialize};

const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(500);

pub type HookSink = Arc<dyn Fn(HookMessage) + Send + Sync>;

/// Listens on a unix socket for messages sent by `lazyai hook`.
/// The socket file is removed when the server is dropped.
pub struct HookServer {
    socket: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct WireMessage {
    provider: String,
    event: String,
    payload: String,
    origin: Option<String>,
}

impl HookServer {
    pub fn start(socket: PathBuf, sink: HookSink) -> Result<HookServer> {
        if let Some(parent) = socket.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| DomainError::io(format!("creating {}", parent.display()), err))?;
        }
        match std::fs::remove_file(&socket) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
                return Err(DomainError::io(
                    format!("removing stale {}", socket.display()),
                    err,
                ));
            }
            _ => {}
        }
        let listener = UnixListener::bind(&socket)
            .map_err(|err| DomainError::io(format!("binding {}", socket.display()), err))?;
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if let Some(message) = read_message(stream) {
                    sink(message);
                }
            }
        });
        Ok(HookServer { socket })
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }
}

impl Drop for HookServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

fn read_message(stream: UnixStream) -> Option<HookMessage> {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).ok()?;
    let wire: WireMessage = serde_json::from_str(&line)
        .inspect_err(|err| tracing::warn!("bad hook message: {err}"))
        .ok()?;
    Some(HookMessage {
        provider: ProviderId::new(wire.provider),
        event: wire.event,
        payload: wire.payload,
        origin: wire.origin,
    })
}

/// Delivers one hook message to the lazyai instance listening on `socket`.
pub fn send_hook(socket: &Path, message: &HookMessage) -> Result<()> {
    let wire = WireMessage {
        provider: message.provider.to_string(),
        event: message.event.clone(),
        payload: message.payload.clone(),
        origin: message.origin.clone(),
    };
    let mut line =
        serde_json::to_string(&wire).map_err(|err| DomainError::External(err.to_string()))?;
    line.push('\n');
    let mut stream = UnixStream::connect(socket)
        .map_err(|err| DomainError::io(format!("connecting {}", socket.display()), err))?;
    stream
        .write_all(line.as_bytes())
        .map_err(|err| DomainError::io("sending hook message", err))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    #[test]
    fn message_sent_to_socket_reaches_sink_and_socket_is_removed_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("h.sock");
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let server = HookServer::start(
            socket.clone(),
            Arc::new(move |m| tx.lock().unwrap().send(m).unwrap()),
        )
        .unwrap();
        let message = HookMessage {
            provider: ProviderId::new("claude"),
            event: "Stop".into(),
            payload: "{\"session_id\":\"x\"}\nsecond line".into(),
            origin: Some("abc".into()),
        };

        send_hook(&socket, &message).unwrap();

        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), message);
        drop(server);
        assert!(!socket.exists());
    }

    #[test]
    fn start_fails_when_the_socket_path_cannot_be_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("busy");
        std::fs::create_dir(&socket).unwrap();
        std::fs::write(socket.join("x"), "").unwrap();

        assert!(HookServer::start(socket, Arc::new(|_| {})).is_err());
    }

    #[test]
    fn a_silent_client_does_not_block_later_messages() {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("h.sock");
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let _server = HookServer::start(
            socket.clone(),
            Arc::new(move |m| tx.lock().unwrap().send(m).unwrap()),
        )
        .unwrap();
        let _silent = UnixStream::connect(&socket).unwrap();
        let message = HookMessage {
            provider: ProviderId::new("claude"),
            event: "Stop".into(),
            payload: "{}".into(),
            origin: None,
        };

        send_hook(&socket, &message).unwrap();

        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), message);
    }
}
