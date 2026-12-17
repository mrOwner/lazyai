use std::sync::Arc;

use domain::ports::AiProvider;
use domain::{DomainError, ProviderId, Result};

/// All providers lazyai can run, in registration order. The first one is the default.
#[derive(Default, Clone)]
pub struct ProviderRegistry {
    providers: Vec<Arc<dyn AiProvider>>,
    default: Option<ProviderId>,
}

impl ProviderRegistry {
    pub fn register(&mut self, provider: Arc<dyn AiProvider>) {
        if self.default.is_none() {
            self.default = Some(provider.id());
        }
        self.providers.push(provider);
    }

    pub fn set_default(&mut self, id: &ProviderId) -> Result<()> {
        self.get(id)?;
        self.default = Some(id.clone());
        Ok(())
    }

    pub fn get(&self, id: &ProviderId) -> Result<&Arc<dyn AiProvider>> {
        self.providers
            .iter()
            .find(|p| &p.id() == id)
            .ok_or_else(|| DomainError::UnknownProvider(id.to_string()))
    }

    pub fn default_provider(&self) -> Result<&Arc<dyn AiProvider>> {
        let id = self
            .default
            .as_ref()
            .ok_or_else(|| DomainError::UnknownProvider("<none registered>".into()))?;
        self.get(id)
    }

    pub fn all(&self) -> impl Iterator<Item = &Arc<dyn AiProvider>> {
        self.providers.iter()
    }
}

#[cfg(test)]
mod tests {
    use domain::testing::FakeProvider;

    use super::*;

    #[test]
    fn first_registered_provider_is_the_default_until_changed() {
        let mut registry = ProviderRegistry::default();
        registry.register(Arc::new(FakeProvider::new("first")));
        registry.register(Arc::new(FakeProvider::new("second")));

        assert_eq!(
            registry.default_provider().unwrap().id(),
            ProviderId::new("first")
        );
        registry.set_default(&ProviderId::new("second")).unwrap();
        assert_eq!(
            registry.default_provider().unwrap().id(),
            ProviderId::new("second")
        );
        assert_eq!(registry.all().count(), 2);
    }

    #[test]
    fn unknown_providers_are_errors_and_keep_the_default() {
        let mut registry = ProviderRegistry::default();
        assert!(registry.default_provider().is_err());
        registry.register(Arc::new(FakeProvider::new("first")));

        assert!(matches!(
            registry.set_default(&ProviderId::new("nope")),
            Err(DomainError::UnknownProvider(_))
        ));
        assert!(registry.get(&ProviderId::new("nope")).is_err());
        assert_eq!(
            registry.default_provider().unwrap().id(),
            ProviderId::new("first")
        );
    }
}
