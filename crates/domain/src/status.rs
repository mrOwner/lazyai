/// What an AI agent is doing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum AgentStatus {
    #[default]
    Idle,
    Done,
    InProgress,
    NeedsInput,
}

impl AgentStatus {
    /// The status shown for a group of sessions: the one that most needs attention.
    pub fn aggregate(statuses: impl IntoIterator<Item = AgentStatus>) -> AgentStatus {
        statuses.into_iter().max().unwrap_or_default()
    }

    pub fn wants_attention(self) -> bool {
        matches!(self, AgentStatus::Done | AgentStatus::NeedsInput)
    }
}

#[cfg(test)]
mod tests {
    use super::AgentStatus::*;
    use super::*;

    #[test]
    fn aggregate_prefers_needs_input_over_in_progress_over_done_over_idle() {
        assert_eq!(
            AgentStatus::aggregate([Idle, Done, InProgress, NeedsInput]),
            NeedsInput
        );
        assert_eq!(AgentStatus::aggregate([Idle, Done, InProgress]), InProgress);
        assert_eq!(AgentStatus::aggregate([Idle, Done]), Done);
        assert_eq!(AgentStatus::aggregate([]), Idle);
    }
}
