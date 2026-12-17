use std::io::Read;

use domain::{HookMessage, ProviderId};

use crate::cli::HookArgs;

/// Never fails: a broken lazyai must not disturb the provider that called the hook.
pub fn run(args: &HookArgs) {
    let mut payload = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut payload) {
        eprintln!("lazyai hook: cannot read stdin: {error}");
        return;
    }
    let message = HookMessage {
        provider: ProviderId::new(&args.provider),
        event: args.event.clone(),
        payload,
        origin: std::env::var(HookMessage::ORIGIN_ENV).ok(),
    };
    if let Err(error) = infra::ipc::send_hook(&args.socket, &message) {
        eprintln!("lazyai hook: {error}");
    }
}
