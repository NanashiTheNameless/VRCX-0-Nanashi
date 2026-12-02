use std::sync::OnceLock;

use serde::Deserialize;
use url::Url;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvatarProvider {
    pub name: String,
    pub url: String,
    pub interval_seconds: u64,
    pub cache_seconds: u64,
    pub limit_parameter: String,
    pub max_results: usize,
}

pub fn avatar_providers() -> &'static [AvatarProvider] {
    static PROVIDERS: OnceLock<Vec<AvatarProvider>> = OnceLock::new();
    PROVIDERS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/avatar-providers.json"))
            .expect("bundled avatar providers must be valid")
    })
}

pub fn avatar_provider(url: &Url) -> Option<&'static AvatarProvider> {
    avatar_providers().iter().find(|provider| {
        let Ok(base) = Url::parse(&provider.url) else {
            return false;
        };
        url.origin() == base.origin()
            && url.path().trim_end_matches('/') == base.path()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_matching_excludes_imitation_hosts_paths_and_credentials() {
        for provider in avatar_providers() {
            assert!(avatar_provider(&Url::parse(&provider.url).unwrap()).is_some());
            assert!(provider.max_results <= 1000);
            assert!(provider.cache_seconds >= 60);
        }
        for value in [
            "https://vrcove.st.evil.example/api/vrcx/avatars",
            "https://vrcove.st/api/vrcx/avatars/extra",
            "http://vrcove.st/api/vrcx/avatars",
            "https://user:password@vrcove.st/api/vrcx/avatars",
        ] {
            assert!(avatar_provider(&Url::parse(value).unwrap()).is_none());
        }
    }
}
