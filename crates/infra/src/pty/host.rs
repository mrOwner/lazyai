use std::collections::HashMap;
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use domain::ports::{History, InputModes, ProcessHost};
use domain::{CommandSpec, DomainError, ProcessEvent, ProcessId, Result, Screen, TermSize};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::{convert, queries};

const SCROLLBACK_ROWS: usize = 10_000;
const READ_BUFFER: usize = 64 * 1024;

pub type ProcessSink = Arc<dyn Fn(ProcessEvent) + Send + Sync>;

struct Process {
    master: Box<dyn MasterPty + Send>,
    input: std::sync::mpsc::Sender<Vec<u8>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    parser: Arc<Mutex<vt100::Parser>>,
    running: Arc<AtomicBool>,
}

/// Runs programs in pseudo terminals and emulates their screens with vt100.
pub struct PtyHost {
    sink: ProcessSink,
    next_id: AtomicU64,
    processes: Mutex<HashMap<ProcessId, Process>>,
}

impl PtyHost {
    pub fn new(sink: ProcessSink) -> Self {
        Self {
            sink,
            next_id: AtomicU64::new(1),
            processes: Mutex::new(HashMap::new()),
        }
    }

    fn processes(&self) -> MutexGuard<'_, HashMap<ProcessId, Process>> {
        self.processes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn with_parser<T>(
        &self,
        id: ProcessId,
        read: impl FnOnce(&mut vt100::Parser) -> T,
    ) -> Option<T> {
        let parser = self.processes().get(&id)?.parser.clone();
        let mut guard = parser
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Some(read(&mut guard))
    }
}

impl ProcessHost for PtyHost {
    fn spawn(&self, spec: &CommandSpec, size: TermSize) -> Result<ProcessId> {
        let pair = native_pty_system()
            .openpty(pty_size(size))
            .map_err(|err| DomainError::External(format!("opening pty: {err}")))?;
        let mut child = pair
            .slave
            .spawn_command(command(spec))
            .map_err(|err| DomainError::External(format!("starting {}: {err}", spec.program)))?;
        drop(pair.slave);
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|err| DomainError::External(format!("reading pty: {err}")))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|err| DomainError::External(format!("writing pty: {err}")))?;
        let id = ProcessId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let (rows, cols) = dimensions(size);
        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, SCROLLBACK_ROWS)));
        let running = Arc::new(AtomicBool::new(true));
        let killer = child.clone_killer();

        let (input, pending) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || feed(writer, pending));

        let thread_parser = parser.clone();
        let thread_running = running.clone();
        let replies = input.clone();
        let sink = self.sink.clone();
        std::thread::spawn(move || {
            pump(reader, &thread_parser, &replies, &sink, id);
            let _ = child.wait();
            thread_running.store(false, Ordering::SeqCst);
            sink(ProcessEvent::Exited(id));
        });

        self.processes().insert(
            id,
            Process {
                master: pair.master,
                input,
                killer,
                parser,
                running,
            },
        );
        Ok(id)
    }

    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<()> {
        let processes = self.processes();
        let process = processes
            .get(&id)
            .filter(|p| p.running.load(Ordering::SeqCst))
            .ok_or(DomainError::ProcessNotRunning(id.0))?;
        process
            .input
            .send(bytes.to_vec())
            .map_err(|_| DomainError::ProcessNotRunning(id.0))
    }

    fn resize(&self, id: ProcessId, size: TermSize) -> Result<()> {
        let processes = self.processes();
        let process = processes
            .get(&id)
            .ok_or(DomainError::ProcessNotRunning(id.0))?;
        let (rows, cols) = dimensions(size);
        process
            .parser
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .set_size(rows, cols);
        process
            .master
            .resize(pty_size(size))
            .map_err(|err| DomainError::External(format!("resizing pty: {err}")))
    }

    fn kill(&self, id: ProcessId) -> Result<()> {
        let Some(mut process) = self.processes().remove(&id) else {
            return Ok(());
        };
        if process.running.load(Ordering::SeqCst) {
            process
                .killer
                .kill()
                .map_err(|err| DomainError::io("killing process", err))?;
        }
        Ok(())
    }

    fn is_running(&self, id: ProcessId) -> bool {
        self.processes()
            .get(&id)
            .is_some_and(|p| p.running.load(Ordering::SeqCst))
    }

    fn screen(&self, id: ProcessId) -> Option<Screen> {
        self.with_parser(id, |parser| convert::screen(parser.screen()))
    }

    fn scrolled_screen(&self, id: ProcessId, lines: usize) -> Option<Screen> {
        self.with_parser(id, |parser| {
            let screen = parser.screen_mut();
            screen.set_scrollback(lines);
            let shift = screen.scrollback();
            let mut shown = convert::screen(screen);
            screen.set_scrollback(0);
            let rows = shown.rows.len();
            shown.cursor = shown.cursor.and_then(|(row, col)| {
                let row = usize::from(row) + shift;
                (row < rows).then_some((row as u16, col))
            });
            shown
        })
    }

    fn history(&self, id: ProcessId) -> Option<History> {
        self.with_parser(id, |parser| {
            let screen = parser.screen_mut();
            let (rows, cols) = screen.size();
            let scrolled = screen.scrollback_len();
            let mut history = Vec::with_capacity(scrolled + usize::from(rows.get()));
            for index in 0..scrolled {
                screen.set_scrollback(scrolled - index);
                history.push(convert::row_cells(screen, 0, cols.get()));
            }
            screen.set_scrollback(0);
            for row in 0..rows.get() {
                history.push(convert::row_cells(screen, row, cols.get()));
            }
            History {
                rows: history,
                screen_start: scrolled,
            }
        })
    }

    fn input_modes(&self, id: ProcessId) -> InputModes {
        self.with_parser(id, |parser| InputModes {
            application_cursor: parser.screen().application_cursor(),
            bracketed_paste: parser.screen().bracketed_paste(),
        })
        .unwrap_or_default()
    }
}

