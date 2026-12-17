use domain::{HookMessage, ProcessEvent};
use ratatui::crossterm::event::Event;

/// Everything the main loop reacts to.
#[derive(Debug)]
pub enum UiEvent {
    Terminal(Event),
    Process(ProcessEvent),
    Hook(HookMessage),
    Tick,
}
