use std::collections::HashMap;
use std::sync::Mutex;

use crate::ports::{History, InputModes, ProcessHost};
use crate::{Cell, CommandSpec, DomainError, ProcessId, Result, Screen, TermSize};

#[derive(Default)]
struct State {
    next: u64,
    spawned: Vec<(ProcessId, CommandSpec, TermSize)>,
    running: Vec<ProcessId>,
    written: HashMap<ProcessId, Vec<u8>>,
    killed: Vec<ProcessId>,
    resized: Vec<(ProcessId, TermSize)>,
    history: Vec<String>,
    modes: InputModes,
}

/// Records what is spawned, written, resized and killed; never runs anything.
#[derive(Default)]
pub struct FakeHost {
    state: Mutex<State>,
}

impl FakeHost {
    pub fn spawned(&self) -> Vec<(ProcessId, CommandSpec, TermSize)> {
        self.lock().spawned.clone()
    }

    pub fn written(&self, id: ProcessId) -> Vec<u8> {
        self.lock().written.get(&id).cloned().unwrap_or_default()
    }

    pub fn written_text(&self, id: ProcessId) -> String {
        String::from_utf8_lossy(&self.written(id)).into_owned()
    }

    pub fn killed(&self) -> Vec<ProcessId> {
        self.lock().killed.clone()
    }

    pub fn resized(&self) -> Vec<(ProcessId, TermSize)> {
        self.lock().resized.clone()
    }

    /// Marks a process as exited, as if it ended by itself.
    pub fn exit(&self, id: ProcessId) {
        self.lock().running.retain(|p| *p != id);
    }

    /// Text every hosted process shows in its history and screen.
    pub fn set_history(&self, lines: &[&str]) {
        self.lock().history = lines.iter().map(|l| l.to_string()).collect();
    }

    pub fn set_modes(&self, modes: InputModes) {
        self.lock().modes = modes;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn rows(&self) -> Vec<Vec<Cell>> {
        self.lock()
            .history
            .iter()
            .map(|line| {
                line.chars()
                    .map(|c| Cell {
                        text: c.to_string(),
                        ..Cell::default()
                    })
                    .collect()
            })
            .collect()
    }
}

impl ProcessHost for FakeHost {
    fn spawn(&self, spec: &CommandSpec, size: TermSize) -> Result<ProcessId> {
        let mut state = self.lock();
        state.next += 1;
        let id = ProcessId(state.next);
        state.spawned.push((id, spec.clone(), size));
        state.running.push(id);
        Ok(id)
    }

    fn write(&self, id: ProcessId, bytes: &[u8]) -> Result<()> {
        let mut state = self.lock();
        if !state.running.contains(&id) {
            return Err(DomainError::ProcessNotRunning(id.0));
        }
        state
            .written
            .entry(id)
            .or_default()
            .extend_from_slice(bytes);
        Ok(())
    }

    fn resize(&self, id: ProcessId, size: TermSize) -> Result<()> {
        self.lock().resized.push((id, size));
        Ok(())
    }

    fn kill(&self, id: ProcessId) -> Result<()> {
        let mut state = self.lock();
        state.running.retain(|p| *p != id);
        state.killed.push(id);
        Ok(())
    }

    fn is_running(&self, id: ProcessId) -> bool {
        self.lock().running.contains(&id)
    }

    fn screen(&self, id: ProcessId) -> Option<Screen> {
        self.is_running(id).then(|| Screen {
            rows: self.rows(),
            cursor: None,
        })
    }

    fn history(&self, id: ProcessId) -> Option<History> {
        self.is_running(id).then(|| History {
            rows: self.rows(),
            screen_start: 0,
        })
    }

    fn input_modes(&self, _: ProcessId) -> InputModes {
        self.lock().modes
    }
}
