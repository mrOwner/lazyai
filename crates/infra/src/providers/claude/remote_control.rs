use domain::ports::RemoteControl;

pub struct ClaudeRemoteControl;

impl RemoteControl for ClaudeRemoteControl {
    fn toggle_input(&self) -> Vec<u8> {
        b"/remote-control\r".to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_with_the_remote_control_slash_command() {
        assert_eq!(ClaudeRemoteControl.toggle_input(), b"/remote-control\r");
    }
}
