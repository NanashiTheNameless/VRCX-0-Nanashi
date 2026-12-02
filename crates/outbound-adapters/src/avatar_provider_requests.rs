use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use moka::sync::Cache;
use tokio::sync::Mutex as AsyncMutex;
use tokio::time::Instant;

use crate::{Error, Result};

struct CachedResponse {
    expires: Instant,
    body: String,
}

pub(crate) struct AvatarProviderRequests {
    responses: Cache<String, Arc<CachedResponse>>,
    gates: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
}

impl Default for AvatarProviderRequests {
    fn default() -> Self {
        Self {
            responses: Cache::builder()
                .max_capacity(16 * 1024 * 1024)
                .weigher(|key: &String, response: &Arc<CachedResponse>| {
                    (key.len() + response.body.len()).min(u32::MAX as usize) as u32
                })
                .time_to_live(Duration::from_secs(300))
                .build(),
            gates: Mutex::new(HashMap::new()),
        }
    }
}

impl AvatarProviderRequests {
    fn cached(&self, key: &str) -> Option<(i32, String)> {
        self.responses
            .get(key)
            .filter(|response| response.expires > Instant::now())
            .map(|response| (200, response.body.clone()))
    }

    pub(crate) async fn execute<F, Fut>(
        &self,
        key: String,
        origin: String,
        ttl: Duration,
        load: F,
    ) -> Result<(i32, String)>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<(i32, String)>>,
    {
        if let Some(response) = self.cached(&key) {
            return Ok(response);
        }
        let gate = {
            let mut gates = self.gates.lock().map_err(|_| {
                Error::Custom("Avatar provider request state is unavailable.".into())
            })?;
            Arc::clone(gates.entry(origin).or_default())
        };
        let _guard = gate.lock().await;
        if let Some(response) = self.cached(&key) {
            return Ok(response);
        }
        let (status, body) = load().await?;
        if status == 200
            && serde_json::from_str::<serde_json::Value>(&body).is_ok_and(|value| value.is_array())
        {
            self.responses.insert(
                key,
                Arc::new(CachedResponse {
                    expires: Instant::now() + ttl,
                    body: body.clone(),
                }),
            );
        }
        Ok((status, body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test(start_paused = true)]
    async fn coalesces_concurrent_requests_expires_results_and_never_caches_errors() {
        let requests = AvatarProviderRequests::default();
        let calls = AtomicUsize::new(0);
        let load = || async {
            calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_secs(1)).await;
            Ok((200, "[]".into()))
        };
        let (first, second) = tokio::join!(
            requests.execute(
                "query".into(),
                "origin".into(),
                Duration::from_secs(60),
                load
            ),
            requests.execute(
                "query".into(),
                "origin".into(),
                Duration::from_secs(60),
                load
            ),
        );
        assert_eq!(first.unwrap(), second.unwrap());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        tokio::time::advance(Duration::from_secs(61)).await;
        requests
            .execute(
                "query".into(),
                "origin".into(),
                Duration::from_secs(60),
                load,
            )
            .await
            .unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        for (status, body) in [
            (429, "[]"),
            (200, "<html>"),
            (200, "{}"),
            (503, "unavailable"),
        ] {
            let response = requests
                .execute(
                    "error".into(),
                    "origin".into(),
                    Duration::from_secs(60),
                    || async { Ok((status, body.into())) },
                )
                .await
                .unwrap();
            assert_eq!(response, (status, body.into()));
            assert!(requests.cached("error").is_none());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn canceling_a_pending_request_releases_the_provider_gate() {
        let requests = AvatarProviderRequests::default();
        let pending = requests.execute(
            "first".into(),
            "origin".into(),
            Duration::from_secs(60),
            std::future::pending::<Result<(i32, String)>>,
        );
        assert!(tokio::time::timeout(Duration::from_secs(1), pending)
            .await
            .is_err());
        let result = requests
            .execute(
                "second".into(),
                "origin".into(),
                Duration::from_secs(60),
                || async { Ok((200, "[]".into())) },
            )
            .await
            .unwrap();
        assert_eq!(result, (200, "[]".into()));
    }
}