fn pump(
    mut reader: Box<dyn Read + Send>,
    parser: &Mutex<vt100::Parser>,
    replies: &std::sync::mpsc::Sender<Vec<u8>>,
    sink: &ProcessSink,
    id: ProcessId,
) {
    let mut buffer = vec![0u8; READ_BUFFER];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(read) => {
                let output = &buffer[..read];
                let mut parser = parser
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let mut done = 0;
                for (end, query) in queries::find(output) {
                    parser.process(&output[done..end]);
                    done = end;
                    let _ = replies.send(queries::reply(query, parser.screen().cursor_position()));
                }
                parser.process(&output[done..]);
                drop(parser);
                sink(ProcessEvent::Output(id));
            }
        }
    }
}

fn feed(mut writer: Box<dyn Write + Send>, pending: std::sync::mpsc::Receiver<Vec<u8>>) {
    for bytes in pending {
        if writer
            .write_all(&bytes)
            .and_then(|()| writer.flush())
            .is_err()
        {
            break;
        }
    }
}

fn command(spec: &CommandSpec) -> CommandBuilder {
    let mut builder = CommandBuilder::new(&spec.program);
    builder.args(&spec.args);
    if let Some(cwd) = spec.cwd.clone().or_else(|| std::env::current_dir().ok()) {
        builder.cwd(cwd);
    }
    builder.env("TERM", "xterm-256color");
    builder.env("COLORTERM", "truecolor");
    for (key, value) in &spec.env {
        builder.env(key, value);
    }
    builder
}

fn dimensions(size: TermSize) -> (NonZeroU16, NonZeroU16) {
    let clamp = |value: u16| NonZeroU16::new(value).unwrap_or(NonZeroU16::MIN);
    (clamp(size.rows), clamp(size.cols))
}

