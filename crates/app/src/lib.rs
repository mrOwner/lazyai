//! Use cases of lazyai. Talks to the outside world only through domain ports.

pub mod config;
pub mod provider_registry;
pub mod services;

pub use provider_registry::ProviderRegistry;