fn pty_size(size: TermSize) -> PtySize {
    let (rows, cols) = dimensions(size);
    PtySize {
        rows: rows.get(),
        cols: cols.get(),
        pixel_width: 0,
        pixel_height: 0,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    fn text(row: &[domain::Cell]) -> String {
        row.iter()
            .map(|c| c.text.as_str())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn spawned_process_output_reaches_screen_and_exit_is_reported() {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let host = PtyHost::new(Arc::new(move |event| {
            let _ = tx.lock().unwrap().send(event);
        }));
        let spec = CommandSpec::new("/bin/sh").args(["-c", "printf 'hello\\nworld'"]);

        let id = host.spawn(&spec, TermSize { rows: 5, cols: 20 }).unwrap();

        loop {
            if rx.recv_timeout(Duration::from_secs(10)).unwrap() == ProcessEvent::Exited(id) {
                break;
            }
        }
        let screen = host.screen(id).unwrap();
        assert_eq!(text(&screen.rows[0]), "hello");
        assert_eq!(text(&screen.rows[1]), "world");
        assert!(!host.is_running(id));
        let history = host.history(id).unwrap();
        assert_eq!(history.rows.len(), history.screen_start + 5);
    }

    #[test]
    fn scrolled_lines_appear_in_history_before_the_screen() {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let host = PtyHost::new(Arc::new(move |event| {
            let _ = tx.lock().unwrap().send(event);
        }));
        let spec =
            CommandSpec::new("/bin/sh").args(["-c", "for i in 1 2 3 4 5 6; do echo line$i; done"]);

        let id = host.spawn(&spec, TermSize { rows: 3, cols: 20 }).unwrap();
        while rx.recv_timeout(Duration::from_secs(10)).unwrap() != ProcessEvent::Exited(id) {}

        let history = host.history(id).unwrap();
        let lines: Vec<_> = history.rows.iter().map(|r| text(r)).collect();
        assert_eq!(&lines[..4], ["line1", "line2", "line3", "line4"]);
        assert!(history.screen_start >= 4);
    }

    #[test]
    fn scrolled_screen_shows_scrollback_rows_and_moves_the_cursor_with_the_text() {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let host = PtyHost::new(Arc::new(move |event| {
            let _ = tx.lock().unwrap().send(event);
        }));
        let spec =
            CommandSpec::new("/bin/sh").args(["-c", "printf '1\\n2\\n3\\n4\\n5\\n6\\033[1;1H'"]);

        let id = host.spawn(&spec, TermSize { rows: 3, cols: 20 }).unwrap();
        while rx.recv_timeout(Duration::from_secs(10)).unwrap() != ProcessEvent::Exited(id) {}

        let rows = |screen: &Screen| screen.rows.iter().map(|r| text(r)).collect::<Vec<_>>();
        let one_up = host.scrolled_screen(id, 1).unwrap();
        assert_eq!(rows(&one_up), ["3", "4", "5"]);
        assert_eq!(one_up.cursor, Some((1, 0)));
        let too_far = host.scrolled_screen(id, 100).unwrap();
        assert_eq!(rows(&too_far), ["1", "2", "3"]);
        assert_eq!(too_far.cursor, None);
        assert_eq!(rows(&host.screen(id).unwrap()), ["4", "5", "6"]);
    }

    fn host_with_events() -> (PtyHost, mpsc::Receiver<ProcessEvent>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let host = PtyHost::new(Arc::new(move |event| {
            let _ = tx.lock().unwrap().send(event);
        }));
        (host, rx)
    }

    fn wait_for_screen(host: &PtyHost, id: ProcessId, wanted: &str) -> Screen {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let screen = host.screen(id).unwrap();
            if screen.rows.iter().any(|r| text(r).contains(wanted)) {
                return screen;
            }
            assert!(std::time::Instant::now() < deadline, "never saw {wanted:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn shell(script: &str) -> CommandSpec {
        CommandSpec::new("/bin/sh").args(["-c", script])
    }

    #[test]
    fn written_input_reaches_the_process() {
        let (host, _rx) = host_with_events();
        let id = host
            .spawn(
                &shell("read line; echo got:$line; sleep 5"),
                TermSize { rows: 5, cols: 40 },
            )
            .unwrap();

        host.write(id, b"ping\r").unwrap();

        wait_for_screen(&host, id, "got:ping");
        assert!(host.is_running(id));
    }

    #[test]
    fn terminal_queries_are_answered_like_a_real_terminal() {
        let (host, _rx) = host_with_events();
        let script = "stty -echo -icanon min 1 time 50; printf 'ab\\033[6n'; \
            c=$(dd bs=1 count=6 2>/dev/null | tr '\\033' E); printf '\\033[c'; \
            d=$(dd bs=1 count=9 2>/dev/null | tr '\\033' E); echo; echo \"cpr:$c da:$d\"; sleep 5";
        let id = host
            .spawn(&shell(script), TermSize { rows: 5, cols: 40 })
            .unwrap();

        wait_for_screen(&host, id, "cpr:E[1;3R da:E[?62;22c");
    }

    #[test]
    fn spawn_and_resize_set_the_terminal_size_seen_by_the_process() {
        let (host, _rx) = host_with_events();
        let id = host
            .spawn(
                &shell("stty size; read x; stty size; sleep 5"),
                TermSize { rows: 7, cols: 33 },
            )
            .unwrap();
        wait_for_screen(&host, id, "7 33");

        host.resize(id, TermSize { rows: 9, cols: 44 }).unwrap();
        host.write(id, b"\r").unwrap();

        wait_for_screen(&host, id, "9 44");
    }

    #[test]
    fn kill_stops_the_process_and_reports_the_exit() {
        let (host, rx) = host_with_events();
        let id = host
            .spawn(&shell("sleep 30"), TermSize { rows: 5, cols: 20 })
            .unwrap();
        assert!(host.is_running(id));

        host.kill(id).unwrap();

        while rx.recv_timeout(Duration::from_secs(10)).unwrap() != ProcessEvent::Exited(id) {}
        assert!(!host.is_running(id));
        assert!(host.write(id, b"x").is_err());
    }

    #[test]
    fn input_modes_follow_what_the_program_enabled() {
        let (host, _rx) = host_with_events();
        let id = host
            .spawn(
                &shell(r"printf '\033[?1h\033[?2004hready'; sleep 5"),
                TermSize { rows: 5, cols: 20 },
            )
            .unwrap();
        assert_eq!(host.input_modes(ProcessId(9999)), InputModes::default());

        wait_for_screen(&host, id, "ready");

        assert_eq!(
            host.input_modes(id),
            InputModes {
                application_cursor: true,
                bracketed_paste: true
            }
        );
    }

    #[test]
    fn colors_attributes_and_cursor_visibility_reach_the_screen() {
        let (host, _rx) = host_with_events();
        let id = host
            .spawn(
                &shell(r"printf '\033[1;31mR\033[0m\033[38;2;1;2;3mT\033[0m\033[44mB\033[0m done\033[?25l'; sleep 5"),
                TermSize { rows: 5, cols: 20 },
            )
            .unwrap();

        let mut screen = wait_for_screen(&host, id, "done");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while screen.cursor.is_some() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            screen = host.screen(id).unwrap();
        }

        let row = &screen.rows[0];
        assert_eq!(row[0].style.fg, domain::Color::Indexed(1));
        assert!(row[0].style.bold);
        assert_eq!(row[1].style.fg, domain::Color::Rgb(1, 2, 3));
        assert_eq!(row[2].style.bg, domain::Color::Indexed(4));
        assert_eq!(screen.cursor, None);
    }

    #[test]
    fn visible_cursor_position_is_reported() {
        let (host, _rx) = host_with_events();
        let id = host
            .spawn(
                &shell("printf 'abc'; sleep 5"),
                TermSize { rows: 5, cols: 20 },
            )
            .unwrap();

        let screen = wait_for_screen(&host, id, "abc");

        assert_eq!(screen.cursor, Some((0, 3)));
    }

    #[test]
    fn a_process_that_stops_reading_does_not_block_the_others() {
        let (host, _rx) = host_with_events();
        let host = Arc::new(host);
        let stuck = host
            .spawn(
                &shell("stty raw -echo; sleep 20"),
                TermSize { rows: 5, cols: 20 },
            )
            .unwrap();
        let healthy = host
            .spawn(
                &shell("printf ok; sleep 20"),
                TermSize { rows: 5, cols: 20 },
            )
            .unwrap();
        wait_for_screen(&host, healthy, "ok");
        std::thread::sleep(Duration::from_millis(200));

        let (done, finished) = mpsc::channel();
        let worker = host.clone();
        std::thread::spawn(move || {
            let _ = worker.write(stuck, &vec![b'x'; 256 * 1024]);
            let screen = worker.screen(healthy);
            let _ = done.send(screen.is_some());
        });

        assert_eq!(finished.recv_timeout(Duration::from_secs(3)), Ok(true));
        host.kill(stuck).unwrap();
        host.kill(healthy).unwrap();
    }
}
